use std::fs;
use std::path::{Path, PathBuf};

use crate::domain::preset::ShaderPreset;
use crate::error::AppError;

const BUNDLED_SHADERS: [(&str, &[u8]); 10] = [
    (
        "Anime4K_Clamp_Highlights.glsl",
        include_bytes!("../../shaders/Anime4K_Clamp_Highlights.glsl"),
    ),
    (
        "Anime4K_Restore_CNN_VL.glsl",
        include_bytes!("../../shaders/Anime4K_Restore_CNN_VL.glsl"),
    ),
    (
        "Anime4K_Upscale_CNN_x2_VL.glsl",
        include_bytes!("../../shaders/Anime4K_Upscale_CNN_x2_VL.glsl"),
    ),
    (
        "Anime4K_AutoDownscalePre_x2.glsl",
        include_bytes!("../../shaders/Anime4K_AutoDownscalePre_x2.glsl"),
    ),
    (
        "Anime4K_AutoDownscalePre_x4.glsl",
        include_bytes!("../../shaders/Anime4K_AutoDownscalePre_x4.glsl"),
    ),
    (
        "Anime4K_Upscale_CNN_x2_M.glsl",
        include_bytes!("../../shaders/Anime4K_Upscale_CNN_x2_M.glsl"),
    ),
    (
        "Anime4K_Restore_CNN_Soft_VL.glsl",
        include_bytes!("../../shaders/Anime4K_Restore_CNN_Soft_VL.glsl"),
    ),
    (
        "Anime4K_Upscale_Denoise_CNN_x2_VL.glsl",
        include_bytes!("../../shaders/Anime4K_Upscale_Denoise_CNN_x2_VL.glsl"),
    ),
    (
        "Anime4K_Restore_CNN_M.glsl",
        include_bytes!("../../shaders/Anime4K_Restore_CNN_M.glsl"),
    ),
    (
        "Anime4K_Restore_CNN_Soft_M.glsl",
        include_bytes!("../../shaders/Anime4K_Restore_CNN_Soft_M.glsl"),
    ),
];

/// Finds a complete Anime4K shader directory, or extracts the bundled HQ shaders.
pub fn discover_shader_dir(override_dir: Option<&Path>) -> Option<PathBuf> {
    if let Some(dir) = override_dir
        && dir.is_dir()
    {
        return Some(dir.to_path_buf());
    }
    let candidates = user_shader_candidates();
    if let Some(complete) = candidates.iter().find(|p| has_all_required_shaders(p)) {
        return Some(complete.clone());
    }
    let bundled = bundled_shader_dir();
    if ensure_bundled_shaders(&bundled).is_ok() {
        return Some(bundled);
    }
    candidates.into_iter().find(|p| p.is_dir())
}

fn user_shader_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(cfg) = dirs::config_dir() {
        candidates.push(cfg.join("mpv").join("shaders"));
    }
    if let Some(home) = dirs::home_dir() {
        candidates.push(home.join(".config").join("mpv").join("shaders"));
        candidates.push(home.join("Library/Application Support/mpv/shaders"));
    }
    candidates
}

fn has_all_required_shaders(dir: &Path) -> bool {
    dir.is_dir()
        && ShaderPreset::unique_shader_files()
            .into_iter()
            .all(|name| dir.join(name).is_file())
}

fn bundled_shader_dir() -> PathBuf {
    dirs::data_local_dir()
        .or_else(dirs::data_dir)
        .unwrap_or_else(std::env::temp_dir)
        .join("urushi")
        .join("shaders")
}

fn ensure_bundled_shaders(dir: &Path) -> Result<(), AppError> {
    fs::create_dir_all(dir)?;
    for (name, bytes) in BUNDLED_SHADERS {
        let dest = dir.join(name);
        if dest.is_file() {
            continue;
        }
        fs::write(&dest, bytes)?;
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::{BUNDLED_SHADERS, ensure_bundled_shaders, has_all_required_shaders};
    use crate::domain::preset::ShaderPreset;

    #[test]
    fn bundled_shaders_cover_all_required_files() {
        let required = ShaderPreset::unique_shader_files();
        assert_eq!(BUNDLED_SHADERS.len(), required.len());
        for name in required {
            let entry = BUNDLED_SHADERS.iter().find(|(f, _)| *f == name);
            let (_, bytes) = entry.expect("missing bundled shader");
            assert!(!bytes.is_empty(), "empty bundled shader: {name}");
        }
    }

    #[test]
    fn extracts_bundled_shaders_into_target_dir() {
        let dir = std::env::temp_dir().join(format!("urushi_shader_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        ensure_bundled_shaders(&dir).expect("extract bundled shaders");
        assert!(has_all_required_shaders(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
