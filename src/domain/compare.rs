use crate::domain::preset::ShaderPreset;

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
