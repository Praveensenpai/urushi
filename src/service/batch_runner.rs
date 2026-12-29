use std::path::Path;

use tokio::sync::{mpsc, watch};

use crate::domain::config::{EncodeConfig, EncodeRequest};
use crate::domain::queue::{JobProgress, JobState, QueueItem};
use crate::error::AppError;
use crate::infra::ffmpeg::run_ffmpeg_with_progress;
use crate::infra::ffprobe::{probe_media, verify_encoded_output};
use crate::infra::shaders::{build_shader_bundle, shader_cache_dir};
use crate::service::interpolate::{InterpolateRequest, run_rife_encode};

/// Outcome of processing a single batch item.
pub struct JobOutcome {
    pub id: u64,
    pub state: JobState,
    pub duration_secs: f64,
    pub output_bytes: u64,
    pub error_message: Option<String>,
}

/// Job settings captured when the batch starts.
pub struct BatchJob<'a> {
    pub item: &'a QueueItem,
    pub config: &'a EncodeConfig,
    pub shader_dir: &'a Path,
}

pub async fn process_queue_item(
    job: BatchJob<'_>,
    progress_tx: mpsc::Sender<(u64, JobProgress)>,
    mut cancel_rx: watch::Receiver<bool>,
) -> JobOutcome {
    let item = job.item;
    let encode_cancel = cancel_rx.clone();
    let result = tokio::select! {
        biased;
        _ = cancel_rx.wait_for(|stop| *stop) => Err(AppError::Cancelled),
        result = run_atomic_encode(job, progress_tx, encode_cancel) => result,
    };
    match result {
        Ok((state, duration_secs, output_bytes)) => JobOutcome {
            id: item.id,
            state,
            duration_secs,
            output_bytes,
            error_message: None,
        },
        Err(AppError::Cancelled) => JobOutcome {
            id: item.id,
            state: JobState::Cancelled,
            duration_secs: item.duration_secs,
            output_bytes: 0,
            error_message: Some("cancelled by user".to_string()),
        },
        Err(err) => JobOutcome {
            id: item.id,
            state: JobState::Failed,
            duration_secs: item.duration_secs,
            output_bytes: 0,
            error_message: Some(err.to_string()),
        },
    }
}

async fn run_atomic_encode(
    job: BatchJob<'_>,
    progress_tx: mpsc::Sender<(u64, JobProgress)>,
    cancel_rx: watch::Receiver<bool>,
) -> Result<(JobState, f64, u64), AppError> {
    let BatchJob {
        item,
        config,
        shader_dir,
    } = job;
    let media = probe_media(&item.input_path).await?;
    let dims = item.resolution.dimensions(media.width, media.height);
    let expected_fps = item
        .output_fps
        .needs_interpolation(media.fps)
        .then(|| item.output_fps.effective_fps(media.fps));
    if config.skip_if_done && item.output_path.try_exists()? {
        let existing = verify_encoded_output(&media, &item.output_path, dims, expected_fps).await
            .map_err(|_| AppError::InvalidOutput(
                "Existing file failed checks. Choose another output folder or move the file and retry.".into()
            ))?;
        return Ok((
            JobState::Skipped,
            media.duration_secs,
            existing.file_size_bytes,
        ));
    }
    let bundle = build_shader_bundle(shader_dir, item.preset)?;
    let cache = shader_cache_dir();
    let filter = EncodeConfig::libplacebo_filter(dims, &bundle, Some(&cache), "yuv420p10le");

    let part = create_partial(&item.output_path).await?;
    let item_cfg = EncodeConfig {
        preset: item.preset,
        crf: item.crf,
        resolution: item.resolution,
        output_fps: item.output_fps,
        ..config.clone()
    };
    encode(
        item,
        &media,
        (&item_cfg, part.path(), &filter),
        (progress_tx, cancel_rx),
    )
    .await?;
    let output = verify_encoded_output(&media, part.path(), dims, expected_fps).await?;
    if config.skip_if_done {
        part.persist_noclobber(&item.output_path)
    } else {
        part.persist(&item.output_path)
    }
    .map_err(|err| err.error)?;
    Ok((JobState::Done, media.duration_secs, output.file_size_bytes))
}

async fn create_partial(output: &Path) -> Result<tempfile::NamedTempFile, AppError> {
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    tokio::fs::create_dir_all(parent).await?;
    let part = tempfile::Builder::new()
        .prefix(".urushi-")
        .suffix(".part.mkv")
        .tempfile_in(parent)?;
    Ok(part)
}

async fn encode(
    item: &QueueItem,
    media: &crate::infra::ffprobe::MediaInfo,
    target: (&EncodeConfig, &Path, &str),
    channels: (mpsc::Sender<(u64, JobProgress)>, watch::Receiver<bool>),
) -> Result<(), AppError> {
    let (item_cfg, part_path, filter) = target;
    let (progress_tx, cancel_rx) = channels;
    let (tx, mut rx) = mpsc::channel(16);
    let forward = async {
        while let Some(prog) = rx.recv().await {
            let _ = progress_tx.try_send((item.id, prog));
        }
    };
    if item_cfg.output_fps.needs_interpolation(media.fps) {
        let req = InterpolateRequest {
            input: &item.input_path,
            output: part_path,
            media,
            config: item_cfg,
            filter_graph: filter,
            sample_window: None,
        };
        let (res, ()) = tokio::join!(run_rife_encode(&req, tx, cancel_rx), forward);
        res
    } else {
        let args = item_cfg.build_encode_args(&EncodeRequest {
            input: &item.input_path,
            output: part_path,
            filter_graph: filter,
            sample_window: None,
        });
        let (res, ()) = tokio::join!(
            run_ffmpeg_with_progress(&args, media.estimated_frames, tx, cancel_rx),
            forward
        );
        res
    }
}
