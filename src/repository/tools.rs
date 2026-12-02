//! External and diagnostic Git tool commands invoked from the Tools menu.
use super::*;

#[cfg(target_os = "windows")]
use super::desktop::spawn_terminal_command;
#[cfg(any(target_os = "windows", test))]
use super::desktop::strip_windows_verbatim;
#[cfg(target_os = "windows")]
use super::desktop::try_spawn_terminal_candidates;

const VERIFY_TIMEOUT: Duration = Duration::from_secs(120);

pub fn open_in_git_shell(git: &GitContext, path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let path = path
            .canonicalize()
            .map_err(|error| format!("Cannot open Git-Shell: {error}"))?;
        if !path.is_dir() {
            return Err("Repository folder does not exist".into());
        }
        let git_path = resolve_git_executable_path(git.executable());
        let env_dirs = windows_git_install_roots();
        let candidates = windows_git_shell_commands(&path, git_path.as_deref(), &env_dirs);
        try_spawn_terminal_candidates(&candidates, spawn_terminal_command).map_err(|_| {
            "Cannot open Git-Shell: Git Bash was not found. Install Git for Windows or check Preferences > Git > Executable."
                .into()
        })
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = git;
        open_in_terminal(path)
    }
}

#[cfg(target_os = "windows")]
fn resolve_git_executable_path(configured: &str) -> Option<PathBuf> {
    let candidate = PathBuf::from(configured);
    if candidate.is_file() {
        return Some(candidate);
    }
    git::find_executable()
}

#[cfg(target_os = "windows")]
fn windows_git_install_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(dir) = std::env::var_os(var) {
            roots.push(PathBuf::from(dir).join("Git"));
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        roots.push(PathBuf::from(local).join("Programs").join("Git"));
    }
    roots
}

#[cfg(any(target_os = "windows", test))]
pub(super) fn windows_git_shell_commands(
    path: &Path,
    git_executable: Option<&Path>,
    install_roots: &[PathBuf],
) -> Vec<TerminalCommand> {
    let dir = strip_windows_verbatim(path);
    let mut roots = Vec::new();
    if let Some(exe) = git_executable {
        if let Some(parent) = exe.parent() {
            if let Some(grand) = parent.parent() {
                if grand.file_name().is_some_and(|name| {
                    name.eq_ignore_ascii_case("mingw64") || name.eq_ignore_ascii_case("mingw32")
                }) {
                    if let Some(root) = grand.parent() {
                        roots.push(root.to_path_buf());
                    }
                }
                roots.push(grand.to_path_buf());
            }
            roots.push(parent.to_path_buf());
        }
    }
    for root in install_roots {
        if !roots.iter().any(|existing| existing == root) {
            roots.push(root.clone());
        }
    }

    let mut commands = Vec::new();
    let mut push_if_exists = |program: PathBuf, is_git_bash: bool| {
        if !program.is_file() {
            return;
        }
        if commands
            .iter()
            .any(|existing: &TerminalCommand| existing.program == program.as_os_str())
        {
            return;
        }
        let command = if is_git_bash {
            let mut cd_arg = std::ffi::OsString::from("--cd=");
            cd_arg.push(dir.as_os_str());
            TerminalCommand::new(program).arg(cd_arg).current_dir(&dir)
        } else {
            TerminalCommand::new(program)
                .arg("--login")
                .arg("-i")
                .current_dir(&dir)
                .new_console()
        };
        commands.push(command);
    };

    for root in &roots {
        push_if_exists(root.join("git-bash.exe"), true);
        push_if_exists(root.join("bin").join("bash.exe"), false);
        push_if_exists(root.join("usr").join("bin").join("bash.exe"), false);
    }

    let mut cd_arg = std::ffi::OsString::from("--cd=");
    cd_arg.push(dir.as_os_str());
    commands.push(
        TerminalCommand::new("git-bash.exe")
            .arg(cd_arg)
            .current_dir(&dir),
    );
    commands
}

pub fn set_executable_flag(
    git: &GitContext,
    root: &Path,
    paths: &[String],
    executable: bool,
) -> Result<(), String> {
    if paths.is_empty() {
        return Err("Select at least one tracked file first.".into());
    }
    let chmod = if executable {
        "--chmod=+x"
    } else {
        "--chmod=-x"
    };
    let mut args = Vec::with_capacity(paths.len() + 3);
    args.push("update-index");
    args.push(chmod);
    args.push("--");
    for path in paths {
        args.push(path.as_str());
    }
    git::run(git, root, &args)?;
    Ok(())
}

pub fn apply_patch(git: &GitContext, root: &Path, patch_path: &Path) -> Result<(), String> {
    let metadata =
        fs::metadata(patch_path).map_err(|error| format!("Cannot read patch file: {error}"))?;
    if !metadata.is_file() {
        return Err("The selected patch path is not a file.".into());
    }
    let bytes = fs::read(patch_path).map_err(|error| format!("Cannot read patch file: {error}"))?;
    git::run_with_input(git, root, &["apply", "-"], Some(&bytes))?;
    Ok(())
}

pub fn verify_database(
    git: &GitContext,
    root: &Path,
    cancel: &AtomicBool,
) -> Result<String, String> {
    let output = git::text(git::run_controlled(
        git,
        root,
        &["fsck", "--full", "--no-progress"],
        VERIFY_TIMEOUT,
        Some(cancel),
    )?)?;
    Ok(output.trim().to_owned())
}

pub fn git_version(git: &GitContext) -> Result<String, String> {
    let workdir = std::env::temp_dir();
    let output = git::text(git::run_diagnostic(git, &workdir, &["--version"])?)?;
    Ok(output.trim().to_owned())
}

pub fn git_lfs_version(git: &GitContext) -> Result<String, String> {
    let workdir = std::env::temp_dir();
    let output = git::text(git::run_diagnostic(git, &workdir, &["lfs", "version"])?)?;
    Ok(output.trim().to_owned())
}

pub fn git_config_list(git: &GitContext, root: Option<&Path>) -> Result<String, String> {
    let fallback = std::env::temp_dir();
    let workdir = root.unwrap_or(&fallback);
    let output = git::text(git::run_diagnostic(
        git,
        workdir,
        &["config", "--list", "--show-origin"],
    )?)?;
    Ok(redact_config_output(&output))
}

pub(super) fn redact_config_output(output: &str) -> String {
    output
        .lines()
        .map(redact_config_line)
        .collect::<Vec<_>>()
        .join("\n")
}

fn redact_config_line(line: &str) -> String {
    let Some((prefix, entry)) = line.split_once('\t') else {
        return redact_url_credentials(line);
    };
    let Some((key, value)) = entry.split_once('=') else {
        return format!("{prefix}\t{}", redact_url_credentials(entry));
    };
    let lower_key = key.to_ascii_lowercase();
    let sensitive_key = lower_key.ends_with(".password")
        || lower_key.ends_with(".passwd")
        || lower_key.ends_with(".token")
        || lower_key.ends_with(".oauthtoken")
        || lower_key.ends_with(".secret")
        || lower_key.ends_with(".apikey")
        || lower_key.ends_with(".accesskey")
        || lower_key.ends_with(".extraheader");
    if sensitive_key {
        format!("{prefix}\t{key}=[redacted]")
    } else {
        format!("{prefix}\t{key}={}", redact_url_credentials(value))
    }
}

fn redact_url_credentials(text: &str) -> String {
    let mut remaining = text;
    let mut result = String::with_capacity(text.len());
    while let Some(scheme_pos) = remaining.find("://") {
        let authority_start = scheme_pos + 3;
        result.push_str(&remaining[..authority_start]);
        remaining = &remaining[authority_start..];
        let authority_end = remaining
            .find(['/', '?', '#', ' ', '\t'])
            .unwrap_or(remaining.len());
        let authority = &remaining[..authority_end];
        if let Some((_, host)) = authority.rsplit_once('@') {
            result.push_str("[redacted]@");
            result.push_str(host);
        } else {
            result.push_str(authority);
        }
        remaining = &remaining[authority_end..];
    }
    result.push_str(remaining);
    result
}
