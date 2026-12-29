use serde::{Deserialize, Serialize};

/// Threshold on mean absolute luma difference (0.0..=1.0) marking a hard scene cut.
pub const SCENE_CUT_THRESHOLD: f64 = 0.25;

/// Optional output frame-rate target applied during sample verification and batch encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OutputFps {
    #[default]
    Source,
    Fps48,
    Fps60,
}

impl OutputFps {
    pub const ALL: [OutputFps; 3] = [Self::Source, Self::Fps48, Self::Fps60];

    pub fn index(self) -> usize {
        match self {
            Self::Source => 0,
            Self::Fps48 => 1,
            Self::Fps60 => 2,
        }
    }

    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or(Self::Source)
    }

    pub fn target_fps(self) -> Option<f64> {
        match self {
            Self::Source => None,
            Self::Fps48 => Some(48.0),
            Self::Fps60 => Some(60.0),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Source => "Source",
            Self::Fps48 => "48 fps",
            Self::Fps60 => "60 fps",
        }
    }

    pub fn requires_rife(self) -> bool {
        self.target_fps().is_some()
    }

    /// Returns true when the source rate is meaningfully below the requested output rate.
    pub fn needs_interpolation(self, source_fps: f64) -> bool {
        let Some(target) = self.target_fps() else {
            return false;
        };
        source_fps.is_finite() && source_fps > 0.0 && source_fps < target - 0.05
    }

    /// Effective output frame rate for a given source stream.
    pub fn effective_fps(self, source_fps: f64) -> f64 {
        if self.needs_interpolation(source_fps) {
            self.target_fps().unwrap_or(source_fps)
        } else {
            source_fps
        }
    }

    /// Expected total output frame count for a given source frame count and rate.
    pub fn output_frame_count(self, source_frames: u64, source_fps: f64) -> u64 {
        if !self.needs_interpolation(source_fps) || source_frames == 0 {
            return source_frames;
        }
        let target = self.target_fps().unwrap_or(source_fps);
        let duration = source_frames as f64 / source_fps;
        (duration * target).round().max(1.0) as u64
    }
}

/// Mapping from a target frame timestamp to its surrounding source frame pair.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameMapping {
    pub left: usize,
    pub right: usize,
    pub frac: f64,
}

impl FrameMapping {
    /// Returns the source index to substitute if interpolation is skipped, or `None` to interpolate.
    pub fn direct_source_index(self, cut_after_left: bool) -> Option<usize> {
        if self.left == self.right || self.frac <= 0.02 {
            return Some(self.left);
        }
        if self.frac >= 0.98 {
            return Some(self.right);
        }
        if cut_after_left {
            return Some(if self.frac < 0.5 {
                self.left
            } else {
                self.right
            });
        }
        None
    }
}

/// Maps a local target timestamp (in source-frame units) into a source pair inside `0..src_len`.
pub fn map_frame_position(src_pos: f64, src_len: usize) -> FrameMapping {
    if src_len <= 1 {
        return FrameMapping {
            left: 0,
            right: 0,
            frac: 0.0,
        };
    }
    let last = src_len - 1;
    let clamped = src_pos.clamp(0.0, last as f64);
    let left = (clamped.floor() as usize).min(last);
    let right = (left + 1).min(last);
    let frac = (clamped - left as f64).clamp(0.0, 1.0);
    FrameMapping { left, right, frac }
}

/// Computes normalized mean absolute difference (0.0..=1.0) between two equal-sized gray frames.
pub fn scene_diff(prev_gray: &[u8], curr_gray: &[u8]) -> f64 {
    let len = prev_gray.len().min(curr_gray.len());
    if len == 0 {
        return 0.0;
    }
    let sum: u64 = prev_gray[..len]
        .iter()
        .zip(&curr_gray[..len])
        .map(|(&a, &b)| u64::from(a.abs_diff(b)))
        .sum();
    sum as f64 / (len as f64 * 255.0)
}

#[cfg(test)]
mod tests {
    use super::{OutputFps, SCENE_CUT_THRESHOLD, map_frame_position, scene_diff};

    #[test]
    fn output_fps_skips_interpolation_when_source_meets_target() {
        assert!(!OutputFps::Source.needs_interpolation(23.976));
        assert!(OutputFps::Fps48.needs_interpolation(23.976));
        assert!(OutputFps::Fps60.needs_interpolation(23.976));
        assert!(!OutputFps::Fps48.needs_interpolation(48.0));
        assert!(!OutputFps::Fps60.needs_interpolation(59.97));
        assert_eq!(OutputFps::Fps60.output_frame_count(24, 24.0), 60);
        assert_eq!(OutputFps::Fps48.output_frame_count(24, 24.0), 48);
        assert_eq!(OutputFps::Fps48.output_frame_count(60, 60.0), 60);
    }

    #[test]
    fn frame_mapping_substitutes_anchor_or_cut_neighbor() {
        let on_anchor = map_frame_position(2.01, 10);
        assert_eq!(on_anchor.direct_source_index(false), Some(2));

        let mid = map_frame_position(2.4, 10);
        assert_eq!(mid.direct_source_index(false), None);
        assert_eq!(mid.direct_source_index(true), Some(2));

        let late_cut = map_frame_position(2.7, 10);
        assert_eq!(late_cut.direct_source_index(true), Some(3));

        let end = map_frame_position(99.0, 10);
        assert_eq!(end.direct_source_index(false), Some(9));
    }

    #[test]
    fn scene_diff_distinguishes_identical_and_cut_frames() {
        let black = vec![16u8; 64];
        let bright = vec![235u8; 64];
        assert_eq!(scene_diff(&black, &black), 0.0);
        assert!(scene_diff(&black, &bright) > SCENE_CUT_THRESHOLD);
        assert_eq!(scene_diff(&[], &[]), 0.0);
    }
}
