use std::path::{Path, PathBuf};
use std::process::Stdio;

use tokio::sync::watch;

use crate::domain::config::{ENCODER_CODEC, EncodeConfig};
use crate::domain::motion_test::{MotionVariant, grid_pane_dims};
use crate::error::AppError;
use crate::infra::ffmpeg::stderr_tail;
use crate::infra::tools::async_command;
use crate::service::motion_test::label_png::write_label_badge;

pub(super) struct GridRequest<'a> {
    pub output: &'a Path,
    pub target_dims: (u32, u32),
    pub fps: f64,
    pub off_no_shaders: &'a Path,
    pub off_shaders: &'a Path,
    pub fps60_pair: Option<(&'a Path, &'a Path)>,
}

/// Builds a labeled 2x2 (4-way) or 1x2 (2-way) synchronized comparison video.
pub(super) async fn build_compare_grid(
    req: GridRequest<'_>,
    mut cancel_rx: watch::Receiver<bool>,
) -> Result<(), AppError> {
    let badge_dir = tempfile::tempdir()?;
    let four_way = req.fps60_pair.is_some();
    let pane = grid_pane_dims(req.target_dims, four_way);
    let badges = create_badges(badge_dir.path(), four_way)?;
    let part = EncodeConfig::part_path(req.output);
    let args = build_grid_args(&req, pane, &badges, &part);

    let mut child = async_command("ffmpeg")
        .args(&args)
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|source| AppError::ProcessSpawn {
            tool: "ffmpeg".into(),
            source,
        })?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| AppError::InvalidOutput("missing grid stderr".into()))?;
    let result = tokio::select! {
        biased;
        _ = cancel_rx.wait_for(|stop| *stop) => Err(AppError::Cancelled),
        res = async { tokio::try_join!(child.wait(), stderr_tail(stderr)) } => {
            res.map_err(AppError::Io)
        }
    };
    let (status, err_tail) = match result {
        Ok(ok) => ok,
        Err(err) => {
            let _ = child.kill().await;
            let _ = tokio::fs::remove_file(&part).await;
            return Err(err);
        }
    };
    if !status.success() {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(AppError::ProcessFailed {
            tool: "ffmpeg grid".into(),
            code: status.code(),
            stderr: err_tail,
        });
    }
    tokio::fs::rename(&part, req.output).await?;
    Ok(())
}

fn create_badges(dir: &Path, four_way: bool) -> Result<Vec<PathBuf>, AppError> {
    let variants: &[MotionVariant] = if four_way {
        &[
            MotionVariant::OffNoShaders,
            MotionVariant::OffShaders,
            MotionVariant::Fps60NoShaders,
            MotionVariant::Fps60Shaders,
        ]
    } else {
        &[MotionVariant::OffNoShaders, MotionVariant::OffShaders]
    };
    let mut paths = Vec::with_capacity(variants.len());
    for (idx, variant) in variants.iter().enumerate() {
        let path = dir.join(format!("badge_{idx}.png"));
        write_label_badge(&path, variant.badge_text(), variant.badge_accent_rgba())?;
        paths.push(path);
    }
    Ok(paths)
}

fn build_grid_args(
    req: &GridRequest<'_>,
    pane: (u32, u32),
    badges: &[PathBuf],
    output: &Path,
) -> Vec<String> {
    let mut args = vec![
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-y".into(),
        "-i".into(),
        req.off_no_shaders.to_string_lossy().into_owned(),
        "-i".into(),
        req.off_shaders.to_string_lossy().into_owned(),
    ];
    if let Some((fps60_plain, fps60_shaders)) = req.fps60_pair {
        args.extend([
            "-i".into(),
            fps60_plain.to_string_lossy().into_owned(),
            "-i".into(),
            fps60_shaders.to_string_lossy().into_owned(),
        ]);
    }
    for badge in badges {
        args.extend(["-i".into(), badge.to_string_lossy().into_owned()]);
    }
    let fps_str = format!("{:.6}", req.fps);
    let filter = build_filter_graph(pane, &fps_str, req.fps60_pair.is_some());
    args.extend([
        "-filter_complex".into(),
        filter,
        "-map".into(),
        "[v]".into(),
        "-map".into(),
        "0:a?".into(),
        "-r".into(),
        fps_str,
        "-c:v".into(),
        ENCODER_CODEC.into(),
        "-preset".into(),
        "faster".into(),
        "-crf".into(),
        "18".into(),
        "-pix_fmt".into(),
        "yuv420p".into(),
        "-c:a".into(),
        "copy".into(),
        output.to_string_lossy().into_owned(),
    ]);
    args
}

fn build_filter_graph((w, h): (u32, u32), fps_str: &str, four_way: bool) -> String {
    if four_way {
        format!(
            "[0:v]scale={w}:{h}:flags=bicubic,fps={fps_str}[b0];[b0][4:v]overlay=10:10[p0];\
             [1:v]scale={w}:{h}:flags=bicubic,fps={fps_str}[b1];[b1][5:v]overlay=10:10[p1];\
             [2:v]scale={w}:{h}:flags=bicubic[b2];[b2][6:v]overlay=10:10[p2];\
             [3:v]scale={w}:{h}:flags=bicubic[b3];[b3][7:v]overlay=10:10[p3];\
             [p0][p1][p2][p3]xstack=inputs=4:layout=0_0|w0_0|0_h0|w0_h0:shortest=1,format=yuv420p[v]"
        )
    } else {
        format!(
            "[0:v]scale={w}:{h}:flags=bicubic[b0];[b0][2:v]overlay=10:10[p0];\
             [1:v]scale={w}:{h}:flags=bicubic[b1];[b1][3:v]overlay=10:10[p1];\
             [p0][p1]hstack=inputs=2:shortest=1,format=yuv420p[v]"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::build_filter_graph;

    #[test]
    fn builds_valid_four_and_two_way_filter_graphs() {
        let g4 = build_filter_graph((960, 540), "60.000000", true);
        assert!(g4.contains("xstack=inputs=4"));
        assert!(g4.contains("fps=60.000000"));
        assert!(g4.contains("[4:v]overlay=10:10"));
        assert!(g4.contains("[7:v]overlay=10:10"));
        assert!(!g4.contains("shortest=1["));

        let g2 = build_filter_graph((1280, 720), "23.976000", false);
        assert!(g2.contains("hstack=inputs=2"));
        assert!(g2.contains("[2:v]overlay=10:10"));
        assert!(g2.contains("[3:v]overlay=10:10"));
    }
}
