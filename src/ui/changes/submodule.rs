use crate::{
    app::{RepositoryJob, SannyGitApp},
    preferences::ChangesScope,
    theme::Palette,
    ui::controls::{
        icons::{self, Icon},
        tooltips::TooltipResponse,
        TABLE_CELL_PADDING,
    },
};
use eframe::egui::{Checkbox, Direction, Label, Layout, Response, RichText, Vec2};
use egui_extras::TableRow;

pub(super) fn show(
    mut row: TableRow<'_, '_>,
    app: &SannyGitApp,
    index: usize,
    scope: ChangesScope,
    palette: Palette,
) -> (Response, Option<bool>, bool) {
    let view = &app.workspace.submodule_changes;
    let entry = &view.entries[index];
    let source = entry
        .change
        .original_path
        .as_deref()
        .filter(|_| app.settings.preferences.show_rename_source)
        .map(|source| format!("{}/{source}", entry.key.module));
    let tooltip = match &source {
        Some(source) => format!("{source} → {}", entry.display_path),
        None => entry.display_path.clone(),
    };
    let label = super::label::grouped_file_label(
        &entry.display_path,
        source.as_deref(),
        source.is_some(),
        app.settings.preferences.changes_group_directories,
    );
    let kind = entry.change.kind;
    row.set_selected(app.submodule_row_selected(entry, scope));
    let mut stage = match scope {
        ChangesScope::All => entry.change.staged,
        ChangesScope::Staged => true,
        ChangesScope::Unstaged => false,
    };
    let allowed = app.submodule_staging_allowed(index, !stage);
    let hint = (kind == crate::models::ChangeKind::Conflicted)
        .then_some("Resolve this conflict in the submodule first");
    let mut toggle = None;
    let mut checkbox_clicked = false;
    row.col(|ui| {
        let size = Vec2::new(ui.available_width(), ui.available_height());
        let mut response = ui
            .allocate_ui_with_layout(
                size,
                Layout::centered_and_justified(Direction::LeftToRight),
                |ui| ui.add_enabled(allowed, Checkbox::without_text(&mut stage)),
            )
            .inner;
        if let Some(hint) = hint {
            let tooltip = crate::i18n::tr_msg(hint);
            response = response.help_text(&tooltip).disabled_help_text(&tooltip);
        }
        if response.changed() {
            toggle = Some(stage);
        }
        checkbox_clicked = response.clicked() || response.changed();
    });
    row.col(|ui| {
        ui.add_space(TABLE_CELL_PADDING);
        let color = super::header::status_color(kind, palette);
        icons::paint(ui, Icon::for_file(&entry.key.path), color, 16.0);
        ui.add_space(4.0);
        ui.add(
            Label::new(RichText::new(label).color(palette.text))
                .truncate()
                .show_tooltip_when_elided(false),
        )
        .help_text(tooltip);
    });
    row.col(|ui| {
        ui.add_space(TABLE_CELL_PADDING);
        super::header::status_badge(ui, kind, palette);
    });
    (row.response(), toggle, checkbox_clicked)
}

pub(super) fn apply_menu_action(
    app: &mut SannyGitApp,
    ctx: &eframe::egui::Context,
    index: usize,
    scope: ChangesScope,
    action: super::menu::FileAction,
) {
    use super::menu::FileAction;
    match action {
        FileAction::Stage => app.stage_submodule_file(index, true),
        FileAction::Unstage => app.stage_submodule_file(index, false),
        FileAction::SelectDirectory | FileAction::SelectRepository => {
            app.select_submodule_group(index, scope, action == FileAction::SelectDirectory, ctx);
        }
        FileAction::ShowChanges => app.select_submodule_file(index, scope, ctx),
        FileAction::Copy(text) => ctx.copy_text(text),
        FileAction::Open(path) => app.run_repository_job(RepositoryJob::OpenFile(path)),
        FileAction::Reveal(path) => app.run_repository_job(RepositoryJob::RevealFile(path)),
        action => app.open_submodule_file_action(index, action),
    }
}
