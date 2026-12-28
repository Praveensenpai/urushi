use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use slint::ComponentHandle;
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::MainWindow;
use crate::domain::compare::{CompareMode, SlotSource, ZoomLevel, clamp_split};
use crate::domain::config::{CrfChoice, EncodeConfig, ResolutionTarget};
use crate::domain::preset::ShaderPreset;
use crate::domain::probe::ProbeReport;
use crate::domain::queue::{JobProgress, JobState, QueueItem, SampleEstimate};
use crate::infra::ffprobe::MediaInfo;
use crate::infra::preview::launch_mpv;
use crate::infra::storage::{load_config, load_queue, save_config, save_queue};
use crate::service::preview_coord::PreviewCoordinator;

pub mod cli;
mod tasks;
mod ui_sync;

use tasks::{
    load_active_file, trigger_batch_run, trigger_preflight, trigger_preview, trigger_sample_verify,
};
use ui_sync::{refresh_batch_on_ui, refresh_inspector_on_ui, sync_timeline};

/// Shared mutable application state coordinated between Slint callbacks and tokio tasks.
pub struct AppState {
    pub config: EncodeConfig,
    pub probe: ProbeReport,
    pub active_file: Option<PathBuf>,
    pub active_media: Option<MediaInfo>,
    pub timestamp_secs: f64,
    pub left_slot: SlotSource,
    pub right_is_sample: bool,
    pub sample: Option<SampleEstimate>,
    pub queue: Vec<QueueItem>,
    pub next_id: u64,
    pub batch_cancel_tx: Option<watch::Sender<bool>>,
    pub preview_coord: PreviewCoordinator,
    pub rt: Handle,
}

impl AppState {
    pub fn new(rt: Handle) -> Self {
        let config = load_config();
        let queue = load_queue();
        let next_id = queue.iter().map(|q| q.id).max().unwrap_or(0) + 1;
        Self {
            config,
            probe: ProbeReport::default(),
            active_file: None,
            active_media: None,
            timestamp_secs: 0.0,
            left_slot: SlotSource::Original,
            right_is_sample: false,
            sample: None,
            queue,
            next_id,
            batch_cancel_tx: None,
            preview_coord: PreviewCoordinator::new(),
            rt,
        }
    }

    pub fn right_slot(&self) -> SlotSource {
        if self.right_is_sample && self.sample.is_some() {
            SlotSource::EncodedSample
        } else {
            SlotSource::Preset(self.config.preset)
        }
    }
}

pub type SharedState = Arc<Mutex<AppState>>;

pub fn bind_and_start(ui: &MainWindow, state: &SharedState, opts: cli::LaunchOptions) {
    apply_launch_options(ui, state, &opts);
    refresh_inspector_on_ui(&ui.as_weak(), state);
    refresh_batch_on_ui(&ui.as_weak(), state);
    bind_compare_callbacks(ui, state);
    bind_inspector_callbacks(ui, state);
    bind_batch_callbacks(ui, state);
    trigger_preflight(
        ui.as_weak(),
        Arc::clone(state),
        opts.file,
        opts.auto_verify_sample,
    );
}

fn apply_launch_options(ui: &MainWindow, state: &SharedState, opts: &cli::LaunchOptions) {
    let Ok(mut st) = state.lock() else { return };
    if let Some(preset) = opts.preset {
        st.config.preset = preset;
    }
    if let Some(ts) = opts.timestamp_secs {
        st.timestamp_secs = ts;
    }
    if let Some(view) = opts.view {
        ui.set_active_view(view);
    }
    if let Some(ratio) = opts.split_ratio {
        ui.set_split_ratio(clamp_split(ratio));
    }
    if let Some(override_mode) = opts.inspector_override {
        ui.set_inspector_override(override_mode);
    }
}

fn bind_compare_callbacks(ui: &MainWindow, state: &SharedState) {
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_open_file(move || {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Video", &["mkv", "mp4", "webm", "mov", "avi"])
            .pick_file()
        {
            load_active_file(weak.clone(), Arc::clone(&st), path);
        }
    });
    ui.on_mode_changed(|mode| {
        let _ = CompareMode::from_index(mode.max(0) as usize);
    });
    ui.on_zoom_changed(|zoom| {
        let _ = ZoomLevel::from_index(zoom.max(0) as usize);
    });
    ui.on_split_changed(|ratio| {
        let _ = clamp_split(ratio);
    });
    bind_seek_and_preview_callbacks(ui, state);
}

fn bind_seek_and_preview_callbacks(ui: &MainWindow, state: &SharedState) {
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_seek_delta(move |delta| {
        apply_seek(&weak, &st, Some(f64::from(delta)), None);
    });
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_seek_fraction(move |frac| {
        apply_seek(&weak, &st, None, Some(f64::from(frac.clamp(0.0, 1.0))));
    });
    let st = Arc::clone(state);
    ui.on_play_mpv(move || {
        let Ok(guard) = st.lock() else { return };
        let Some(input) = guard.active_file.as_ref() else {
            return;
        };
        let shaders: Vec<PathBuf> = guard
            .probe
            .shader_dir
            .as_ref()
            .map(|dir| {
                guard
                    .config
                    .preset
                    .shaders()
                    .iter()
                    .map(|f| dir.join(f))
                    .collect()
            })
            .unwrap_or_default();
        let _ = launch_mpv(input, guard.timestamp_secs, &shaders);
    });
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_verify_sample(move |secs| {
        trigger_sample_verify(weak.clone(), Arc::clone(&st), secs.max(1) as u32);
    });
}

fn apply_seek(
    weak: &slint::Weak<MainWindow>,
    st: &SharedState,
    delta: Option<f64>,
    frac: Option<f64>,
) {
    if let Ok(mut guard) = st.lock() {
        let max_dur = guard
            .active_media
            .as_ref()
            .map(|m| m.duration_secs)
            .unwrap_or(0.0);
        if let Some(d) = delta {
            guard.timestamp_secs = (guard.timestamp_secs + d).clamp(0.0, max_dur.max(0.0));
        } else if let Some(f) = frac {
            guard.timestamp_secs = (max_dur * f).max(0.0);
        }
        auto_exit_sample_if_out_of_range(&mut guard);
    }
    sync_timeline(weak, st);
    refresh_inspector_on_ui(weak, st);
    trigger_preview(weak.clone(), Arc::clone(st));
}

fn bind_inspector_callbacks(ui: &MainWindow, state: &SharedState) {
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_preset_selected(move |idx| {
        if let Some(preset) = ShaderPreset::from_index(idx.max(0) as usize)
            && let Ok(mut guard) = st.lock()
        {
            guard.config.preset = preset;
            guard.right_is_sample = false;
            let _ = save_config(&guard.config);
        }
        refresh_inspector_on_ui(&weak, &st);
        trigger_preview(weak.clone(), Arc::clone(&st));
    });
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_resolution_selected(move |idx| {
        if let Ok(mut guard) = st.lock() {
            guard.config.resolution = ResolutionTarget::from_index(idx.max(0) as usize);
            let _ = save_config(&guard.config);
        }
        refresh_inspector_on_ui(&weak, &st);
        trigger_preview(weak.clone(), Arc::clone(&st));
    });
    bind_encode_and_probe_callbacks(ui, state);
}

fn bind_encode_and_probe_callbacks(ui: &MainWindow, state: &SharedState) {
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_crf_selected(move |idx| {
        if let Ok(mut guard) = st.lock() {
            guard.config.crf = CrfChoice::from_index(idx.max(0) as usize);
            let _ = save_config(&guard.config);
        }
        refresh_inspector_on_ui(&weak, &st);
    });
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_right_source_toggled(move |use_sample| {
        if let Ok(mut guard) = st.lock() {
            if use_sample && let Some(sample) = guard.sample.as_ref() {
                if !sample.covers_timestamp(guard.timestamp_secs) {
                    guard.timestamp_secs = sample.start_secs;
                }
                guard.right_is_sample = true;
            } else {
                guard.right_is_sample = false;
            }
        }
        sync_timeline(&weak, &st);
        refresh_inspector_on_ui(&weak, &st);
        trigger_preview(weak.clone(), Arc::clone(&st));
    });
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_add_to_batch(move || {
        if let Ok(mut guard) = st.lock()
            && let Some(input) = guard.active_file.clone()
        {
            let dur = guard
                .active_media
                .as_ref()
                .map(|m| m.duration_secs)
                .unwrap_or(0.0);
            push_queue_item(&mut guard, input, dur);
        }
        refresh_batch_on_ui(&weak, &st);
    });
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_rerun_probe(move || {
        trigger_preflight(weak.clone(), Arc::clone(&st), None, None);
    });
}

fn bind_batch_callbacks(ui: &MainWindow, state: &SharedState) {
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_batch_add_files(move || {
        let Some(files) = rfd::FileDialog::new()
            .add_filter("Video", &["mkv", "mp4", "webm", "mov", "avi"])
            .pick_files()
        else {
            return;
        };
        if let Ok(mut guard) = st.lock() {
            for input in files {
                push_queue_item(&mut guard, input, 0.0);
            }
        }
        refresh_batch_on_ui(&weak, &st);
    });
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_batch_pick_output_dir(move || {
        if let Some(dir) = rfd::FileDialog::new().pick_folder()
            && let Ok(mut guard) = st.lock()
        {
            guard.config.output_dir = Some(dir);
            let _ = save_config(&guard.config);
        }
        refresh_batch_on_ui(&weak, &st);
    });
    bind_batch_row_and_run_callbacks(ui, state);
}

fn bind_batch_row_and_run_callbacks(ui: &MainWindow, state: &SharedState) {
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_batch_toggle_skip_done(move || {
        if let Ok(mut guard) = st.lock() {
            guard.config.skip_if_done = !guard.config.skip_if_done;
            let _ = save_config(&guard.config);
        }
        refresh_batch_on_ui(&weak, &st);
    });
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_batch_remove(move |id| {
        if let Ok(mut guard) = st.lock() {
            guard.queue.retain(|q| q.id != id as u64);
            let _ = save_queue(&guard.queue);
        }
        refresh_batch_on_ui(&weak, &st);
    });
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_batch_retry(move |id| {
        if let Ok(mut guard) = st.lock()
            && let Some(item) = guard.queue.iter_mut().find(|q| q.id == id as u64)
        {
            item.state = JobState::Pending;
            item.error_message = None;
            item.progress = JobProgress::default();
            let _ = save_queue(&guard.queue);
        }
        refresh_batch_on_ui(&weak, &st);
    });
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_batch_start(move || trigger_batch_run(weak.clone(), Arc::clone(&st)));
    let st = Arc::clone(state);
    ui.on_batch_cancel(move || {
        if let Ok(guard) = st.lock()
            && let Some(tx) = guard.batch_cancel_tx.as_ref()
        {
            let _ = tx.send(true);
        }
    });
}

fn auto_exit_sample_if_out_of_range(guard: &mut AppState) {
    if guard.right_is_sample
        && let Some(sample) = guard.sample.as_ref()
        && !sample.covers_timestamp(guard.timestamp_secs)
    {
        guard.right_is_sample = false;
    }
}

fn push_queue_item(guard: &mut AppState, input: PathBuf, duration_secs: f64) {
    let output = guard.config.resolve_output_path(&input);
    let id = guard.next_id;
    guard.next_id += 1;
    guard.queue.push(QueueItem {
        id,
        input_path: input,
        output_path: output,
        preset: guard.config.preset,
        crf: guard.config.crf,
        resolution: guard.config.resolution,
        state: JobState::Pending,
        duration_secs,
        progress: JobProgress::default(),
        error_message: None,
    });
    let _ = save_queue(&guard.queue);
}
