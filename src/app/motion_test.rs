use std::time::{Duration, Instant};

use slint::{SharedString, Weak};
use tokio::sync::{mpsc, watch};

use crate::MainWindow;
use crate::app::SharedState;
use crate::app::ui_sync::{refresh_batch_on_ui, refresh_inspector_on_ui};
use crate::domain::motion_test::{MotionTestBundle, MotionVariant};
use crate::error::AppError;
use crate::infra::preview::play_video_loop;
use crate::service::motion_test::{MotionProgress, MotionTestRequest, run_motion_test};

pub fn start(weak: Weak<MainWindow>, state: SharedState, seconds: u32) {
    let Ok(mut guard) = state.lock() else { return };
    if guard.batch_cancel_tx.is_some()
        || guard.sample_cancel.is_some()
        || guard.motion_cancel.is_some()
        || !guard.probe.ready_for_baking()
        || !guard.probe.preset_available(guard.config.preset)
    {
        return;
    }
    let (Some(input), Some(media), Some(shader_dir)) = (
        guard.active_file.clone(),
        guard.active_media.clone(),
        guard.probe.shader_dir.clone(),
    ) else {
        return;
    };
    let config = guard.config.clone();
    let latest_start = (media.duration_secs - f64::from(seconds)).max(0.0);
    let start_secs = guard
        .timestamp_secs
        .min(media.frame_timestamp(latest_start));
    let (cancel_tx, cancel_rx) = watch::channel(false);
    guard.motion_cancel = Some(cancel_tx);
    let rt = guard.rt.clone();
    drop(guard);

    let _ = weak.upgrade_in_event_loop(|ui| {
        ui.set_motion_running(true);
        ui.set_sample_status("Preparing 10s motion test…".into());
        ui.set_sample_fraction(0.0);
    });
    refresh_motion_on_ui(&weak, &state);
    refresh_inspector_on_ui(&weak, &state);
    refresh_batch_on_ui(&weak, &state);
    rt.spawn(async move {
        let req = MotionTestRequest {
            input: &input,
            media: &media,
            config: &config,
            shader_dir: &shader_dir,
            start_secs,
            duration_secs: seconds,
        };
        let result = drive_test(&weak, req, cancel_rx).await;
        finish(weak, state, result);
    });
}

async fn drive_test(
    weak: &Weak<MainWindow>,
    req: MotionTestRequest<'_>,
    cancel_rx: watch::Receiver<bool>,
) -> Result<MotionTestBundle, AppError> {
    let (tx, mut rx) = mpsc::channel::<MotionProgress>(32);
    let started = Instant::now();
    let mut clock = tokio::time::interval(Duration::from_millis(400));
    let mut current = MotionProgress {
        label: "Preparing 10s motion test…".into(),
        fraction: 0.0,
    };
    let job = run_motion_test(req, tx, cancel_rx);
    tokio::pin!(job);
    loop {
        tokio::select! {
            result = &mut job => return result,
            update = rx.recv() => {
                if let Some(next) = update {
                    current = next;
                }
            }
            _ = clock.tick() => {
                let elapsed = started.elapsed().as_secs();
                let label = format!("{} · {elapsed}s elapsed", current.label);
                let frac = current.fraction;
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.set_sample_status(label.into());
                    ui.set_sample_fraction(frac);
                });
            }
        }
    }
}

fn finish(weak: Weak<MainWindow>, state: SharedState, result: Result<MotionTestBundle, AppError>) {
    let Ok(mut guard) = state.lock() else { return };
    let Some(cancel) = guard.motion_cancel.take() else {
        return;
    };
    let status = match result {
        _ if *cancel.borrow() => "10s motion test cancelled".to_owned(),
        Ok(bundle) => {
            if let Some(old) = guard.motion_test.take() {
                cleanup_bundle_dir(&old);
            }
            let summary = bundle.summary();
            guard.motion_test = Some(bundle);
            summary
        }
        Err(err) => format!("10s motion test failed · {err}"),
    };
    drop(guard);
    let _ = weak.upgrade_in_event_loop(move |ui| {
        ui.set_motion_running(false);
        ui.set_sample_status(status.into());
        ui.set_sample_fraction(0.0);
    });
    refresh_motion_on_ui(&weak, &state);
    refresh_inspector_on_ui(&weak, &state);
    refresh_batch_on_ui(&weak, &state);
}

pub fn play_variant(weak: &Weak<MainWindow>, state: &SharedState, index: usize) {
    let Some(variant) = MotionVariant::from_index(index) else {
        return;
    };
    let path = {
        let Ok(guard) = state.lock() else { return };
        let Some(bundle) = guard.motion_test.as_ref() else {
            return;
        };
        bundle.path_for(variant).map(std::path::Path::to_path_buf)
    };
    let Some(path) = path else { return };
    if let Err(err) = play_video_loop(&path) {
        let msg = SharedString::from(err.to_string());
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.set_preview_error(msg);
        });
    }
}

pub fn refresh_motion_on_ui(weak: &Weak<MainWindow>, state: &SharedState) {
    let Ok(guard) = state.lock() else { return };
    let running = guard.motion_cancel.is_some();
    let (has_bundle, has_60, grid_label, summary) = match guard.motion_test.as_ref() {
        Some(bundle) => (
            true,
            bundle.has_60fps(),
            SharedString::from(bundle.grid_label()),
            SharedString::from(bundle.summary()),
        ),
        None => (
            false,
            false,
            SharedString::from("PLAY 2x2"),
            SharedString::from("Compare Off vs 60 fps & shaders (10s)."),
        ),
    };
    let _ = weak.upgrade_in_event_loop(move |ui| {
        ui.set_motion_running(running);
        ui.set_has_motion_test(has_bundle);
        ui.set_motion_has_60fps(has_60);
        ui.set_motion_grid_label(grid_label);
        ui.set_motion_summary(summary);
    });
}

pub fn cleanup_bundle_dir(bundle: &MotionTestBundle) {
    if let Some(parent) = bundle.off_no_shaders.parent() {
        let _ = std::fs::remove_dir_all(parent);
    }
}
