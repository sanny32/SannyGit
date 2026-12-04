use crate::{
    app::{ChangeFilter, SannyGitApp},
    menu::MenuAction,
    models::ChangeKind,
    theme::{semibold_family, Palette},
    ui::controls::{
        icons::{self, Icon},
        popup_menu,
        tooltips::TooltipResponse,
    },
};
use eframe::egui::{Align, Align2, Color32, FontId, Key, Layout, Rect, RichText, Sense, Ui, Vec2};

const FILTER_WIDTH: f32 = 366.0;
pub(super) const MERGE_BANNER_HEIGHT: f32 = 36.0;

pub(super) fn changes_header(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) {
    let tight = ui.available_width() < FILTER_WIDTH + 150.0;
    let filter_height = if tight { 50.0 } else { 30.0 };
    let mut view_action = None;
    crate::ui::header(ui, filter_height, palette, |ui| {
        if tight {
            ui.vertical(|ui| {
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    changes_title(ui, app.workspace.changes.len());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        view_action = changes_view_button(ui, app);
                    });
                });
                ui.horizontal(|ui| filters(ui, app, palette));
            });
        } else {
            changes_title(ui, app.workspace.changes.len());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                view_action = changes_view_button(ui, app);
                ui.add_space(4.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(FILTER_WIDTH, 22.0),
                    Layout::left_to_right(Align::Center),
                    |ui| filters(ui, app, palette),
                );
            });
        }
    });
    if let Some(action) = view_action {
        apply_view_action(app, action);
    }
}

const FILE_FILTER_BAR_HEIGHT: f32 = 36.0;
const FILE_FILTER_INPUT_HEIGHT: f32 = 24.0;

pub(super) fn file_filter_bar(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) {
    if !app.workspace.file_filter_open && app.workspace.file_filter.is_empty() {
        return;
    }
    let id = crate::app::file_selection::changes_filter_id();
    let bar_palette = Palette {
        panel_radius: 0,
        ..palette
    };
    let mut close = false;
    let mut changed = false;
    crate::ui::header(ui, FILE_FILTER_BAR_HEIGHT, bar_palette, |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.spacing_mut().interact_size.y = FILE_FILTER_INPUT_HEIGHT;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icons::button(ui, Icon::Close, "Clear and close file filter (Esc)").clicked() {
                close = true;
            }
            let width = ui.available_width().max(80.0);
            let response = ui.add(
                crate::ui::controls::singleline(&mut app.workspace.file_filter)
                    .id(id)
                    .min_size(Vec2::new(0.0, FILE_FILTER_INPUT_HEIGHT))
                    .hint_text(crate::i18n::tr_msg("Filter files…"))
                    .desired_width(width)
                    .margin(Vec2::new(6.0, 3.0)),
            );
            if response.changed() {
                changed = true;
            }
            if (response.has_focus() || response.lost_focus())
                && ui.input_mut(|input| {
                    input.consume_key(eframe::egui::Modifiers::NONE, Key::Escape)
                })
            {
                close = true;
                response.surrender_focus();
            }
        });
    });
    if close {
        app.workspace.file_filter.clear();
        app.workspace.file_filter_open = false;
        changed = true;
        ui.ctx().request_repaint();
    }
    if changed {
        app.sync_visible_change_selection();
    }
}

pub(super) fn merge_banner(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) {
    if app.workspace.merging {
        let banner_palette = Palette {
            header: palette.warning_background,
            panel_radius: 0,
            ..palette
        };
        crate::ui::header(ui, MERGE_BANNER_HEIGHT, banner_palette, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        app.abort_merge_allowed(),
                        eframe::egui::Button::new(crate::i18n::tr_msg("Abort")),
                    )
                    .help_text(crate::i18n::tr_msg(app.workspace.sequencing.abort_help()))
                    .disabled_help_text(crate::i18n::tr_msg(
                        "Wait for the current operation or refresh the working tree",
                    ))
                    .clicked()
                {
                    app.open_abort_merge();
                }
                if app.workspace.sequencing.supports_skip()
                    && ui
                        .add_enabled(
                            app.sequencer_skip_allowed(),
                            eframe::egui::Button::new(crate::i18n::tr_msg("Skip")),
                        )
                        .help_text(crate::i18n::tr_msg(
                            "Skip the current step after conflicts are resolved",
                        ))
                        .disabled_help_text(crate::i18n::tr_msg(
                            "Resolve conflicts and refresh the working tree",
                        ))
                        .clicked()
                {
                    app.skip_sequence();
                }
                if app.workspace.sequencing == crate::git::Sequencing::Rebase
                    && ui
                        .add_enabled(
                            app.sequencer_continue_allowed(),
                            eframe::egui::Button::new(crate::i18n::tr_msg("Step")),
                        )
                        .help_text(crate::i18n::tr_msg(
                            "Apply the next queued commit and pause",
                        ))
                        .disabled_help_text(crate::i18n::tr_msg(
                            "Resolve conflicts and refresh the working tree",
                        ))
                        .clicked()
                {
                    app.step_rebase();
                }
                if matches!(
                    app.workspace.sequencing,
                    crate::git::Sequencing::CherryPick
                        | crate::git::Sequencing::Revert
                        | crate::git::Sequencing::Rebase
                ) && ui
                    .add_enabled(
                        app.sequencer_continue_allowed(),
                        eframe::egui::Button::new(crate::i18n::tr_msg("Continue")),
                    )
                    .help_text(crate::i18n::tr_msg(
                        "Continue after all conflicts are resolved",
                    ))
                    .disabled_help_text(crate::i18n::tr_msg(
                        "Resolve conflicts and refresh the working tree",
                    ))
                    .clicked()
                {
                    app.continue_sequence();
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    icons::paint(ui, Icon::Warning, palette.warning, 16.0);
                    ui.add(
                        eframe::egui::Label::new(crate::i18n::tr_msg(
                            app.workspace.sequencing.banner(),
                        ))
                        .truncate(),
                    );
                });
            });
        });
    }
}

pub(super) fn changes_title(ui: &mut Ui, count: usize) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.label(RichText::new(crate::i18n::tr_msg("Files")).family(semibold_family()));
        ui.label(crate::i18n::tr_args(
            "(%{count} files)",
            &[("count", &count.to_string())],
        ));
    });
}

fn filters(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) {
    let width_scale = (ui.available_width() / FILTER_WIDTH).min(1.0);
    ui.spacing_mut().item_spacing.x = 0.0;
    let counts = filter_counts(&app.workspace.changes);
    for (filter, label, width) in [
        (ChangeFilter::All, "All", 34.0),
        (ChangeFilter::Modified, "Modified", 88.0),
        (ChangeFilter::Added, "Added", 72.0),
        (ChangeFilter::Deleted, "Deleted", 76.0),
        (ChangeFilter::Conflicted, "Conflicted", 96.0),
    ] {
        let count = counts[filter_index(filter)];
        let selected = app.workspace.change_filter == filter;
        let response = ui
            .allocate_ui_with_layout(
                Vec2::new(width * width_scale, 22.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    let rect = ui.available_rect_before_wrap();
                    ui.interact(
                        rect,
                        ui.make_persistent_id(("files.status_filter", filter_index(filter))),
                        Sense::click(),
                    )
                },
            )
            .inner;
        let rect = response.rect;
        let localized = crate::i18n::tr_msg(label);
        let info = localized.clone();
        response.widget_info(move || {
            eframe::egui::WidgetInfo::selected(
                eframe::egui::Role::Button,
                true,
                selected,
                info.clone(),
            )
        });
        ui.painter().rect_filled(
            rect,
            4.0,
            if selected {
                palette.accent
            } else if response.hovered() {
                palette.hover
            } else {
                palette.panel
            },
        );
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect,
                4.0,
                ui.visuals().selection.stroke,
                eframe::egui::StrokeKind::Inside,
            );
        }
        let text_color = if selected {
            palette.on_accent
        } else {
            palette.text
        };
        ui.painter().text(
            rect.left_center() + Vec2::new(6.0, 0.0),
            Align2::LEFT_CENTER,
            &localized,
            FontId::proportional(crate::theme::ui_font_size()),
            text_color,
        );
        if filter != ChangeFilter::All {
            let badge = Rect::from_center_size(
                rect.right_center() - Vec2::new(12.0, 0.0),
                Vec2::new(16.0, 17.0),
            );
            ui.painter().rect_filled(
                badge,
                3.0,
                if matches!(filter, ChangeFilter::Deleted | ChangeFilter::Conflicted) {
                    palette.removed_background
                } else {
                    palette.border
                },
            );
            ui.painter().text(
                badge.center(),
                Align2::CENTER_CENTER,
                count,
                FontId::proportional(crate::theme::ui_font_size()),
                palette.text,
            );
        }
        if response.clicked() {
            app.workspace.change_filter = filter;
            app.sync_visible_change_selection();
        }
    }
}

#[derive(Clone)]
enum ViewAction {
    Group,
    Scope(crate::preferences::ChangesScope),
    Ignored,
    IndexFiles(MenuAction),
}

fn changes_view_button(ui: &mut Ui, app: &SannyGitApp) -> Option<ViewAction> {
    popup_menu::button(ui, Icon::List, "Changes view", || view_menu(app))
}

fn view_menu(app: &SannyGitApp) -> Vec<popup_menu::Entry<ViewAction>> {
    use crate::preferences::ChangesScope;
    use popup_menu::Entry as E;
    let mark = |on| if on { "✓ " } else { "" };
    let scope = app.settings.preferences.changes_scope;
    let mut entries = vec![
        E::item(
            crate::i18n::tr_args(
                "%{mark}Group by Directory",
                &[(
                    "mark",
                    mark(app.settings.preferences.changes_group_directories),
                )],
            ),
            true,
            ViewAction::Group,
        ),
        E::Separator,
        E::item(
            crate::i18n::tr_args(
                "%{mark}Show All",
                &[("mark", mark(scope == ChangesScope::All))],
            ),
            true,
            ViewAction::Scope(ChangesScope::All),
        ),
        E::item(
            crate::i18n::tr_args(
                "%{mark}Only Staged",
                &[("mark", mark(scope == ChangesScope::Staged))],
            ),
            true,
            ViewAction::Scope(ChangesScope::Staged),
        ),
        E::item(
            crate::i18n::tr_args(
                "%{mark}Only Unstaged",
                &[("mark", mark(scope == ChangesScope::Unstaged))],
            ),
            true,
            ViewAction::Scope(ChangesScope::Unstaged),
        ),
        E::Separator,
        E::item(
            crate::i18n::tr_args(
                "%{mark}Show Ignored Files",
                &[("mark", mark(app.settings.preferences.show_ignored_files))],
            ),
            true,
            ViewAction::Ignored,
        ),
    ];
    let prefs = &app.settings.preferences;
    for (key, checked, action) in [
        (
            "view.show_unchanged",
            prefs.show_unchanged_files,
            MenuAction::ShowUnchangedFiles,
        ),
        (
            "view.show_assume_unchanged",
            prefs.show_assume_unchanged_files,
            MenuAction::ShowAssumeUnchangedFiles,
        ),
        (
            "view.show_skip_worktree",
            prefs.show_skip_worktree_files,
            MenuAction::ShowSkipWorktreeFiles,
        ),
    ] {
        entries.push(E::item(
            format!("{}{}", mark(checked), crate::i18n::tr_key(key)),
            app.menu_action_enabled(action),
            ViewAction::IndexFiles(action),
        ));
    }
    entries
}

fn apply_view_action(app: &mut SannyGitApp, action: ViewAction) {
    match action {
        ViewAction::Group => {
            app.settings.preferences.changes_group_directories =
                !app.settings.preferences.changes_group_directories;
        }
        ViewAction::Scope(scope) => {
            app.settings.preferences.changes_scope = scope;
            app.sync_visible_change_selection();
        }
        ViewAction::Ignored => {
            app.set_show_ignored_files(!app.settings.preferences.show_ignored_files)
        }
        ViewAction::IndexFiles(action) => app.toggle_index_file_visibility(action),
    }
}

fn filter_index(filter: ChangeFilter) -> usize {
    match filter {
        ChangeFilter::All => 0,
        ChangeFilter::Modified => 1,
        ChangeFilter::Added => 2,
        ChangeFilter::Deleted => 3,
        ChangeFilter::Conflicted => 4,
    }
}

fn filter_counts(changes: &[crate::models::ChangeFile]) -> [usize; 5] {
    let mut counts = [0; 5];
    for change in changes {
        counts[0] += 1;
        if let Some(index) = match change.kind {
            ChangeKind::Modified => Some(1),
            ChangeKind::Added => Some(2),
            ChangeKind::Deleted => Some(3),
            ChangeKind::Conflicted => Some(4),
            ChangeKind::Renamed | ChangeKind::Untracked | ChangeKind::Ignored => None,
        } {
            counts[index] += 1;
        }
    }
    counts
}

pub(super) fn status_color(kind: ChangeKind, palette: Palette) -> Color32 {
    match kind {
        ChangeKind::Added | ChangeKind::Untracked => palette.added_text,
        ChangeKind::Ignored => palette.muted,
        ChangeKind::Deleted | ChangeKind::Conflicted => palette.removed_text,
        ChangeKind::Modified | ChangeKind::Renamed => palette.modified,
    }
}
