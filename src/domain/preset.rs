use serde::{Deserialize, Serialize};

/// The six official Anime4K HQ presets (no LQ/Fast variants).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ShaderPreset {
    #[default]
    Mode1A,
    Mode2B,
    Mode3C,
    Mode4AA,
    Mode5BB,
    Mode6CA,
}

impl ShaderPreset {
    pub const ALL: [ShaderPreset; 6] = [
        Self::Mode1A,
        Self::Mode2B,
        Self::Mode3C,
        Self::Mode4AA,
        Self::Mode5BB,
        Self::Mode6CA,
    ];

    pub fn index(self) -> usize {
        match self {
            Self::Mode1A => 0,
            Self::Mode2B => 1,
            Self::Mode3C => 2,
            Self::Mode4AA => 3,
            Self::Mode5BB => 4,
            Self::Mode6CA => 5,
        }
    }

    pub fn from_index(idx: usize) -> Option<Self> {
        Self::ALL.get(idx).copied()
    }

    pub fn from_mode_number(mode: u8) -> Option<Self> {
        match mode {
            1..=6 => Self::from_index(usize::from(mode - 1)),
            _ => None,
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Mode1A => "Mode A HQ",
            Self::Mode2B => "Mode B HQ",
            Self::Mode3C => "Mode C HQ",
            Self::Mode4AA => "Mode A+A HQ",
            Self::Mode5BB => "Mode B+B HQ",
            Self::Mode6CA => "Mode C+A HQ",
        }
    }

    /// Ordered Anime4K GLSL filenames matching the official HQ templates.
    pub fn shaders(self) -> &'static [&'static str] {
        match self {
            Self::Mode1A => &[
                "Anime4K_Clamp_Highlights.glsl",
                "Anime4K_Restore_CNN_VL.glsl",
                "Anime4K_Upscale_CNN_x2_VL.glsl",
                "Anime4K_AutoDownscalePre_x2.glsl",
                "Anime4K_AutoDownscalePre_x4.glsl",
                "Anime4K_Upscale_CNN_x2_M.glsl",
            ],
            Self::Mode2B => &[
                "Anime4K_Clamp_Highlights.glsl",
                "Anime4K_Restore_CNN_Soft_VL.glsl",
                "Anime4K_Upscale_CNN_x2_VL.glsl",
                "Anime4K_AutoDownscalePre_x2.glsl",
                "Anime4K_AutoDownscalePre_x4.glsl",
                "Anime4K_Upscale_CNN_x2_M.glsl",
            ],
            Self::Mode3C => &[
                "Anime4K_Clamp_Highlights.glsl",
                "Anime4K_Upscale_Denoise_CNN_x2_VL.glsl",
                "Anime4K_AutoDownscalePre_x2.glsl",
                "Anime4K_AutoDownscalePre_x4.glsl",
                "Anime4K_Upscale_CNN_x2_M.glsl",
            ],
            Self::Mode4AA => &[
                "Anime4K_Clamp_Highlights.glsl",
                "Anime4K_Restore_CNN_VL.glsl",
                "Anime4K_Upscale_CNN_x2_VL.glsl",
                "Anime4K_Restore_CNN_M.glsl",
                "Anime4K_AutoDownscalePre_x2.glsl",
                "Anime4K_AutoDownscalePre_x4.glsl",
                "Anime4K_Upscale_CNN_x2_M.glsl",
            ],
            Self::Mode5BB => &[
                "Anime4K_Clamp_Highlights.glsl",
                "Anime4K_Restore_CNN_Soft_VL.glsl",
                "Anime4K_Upscale_CNN_x2_VL.glsl",
                "Anime4K_AutoDownscalePre_x2.glsl",
                "Anime4K_AutoDownscalePre_x4.glsl",
                "Anime4K_Restore_CNN_Soft_M.glsl",
                "Anime4K_Upscale_CNN_x2_M.glsl",
            ],
            Self::Mode6CA => &[
                "Anime4K_Clamp_Highlights.glsl",
                "Anime4K_Upscale_Denoise_CNN_x2_VL.glsl",
                "Anime4K_AutoDownscalePre_x2.glsl",
                "Anime4K_AutoDownscalePre_x4.glsl",
                "Anime4K_Restore_CNN_M.glsl",
                "Anime4K_Upscale_CNN_x2_M.glsl",
            ],
        }
    }

    pub fn unique_shader_files() -> Vec<&'static str> {
        let mut seen = Vec::new();
        for preset in Self::ALL {
            for file in preset.shaders() {
                if !seen.contains(file) {
                    seen.push(*file);
                }
            }
        }
        seen
    }
}

#[cfg(test)]
mod tests {
    use super::ShaderPreset;

    #[test]
    fn all_presets_are_hq_and_start_with_clamp() {
        assert_eq!(ShaderPreset::ALL.len(), 6);
        for preset in ShaderPreset::ALL {
            let shaders = preset.shaders();
            assert_eq!(shaders[0], "Anime4K_Clamp_Highlights.glsl");
            assert_eq!(
                *shaders.last().expect("preset must have shaders"),
                "Anime4K_Upscale_CNN_x2_M.glsl"
            );
            for file in shaders {
                assert!(!file.contains("_S.glsl"), "unexpected LQ shader: {file}");
                assert!(!file.contains("Fast"), "unexpected Fast shader: {file}");
            }
        }
    }

    #[test]
    fn mode_number_roundtrip() {
        assert_eq!(
            ShaderPreset::from_mode_number(1),
            Some(ShaderPreset::Mode1A)
        );
        assert_eq!(
            ShaderPreset::from_mode_number(6),
            Some(ShaderPreset::Mode6CA)
        );
        assert_eq!(ShaderPreset::from_mode_number(0), None);
        assert_eq!(ShaderPreset::from_mode_number(7), None);
    }
}
