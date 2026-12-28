use crate::domain::preset::ShaderPreset;

/// Viewport comparison layout mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompareMode {
    #[default]
    Split,
    SideBySide,
    LeftOnly,
    RightOnly,
}

impl CompareMode {
    pub fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::SideBySide,
            2 => Self::LeftOnly,
            3 => Self::RightOnly,
            _ => Self::Split,
        }
    }
}

/// Source rendered into either side of the comparison canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotSource {
    Original,
    Preset(ShaderPreset),
    EncodedSample,
}

impl SlotSource {
    pub fn label(self, crf: u8) -> String {
        match self {
            Self::Original => "Original · bicubic".to_string(),
            Self::Preset(preset) => format!("{} · libplacebo", preset.short_label()),
            Self::EncodedSample => format!("Baked · libx265 slow CRF {crf}"),
        }
    }
}

/// Zoom presets matching the viewport pill strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ZoomLevel {
    #[default]
    Fit,
    X1,
    X2,
    X4,
}

impl ZoomLevel {
    pub fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::X1,
            2 => Self::X2,
            3 => Self::X4,
            _ => Self::Fit,
        }
    }
}

/// Clamps split divider position to a safe interactive range.
pub fn clamp_split(ratio: f32) -> f32 {
    ratio.clamp(0.02, 0.98)
}

#[cfg(test)]
mod tests {
    use super::clamp_split;

    #[test]
    fn split_ratio_clamps_to_bounds() {
        assert!((clamp_split(-0.5) - 0.02).abs() < 0.001);
        assert!((clamp_split(1.4) - 0.98).abs() < 0.001);
        assert!((clamp_split(0.5) - 0.5).abs() < 0.001);
    }
}
