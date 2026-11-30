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
    let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "sannygit-external-{}-{stamp}-{id}",
        std::process::id()
    ));
    fs::create_dir_all(&dir)
        .map_err(|error| format!("Cannot create temporary files for external tool: {error}"))?;
    Ok(dir)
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
    let path = dir.join(format!("{prefix}-{file_name}"));
    fs::write(&path, contents)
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
mod tests {
    use super::*;
    use crate::test_support::TempRepo;
    #[cfg(unix)]
    use std::time::Duration;

    #[test]
    fn splits_and_expands_quoted_arguments_and_spaces_in_paths() {
        let args = expand_arguments(
            "--diff \"${leftFile}\" '${rightFile}' --title=\"Compare Files\" -o=${rightFile}",
            ExternalTool::DEFAULT_DIFF_ARGUMENTS,
            &[
                ("${leftFile}", Path::new("/tmp/left file.rs")),
                ("${rightFile}", Path::new("/work/my repo/src/main.rs")),
            ],
        )
        .unwrap();
        assert_eq!(
            args,
            vec![
                "--diff",
                "/tmp/left file.rs",
                "/work/my repo/src/main.rs",
                "--title=Compare Files",
                "-o=/work/my repo/src/main.rs",
            ]
        );
    }

    #[test]
    fn empty_arguments_fall_back_to_default_placeholders() {
        let args = expand_arguments(
            "   ",
            ExternalTool::DEFAULT_MERGE_ARGUMENTS,
            &[
                ("${baseFile}", Path::new("/tmp/base.txt")),
                ("${leftFile}", Path::new("/tmp/left.txt")),
                ("${rightFile}", Path::new("/tmp/right.txt")),
                ("${mergedFile}", Path::new("/repo/file.txt")),
            ],
        )
        .unwrap();
        assert_eq!(
            args,
            vec![
                "/tmp/base.txt",
                "/tmp/left.txt",
                "/tmp/right.txt",
                "/repo/file.txt",
            ]
        );
    }

    #[test]
    fn unclosed_quote_in_arguments_returns_error() {
        let error = split_arguments("--diff \"${leftFile}").unwrap_err();
        assert!(error.contains("unclosed quote"));
    }

    #[test]
    fn unconfigured_tools_return_clear_errors() {
        let repo = TempRepo::new();
        let git = GitContext::new(String::new());
        let diff_error = launch_diff(
            &git,
            &repo.0,
            &DiffTarget {
                path: "file.txt".into(),
                original_path: None,
                kind: ChangeKind::Modified,
            },
            &ExternalTool::default_diff(),
        )
        .unwrap_err();
        assert!(diff_error.contains("External diff tool is not configured"));

        let merge_error = launch_merge(
            &git,
            &repo.0,
            "file.txt",
            &ExternalTool::default_merge(),
            None,
        )
        .unwrap_err();
        assert!(merge_error.contains("External merge tool is not configured"));
    }

    #[test]
    fn prepares_diff_files_from_head_and_working_tree() {
        let repo = TempRepo::new();
        repo.write("notes.txt", "before\n");
        repo.git(&["add", "notes.txt"]);
        repo.git(&["commit", "-m", "initial"]);
        repo.write("notes.txt", "after\n");

        let temp_dir = create_temp_dir().unwrap();
        let git = GitContext::new(String::new());
        let (left, right) = prepare_diff_files(
            &git,
            &repo.0,
            &DiffTarget {
                path: "notes.txt".into(),
                original_path: None,
                kind: ChangeKind::Modified,
            },
            &temp_dir,
        )
        .unwrap();
        assert_eq!(fs::read_to_string(&left).unwrap(), "before\n");
        assert_eq!(right, repo.0.join("notes.txt"));
        assert_eq!(fs::read_to_string(&right).unwrap(), "after\n");

        let (untracked_left, untracked_right) = prepare_diff_files(
            &git,
            &repo.0,
            &DiffTarget {
                path: "new.txt".into(),
                original_path: None,
                kind: ChangeKind::Untracked,
            },
            &temp_dir,
        )
        .unwrap();
        assert_eq!(fs::read_to_string(&untracked_left).unwrap(), "");
        assert_eq!(fs::read_to_string(&untracked_right).unwrap(), "");
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[cfg(unix)]
    #[test]
    fn launches_merge_tool_with_conflict_stages_and_cleans_up_temp_files() {
        use std::os::unix::fs::PermissionsExt;

        let repo = TempRepo::new();
        repo.write("conflict.txt", "base\n");
        repo.git(&["add", "conflict.txt"]);
        repo.git(&["commit", "-m", "base"]);
        repo.git(&["checkout", "-b", "feature"]);
        repo.write("conflict.txt", "theirs\n");
        repo.git(&["commit", "-am", "theirs"]);
        repo.git(&["checkout", "main"]);
        repo.write("conflict.txt", "ours\n");
        repo.git(&["commit", "-am", "ours"]);
        let merge_output = Command::new("git")
            .current_dir(&repo.0)
            .args(["merge", "feature"])
            .output()
            .unwrap();
        assert!(!merge_output.status.success());

        let record_dir = create_temp_dir().unwrap();
        let record_file = record_dir.join("captured.txt");
        let script = record_dir.join("fake-merge.sh");
        fs::write(
            &script,
            format!(
                "#!/bin/sh\nprintf 'BASE=%s|LEFT=%s|RIGHT=%s|MERGED=%s\\n' \"$(cat \"$1\")\" \"$(cat \"$2\")\" \"$(cat \"$3\")\" \"$4\" > \"{}\"\nprintf '%s\\n' \"$1\" >> \"{}\"\nprintf 'resolved\\n' > \"$4\"\n",
                record_file.display(),
                record_file.display()
            ),
        )
        .unwrap();
        let mut perms = fs::metadata(&script).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&script, perms).unwrap();

        let git = GitContext::new(String::new());
        let tool = ExternalTool {
            command: script.to_string_lossy().into_owned(),
            arguments: ExternalTool::DEFAULT_MERGE_ARGUMENTS.into(),
        };
        let done = launch_merge(&git, &repo.0, "conflict.txt", &tool, None).unwrap();
        done.receiver
            .recv_timeout(Duration::from_secs(5))
            .expect("merge tool should finish");

        let captured = fs::read_to_string(&record_file).unwrap();
        let mut lines = captured.lines();
        assert_eq!(
            lines.next().unwrap(),
            format!(
                "BASE=base|LEFT=ours|RIGHT=theirs|MERGED={}",
                repo.0.join("conflict.txt").display()
            )
        );
        let temp_base_path = PathBuf::from(lines.next().unwrap());
        assert!(
            !temp_base_path.exists(),
            "temporary conflict stage file should be cleaned up after tool exits"
        );
        assert_eq!(
            fs::read_to_string(repo.0.join("conflict.txt")).unwrap(),
            "resolved\n"
        );
        let _ = fs::remove_dir_all(&record_dir);
    }

    #[cfg(unix)]
    #[test]
    fn launches_diff_tool_and_passes_head_and_working_files() {
        use std::os::unix::fs::PermissionsExt;

        let repo = TempRepo::new();
        repo.write("item.txt", "v1\n");
        repo.git(&["add", "item.txt"]);
        repo.git(&["commit", "-m", "v1"]);
        repo.write("item.txt", "v2\n");

        let record_dir = create_temp_dir().unwrap();
        let record_file = record_dir.join("diff-captured.txt");
        let script = record_dir.join("fake-diff.sh");
        fs::write(
            &script,
            format!(
                "#!/bin/sh\nprintf 'LEFT=%s|RIGHT=%s\\n' \"$(cat \"$1\")\" \"$(cat \"$2\")\" > \"{}\"\n",
                record_file.display()
            ),
        )
        .unwrap();
        let mut perms = fs::metadata(&script).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&script, perms).unwrap();

        let git = GitContext::new(String::new());
        let tool = ExternalTool {
            command: script.to_string_lossy().into_owned(),
            arguments: ExternalTool::DEFAULT_DIFF_ARGUMENTS.into(),
        };
        launch_diff(
            &git,
            &repo.0,
            &DiffTarget {
                path: "item.txt".into(),
                original_path: None,
                kind: ChangeKind::Modified,
            },
            &tool,
        )
        .unwrap();

        let mut captured = None;
        for _ in 0..50 {
            if let Ok(content) = fs::read_to_string(&record_file) {
                if !content.is_empty() {
                    captured = Some(content);
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(captured.as_deref(), Some("LEFT=v1|RIGHT=v2\n"));
        let _ = fs::remove_dir_all(&record_dir);
    }
}
