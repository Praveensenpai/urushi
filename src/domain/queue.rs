use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::domain::config::{CrfChoice, ResolutionTarget};
use crate::domain::fps::OutputFps;
use crate::domain::preset::ShaderPreset;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobState {
    Pending,
    Probing,
    Encoding,
    Verifying,
    Done,
    Skipped,
    Failed,
    Cancelled,
}

impl JobState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::Probing => "Probing",
            Self::Encoding => "Encoding",
            Self::Verifying => "Verifying",
            Self::Done => "Done",
            Self::Skipped => "Skipped",
            Self::Failed => "Failed",
            Self::Cancelled => "Cancelled",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JobProgress {
    pub frame: u64,
    pub total_frames: u64,
    pub fps: f64,
    pub out_time_secs: f64,
    pub out_size_bytes: u64,
    pub bitrate_kbps: f64,
}

impl JobProgress {
    pub fn fraction(&self, duration_secs: f64) -> f32 {
        if self.total_frames > 0 {
            return (self.frame as f32 / self.total_frames as f32).clamp(0.0, 1.0);
        }
        if duration_secs > 0.0 {
            return (self.out_time_secs / duration_secs).clamp(0.0, 1.0) as f32;
        }
        0.0
    }

    pub fn eta_secs(&self, duration_secs: f64) -> Option<f64> {
        if self.total_frames > 0 && self.fps > 0.05 && self.frame < self.total_frames {
            let remaining = (self.total_frames - self.frame) as f64;
            return Some(remaining / self.fps);
        }
        let _ = duration_secs;
        None
    }
}

/// Input measurements used to construct a `SampleEstimate`.
pub struct SampleMeasurement {
    pub start_secs: f64,
    pub requested_secs: u32,
    pub actual_duration_secs: f64,
    pub wall_secs: f64,
    pub output_bytes: u64,
    pub source_fps: f64,
    pub sample_path: PathBuf,
}

/// Measured results from a real 5s / 10s sample encode.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SampleEstimate {
    pub start_secs: f64,
    pub requested_secs: u32,
    pub actual_duration_secs: f64,
    pub wall_secs: f64,
    pub fps: f64,
    pub output_bytes: u64,
    pub est_min_per_24m_ep: f64,
    pub est_gib_per_24m_ep: f64,
    pub sample_path: PathBuf,
}

impl SampleEstimate {
    pub fn from_measurement(m: SampleMeasurement) -> Self {
        let dur = if m.actual_duration_secs > 0.0 {
            m.actual_duration_secs
        } else {
            f64::from(m.requested_secs.max(1))
        };
        let safe_wall = m.wall_secs.max(0.05);
        let frames = dur * m.source_fps.max(1.0);
        let fps = frames / safe_wall;
        let ep_secs = 24.0 * 60.0;
        let factor = ep_secs / dur;
        let est_min_per_24m_ep = (safe_wall * factor) / 60.0;
        let est_gib_per_24m_ep = (m.output_bytes as f64 * factor) / (1024.0 * 1024.0 * 1024.0);
        Self {
            start_secs: m.start_secs,
            requested_secs: m.requested_secs,
            actual_duration_secs: dur,
            wall_secs: m.wall_secs,
            fps,
            output_bytes: m.output_bytes,
            est_min_per_24m_ep,
            est_gib_per_24m_ep,
            sample_path: m.sample_path,
        }
    }

    pub fn covers_timestamp(&self, ts_secs: f64) -> bool {
        ts_secs >= self.start_secs
            && ts_secs
                < self.start_secs
                    + self
                        .actual_duration_secs
                        .min(f64::from(self.requested_secs))
    }

    pub fn est_bytes_for_duration(&self, duration_secs: f64) -> u64 {
        if !duration_secs.is_finite()
            || duration_secs <= 0.0
            || !self.actual_duration_secs.is_finite()
            || self.actual_duration_secs <= 0.0
        {
            return 0;
        }
        let scaled = self.output_bytes as f64 * (duration_secs / self.actual_duration_secs);
        if !scaled.is_finite() || scaled <= 0.0 {
            return 0;
        }
        scaled.round() as u64
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueItem {
    pub id: u64,
    pub input_path: PathBuf,
    pub output_path: PathBuf,
    pub preset: ShaderPreset,
    pub crf: CrfChoice,
    pub resolution: ResolutionTarget,
    #[serde(default)]
    pub output_fps: OutputFps,
    pub state: JobState,
    pub duration_secs: f64,
    pub progress: JobProgress,
    pub error_message: Option<String>,
}

impl QueueItem {
    pub fn file_name(&self) -> String {
        self.input_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.input_path.to_string_lossy().into_owned())
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{JobProgress, SampleEstimate, SampleMeasurement};

    #[test]
    fn sample_estimate_projects_24m_episode() {
        let est = SampleEstimate::from_measurement(SampleMeasurement {
            start_secs: 12.0,
            requested_secs: 5,
            actual_duration_secs: 10.0,
            wall_secs: 60.0,
            output_bytes: 10 * 1024 * 1024,
            source_fps: 24.0,
            sample_path: PathBuf::from("/tmp/sample.mkv"),
        });
        assert!(est.covers_timestamp(12.0));
        assert!(est.covers_timestamp(16.95));
        assert!(!est.covers_timestamp(17.0));
        assert!(!est.covers_timestamp(30.0));
        assert!((est.fps - 4.0).abs() < 0.01);
        assert!((est.est_min_per_24m_ep - 144.0).abs() < 0.1);
        assert!((est.est_gib_per_24m_ep - 1.40625).abs() < 0.01);
    }

    #[test]
    fn sample_estimate_scales_bytes_for_duration() {
        let mut est = SampleEstimate::from_measurement(SampleMeasurement {
            start_secs: 0.0,
            requested_secs: 5,
            actual_duration_secs: 10.0,
            wall_secs: 20.0,
            output_bytes: 2 * 1024 * 1024,
            source_fps: 24.0,
            sample_path: PathBuf::from("/tmp/sample.mkv"),
        });
        assert_eq!(est.est_bytes_for_duration(5.0), 1024 * 1024);
        assert_eq!(est.est_bytes_for_duration(60.0), 12 * 1024 * 1024);
        assert_eq!(est.est_bytes_for_duration(0.0), 0);
        assert_eq!(est.est_bytes_for_duration(-10.0), 0);
        assert_eq!(est.est_bytes_for_duration(f64::NAN), 0);
        assert_eq!(est.est_bytes_for_duration(f64::INFINITY), 0);

        est.actual_duration_secs = 0.0;
        assert_eq!(est.est_bytes_for_duration(60.0), 0);
    }

    #[test]
    fn progress_fraction_and_eta_compute_cleanly() {
        let p = JobProgress {
            frame: 120,
            total_frames: 240,
            fps: 4.0,
            out_time_secs: 5.0,
            out_size_bytes: 0,
            bitrate_kbps: 0.0,
        };
        assert!((p.fraction(10.0) - 0.5).abs() < 0.001);
        assert_eq!(p.eta_secs(10.0), Some(30.0));
    }
}
