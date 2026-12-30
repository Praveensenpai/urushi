use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::domain::preset::ShaderPreset;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckStatus {
    Pass,
    Warn,
    Fail,
}

impl CheckStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Warn => "WARN",
            Self::Fail => "FAIL",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeCheck {
    pub name: String,
    pub status: CheckStatus,
    pub detail: String,
    pub error_stderr: String,
    pub install_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncoderProbe {
    pub name: String,
    pub listed: bool,
    pub test_encode_ok: bool,
    pub status: CheckStatus,
    pub detail: String,
    pub error_stderr: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShaderAvailability {
    pub file: String,
    pub exists: bool,
    pub path: Option<PathBuf>,
}

/// Complete startup preflight report built by live subprocess checks.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProbeReport {
    pub ffmpeg_version: Option<String>,
    pub ffprobe_version: Option<String>,
    pub mpv_version: Option<String>,
    #[serde(default)]
    pub rife_available: bool,
    #[serde(default)]
    pub rife_model_dir: Option<PathBuf>,
    #[serde(default)]
    pub rife_supports_arbitrary_fps: bool,
    #[serde(default)]
    pub rife_detail: String,
    pub libplacebo_available: bool,
    pub gpu_test_ok: bool,
    pub gpu_detail: String,
    pub shader_dir: Option<PathBuf>,
    pub checks: Vec<ProbeCheck>,
    pub encoders: Vec<EncoderProbe>,
    pub shaders: Vec<ShaderAvailability>,
}

impl ProbeReport {
    pub fn ready_for_baking(&self) -> bool {
        let libx265_ok = self
            .encoders
            .iter()
            .any(|e| e.name == "libx265" && e.test_encode_ok);
        self.ffmpeg_version.is_some()
            && self.ffprobe_version.is_some()
            && self.libplacebo_available
            && self.gpu_test_ok
            && libx265_ok
    }

    pub fn rife_ready(&self) -> bool {
        self.rife_available && self.rife_model_dir.is_some() && self.rife_supports_arbitrary_fps
    }

    pub fn ready_for_fps(&self, fps: crate::domain::fps::OutputFps) -> bool {
        !fps.requires_rife() || self.rife_ready()
    }

    pub fn missing_shaders_for(&self, preset: ShaderPreset) -> Vec<&'static str> {
        let mut missing = Vec::new();
        for file in preset.shaders() {
            let found = self.shaders.iter().any(|s| s.file == *file && s.exists);
            if !found {
                missing.push(*file);
            }
        }
        missing
    }

    pub fn preset_available(&self, preset: ShaderPreset) -> bool {
        self.gpu_test_ok && self.missing_shaders_for(preset).is_empty()
    }

    pub fn summary_text(&self) -> String {
        if self.ready_for_baking() {
            let found = self.shaders.iter().filter(|s| s.exists).count();
            let total = self.shaders.len();
            format!("Preflight OK · libplacebo · {found}/{total} shaders")
        } else {
            let fails = self
                .checks
                .iter()
                .filter(|c| c.status == CheckStatus::Fail)
                .count();
            format!("Preflight blocked · {fails} failed")
        }
    }

    pub fn platform_install_hint(tool: &str) -> String {
        if cfg!(windows) {
            return match tool {
                "ffmpeg" | "ffprobe" | "libplacebo" => {
                    "Reinstall Urushi with the Windows installer, or keep ffmpeg.exe and ffprobe.exe beside Urushi.exe."
                }
                "mpv" => "Bundled in the Windows installer. Reinstall Urushi or put mpv.exe beside Urushi.exe or on PATH.",
                "rife" => {
                    "Optional (60 fps only). Put rife-ncnn-vulkan.exe and a rife-v4 model folder beside Urushi.exe or on PATH."
                }
                "shaders" => "Check that Urushi can write to Local AppData.",
                _ => "Install the latest Vulkan driver from your GPU manufacturer.",
            }
            .into();
        }
        if cfg!(target_os = "macos") {
            match tool {
                "ffmpeg" | "ffprobe" | "libplacebo" => {
                    "brew install ffmpeg-full (or ffmpeg with --with-libplacebo)"
                }
                "mpv" => "brew install mpv",
                "rife" => {
                    "Optional (60 fps only). Extract rife-ncnn-vulkan (macOS release) with rife-v4* models into ~/.local/bin or /usr/local/bin."
                }
                "shaders" => {
                    "git clone https://github.com/bloc97/Anime4K into ~/.config/mpv/shaders"
                }
                _ => "Check Homebrew packages and MoltenVK installation",
            }
            .to_string()
        } else {
            match tool {
                "ffmpeg" | "ffprobe" | "libplacebo" => {
                    "sudo pacman -S ffmpeg libplacebo vulkan-icd-loader"
                }
                "mpv" => "sudo pacman -S mpv",
                "rife" => {
                    "Optional (60 fps only). Install rife-ncnn-vulkan-bin (AUR) or extract rife-ncnn-vulkan with rife-v4* models into ~/.local/share/rife-ncnn-vulkan."
                }
                "shaders" => "anime4k (or copy Anime4K .glsl files to ~/.config/mpv/shaders)",
                _ => "Verify Vulkan driver (vulkan-intel / nvidia-utils / vulkan-radeon)",
            }
            .to_string()
        }
    }
}
