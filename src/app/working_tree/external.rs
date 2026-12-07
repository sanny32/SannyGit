//! Notice index writes and window focus so status reloads without waiting out
//! the idle interval or requiring Refresh.
use super::SannyGitApp;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Default)]
pub(super) struct IndexWatch {
    stamp: Option<IndexStamp>,
    focused: Option<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct IndexStamp {
    modified: Option<SystemTime>,
    len: u64,
}

impl SannyGitApp {
    pub(super) fn note_external_repository_changes(&mut self, context: &eframe::egui::Context) {
        let Some(root) = self.current_repo_path().map(PathBuf::from) else {
            return;
        };
        let watch = &mut self.workspace.working_tree.index_watch;
        let stamp = index_stamp(&root);
        let index_changed = watch.stamp.is_some() && watch.stamp != Some(stamp);
        watch.stamp = Some(stamp);
        let focused = context.input(|input| input.viewport().focused);
        let focus_gained = match focused {
            Some(focused) => {
                let gained = watch.focused == Some(false) && focused;
                watch.focused = Some(focused);
                gained
            }
            None => false,
        };
        if index_changed || focus_gained {
            self.workspace.working_tree.read_soon();
        }
    }

    /// Our own `git status` rewrites the index. Sample it again after that read
    /// so the next frame does not treat the rewrite as an external change.
    pub(super) fn remember_index_stamp(&mut self) {
        let Some(root) = self.current_repo_path().map(PathBuf::from) else {
            return;
        };
        self.workspace.working_tree.index_watch.stamp = Some(index_stamp(&root));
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
