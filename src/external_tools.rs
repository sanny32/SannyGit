use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread::JoinHandle,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
    git::{self, GitContext},
    models::ChangeKind,
    preferences::ExternalTool,
};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffTarget {
    pub path: String,
    pub original_path: Option<String>,
    pub kind: ChangeKind,
}

pub fn split_arguments(input: &str) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        match quote {
            Some('\'') => {
                if ch == '\'' {
                    quote = None;
                } else {
                    current.push(ch);
                }
            }
            Some('"') => {
                if ch == '"' {
                    quote = None;
                } else if ch == '\\' {
                    if let Some(&next) = chars.peek() {
                        if matches!(next, '"' | '\\') {
                            current.push(next);
                            chars.next();
                        } else {
                            current.push(ch);
                        }
                    } else {
                        current.push(ch);
                    }
                } else {
                    current.push(ch);
                }
            }
            Some(_) => {
                return Err("External tool arguments contain an unsupported quote".into());
            }
            None => {
                if ch.is_whitespace() {
                    if in_token {
                        args.push(std::mem::take(&mut current));
                        in_token = false;
                    }
                } else if matches!(ch, '"' | '\'') {
                    quote = Some(ch);
                    in_token = true;
                } else {
                    current.push(ch);
                    in_token = true;
                }
            }
        }
    }

    if quote.is_some() {
        return Err("External tool arguments contain an unclosed quote".into());
    }
    if in_token {
        args.push(current);
    }
    Ok(args)
}

pub fn expand_arguments(
    template: &str,
    default_template: &str,
    variables: &[(&str, &Path)],
) -> Result<Vec<String>, String> {
    let source = if template.trim().is_empty() {
        default_template
    } else {
        template
    };
    let mut args = split_arguments(source)?;
    for arg in &mut args {
        for &(placeholder, path) in variables {
            if arg.contains(placeholder) {
                let replacement = path.to_string_lossy();
                *arg = arg.replace(placeholder, &replacement);
            }
        }
    }
    Ok(args)
}

pub fn launch_diff(
    git: &GitContext,
    root: &Path,
    target: &DiffTarget,
    tool: &ExternalTool,
) -> Result<(), String> {
    if !tool.is_configured() {
        return Err("External diff tool is not configured. Configure it in Preferences.".into());
    }
    let temp_dir = create_temp_dir()?;
    let prepared = prepare_diff_files(git, root, target, &temp_dir).and_then(|(left, right)| {
        let args = expand_arguments(
            &tool.arguments,
            ExternalTool::DEFAULT_DIFF_ARGUMENTS,
            &[
                ("${leftFile}", left.as_path()),
                ("${rightFile}", right.as_path()),
            ],
        )?;
        Ok(args)
    });
    let args = match prepared {
        Ok(args) => args,
        Err(error) => {
            let _ = fs::remove_dir_all(&temp_dir);
            return Err(error);
        }
    };
    let mut child = match spawn_tool(tool.command.trim(), &args, root, "external diff tool") {
        Ok(child) => child,
        Err(error) => {
            let _ = fs::remove_dir_all(&temp_dir);
            return Err(error);
        }
    };
    let _ = std::thread::Builder::new()
        .name("sannygit-external-diff".into())
        .spawn(move || {
            let _ = child.wait();
            let _ = fs::remove_dir_all(&temp_dir);
        });
    Ok(())
}

/// The merge tool process and the channel that reports when it exits.
pub struct MergeWatch {
    pub receiver: mpsc::Receiver<()>,
    pub worker: JoinHandle<()>,
}

impl std::fmt::Debug for MergeWatch {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("MergeWatch")
    }
}

pub fn launch_merge(
    git: &GitContext,
    root: &Path,
    path: &str,
    tool: &ExternalTool,
    on_exit: Option<Box<dyn FnOnce() + Send>>,
) -> Result<MergeWatch, String> {
    if !tool.is_configured() {
        return Err("External merge tool is not configured. Configure it in Preferences.".into());
    }
    let temp_dir = create_temp_dir()?;
    let prepared = prepare_merge_files(git, root, path, &temp_dir).and_then(|files| {
        let args = expand_arguments(
            &tool.arguments,
            ExternalTool::DEFAULT_MERGE_ARGUMENTS,
            &[
                ("${baseFile}", files.base.as_path()),
                ("${leftFile}", files.left.as_path()),
                ("${rightFile}", files.right.as_path()),
                ("${mergedFile}", files.merged.as_path()),
            ],
        )?;
        Ok(args)
    });
    let args = match prepared {
        Ok(args) => args,
        Err(error) => {
            let _ = fs::remove_dir_all(&temp_dir);
            return Err(error);
        }
    };
    let mut child = match spawn_tool(tool.command.trim(), &args, root, "external merge tool") {
        Ok(child) => child,
        Err(error) => {
            let _ = fs::remove_dir_all(&temp_dir);
            return Err(error);
        }
    };
    let (sender, receiver) = mpsc::channel();
    let cleanup_dir = temp_dir.clone();
    let worker = std::thread::Builder::new()
        .name("sannygit-external-merge".into())
        .spawn(move || {
            let _ = child.wait();
            let _ = fs::remove_dir_all(&cleanup_dir);
            let _ = sender.send(());
            if let Some(callback) = on_exit {
                callback();
            }
        })
        .map_err(|error| {
            let _ = fs::remove_dir_all(&temp_dir);
            format!("Cannot start external merge tool: {error}")
        })?;
    Ok(MergeWatch { receiver, worker })
}

pub fn launch_edit(root: Option<&Path>, path: &Path, tool: &ExternalTool) -> Result<(), String> {
    if !tool.is_configured() {
        return Err("External edit tool is not configured. Configure it in Preferences.".into());
    }
    let canonical = path
        .canonicalize()
        .map_err(|error| format!("Cannot edit file: {error}"))?;
    if !canonical.is_file() {
        return Err("The working-tree path is not a file".into());
    }
    let args = expand_arguments(
        &tool.arguments,
        ExternalTool::DEFAULT_EDIT_ARGUMENTS,
        &[("${filePath}", canonical.as_path())],
    )?;
    let working_dir = root
        .filter(|dir| dir.is_dir())
        .or_else(|| canonical.parent().filter(|dir| dir.is_dir()))
        .unwrap_or_else(|| Path::new("."));
    let _child = spawn_tool(
        tool.command.trim(),
        &args,
        working_dir,
        "external edit tool",
    )?;
    Ok(())
}

struct MergeFiles {
    base: PathBuf,
    left: PathBuf,
    right: PathBuf,
    merged: PathBuf,
}

fn prepare_diff_files(
    git: &GitContext,
    root: &Path,
    target: &DiffTarget,
    temp_dir: &Path,
) -> Result<(PathBuf, PathBuf), String> {
    let name = safe_file_name(&target.path);
    let left_bytes = match target.kind {
        ChangeKind::Untracked | ChangeKind::Ignored => Vec::new(),
        ChangeKind::Renamed => {
            let source = target.original_path.as_deref().unwrap_or(&target.path);
            read_blob_candidates(
                git,
                root,
                &[format!("HEAD:{source}"), format!("HEAD:{}", target.path)],
            )?
            .unwrap_or_default()
        }
        ChangeKind::Added => {
            read_blob_candidates(git, root, &[format!("HEAD:{}", target.path)])?.unwrap_or_default()
        }
        ChangeKind::Modified | ChangeKind::Deleted | ChangeKind::Conflicted => {
            read_blob_candidates(
                git,
                root,
                &[
                    format!("HEAD:{}", target.path),
                    format!(":0:{}", target.path),
                ],
            )?
            .unwrap_or_default()
        }
    };
    let left = write_temp_file(temp_dir, "left", &name, &left_bytes)?;
    let working = root.join(&target.path);
    let right = if working.is_file() {
        working
    } else {
        write_temp_file(temp_dir, "right", &name, &[])?
    };
    Ok((left, right))
}

fn prepare_merge_files(
    git: &GitContext,
    root: &Path,
    path: &str,
    temp_dir: &Path,
) -> Result<MergeFiles, String> {
    let name = safe_file_name(path);
    let base_bytes = read_git_blob(git, root, &format!(":1:{path}"))?.unwrap_or_default();
    let left_bytes = read_git_blob(git, root, &format!(":2:{path}"))?.unwrap_or_default();
    let right_bytes = read_git_blob(git, root, &format!(":3:{path}"))?.unwrap_or_default();
    let base = write_temp_file(temp_dir, "base", &name, &base_bytes)?;
    let left = write_temp_file(temp_dir, "left", &name, &left_bytes)?;
    let right = write_temp_file(temp_dir, "right", &name, &right_bytes)?;
    let merged = root.join(path);
    Ok(MergeFiles {
        base,
        left,
        right,
        merged,
    })
}

fn read_blob_candidates(
    git: &GitContext,
    root: &Path,
    objects: &[String],
) -> Result<Option<Vec<u8>>, String> {
    for object in objects {
        if let Some(bytes) = read_git_blob(git, root, object)? {
            return Ok(Some(bytes));
        }
    }
    Ok(None)
}

fn read_git_blob(git: &GitContext, root: &Path, object: &str) -> Result<Option<Vec<u8>>, String> {
    if git::run(git, root, &["cat-file", "-e", object]).is_err() {
        return Ok(None);
    }
    git::run(git, root, &["cat-file", "blob", object]).map(Some)
}

fn create_temp_dir() -> Result<PathBuf, String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    loop {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "sannygit-external-{}-{stamp}-{id}",
            std::process::id()
        ));
        match fs::create_dir(&dir) {
            Ok(()) => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
                }
                return Ok(dir);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(format!(
                    "Cannot create temporary files for external tool: {error}"
                ));
            }
        }
    }
}

fn safe_file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty() && *name != "." && *name != "..")
        .unwrap_or("file")
        .replace(['/', '\\', ':', '\0'], "_")
}

fn write_temp_file(
    dir: &Path,
    prefix: &str,
    file_name: &str,
    contents: &[u8],
) -> Result<PathBuf, String> {
    use std::io::Write;
    let path = dir.join(format!("{prefix}-{file_name}"));
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts
        .open(&path)
        .map_err(|error| format!("Cannot write temporary file for external tool: {error}"))?;
    file.write_all(contents)
        .map_err(|error| format!("Cannot write temporary file for external tool: {error}"))?;
    Ok(path)
}

fn spawn_tool(
    command: &str,
    args: &[String],
    root: &Path,
    label: &str,
) -> Result<std::process::Child, String> {
    let mut process = Command::new(command);
    process
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    process
        .spawn()
        .map_err(|error| format!("Cannot launch {label}: {error}"))
}

#[cfg(test)]
mod tests;
