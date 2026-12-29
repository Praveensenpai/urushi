use std::path::Path;
use std::process::Stdio;

use super::tools::shader_command;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, BufReader};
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
    let mut child = shader_command()
        .args(args)
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|source| AppError::ProcessSpawn {
            tool: "ffmpeg".into(),
            source,
        })?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| AppError::InvalidOutput("missing stdout".into()))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| AppError::InvalidOutput("missing stderr".into()))?;

    // Drain both pipes while the process runs. Either pipe can fill before exit.
    let result = tokio::select! {
        biased;
        _ = cancel_rx.wait_for(|stop| *stop) => Err(AppError::Cancelled),
        result = async {
            tokio::try_join!(
                child.wait(),
                stream_progress(stdout, total_frames, progress_tx),
                stderr_tail(stderr),
            )
        } => result.map_err(AppError::Io),
    };
    let (status, (), stderr) = match result {
        Ok(output) => output,
        Err(err) => {
            let _ = child.kill().await;
            return Err(err);
        }
    };
    if !status.success() {
        return Err(AppError::ProcessFailed {
            tool: "ffmpeg".into(),
            code: status.code(),
            stderr,
        });
    }
    Ok(())
}

async fn stream_progress(
    stdout: impl AsyncRead + Unpin,
    total_frames: u64,
    tx: mpsc::Sender<JobProgress>,
) -> std::io::Result<()> {
    let mut lines = BufReader::new(stdout).lines();
    let mut current = JobProgress {
        total_frames,
        ..JobProgress::default()
    };
    while let Some(line) = lines.next_line().await? {
        if apply_progress_line(&mut current, &line) {
            let _ = tx.try_send(current.clone());
        }
    }
    Ok(())
}

pub(crate) async fn stderr_tail(mut pipe: impl AsyncRead + Unpin) -> std::io::Result<String> {
    const LIMIT: usize = 8192;
    let mut tail = Vec::with_capacity(LIMIT * 2);
    let mut buffer = [0; LIMIT];
    loop {
        let n = pipe.read(&mut buffer).await?;
        if n == 0 {
            break;
        }
        tail.extend_from_slice(&buffer[..n]);
        tail.drain(..tail.len().saturating_sub(LIMIT));
    }
    Ok(String::from_utf8_lossy(&tail).trim().to_owned())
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

    #[tokio::test]
    async fn noisy_stderr_keeps_only_the_tail() {
        let mut data = vec![0xff; 500_000];
        data.extend_from_slice(b"final error");
        let tail = super::stderr_tail(data.as_slice())
            .await
            .expect("read stderr");
        assert!(tail.ends_with("final error"));
        assert_eq!(tail.chars().count(), 8192);
    }
}
