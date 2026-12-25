//! git status implementation.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Sequencing {
    #[default]
    None,
    Merge,
    SquashMerge,
    CherryPick,
    Revert,
    Rebase,
    Sequencer,
}

impl Sequencing {
    pub fn banner(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Merge => "Merge in progress",
            Self::SquashMerge => "Squash merge in progress",
            Self::CherryPick => "Cherry-pick in progress",
            Self::Revert => "Revert in progress",
            Self::Rebase => "Rebase in progress",
            Self::Sequencer => "Git sequence in progress",
        }
    }

    pub fn abort_help(self) -> &'static str {
        match self {
            Self::None => "Abort the current operation",
            Self::Merge => "Abort the current merge",
            Self::SquashMerge => "Abort the current squash merge",
            Self::CherryPick => "Abort the current cherry-pick",
            Self::Revert => "Abort the current revert",
            Self::Rebase => "Abort the current rebase",
            Self::Sequencer => "Finish the current Git sequence outside SannyGit",
        }
    }

    pub fn supports_skip(self) -> bool {
        matches!(self, Self::CherryPick | Self::Revert | Self::Rebase)
    }
}

pub struct Snapshot {
    pub repository: Repository,
    /// Git's resolved toplevel when `repository.path` is another spelling of it.
    /// Bookmark lookup accepts either spelling. Empty when they already match.
    pub resolved_path: String,
    pub branch: String,
    /// Full HEAD commit id. Empty when the branch has no commits yet.
    pub head: String,
    pub changes: Vec<ChangeFile>,
    pub sequencing: Sequencing,
    pub merging: bool,
    pub merge_message: Option<String>,
    pub bisect: Option<crate::bisect::BisectState>,
    pub rebase_progress: Option<Box<crate::rebase::RebaseProgress>>,
}

impl Snapshot {
    /// True when `path` names this work tree, including Git's other spelling.
    pub(crate) fn names_repository(&self, path: &str) -> bool {
        crate::repository::same_path(path, &self.repository.path)
            || (!self.resolved_path.is_empty()
                && crate::repository::same_path(path, &self.resolved_path))
    }
}

/// Resolve markers through Git so linked worktrees use their own operation state.
pub(crate) fn require_no_operation(git: &GitContext, root: &Path) -> Result<(), String> {
    check_operation(git, root, false).map(|_| ())
}

pub(crate) fn operation_directory(git: &GitContext, root: &Path) -> Result<PathBuf, String> {
    let directory = text(run(git, root, &["rev-parse", "--absolute-git-dir"])?)?;
    Ok(PathBuf::from(
        directory.strip_suffix('\n').unwrap_or(&directory),
    ))
}

pub(crate) fn check_operation(
    git: &GitContext,
    root: &Path,
    allow_merge: bool,
) -> Result<bool, String> {
    let directory = operation_directory(git, root)?;
    if crate::bisect::is_active(&directory)? {
        return Err("Finish or reset the in-progress bisect before retrying this action.".into());
    }
    let state = OperationState::read(&directory)?;
    if state.sequencing == Sequencing::None {
        return Ok(false);
    }
    if allow_merge && state.allows_resolution {
        return Ok(true);
    }
    Err("Finish the in-progress merge, rebase, cherry-pick or revert outside SannyGit before retrying this action.".into())
}

/// Porcelain status omits ignored files; reject collisions before Git can
/// replace them during a merge or a rebase's internal reset.
pub(crate) fn require_no_ignored_collisions(
    git: &GitContext,
    root: &Path,
    target: &str,
) -> Result<(), String> {
    let ignored = text(run(
        git,
        root,
        &[
            "ls-files",
            "--others",
            "--ignored",
            "--exclude-standard",
            "-z",
        ],
    )?)?;
    require_no_path_collisions(git, root, target, &ignored, "Ignored local files")
}

pub(crate) fn require_no_path_collisions(
    git: &GitContext,
    root: &Path,
    target: &str,
    local_paths: &str,
    file_kind: &str,
) -> Result<(), String> {
    if !local_paths.is_empty() {
        let paths = text(run(
            git,
            root,
            &["ls-tree", "-r", "--name-only", "-z", target],
        )?)?;
        let collisions = path_collisions(local_paths, &paths);
        if !collisions.is_empty() {
            const DISPLAY_LIMIT: usize = 20;
            let mut message = format!(
                "{file_kind} overlap paths in the selected commit. Move the listed files outside the repository and retry.\n\nGit diagnostic:\n"
            );
            for path in collisions.iter().take(DISPLAY_LIMIT) {
                let _ = writeln!(message, "{path:?}");
            }
            if collisions.len() > DISPLAY_LIMIT {
                let _ = write!(
                    message,
                    "\n{} more paths.",
                    collisions.len() - DISPLAY_LIMIT
                );
            }
            return Err(message);
        }
    }
    Ok(())
}

pub(super) fn path_collisions<'a>(local_paths: &'a str, target_paths: &str) -> Vec<&'a str> {
    let normalize = |path: &str| {
        if cfg!(windows) {
            path.to_lowercase()
        } else {
            path.to_owned()
        }
    };
    let targets: BTreeSet<_> = target_paths.split_terminator('\0').map(normalize).collect();
    local_paths
        .split_terminator('\0')
        .filter(|path| {
            let path = normalize(path);
            let mut ancestor = path.as_str();
            loop {
                if targets.contains(ancestor) {
                    return true;
                }
                let Some((parent, _)) = ancestor.rsplit_once('/') else {
                    break;
                };
                ancestor = parent;
            }
            let prefix = format!("{path}/");
            targets
                .range(prefix.clone()..)
                .next()
                .is_some_and(|entry| entry.starts_with(&prefix))
        })
        .collect()
}

/// Checked-out branch name, or `Detached at <short>` when HEAD is not a branch.
pub(crate) fn head_branch(git: &GitContext, path: &Path) -> Result<String, String> {
    match head_branch_name(git, path)? {
        Some(name) => Ok(name),
        None => Ok(format!(
            "Detached at {}",
            text(run(git, path, &["rev-parse", "--short", "HEAD"])?)?.trim()
        )),
    }
}

pub fn load(git: &GitContext, path: &Path) -> Result<Snapshot, String> {
    let root = text(run(git, path, &["rev-parse", "--show-toplevel"])?)?;
    // Git reports the resolved directory. A clone or bookmark may use another
    // spelling of that same directory (`/var` vs `/private/var`, or an 8.3 name).
    // Keep the caller's absolute path so the open row stays the one the UI created.
    let (path, root, resolved_path) = preferred_repository_path(path, &root);
    let branch = head_branch(git, &path)?;
    // The branch name does not change when another program commits on this branch.
    let head = text(run(git, &path, &["rev-parse", "--revs-only", "HEAD"])?)?
        .trim()
        .to_owned();
    let changes = load_changes(git, &path)?;
    let directory = operation_directory(git, &path)?;
    let sequencing = detect_sequencing(&directory)?;
    let merging = sequencing != Sequencing::None;
    let merge_message = if merging {
        read_merge_message(&directory)?
    } else {
        None
    };
    let bisect = crate::bisect::detect(&directory, &head)?;
    let rebase_progress = if sequencing == Sequencing::Rebase {
        crate::rebase::detect_progress(&directory).map(Box::new)
    } else {
        None
    };
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| root.clone());
    Ok(Snapshot {
        repository: Repository { name, path: root },
        resolved_path,
        branch,
        head,
        changes,
        sequencing,
        merging,
        merge_message,
        bisect,
        rebase_progress,
    })
}

/// Returns the path to keep, its string, and Git's spelling when that string differs.
fn preferred_repository_path(requested: &Path, reported: &str) -> (PathBuf, String, String) {
    // Preserve spaces in directory names. Drop only the line ending Git adds,
    // including a CR when a Windows pipe delivers CRLF.
    let reported = reported.trim_end_matches(['\r', '\n']);
    let reported_path = PathBuf::from(reported);
    if requested.is_absolute() && same_directory(requested, &reported_path) {
        let requested_path = requested.to_string_lossy().into_owned();
        // `C:\Users\RUNNER~1\...` and `\\?\C:\Users\runneradmin\...` are one
        // directory. The open row keeps the caller's spelling. Bookmark lookup
        // still needs the spelling Git resolved.
        let resolved = if requested_path == reported {
            String::new()
        } else {
            reported.to_owned()
        };
        return (requested.to_path_buf(), requested_path, resolved);
    }
    (reported_path, reported.to_owned(), String::new())
}

/// True when both paths name one directory. Used from Git workers, not the UI thread.
fn same_directory(left: &Path, right: &Path) -> bool {
    if left == right {
        return true;
    }
    if let (Ok(left), Ok(right)) = (left.canonicalize(), right.canonicalize()) {
        if left == right {
            return true;
        }
    }
    #[cfg(windows)]
    {
        // `canonicalize` fails for some 8.3 paths on CI. The file index still
        // matches a short name and its long name. A junction and its target do
        // not share a file index; the canonicalize check above covers those.
        if let (Some(left), Some(right)) = (windows_file_id(left), windows_file_id(right)) {
            return left == right;
        }
    }
    false
}

#[cfg(windows)]
fn windows_file_id(path: &Path) -> Option<(u32, u64)> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    // FILE_FLAG_BACKUP_SEMANTICS lets the open name a directory.
    const BACKUP_SEMANTICS: u32 = 0x0200_0000;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(BACKUP_SEMANTICS)
        .open(path)
        .ok()?;
    #[repr(C)]
    struct ByHandle {
        _attributes: u32,
        _creation_low: u32,
        _creation_high: u32,
        _access_low: u32,
        _access_high: u32,
        _write_low: u32,
        _write_high: u32,
        volume: u32,
        _size_high: u32,
        _size_low: u32,
        _links: u32,
        index_high: u32,
        index_low: u32,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetFileInformationByHandle(file: *mut std::ffi::c_void, info: *mut ByHandle) -> i32;
    }
    // SAFETY: `info` is a writable POD of integers, and the handle is open.
    let mut info = unsafe { std::mem::zeroed::<ByHandle>() };
    let read = unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) };
    (read != 0).then_some((
        info.volume,
        (u64::from(info.index_high) << 32) | u64::from(info.index_low),
    ))
}

pub(super) fn detect_sequencing(directory: &Path) -> Result<Sequencing, String> {
    Ok(OperationState::read(directory)?.sequencing)
}

/// One view of the per-worktree operation markers, used by snapshots,
/// mutation guards and abort dispatch alike.
pub(crate) struct OperationState {
    pub(crate) sequencing: Sequencing,
    pub(crate) allows_resolution: bool,
}

impl OperationState {
    pub(crate) fn read(directory: &Path) -> Result<Self, String> {
        let exists = |marker: &str| {
            directory
                .join(marker)
                .try_exists()
                .map_err(|error| format!("Could not check unfinished Git operations: {error}"))
        };
        let merge = exists("MERGE_HEAD")?;
        let squash_merge = exists("SQUASH_MSG")?;
        let cherry_pick = exists("CHERRY_PICK_HEAD")?;
        let revert = exists("REVERT_HEAD")?;
        let rebase = exists("rebase-merge")? | exists("rebase-apply")?;
        let sequencer = exists("sequencer")?;
        let sequencing = if rebase {
            Sequencing::Rebase
        } else if cherry_pick {
            Sequencing::CherryPick
        } else if revert {
            Sequencing::Revert
        } else if sequencer {
            Self::read_sequence(directory)?
        } else if merge {
            Sequencing::Merge
        } else if squash_merge {
            Sequencing::SquashMerge
        } else {
            Sequencing::None
        };
        let allows_resolution = !rebase
            && matches!(
                sequencing,
                Sequencing::Merge
                    | Sequencing::SquashMerge
                    | Sequencing::CherryPick
                    | Sequencing::Revert
            );
        Ok(Self {
            sequencing,
            allows_resolution,
        })
    }

    pub(super) fn read_sequence(directory: &Path) -> Result<Sequencing, String> {
        let todo = match std::fs::read_to_string(directory.join("sequencer/todo")) {
            Ok(todo) => todo,
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                return Ok(Sequencing::Sequencer)
            }
            Err(error) => return Err(format!("Could not read Git sequence: {error}")),
        };
        Ok(
            match todo
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty() && !line.starts_with('#'))
                .and_then(|line| line.split_whitespace().next())
            {
                Some("pick") => Sequencing::CherryPick,
                Some("revert") => Sequencing::Revert,
                _ => Sequencing::Sequencer,
            },
        )
    }
}

/// Shared preflight for cherry-pick, revert, and similar apply-commit operations.
pub(crate) fn preflight_apply_commit(
    git: &GitContext,
    root: &Path,
    expected_head: &str,
    expected_branch: &str,
    target: &str,
) -> Result<(), String> {
    if !is_object_id(target) {
        return Err("Select a valid commit before continuing.".into());
    }
    preflight_target(
        git,
        root,
        expected_head,
        expected_branch,
        target,
        PreflightOptions {
            allow_untracked: true,
            check_untracked_collisions: true,
            head_changed: "HEAD changed. Refresh the repository and retry.",
            branch_changed: "The current branch changed. Refresh the repository and retry.",
            local_changes: "Commit or stash local changes before continuing.",
        },
    )
}

fn read_merge_message(directory: &Path) -> Result<Option<String>, String> {
    let file = match std::fs::File::open(directory.join("MERGE_MSG")) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            match std::fs::File::open(directory.join("SQUASH_MSG")) {
                Ok(file) => file,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(error) => return Err(format!("Could not open the squash message: {error}")),
            }
        }
        Err(error) => return Err(format!("Could not open the merge message: {error}")),
    };
    let mut raw = Vec::new();
    file.take(OUTPUT_LIMIT as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|error| format!("Could not read the merge message: {error}"))?;
    if raw.len() > OUTPUT_LIMIT {
        return Ok(None);
    }
    let Ok(message) = String::from_utf8(raw) else {
        return Ok(None);
    };
    let message = message.trim_end_matches(['\r', '\n']).replace("\r\n", "\n");
    Ok(validate_message(&message).is_ok().then_some(message))
}

pub(crate) fn load_changes(git: &GitContext, path: &Path) -> Result<Vec<ChangeFile>, String> {
    load_path_changes(git, path, &[])
}

/// Status and the in-progress operation. Skips the branch, HEAD and merge message.
pub(crate) fn load_changes_and_sequencing(
    git: &GitContext,
    path: &Path,
) -> Result<(Vec<ChangeFile>, Sequencing), String> {
    let changes = load_changes(git, path)?;
    let sequencing = detect_sequencing(&operation_directory(git, path)?)?;
    Ok((changes, sequencing))
}

pub(crate) fn load_path_changes(
    git: &GitContext,
    root: &Path,
    paths: &[String],
) -> Result<Vec<ChangeFile>, String> {
    let mut args = status_args();
    if !paths.is_empty() {
        args.push("--");
        args.extend(paths.iter().map(String::as_str));
    }
    super::parse_status(&run(git, root, &args)?)
}

pub fn parse_status(bytes: &[u8]) -> Result<Vec<ChangeFile>, String> {
    if !bytes.is_empty() && bytes.last() != Some(&0) {
        return Err("Truncated Git status output".into());
    }
    let mut records = bytes.split(|b| *b == 0);
    let mut changes = Vec::new();
    while let Some(record) = records.next() {
        if record.is_empty() {
            continue;
        }
        if record.len() < 4 || record[2] != b' ' {
            return Err("Malformed Git status record".into());
        }
        let x = record[0];
        let y = record[1];
        let valid = |value| b" MADRCU?!T".contains(&value);
        if !valid(x) || !valid(y) {
            return Err("Unknown Git status code".into());
        }
        if x == b'!' && y == b'!' {
            continue;
        }
        let kind = if x == b'?' && y == b'?' {
            ChangeKind::Untracked
        } else if x == b'U' || y == b'U' || matches!([x, y], [b'A', b'A'] | [b'D', b'D']) {
            ChangeKind::Conflicted
        } else if x == b'R' || y == b'R' {
            ChangeKind::Renamed
        } else if x == b'D' || y == b'D' {
            ChangeKind::Deleted
        } else if x == b'A' || y == b'A' || x == b'C' {
            ChangeKind::Added
        } else {
            ChangeKind::Modified
        };
        let path = std::str::from_utf8(&record[3..])
            .map_err(|_| "Non-UTF-8 file names are not supported yet")?
            .to_owned();
        let original_path = if x == b'R' || y == b'R' || x == b'C' || y == b'C' {
            let source = records
                .next()
                .filter(|source| !source.is_empty())
                .ok_or("Missing source path in Git rename record")?;
            Some(
                std::str::from_utf8(source)
                    .map_err(|_| "Non-UTF-8 file names are not supported yet")?
                    .to_owned(),
            )
        } else {
            None
        };
        changes.push(ChangeFile {
            path,
            original_path,
            kind,
            conflict_status: match [x, y] {
                [b'D', b'D'] => Some("Both deleted"),
                [b'A', b'U'] => Some("Added by us"),
                [b'U', b'D'] => Some("Deleted by them"),
                [b'U', b'A'] => Some("Added by them"),
                [b'D', b'U'] => Some("Deleted by us"),
                [b'A', b'A'] => Some("Both added"),
                [b'U', b'U'] => Some("Both modified"),
                _ => None,
            },
            staged: kind != ChangeKind::Conflicted && x != b' ' && x != b'?',
            unstaged: y != b' ',
            diff: String::new(),
        });
        if changes.len() > FILE_LIMIT {
            return Err("Repository exceeds the 5,000 changed-file display limit".into());
        }
    }
    Ok(changes)
}
