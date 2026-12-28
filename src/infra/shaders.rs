use std::fs;
use std::path::{Path, PathBuf};

use crate::domain::preset::ShaderPreset;
use crate::error::AppError;

/// Finds the first existing Anime4K shader directory across standard OS paths.
pub fn discover_shader_dir(override_dir: Option<&Path>) -> Option<PathBuf> {
    if let Some(dir) = override_dir
        && dir.is_dir()
    {
        return Some(dir.to_path_buf());
    }
    let mut candidates = Vec::new();
    if let Some(cfg) = dirs::config_dir() {
        candidates.push(cfg.join("mpv").join("shaders"));
    }
    if let Some(home) = dirs::home_dir() {
        candidates.push(home.join(".config").join("mpv").join("shaders"));
        candidates.push(home.join("Library/Application Support/mpv/shaders"));
    }
    candidates.into_iter().find(|p| p.is_dir())
}

/// Returns the persistent libplacebo SPIR-V shader cache directory.
pub fn shader_cache_dir() -> PathBuf {
    let base = dirs::cache_dir().unwrap_or_else(std::env::temp_dir);
    let dir = base.join("urushi").join("libplacebo-cache");
    let _ = fs::create_dir_all(&dir);
    dir
}

/// Concatenates the preset's ordered GLSL files into a deterministic cached file.
pub fn build_shader_bundle(shader_dir: &Path, preset: ShaderPreset) -> Result<PathBuf, AppError> {
    let mut combined = Vec::new();
    for file in preset.shaders() {
        let path = shader_dir.join(file);
        if !path.is_file() {
            return Err(AppError::MissingShader(path));
        }
        let bytes = fs::read(&path).map_err(|err| {
            AppError::ShaderBundle(format!("failed reading {}: {err}", path.display()))
        })?;
        combined.extend_from_slice(&bytes);
        combined.push(b'\n');
    }

    let hash = fnv1a_64(&combined);
    let bundle_dir = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("urushi")
        .join("bundles");
    fs::create_dir_all(&bundle_dir)?;

    let out_path = bundle_dir.join(format!("preset_{}_{hash:016x}.glsl", preset.index() + 1));
    if !out_path.is_file() {
        fs::write(&out_path, &combined)?;
    }
    Ok(out_path)
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}
