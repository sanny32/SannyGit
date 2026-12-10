use std::path::{Path, PathBuf};

use chrono::{Datelike, Utc};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    let package_version = std::env::var("CARGO_PKG_VERSION")?;
    let version = display_version(&manifest_dir, &package_version);
    println!("cargo:rustc-env=SANNYGIT_VERSION={version}");
    println!("cargo:rustc-env=SANNYGIT_BUILD_YEAR={}", Utc::now().year());
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=locales");
    println!("cargo:rerun-if-env-changed=SANNYGIT_GITHUB_CLIENT_ID");
    println!("cargo:rerun-if-env-changed=SANNYGIT_GITHUB_CLIENT_SECRET");
    println!("cargo:rerun-if-changed=assets/app/sannygit.ico");
    watch_git_head(&manifest_dir);
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/app/sannygit.ico")
            .set("ProductName", "SannyGit")
            .set("FileDescription", "SannyGit desktop Git client")
            .set("FileVersion", &version)
            .set("ProductVersion", &version)
            .compile()?;
    }
    Ok(())
}

/// Package version, plus `+<commit>` when HEAD is not a Git tag.
fn display_version(manifest_dir: &Path, package_version: &str) -> String {
    if git_output(
        manifest_dir,
        &["describe", "--exact-match", "--tags", "HEAD"],
    )
    .is_some()
    {
        return package_version.to_string();
    }
    match git_output(manifest_dir, &["rev-parse", "--short=12", "HEAD"]) {
        Some(hash) if is_commit_hash(&hash) => format!("{package_version}+{hash}"),
        _ => package_version.to_string(),
    }
}

fn is_commit_hash(hash: &str) -> bool {
    hash.len() >= 7 && hash.chars().all(|c| c.is_ascii_hexdigit())
}

fn git_output(manifest_dir: &Path, args: &[&str]) -> Option<String> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(manifest_dir)
        .args(args)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let text = text.trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

fn watch_git_head(manifest_dir: &Path) {
    let git_path = manifest_dir.join(".git");
    let git_dir = if git_path.is_dir() {
        git_path
    } else {
        let Some(dir) = gitdir_from_file(&git_path) else {
            return;
        };
        dir
    };
    let head = git_dir.join("HEAD");
    println!("cargo:rerun-if-changed={}", head.display());
    let Ok(contents) = std::fs::read_to_string(&head) else {
        return;
    };
    if let Some(reference) = contents.trim().strip_prefix("ref: ") {
        println!(
            "cargo:rerun-if-changed={}",
            git_dir.join(reference.trim()).display()
        );
    }
}

fn gitdir_from_file(git_path: &Path) -> Option<PathBuf> {
    let contents = std::fs::read_to_string(git_path).ok()?;
    let dir = contents.trim().strip_prefix("gitdir: ")?.trim();
    let dir = PathBuf::from(dir);
    if dir.is_absolute() {
        Some(dir)
    } else {
        git_path.parent().map(|parent| parent.join(dir))
    }
}
