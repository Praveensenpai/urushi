use std::fs;
use std::path::PathBuf;

use crate::domain::config::EncodeConfig;
use crate::domain::queue::{JobState, QueueItem};
use crate::error::AppError;

fn app_config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("urushi")
}

pub fn load_config() -> EncodeConfig {
    let path = app_config_dir().join("config.json");
    let Ok(text) = fs::read_to_string(path) else {
        return EncodeConfig::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save_config(cfg: &EncodeConfig) -> Result<(), AppError> {
    save_json("config.json", cfg)
}

pub fn load_queue() -> Vec<QueueItem> {
    let path = app_config_dir().join("queue.json");
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut queue: Vec<QueueItem> = serde_json::from_str(&text).unwrap_or_default();
    for item in &mut queue {
        if matches!(
            item.state,
            JobState::Encoding | JobState::Probing | JobState::Verifying
        ) {
            item.state = JobState::Cancelled;
            item.error_message = Some("Interrupted before completion".into());
        }
    }
    queue
}

pub fn save_queue(items: &[QueueItem]) -> Result<(), AppError> {
    save_json("queue.json", items)
}

fn save_json(name: &str, value: &(impl serde::Serialize + ?Sized)) -> Result<(), AppError> {
    let dir = app_config_dir();
    fs::create_dir_all(&dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(&dir)?;
    serde_json::to_writer_pretty(&mut temp, value)?;
    temp.persist(dir.join(name)).map_err(|err| err.error)?;
    Ok(())
}
