use std::path::Path;
use std::process::Stdio;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::{mpsc, watch};

use crate::domain::format::parse_ffmpeg_time;
use crate::domain::queue::JobProgress;
use crate::error::AppError;

/// Runs ffmpeg with `-progress pipe:1`, streaming updates and supporting clean cancel.
pub async fn run_ffmpeg_with_progress(
    args: &[String],
    total_frames: u64,
    progress_tx: mpsc::Sender<JobProgress>,
    mut cancel_rx: watch::Receiver<bool>,
) -> Result<(), AppError> {
    let mut child = spawn_ffmpeg(args)?;
    let stdout = child.stdout.take().ok_or_else(|| AppError::ProcessFailed {
        tool: "ffmpeg".to_string(),
        code: None,
        stderr: "missing stdout pipe".to_string(),
    })?;
    let stderr = child.stderr.take();
    let mut lines = BufReader::new(stdout).lines();
    let mut current = JobProgress {
        total_frames,
        ..JobProgress::default()
    };

    loop {
        tokio::select! {
            changed = cancel_rx.changed() => {
                if changed.is_ok() && *cancel_rx.borrow() {
                    let _ = child.kill().await;
                    return Err(AppError::Cancelled);
                }
            }
            line = lines.next_line() => match line {
                Ok(Some(text)) => {
                    if apply_progress_line(&mut current, &text) {
                        let _ = progress_tx.try_send(current.clone());
                    }
                }
                Ok(None) => break,
                Err(err) => {
                    let _ = child.kill().await;
                    return Err(AppError::Io(err));
                }
            }
        }
    }

    finalize_child(child, stderr).await
}

fn spawn_ffmpeg(args: &[String]) -> Result<tokio::process::Child, AppError> {
    Command::new("ffmpeg")
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|source| AppError::ProcessSpawn {
            tool: "ffmpeg".to_string(),
            source,
        })
}

async fn finalize_child(
    mut child: tokio::process::Child,
    stderr: Option<tokio::process::ChildStderr>,
) -> Result<(), AppError> {
    let status = child.wait().await?;
    if status.success() {
        return Ok(());
    }
    Err(AppError::ProcessFailed {
        tool: "ffmpeg".to_string(),
        code: status.code(),
        stderr: read_stderr_tail(stderr).await,
    })
}

async fn read_stderr_tail(stderr: Option<tokio::process::ChildStderr>) -> String {
    let Some(pipe) = stderr else {
        return String::new();
    };
    let mut lines = BufReader::new(pipe).lines();
    let mut tail = Vec::new();
    while let Ok(Some(line)) = lines.next_line().await {
        tail.push(line);
        if tail.len() > 20 {
            tail.remove(0);
        }
    }
    tail.join("\n")
}

/// Parses one `-progress pipe:1` key=value line; returns true on block end.
pub fn apply_progress_line(progress: &mut JobProgress, line: &str) -> bool {
    let Some((key, value)) = line.trim().split_once('=') else {
        return false;
    };
    match key {
        "frame" => {
            if let Ok(v) = value.trim().parse::<u64>() {
                progress.frame = v;
            }
        }
        "fps" => {
            if let Ok(v) = value.trim().parse::<f64>() {
                progress.fps = v;
            }
        }
        "total_size" => {
            if let Ok(v) = value.trim().parse::<u64>() {
                progress.out_size_bytes = v;
            }
        }
        "out_time" => {
            if let Some(secs) = parse_ffmpeg_time(value) {
                progress.out_time_secs = secs;
            }
        }
        "bitrate" => {
            if let Some(raw) = value.trim().strip_suffix("kbits/s")
                && let Ok(v) = raw.trim().parse::<f64>()
            {
                progress.bitrate_kbps = v;
            }
        }
        "progress" => return true,
        _ => {}
    }
    false
}

/// Removes a partial file if it exists, ignoring missing-file errors.
pub async fn cleanup_part_file(path: &Path) {
    if path.exists() {
        let _ = tokio::fs::remove_file(path).await;
    }
}

#[cfg(test)]
mod tests {
    use super::apply_progress_line;
    use crate::domain::queue::JobProgress;

    #[test]
    fn parses_ffmpeg_progress_block() {
        let mut p = JobProgress::default();
        assert!(!apply_progress_line(&mut p, "frame=42"));
        assert!(!apply_progress_line(&mut p, "fps=3.50"));
        assert!(!apply_progress_line(&mut p, "total_size=1048576"));
        assert!(!apply_progress_line(&mut p, "out_time=00:00:01.750000"));
        assert!(apply_progress_line(&mut p, "progress=continue"));
        assert_eq!(p.frame, 42);
        assert!((p.fps - 3.5).abs() < 0.01);
        assert_eq!(p.out_size_bytes, 1_048_576);
        assert!((p.out_time_secs - 1.75).abs() < 0.001);
    }
}
