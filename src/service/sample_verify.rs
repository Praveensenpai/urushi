use std::path::Path;
use std::time::Instant;

use tokio::sync::{mpsc, watch};

use crate::domain::config::{EncodeConfig, EncodeRequest};
use crate::domain::queue::{JobProgress, SampleEstimate, SampleMeasurement};
use crate::error::AppError;
use crate::infra::ffmpeg::{cleanup_part_file, run_ffmpeg_with_progress};
use crate::infra::ffprobe::{MediaInfo, probe_media};
use crate::infra::shaders::{build_shader_bundle, shader_cache_dir};
use crate::service::interpolate::{InterpolateRequest, run_rife_encode};

/// Parameters for running a bounded live sample encode at the current timestamp.
pub struct SampleRequest<'a> {
    pub input: &'a Path,
    pub media: &'a MediaInfo,
    pub config: &'a EncodeConfig,
    pub shader_dir: &'a Path,
    pub start_secs: f64,
    pub duration_secs: u32,
}

/// Encodes a real 5s / 10s sample clip and returns measured throughput and size estimates.
pub async fn run_sample_verify(
    req: SampleRequest<'_>,
    progress_tx: mpsc::Sender<JobProgress>,
    mut cancel_rx: watch::Receiver<bool>,
) -> Result<SampleEstimate, AppError> {
    let dims = req
        .config
        .resolution
        .dimensions(req.media.width, req.media.height);
    let bundle = build_shader_bundle(req.shader_dir, req.config.preset)?;
    let cache = shader_cache_dir();
    let filter = EncodeConfig::libplacebo_filter(dims, &bundle, Some(&cache), "yuv420p10le");

    let sample_path = sample_path();
    if let Some(parent) = sample_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let part_path = EncodeConfig::part_path(&sample_path);
    let effective_fps = req.config.output_fps.effective_fps(req.media.fps);
    let started = Instant::now();
    if let Err(err) =
        execute_sample_encode(&req, (&part_path, &filter), progress_tx, cancel_rx.clone()).await
    {
        cleanup_part_file(&part_path).await;
        return Err(err);
    }
    let wall_secs = started.elapsed().as_secs_f64();
    let measured = tokio::select! {
        biased;
        _ = cancel_rx.wait_for(|stop| *stop) => Err(AppError::Cancelled),
        result = probe_media(&part_path) => result,
    };
    let media = match measured {
        Ok(media) => media,
        Err(err) => {
            cleanup_part_file(&part_path).await;
            return Err(err);
        }
    };
    let meta = tokio::fs::metadata(&part_path).await?;
    tokio::fs::rename(&part_path, &sample_path).await?;
    Ok(SampleEstimate::from_measurement(SampleMeasurement {
        start_secs: req.start_secs,
        requested_secs: req.duration_secs,
        actual_duration_secs: media.duration_secs,
        wall_secs,
        output_bytes: meta.len(),
        source_fps: effective_fps,
        sample_path,
    }))
}

async fn execute_sample_encode(
    req: &SampleRequest<'_>,
    paths: (&Path, &str),
    progress_tx: mpsc::Sender<JobProgress>,
    cancel_rx: watch::Receiver<bool>,
) -> Result<(), AppError> {
    let (part_path, filter) = paths;
    if req.config.output_fps.needs_interpolation(req.media.fps) {
        let interp = InterpolateRequest {
            input: req.input,
            output: part_path,
            media: req.media,
            config: req.config,
            filter_graph: filter,
            sample_window: Some((req.start_secs, req.duration_secs)),
        };
        return run_rife_encode(&interp, progress_tx, cancel_rx).await;
    }
    let args = req.config.build_encode_args(&EncodeRequest {
        input: req.input,
        output: part_path,
        filter_graph: filter,
        sample_window: Some((req.start_secs, req.duration_secs)),
    });
    let available = (req.media.duration_secs - req.start_secs).max(0.0);
    let length = f64::from(req.duration_secs).min(available);
    let total_frames = (length * req.media.fps).round() as u64;
    run_ffmpeg_with_progress(&args, total_frames, progress_tx, cancel_rx).await
}

pub fn sample_path() -> std::path::PathBuf {
    let sample_dir = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("urushi")
        .join("samples");
    sample_dir.join(format!("sample_{}.mkv", std::process::id()))
}
