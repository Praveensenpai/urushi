use std::path::Path;

use tokio::sync::{mpsc, watch};

use crate::domain::config::{EncodeConfig, EncodeRequest};
use crate::domain::queue::{JobProgress, JobState, QueueItem};
use crate::error::AppError;
use crate::infra::ffmpeg::{cleanup_part_file, run_ffmpeg_with_progress};
use crate::infra::ffprobe::{probe_media, verify_encoded_output};
use crate::infra::shaders::{build_shader_bundle, shader_cache_dir};

/// Outcome of processing a single batch item.
pub struct JobOutcome {
    pub id: u64,
    pub state: JobState,
    pub duration_secs: f64,
    pub output_bytes: u64,
    pub error_message: Option<String>,
}

/// Processes one queue item atomically: skip-if-done, probe, encode `.part.mkv`, verify, rename.
pub async fn process_queue_item(
    item: &QueueItem,
    config: &EncodeConfig,
    shader_dir: &Path,
    progress_tx: mpsc::Sender<(u64, JobProgress)>,
    cancel_rx: watch::Receiver<bool>,
) -> JobOutcome {
    if config.skip_if_done && item.output_path.is_file() {
        let size = tokio::fs::metadata(&item.output_path)
            .await
            .map(|m| m.len())
            .unwrap_or(0);
        return JobOutcome {
            id: item.id,
            state: JobState::Skipped,
            duration_secs: item.duration_secs,
            output_bytes: size,
            error_message: None,
        };
    }

    match run_atomic_encode(item, config, shader_dir, progress_tx, cancel_rx).await {
        Ok((duration_secs, output_bytes)) => JobOutcome {
            id: item.id,
            state: JobState::Done,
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
    item: &QueueItem,
    config: &EncodeConfig,
    shader_dir: &Path,
    progress_tx: mpsc::Sender<(u64, JobProgress)>,
    cancel_rx: watch::Receiver<bool>,
) -> Result<(f64, u64), AppError> {
    let media = probe_media(&item.input_path).await?;
    let dims = item.resolution.dimensions(media.width, media.height);
    let bundle = build_shader_bundle(shader_dir, item.preset)?;
    let cache = shader_cache_dir();
    let filter = EncodeConfig::libplacebo_filter(dims, &bundle, Some(&cache), "yuv420p10le");

    if let Some(parent) = item.output_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let part_path = EncodeConfig::part_path(&item.output_path);
    cleanup_part_file(&part_path).await;

    let item_cfg = EncodeConfig {
        preset: item.preset,
        crf: item.crf,
        resolution: item.resolution,
        ..config.clone()
    };
    let args = item_cfg.build_encode_args(&EncodeRequest {
        input: &item.input_path,
        output: &part_path,
        filter_graph: &filter,
        sample_window: None,
    });

    let (inner_tx, mut inner_rx) = mpsc::channel::<JobProgress>(16);
    let id = item.id;
    let forward = tokio::spawn(async move {
        while let Some(prog) = inner_rx.recv().await {
            let _ = progress_tx.try_send((id, prog));
        }
    });

    let encode_res =
        run_ffmpeg_with_progress(&args, media.estimated_frames, inner_tx, cancel_rx).await;
    let _ = forward.await;
    if let Err(err) = encode_res {
        cleanup_part_file(&part_path).await;
        return Err(err);
    }

    if let Err(err) = verify_encoded_output(&media, &part_path).await {
        cleanup_part_file(&part_path).await;
        return Err(err);
    }

    let size = tokio::fs::metadata(&part_path).await?.len();
    tokio::fs::rename(&part_path, &item.output_path).await?;
    Ok((media.duration_secs, size))
}
