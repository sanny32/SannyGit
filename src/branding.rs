//! Product strings referenced across the UI.

use crate::models::Repository;
use eframe::egui::{self, ViewportCommand};

pub const APP_NAME: &str = "SannyGit";
pub const APP_TAGLINE: &str = "A smart Git client";
/// `CARGO_PKG_VERSION`, with `+<commit>` when this build is not an exact Git tag.
pub const APP_VERSION: &str = env!("SANNYGIT_VERSION");
pub const PREFERENCES_WINDOW_TITLE: &str = "SannyGit Preferences";
pub const SIGN_IN_CHATGPT: &str = "Sign in to ChatGPT in your browser. SannyGit uses your account and sends the selected diff when you generate a message.";
pub const SIGN_IN_COPILOT: &str = "Sign in to GitHub in your browser. SannyGit sends the selected diff to Copilot when you generate a message.";

/// Main window title: `name - [path] - SannyGit version` (SmartGit layout).
pub fn main_window_title(repository: Option<&Repository>) -> String {
    let app = format!("{APP_NAME} {APP_VERSION}");
    match repository {
        Some(repository) => format!("{} - [{}] - {}", repository.name, repository.path, app),
        None => {
            #[cfg(target_os = "windows")]
            {
                format!("{app} [{}]", std::process::id())
            }
            #[cfg(not(target_os = "windows"))]
            {
                app
            }
        }
    }
}

pub fn initial_main_window_title() -> String {
    main_window_title_for_path(std::env::var_os("SANNYGIT_OPEN_REPOSITORY").as_deref())
}

#[cfg(windows)]
pub fn empty_window_title(number: u64) -> String {
    format!("{APP_NAME} {APP_VERSION} [{number}]")
}

pub fn main_window_title_for_path(path: Option<&std::ffi::OsStr>) -> String {
    let repository = path.map(|path| {
        let path = std::path::PathBuf::from(path);
        Repository {
            name: path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned(),
            path: path.to_string_lossy().into_owned(),
        }
    });
    main_window_title(repository.as_ref())
}

pub fn sync_main_window_title(
    ctx: &egui::Context,
    repository: Option<&Repository>,
) -> std::io::Result<()> {
    let viewport = ctx.viewport_id();
    let title = repository.map_or_else(
        || {
            ctx.data(|data| data.get_temp::<String>(empty_title_id(viewport)))
                .unwrap_or_else(|| main_window_title(None))
        },
        |repository| main_window_title(Some(repository)),
    );
    let id = egui::Id::unique(("sannygit.main_window_title", viewport));
    let previous: Option<String> = ctx.data(|data| data.get_temp(id));
    if previous.as_deref() == Some(title.as_str()) {
        return Ok(());
    }
    #[cfg(target_os = "windows")]
    crate::native_window::set_root_title(ctx, &title)?;
    ctx.data_mut(|data| data.insert_temp(id, title.clone()));
    ctx.send_viewport_cmd(ViewportCommand::Title(title));
    Ok(())
}

pub fn empty_title_id(viewport: egui::ViewportId) -> egui::Id {
    egui::Id::unique(("sannygit.empty_window_title", viewport))
}

pub fn dialog_viewport(ctx: &egui::Context, name: &str) -> egui::ViewportId {
    let owner = ctx.viewport_id();
    if owner == egui::ViewportId::ROOT {
        egui::ViewportId::from_hash_of(name)
    } else {
        egui::ViewportId::from_hash_of((name, owner))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_window_title_matches_smartgit_layout() {
        let repository = Repository {
            name: "granata".into(),
            path: r"D:\Work\granata".into(),
        };
        assert_eq!(
            main_window_title(Some(&repository)),
            format!("granata - [D:\\Work\\granata] - {APP_NAME} {APP_VERSION}")
        );
    }

    #[test]
    fn main_window_title_without_repository() {
        #[cfg(target_os = "windows")]
        assert_eq!(
            main_window_title(None),
            format!("{APP_NAME} {APP_VERSION} [{}]", std::process::id())
        );
        #[cfg(not(target_os = "windows"))]
        assert_eq!(main_window_title(None), format!("{APP_NAME} {APP_VERSION}"));
    }

    #[test]
    fn app_version_keeps_the_package_version_and_adds_a_commit_only_off_a_tag() {
        let package = env!("CARGO_PKG_VERSION");
        assert!(APP_VERSION.starts_with(package));
        let tagged = std::process::Command::new("git")
            .args(["describe", "--exact-match", "--tags", "HEAD"])
            .output()
            .is_ok_and(|output| output.status.success());
        if tagged {
            assert_eq!(APP_VERSION, package);
            return;
        }
        let hash = APP_VERSION
            .strip_prefix(package)
            .and_then(|suffix| suffix.strip_prefix('+'))
            .expect("untagged build appends +<commit>");
        let short = std::process::Command::new("git")
            .args(["rev-parse", "--short", "HEAD"])
            .output()
            .expect("git rev-parse");
        assert!(short.status.success());
        let expected = String::from_utf8(short.stdout).expect("utf-8 hash");
        assert_eq!(hash, expected.trim());
    }
}
