use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::domain::fps::OutputFps;
use crate::domain::preset::ShaderPreset;

/// Locked encoding constants: always libx265, slow preset, 10-bit 4:2:0.
pub const ENCODER_CODEC: &str = "libx265";
pub const ENCODER_PRESET: &str = "slow";
pub const ENCODER_PIX_FMT: &str = "yuv420p10le";
pub const DEFAULT_OUTPUT_TEMPLATE: &str = "{name}.urushi.mkv";

/// User-selectable CRF quality levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CrfChoice {
    #[default]
    Crf14,
    Crf16,
}

impl CrfChoice {
    pub fn value(self) -> u8 {
        match self {
            Self::Crf14 => 14,
            Self::Crf16 => 16,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Crf14 => 0,
            Self::Crf16 => 1,
        }
    }

    pub fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::Crf16,
            _ => Self::Crf14,
        }
    }
}

/// Output resolution target applied identically to preview and encode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ResolutionTarget {
    #[default]
    P1080,
    P1440,
    P2160,
    Source,
}

impl ResolutionTarget {
    pub const ALL: [ResolutionTarget; 4] = [Self::P1080, Self::P1440, Self::P2160, Self::Source];

    pub fn index(self) -> usize {
        match self {
            Self::P1080 => 0,
            Self::P1440 => 1,
            Self::P2160 => 2,
            Self::Source => 3,
        }
    }

    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or(Self::P1080)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::P1080 => "1920x1080",
            Self::P1440 => "2560x1440",
            Self::P2160 => "3840x2160",
            Self::Source => "Source",
        }
    }

    pub fn dimensions(self, src_w: u32, src_h: u32) -> (u32, u32) {
        let target_h = match self {
            Self::P1080 => 1080,
            Self::P1440 => 1440,
            Self::P2160 => 2160,
            Self::Source => return (even(src_w), even(src_h)),
        };
        if src_h == 0 || src_w == 0 {
            return (1920, target_h);
        }
        let scaled_w = ((u64::from(src_w) * u64::from(target_h)) / u64::from(src_h)) as u32;
        (even(scaled_w), even(target_h))
    }
}

fn even(val: u32) -> u32 {
    if val.is_multiple_of(2) {
        val.max(2)
    } else {
        val.saturating_add(1)
    }
}

/// Complete encoding configuration shared by preview, sample verify, and batch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncodeConfig {
    pub preset: ShaderPreset,
    pub crf: CrfChoice,
    pub resolution: ResolutionTarget,
    #[serde(default)]
    pub output_fps: OutputFps,
    #[serde(default)]
    pub include_beta: bool,
    pub output_template: String,
    pub output_dir: Option<PathBuf>,
    pub skip_if_done: bool,
    pub shader_dir_override: Option<PathBuf>,
}

impl Default for EncodeConfig {
    fn default() -> Self {
        Self {
            preset: ShaderPreset::default(),
            crf: CrfChoice::default(),
            resolution: ResolutionTarget::default(),
            output_fps: OutputFps::default(),
            include_beta: false,
            output_template: DEFAULT_OUTPUT_TEMPLATE.to_string(),
            output_dir: None,
            skip_if_done: true,
            shader_dir_override: None,
        }
    }
}

/// Inputs for building an ffmpeg encode command.
pub struct EncodeRequest<'a> {
    pub input: &'a Path,
    pub output: &'a Path,
    pub filter_graph: &'a str,
    pub sample_window: Option<(f64, u32)>,
}

impl EncodeConfig {
    /// Escapes a filesystem path for use inside an ffmpeg filter option value.
    pub fn escape_filter_path(path: &Path) -> String {
        // FFmpeg parses the filter graph first, then the option list. Escape inside out.
        fn escape(raw: &str, special: &str) -> String {
            let mut out = String::with_capacity(raw.len() + 8);
            for ch in raw.chars() {
                if special.contains(ch) {
                    out.push('\\');
                }
                out.push(ch);
            }
            out
        }
        let raw = path.to_string_lossy();
        #[cfg(windows)]
        let raw = raw.replace('\\', "/");
        escape(&escape(&raw, "\\':"), "\\',;[]")
    }

    /// Builds the libplacebo video filter string shared by preview and final encode.
    pub fn libplacebo_filter(
        dims: (u32, u32),
        bundle_path: &Path,
        cache_dir: Option<&Path>,
        format: &str,
    ) -> String {
        let (w, h) = dims;
        let shader = Self::escape_filter_path(bundle_path);
        let mut parts = vec![
            format!("w={w}"),
            format!("h={h}"),
            format!("custom_shader_path={shader}"),
            format!("format={format}"),
        ];
        if let Some(dir) = cache_dir {
            parts.push(format!("shader_cache={}", Self::escape_filter_path(dir)));
        }
        format!("libplacebo={}", parts.join(":"))
    }

    /// Builds ffmpeg arguments for a full encode or bounded frame-accurate sample encode.
    pub fn build_encode_args(&self, req: &EncodeRequest<'_>) -> Vec<String> {
        let mut args = vec![
            "-hide_banner".into(),
            "-loglevel".into(),
            "error".into(),
            "-y".into(),
        ];
        if let Some((start_secs, duration_secs)) = req.sample_window {
            // Accurate input seeking avoids running the shaders over the lead-in.
            // Trim copied streams at zero so keyframe preroll stays out of the sample.
            args.extend([
                "-ss".to_string(),
                format!("{start_secs:.6}"),
                "-i".to_string(),
                req.input.to_string_lossy().into_owned(),
                "-ss".to_string(),
                "0".to_string(),
                "-t".to_string(),
                duration_secs.to_string(),
            ]);
        } else {
            args.extend(["-i".to_string(), req.input.to_string_lossy().into_owned()]);
        }
        args.extend([
            "-map".to_string(),
            "0".to_string(),
            "-vf".to_string(),
            req.filter_graph.to_string(),
            "-c:v".to_string(),
            ENCODER_CODEC.to_string(),
            "-preset".to_string(),
            ENCODER_PRESET.to_string(),
            "-crf".to_string(),
            self.crf.value().to_string(),
            "-pix_fmt".to_string(),
            ENCODER_PIX_FMT.to_string(),
            "-c:a".to_string(),
            "copy".to_string(),
            "-c:s".to_string(),
            "copy".to_string(),
            "-c:t".to_string(),
            "copy".to_string(),
            "-progress".to_string(),
            "pipe:1".to_string(),
            "-nostats".to_string(),
            req.output.to_string_lossy().into_owned(),
        ]);
        args
    }

    /// Computes final `.mkv` path from input file and configured template.
    pub fn resolve_output_path(&self, input: &Path) -> PathBuf {
        let stem = input
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "output".to_string());
        let template = if self.output_template.trim().is_empty() {
            DEFAULT_OUTPUT_TEMPLATE
        } else {
            self.output_template.trim()
        };
        let mut file_name = template.replace("{name}", &stem);
        if !file_name.ends_with(".mkv") {
            file_name.push_str(".mkv");
        }
        let parent = self
            .output_dir
            .as_deref()
            .or_else(|| input.parent())
            .unwrap_or_else(|| Path::new("."));
        parent.join(file_name)
    }

    /// Returns the atomic temporary `.part.mkv` path alongside a target `.mkv`.
    pub fn part_path(final_path: &Path) -> PathBuf {
        let name = final_path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "output.mkv".to_string());
        let part_name = if let Some(base) = name.strip_suffix(".mkv") {
            format!("{base}.part.mkv")
        } else {
            format!("{name}.part.mkv")
        };
        final_path.with_file_name(part_name)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{CrfChoice, EncodeConfig, EncodeRequest, ResolutionTarget};

    #[test]
    fn escapes_drive_letters_and_filter_delimiters() {
        let path = Path::new("C:/O'Neil/One, Two/[A].glsl");
        assert_eq!(
            EncodeConfig::escape_filter_path(path),
            r"C\\:/O\\\'Neil/One\, Two/\[A\].glsl"
        );
    }

    #[test]
    fn encode_args_lock_libx265_slow_10bit_and_stream_copy() {
        let cfg = EncodeConfig {
            crf: CrfChoice::Crf16,
            ..EncodeConfig::default()
        };
        let args = cfg.build_encode_args(&EncodeRequest {
            input: Path::new("/tmp/in.mkv"),
            output: Path::new("/tmp/out.part.mkv"),
            filter_graph: "libplacebo=w=1920:h=1080:format=yuv420p10le",
            sample_window: None,
        });
        assert!(args.windows(2).any(|w| w == ["-c:v", "libx265"]));
        assert!(args.windows(2).any(|w| w == ["-preset", "slow"]));
        assert!(args.windows(2).any(|w| w == ["-crf", "16"]));
        assert!(args.windows(2).any(|w| w == ["-pix_fmt", "yuv420p10le"]));
        assert!(args.windows(2).any(|w| w == ["-c:a", "copy"]));
        assert!(args.windows(2).any(|w| w == ["-c:s", "copy"]));
        assert!(args.windows(2).any(|w| w == ["-c:t", "copy"]));
    }

    #[test]
    fn sample_window_uses_hybrid_accurate_seek() {
        let cfg = EncodeConfig::default();
        let args = cfg.build_encode_args(&EncodeRequest {
            input: Path::new("/tmp/in.mkv"),
            output: Path::new("/tmp/sample.part.mkv"),
            filter_graph: "libplacebo=w=1920:h=1080:format=yuv420p10le",
            sample_window: Some((149.172, 5)),
        });
        let input_idx = args.iter().position(|a| a == "-i").expect("missing -i");
        let ss_positions: Vec<usize> = args
            .iter()
            .enumerate()
            .filter(|(_, a)| *a == "-ss")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(ss_positions.len(), 2);
        assert!(ss_positions[0] < input_idx);
        assert!(ss_positions[1] > input_idx);
        assert_eq!(args[ss_positions[0] + 1], "149.172000");
        assert_eq!(args[ss_positions[1] + 1], "0");
        assert!(args.windows(2).any(|pair| pair == ["-t", "5"]));
    }

    #[test]
    fn output_and_part_paths_preserve_mkv() {
        let cfg = EncodeConfig::default();
        let out = cfg.resolve_output_path(Path::new("/videos/ep01.mkv"));
        assert_eq!(out, Path::new("/videos/ep01.urushi.mkv"));
        assert_eq!(
            EncodeConfig::part_path(&out),
            Path::new("/videos/ep01.urushi.part.mkv")
        );
    }

    #[test]
    fn aspect_preserving_dimensions_are_even() {
        assert_eq!(ResolutionTarget::P1080.dimensions(1280, 720), (1920, 1080));
        assert_eq!(ResolutionTarget::P1440.dimensions(1920, 1080), (2560, 1440));
        assert_eq!(
            ResolutionTarget::Source.dimensions(1919, 1079),
            (1920, 1080)
        );
    }
}
