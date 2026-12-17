use std::path::PathBuf;

use super::{copy_to_clipboard, SannyGitApp};

impl SannyGitApp {
    pub fn copy_commit_message(&mut self, ctx: &eframe::egui::Context, hash: String) {
        if let Some(message) = self
            .workspace
            .history
            .commits
            .iter()
            .chain(
                self.workspace
                    .tag_log
                    .iter()
                    .flat_map(|view| view.commits.iter()),
            )
            .find(|commit| commit.hash == hash)
            .map(|commit| commit.message.clone())
        {
            copy_to_clipboard(ctx, message);
            return;
        }
        if !crate::branches::is_commit_id(&hash) {
            return;
        }
        let Some(repository) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        else {
            return;
        };
        let root = PathBuf::from(&repository.path);
        match self.spawn_reader(Some(ctx.clone()), move |git| {
            crate::branches::read_commit_message(git, &root, &hash)
        }) {
            Ok(reader) => self.branches.commit_message_reader = Some(reader),
            Err(error) => {
                self.branches.commit_message_reader = None;
                self.workspace.error = Some(error);
            }
        }
    }

    pub fn copy_tag_message(&mut self, ctx: &eframe::egui::Context, oid: String) {
        let Some(repository) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        else {
            return;
        };
        let root = PathBuf::from(&repository.path);
        match self.spawn_reader(Some(ctx.clone()), move |git| {
            crate::branches::read_tag_message(git, &root, &oid)
        }) {
            Ok(reader) => self.branches.tag_message_reader = Some(reader),
            Err(error) => {
                self.branches.tag_message_reader = None;
                self.workspace.error = Some(error);
            }
        }
    }

    pub(super) fn poll_tag_message(&mut self, ctx: &eframe::egui::Context) {
        if let Some(result) = Self::poll_reader(&mut self.branches.tag_message_reader) {
            self.finish_copied_text(ctx, result);
        }
        if let Some(result) = Self::poll_reader(&mut self.branches.commit_message_reader) {
            self.finish_copied_text(ctx, result);
        }
    }

    fn finish_copied_text(
        &mut self,
        ctx: &eframe::egui::Context,
        result: Result<Result<String, String>, String>,
    ) {
        match result {
            Ok(Ok(message)) => copy_to_clipboard(ctx, message),
            Ok(Err(error)) | Err(error) => self.workspace.error = Some(error),
        }
    }

    pub fn tag_patch_pending(&self) -> bool {
        self.branches.tag_patch_reader.is_some()
    }

    pub fn format_tag_patch(
        &mut self,
        ctx: &eframe::egui::Context,
        oid: String,
        directory: PathBuf,
    ) {
        if self.tag_patch_pending() {
            return;
        }
        let Some(repository) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        else {
            return;
        };
        let root = PathBuf::from(&repository.path);
        match self.spawn_reader(Some(ctx.clone()), move |git| {
            crate::branches::format_tag_patch(git, &root, &oid, &directory)
        }) {
            Ok(reader) => {
                self.branches.tag_patch_reader = Some(reader);
            }
            Err(error) => self.workspace.error = Some(error),
        }
    }

    pub(super) fn poll_tag_patch(&mut self) {
        match Self::poll_reader(&mut self.branches.tag_patch_reader) {
            Some(Ok(Ok(path))) => {
                self.workspace.status = crate::i18n::tr_args(
                    "Patch exported to %{path}",
                    &[("path", &path.display().to_string())],
                );
            }
            Some(Ok(Err(error)) | Err(error)) => {
                self.workspace.status = "Patch export failed".into();
                self.workspace.error = Some(error);
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests;
