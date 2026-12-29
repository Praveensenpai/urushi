#![cfg_attr(windows, windows_subsystem = "windows")]

slint::include_modules!();

mod app;
mod domain;
mod error;
mod infra;
mod service;

use std::sync::{Arc, Mutex};

use app::{AppState, bind_and_start, cli};
use error::AppError;
use infra::probe::run_preflight;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let opts = cli::parse_args(std::env::args().skip(1))?;
    let runtime = tokio::runtime::Runtime::new()?;

    if opts.probe_json {
        let report = runtime.block_on(run_preflight(None));
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }

    let ui = MainWindow::new().map_err(|err| AppError::InvalidOutput(err.to_string()))?;
    let state = Arc::new(Mutex::new(AppState::new(runtime.handle().clone())));
    bind_and_start(&ui, &state, opts);
    let result = ui.run();
    drop(runtime);
    let sample = service::sample_verify::sample_path();
    for path in [domain::config::EncodeConfig::part_path(&sample), sample] {
        if path.is_file() {
            let _ = std::fs::remove_file(path);
        }
    }
    result.map_err(|err| AppError::InvalidOutput(err.to_string()))?;
    Ok(())
}
