use std::sync::Arc;

use slint::{ComponentHandle, SharedString, Weak};

use crate::MainWindow;
use crate::app::SharedState;
use crate::infra::storage::save_config;
use crate::service::update_install::{InstallOutcome, check_github_updates, install_update};
use crate::service::updater::{CURRENT_VERSION, UpdateCandidate};

/// Current lifecycle state of the in-app GitHub updater.
#[derive(Debug, Clone, Default)]
pub enum UpdateState {
    #[default]
    Idle,
    Checking,
    UpToDate(String),
    Available(UpdateCandidate),
    Installing(String),
    #[cfg(not(windows))]
    Installed(String),
    Error(String),
}

impl UpdateState {
    fn is_locked(&self) -> bool {
        #[cfg(not(windows))]
        let locked = matches!(
            self,
            Self::Checking | Self::Installing(_) | Self::Installed(_)
        );
        #[cfg(windows)]
        let locked = matches!(self, Self::Checking | Self::Installing(_));
        locked
    }
}

struct UpdateSnapshot {
    current_version: SharedString,
    beta_enabled: bool,
    status: SharedString,
    status_kind: SharedString,
    action_label: SharedString,
    has_available: bool,
    busy: bool,
}

fn snapshot_update(state: &UpdateState, include_beta: bool) -> UpdateSnapshot {
    let channel = if include_beta { "beta" } else { "stable" };
    let (status, kind, action, has_available, busy) = state_fields(state, channel);
    UpdateSnapshot {
        current_version: SharedString::from(format!("v{CURRENT_VERSION}")),
        beta_enabled: include_beta,
        status: SharedString::from(status),
        status_kind: SharedString::from(kind),
        action_label: SharedString::from(action),
        has_available,
        busy,
    }
}

fn state_fields(state: &UpdateState, channel: &str) -> (String, &'static str, String, bool, bool) {
    match state {
        UpdateState::Idle => (
            format!("Channel: {channel} · Not checked"),
            "",
            "CHECK UPDATES".into(),
            false,
            false,
        ),
        UpdateState::Checking => (
            format!("Checking GitHub ({channel})…"),
            "info",
            "CHECKING…".into(),
            false,
            true,
        ),
        UpdateState::UpToDate(msg) => (msg.clone(), "ok", "CHECK UPDATES".into(), false, false),
        UpdateState::Available(cand) => {
            let label = if cand.is_prerelease { "beta" } else { "stable" };
            (
                format!("Update available: {} ({label})", cand.tag),
                "info",
                format!("UPDATE TO {}", cand.tag),
                true,
                false,
            )
        }
        UpdateState::Installing(tag) => (
            format!("Downloading & verifying {tag}…"),
            "info",
            "UPDATING…".into(),
            true,
            true,
        ),
        #[cfg(not(windows))]
        UpdateState::Installed(tag) => (
            format!("Updated to {tag} · Restart Urushi"),
            "ok",
            "RESTART REQUIRED".into(),
            false,
            true,
        ),
        UpdateState::Error(msg) => (msg.clone(), "err", "CHECK UPDATES".into(), false, false),
    }
}

pub fn refresh_update_on_ui(weak: &Weak<MainWindow>, state: &SharedState) {
    let Ok(guard) = state.lock() else { return };
    let snap = snapshot_update(&guard.update, guard.config.include_beta);
    let _ = weak.upgrade_in_event_loop(move |ui| {
        ui.set_current_version_label(snap.current_version);
        ui.set_update_beta_enabled(snap.beta_enabled);
        ui.set_update_status(snap.status);
        ui.set_update_status_kind(snap.status_kind);
        ui.set_update_action_label(snap.action_label);
        ui.set_update_has_available(snap.has_available);
        ui.set_update_busy(snap.busy);
    });
}

pub fn bind_update_callbacks(ui: &MainWindow, state: &SharedState) {
    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_update_toggle_beta(move |enabled| {
        if let Ok(mut guard) = st.lock() {
            if guard.update.is_locked() {
                return;
            }
            guard.config.include_beta = enabled;
            guard.update = UpdateState::Idle;
            let _ = save_config(&guard.config);
        }
        refresh_update_on_ui(&weak, &st);
    });

    let weak = ui.as_weak();
    let st = Arc::clone(state);
    ui.on_update_action(move || {
        trigger_update_action(weak.clone(), Arc::clone(&st));
    });
}

fn trigger_update_action(weak: Weak<MainWindow>, state: SharedState) {
    let (candidate, include_beta, rt) = {
        let Ok(mut guard) = state.lock() else { return };
        if guard.batch_cancel_tx.is_some() || guard.update.is_locked() {
            return;
        }
        match guard.update.clone() {
            UpdateState::Available(cand) => {
                guard.update = UpdateState::Installing(cand.tag.clone());
                (Some(cand), guard.config.include_beta, guard.rt.clone())
            }
            _ => {
                guard.update = UpdateState::Checking;
                (None, guard.config.include_beta, guard.rt.clone())
            }
        }
    };
    refresh_update_on_ui(&weak, &state);
    match candidate {
        Some(cand) => spawn_install(weak, state, cand, rt),
        None => spawn_check(weak, state, include_beta, rt),
    }
}

fn spawn_check(
    weak: Weak<MainWindow>,
    state: SharedState,
    include_beta: bool,
    rt: tokio::runtime::Handle,
) {
    let channel = if include_beta { "beta" } else { "stable" };
    rt.spawn(async move {
        let next = match check_github_updates(include_beta).await {
            Ok(Some(cand)) => UpdateState::Available(cand),
            Ok(None) => UpdateState::UpToDate(format!("Up to date ({channel})")),
            Err(err) => UpdateState::Error(format!("Check failed: {err}")),
        };
        if let Ok(mut guard) = state.lock() {
            guard.update = next;
        }
        refresh_update_on_ui(&weak, &state);
    });
}

fn spawn_install(
    weak: Weak<MainWindow>,
    state: SharedState,
    cand: UpdateCandidate,
    rt: tokio::runtime::Handle,
) {
    rt.spawn(async move {
        let result = install_update(&cand).await;
        match result {
            #[cfg(not(windows))]
            Ok(InstallOutcome::RestartRequired) => {
                if let Ok(mut guard) = state.lock() {
                    guard.update = UpdateState::Installed(cand.tag);
                }
                refresh_update_on_ui(&weak, &state);
            }
            #[cfg(windows)]
            Ok(InstallOutcome::ExitingForInstaller) => {
                let _ = weak.upgrade_in_event_loop(|ui| {
                    let _ = ui.hide();
                    let _ = slint::quit_event_loop();
                });
            }
            Err(err) => {
                if let Ok(mut guard) = state.lock() {
                    guard.update = UpdateState::Error(format!("Update failed: {err}"));
                }
                refresh_update_on_ui(&weak, &state);
            }
        }
    });
}
