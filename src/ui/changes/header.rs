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
use eframe::egui::{Align, Align2, Color32, Key, Layout, Rect, RichText, Sense, Ui, Vec2};

const FILTER_MENU_GAP: f32 = 6.0;
const FILTER_LABEL_INSET: f32 = 6.0;
const FILTER_LABEL_GAP: f32 = 4.0;
const FILTER_BADGE_WIDTH: f32 = 16.0;
const FILTER_BADGE_INSET: f32 = 4.0;
pub(super) const MERGE_BANNER_HEIGHT: f32 = 36.0;

pub(super) fn changes_header(ui: &mut Ui, app: &mut SannyGitApp, palette: Palette) {
    let mut file_count = app.workspace.changes.len();
    if app.settings.preferences.show_submodule_files {
        file_count += app.workspace.submodule_changes.entries.len();
    }
    let font = eframe::egui::TextStyle::Body.resolve(ui.style());
    let filters = [
        (ChangeFilter::All, "All"),
        (ChangeFilter::Modified, "Modified"),
        (ChangeFilter::Added, "Added"),
        (ChangeFilter::Deleted, "Deleted"),
        (ChangeFilter::Conflicted, "Conflicted"),
    ]
    .map(|(filter, label)| {
        let label = crate::i18n::tr_msg(label);
        let label_width = ui.fonts_mut(|fonts| {
            fonts
                .layout_no_wrap(label.clone(), font.clone(), palette.text)
                .size()
                .x
        });
        let badge_width = if filter == ChangeFilter::All {
            0.0
        } else {
            FILTER_BADGE_WIDTH + FILTER_BADGE_INSET
        };
        let width =
            (label_width + FILTER_LABEL_INSET + FILTER_LABEL_GAP + badge_width).ceil() + 1.0;
        (filter, label, width)
    });
    let filters_width: f32 = filters.iter().map(|(_, _, width)| width).sum();
    let row_width = filters_width + FILTER_MENU_GAP + icons::BUTTON_SIZE;
    let tight = ui.available_width() < row_width + 150.0;
    let filter_height = if tight { 50.0 } else { 30.0 };
    let mut view_action = None;
    let header = crate::ui::header(ui, filter_height, palette, |ui| {
        let mut filter_row = |ui: &mut Ui, app: &mut SannyGitApp| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let filter_width = (ui.available_width() - FILTER_MENU_GAP - icons::BUTTON_SIZE)
                .clamp(0.0, filters_width);
            ui.allocate_ui_with_layout(
                Vec2::new(filter_width, 22.0),
                Layout::left_to_right(Align::Center),
                |ui| paint_filters(ui, app, palette, &filters, filter_width / filters_width),
            );
            ui.add_space(FILTER_MENU_GAP);
            view_action = changes_view_button(ui, app);
        };
        if tight {
            ui.vertical(|ui| {
                ui.add_space(3.0);
                let title = changes_title(ui, file_count);
                ui.horizontal(|ui| filter_row(ui, app));
                title
            })
            .inner
        } else {
            let title = changes_title(ui, file_count);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(row_width, icons::BUTTON_SIZE),
                    Layout::left_to_right(Align::Center),
                    |ui| filter_row(ui, app),
                );
            });
            title
        }
    });
    if app.settings.interface_style != crate::theme::InterfaceStyle::Modern {
        crate::ui::panel_focus_underline(ui, header.response.rect, header.inner, palette);
    }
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
                    let (banner_text, banner_tooltip) =
                        if app.workspace.sequencing == crate::git::Sequencing::Rebase {
                            if let Some(progress) = &app.rebase_progress {
                                (progress.banner_label(), Some(progress.tooltip()))
                            } else {
                                (crate::i18n::tr_msg(app.workspace.sequencing.banner()), None)
                            }
                        } else {
                            (crate::i18n::tr_msg(app.workspace.sequencing.banner()), None)
                        };
                    let label = ui.add(eframe::egui::Label::new(banner_text).truncate());
                    if let Some(tip) = banner_tooltip.filter(|tip| !tip.is_empty()) {
                        label.help_text(tip);
                    }
                });
            });
        });
    } else if app.workspace.bisect.is_some() {
        crate::ui::bisect::banner(ui, app, palette, MERGE_BANNER_HEIGHT);
    }
}

pub(super) fn changes_title(ui: &mut Ui, count: usize) -> Rect {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let title = ui
            .label(RichText::new(crate::i18n::tr_msg("Files")).family(semibold_family()))
            .rect;
        ui.label(crate::i18n::tr_args(
            "(%{count} files)",
            &[("count", &count.to_string())],
        ));
        title
    })
    .inner
}

fn paint_filters(
    ui: &mut Ui,
    app: &mut SannyGitApp,
    palette: Palette,
    filters: &[(ChangeFilter, String, f32)],
    width_scale: f32,
) {
    ui.spacing_mut().item_spacing.x = 0.0;
    let counts = filter_counts(&app.workspace.changes);
    for &(filter, ref label, width) in filters {
        let count = counts[filter_index(filter)];
        let selected = app.workspace.change_filter == filter;
        let (_, rect) = ui.allocate_space(Vec2::new(width * width_scale, 22.0));
        let response = ui.interact(
            rect,
            ui.make_persistent_id(("files.status_filter", filter_index(filter))),
            Sense::click(),
        );
        let info = label.clone();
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
                ui.visuals().widgets.hovered.bg_stroke,
                eframe::egui::StrokeKind::Inside,
            );
        }
        let text_color = if selected {
            palette.on_accent
        } else {
            palette.text
        };
        let badge = (filter != ChangeFilter::All).then(|| {
            Rect::from_center_size(
                rect.right_center() - Vec2::new(FILTER_BADGE_INSET + FILTER_BADGE_WIDTH / 2.0, 0.0),
                Vec2::new(FILTER_BADGE_WIDTH, 17.0),
            )
        });
        let font = eframe::egui::TextStyle::Body.resolve(ui.style());
        let label_start = rect.left_center() + Vec2::new(FILTER_LABEL_INSET, 0.0);
        let label_end = badge.map_or(rect.right(), |badge| badge.left()) - FILTER_LABEL_GAP;
        let mut job = eframe::egui::text::LayoutJob::simple(
            label.clone(),
            font.clone(),
            text_color,
            (label_end - label_start.x).max(0.0),
        );
        job.wrap.max_rows = 1;
        let galley = ui.painter().layout_job(job);
        if galley.elided {
            response.clone().help_text(&galley.job.text);
        }
        let label_rect = Align2::LEFT_CENTER.anchor_size(label_start, galley.size());
        ui.painter().galley(label_rect.min, galley, text_color);
        if let Some(badge) = badge {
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
                font,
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
    let scope = app.settings.preferences.changes_scope;
    let mut entries = vec![
        E::item("Group by Directory", true, ViewAction::Group)
            .checked(app.settings.preferences.changes_group_directories),
        E::Separator,
        E::item("Show All", true, ViewAction::Scope(ChangesScope::All))
            .checked(scope == ChangesScope::All),
        E::item("Only Staged", true, ViewAction::Scope(ChangesScope::Staged))
            .checked(scope == ChangesScope::Staged),
        E::item(
            "Only Unstaged",
            true,
            ViewAction::Scope(ChangesScope::Unstaged),
        )
        .checked(scope == ChangesScope::Unstaged),
        E::Separator,
        E::item("Show Ignored Files", true, ViewAction::Ignored)
            .checked(app.settings.preferences.show_ignored_files),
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
        entries.push(
            E::item(
                crate::i18n::tr_key(key),
                app.menu_action_enabled(action),
                ViewAction::IndexFiles(action),
            )
            .checked(checked),
        );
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

pub(super) fn status_badge(ui: &mut Ui, kind: ChangeKind, palette: Palette) {
    let fill = match kind {
        ChangeKind::Modified | ChangeKind::Renamed => palette.modified_background,
        ChangeKind::Added | ChangeKind::Untracked => palette.status_added,
        ChangeKind::Ignored => palette.border,
        ChangeKind::Deleted | ChangeKind::Conflicted => palette.status_removed,
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(19.0, 18.0), Sense::hover());
    ui.painter().rect_filled(rect, 4.0, fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        kind.code(),
        eframe::egui::TextStyle::Heading.resolve(ui.style()),
        status_color(kind, palette),
    );
    response.help_text(kind.label());
}

#[cfg(test)]
mod tests;
