use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use super::tools::{async_command, shader_command};

use crate::domain::compare::SlotSource;
use crate::domain::config::EncodeConfig;
use crate::error::AppError;
use crate::infra::shaders::{build_shader_bundle, shader_cache_dir};

const MAX_CACHE_FRAMES: usize = 6;

/// Decoded RGBA frame ready for shared caching into Slint.
#[derive(Debug, Clone)]
pub struct RgbaFrame {
    pub width: u32,
    pub height: u32,
    pub pixels: std::sync::Arc<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheKey {
    path: PathBuf,
    ts_ms: u64,
    dims: (u32, u32),
    source_tag: String,
}

/// Bounded in-memory LRU cache keeping memory tight while scrubbing 1080p frames.
#[derive(Default)]
pub struct FrameCache {
    entries: VecDeque<(CacheKey, RgbaFrame)>,
}

impl FrameCache {
    pub fn get(&mut self, key: &CacheKey) -> Option<RgbaFrame> {
        let pos = self.entries.iter().position(|(k, _)| k == key)?;
        let entry = self.entries.remove(pos)?;
        let frame = entry.1.clone();
        self.entries.push_back(entry);
        Some(frame)
    }

    pub fn insert(&mut self, key: CacheKey, frame: RgbaFrame) {
        if self.entries.len() >= MAX_CACHE_FRAMES {
            self.entries.pop_front();
        }
        self.entries.push_back((key, frame));
    }
}

/// Request parameters for rendering a single comparison frame.
pub struct FrameRequest {
    pub input: PathBuf,
    pub timestamp_secs: f64,
    pub dims: (u32, u32),
    pub slot: SlotSource,
    pub shader_dir: Option<PathBuf>,
    pub sample_path: Option<PathBuf>,
    pub sample_start_secs: f64,
}

impl FrameRequest {
    pub fn cache_key(&self) -> Option<CacheKey> {
        let path = match self.slot {
            SlotSource::EncodedSample => return None,
            _ => self.input.clone(),
        };
        let source_tag = match self.slot {
            SlotSource::Original => "orig".to_string(),
            SlotSource::Preset(p) => format!("p{}", p.index() + 1),
            SlotSource::EncodedSample => "sample".to_string(),
        };
        Some(CacheKey {
            path,
            ts_ms: (self.timestamp_secs.max(0.0) * 1000.0).round() as u64,
            dims: self.dims,
            source_tag,
        })
    }
}

/// Renders one exact RGBA frame via ffmpeg matching the baking filter chain.
pub async fn render_frame(req: &FrameRequest) -> Result<RgbaFrame, AppError> {
    let (target_input, seek_secs, filter) = resolve_render_params(req)?;

    let mut command = match req.slot {
        SlotSource::Preset(_) => shader_command(),
        _ => async_command("ffmpeg"),
    };
    let out = command
        .kill_on_drop(true)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            &format!("{seek_secs:.6}"),
            "-i",
        ])
        .arg(&target_input)
        .args([
            "-an",
            "-sn",
            "-dn",
            "-vf",
            &filter,
            "-frames:v",
            "1",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "pipe:1",
        ])
        .output()
        .await
        .map_err(|source| AppError::ProcessSpawn {
            tool: "ffmpeg".to_string(),
            source,
        })?;

    decode_output(out, req.dims)
}

fn decode_output(out: std::process::Output, (w, h): (u32, u32)) -> Result<RgbaFrame, AppError> {
    if !out.status.success() {
        return Err(AppError::ProcessFailed {
            tool: "ffmpeg".to_string(),
            code: out.status.code(),
            stderr: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        });
    }

    let expected = (w as usize) * (h as usize) * 4;
    if out.stdout.len() != expected {
        return Err(AppError::FrameDecode(format!(
            "expected {expected} RGBA bytes ({w}x{h}), got {}",
            out.stdout.len()
        )));
    }
    Ok(RgbaFrame {
        width: w,
        height: h,
        pixels: std::sync::Arc::new(out.stdout),
    })
}

fn resolve_render_params(req: &FrameRequest) -> Result<(PathBuf, f64, String), AppError> {
    let (w, h) = req.dims;
    match req.slot {
        SlotSource::Original => Ok((
            req.input.clone(),
            req.timestamp_secs.max(0.0),
            format!("scale={w}:{h}:flags=bicubic,format=rgba"),
        )),
        SlotSource::EncodedSample => {
            let sample = req.sample_path.clone().ok_or_else(|| {
                AppError::InvalidOutput("no verified sample clip yet".to_string())
            })?;
            let offset = (req.timestamp_secs - req.sample_start_secs).max(0.0);
            Ok((
                sample,
                offset,
                format!("scale={w}:{h}:flags=bicubic,format=rgba"),
            ))
        }
        SlotSource::Preset(preset) => {
            let shader_dir = req
                .shader_dir
                .as_deref()
                .ok_or_else(|| AppError::MissingShader(PathBuf::from("~/.config/mpv/shaders")))?;
            let bundle = build_shader_bundle(shader_dir, preset)?;
            let cache = shader_cache_dir();
            let filter = EncodeConfig::libplacebo_filter((w, h), &bundle, Some(&cache), "rgba");
            Ok((req.input.clone(), req.timestamp_secs.max(0.0), filter))
        }
    }
}

/// Launches external mpv player for 60 fps motion inspection with matching shaders.
pub fn launch_mpv(
    input: &Path,
    timestamp_secs: f64,
    shader_paths: &[PathBuf],
) -> Result<(), AppError> {
    let mut cmd = super::tools::command("mpv");
    cmd.arg(format!("--start={timestamp_secs:.2}"));
    if !shader_paths.is_empty() {
        let joined = shader_paths
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(if cfg!(windows) { ";" } else { ":" });
        cmd.arg(format!("--glsl-shaders={joined}"));
    }
    cmd.arg("--").arg(input);
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err(AppError::InvalidOutput(format!(
                "mpv not found. {}",
                crate::domain::probe::ProbeReport::platform_install_hint("mpv")
            )));
        }
        Err(source) => {
            return Err(AppError::ProcessSpawn {
                tool: "mpv".to_string(),
                source,
            });
        }
    };
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Loops a generated comparison clip in mpv, falling back to the OS default video player.
pub fn play_video_loop(path: &Path) -> Result<(), AppError> {
    let title = path
        .file_name()
        .map(|n| format!("Urushi — {}", n.to_string_lossy()))
        .unwrap_or_else(|| "Urushi — Motion Test".to_string());
    let mut mpv = super::tools::command("mpv");
    mpv.arg("--loop-file=inf")
        .arg(format!("--title={title}"))
        .arg("--")
        .arg(path);
    match mpv.spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            Ok(())
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => open_with_os_player(path),
        Err(source) => Err(AppError::ProcessSpawn {
            tool: "mpv".to_string(),
            source,
        }),
    }
}

fn open_with_os_player(path: &Path) -> Result<(), AppError> {
    #[cfg(target_os = "macos")]
    let (tool, mut cmd) = {
        let mut c = std::process::Command::new("open");
        c.arg(path);
        ("open", c)
    };
    #[cfg(target_os = "windows")]
    let (tool, mut cmd) = {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", ""]).arg(path);
        ("cmd", c)
    };
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    let (tool, mut cmd) = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(path);
        ("xdg-open", c)
    };
    let mut child = cmd.spawn().map_err(|source| AppError::ProcessSpawn {
        tool: tool.to_string(),
        source,
    })?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
