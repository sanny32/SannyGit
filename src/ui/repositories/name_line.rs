use crate::{
    theme::{semibold_family, Palette},
    ui::controls::tooltips::TooltipResponse,
};
use eframe::egui::{Align, Label, Layout, RichText, TextStyle, Ui};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum StatusMarker {
    Merging,
    Cloning,
}

impl StatusMarker {
    fn text(self) -> &'static str {
        match self {
            Self::Merging => "<merging>",
            Self::Cloning => "<cloning>",
        }
    }

    fn tooltip(self) -> String {
        match self {
            Self::Merging => crate::i18n::tr_msg("Merge in progress"),
            Self::Cloning => crate::i18n::tr_msg("Cloning repository…"),
        }
    }
}

/// Paints a single-line repository name alongside its optional branch, favorite star,
/// and status marker (`<merging>` or `<cloning>`). The project name takes priority over
/// the branch label so long branch names never truncate the project name.
///
/// Returns `true` when the project name itself had to be elided to fit the row.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    ui: &mut Ui,
    label: &str,
    active: bool,
    branch: Option<&str>,
    favorite: bool,
    status_marker: Option<StatusMarker>,
    palette: Palette,
    line_height: f32,
) -> bool {
    let spacing = ui.spacing().item_spacing.x;
    let body_font = TextStyle::Body.resolve(ui.style());
    let mut name_font = body_font.clone();
    if active {
        name_font.family = semibold_family();
    }
    let full_name = ui
        .painter()
        .layout_no_wrap(label.to_owned(), name_font.clone(), palette.text)
        .size()
        .x;
    let branch_text = branch
        .filter(|branch| !branch.is_empty())
        .map(|branch| format!("({branch})"));
    let full_branch = branch_text
        .as_deref()
        .map(|text| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), body_font.clone(), palette.muted)
                .size()
                .x
        })
        .unwrap_or(0.0);
    let star = if favorite {
        ui.painter()
            .layout_no_wrap(crate::i18n::tr_msg("★"), body_font.clone(), palette.warning)
            .size()
            .x
    } else {
        0.0
    };
    let marker = status_marker.map(|kind| {
        (
            kind,
            ui.painter()
                .layout_no_wrap(kind.text().into(), name_font, palette.outgoing),
        )
    });
    let marker_width = marker.as_ref().map_or(0.0, |(_, galley)| galley.size().x);
    let mut meta_fixed = 0.0;
    if favorite {
        meta_fixed += star + spacing;
    }
    if marker.is_some() {
        meta_fixed += marker_width + spacing;
    }

    let mut name_elided = false;
    ui.allocate_ui_with_layout(
        eframe::egui::vec2(ui.available_width(), line_height),
        Layout::left_to_right(Align::Center),
        |ui| {
            let available = ui.available_width();
            let name_budget = (available - meta_fixed).max(0.0);
            let name_width = full_name.min(name_budget);
            name_elided = full_name > name_budget + 0.5;
            let branch_budget = if branch_text.is_some() {
                (available - name_width - meta_fixed - spacing).max(0.0)
            } else {
                0.0
            };
            let show_branch = branch_text.is_some() && branch_budget >= 12.0;
            let branch_width = if show_branch {
                branch_budget.min(full_branch)
            } else {
                0.0
            };

            let mut name_text = RichText::new(label).color(palette.text);
            if active {
                name_text = name_text.family(semibold_family());
            }
            ui.scope(|ui| {
                ui.set_max_width(name_width.max(0.0));
                ui.add(
                    Label::new(name_text)
                        .halign(Align::Min)
                        .truncate()
                        .show_tooltip_when_elided(false),
                );
            });
            if show_branch {
                if let Some(branch_text) = branch_text {
                    ui.scope(|ui| {
                        ui.set_max_width(branch_width.max(0.0));
                        ui.add(
                            Label::new(RichText::new(branch_text).color(palette.muted))
                                .truncate()
                                .show_tooltip_when_elided(true),
                        );
                    });
                }
            }
            if favorite {
                ui.label(RichText::new(crate::i18n::tr_msg("★")).color(palette.warning));
            }
            if let Some((kind, marker)) = marker {
                ui.add(Label::new(marker)).help_text(kind.tooltip());
            }
        },
    );
    name_elided
}
