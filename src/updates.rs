//! Application update checking, release download, SHA-256 verification, and
//! platform installer hand-off.

mod client;
mod install;
mod version;

#[cfg(test)]
mod tests;

pub use client::{check_for_updates, download_and_verify, DownloadProgress, DownloadResult};
#[cfg(test)]
pub use client::{parse_sha256sums, verify_sha256};
#[cfg(test)]
pub use install::LinuxPackagePreference;
pub use install::{
    download_directory, find_checksum_asset, launch_installer, open_release_page,
    select_platform_asset, PlatformTarget,
};
pub use version::Version;

use serde::Deserialize;

/// GitHub Releases API endpoint for SannyGit.
pub const RELEASES_API_URL: &str = "https://api.github.com/repos/sanny32/SannyGit/releases";
/// Public GitHub Releases page used as browser fallback.
pub const RELEASES_PAGE_URL: &str = "https://github.com/sanny32/SannyGit/releases";
/// Automatic background update check interval (24 hours).
pub const AUTO_CHECK_INTERVAL_SECS: i64 = 24 * 60 * 60;

/// Running package version parsed from `CARGO_PKG_VERSION`.
pub fn current_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Version {
        major: 0,
        minor: 0,
        patch: 0,
        prerelease: None,
    })
}

/// Whether this build is a development/debug build (used to skip automatic startup checks).
pub const fn is_dev_build() -> bool {
    cfg!(debug_assertions)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub download_url: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: Version,
    pub tag_name: String,
    pub name: String,
    pub body: String,
    pub published_at: Option<String>,
    pub prerelease: bool,
    pub html_url: String,
    pub assets: Vec<ReleaseAsset>,
}

impl ReleaseInfo {
    /// Best matching installer or package asset for the current OS and architecture.
    pub fn platform_asset(&self) -> Option<&ReleaseAsset> {
        select_platform_asset(&self.assets, PlatformTarget::current())
    }

    /// Matching SHA-256 checksum manifest asset, if published alongside the release.
    pub fn checksum_asset(&self) -> Option<&ReleaseAsset> {
        find_checksum_asset(&self.assets)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateCheckOutcome {
    UpToDate {
        current: Version,
        latest: Option<Version>,
    },
    UpdateAvailable {
        current: Version,
        release: Box<ReleaseInfo>,
    },
}

/// Raw GitHub Releases API item.
#[derive(Debug, Deserialize)]
pub(crate) struct GitHubRelease {
    pub(crate) tag_name: String,
    #[serde(default)]
    pub(crate) name: Option<String>,
    #[serde(default)]
    pub(crate) body: Option<String>,
    #[serde(default)]
    pub(crate) published_at: Option<String>,
    #[serde(default)]
    pub(crate) draft: bool,
    #[serde(default)]
    pub(crate) prerelease: bool,
    #[serde(default)]
    pub(crate) html_url: String,
    #[serde(default)]
    pub(crate) assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GitHubAsset {
    pub(crate) name: String,
    pub(crate) browser_download_url: String,
    #[serde(default)]
    pub(crate) size: u64,
}

/// Selects the highest applicable release from a GitHub Releases payload.
pub(crate) fn select_latest_release(
    releases: Vec<GitHubRelease>,
    include_prerelease: bool,
) -> Option<ReleaseInfo> {
    releases
        .into_iter()
        .filter(|release| !release.draft)
        .filter_map(|release| {
            let version = Version::parse(&release.tag_name)?;
            let is_prerelease = release.prerelease || version.is_prerelease();
            if !include_prerelease && is_prerelease {
                return None;
            }
            let html_url = if release.html_url.trim().is_empty() {
                RELEASES_PAGE_URL.to_owned()
            } else {
                release.html_url
            };
            Some(ReleaseInfo {
                version,
                tag_name: release.tag_name,
                name: release.name.unwrap_or_default(),
                body: release.body.unwrap_or_default(),
                published_at: release.published_at,
                prerelease: is_prerelease,
                html_url,
                assets: release
                    .assets
                    .into_iter()
                    .map(|asset| ReleaseAsset {
                        name: asset.name,
                        download_url: asset.browser_download_url,
                        size: asset.size,
                    })
                    .collect(),
            })
        })
        .max_by(|a, b| a.version.cmp(&b.version))
}

/// Evaluates a selected release against the running version.
pub fn evaluate_release(current: Version, latest: Option<ReleaseInfo>) -> UpdateCheckOutcome {
    match latest {
        Some(release) if release.version > current => UpdateCheckOutcome::UpdateAvailable {
            current,
            release: Box::new(release),
        },
        Some(release) => UpdateCheckOutcome::UpToDate {
            current,
            latest: Some(release.version),
        },
        None => UpdateCheckOutcome::UpToDate {
            current,
            latest: None,
        },
    }
}

/// Formats a byte count into a compact human-readable size (e.g., `14.2 MB`).
pub fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let value = bytes as f64;
    if value >= GB {
        format!("{:.2} GB", value / GB)
    } else if value >= MB {
        format!("{:.1} MB", value / MB)
    } else if value >= KB {
        format!("{:.0} KB", value / KB)
    } else {
        format!("{bytes} B")
    }
}
