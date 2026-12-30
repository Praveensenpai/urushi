use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Child;
use tokio::sync::{mpsc, watch};

use crate::domain::config::{ENCODER_CODEC, ENCODER_PIX_FMT, ENCODER_PRESET};
use crate::domain::queue::JobProgress;
use crate::error::AppError;
use crate::infra::ffmpeg::{apply_progress_line, stderr_tail};
use crate::infra::probe::rife::{discover_rife_model, find_rife_binary};
use crate::infra::tools::{async_command, async_command_path, shader_command};
use crate::service::interpolate::InterpolateRequest;

/// Validated `rife-ncnn-vulkan` binary and v4+ model pair ready for execution.
#[derive(Debug, Clone)]
pub struct RifeRunner {
    pub binary: std::path::PathBuf,
    pub model_dir: std::path::PathBuf,
}

/// Progress reporting context for one chunk of `rife-ncnn-vulkan`.
pub struct RifeProgress<'a> {
    pub base_frames: u64,
    pub total_frames: u64,
    pub tx: &'a mpsc::Sender<JobProgress>,
    pub started: Instant,
}

/// Directory arguments for one `rife-ncnn-vulkan` chunk invocation.
pub struct RifeChunkArgs<'a> {
    pub in_dir: &'a Path,
    pub out_dir: &'a Path,
    pub target_frames: u64,
    pub progress: Option<RifeProgress<'a>>,
}

impl RifeRunner {
    /// Resolves the RIFE binary and verifies a v4+ arbitrary-timestep model is present.
    pub fn discover() -> Result<Self, AppError> {
        let binary = find_rife_binary().ok_or_else(|| {
            AppError::InvalidOutput(
                "rife-ncnn-vulkan not found (required for 60 fps interpolation)".into(),
            )
        })?;
        let model = discover_rife_model(&binary).ok_or_else(|| {
            AppError::InvalidOutput(
                "no RIFE model folder (flownet.param/bin) found next to rife-ncnn-vulkan".into(),
            )
        })?;
        if !model.supports_arbitrary_fps {
            return Err(AppError::InvalidOutput(format!(
                "{} does not support arbitrary timesteps; install a rife-v4* model",
                model.name
            )));
        }
        Ok(Self {
            binary,
            model_dir: model.path,
        })
    }

    /// Runs `rife-ncnn-vulkan` on a directory of sequential PNG frames with live progress.
    pub async fn interpolate_dir(
        &self,
        args: RifeChunkArgs<'_>,
        mut cancel_rx: watch::Receiver<bool>,
    ) -> Result<(), AppError> {
        let mut child = async_command_path(&self.binary)
            .args(["-i"])
            .arg(args.in_dir)
            .args(["-o"])
            .arg(args.out_dir)
            .args(["-n", &args.target_frames.to_string(), "-m"])
            .arg(&self.model_dir)
            .args(["-f", "%08d.png"])
            .kill_on_drop(true)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|source| AppError::ProcessSpawn {
                tool: "rife-ncnn-vulkan".into(),
                source,
            })?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| AppError::InvalidOutput("missing rife stdout".into()))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| AppError::InvalidOutput("missing rife stderr".into()))?;

        let result = tokio::select! {
            biased;
            _ = cancel_rx.wait_for(|stop| *stop) => Err(AppError::Cancelled),
            res = wait_rife_with_progress(
                &mut child,
                stdout,
                stderr,
                (args.out_dir, args.progress),
            ) => res,
        };
        let (status, err_tail) = match result {
            Ok(out) => out,
            Err(err) => {
                let _ = child.kill().await;
                return Err(err);
            }
        };
        if !status.success() {
            return Err(AppError::ProcessFailed {
                tool: "rife-ncnn-vulkan".into(),
                code: status.code(),
                stderr: err_tail,
            });
        }
        Ok(())
    }
}

async fn wait_rife_with_progress(
    child: &mut Child,
    stdout: tokio::process::ChildStdout,
    stderr: tokio::process::ChildStderr,
    monitor: (&Path, Option<RifeProgress<'_>>),
) -> Result<(std::process::ExitStatus, String), AppError> {
    let (out_dir, progress) = monitor;
    let poll = async {
        if let Some(prog) = progress {
            poll_rife_out_dir(out_dir, prog).await;
        }
        std::future::pending::<()>().await
    };
    let work = async { tokio::try_join!(child.wait(), stderr_tail(stdout), stderr_tail(stderr)) };
    tokio::pin!(poll);
    tokio::pin!(work);
    let out = tokio::select! {
        res = &mut work => Some(res.map_err(AppError::Io)?),
        () = &mut poll => None,
    };
    let (status, _, err_tail) =
        out.ok_or_else(|| AppError::InvalidOutput("rife poll ended unexpectedly".into()))?;
    Ok((status, err_tail))
}

async fn poll_rife_out_dir(out_dir: &Path, prog: RifeProgress<'_>) {
    let mut tick = tokio::time::interval(Duration::from_millis(500));
    loop {
        tick.tick().await;
        let dir = out_dir.to_path_buf();
        let count = tokio::task::spawn_blocking(move || count_png_files(&dir))
            .await
            .unwrap_or(0);
        let done = (prog.base_frames + count).min(prog.total_frames);
        let elapsed = prog.started.elapsed().as_secs_f64();
        let fps = if elapsed > 0.25 {
            done as f64 / elapsed
        } else {
            0.0
        };
        let _ = prog.tx.try_send(JobProgress {
            frame: done,
            total_frames: prog.total_frames,
            fps,
            ..JobProgress::default()
        });
    }
}

/// Counts generated `.png` frames inside a RIFE chunk output directory.
pub fn count_png_files(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "png"))
        .count() as u64
}

/// Downsamples an RGB24 frame into a small grayscale buffer for fast scene-cut detection.
pub fn downsample_luma(rgb: &[u8], width: usize, height: usize) -> Vec<u8> {
    const GRID_W: usize = 160;
    const GRID_H: usize = 90;
    if width == 0 || height == 0 || rgb.len() < width * height * 3 {
        return Vec::new();
    }
    let mut gray = Vec::with_capacity(GRID_W * GRID_H);
    for gy in 0..GRID_H {
        let sy = gy * height / GRID_H;
        let row = sy * width;
        for gx in 0..GRID_W {
            let sx = gx * width / GRID_W;
            let idx = (row + sx) * 3;
            let r = u32::from(rgb[idx]);
            let g = u32::from(rgb[idx + 1]);
            let b = u32::from(rgb[idx + 2]);
            let y = (r * 77 + g * 150 + b * 29) >> 8;
            gray.push(y as u8);
        }
    }
    gray
}

/// Writes one raw RGB24 frame as a fast lossless PNG file.
pub fn write_rgb_png(path: &Path, width: u32, height: u32, rgb: &[u8]) -> Result<(), AppError> {
    let file = File::create(path)?;
    let writer = BufWriter::new(file);
    let mut encoder = png::Encoder::new(writer, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut png_writer = encoder
        .write_header()
        .map_err(|err| AppError::InvalidOutput(format!("png header failed: {err}")))?;
    png_writer
        .write_image_data(rgb)
        .map_err(|err| AppError::InvalidOutput(format!("png write failed: {err}")))?;
    Ok(())
}

/// Returns the 1-based `%08d.png` path used by `rife-ncnn-vulkan`.
pub fn frame_png_path(dir: &Path, zero_based_idx: usize) -> std::path::PathBuf {
    dir.join(format!("{:08}.png", zero_based_idx + 1))
}

/// Spawns the continuous FFmpeg rawvideo RGB24 decoder for RIFE input frames.
pub fn spawn_decoder(req: &InterpolateRequest<'_>) -> Result<Child, AppError> {
    let mut cmd = async_command("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error"]);
    if let Some((start_secs, dur_secs)) = req.sample_window {
        let extra_src = ((f64::from(dur_secs) * req.media.fps).ceil() as u64) + 2;
        cmd.args(["-ss", &format!("{start_secs:.6}"), "-i"])
            .arg(req.input)
            .args(["-frames:v", &extra_src.to_string()]);
    } else {
        cmd.arg("-i").arg(req.input);
    }
    cmd.args([
        "-an", "-sn", "-dn", "-f", "rawvideo", "-pix_fmt", "rgb24", "pipe:1",
    ])
    .kill_on_drop(true)
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .map_err(|source| AppError::ProcessSpawn {
        tool: "ffmpeg".into(),
        source,
    })
}

/// Options controlling an `image2pipe` FFmpeg encoder spawned behind RIFE.
pub struct EncoderOptions<'a> {
    pub target_fps: f64,
    pub preset: &'a str,
    pub use_shader_device: bool,
}

/// Spawns the FFmpeg `image2pipe` -> `libplacebo` -> `libx265` encoder muxing original streams.
pub fn spawn_encoder(req: &InterpolateRequest<'_>, target_fps: f64) -> Result<Child, AppError> {
    spawn_encoder_with_options(
        req,
        EncoderOptions {
            target_fps,
            preset: ENCODER_PRESET,
            use_shader_device: true,
        },
    )
}

/// Spawns an `image2pipe` FFmpeg encoder with a configurable x265 preset and Vulkan device option.
pub fn spawn_encoder_with_options(
    req: &InterpolateRequest<'_>,
    opts: EncoderOptions<'_>,
) -> Result<Child, AppError> {
    let mut cmd = if opts.use_shader_device {
        shader_command()
    } else {
        async_command("ffmpeg")
    };
    let fps_str = format!("{:.6}", opts.target_fps);
    let crf_str = req.config.crf.value().to_string();
    cmd.args(["-hide_banner", "-loglevel", "error", "-y"])
        .args(["-f", "image2pipe", "-framerate", &fps_str])
        .args(["-c:v", "png", "-i", "pipe:0"]);
    add_encoder_source_and_window(&mut cmd, req);
    cmd.args([
        "-map", "0:v:0", "-map", "1:a?", "-map", "1:s?", "-map", "1:t?",
    ])
    .args(["-map_metadata", "1", "-map_chapters", "1"])
    .args(["-vf", req.filter_graph, "-c:v", ENCODER_CODEC])
    .args(["-preset", opts.preset, "-crf", &crf_str])
    .args(["-pix_fmt", ENCODER_PIX_FMT])
    .args(["-c:a", "copy", "-c:s", "copy", "-c:t", "copy"])
    .args(["-progress", "pipe:1", "-nostats"])
    .arg(req.output)
    .kill_on_drop(true)
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .map_err(|source| AppError::ProcessSpawn {
        tool: "ffmpeg".into(),
        source,
    })
}

fn add_encoder_source_and_window(cmd: &mut tokio::process::Command, req: &InterpolateRequest<'_>) {
    if let Some((start_secs, dur_secs)) = req.sample_window {
        cmd.args(["-ss", &format!("{start_secs:.6}"), "-i"])
            .arg(req.input)
            .args(["-ss", "0", "-t", &dur_secs.to_string()]);
    } else {
        cmd.arg("-i").arg(req.input);
    }
}

/// Streams FFmpeg `-progress pipe:1` blocks into `tx`.
pub async fn stream_enc_progress(
    stdout: impl AsyncRead + Unpin,
    total_frames: u64,
    tx: mpsc::Sender<JobProgress>,
) -> std::io::Result<()> {
    let mut lines = BufReader::new(stdout).lines();
    let mut current = JobProgress {
        total_frames,
        ..JobProgress::default()
    };
    while let Some(line) = lines.next_line().await? {
        if apply_progress_line(&mut current, &line) {
            let _ = tx.try_send(current.clone());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{downsample_luma, frame_png_path, write_rgb_png};

    #[test]
    fn frame_png_path_is_one_based_eight_digits() {
        let p = frame_png_path(std::path::Path::new("/tmp/x"), 0);
        assert!(p.ends_with("00000001.png"));
        let p2 = frame_png_path(std::path::Path::new("/tmp/x"), 11);
        assert!(p2.ends_with("00000012.png"));
    }

    #[test]
    fn downsample_luma_and_png_write_succeed() {
        let rgb = vec![128u8; 64 * 64 * 3];
        let gray = downsample_luma(&rgb, 64, 64);
        assert_eq!(gray.len(), 160 * 90);
        assert_eq!(gray[0], 128);
        let dir = tempfile::tempdir().expect("tempdir");
        let path = frame_png_path(dir.path(), 0);
        write_rgb_png(&path, 64, 64, &rgb).expect("write png");
        assert!(path.is_file());
    }

    #[test]
    fn count_png_files_counts_only_pngs() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("00000001.png"), b"a").expect("write");
        std::fs::write(dir.path().join("00000002.png"), b"b").expect("write");
        std::fs::write(dir.path().join("notes.txt"), b"c").expect("write");
        assert_eq!(super::count_png_files(dir.path()), 2);
    }
}
