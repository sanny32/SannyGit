//! git commit implementation.
use super::*;

pub fn validate_message(message: &str) -> Result<(), String> {
    if message.trim().is_empty() {
        return Err("Enter a commit message.".into());
    }
    if message.contains('\0') {
        return Err("Commit messages cannot contain NUL characters.".into());
    }
    if message.len() > 65_536 {
        return Err("Commit message exceeds the 64 KiB limit.".into());
    }
    Ok(())
}

/// One content selection shared by commit, amend, preview and message generation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CommitContents {
    #[default]
    All,
    Staged,
}

impl CommitContents {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All changes",
            Self::Staged => "Staged only",
        }
    }
}

#[derive(Clone, Debug)]
pub struct CommitPatchOptions {
    pub max_new_file_content_bytes: usize,
    pub path_excludes: Vec<String>,
}

impl Default for CommitPatchOptions {
    fn default() -> Self {
        Self {
            max_new_file_content_bytes: crate::llm::DEFAULT_MAX_NEW_FILE_CONTENT_BYTES as usize,
            path_excludes: Vec::new(),
        }
    }
}

impl From<&crate::llm::Config> for CommitPatchOptions {
    fn from(config: &crate::llm::Config) -> Self {
        Self {
            path_excludes: config.patch_path_excludes(),
            ..Self::default()
        }
    }
}

/// Read-only preview of the resulting commit relative to its first parent.
/// For amend this includes the existing commit as well as the selected changes.
pub fn commit_patch(
    git: &GitContext,
    root: &Path,
    contents: CommitContents,
    amend_head: Option<&str>,
    options: CommitPatchOptions,
) -> Result<String, String> {
    let head = text(run(git, root, &["rev-parse", "--revs-only", "HEAD"])?)?;
    let base = if let Some(expected) = amend_head {
        check_amend_head(git, root, expected)?;
        let parents = text(run(
            git,
            root,
            &["rev-list", "--parents", "-n", "1", expected],
        )?)?;
        parents.split_whitespace().nth(1).map(str::to_owned)
    } else {
        let head = head.trim();
        (!head.is_empty()).then(|| head.to_owned())
    };
    let base = match base {
        Some(base) => base,
        None => text(run_with_input(
            git,
            root,
            &["hash-object", "-t", "tree", "--stdin"],
            Some(b""),
        )?)?
        .trim()
        .to_owned(),
    };
    let mut arg_storage: Vec<String> = diff_args().into_iter().map(str::to_owned).collect();
    if contents == CommitContents::Staged {
        arg_storage.push("--cached".to_owned());
    }
    arg_storage.push(base);
    arg_storage.push("--".to_owned());
    arg_storage.push(".".to_owned());
    for pattern in &options.path_excludes {
        arg_storage.push(format!(":(exclude){pattern}"));
    }
    let args: Vec<&str> = arg_storage.iter().map(String::as_str).collect();
    let mut patch = text(run(git, root, &args)?)?;
    if contents == CommitContents::All {
        // Preview new files without staging them or modifying the real index.
        for change in load(git, root)?.changes {
            if change.kind == ChangeKind::Untracked {
                if path_excluded(&change.path, &options.path_excludes) {
                    continue;
                }
                if omit_untracked_patch_content(
                    root,
                    &change.path,
                    options.max_new_file_content_bytes,
                ) {
                    writeln!(
                        patch,
                        "\nNew file: {} (content omitted; use the path only)",
                        change.path
                    )
                    .map_err(|e| e.to_string())?;
                } else {
                    writeln!(patch, "\nNew file: {}", change.path).map_err(|e| e.to_string())?;
                    patch.push_str(&diff(git, root, &change.path, change.kind, None)?);
                }
                if patch.len() > OUTPUT_LIMIT {
                    return Err("Commit diff exceeds the 2 MiB limit".into());
                }
            }
        }
    }
    Ok(patch)
}

/// Commits explicitly selected contents after a UI action.
pub fn commit(
    git: &GitContext,
    root: &Path,
    message: &str,
    contents: CommitContents,
) -> Result<(), String> {
    commit_with_mode(git, root, message, None, contents)
}

/// Loads HEAD explicitly rather than relying on the filtered journal selection.
pub fn amend_message(git: &GitContext, root: &Path) -> Result<(String, String), String> {
    require_no_operation(git, root)?;
    let head = text(run(git, root, &["rev-parse", "--revs-only", "HEAD"])?)?;
    let head = head.trim();
    if head.is_empty() {
        return Err("There is no commit to amend.".into());
    }
    let message = text(run(
        git,
        root,
        &[
            "show",
            "--no-patch",
            "--no-notes",
            "--no-show-signature",
            "--encoding=UTF-8",
            "--format=format:%B",
            head,
            "--",
        ],
    )?)?;
    validate_message(&message)?;
    Ok((head.to_owned(), message.trim_end_matches('\n').to_owned()))
}

pub fn amend_commit(
    git: &GitContext,
    root: &Path,
    message: &str,
    expected_head: &str,
    contents: CommitContents,
    allow_pushed: bool,
) -> Result<(), String> {
    check_amend_head(git, root, expected_head)?;
    commit_with_mode(
        git,
        root,
        message,
        Some((expected_head, allow_pushed)),
        contents,
    )
}

fn check_amend_head(git: &GitContext, root: &Path, expected_head: &str) -> Result<(), String> {
    let head = text(run(git, root, &["rev-parse", "--verify", "HEAD"])?)?;
    if head.trim() != expected_head {
        return Err("HEAD has changed. Turn off Amend last commit and enable it again.".into());
    }
    require_no_operation(git, root)
}

fn commit_with_mode(
    git: &GitContext,
    root: &Path,
    message: &str,
    amend: Option<(&str, bool)>,
    contents: CommitContents,
) -> Result<(), String> {
    validate_message(message)?;
    let merging = check_operation(git, root, amend.is_none())?;
    let snapshot = load(git, root)?;
    if snapshot
        .changes
        .iter()
        .any(|c| c.kind == ChangeKind::Conflicted)
    {
        return Err("Resolve all conflicts before committing.".into());
    }
    if snapshot.changes.is_empty() && amend.is_none() && !merging {
        return Err("There are no changes to commit.".into());
    }
    if contents == CommitContents::Staged
        && amend.is_none()
        && !merging
        && !snapshot.changes.iter().any(|c| c.staged)
    {
        return Err("There are no staged changes to commit.".into());
    }
    let cleaned;
    let message = if merging {
        cleaned = text(run_with_input(
            git,
            root,
            &["stripspace", "--strip-comments"],
            Some(message.as_bytes()),
        )?)?;
        validate_message(&cleaned)?;
        &cleaned
    } else {
        message
    };
    if let Some((head, allow_pushed)) = amend {
        check_published(git, root, head, allow_pushed)?;
    }
    if contents == CommitContents::All {
        run(git, root, &["add", "--all"])?;
    }
    // stdin preserves multiline messages without a shell or a message file.
    // Git's configured identity, hooks and signing remain in effect.
    let mut args = vec!["commit", "--file=-", "--cleanup=whitespace"];
    if amend.is_some() {
        args.push("--amend");
    }
    run_with_input(git, root, &args, Some(message.as_bytes())).map(|_| ())
}
