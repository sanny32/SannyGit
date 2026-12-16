//! Interactive rebase, squash, modify commit, and split commit execution.
use crate::git::{self, GitContext, Sequencing};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TodoAction {
    Pick,
    Reword,
    Edit,
    Squash,
    Fixup,
    Drop,
}

impl TodoAction {
    pub const ALL: [Self; 6] = [
        Self::Pick,
        Self::Reword,
        Self::Edit,
        Self::Squash,
        Self::Fixup,
        Self::Drop,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Pick => "Pick",
            Self::Reword => "Reword",
            Self::Edit => "Edit",
            Self::Squash => "Squash",
            Self::Fixup => "Fixup",
            Self::Drop => "Drop",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TodoEntry {
    pub hash: String,
    pub short_hash: String,
    pub subject: String,
    pub full_message: String,
    pub action: TodoAction,
    pub edited_message: String,
}

#[derive(Clone, Debug)]
pub struct InteractivePlan {
    /// Parent commit of the oldest rebased commit, or `None` for `--root`.
    pub base: Option<String>,
    /// Oldest-first commit entries.
    pub entries: Vec<TodoEntry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InteractiveOutcome {
    Completed,
    Paused,
}

pub fn load_plan(
    git: &GitContext,
    root: &Path,
    branch: &str,
    head: &str,
    from_commit: &str,
    allow_pushed: bool,
) -> Result<InteractivePlan, String> {
    if !git::is_object_id(head) || !git::is_object_id(from_commit) {
        return Err("Select a valid commit before starting interactive rebase.".into());
    }
    git::require_no_operation(git, root)?;
    if git::head_branch_name(git, root)?.as_deref() != Some(branch)
        || git::head_oid(git, root)? != head
    {
        return Err("The current branch or HEAD changed. Refresh and retry.".into());
    }
    if !git::is_ancestor(git, root, from_commit, head)? {
        return Err("Select a commit reachable from the current branch.".into());
    }
    git::check_published(git, root, from_commit, allow_pushed)?;

    let parents_raw = git::text(git::run(
        git,
        root,
        &["show", "-s", "--format=%P", from_commit],
    )?)?;
    let parents: Vec<&str> = parents_raw.split_whitespace().collect();
    if parents.len() > 1 {
        return Err("Interactive rebase across merge commits is not supported.".into());
    }
    let base = parents.first().map(|oid| (*oid).to_owned());
    let range = match &base {
        Some(parent) => format!("{parent}..{head}"),
        None => head.to_owned(),
    };
    let raw = git::text(git::run(
        git,
        root,
        &[
            "log",
            "--reverse",
            "--format=%H%x1f%h%x1f%P%x1f%s%x1f%B%x1e",
            &range,
        ],
    )?)?;
    let mut entries = Vec::new();
    for record in raw.split('\x1e') {
        let record = record.trim_start_matches(['\n', '\r']);
        if record.is_empty() {
            continue;
        }
        let mut fields = record.splitn(5, '\x1f');
        let hash = fields.next().unwrap_or_default().trim().to_owned();
        let short_hash = fields.next().unwrap_or_default().trim().to_owned();
        let commit_parents = fields.next().unwrap_or_default();
        let subject = fields.next().unwrap_or_default().trim().to_owned();
        let full_message = fields
            .next()
            .unwrap_or_default()
            .trim_end_matches(['\n', '\r'])
            .replace("\r\n", "\n");
        if commit_parents.split_whitespace().count() > 1 {
            return Err("Interactive rebase across merge commits is not supported.".into());
        }
        if !git::is_object_id(&hash) {
            continue;
        }
        entries.push(TodoEntry {
            hash,
            short_hash,
            subject,
            edited_message: full_message.clone(),
            full_message,
            action: TodoAction::Pick,
        });
    }
    if entries.is_empty() {
        return Err("No commits found in the selected rebase range.".into());
    }
    Ok(InteractivePlan { base, entries })
}

pub fn validate_plan(entries: &[TodoEntry]) -> Result<(), String> {
    if entries.is_empty() {
        return Err("At least one commit is required for interactive rebase.".into());
    }
    let first_kept = entries
        .iter()
        .find(|entry| entry.action != TodoAction::Drop);
    if let Some(first) = first_kept {
        if matches!(first.action, TodoAction::Squash | TodoAction::Fixup) {
            return Err("The first non-dropped commit cannot be squashed or fixed up.".into());
        }
    }
    for entry in entries {
        if entry.action == TodoAction::Reword {
            git::validate_message(&entry.edited_message)?;
        }
    }
    Ok(())
}

pub fn execute_plan(
    git: &GitContext,
    root: &Path,
    expected_head: &str,
    expected_branch: &str,
    plan: &InteractivePlan,
    allow_pushed: bool,
) -> Result<InteractiveOutcome, String> {
    validate_plan(&plan.entries)?;
    if !git::is_object_id(expected_head) {
        return Err("An existing HEAD commit is required before rebasing.".into());
    }
    git::require_no_operation(git, root)?;
    if git::head_branch_name(git, root)?.as_deref() != Some(expected_branch)
        || git::head_oid(git, root)? != expected_head
    {
        return Err("The current branch or HEAD changed. Refresh and retry.".into());
    }
    if !git::load_changes(git, root)?.is_empty() {
        return Err("Commit or stash local changes before rebasing.".into());
    }
    if let Some(first) = plan.entries.first() {
        git::check_published(git, root, &first.hash, allow_pushed)?;
    }

    let git_dir = git::operation_directory(git, root)?;
    let staging_dir = git_dir.join("sannygit-rebase");
    let _ = std::fs::remove_dir_all(&staging_dir);
    std::fs::create_dir_all(&staging_dir)
        .map_err(|error| format!("Could not prepare interactive rebase files: {error}"))?;

    let mut todo_lines = Vec::new();
    for (index, entry) in plan.entries.iter().enumerate() {
        match entry.action {
            TodoAction::Pick => todo_lines.push(format!("pick {}", entry.hash)),
            TodoAction::Edit => todo_lines.push(format!("edit {}", entry.hash)),
            TodoAction::Fixup => todo_lines.push(format!("fixup {}", entry.hash)),
            TodoAction::Drop => todo_lines.push(format!("drop {}", entry.hash)),
            TodoAction::Reword => {
                todo_lines.push(format!("pick {}", entry.hash));
                if entry.edited_message != entry.full_message {
                    let msg_path = write_message_file(&staging_dir, index, &entry.edited_message)?;
                    todo_lines.push(format!(
                        "exec git commit --amend -F {}",
                        posix_shell_quote(&msg_path)
                    ));
                }
            }
            TodoAction::Squash => {
                if entry.edited_message != entry.full_message
                    && git::validate_message(&entry.edited_message).is_ok()
                {
                    let msg_path = write_message_file(&staging_dir, index, &entry.edited_message)?;
                    todo_lines.push(format!("fixup {}", entry.hash));
                    todo_lines.push(format!(
                        "exec git commit --amend -F {}",
                        posix_shell_quote(&msg_path)
                    ));
                } else {
                    todo_lines.push(format!("squash {}", entry.hash));
                }
            }
        }
    }
    let todo_path = staging_dir.join("todo.txt");
    let mut todo_content = todo_lines.join("\n");
    todo_content.push('\n');
    git::atomic_write(&todo_path, todo_content.as_bytes())?;

    let seq_editor_cfg = format!("sequence.editor=cp {}", posix_shell_quote(&todo_path));
    let mut args = vec![
        "-c",
        &seq_editor_cfg,
        "-c",
        "core.editor=true",
        "rebase",
        "-i",
        "--merge",
        "--no-autostash",
        "--no-autosquash",
        "--no-rebase-merges",
        "--no-update-refs",
        "--no-fork-point",
    ];
    match &plan.base {
        Some(base) => args.push(base),
        None => args.push("--root"),
    }

    git::run(git, root, &args).map_err(|error| {
        format!(
            "{error}\nIf conflicts occurred, resolve them in the working tree, then use Continue or Abort."
        )
    })?;

    let (_, sequencing) = git::load_changes_and_sequencing(git, root)?;
    if sequencing == Sequencing::Rebase {
        Ok(InteractiveOutcome::Paused)
    } else {
        let _ = std::fs::remove_dir_all(&staging_dir);
        Ok(InteractiveOutcome::Completed)
    }
}

pub fn execute_squash(
    git: &GitContext,
    root: &Path,
    expected_head: &str,
    expected_branch: &str,
    first_commit: &str,
    message: &str,
    allow_pushed: bool,
) -> Result<InteractiveOutcome, String> {
    git::validate_message(message)?;
    let mut plan = load_plan(
        git,
        root,
        expected_branch,
        expected_head,
        first_commit,
        allow_pushed,
    )?;
    if plan.entries.len() < 2 {
        return Err("Select an ancestor commit so at least two commits can be squashed.".into());
    }
    let last_index = plan.entries.len() - 1;
    for (index, entry) in plan.entries.iter_mut().enumerate() {
        if index == 0 {
            entry.action = TodoAction::Pick;
        } else if index == last_index {
            entry.action = TodoAction::Squash;
            entry.full_message = String::new();
            entry.edited_message = message.to_owned();
        } else {
            entry.action = TodoAction::Fixup;
        }
    }
    execute_plan(
        git,
        root,
        expected_head,
        expected_branch,
        &plan,
        allow_pushed,
    )
}

pub fn execute_modify(
    git: &GitContext,
    root: &Path,
    expected_head: &str,
    expected_branch: &str,
    commit: &str,
    allow_pushed: bool,
) -> Result<InteractiveOutcome, String> {
    let mut plan = load_plan(
        git,
        root,
        expected_branch,
        expected_head,
        commit,
        allow_pushed,
    )?;
    plan.entries[0].action = TodoAction::Edit;
    execute_plan(
        git,
        root,
        expected_head,
        expected_branch,
        &plan,
        allow_pushed,
    )
}

pub fn execute_split(
    git: &GitContext,
    root: &Path,
    expected_head: &str,
    expected_branch: &str,
    commit: &str,
    allow_pushed: bool,
) -> Result<InteractiveOutcome, String> {
    let mut plan = load_plan(
        git,
        root,
        expected_branch,
        expected_head,
        commit,
        allow_pushed,
    )?;
    if plan.base.is_none() {
        return Err("Cannot split the root commit.".into());
    }
    plan.entries[0].action = TodoAction::Edit;
    let outcome = execute_plan(
        git,
        root,
        expected_head,
        expected_branch,
        &plan,
        allow_pushed,
    )?;
    if outcome == InteractiveOutcome::Paused {
        git::run(git, root, &["reset", "HEAD~1"])?;
    }
    Ok(outcome)
}

fn write_message_file(dir: &Path, index: usize, message: &str) -> Result<PathBuf, String> {
    let path = dir.join(format!("msg-{index}.txt"));
    let mut bytes = message.as_bytes().to_vec();
    if !bytes.ends_with(b"\n") {
        bytes.push(b'\n');
    }
    git::atomic_write(&path, &bytes)?;
    Ok(path)
}

fn posix_shell_quote(path: &Path) -> String {
    let text = path.to_string_lossy();
    let normalized = if cfg!(windows) {
        text.replace('\\', "/")
    } else {
        text.into_owned()
    };
    let escaped = normalized.replace('\'', "'\\''");
    format!("'{escaped}'")
}
