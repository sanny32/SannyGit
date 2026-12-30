//! Notice index writes and window focus so status reloads without waiting out
//! the idle interval or requiring Refresh.
use super::{SannyGitApp, Update};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

pub(super) fn check_interval(focused: bool, software_renderer: bool) -> Duration {
    match (focused, software_renderer) {
        (true, false) => Duration::from_secs(2),
        (true, true) => Duration::from_secs(5),
        (false, false) => Duration::from_secs(10),
        (false, true) => Duration::from_secs(15),
    }
}

pub(super) fn update_fingerprint(update: &Update) -> Option<u64> {
    let snapshot = update.snapshot.as_ref().ok()?;
    let mut hasher = DefaultHasher::new();
    snapshot.branch.hash(&mut hasher);
    snapshot.head.hash(&mut hasher);
    std::mem::discriminant(&snapshot.sequencing).hash(&mut hasher);
    snapshot.merging.hash(&mut hasher);
    snapshot.merge_message.hash(&mut hasher);
    snapshot
        .bisect
        .as_ref()
        .map(|b| (&b.start, &b.current_short, b.has_bad, b.good_count))
        .hash(&mut hasher);
    snapshot
        .rebase_progress
        .as_ref()
        .map(|r| (&r.branch, &r.onto, r.step, r.total, &r.stopped_commit))
        .hash(&mut hasher);
    snapshot.changes.len().hash(&mut hasher);
    for change in &snapshot.changes {
        change.path.hash(&mut hasher);
        change.original_path.hash(&mut hasher);
        change.staged.hash(&mut hasher);
        change.unstaged.hash(&mut hasher);
        std::mem::discriminant(&change.kind).hash(&mut hasher);
    }
    update.ignored.len().hash(&mut hasher);
    for change in &update.ignored {
        change.path.hash(&mut hasher);
    }
    update.refs.hash(&mut hasher);
    if let Some(diff) = &update.diff {
        let (patch, _) = diff.result.as_ref().ok()?;
        diff.path.hash(&mut hasher);
        patch.hash(&mut hasher);
    }
    if let Some(index_files) = &update.index_files {
        let files = index_files.as_ref().ok()?;
        files.len().hash(&mut hasher);
        for (path, flags) in files {
            path.hash(&mut hasher);
            flags.assume_unchanged.hash(&mut hasher);
            flags.skip_worktree.hash(&mut hasher);
        }
    }
    Some(hasher.finish())
}

#[derive(Default)]
pub(super) struct IndexWatch {
    stamp: Option<IndexStamp>,
    last_probe: Option<Instant>,
    focused: Option<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct IndexStamp {
    modified: Option<SystemTime>,
    len: u64,
}

impl SannyGitApp {
    pub(super) fn note_external_repository_changes(&mut self, context: &eframe::egui::Context) {
        let watch = &mut self.workspace.working_tree.index_watch;
        let focused = context.input(|input| input.viewport().focused);
        let focus_gained = match focused {
            Some(focused) => {
                let gained = watch.focused == Some(false) && focused;
                watch.focused = Some(focused);
                gained
            }
            None => false,
        };
        // Pointer events can produce hundreds of frames per second.
        if focus_gained {
            self.workspace.working_tree.read_soon();
            return;
        }
        let now = Instant::now();
        if watch
            .last_probe
            .is_some_and(|last| now.duration_since(last) < Duration::from_millis(100))
        {
            return;
        }
        let Some(root) = self.current_repo_path() else {
            return;
        };
        let stamp = index_stamp(Path::new(root));
        let watch = &mut self.workspace.working_tree.index_watch;
        watch.last_probe = Some(now);
        if watch.stamp.replace(stamp).is_some_and(|old| old != stamp) {
            self.workspace.working_tree.read_soon();
        }
    }

    /// Our own `git status` rewrites the index. Sample it again after that read
    /// so the next frame does not treat the rewrite as an external change.
    pub(super) fn remember_index_stamp(&mut self) {
        let Some(root) = self.current_repo_path() else {
            return;
        };
        self.workspace.working_tree.index_watch.stamp = Some(index_stamp(Path::new(root)));
        self.workspace.working_tree.index_watch.last_probe = None;
    }
}

fn index_stamp(root: &Path) -> IndexStamp {
    match std::fs::metadata(index_path(root)) {
        Ok(meta) => IndexStamp {
            modified: meta.modified().ok(),
            len: meta.len(),
        },
        Err(_) => IndexStamp {
            modified: None,
            len: 0,
        },
    }
}

fn index_path(root: &Path) -> PathBuf {
    let dot_git = root.join(".git");
    if let Ok(text) = std::fs::read_to_string(&dot_git) {
        if let Some(spec) = text.trim().strip_prefix("gitdir:") {
            let spec = Path::new(spec.trim());
            let dir = if spec.is_absolute() {
                spec.to_path_buf()
            } else {
                root.join(spec)
            };
            return dir.join("index");
        }
    }
    dot_git.join("index")
}

#[cfg(test)]
mod tests {
    use super::index_path;

    #[test]
    fn index_path_follows_a_linked_gitdir_and_a_normal_git_directory() {
        let root = std::env::temp_dir().join(format!("sannygit-index-path-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".git")).unwrap();
        assert_eq!(index_path(&root), root.join(".git").join("index"));
        std::fs::remove_dir_all(root.join(".git")).unwrap();
        let git_dir = root.join("linked");
        std::fs::create_dir_all(&git_dir).unwrap();
        std::fs::write(root.join(".git"), "gitdir: linked\n").unwrap();
        assert_eq!(index_path(&root), git_dir.join("index"));
        std::fs::write(
            root.join(".git"),
            format!("gitdir: {}\n", git_dir.display()),
        )
        .unwrap();
        assert_eq!(index_path(&root), git_dir.join("index"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
