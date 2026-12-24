use std::path::{Path, PathBuf};
#[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
use std::process::Command;

use super::{client::validate_https_url, ReleaseAsset, RELEASES_PAGE_URL};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum LinuxPackagePreference {
    AppImage,
    Deb,
    Rpm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum PlatformTarget {
    WindowsX64,
    MacOsArm64,
    MacOsX64,
    LinuxX64(LinuxPackagePreference),
    Other,
}

impl PlatformTarget {
    pub fn current() -> Self {
        #[cfg(target_os = "windows")]
        {
            Self::WindowsX64
        }
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            Self::MacOsArm64
        }
        #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
        {
            Self::MacOsX64
        }
        #[cfg(target_os = "linux")]
        {
            Self::LinuxX64(detect_linux_preference())
        }
        #[cfg(not(any(
            target_os = "windows",
            all(
                target_os = "macos",
                any(target_arch = "aarch64", target_arch = "x86_64")
            ),
            target_os = "linux"
        )))]
        {
            Self::Other
        }
    }
}

#[cfg(target_os = "linux")]
fn detect_linux_preference() -> LinuxPackagePreference {
    if std::env::var_os("APPIMAGE").is_some() {
        return LinuxPackagePreference::AppImage;
    }
    if Path::new("/etc/debian_version").exists() {
        return LinuxPackagePreference::Deb;
    }
    if Path::new("/etc/fedora-release").exists() || Path::new("/etc/redhat-release").exists() {
        return LinuxPackagePreference::Rpm;
    }
    LinuxPackagePreference::AppImage
}

/// Picks the best release asset for the given OS/architecture.
pub fn select_platform_asset(
    assets: &[ReleaseAsset],
    target: PlatformTarget,
) -> Option<&ReleaseAsset> {
    let lower = |asset: &ReleaseAsset| asset.name.to_ascii_lowercase();
    match target {
        PlatformTarget::WindowsX64 => assets
            .iter()
            .find(|asset| {
                let name = lower(asset);
                name.ends_with(".exe") && (name.contains("win64") || name.contains("setup"))
            })
            .or_else(|| assets.iter().find(|asset| lower(asset).ends_with(".exe")))
            .or_else(|| assets.iter().find(|asset| lower(asset).ends_with(".msi"))),
        PlatformTarget::MacOsArm64 => assets
            .iter()
            .find(|asset| {
                let name = lower(asset);
                name.ends_with(".dmg") && (name.contains("arm64") || name.contains("aarch64"))
            })
            .or_else(|| {
                assets.iter().find(|asset| {
                    let name = lower(asset);
                    name.ends_with(".dmg") && !name.contains("x86_64") && !name.contains("intel")
                })
            }),
        PlatformTarget::MacOsX64 => assets
            .iter()
            .find(|asset| {
                let name = lower(asset);
                name.ends_with(".dmg") && (name.contains("x86_64") || name.contains("intel"))
            })
            .or_else(|| {
                assets.iter().find(|asset| {
                    let name = lower(asset);
                    name.ends_with(".dmg") && !name.contains("arm64") && !name.contains("aarch64")
                })
            }),
        PlatformTarget::LinuxX64(pref) => {
            let order: &[&str] = match pref {
                LinuxPackagePreference::AppImage => &[".appimage", ".deb", ".rpm"],
                LinuxPackagePreference::Deb => &[".deb", ".appimage", ".rpm"],
                LinuxPackagePreference::Rpm => &[".rpm", ".appimage", ".deb"],
            };
            for suffix in order {
                if let Some(found) = assets.iter().find(|asset| lower(asset).ends_with(suffix)) {
                    return Some(found);
                }
            }
            None
        }
        PlatformTarget::Other => None,
    }
}

/// Finds a `SHA256SUMS` manifest asset if published with the release.
pub fn find_checksum_asset(assets: &[ReleaseAsset]) -> Option<&ReleaseAsset> {
    assets.iter().find(|asset| {
        let name = asset.name.to_ascii_lowercase();
        name == "sha256sums" || name == "sha256sums.txt" || name.ends_with("sha256sums")
    })
}

/// User-private directory where downloaded updates are staged.
pub fn download_directory() -> PathBuf {
    crate::persistence::data_dir()
        .map(|dir| dir.join("updates"))
        .unwrap_or_else(|| std::env::temp_dir().join("sannygit-updates"))
}

/// Result of handing off a downloaded update file to the OS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallHandOff {
    pub should_exit_app: bool,
    pub message: String,
}

/// Launches or opens the downloaded installer/package according to platform conventions.
pub fn launch_installer(path: &Path) -> Result<InstallHandOff, String> {
    if !path.is_file() {
        return Err("Downloaded update file is missing.".to_owned());
    }

    #[cfg(target_os = "windows")]
    {
        // Use ShellExecute via Windows PowerShell resolved from SystemRoot so NSIS UAC elevation works.
        let powershell = std::env::var_os("SystemRoot")
            .map(|root| {
                PathBuf::from(root)
                    .join("System32")
                    .join("WindowsPowerShell")
                    .join("v1.0")
                    .join("powershell.exe")
            })
            .filter(|candidate| candidate.is_file())
            .unwrap_or_else(|| PathBuf::from("powershell.exe"));
        let status = Command::new(powershell)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                "Start-Process -FilePath $args[0]",
                "--",
            ])
            .arg(path)
            .spawn();
        if let Err(error) = status {
            return Err(format!("Failed to launch installer: {error}"));
        }
        Ok(InstallHandOff {
            should_exit_app: true,
            message: format!("Launched installer: {}", path.display()),
        })
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(path)
            .spawn()
            .map_err(|error| format!("Failed to open disk image: {error}"))?;
        Ok(InstallHandOff {
            should_exit_app: false,
            message: format!("Opened installer image: {}", path.display()),
        })
    }

    #[cfg(target_os = "linux")]
    {
        let lower = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if lower.ends_with(".appimage") {
            use std::os::unix::fs::PermissionsExt;
            if let Ok(meta) = std::fs::metadata(path) {
                let mut perms = meta.permissions();
                perms.set_mode(perms.mode() | 0o111);
                let _ = std::fs::set_permissions(path, perms);
            }
        }
        let target = if lower.ends_with(".appimage") {
            path.parent().unwrap_or(path)
        } else {
            path
        };
        Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map_err(|error| format!("Failed to open downloaded package: {error}"))?;
        Ok(InstallHandOff {
            should_exit_app: false,
            message: format!("Downloaded update to {}", path.display()),
        })
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        Ok(InstallHandOff {
            should_exit_app: false,
            message: format!("Downloaded update to {}", path.display()),
        })
    }
}

/// Opens the release URL in the user's browser after verifying HTTPS.
pub fn open_release_page(url: &str) -> Result<(), String> {
    let target = if url.trim().is_empty() {
        RELEASES_PAGE_URL
    } else {
        url
    };
    let validated = validate_https_url(target)?;
    webbrowser::open(validated.as_str())
        .map_err(|error| format!("Failed to open release page: {error}"))
}
