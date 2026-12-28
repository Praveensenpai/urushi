use std::path::Path;
use std::time::Instant;

use tokio::sync::{mpsc, watch};

use crate::domain::config::{EncodeConfig, EncodeRequest};
use crate::domain::queue::{JobProgress, SampleEstimate, SampleMeasurement};
use crate::error::AppError;
use crate::infra::ffmpeg::{cleanup_part_file, run_ffmpeg_with_progress};
use crate::infra::ffprobe::{MediaInfo, probe_media};
use crate::infra::shaders::{build_shader_bundle, shader_cache_dir};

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
    cancel_rx: watch::Receiver<bool>,
) -> Result<SampleEstimate, AppError> {
    let dims = req
        .config
        .resolution
        .dimensions(req.media.width, req.media.height);
    let bundle = build_shader_bundle(req.shader_dir, req.config.preset)?;
    let cache = shader_cache_dir();
    let filter = EncodeConfig::libplacebo_filter(dims, &bundle, Some(&cache), "yuv420p10le");

    let sample_dir = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("urushi")
        .join("samples");
    tokio::fs::create_dir_all(&sample_dir).await?;
    let sample_path = sample_dir.join(format!(
        "sample_m{}_crf{}_{}s.mkv",
        req.config.preset.index() + 1,
        req.config.crf.value(),
        req.duration_secs
    ));
    let part_path = EncodeConfig::part_path(&sample_path);

    let args = req.config.build_encode_args(&EncodeRequest {
        input: req.input,
        output: &part_path,
        filter_graph: &filter,
        sample_window: Some((req.start_secs, req.duration_secs)),
    });

    let total_frames = (f64::from(req.duration_secs) * req.media.fps.max(1.0)).round() as u64;
    let started = Instant::now();
    let run = run_ffmpeg_with_progress(&args, total_frames, progress_tx, cancel_rx).await;
    if let Err(err) = run {
        cleanup_part_file(&part_path).await;
        return Err(err);
    }

    let wall_secs = started.elapsed().as_secs_f64();
    let meta = tokio::fs::metadata(&part_path).await?;
    tokio::fs::rename(&part_path, &sample_path).await?;

    let actual_duration_secs = probe_media(&sample_path)
        .await
        .map(|m| m.duration_secs)
        .unwrap_or_else(|_| f64::from(req.duration_secs));

    Ok(SampleEstimate::from_measurement(SampleMeasurement {
        start_secs: req.start_secs,
        requested_secs: req.duration_secs,
        actual_duration_secs,
        wall_secs,
        output_bytes: meta.len(),
        source_fps: req.media.fps,
        sample_path,
    }))
}
