use std::path::PathBuf;
use thiserror::Error;

/// Centralized error type across all Urushi modules.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("failed to spawn {tool}: {source}")]
    ProcessSpawn {
        tool: String,
        #[source]
        source: std::io::Error,
    },

    #[error("{tool} failed (exit {code:?}): {stderr}")]
    ProcessFailed {
        tool: String,
        code: Option<i32>,
        stderr: String,
    },

    #[error("operation cancelled")]
    Cancelled,

    #[error("missing required shader file: {0}")]
    MissingShader(PathBuf),

    #[error("shader bundle failed: {0}")]
    ShaderBundle(String),

    #[error("ffprobe verification failed: {0}")]
    Verify(String),

    #[error("invalid media output: {0}")]
    InvalidOutput(String),

    #[error("frame decode failed: {0}")]
    FrameDecode(String),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("invalid argument: {0}")]
    InvalidArg(String),
}
