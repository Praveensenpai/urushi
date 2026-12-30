use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use slint::ComponentHandle;
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::MainWindow;
use crate::domain::compare::{SlotSource, clamp_split};
use crate::domain::config::{CrfChoice, EncodeConfig, ResolutionTarget};
use crate::domain::fps::OutputFps;
use crate::domain::motion_test::{MOTION_TEST_SECS, MotionTestBundle};
use crate::domain::preset::ShaderPreset;
use crate::domain::probe::ProbeReport;
use crate::domain::queue::{QueueItem, SampleEstimate};
use crate::infra::ffprobe::MediaInfo;
use crate::infra::preview::launch_mpv;
use crate::infra::storage::{load_config, load_queue, save_config};
use crate::service::preview_coord::PreviewCoordinator;

mod batch;
use batch::{bind_batch_callbacks, push_queue_item};
pub mod cli;
mod motion_test;
mod sample;
mod tasks;
mod ui_sync;
mod update;

use motion_test::refresh_motion_on_ui;
use tasks::{load_active_file, trigger_preflight, trigger_preview};
use ui_sync::{refresh_batch_on_ui, refresh_inspector_on_ui, sync_timeline};
use update::{UpdateState, bind_update_callbacks, refresh_update_on_ui};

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
    pub motion_test: Option<MotionTestBundle>,
    pub queue: Vec<QueueItem>,
    pub next_id: u64,
    sample_cancel: Option<watch::Sender<bool>>,
    motion_cancel: Option<watch::Sender<bool>>,
    preview_task: Option<tokio::task::AbortHandle>,
    load_generation: u64,
    pub batch_cancel_tx: Option<watch::Sender<bool>>,
    pub preview_coord: PreviewCoordinator,
    pub update: UpdateState,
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
            motion_test: None,
            queue,
            next_id,
            sample_cancel: None,
            motion_cancel: None,
            preview_task: None,
            load_generation: 0,
            batch_cancel_tx: None,
            preview_coord: PreviewCoordinator::new(),
            update: UpdateState::default(),
            rt,
        }
    }

    fn invalidate_sample(&mut self) {
        self.sample = None;
        self.right_is_sample = false;
        if let Some(tx) = &self.sample_cancel {
            let _ = tx.send(true);
        }
    }

    fn invalidate_motion_test(&mut self) {
        if let Some(bundle) = self.motion_test.take() {
            motion_test::cleanup_bundle_dir(&bundle);
        }
        if let Some(tx) = &self.motion_cancel {
            let _ = tx.send(true);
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
    refresh_motion_on_ui(&ui.as_weak(), state);
    refresh_batch_on_ui(&ui.as_weak(), state);
    refresh_update_on_ui(&ui.as_weak(), state);
    bind_compare_callbacks(ui, state);
    bind_inspector_callbacks(ui, state);
    bind_batch_callbacks(ui, state);
    bind_update_callbacks(ui, state);
    let auto_action = opts.auto_action();
    trigger_preflight(ui.as_weak(), Arc::clone(state), opts.file, auto_action);
}

fn apply_launch_options(ui: &MainWindow, state: &SharedState, opts: &cli::LaunchOptions) {
    let Ok(mut st) = state.lock() else { return };
    if let Some(preset) = opts.preset {
        st.config.preset = preset;
    }
    if let Some(fps) = opts.output_fps {
        st.config.output_fps = fps;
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
    if let Some(mode) = opts.compare_mode {
        ui.set_compare_mode(mode);
    }
    if let Some(zoom) = opts.zoom_index {
        ui.set_zoom_index(zoom);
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
            if let Some(window) = weak.upgrade() {
                window.invoke_reveal_video();
            }
            load_active_file(weak.clone(), Arc::clone(&st), path, None);
        }
    });
    bind_seek_and_preview_callbacks(ui, state);
}

fn bind_seek_and_preview_callbacks(ui: &MainWindow, state: &SharedState) {
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_seek_delta(move |delta| {
        apply_seek(&weak, &st, f64::from(delta), None);
    });
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_seek_fraction(move |frac| {
        apply_seek(&weak, &st, 0.0, Some(f64::from(frac.clamp(0.0, 1.0))));
    });
    let st = Arc::clone(state);
    let player_ui = ui.as_weak();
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
        if let Err(err) = launch_mpv(input, guard.timestamp_secs, &shaders)
            && let Some(window) = player_ui.upgrade()
        {
            window.set_preview_error(err.to_string().into());
        }
    });
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    let cancel = Arc::clone(state);
    ui.on_cancel_sample(move || {
        if let Ok(guard) = cancel.lock() {
            if let Some(tx) = &guard.sample_cancel {
                let _ = tx.send(true);
            }
            if let Some(tx) = &guard.motion_cancel {
                let _ = tx.send(true);
            }
        }
    });
    ui.on_verify_sample(move |secs| {
        sample::start(weak.clone(), Arc::clone(&st), secs.max(1) as u32);
    });
    bind_motion_callbacks(ui, state);
}

fn bind_motion_callbacks(ui: &MainWindow, state: &SharedState) {
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_run_motion_test(move || {
        motion_test::start(weak.clone(), Arc::clone(&st), MOTION_TEST_SECS);
    });
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_play_motion_variant(move |idx| {
        motion_test::play_variant(&weak, &st, idx.max(0) as usize);
    });
}

fn apply_seek(weak: &slint::Weak<MainWindow>, st: &SharedState, delta: f64, frac: Option<f64>) {
    if let Ok(mut guard) = st.lock() {
        let Some(media) = guard.active_media.as_ref() else {
            return;
        };
        let step = if delta.abs() == 1.0 {
            delta / media.fps
        } else {
            delta
        };
        let target = frac.map_or(guard.timestamp_secs + step, |f| media.duration_secs * f);
        guard.timestamp_secs = media.frame_timestamp(target);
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
            if guard.config.preset == preset {
                return;
            }
            guard.invalidate_sample();
            guard.invalidate_motion_test();
            guard.config.preset = preset;
            let _ = save_config(&guard.config);
        }
        refresh_motion_on_ui(&weak, &st);
        refresh_inspector_on_ui(&weak, &st);
        trigger_preview(weak.clone(), Arc::clone(&st));
    });
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_resolution_selected(move |idx| {
        if let Ok(mut guard) = st.lock() {
            let res = ResolutionTarget::from_index(idx.max(0) as usize);
            if guard.config.resolution == res {
                return;
            }
            guard.invalidate_sample();
            guard.invalidate_motion_test();
            guard.config.resolution = res;
            let _ = save_config(&guard.config);
        }
        refresh_motion_on_ui(&weak, &st);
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
            let crf = CrfChoice::from_index(idx.max(0) as usize);
            if guard.config.crf == crf {
                return;
            }
            guard.invalidate_sample();
            guard.invalidate_motion_test();
            guard.config.crf = crf;
            let _ = save_config(&guard.config);
        }
        refresh_motion_on_ui(&weak, &st);
        refresh_inspector_on_ui(&weak, &st);
        trigger_preview(weak.clone(), Arc::clone(&st));
    });
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_output_fps_selected(move |idx| {
        if let Ok(mut guard) = st.lock() {
            let fps = OutputFps::from_index(idx.max(0) as usize);
            if guard.config.output_fps == fps {
                return;
            }
            guard.invalidate_sample();
            guard.config.output_fps = fps;
            let _ = save_config(&guard.config);
        }
        refresh_inspector_on_ui(&weak, &st);
        refresh_batch_on_ui(&weak, &st);
    });
    bind_action_callbacks(ui, state);
}

fn bind_action_callbacks(ui: &MainWindow, state: &SharedState) {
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
            let _ = crate::infra::storage::save_queue(&guard.queue);
        }
        refresh_batch_on_ui(&weak, &st);
    });
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_rerun_probe(move || {
        trigger_preflight(weak.clone(), Arc::clone(&st), None, None);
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
