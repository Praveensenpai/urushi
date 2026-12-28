/// Formats seconds as `HH:MM:SS.mmm`.
pub fn format_timestamp(secs: f64) -> String {
    let clamped = secs.max(0.0);
    let total_ms = (clamped * 1000.0).round() as u64;
    let ms = total_ms % 1000;
    let total_s = total_ms / 1000;
    let s = total_s % 60;
    let total_m = total_s / 60;
    let m = total_m % 60;
    let h = total_m / 60;
    format!("{h:02}:{m:02}:{s:02}.{ms:03}")
}

/// Formats bytes using binary units (`B`, `KiB`, `MiB`, `GiB`).
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.0} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

/// Formats a duration in seconds as compact human text (`12m 34s`).
pub fn format_duration(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m {s:02}s")
    } else {
        format!("{s}s")
    }
}

/// Formats frames-per-second throughput.
pub fn format_fps(fps: f64) -> String {
    if fps <= 0.0 {
        "—".to_string()
    } else {
        format!("{fps:.2} fps")
    }
}

/// Parses an ffmpeg `out_time` string (`HH:MM:SS.micros`) into seconds.
pub fn parse_ffmpeg_time(raw: &str) -> Option<f64> {
    let mut parts = raw.trim().split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let s: f64 = parts.next()?.parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + s)
}

#[cfg(test)]
mod tests {
    use super::{format_bytes, format_duration, format_timestamp, parse_ffmpeg_time};

    #[test]
    fn formats_timestamps_and_durations() {
        assert_eq!(format_timestamp(12.345), "00:00:12.345");
        assert_eq!(format_timestamp(3725.004), "01:02:05.004");
        assert_eq!(format_duration(754.0), "12m 34s");
        assert_eq!(format_duration(3720.0), "1h 02m");
    }

    #[test]
    fn formats_bytes_and_parses_ffmpeg_time() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2 * 1024 * 1024), "2.0 MiB");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.00 GiB");
        assert_eq!(parse_ffmpeg_time("00:01:02.500000"), Some(62.5));
        assert_eq!(parse_ffmpeg_time("N/A"), None);
    }
}
