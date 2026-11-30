use crate::{
    app::{RepositoryDialog, RepositoryJob, SannyGitApp},
    menu::MenuAction,
};

#[derive(Clone, Default)]
pub struct SubmoduleForm {
    pub action: Option<MenuAction>,
    pub path: Option<String>,
    pub pull: bool,
    pub step: usize,
    pub local: bool,
    pub source: String,
    pub destination: String,
    pub registered_url: String,
}

fn resolve_source(source: &str, local: bool) -> (String, bool) {
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return (String::new(), local);
    }
    if trimmed.contains("://") {
        return (trimmed.to_owned(), false);
    }
    if let Some((authority, _)) = trimmed.split_once(':') {
        if authority.len() > 1 && !authority.contains(['/', '\\']) {
            return (trimmed.to_owned(), false);
        }
    }
    let expanded = crate::repository::expand_path(trimmed);
    if expanded.is_absolute() {
        return (expanded.to_string_lossy().into_owned(), true);
    }
    (trimmed.to_owned(), local)
}

impl SannyGitApp {
    pub fn submodule_target(&self) -> Option<String> {
        if self.manager.dialog == Some(RepositoryDialog::Submodules) {
            self.manager.selected_submodule.clone()
        } else {
            self.selected_change_indices()
                .into_iter()
                .filter_map(|i| self.workspace.changes.get(i))
                .find(|change| {
                    self.manager
                        .submodules
                        .iter()
                        .any(|entry| entry.path == change.path)
                })
                .map(|change| change.path.clone())
        }
    }

    pub fn open_submodule_form(&mut self, action: MenuAction) {
        let path = self.submodule_target();
        self.manager.submodule_form = SubmoduleForm {
            action: Some(action),
            path,
            ..Default::default()
        };
        self.manager.dialog = Some(RepositoryDialog::Submodules);
        self.run_repository_job(RepositoryJob::ListSubmodules);
    }
}

pub(super) fn execute(
    git: &crate::git::GitContext,
    root: &std::path::Path,
    form: &SubmoduleForm,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
    use crate::submodules::{self, ManagementAction};
    match form.action.ok_or("Select a submodule operation.")? {
        MenuAction::SubmoduleAdd => {
            let (source, local) = resolve_source(&form.source, form.local);
            submodules::add_registered(
                git,
                root,
                &source,
                &form.destination,
                &form.registered_url,
                local,
                cancel,
            )
        }
        MenuAction::SubmoduleInitialize | MenuAction::SubmoduleSynchronize => {
            let paths = if let Some(path) = &form.path {
                vec![path.clone()]
            } else {
                submodules::list(git, root)?
                    .into_iter()
                    .map(|entry| entry.path)
                    .collect()
            };
            for path in paths {
                if form.action == Some(MenuAction::SubmoduleInitialize) {
                    submodules::manage(git, root, &path, ManagementAction::Activate, false)?;
                    submodules::init(git, root, Some(&path))?;
                } else {
                    submodules::manage(git, root, &path, ManagementAction::Synchronize, false)?;
                }
                if form.pull {
                    submodules::update(git, root, Some(&path), true, false, cancel)?;
                }
            }
            Ok(())
        }
        action => {
            let path = form.path.as_deref().ok_or("Select a submodule first")?;
            match action {
                MenuAction::SubmoduleReset => submodules::reset_gitlink(git, root, path),
                MenuAction::SubmoduleDeactivate => {
                    submodules::manage(git, root, path, ManagementAction::Deactivate, false)
                }
                MenuAction::SubmoduleDeinit => {
                    submodules::manage(git, root, path, ManagementAction::Deinit, false)
                }
                MenuAction::SubmoduleUnregister => {
                    submodules::manage(git, root, path, ManagementAction::Unregister, false)
                }
                _ => Err("Unsupported submodule operation.".into()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{git::GitContext, test_support::TempRepo};
    use std::sync::atomic::AtomicBool;

    #[test]
    fn local_add_records_url_and_deactivate_initialize_preserve_contents() {
        let upstream = TempRepo::new();
        upstream.write("file.txt", "content");
        upstream.git(&["add", "."]);
        upstream.git(&["commit", "-m", "initial"]);
        let parent = TempRepo::new();
        let git = GitContext::new(String::new());
        let cancel = AtomicBool::new(false);
        let form = SubmoduleForm {
            action: Some(MenuAction::SubmoduleAdd),
            local: true,
            source: upstream.0.to_string_lossy().into_owned(),
            destination: "libs/dep".into(),
            registered_url: "../portable.git".into(),
            ..Default::default()
        };
        execute(&git, &parent.0, &form, &cancel).unwrap();
        assert_eq!(
            parent
                .git(&["config", "-f", ".gitmodules", "submodule.libs/dep.url"])
                .trim(),
            "../portable.git"
        );
        let mut form = SubmoduleForm {
            action: Some(MenuAction::SubmoduleDeactivate),
            path: Some("libs/dep".into()),
            ..Default::default()
        };
        execute(&git, &parent.0, &form, &cancel).unwrap();
        assert_eq!(
            parent.git(&["config", "submodule.libs/dep.active"]).trim(),
            "false"
        );
        assert!(parent.0.join("libs/dep/file.txt").exists());
        form.action = Some(MenuAction::SubmoduleInitialize);
        execute(&git, &parent.0, &form, &cancel).unwrap();
        assert_eq!(
            parent.git(&["config", "submodule.libs/dep.active"]).trim(),
            "true"
        );
        form.action = Some(MenuAction::SubmoduleSynchronize);
        form.path = None;
        execute(&git, &parent.0, &form, &cancel).unwrap();
        assert!(parent.0.join("libs/dep/file.txt").exists());
        parent.git(&[
            "config",
            "-f",
            ".gitmodules",
            "submodule.libs/dep.url",
            &upstream.0.to_string_lossy(),
        ]);
        form.pull = true;
        execute(&git, &parent.0, &form, &cancel).unwrap();
        assert!(parent.0.join("libs/dep/file.txt").exists());
    }

    #[test]
    fn resolve_source_distinguishes_remote_urls_from_local_paths() {
        let local = TempRepo::new();
        let local_path = local.0.to_string_lossy().into_owned();
        assert_eq!(resolve_source(&local_path, false), (local_path, true));
        assert_eq!(
            resolve_source("https://github.com/sanny32/SannyGit.git", false),
            ("https://github.com/sanny32/SannyGit.git".into(), false)
        );
        assert_eq!(
            resolve_source("git@github.com:sanny32/SannyGit.git", false),
            ("git@github.com:sanny32/SannyGit.git".into(), false)
        );
    }
}
