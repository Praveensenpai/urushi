use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use tokio::sync::{mpsc, watch};

use crate::domain::config::{ENCODER_CODEC, ENCODER_PIX_FMT, EncodeConfig};
use crate::domain::fps::OutputFps;
use crate::domain::motion_test::{MotionTestBundle, MotionVariant};
use crate::domain::queue::JobProgress;
use crate::error::AppError;
use crate::infra::ffmpeg::{cleanup_part_file, run_ffmpeg_with_progress};
use crate::infra::ffprobe::MediaInfo;
use crate::infra::shaders::{build_shader_bundle, shader_cache_dir};
use crate::service::interpolate::{InterpolateRequest, run_rife_pair};
use crate::service::rife_run::RifeRunner;

mod grid;
pub mod label_png;

use grid::{GridRequest, build_compare_grid};

const FAST_TEST_PRESET: &str = "faster";
static RUN_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Input configuration for generating a bounded multi-variant motion comparison clip set.
pub struct MotionTestRequest<'a> {
    pub input: &'a Path,
    pub media: &'a MediaInfo,
    pub config: &'a EncodeConfig,
    pub shader_dir: &'a Path,
    pub start_secs: f64,
    pub duration_secs: u32,
}

/// Progress update emitted during the 10-second motion comparison pipeline.
#[derive(Debug, Clone)]
pub struct MotionProgress {
    pub label: String,
    pub fraction: f32,
}

/// Generates 10s clips for Off/60 fps x No Shaders/Shaders (single RIFE pass) plus a synced grid.
pub async fn run_motion_test(
    req: MotionTestRequest<'_>,
    progress_tx: mpsc::Sender<MotionProgress>,
    cancel_rx: watch::Receiver<bool>,
) -> Result<MotionTestBundle, AppError> {
    let run_dir = next_run_dir();
    tokio::fs::create_dir_all(&run_dir).await?;
    let res = execute_bundle(&req, &run_dir, progress_tx, cancel_rx).await;
    if res.is_err() {
        let _ = tokio::fs::remove_dir_all(&run_dir).await;
    }
    res
}

async fn execute_bundle(
    req: &MotionTestRequest<'_>,
    run_dir: &Path,
    progress_tx: mpsc::Sender<MotionProgress>,
    cancel_rx: watch::Receiver<bool>,
) -> Result<MotionTestBundle, AppError> {
    let (dims, plain_filter, shader_filter) = prepare_filters(req)?;
    let (four_way, fps60_note) = check_rife_capability(req.media.fps);
    let (s1_end, s2_end, s3_end) = if four_way {
        (0.20, 0.40, 0.88)
    } else {
        (0.40, 0.80, 0.80)
    };
    let off_plain = run_dir.join(MotionVariant::OffNoShaders.file_name());
    let off_shader = run_dir.join(MotionVariant::OffShaders.file_name());
    for spec in [
        StageSpec {
            output: &off_plain,
            filter: &plain_filter,
            label: "Encoding Off (no shaders)",
            range: (0.0, s1_end),
        },
        StageSpec {
            output: &off_shader,
            filter: &shader_filter,
            label: "Encoding Off (shaders)",
            range: (s1_end, s2_end),
        },
    ] {
        run_single_stage(req, spec, &progress_tx, cancel_rx.clone()).await?;
    }
    let ctx = BundleCtx {
        run_dir,
        dims,
        plain_filter: &plain_filter,
        shader_filter: &shader_filter,
        four_way,
        ranges: (s2_end, s3_end),
        off_plain: &off_plain,
        off_shader: &off_shader,
    };
    let (fps60_plain, fps60_shader, grid_path) =
        run_interpolation_and_grid(req, ctx, &progress_tx, cancel_rx).await?;
    Ok(MotionTestBundle {
        start_secs: req.start_secs,
        duration_secs: req.duration_secs,
        preset_label: req.config.preset.short_label().to_string(),
        fps60_note,
        off_no_shaders: off_plain,
        off_shaders: off_shader,
        fps60_no_shaders: fps60_plain,
        fps60_shaders: fps60_shader,
        grid: Some(grid_path),
    })
}

fn prepare_filters(req: &MotionTestRequest<'_>) -> Result<((u32, u32), String, String), AppError> {
    let dims = req
        .config
        .resolution
        .dimensions(req.media.width, req.media.height);
    let bundle_path = build_shader_bundle(req.shader_dir, req.config.preset)?;
    let cache = shader_cache_dir();
    let plain = format!(
        "scale={}:{}:flags=bicubic,format={ENCODER_PIX_FMT}",
        dims.0, dims.1
    );
    let shader = EncodeConfig::libplacebo_filter(dims, &bundle_path, Some(&cache), ENCODER_PIX_FMT);
    Ok((dims, plain, shader))
}

struct BundleCtx<'a> {
    run_dir: &'a Path,
    dims: (u32, u32),
    plain_filter: &'a str,
    shader_filter: &'a str,
    four_way: bool,
    ranges: (f32, f32),
    off_plain: &'a Path,
    off_shader: &'a Path,
}

async fn run_interpolation_and_grid(
    req: &MotionTestRequest<'_>,
    ctx: BundleCtx<'_>,
    progress_tx: &mpsc::Sender<MotionProgress>,
    cancel_rx: watch::Receiver<bool>,
) -> Result<(Option<PathBuf>, Option<PathBuf>, PathBuf), AppError> {
    let (s2_end, s3_end) = ctx.ranges;
    let (fps60_plain, fps60_shader) = if ctx.four_way {
        let p60 = ctx.run_dir.join(MotionVariant::Fps60NoShaders.file_name());
        let s60 = ctx.run_dir.join(MotionVariant::Fps60Shaders.file_name());
        run_rife_stage(
            req,
            (&p60, ctx.plain_filter),
            (&s60, ctx.shader_filter),
            (s2_end, s3_end),
            progress_tx,
            cancel_rx.clone(),
        )
        .await?;
        (Some(p60), Some(s60))
    } else {
        (None, None)
    };
    let grid_label = if ctx.four_way {
        "Building 2x2 compare grid…"
    } else {
        "Building 1x2 compare grid…"
    };
    let _ = progress_tx.try_send(MotionProgress {
        label: grid_label.into(),
        fraction: s3_end,
    });
    let grid_path = ctx.run_dir.join(MotionVariant::Grid.file_name());
    let grid_fps = if ctx.four_way { 60.0 } else { req.media.fps };
    build_compare_grid(
        GridRequest {
            output: &grid_path,
            target_dims: ctx.dims,
            fps: grid_fps,
            off_no_shaders: ctx.off_plain,
            off_shaders: ctx.off_shader,
            fps60_pair: fps60_plain.as_deref().zip(fps60_shader.as_deref()),
        },
        cancel_rx,
    )
    .await?;
    Ok((fps60_plain, fps60_shader, grid_path))
}

fn check_rife_capability(source_fps: f64) -> (bool, String) {
    if !OutputFps::Fps60.needs_interpolation(source_fps) {
        return (false, "source is already >= 60 fps".into());
    }
    match RifeRunner::discover() {
        Ok(_) => (true, String::new()),
        Err(_) => (false, "RIFE not installed".into()),
    }
}

struct StageSpec<'a> {
    output: &'a Path,
    filter: &'a str,
    label: &'static str,
    range: (f32, f32),
}

async fn run_single_stage(
    req: &MotionTestRequest<'_>,
    spec: StageSpec<'_>,
    outer_tx: &mpsc::Sender<MotionProgress>,
    cancel_rx: watch::Receiver<bool>,
) -> Result<(), AppError> {
    let part = EncodeConfig::part_path(spec.output);
    let args = build_fast_args(req, &part, spec.filter);
    let available = (req.media.duration_secs - req.start_secs).max(0.0);
    let len = f64::from(req.duration_secs).min(available);
    let total_frames = (len * req.media.fps).round().max(1.0) as u64;
    let res = forward_progress(
        outer_tx,
        spec.label,
        spec.range,
        req.media.duration_secs,
        |inner_tx| run_ffmpeg_with_progress(&args, total_frames, inner_tx, cancel_rx),
    )
    .await;
    if let Err(err) = res {
        cleanup_part_file(&part).await;
        return Err(err);
    }
    tokio::fs::rename(&part, spec.output).await?;
    Ok(())
}

async fn run_rife_stage(
    req: &MotionTestRequest<'_>,
    plain: (&Path, &str),
    shader: (&Path, &str),
    range: (f32, f32),
    outer_tx: &mpsc::Sender<MotionProgress>,
    cancel_rx: watch::Receiver<bool>,
) -> Result<(), AppError> {
    let mut cfg = req.config.clone();
    cfg.output_fps = OutputFps::Fps60;
    let plain_part = EncodeConfig::part_path(plain.0);
    let shader_part = EncodeConfig::part_path(shader.0);
    let window = Some((req.start_secs, req.duration_secs));
    let plain_req = InterpolateRequest {
        input: req.input,
        output: &plain_part,
        media: req.media,
        config: &cfg,
        filter_graph: plain.1,
        sample_window: window,
    };
    let shader_req = InterpolateRequest {
        input: req.input,
        output: &shader_part,
        media: req.media,
        config: &cfg,
        filter_graph: shader.1,
        sample_window: window,
    };
    let res = forward_progress(
        outer_tx,
        "Running RIFE 60 fps (both)",
        range,
        f64::from(req.duration_secs),
        |inner_tx| {
            run_rife_pair(
                &plain_req,
                &shader_req,
                FAST_TEST_PRESET,
                inner_tx,
                cancel_rx,
            )
        },
    )
    .await;
    if let Err(err) = res {
        cleanup_part_file(&plain_part).await;
        cleanup_part_file(&shader_part).await;
        return Err(err);
    }
    tokio::fs::rename(&plain_part, plain.0).await?;
    tokio::fs::rename(&shader_part, shader.0).await?;
    Ok(())
}

async fn forward_progress<F, Fut>(
    outer_tx: &mpsc::Sender<MotionProgress>,
    label: &str,
    range: (f32, f32),
    dur_secs: f64,
    work: F,
) -> Result<(), AppError>
where
    F: FnOnce(mpsc::Sender<JobProgress>) -> Fut,
    Fut: std::future::Future<Output = Result<(), AppError>>,
{
    let (inner_tx, mut inner_rx) = mpsc::channel::<JobProgress>(16);
    let tx_clone = outer_tx.clone();
    let label_owned = label.to_owned();
    let span = (range.1 - range.0).max(0.0);
    let fwd = tokio::spawn(async move {
        let _ = tx_clone.try_send(MotionProgress {
            label: format!("{label_owned}…"),
            fraction: range.0,
        });
        while let Some(prog) = inner_rx.recv().await {
            let local = prog.fraction(dur_secs);
            let msg = if prog.frame == 0 {
                format!("{label_owned}…")
            } else {
                let eta = prog
                    .eta_secs(dur_secs)
                    .map(|s| format!(" · ~{} left", crate::domain::format::format_duration(s)))
                    .unwrap_or_default();
                format!(
                    "{label_owned} · {}/{} · {:.0}% ({:.1} fps){eta}",
                    prog.frame,
                    prog.total_frames,
                    local * 100.0,
                    prog.fps
                )
            };
            let _ = tx_clone.try_send(MotionProgress {
                label: msg,
                fraction: (range.0 + local * span).clamp(0.0, 1.0),
            });
        }
    });
    let res = work(inner_tx).await;
    let _ = fwd.await;
    res
}

fn build_fast_args(req: &MotionTestRequest<'_>, output: &Path, filter: &str) -> Vec<String> {
    vec![
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-y".into(),
        "-ss".into(),
        format!("{:.6}", req.start_secs),
        "-i".into(),
        req.input.to_string_lossy().into_owned(),
        "-ss".into(),
        "0".into(),
        "-t".into(),
        req.duration_secs.to_string(),
        "-map".into(),
        "0:v:0".into(),
        "-map".into(),
        "0:a?".into(),
        "-vf".into(),
        filter.to_string(),
        "-c:v".into(),
        ENCODER_CODEC.into(),
        "-preset".into(),
        FAST_TEST_PRESET.into(),
        "-crf".into(),
        req.config.crf.value().to_string(),
        "-pix_fmt".into(),
        ENCODER_PIX_FMT.into(),
        "-c:a".into(),
        "copy".into(),
        "-progress".into(),
        "pipe:1".into(),
        "-nostats".into(),
        output.to_string_lossy().into_owned(),
    ]
}

fn next_run_dir() -> PathBuf {
    let id = RUN_COUNTER.fetch_add(1, Ordering::Relaxed) + 1;
    dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("urushi")
        .join("samples")
        .join(format!("motion_{}_{}", std::process::id(), id))
}
