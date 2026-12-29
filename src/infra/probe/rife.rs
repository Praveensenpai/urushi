use std::path::{Path, PathBuf};

use crate::domain::probe::{CheckStatus, ProbeCheck, ProbeReport};
use crate::infra::tools::async_command_path;

/// Metadata for a discovered `rife-ncnn-vulkan` model directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RifeModel {
    pub path: PathBuf,
    pub name: String,
    pub supports_arbitrary_fps: bool,
}

/// Locates `rife-ncnn-vulkan` beside the executable (Windows) or on `PATH` / standard user dirs.
pub fn find_rife_binary() -> Option<PathBuf> {
    let exe_name = if cfg!(windows) {
        "rife-ncnn-vulkan.exe"
    } else {
        "rife-ncnn-vulkan"
    };
    if let Ok(exe) = std::env::current_exe() {
        let adjacent = exe.with_file_name(exe_name);
        if adjacent.is_file() {
            return Some(adjacent);
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    fallback_binary_paths(exe_name)
        .into_iter()
        .find(|p| p.is_file())
}

fn fallback_binary_paths(exe_name: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(home) = dirs::home_dir() {
        paths.push(home.join(".local/bin").join(exe_name));
        paths.push(home.join(".local/share/rife-ncnn-vulkan").join(exe_name));
    }
    if !cfg!(windows) {
        paths.push(PathBuf::from("/usr/local/bin").join(exe_name));
        paths.push(PathBuf::from("/usr/bin").join(exe_name));
        paths.push(PathBuf::from("/opt/homebrew/bin").join(exe_name));
    }
    paths
}

/// Finds the best available RIFE model folder, preferring standard `rife-v4.<minor>` builds.
pub fn discover_rife_model(binary: &Path) -> Option<RifeModel> {
    let mut candidates = Vec::new();
    for root in model_search_roots(binary) {
        collect_models_in_root(&root, &mut candidates);
    }
    candidates.sort_by_key(|m| std::cmp::Reverse(model_rank(&m.name)));
    candidates.into_iter().next()
}

fn model_search_roots(binary: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut push_pair = |dir: &Path| {
        roots.push(dir.to_path_buf());
        roots.push(dir.join("models"));
    };
    if let Some(parent) = binary.parent() {
        push_pair(parent);
    }
    if let Ok(resolved) = std::fs::canonicalize(binary)
        && let Some(parent) = resolved.parent()
    {
        push_pair(parent);
    }
    if let Some(data_dir) = dirs::data_local_dir().or_else(dirs::data_dir) {
        push_pair(&data_dir.join("rife-ncnn-vulkan"));
    }
    if !cfg!(windows) {
        push_pair(Path::new("/usr/share/rife-ncnn-vulkan"));
        push_pair(Path::new("/usr/local/share/rife-ncnn-vulkan"));
        push_pair(Path::new("/opt/homebrew/share/rife-ncnn-vulkan"));
    }
    roots
}

fn collect_models_in_root(root: &Path, out: &mut Vec<RifeModel>) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() || !is_complete_model_dir(&path) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if out.iter().any(|existing| existing.path == path) {
            continue;
        }
        out.push(RifeModel {
            supports_arbitrary_fps: is_v4_model(&name),
            name,
            path,
        });
    }
}

fn is_complete_model_dir(dir: &Path) -> bool {
    dir.join("flownet.param").is_file() && dir.join("flownet.bin").is_file()
}

/// Only RIFE v4+ models support arbitrary fractional timesteps needed for 48/60 fps sync.
pub fn is_v4_model(name: &str) -> bool {
    name.starts_with("rife-v4")
}

fn model_rank(name: &str) -> (u8, u8, u32) {
    let Some(rest) = name.strip_prefix("rife-v4") else {
        return (0, 0, 0);
    };
    let (ver_str, suffix) = match rest.split_once('-') {
        Some((v, s)) => (v, s),
        None => (rest, ""),
    };
    let minor = ver_str
        .strip_prefix('.')
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    let variant_tier = match suffix {
        "" => 3,
        "heavy" | "large" => 2,
        "lite" => 1,
        _ => 1,
    };
    (1, variant_tier, minor)
}

/// Runs an optional preflight check for `rife-ncnn-vulkan` and a v4+ model folder.
pub async fn probe_rife(report: &mut ProbeReport) {
    let Some(binary) = find_rife_binary() else {
        push_warn(
            report,
            "not installed (optional; 48/60 fps only)",
            String::new(),
        );
        return;
    };
    let check_out = tokio::time::timeout(
        std::time::Duration::from_secs(8),
        async_command_path(&binary)
            .arg("-h")
            .kill_on_drop(true)
            .stdin(std::process::Stdio::null())
            .output(),
    )
    .await;
    let Ok(Ok(out)) = check_out else {
        push_warn(report, "failed to launch rife-ncnn-vulkan", String::new());
        return;
    };
    let help_text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if !help_text.contains("rife-ncnn-vulkan") {
        push_warn(
            report,
            "executable did not report rife-ncnn-vulkan help",
            help_text.trim().chars().take(400).collect(),
        );
        return;
    }
    report.rife_available = true;
    record_model(report, &binary);
}

fn record_model(report: &mut ProbeReport, binary: &Path) {
    let Some(model) = discover_rife_model(binary) else {
        push_warn(
            report,
            "binary found, but no RIFE model folder (flownet.param/bin) detected",
            String::new(),
        );
        return;
    };
    report.rife_supports_arbitrary_fps = model.supports_arbitrary_fps;
    report.rife_model_dir = Some(model.path.clone());
    if !model.supports_arbitrary_fps {
        push_warn(
            report,
            &format!(
                "{} lacks arbitrary timestep (rife-v4* required)",
                model.name
            ),
            String::new(),
        );
        return;
    }
    let detail = format!("{} · {}", model.name, binary.display());
    report.rife_detail = detail.clone();
    report.checks.push(ProbeCheck {
        name: "rife".into(),
        status: CheckStatus::Pass,
        detail,
        error_stderr: String::new(),
        install_hint: String::new(),
    });
}

fn push_warn(report: &mut ProbeReport, detail: &str, stderr: String) {
    report.rife_detail = detail.to_string();
    report.checks.push(ProbeCheck {
        name: "rife".into(),
        status: CheckStatus::Warn,
        detail: detail.to_string(),
        error_stderr: stderr,
        install_hint: ProbeReport::platform_install_hint("rife"),
    });
}

#[cfg(test)]
mod tests {
    use super::{is_v4_model, model_rank};

    #[test]
    fn ranks_standard_v4_models_highest() {
        assert!(is_v4_model("rife-v4.26"));
        assert!(is_v4_model("rife-v4"));
        assert!(!is_v4_model("rife-v2.3"));
        assert!(!is_v4_model("rife-anime"));
        assert!(model_rank("rife-v4.26") > model_rank("rife-v4.6"));
        assert!(model_rank("rife-v4.26") > model_rank("rife-v4.26-large"));
        assert!(model_rank("rife-v4.26") > model_rank("rife-v4.25-lite"));
        assert!(model_rank("rife-v4.6") > model_rank("rife-v2.3"));
    }
}
