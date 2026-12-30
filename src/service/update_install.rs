use std::path::Path;
use std::process::Stdio;

use crate::error::AppError;
use crate::infra::tools::async_command;
#[cfg(windows)]
use crate::infra::tools::command;
use crate::service::updater::{
    CURRENT_VERSION, GithubRelease, UpdateCandidate, current_platform_asset, parse_sha256_file,
    releases_api_url, select_update,
};

/// Action the UI should take after installing an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallOutcome {
    #[cfg(not(windows))]
    RestartRequired,
    #[cfg(windows)]
    ExitingForInstaller,
}

/// Fetches GitHub releases via `curl` and selects the newest allowed update.
pub async fn check_github_updates(include_beta: bool) -> Result<Option<UpdateCandidate>, AppError> {
    let asset = current_platform_asset().ok_or_else(|| {
        AppError::InvalidOutput(format!(
            "automatic updates are unsupported on {} {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        ))
    })?;
    let url = releases_api_url();
    let user_agent = format!("urushi/{CURRENT_VERSION}");
    let out = async_command("curl")
        .args(["-fsSL", "--max-time", "15", "-H"])
        .arg("Accept: application/vnd.github+json")
        .args(["-H", &format!("User-Agent: {user_agent}"), &url])
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(|source| AppError::ProcessSpawn {
            tool: "curl".into(),
            source,
        })?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(AppError::ProcessFailed {
            tool: "curl".into(),
            code: out.status.code(),
            stderr: if stderr.is_empty() {
                "GitHub update check failed".into()
            } else {
                stderr
            },
        });
    }
    let releases: Vec<GithubRelease> = serde_json::from_slice(&out.stdout)?;
    Ok(select_update(
        &releases,
        CURRENT_VERSION,
        include_beta,
        asset,
    ))
}

/// Downloads, verifies SHA-256, and installs the chosen release candidate.
pub async fn install_update(candidate: &UpdateCandidate) -> Result<InstallOutcome, AppError> {
    let tmp = tempfile::tempdir()?;
    let archive_path = tmp.path().join(&candidate.asset_name);
    let sha_path = tmp.path().join(format!("{}.sha256", candidate.asset_name));
    download_file(&candidate.asset_url, &archive_path).await?;
    download_file(&candidate.sha256_url, &sha_path).await?;

    let sha_text = tokio::fs::read_to_string(&sha_path).await?;
    let expected = parse_sha256_file(&sha_text, &candidate.asset_name)
        .ok_or_else(|| AppError::InvalidOutput("release checksum file is invalid".into()))?;
    let actual = compute_sha256(&archive_path).await?;
    if actual != expected {
        return Err(AppError::InvalidOutput(
            "downloaded update checksum mismatch; nothing was changed".into(),
        ));
    }
    install_verified_asset(candidate, &archive_path, tmp.path()).await
}

async fn download_file(url: &str, dest: &Path) -> Result<(), AppError> {
    let out = async_command("curl")
        .args(["-fSL", "--retry", "2", "--max-time", "180", url, "-o"])
        .arg(dest)
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(|source| AppError::ProcessSpawn {
            tool: "curl".into(),
            source,
        })?;
    if !out.status.success() {
        return Err(AppError::ProcessFailed {
            tool: "curl".into(),
            code: out.status.code(),
            stderr: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        });
    }
    Ok(())
}

async fn compute_sha256(path: &Path) -> Result<String, AppError> {
    #[cfg(windows)]
    {
        let escaped = path.to_string_lossy().replace('\'', "''");
        let script = format!("(Get-FileHash -LiteralPath '{escaped}' -Algorithm SHA256).Hash");
        let out = async_command("powershell")
            .args(["-NoProfile", "-Command", &script])
            .stdin(Stdio::null())
            .output()
            .await
            .map_err(|source| AppError::ProcessSpawn {
                tool: "powershell".into(),
                source,
            })?;
        if !out.status.success() {
            return Err(AppError::InvalidOutput("failed to hash download".into()));
        }
        return Ok(String::from_utf8_lossy(&out.stdout)
            .trim()
            .to_ascii_lowercase());
    }
    #[cfg(not(windows))]
    {
        let (tool, args): (&str, &[&str]) = if cfg!(target_os = "macos") {
            ("shasum", &["-a", "256"])
        } else {
            ("sha256sum", &[])
        };
        let out = async_command(tool)
            .args(args)
            .arg(path)
            .stdin(Stdio::null())
            .output()
            .await
            .map_err(|source| AppError::ProcessSpawn {
                tool: tool.into(),
                source,
            })?;
        if !out.status.success() {
            return Err(AppError::InvalidOutput(format!("failed to run {tool}")));
        }
        let line = String::from_utf8_lossy(&out.stdout);
        line.split_whitespace()
            .next()
            .filter(|h| h.len() == 64)
            .map(|h| h.to_ascii_lowercase())
            .ok_or_else(|| AppError::InvalidOutput(format!("invalid {tool} output")))
    }
}

#[cfg(not(windows))]
async fn install_verified_asset(
    candidate: &UpdateCandidate,
    archive_path: &Path,
    tmp_dir: &Path,
) -> Result<InstallOutcome, AppError> {
    use std::os::unix::fs::PermissionsExt;

    let out = async_command("tar")
        .args(["-xzf"])
        .arg(archive_path)
        .args(["-C"])
        .arg(tmp_dir)
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(|source| AppError::ProcessSpawn {
            tool: "tar".into(),
            source,
        })?;
    if !out.status.success() {
        return Err(AppError::ProcessFailed {
            tool: "tar".into(),
            code: out.status.code(),
            stderr: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        });
    }
    let extracted = tmp_dir.join("urushi");
    if !extracted.is_file() {
        return Err(AppError::InvalidOutput(
            "downloaded archive did not contain urushi binary".into(),
        ));
    }
    let current_exe = std::env::current_exe()?;
    let target_dir = current_exe.parent().ok_or_else(|| {
        AppError::InvalidOutput("could not determine executable directory".into())
    })?;
    let staged = target_dir.join(".urushi-update.tmp");
    if let Err(err) = tokio::fs::copy(&extracted, &staged).await {
        return Err(AppError::InvalidOutput(format!(
            "cannot write to {} ({err}); download manually from {}",
            target_dir.display(),
            candidate.html_url
        )));
    }
    std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))?;
    if cfg!(target_os = "macos") {
        let _ = async_command("xattr")
            .args(["-d", "com.apple.quarantine"])
            .arg(&staged)
            .output()
            .await;
    }
    tokio::fs::rename(&staged, &current_exe).await?;
    Ok(InstallOutcome::RestartRequired)
}

#[cfg(windows)]
async fn install_verified_asset(
    candidate: &UpdateCandidate,
    archive_path: &Path,
    _tmp_dir: &Path,
) -> Result<InstallOutcome, AppError> {
    let persist_dir = std::env::temp_dir().join(format!("urushi-update-{}", std::process::id()));
    tokio::fs::create_dir_all(&persist_dir).await?;
    let payload = persist_dir.join(&candidate.asset_name);
    tokio::fs::copy(archive_path, &payload).await?;

    if candidate.asset_name.ends_with(".exe") {
        std::process::Command::new(&payload)
            .args([
                "/VERYSILENT",
                "/SUPPRESSMSGBOXES",
                "/NORESTART",
                "/CLOSEAPPLICATIONS",
            ])
            .spawn()
            .map_err(|source| AppError::ProcessSpawn {
                tool: candidate.asset_name.clone(),
                source,
            })?;
        return Ok(InstallOutcome::ExitingForInstaller);
    }

    let current_exe = std::env::current_exe()?;
    let target_dir = current_exe.parent().ok_or_else(|| {
        AppError::InvalidOutput("could not determine executable directory".into())
    })?;
    let zip_esc = payload.to_string_lossy().replace('\'', "''");
    let dst_esc = target_dir.to_string_lossy().replace('\'', "''");
    let exe_esc = current_exe.to_string_lossy().replace('\'', "''");
    let script_path = persist_dir.join("apply-update.ps1");
    let script = format!(
        "Wait-Process -Id {} -ErrorAction SilentlyContinue\n\
         Expand-Archive -LiteralPath '{zip_esc}' -DestinationPath '{dst_esc}' -Force\n\
         Start-Process -FilePath '{exe_esc}'\n",
        std::process::id()
    );
    tokio::fs::write(&script_path, script).await?;
    command("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script_path)
        .spawn()
        .map_err(|source| AppError::ProcessSpawn {
            tool: "powershell".into(),
            source,
        })?;
    Ok(InstallOutcome::ExitingForInstaller)
}
