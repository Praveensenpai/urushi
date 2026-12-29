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
            let _ = save_queue(&guard.queue);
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
        if let Ok(mut guard) = st.lock() {
            let cfg = guard.config.clone();
            let Some(item) = guard.queue.iter_mut().find(|q| q.id == id as u64) else {
                return;
            };
            item.output_path = cfg.resolve_output_path(&item.input_path);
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
    if already_queued(guard, &input) {
        return;
    }
    let id = guard.next_id;
    guard.next_id += 1;
    guard.queue.push(QueueItem {
        id,
        input_path: input,
        output_path: output,
        preset: guard.config.preset,
        crf: guard.config.crf,
        resolution: guard.config.resolution,
        output_fps: guard.config.output_fps,
        state: JobState::Pending,
        duration_secs,
        progress: JobProgress::default(),
        error_message: None,
    });
}

pub(super) fn already_queued(guard: &AppState, input: &std::path::Path) -> bool {
    guard.queue.iter().any(|q| {
        q.input_path == input
            && matches!(
                q.state,
                JobState::Pending | JobState::Encoding | JobState::Probing | JobState::Verifying
            )
    })
}

pub(super) fn conflicts(queue: &[QueueItem]) -> std::collections::HashSet<u64> {
    use std::collections::{HashMap, HashSet};
    let inputs: HashSet<_> = queue.iter().map(|q| &q.input_path).collect();
    let mut outputs = HashMap::new();
    let mut blocked = HashSet::new();
    for q in queue.iter().filter(|q| q.state == JobState::Pending) {
        if inputs.contains(&q.output_path) {
            blocked.insert(q.id);
        }
        if let Some(other) = outputs.insert(&q.output_path, q.id) {
            blocked.extend([other, q.id]);
        }
    }
    blocked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(id: u64, input: &str, output: &str) -> QueueItem {
        QueueItem {
            id,
            input_path: input.into(),
            output_path: output.into(),
            preset: Default::default(),
            crf: Default::default(),
            resolution: Default::default(),
            output_fps: Default::default(),
            state: JobState::Pending,
            duration_secs: 0.0,
            progress: JobProgress::default(),
            error_message: None,
        }
    }

    #[test]
    fn protects_inputs_and_flags_all_jobs_sharing_a_destination() {
        let mut jobs = [
            job(1, "/a/x.mkv", "/out/x.mkv"),
            job(2, "/b/x.mkv", "/out/x.mkv"),
            job(3, "/a/y.mkv", "/b/x.mkv"),
            job(4, "/a/z.mkv", "/out/z.mkv"),
        ];
        assert_eq!(conflicts(&jobs), [1, 2, 3].into());
        jobs[1].state = JobState::Done;
        assert_eq!(conflicts(&jobs), [3].into());
        jobs[2].output_path = "/out/y.mkv".into();
        assert!(conflicts(&jobs).is_empty());
    }
}
