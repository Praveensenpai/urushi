use std::rc::Rc;

use slint::{Image, ModelRc, SharedPixelBuffer, SharedString, VecModel, Weak};

use crate::app::{AppState, SharedState};
use crate::domain::format::{format_bytes, format_duration, format_fps, format_timestamp};
use crate::domain::fps::OutputFps;
use crate::domain::probe::ProbeReport;
use crate::domain::queue::{JobState, QueueItem};
use crate::infra::preview::RgbaFrame;
use crate::{BatchRow, MainWindow, ProbeRow, ShaderItem};

pub fn frame_to_image(frame: RgbaFrame) -> Image {
    let buffer = SharedPixelBuffer::clone_from_slice(&frame.pixels, frame.width, frame.height);
    Image::from_rgba8(buffer)
}

pub fn sync_timeline(weak: &Weak<MainWindow>, state: &SharedState) {
    let Ok(guard) = state.lock() else { return };
    let ts = guard.timestamp_secs;
    let dur = guard
        .active_media
        .as_ref()
        .map(|m| m.duration_secs)
        .unwrap_or(0.0);
    let frac = if dur > 0.0 {
        (ts / dur).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let label = SharedString::from(format_timestamp(ts));
    let _ = weak.upgrade_in_event_loop(move |ui| {
        ui.set_timestamp_label(label);
        ui.set_timeline_fraction(frac);
    });
}

struct InspectorSnapshot {
    preset_idx: i32,
    crf_idx: i32,
    res_idx: i32,
    output_fps_idx: i32,
    output_fps_ready: bool,
    rife_hint: SharedString,
    left_label: SharedString,
    right_label: SharedString,
    has_sample: bool,
    right_is_sample: bool,
    preflight_ready: bool,
    sample_summary: SharedString,
    orig_size: SharedString,
    est_time: SharedString,
    est_size: SharedString,
    items: Vec<ShaderItem>,
}

fn sample_projection_strings(guard: &AppState, preset_ready: bool) -> (String, String, String) {
    match guard.sample.as_ref() {
        Some(s) => {
            let est_size = match guard
                .active_media
                .as_ref()
                .filter(|m| m.duration_secs.is_finite() && m.duration_secs > 0.0)
            {
                Some(m) => format_bytes(s.est_bytes_for_duration(m.duration_secs)),
                None => format!("{:.2} GiB", s.est_gib_per_24m_ep),
            };
            (
                format!(
                    "{:.1}s in {:.1}s · {} · {}",
                    s.actual_duration_secs,
                    s.wall_secs,
                    format_fps(s.fps),
                    format_bytes(s.output_bytes)
                ),
                format!("~{:.0} min/ep", s.est_min_per_24m_ep),
                est_size,
            )
        }
        None if !guard.probe.checks.is_empty() && !guard.probe.ready_for_baking() => (
            "Open Preflight to review failed checks.".into(),
            "—".into(),
            "—".into(),
        ),
        None if preset_ready || guard.probe.checks.is_empty() => (
            "Run Verify 5s to measure real FPS & size.".to_string(),
            "—".to_string(),
            "—".to_string(),
        ),
        None => (
            format!(
                "Missing shaders: {}",
                guard
                    .probe
                    .missing_shaders_for(guard.config.preset)
                    .join(", ")
            ),
            "—".to_string(),
            "—".to_string(),
        ),
    }
}

fn snapshot_inspector(guard: &AppState) -> InspectorSnapshot {
    let preset = guard.config.preset;
    let crf = guard.config.crf;
    let preset_ready = guard.probe.preset_available(preset);
    let (sample_summary, est_time, est_size) = sample_projection_strings(guard, preset_ready);
    let orig_size = guard
        .active_media
        .as_ref()
        .filter(|m| m.file_size_bytes > 0)
        .map(|m| format_bytes(m.file_size_bytes))
        .unwrap_or_else(|| "—".to_string());
    let items = preset
        .shaders()
        .iter()
        .map(|name| ShaderItem {
            name: SharedString::from(*name),
            exists: guard
                .probe
                .shaders
                .iter()
                .any(|s| s.file == *name && s.exists),
        })
        .collect();
    let left_label = match guard.active_media.as_ref() {
        Some(m) => SharedString::from(format!("Original · {} {}x{}", m.codec, m.width, m.height)),
        None => SharedString::from(guard.left_slot.label(crf.value())),
    };
    let output_fps = guard.config.output_fps;
    let output_fps_ready = guard.probe.ready_for_fps(output_fps);
    let rife_hint = if output_fps.requires_rife() && !output_fps_ready {
        if guard.probe.rife_detail.is_empty() {
            "Install rife-ncnn-vulkan (rife-v4*) for 60 fps.".to_string()
        } else {
            format!("RIFE unavailable: {}", guard.probe.rife_detail)
        }
    } else {
        String::new()
    };
    InspectorSnapshot {
        preset_idx: preset.index() as i32,
        crf_idx: crf.index() as i32,
        res_idx: guard.config.resolution.index() as i32,
        output_fps_idx: output_fps.index() as i32,
        output_fps_ready,
        rife_hint: SharedString::from(rife_hint),
        left_label,
        right_label: SharedString::from(guard.right_slot().label(crf.value())),
        has_sample: guard.sample.is_some(),
        right_is_sample: guard.right_is_sample,
        preflight_ready: guard.probe.ready_for_baking() && preset_ready,
        sample_summary: SharedString::from(sample_summary),
        orig_size: SharedString::from(orig_size),
        est_time: SharedString::from(est_time),
        est_size: SharedString::from(est_size),
        items,
    }
}

pub fn refresh_inspector_on_ui(weak: &Weak<MainWindow>, state: &SharedState) {
    let Ok(guard) = state.lock() else { return };
    let snap = snapshot_inspector(&guard);
    let _ = weak.upgrade_in_event_loop(move |ui| {
        ui.set_preset_index(snap.preset_idx);
        ui.set_crf_index(snap.crf_idx);
        ui.set_resolution_index(snap.res_idx);
        ui.set_output_fps_index(snap.output_fps_idx);
        ui.set_output_fps_ready(snap.output_fps_ready);
        ui.set_rife_hint(snap.rife_hint);
        ui.set_left_label(snap.left_label);
        ui.set_right_label(snap.right_label);
        ui.set_has_sample(snap.has_sample);
        ui.set_right_is_sample(snap.right_is_sample);
        ui.set_sample_summary(snap.sample_summary);
        ui.set_orig_size_label(snap.orig_size);
        ui.set_est_time_label(snap.est_time);
        ui.set_proj_size_label(snap.est_size);
        ui.set_preflight_ok(snap.preflight_ready);
        ui.set_shader_stack(ModelRc::from(Rc::new(VecModel::from(snap.items))));
    });
}

fn to_batch_row(item: &QueueItem, conflict: bool) -> BatchRow {
    let eta = item
        .progress
        .eta_secs(item.duration_secs)
        .map(format_duration)
        .unwrap_or_else(|| "—".to_string());
    let metrics = match item.state {
        JobState::Skipped => format!(
            "Output exists · {}",
            format_bytes(item.progress.out_size_bytes)
        ),
        JobState::Done => format!("Verified · {}", format_bytes(item.progress.out_size_bytes)),
        JobState::Pending => format!("Output · {}", item.output_path.display()),
        JobState::Probing => "Checking input and starting FFmpeg…".to_owned(),
        _ => format!(
            "{} · ETA {} · {}",
            format_fps(item.progress.fps),
            eta,
            format_bytes(item.progress.out_size_bytes)
        ),
    };
    let fps_suffix = if item.output_fps == OutputFps::Source {
        String::new()
    } else {
        format!(" · {}", item.output_fps.label())
    };
    BatchRow {
        id: item.id as i32,
        file_name: SharedString::from(item.file_name()),
        summary: SharedString::from(format!(
            "{} · {} · CRF {}{fps_suffix}",
            item.preset.short_label(),
            item.resolution.label(),
            item.crf.value()
        )),
        state: SharedString::from(item.state.label()),
        progress: if matches!(item.state, JobState::Done | JobState::Skipped) {
            1.0
        } else {
            item.progress.fraction(item.duration_secs)
        },
        metrics: SharedString::from(metrics),
        error: if conflict {
            format!("Output conflict · {}", item.output_path.display()).into()
        } else {
            SharedString::from(item.error_message.clone().unwrap_or_default())
        },
    }
}

pub fn refresh_batch_on_ui(weak: &Weak<MainWindow>, state: &SharedState) {
    let Ok(guard) = state.lock() else { return };
    let running = guard.batch_cancel_tx.is_some();
    let pending = guard
        .queue
        .iter()
        .filter(|q| q.state == JobState::Pending)
        .count();
    let conflicts = super::batch::conflicts(&guard.queue);
    let queued = guard
        .active_file
        .as_ref()
        .is_some_and(|file| super::batch::already_queued(&guard, file));
    let pending_needs_rife = guard
        .queue
        .iter()
        .filter(|q| q.state == JobState::Pending)
        .any(|q| !guard.probe.ready_for_fps(q.output_fps));
    let can_start = pending > 0
        && conflicts.is_empty()
        && !pending_needs_rife
        && guard.sample_cancel.is_none()
        && guard.motion_cancel.is_none()
        && guard.probe.ready_for_baking()
        && guard.probe.shader_dir.is_some();
    let skip = guard.config.skip_if_done;
    let template = SharedString::from(guard.config.output_template.clone());
    let dir_label = SharedString::from(
        guard
            .config
            .output_dir
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "Same folder as input".to_string()),
    );
    let count = guard.queue.len() as i32;
    let footer = batch_footer(
        &guard,
        pending,
        can_start,
        !conflicts.is_empty(),
        pending_needs_rife,
    );
    let rows: Vec<BatchRow> = guard
        .queue
        .iter()
        .map(|q| to_batch_row(q, conflicts.contains(&q.id)))
        .collect();
    let _ = weak.upgrade_in_event_loop(move |ui| {
        ui.set_batch_running(running);
        ui.set_can_start_batch(can_start);
        ui.set_skip_if_done(skip);
        ui.set_output_template(template);
        ui.set_output_dir_label(dir_label);
        ui.set_batch_count(count);
        ui.set_already_queued(queued);
        ui.set_batch_footer_summary(SharedString::from(footer));
        ui.set_batch_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
    });
}

fn batch_footer(
    guard: &AppState,
    pending: usize,
    can_start: bool,
    conflict: bool,
    needs_rife: bool,
) -> String {
    let count = guard.queue.len();
    let done = guard
        .queue
        .iter()
        .filter(|q| q.state == JobState::Done)
        .count();
    let skipped = guard
        .queue
        .iter()
        .filter(|q| q.state == JobState::Skipped)
        .count();
    let failed = guard
        .queue
        .iter()
        .filter(|q| q.state == JobState::Failed)
        .count();
    if conflict {
        "Output conflict. Remove duplicate jobs or change the output folder.".into()
    } else if guard.batch_cancel_tx.is_some() {
        format!("Running batch · {done} done · {skipped} skipped · {failed} failed")
    } else if guard.sample_cancel.is_some() {
        "Verifying a sample in Compare".to_owned()
    } else if guard.motion_cancel.is_some() {
        "Generating 10s motion test in Compare".to_owned()
    } else if needs_rife {
        "Install rife-ncnn-vulkan (rife-v4*) to run queued 60 fps jobs.".to_owned()
    } else if pending > 0 && !can_start {
        "Check Preflight before starting".to_owned()
    } else if count == 0 {
        "Idle".to_string()
    } else {
        format!(
            "{pending} pending · {done} done · {skipped} skipped · {failed} failed · {count} total"
        )
    }
}

pub fn apply_probe_to_ui(ui: &MainWindow, report: &ProbeReport) {
    ui.set_probing(false);
    ui.set_preflight_ok(report.ready_for_baking());
    ui.set_preflight_summary(SharedString::from(report.summary_text()));
    ui.set_shader_dir_label(SharedString::from(
        report
            .shader_dir
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "Not found".to_string()),
    ));
    let checks: Vec<ProbeRow> = report
        .checks
        .iter()
        .map(|c| ProbeRow {
            name: SharedString::from(c.name.clone()),
            status: SharedString::from(c.status.label()),
            detail: SharedString::from(c.detail.clone()),
            stderr: SharedString::from(c.error_stderr.clone()),
            hint: SharedString::from(c.install_hint.clone()),
        })
        .collect();
    let encoders: Vec<ProbeRow> = report
        .encoders
        .iter()
        .map(|e| ProbeRow {
            name: SharedString::from(e.name.clone()),
            status: SharedString::from(e.status.label()),
            detail: SharedString::from(e.detail.clone()),
            stderr: SharedString::from(e.error_stderr.clone()),
            hint: SharedString::default(),
        })
        .collect();
    ui.set_probe_checks(ModelRc::from(Rc::new(VecModel::from(checks))));
    ui.set_probe_encoders(ModelRc::from(Rc::new(VecModel::from(encoders))));
}
