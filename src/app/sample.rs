use super::{
    tasks::trigger_preview,
    ui_sync::{refresh_batch_on_ui, refresh_inspector_on_ui},
};
use crate::service::sample_verify::{SampleRequest, run_sample_verify};
use crate::{
    MainWindow,
    app::SharedState,
    domain::queue::{JobProgress, SampleEstimate},
    error::AppError,
};
use slint::Weak;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch};

pub fn start(weak: Weak<MainWindow>, state: SharedState, seconds: u32) {
    let Ok(mut guard) = state.lock() else { return };
    if guard.batch_cancel_tx.is_some()
        || guard.sample_cancel.is_some()
        || guard.motion_cancel.is_some()
        || !guard.probe.ready_for_baking()
        || !guard.probe.preset_available(guard.config.preset)
        || !guard.probe.ready_for_fps(guard.config.output_fps)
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
    guard.sample_cancel = Some(cancel_tx);
    let rt = guard.rt.clone();
    drop(guard);
    let _ = weak.upgrade_in_event_loop(|ui| {
        ui.set_sample_running(true);
        ui.set_sample_status("Preparing sample…".into());
        ui.set_sample_fraction(0.0);
    });
    refresh_batch_on_ui(&weak, &state);
    rt.spawn(async move {
        let request = SampleRequest {
            input: &input,
            media: &media,
            config: &config,
            shader_dir: &shader_dir,
            start_secs,
            duration_secs: seconds,
        };
        let result = measure(&weak, request, cancel_rx).await;
        finish(weak, state, result);
    });
}

async fn measure(
    weak: &Weak<MainWindow>,
    request: SampleRequest<'_>,
    cancel: watch::Receiver<bool>,
) -> Result<SampleEstimate, AppError> {
    let (tx, mut rx) = mpsc::channel(16);
    let start = Instant::now();
    let mut clock = tokio::time::interval(Duration::from_millis(500));
    let mut progress = JobProgress::default();
    let mut checking = false;
    let job = run_sample_verify(request, tx, cancel);
    tokio::pin!(job);
    loop {
        tokio::select! {
            result = &mut job => return result,
            update = rx.recv(), if !checking => match update {
                Some(update) => progress = update,
                None => checking = true,
            },
            _ = clock.tick() => {
                let elapsed = start.elapsed().as_secs();
                let fraction = if checking { 1.0 } else { progress.fraction(0.0) };
                let label = if checking {
                    format!("Checking sample · {elapsed}s elapsed")
                } else if progress.frame == 0 {
                    format!("Preparing frames · {elapsed}s elapsed")
                } else {
                    let eta = progress
                        .eta_secs(0.0)
                        .map(|s| format!(" · ~{} left", crate::domain::format::format_duration(s)))
                        .unwrap_or_default();
                    format!(
                        "Encoding {}/{} · {:.0}% · {:.1} fps · {elapsed}s elapsed{eta}",
                        progress.frame,
                        progress.total_frames,
                        fraction * 100.0,
                        progress.fps
                    )
                };
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.set_sample_status(label.into());
                    ui.set_sample_fraction(fraction);
                });
            }
        }
    }
}

fn finish(weak: Weak<MainWindow>, state: SharedState, result: Result<SampleEstimate, AppError>) {
    let Ok(mut guard) = state.lock() else { return };
    let Some(cancel) = guard.sample_cancel.take() else {
        return;
    };
    let status = match result {
        _ if *cancel.borrow() => "Verification cancelled".to_owned(),
        Ok(sample) => {
            guard.right_is_sample = sample.covers_timestamp(guard.timestamp_secs);
            guard.sample = Some(sample);
            String::new()
        }
        Err(err) => format!("Verification failed · {err}"),
    };
    let _ = weak.upgrade_in_event_loop(move |ui| {
        ui.set_sample_running(false);
        ui.set_sample_status(status.into());
    });
    let render = guard.right_is_sample;
    drop(guard);
    refresh_inspector_on_ui(&weak, &state);
    refresh_batch_on_ui(&weak, &state);
    if render {
        trigger_preview(weak, state);
    }
}
