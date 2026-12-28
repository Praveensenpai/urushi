use std::path::Path;

use serde_json::Value;
use tokio::process::Command;

use crate::error::AppError;

/// Metadata extracted from a video container via ffprobe.
#[derive(Debug, Clone)]
pub struct MediaInfo {
    pub width: u32,
    pub height: u32,
    pub duration_secs: f64,
    pub fps: f64,
    pub estimated_frames: u64,
    pub codec: String,
    pub audio_streams: usize,
    pub subtitle_streams: usize,
}

/// Probes container dimensions, duration, fps, and stream counts.
pub async fn probe_media(path: &Path) -> Result<MediaInfo, AppError> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(path)
        .output()
        .await
        .map_err(|source| AppError::ProcessSpawn {
            tool: "ffprobe".to_string(),
            source,
        })?;

    if !out.status.success() {
        return Err(AppError::ProcessFailed {
            tool: "ffprobe".to_string(),
            code: out.status.code(),
            stderr: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        });
    }

    let json: Value = serde_json::from_slice(&out.stdout)?;
    parse_media_json(&json)
}

fn parse_media_json(json: &Value) -> Result<MediaInfo, AppError> {
    let streams = json
        .get("streams")
        .and_then(Value::as_array)
        .ok_or_else(|| AppError::Verify("missing streams array".to_string()))?;

    let video = streams
        .iter()
        .find(|s| s.get("codec_type").and_then(Value::as_str) == Some("video"))
        .ok_or_else(|| AppError::Verify("no video stream found".to_string()))?;

    let width = video.get("width").and_then(Value::as_u64).unwrap_or(0) as u32;
    let height = video.get("height").and_then(Value::as_u64).unwrap_or(0) as u32;
    let codec = video
        .get("codec_name")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_string();

    let fps = video
        .get("avg_frame_rate")
        .or_else(|| video.get("r_frame_rate"))
        .and_then(Value::as_str)
        .and_then(parse_ratio)
        .unwrap_or(23.976);

    let duration_secs = json
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(Value::as_str)
        .and_then(|d| d.parse::<f64>().ok())
        .unwrap_or(0.0);

    let estimated_frames = if duration_secs > 0.0 && fps > 0.0 {
        (duration_secs * fps).round() as u64
    } else {
        0
    };

    let audio_streams = streams
        .iter()
        .filter(|s| s.get("codec_type").and_then(Value::as_str) == Some("audio"))
        .count();
    let subtitle_streams = streams
        .iter()
        .filter(|s| s.get("codec_type").and_then(Value::as_str) == Some("subtitle"))
        .count();

    Ok(MediaInfo {
        width,
        height,
        duration_secs,
        fps,
        estimated_frames,
        codec,
        audio_streams,
        subtitle_streams,
    })
}

/// Verifies an encoded `.part.mkv` matches source duration and stream counts.
pub async fn verify_encoded_output(
    source: &MediaInfo,
    output_path: &Path,
) -> Result<MediaInfo, AppError> {
    let out = probe_media(output_path).await?;
    let tolerance = (source.duration_secs * 0.02).max(1.5);
    if (out.duration_secs - source.duration_secs).abs() > tolerance {
        return Err(AppError::Verify(format!(
            "duration mismatch: source {:.2}s vs output {:.2}s",
            source.duration_secs, out.duration_secs
        )));
    }
    if out.audio_streams != source.audio_streams {
        return Err(AppError::Verify(format!(
            "audio stream mismatch: source {} vs output {}",
            source.audio_streams, out.audio_streams
        )));
    }
    if out.subtitle_streams != source.subtitle_streams {
        return Err(AppError::Verify(format!(
            "subtitle stream mismatch: source {} vs output {}",
            source.subtitle_streams, out.subtitle_streams
        )));
    }
    Ok(out)
}

fn parse_ratio(raw: &str) -> Option<f64> {
    let (num, den) = raw.split_once('/')?;
    let n: f64 = num.parse().ok()?;
    let d: f64 = den.parse().ok()?;
    if d <= 0.0 { None } else { Some(n / d) }
}

#[cfg(test)]
mod tests {
    use super::parse_ratio;

    #[test]
    fn parses_rational_fps() {
        let fps = parse_ratio("24000/1001").expect("valid ratio");
        assert!((fps - 23.976).abs() < 0.01);
        assert_eq!(parse_ratio("24/0"), None);
    }
}
