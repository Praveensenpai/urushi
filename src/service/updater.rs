use std::cmp::Ordering;

use serde::Deserialize;

/// Current compiled Urushi version (matches `Cargo.toml`).
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// GitHub repository polled for releases.
pub const REPO: &str = "Praveensenpai/urushi";

/// GitHub API endpoint returning recent releases (including pre-releases).
pub fn releases_api_url() -> String {
    format!("https://api.github.com/repos/{REPO}/releases?per_page=20")
}

/// Subset of a GitHub release asset object returned by the REST API.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
}

/// Subset of a GitHub release object returned by the REST API.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct GithubRelease {
    pub tag_name: String,
    pub draft: bool,
    pub prerelease: bool,
    pub html_url: String,
    pub assets: Vec<ReleaseAsset>,
}

/// Verified candidate release ready for download and installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateCandidate {
    pub version: String,
    pub tag: String,
    pub html_url: String,
    pub is_prerelease: bool,
    pub asset_name: String,
    pub asset_url: String,
    pub sha256_url: String,
}

/// Semantic version with optional SemVer 2.0 dot-separated prerelease identifiers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Vec<PreIdent>,
}

/// Single prerelease identifier (`alpha`, `beta`, `1`, etc.).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreIdent {
    Num(u64),
    Alpha(String),
}

impl SemVer {
    /// Parses `vX.Y.Z` or `X.Y.Z-beta.1` (ignoring optional `+build` metadata).
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        let no_v = trimmed.strip_prefix('v').unwrap_or(trimmed);
        let no_build = no_v.split('+').next()?;
        let (core, pre_str) = match no_build.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (no_build, None),
        };
        let mut nums = core.split('.');
        let major = nums.next()?.parse().ok()?;
        let minor = nums.next()?.parse().ok()?;
        let patch = nums.next()?.parse().ok()?;
        if nums.next().is_some() {
            return None;
        }
        let pre = match pre_str {
            Some(p) => parse_pre(p)?,
            None => Vec::new(),
        };
        Some(Self {
            major,
            minor,
            patch,
            pre,
        })
    }

    pub fn is_prerelease(&self) -> bool {
        !self.pre.is_empty()
    }
}

fn parse_pre(raw: &str) -> Option<Vec<PreIdent>> {
    if raw.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for part in raw.split('.') {
        if part.is_empty() {
            return None;
        }
        let ident = match part.parse::<u64>() {
            Ok(n) if part.bytes().all(|b| b.is_ascii_digit()) => PreIdent::Num(n),
            _ => PreIdent::Alpha(part.to_string()),
        };
        out.push(ident);
    }
    Some(out)
}

impl Ord for PreIdent {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Num(a), Self::Num(b)) => a.cmp(b),
            (Self::Num(_), Self::Alpha(_)) => Ordering::Less,
            (Self::Alpha(_), Self::Num(_)) => Ordering::Greater,
            (Self::Alpha(a), Self::Alpha(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for PreIdent {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        let core =
            (self.major, self.minor, self.patch).cmp(&(other.major, other.minor, other.patch));
        if core != Ordering::Equal {
            return core;
        }
        match (self.pre.is_empty(), other.pre.is_empty()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => self.pre.cmp(&other.pre),
        }
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Returns the expected GitHub release asset filename for the current platform.
pub fn platform_asset_name(os: &str, arch: &str, windows_installer: bool) -> Option<&'static str> {
    match (os, arch) {
        ("linux", "x86_64") => Some("urushi-x86_64-linux.tar.gz"),
        ("macos", "aarch64") => Some("urushi-macos-arm64.tar.gz"),
        ("macos", "x86_64") => Some("urushi-macos-x86_64.tar.gz"),
        ("windows", "x86_64") if windows_installer => Some("urushi-windows-x86_64-setup.exe"),
        ("windows", "x86_64") => Some("urushi-windows-x86_64.zip"),
        _ => None,
    }
}

/// Detects the current platform asset name (choosing setup.exe when `unins000.exe` exists).
pub fn current_platform_asset() -> Option<&'static str> {
    let is_installer = if cfg!(windows) {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|dir| dir.join("unins000.exe").is_file()))
            .unwrap_or(false)
    } else {
        false
    };
    platform_asset_name(std::env::consts::OS, std::env::consts::ARCH, is_installer)
}

/// Selects the newest compatible release strictly newer than `current`.
pub fn select_update(
    releases: &[GithubRelease],
    current: &str,
    include_beta: bool,
    asset_name: &str,
) -> Option<UpdateCandidate> {
    let curr_ver = SemVer::parse(current)?;
    let sha_name = format!("{asset_name}.sha256");
    releases
        .iter()
        .filter(|rel| !rel.draft)
        .filter_map(|rel| {
            let ver = SemVer::parse(&rel.tag_name)?;
            let is_pre = rel.prerelease || ver.is_prerelease();
            if is_pre && !include_beta {
                return None;
            }
            if ver <= curr_ver {
                return None;
            }
            let asset = rel.assets.iter().find(|a| a.name == asset_name)?;
            let sha = rel.assets.iter().find(|a| a.name == sha_name)?;
            Some((ver, rel, is_pre, asset, sha))
        })
        .max_by(|(a, ..), (b, ..)| a.cmp(b))
        .map(|(_, rel, is_pre, asset, sha)| UpdateCandidate {
            version: rel.tag_name.clone(),
            tag: rel.tag_name.clone(),
            html_url: rel.html_url.clone(),
            is_prerelease: is_pre,
            asset_name: asset.name.clone(),
            asset_url: asset.browser_download_url.clone(),
            sha256_url: sha.browser_download_url.clone(),
        })
}

/// Extracts the expected lowercase 64-hex SHA-256 digest from a `.sha256` file.
pub fn parse_sha256_file(contents: &str, expected_filename: &str) -> Option<String> {
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let digest = parts.next()?;
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        match parts.next() {
            None => return Some(digest.to_ascii_lowercase()),
            Some(file) if file.trim_start_matches('*') == expected_filename => {
                return Some(digest.to_ascii_lowercase());
            }
            Some(_) => continue,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{
        GithubRelease, ReleaseAsset, SemVer, parse_sha256_file, platform_asset_name, select_update,
    };

    fn rel(tag: &str, prerelease: bool, draft: bool, asset: &str) -> GithubRelease {
        GithubRelease {
            tag_name: tag.into(),
            draft,
            prerelease,
            html_url: format!("https://example.com/{tag}"),
            assets: vec![
                ReleaseAsset {
                    name: asset.into(),
                    browser_download_url: format!("https://dl/{tag}/{asset}"),
                },
                ReleaseAsset {
                    name: format!("{asset}.sha256"),
                    browser_download_url: format!("https://dl/{tag}/{asset}.sha256"),
                },
            ],
        }
    }

    #[test]
    fn semver_orders_prereleases_before_stable() {
        let v = |s| SemVer::parse(s).expect("valid semver");
        assert!(v("v0.2.0") < v("v0.3.0-alpha.1"));
        assert!(v("v0.3.0-alpha.1") < v("v0.3.0-beta.1"));
        assert!(v("v0.3.0-beta.2") < v("v0.3.0-beta.10"));
        assert!(v("v0.3.0-beta.10") < v("v0.3.0"));
        assert!(SemVer::parse("invalid").is_none());
    }

    #[test]
    fn select_update_respects_beta_channel_and_drafts() {
        let asset = "urushi-x86_64-linux.tar.gz";
        let releases = vec![
            rel("v0.2.0", false, false, asset),
            rel("v0.3.0-beta.2", true, false, asset),
            rel("v0.3.0-beta.3", true, false, asset),
            rel("v0.4.0", false, true, asset),
        ];
        assert!(select_update(&releases, "0.2.0", false, asset).is_none());
        let beta = select_update(&releases, "0.2.0", true, asset).expect("beta update");
        assert_eq!(beta.tag, "v0.3.0-beta.3");
        assert!(beta.is_prerelease);
        assert!(select_update(&releases, "0.3.0-beta.3", false, asset).is_none());
    }

    #[test]
    fn platform_assets_and_sha256_parsing_work() {
        assert_eq!(
            platform_asset_name("linux", "x86_64", false),
            Some("urushi-x86_64-linux.tar.gz")
        );
        assert_eq!(
            platform_asset_name("windows", "x86_64", true),
            Some("urushi-windows-x86_64-setup.exe")
        );
        assert_eq!(
            platform_asset_name("windows", "x86_64", false),
            Some("urushi-windows-x86_64.zip")
        );
        let hash = "A".repeat(64);
        let line = format!("{hash}  urushi-x86_64-linux.tar.gz\n");
        assert_eq!(
            parse_sha256_file(&line, "urushi-x86_64-linux.tar.gz"),
            Some("a".repeat(64))
        );
        assert!(parse_sha256_file("badhash file", "file").is_none());
    }
}
