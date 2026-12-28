use std::path::PathBuf;
use std::sync::Arc;

use slint::{SharedString, Weak};
use tokio::sync::{mpsc, watch};

use crate::MainWindow;
use crate::app::SharedState;
use crate::app::ui_sync::{
    apply_probe_to_ui, frame_to_image, refresh_batch_on_ui, refresh_inspector_on_ui, sync_timeline,
};
use crate::domain::queue::{JobProgress, JobState, QueueItem};
use crate::infra::ffprobe::probe_media;
use crate::infra::probe::run_preflight;
use crate::infra::storage::save_queue;
use crate::service::batch_runner::process_queue_item;
use crate::service::preview_coord::PairRequest;
use crate::service::sample_verify::{SampleRequest, run_sample_verify};

pub fn trigger_preflight(
    weak: Weak<MainWindow>,
    state: SharedState,
    initial_file: Option<PathBuf>,
    auto_verify: Option<u32>,
) {
    let Ok(guard) = state.lock() else { return };
    let rt = guard.rt.clone();
    let shader_override = guard.config.shader_dir_override.clone();
    drop(guard);

    let _ = weak.upgrade_in_event_loop(|ui| ui.set_probing(true));
    rt.spawn(async move {
        let report = run_preflight(shader_override.as_deref()).await;
        if let Ok(mut guard) = state.lock() {
            guard.probe = report.clone();
        }
        let ui_weak = weak.clone();
        let st_copy = Arc::clone(&state);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            apply_probe_to_ui(&ui, &report);
            refresh_inspector_on_ui(&ui_weak, &st_copy);
            if let Some(path) = initial_file {
                load_active_file(ui_weak, st_copy, path);
            }
        });
        if let Some(secs) = auto_verify {
            tokio::time::sleep(std::time::Duration::from_millis(800)).await;
            trigger_sample_verify(weak, state, secs);
        }
    });
}

pub fn load_active_file(weak: Weak<MainWindow>, state: SharedState, path: PathBuf) {
    let Ok(guard) = state.lock() else { return };
    let rt = guard.rt.clone();
    drop(guard);

    rt.spawn(async move {
        let media = probe_media(&path).await;
        let Ok(mut guard) = state.lock() else { return };
        match media {
            Ok(info) => {
                guard.active_file = Some(path.clone());
                if guard.timestamp_secs > info.duration_secs {
                    guard.timestamp_secs = (info.duration_secs * 0.25).max(0.0);
                }
                guard.active_media = Some(info);
                guard.sample = None;
                guard.right_is_sample = false;
                let file_name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                drop(guard);
                let weak_ui = weak.clone();
                let st_ui = Arc::clone(&state);
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.set_active_file_name(SharedString::from(file_name));
                    ui.set_preview_error(SharedString::default());
                    sync_timeline(&weak_ui, &st_ui);
                    refresh_inspector_on_ui(&weak_ui, &st_ui);
                });
                trigger_preview(weak, state);
            }
            Err(err) => {
                let msg = SharedString::from(err.to_string());
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.set_preview_error(msg);
                });
            }
        }
    });
}

pub fn trigger_preview(weak: Weak<MainWindow>, state: SharedState) {
    let (rt, coord, generation, req) = {
        let Ok(guard) = state.lock() else { return };
        let Some(input) = guard.active_file.clone() else {
            return;
        };
        let Some(media) = guard.active_media.as_ref() else {
            return;
        };
        let dims = guard
            .config
            .resolution
            .dimensions(media.width, media.height);
        let generation = guard.preview_coord.next_generation();
        let req = PairRequest {
            input,
            timestamp_secs: guard.timestamp_secs,
            dims,
            left_slot: guard.left_slot,
            right_slot: guard.right_slot(),
            shader_dir: guard.probe.shader_dir.clone(),
            sample_path: guard.sample.as_ref().map(|s| s.sample_path.clone()),
            sample_start_secs: guard.sample.as_ref().map(|s| s.start_secs).unwrap_or(0.0),
        };
        (
            guard.rt.clone(),
            guard.preview_coord.clone(),
            generation,
            req,
        )
    };

    let _ = weak.upgrade_in_event_loop(|ui| ui.set_loading_preview(true));
    rt.spawn(async move {
        let Some(pair) = coord.render_pair(req, generation).await else {
            return;
        };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.set_loading_preview(false);
            let mut err_msg = String::new();
            match pair.left {
                Ok(frame) => ui.set_left_image(frame_to_image(frame)),
                Err(err) => err_msg = format!("Left: {err}"),
            }
            match pair.right {
                Ok(frame) => ui.set_right_image(frame_to_image(frame)),
                Err(err) => err_msg = format!("Right: {err}"),
            }
            ui.set_has_frame(true);
            ui.set_preview_error(SharedString::from(err_msg));
        });
    });
}

pub fn trigger_sample_verify(weak: Weak<MainWindow>, state: SharedState, duration_secs: u32) {
    let Some(ctx) = capture_sample_ctx(&state) else {
        return;
    };
    let _ = weak.upgrade_in_event_loop(|ui| ui.set_sample_running(true));
    ctx.rt.spawn(async move {
        let (prog_tx, _prog_rx) = mpsc::channel(16);
        let (_cancel_tx, cancel_rx) = watch::channel(false);
        let res = run_sample_verify(
            SampleRequest {
                input: &ctx.input,
                media: &ctx.media,
                config: &ctx.config,
                shader_dir: &ctx.shader_dir,
                start_secs: ctx.start_secs,
                duration_secs,
            },
            prog_tx,
            cancel_rx,
        )
        .await;
        handle_sample_result(weak, state, res);
    });
}

struct SampleCtx {
    rt: tokio::runtime::Handle,
    input: PathBuf,
    media: crate::infra::ffprobe::MediaInfo,
    config: crate::domain::config::EncodeConfig,
    shader_dir: PathBuf,
    start_secs: f64,
}

fn capture_sample_ctx(state: &SharedState) -> Option<SampleCtx> {
    let guard = state.lock().ok()?;
    Some(SampleCtx {
        rt: guard.rt.clone(),
        input: guard.active_file.clone()?,
        media: guard.active_media.clone()?,
        config: guard.config.clone(),
        shader_dir: guard.probe.shader_dir.clone()?,
        start_secs: guard.timestamp_secs,
    })
}

fn handle_sample_result(
    weak: Weak<MainWindow>,
    state: SharedState,
    res: Result<crate::domain::queue::SampleEstimate, crate::error::AppError>,
) {
    let weak_ui = weak.clone();
    let st_ui = Arc::clone(&state);
    match res {
        Ok(est) => {
            if let Ok(mut guard) = state.lock() {
                guard.sample = Some(est);
                guard.right_is_sample = true;
            }
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_sample_running(false);
                refresh_inspector_on_ui(&weak_ui, &st_ui);
            });
            trigger_preview(weak, state);
        }
        Err(err) => {
            let msg = SharedString::from(format!("Sample verify failed: {err}"));
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_sample_running(false);
                ui.set_preview_error(msg);
            });
        }
    }
}

pub fn trigger_batch_run(weak: Weak<MainWindow>, state: SharedState) {
    let Some(ctx) = prepare_batch_ctx(&state) else {
        return;
    };
    refresh_batch_on_ui(&weak, &state);
    let rt = ctx.rt.clone();
    rt.spawn(async move {
        execute_batch(weak, state, ctx).await;
    });
}

struct BatchCtx {
    rt: tokio::runtime::Handle,
    items: Vec<QueueItem>,
    config: crate::domain::config::EncodeConfig,
    shader_dir: PathBuf,
    cancel_rx: watch::Receiver<bool>,
}

fn prepare_batch_ctx(state: &SharedState) -> Option<BatchCtx> {
    let mut guard = state.lock().ok()?;
    if guard.batch_cancel_tx.is_some() {
        return None;
    }
    let shader_dir = guard.probe.shader_dir.clone()?;
    let (tx, cancel_rx) = watch::channel(false);
    guard.batch_cancel_tx = Some(tx);
    let items = guard
        .queue
        .iter()
        .filter(|q| q.state == JobState::Pending)
        .cloned()
        .collect();
    Some(BatchCtx {
        rt: guard.rt.clone(),
        items,
        config: guard.config.clone(),
        shader_dir,
        cancel_rx,
    })
}

async fn execute_batch(weak: Weak<MainWindow>, state: SharedState, ctx: BatchCtx) {
    let (prog_tx, mut prog_rx) = mpsc::channel::<(u64, JobProgress)>(32);
    let weak_prog = weak.clone();
    let st_prog = Arc::clone(&state);
    let fwd = tokio::spawn(async move {
        while let Some((id, prog)) = prog_rx.recv().await {
            if let Ok(mut guard) = st_prog.lock()
                && let Some(row) = guard.queue.iter_mut().find(|q| q.id == id)
            {
                row.state = JobState::Encoding;
                row.progress = prog;
            }
            refresh_batch_on_ui(&weak_prog, &st_prog);
        }
    });

    for item in ctx.items {
        if *ctx.cancel_rx.borrow() {
            break;
        }
        let outcome = process_queue_item(
            &item,
            &ctx.config,
            &ctx.shader_dir,
            prog_tx.clone(),
            ctx.cancel_rx.clone(),
        )
        .await;
        record_outcome(&state, outcome);
        refresh_batch_on_ui(&weak, &state);
    }

    drop(prog_tx);
    let _ = fwd.await;
    if let Ok(mut guard) = state.lock() {
        guard.batch_cancel_tx = None;
    }
    refresh_batch_on_ui(&weak, &state);
}

fn record_outcome(state: &SharedState, outcome: crate::service::batch_runner::JobOutcome) {
    if let Ok(mut guard) = state.lock()
        && let Some(row) = guard.queue.iter_mut().find(|q| q.id == outcome.id)
    {
        row.state = outcome.state;
        row.duration_secs = outcome.duration_secs;
        row.progress.out_size_bytes = outcome.output_bytes;
        row.error_message = outcome.error_message;
        let _ = save_queue(&guard.queue);
    }
}
