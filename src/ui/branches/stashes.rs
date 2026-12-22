use crate::{
    models::RefKind,
    preferences::Preferences,
    stash::Entry,
    theme::Palette,
    ui::controls::{
        icons::{self, Icon},
        popup_menu, section_header, selectable_row_with_outset,
        tooltips::TooltipResponse,
        tree_step,
    },
};
use eframe::egui::{self, Color32, CornerRadius, RichText, Sense, Stroke, TextStyle, Ui, Vec2};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum StashRequest {
    OpenEntry { index: usize, focus_rename: bool },
    OpenSave,
    OpenManage,
    CopyMessage(String),
    CopyId(String),
}

pub(super) fn dispatch(
    ctx: &eframe::egui::Context,
    app: &mut crate::app::SannyGitApp,
    request: StashRequest,
) {
    match request {
        StashRequest::OpenEntry {
            index,
            focus_rename,
        } => {
            app.branches.selected_stash = Some(index);
            app.branches.selected_stashes_group = false;
            app.branches.selected_ref_group = None;
            app.branches.selected_branch.clear();
            app.open_stash_entry(index, focus_rename);
        }
        StashRequest::OpenSave => app.open_save_stash(),
        StashRequest::OpenManage => app.open_stashes(),
        StashRequest::CopyMessage(message) => ctx.copy_text(message),
        StashRequest::CopyId(oid) => ctx.copy_text(oid),
    }
}

pub(super) struct StashListCtx<'a> {
    pub(super) selected_stash: &'a mut Option<usize>,
    pub(super) selected_branch: &'a mut String,
    pub(super) selected_ref_group: &'a mut Option<RefKind>,
    pub(super) selected_stashes_group: &'a mut bool,
    pub(super) palette: Palette,
    pub(super) preferences: &'a Preferences,
    pub(super) stash_allowed: bool,
}

pub(super) fn group(
    ui: &mut Ui,
    stashes: &[Entry],
    ctx: &mut StashListCtx<'_>,
) -> Option<StashRequest> {
    if stashes.is_empty() {
        return None;
    }
    let title = "Stashes";
    let localized_title = crate::i18n::tr_msg(title);
    let mut request = None;
    let previous_visuals = ui.visuals().clone();
    let fill = if *ctx.selected_stashes_group {
        ctx.palette.selection
    } else {
        Color32::TRANSPARENT
    };
    ui.visuals_mut().collapsing_header_frame = true;
    let widgets = &mut ui.visuals_mut().widgets;
    for visuals in [
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
    ] {
        visuals.weak_bg_fill = fill;
        visuals.bg_stroke = Stroke::NONE;
        visuals.corner_radius = CornerRadius::same(0);
    }
    let body_visuals = previous_visuals.clone();
    let header = section_header(
        RichText::new(crate::i18n::tr_args(
            "%{title} (%{count})",
            &[
                ("title", &localized_title),
                ("count", &stashes.len().to_string()),
            ],
        ))
        .text_style(TextStyle::Body),
    )
    .id_salt(title)
    .default_open(false)
    .show_unindented(ui, |ui| {
        *ui.visuals_mut() = body_visuals;
        let indent = tree_step(ui);
        for (index, entry) in stashes.iter().enumerate() {
            if let Some(action) = stash_row(ui, index, entry, indent, ctx) {
                request = Some(action);
            }
        }
    });
    *ui.visuals_mut() = previous_visuals;
    if header.header_response.clicked() || header.header_response.secondary_clicked() {
        *ctx.selected_stashes_group = true;
        *ctx.selected_stash = None;
        *ctx.selected_ref_group = None;
        ctx.selected_branch.clear();
    }
    if let Some(header_request) = popup_menu::context(&header.header_response, ctx.palette, || {
        header_menu(ctx.stash_allowed)
    }) {
        request = Some(header_request);
    }
    request
}

fn stash_row(
    ui: &mut Ui,
    index: usize,
    entry: &Entry,
    indent: f32,
    ctx: &mut StashListCtx<'_>,
) -> Option<StashRequest> {
    // Avoid text layout for rows outside the viewport in large stash lists.
    let size = Vec2::new(ui.available_width(), 22.0);
    let rect = egui::Rect::from_min_size(ui.next_widget_position(), size);
    if !ui.is_rect_visible(rect) {
        ui.allocate_space(size);
        return None;
    }
    let mut request = None;
    ui.push_id(("stash", index, &entry.oid), |ui| {
        let selected = !*ctx.selected_stashes_group
            && ctx.selected_ref_group.is_none()
            && *ctx.selected_stash == Some(index);
        let label = row_label(entry, ctx.preferences);
        let response = selectable_row_with_outset(ui, selected, 22.0, 8.0, Sense::click(), |ui| {
            ui.add_space(ui.spacing().indent + indent);
            icons::paint(ui, Icon::Stash, ctx.palette.text, 14.0);
            let available = ui.available_width();
            ui.scope(|ui| {
                ui.set_max_width(available.max(0.0));
                ui.add(
                    egui::Label::new(
                        RichText::new(&label)
                            .text_style(TextStyle::Body)
                            .color(ctx.palette.text),
                    )
                    .truncate()
                    .show_tooltip_when_elided(false),
                );
            });
        })
        .help_text(row_tooltip(index, entry, ctx.preferences));
        if response.clicked() || response.secondary_clicked() {
            *ctx.selected_stash = Some(index);
            *ctx.selected_stashes_group = false;
            *ctx.selected_ref_group = None;
            ctx.selected_branch.clear();
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, selected, label.clone())
        });
        if response.double_clicked() && ctx.stash_allowed {
            request = Some(StashRequest::OpenEntry {
                index,
                focus_rename: false,
            });
        }
        if let Some(action) = popup_menu::context(&response, ctx.palette, || {
            stash_menu(index, entry, ctx.stash_allowed)
        }) {
            request = Some(action);
        }
    });
    request
}

pub(super) fn row_label(entry: &Entry, preferences: &Preferences) -> String {
    let date = preferences.commit_date(&entry.date);
    if date.is_empty() {
        entry.message.clone()
    } else {
        format!("{date}: {}", entry.message)
    }
}

pub(super) fn row_tooltip(index: usize, entry: &Entry, preferences: &Preferences) -> String {
    let date = preferences.commit_date(&entry.date);
    let date_line = if date.is_empty() {
        String::new()
    } else {
        format!("\n{date}")
    };
    let object = crate::i18n::tr_args("Object: %{object}", &[("object", &entry.oid)]);
    let action = crate::i18n::tr_msg("Double-click to manage stash");
    format!(
        "stash@{{{index}}}{date_line}\n{}\n{object}\n{action}",
        entry.message
    )
}

pub(super) fn header_menu(stash_allowed: bool) -> Vec<popup_menu::Entry<StashRequest>> {
    use popup_menu::Entry as E;
    let unavailable = "Refresh the repository and wait for the current operation";
    vec![
        E::item("Save Stash…", stash_allowed, StashRequest::OpenSave).help(unavailable),
        E::item("Saved Stashes…", stash_allowed, StashRequest::OpenManage).help(unavailable),
    ]
}

pub(super) fn stash_menu(
    index: usize,
    entry: &Entry,
    stash_allowed: bool,
) -> Vec<popup_menu::Entry<StashRequest>> {
    use popup_menu::Entry as E;
    let unavailable = "Refresh the repository and wait for the current operation";
    vec![
        E::item(
            "Apply Stash…",
            stash_allowed,
            StashRequest::OpenEntry {
                index,
                focus_rename: false,
            },
        )
        .help(unavailable),
        E::item(
            "Rename…",
            stash_allowed,
            StashRequest::OpenEntry {
                index,
                focus_rename: true,
            },
        )
        .help(unavailable),
        E::item(
            "Drop…",
            stash_allowed,
            StashRequest::OpenEntry {
                index,
                focus_rename: false,
            },
        )
        .help(unavailable),
        E::Separator,
        E::item(
            "Copy Message",
            true,
            StashRequest::CopyMessage(entry.message.clone()),
        ),
        E::item("Copy ID", true, StashRequest::CopyId(entry.oid.clone())),
    ]
}
