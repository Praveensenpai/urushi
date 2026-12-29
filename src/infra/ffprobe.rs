use std::path::Path;

use super::tools::async_command;
use serde_json::Value;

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
    pub pixel_format: String,
    pub attachments: usize,
    pub audio_streams: usize,
    pub subtitle_streams: usize,
    pub file_size_bytes: u64,
}

impl MediaInfo {
    pub fn frame_timestamp(&self, target: f64) -> f64 {
        if self.estimated_frames == 0 {
            return target.max(0.0);
        }
        let last = self.estimated_frames.saturating_sub(1) as f64;
        (target * self.fps).round().clamp(0.0, last) / self.fps
    }
}

/// Probes container dimensions, duration, fps, and stream counts.
pub async fn probe_media(path: &Path) -> Result<MediaInfo, AppError> {
    tokio::time::timeout(std::time::Duration::from_secs(30), read_media(path))
        .await
        .map_err(|_| AppError::Verify("ffprobe timed out after 30s".into()))?
}

async fn read_media(path: &Path) -> Result<MediaInfo, AppError> {
    let out = async_command("ffprobe")
        .kill_on_drop(true)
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
    let mut info = parse_media_json(&json)?;
    if info.file_size_bytes == 0 {
        info.file_size_bytes = tokio::fs::metadata(path)
            .await
            .ok()
            .map(|m| m.len())
            .unwrap_or(0);
    }
    Ok(info)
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
        .and_then(Value::as_str)
        .and_then(parse_ratio)
        .or_else(|| {
            video
                .get("r_frame_rate")
                .and_then(Value::as_str)
                .and_then(parse_ratio)
        })
        .unwrap_or(23.976);

    let duration_secs = video_duration(video, json);
    let estimated_frames = (duration_secs * fps).round() as u64;
    let stream_count = |kind: &str| streams.iter().filter(|s| s["codec_type"] == kind).count();
    let file_size_bytes = json["format"]["size"]
        .as_str()
        .and_then(|s| s.parse::<u64>().ok())
        .or_else(|| json["format"]["size"].as_u64())
        .unwrap_or(0);

    Ok(MediaInfo {
        width,
        height,
        duration_secs,
        fps,
        estimated_frames,
        codec,
        pixel_format: video["pix_fmt"].as_str().unwrap_or_default().into(),
        attachments: stream_count("attachment"),
        audio_streams: stream_count("audio"),
        subtitle_streams: stream_count("subtitle"),
        file_size_bytes,
    })
}

fn video_duration(video: &Value, json: &Value) -> f64 {
    video["duration"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .or_else(|| {
            video["tags"]["DURATION"]
                .as_str()
                .and_then(crate::domain::format::parse_ffmpeg_time)
        })
        .filter(|duration| duration.is_finite() && *duration > 0.0)
        .or_else(|| json["format"]["duration"].as_str()?.parse().ok())
        .filter(|duration| duration.is_finite() && *duration > 0.0)
        .unwrap_or(0.0)
}

/// Verifies an encoded `.part.mkv` matches source duration, stream counts, and optional target fps.
pub async fn verify_encoded_output(
    source: &MediaInfo,
    output_path: &Path,
    dims: (u32, u32),
    expected_fps: Option<f64>,
) -> Result<MediaInfo, AppError> {
    let out = probe_media(output_path).await?;
    validate_output(source, &out, dims, expected_fps)?;
    Ok(out)
}

fn validate_output(
    source: &MediaInfo,
    out: &MediaInfo,
    dims: (u32, u32),
    expected_fps: Option<f64>,
) -> Result<(), AppError> {
    if (out.width, out.height) != dims
        || out.codec != "hevc"
        || out.pixel_format != crate::domain::config::ENCODER_PIX_FMT
    {
        return Err(AppError::Verify(
            "expected 10-bit HEVC at the selected resolution".into(),
        ));
    }
    if let Some(target_fps) = expected_fps
        && (out.fps - target_fps).abs() > 0.25
    {
        return Err(AppError::Verify(format!(
            "frame rate mismatch: expected {:.2} fps vs output {:.2} fps",
            target_fps, out.fps
        )));
    }
    if out.attachments != source.attachments {
        return Err(AppError::Verify("attachment count mismatch".into()));
    }
    let tolerance = (2.0 / source.fps).clamp(0.1, 1.5);
    if out.duration_secs <= 0.0 || (out.duration_secs - source.duration_secs).abs() > tolerance {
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
    Ok(())
}

fn parse_ratio(raw: &str) -> Option<f64> {
    let (num, den) = raw.split_once('/')?;
    let n: f64 = num.parse().ok()?;
    let d: f64 = den.parse().ok()?;
    if d <= 0.0 || n <= 0.0 || !(n / d).is_finite() {
        None
    } else {
        Some(n / d)
    }
}

#[cfg(test)]
mod tests {
    use super::parse_ratio;

    #[test]
    fn validates_video_format_duration_and_preserved_attachments() {
        let source = super::parse_media_json(&serde_json::json!({
            "streams": [
                {"codec_type":"video", "codec_name":"h264", "width":640, "height":360},
                {"codec_type":"attachment"}
            ],
            "format":{"duration":"25.0"}
        }))
        .expect("input metadata");
        let mut out = source.clone();
        let dims = (640, 360);
        assert!(super::validate_output(&source, &out, dims, None).is_err());
        out.codec = "hevc".into();
        out.pixel_format = "yuv420p10le".into();
        assert!(super::validate_output(&source, &out, dims, None).is_ok());
        assert!(super::validate_output(&source, &out, (1920, 1080), None).is_err());
        assert!(super::validate_output(&source, &out, dims, Some(60.0)).is_err());
        out.fps = 60.0;
        assert!(super::validate_output(&source, &out, dims, Some(60.0)).is_ok());
        out.fps = source.fps;
        out.duration_secs = 24.0;
        assert!(super::validate_output(&source, &out, dims, None).is_err());
        out.duration_secs = source.duration_secs;
        out.attachments = 0;
        assert!(super::validate_output(&source, &out, dims, None).is_err());
    }

    #[test]
    fn parses_rational_fps() {
        let fps = parse_ratio("24000/1001").expect("valid ratio");
        assert!((fps - 23.976).abs() < 0.01);
        assert_eq!(parse_ratio("24/0"), None);
        assert_eq!(parse_ratio("0/1"), None);
    }

    #[test]
    fn steps_at_source_rate_and_stops_before_eof() {
        let media = super::parse_media_json(&serde_json::json!({
            "streams": [{"codec_type":"video", "tags":{"DURATION":"00:00:12.000"}, "avg_frame_rate":"0/0", "r_frame_rate":"30/1"}],
            "format": {"duration":"12.037"}
        }))
        .expect("test video");
        assert_eq!(media.frame_timestamp(2.0 + 1.0 / 30.0), 61.0 / 30.0);
        assert_eq!(media.frame_timestamp(12.004), 359.0 / 30.0);
        assert_eq!(media.frame_timestamp(-1.0), 0.0);
        assert_eq!(media.file_size_bytes, 0);
    }

    #[test]
    fn parses_format_size_and_defaults_missing_to_zero() {
        let with_str_size = super::parse_media_json(&serde_json::json!({
            "streams": [{"codec_type":"video", "avg_frame_rate":"24/1"}],
            "format": {"duration":"10.0", "size":"12345678"}
        }))
        .expect("video with string size");
        assert_eq!(with_str_size.file_size_bytes, 12_345_678);

        let with_bad_size = super::parse_media_json(&serde_json::json!({
            "streams": [{"codec_type":"video", "avg_frame_rate":"24/1"}],
            "format": {"duration":"10.0", "size":"not-a-number"}
        }))
        .expect("video with invalid size");
        assert_eq!(with_bad_size.file_size_bytes, 0);
    }
}
