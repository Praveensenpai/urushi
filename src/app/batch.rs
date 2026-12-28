use super::{AppState, SharedState, tasks::trigger_batch_run, ui_sync::refresh_batch_on_ui};
use crate::{
    MainWindow,
    domain::queue::{JobProgress, JobState, QueueItem},
    infra::storage::{save_config, save_queue},
};
use slint::ComponentHandle;
use std::{path::PathBuf, sync::Arc};

pub(super) fn bind_batch_callbacks(ui: &MainWindow, state: &SharedState) {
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
            let config = guard.config.clone();
            for item in guard
                .queue
                .iter_mut()
                .filter(|q| q.state == JobState::Pending)
            {
                item.output_path = config.resolve_output_path(&item.input_path);
            }
            let _ = save_queue(&guard.queue);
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

pub(super) fn push_queue_item(guard: &mut AppState, input: PathBuf, duration_secs: f64) {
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
