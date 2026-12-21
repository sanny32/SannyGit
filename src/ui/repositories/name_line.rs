use crate::{
    theme::{semibold_family, Palette},
    ui::controls::tooltips::TooltipResponse,
};
use eframe::egui::{text::LayoutJob, Align, Galley, Label, Layout, RichText, TextStyle, Ui};
use std::sync::Arc;

/// Planned layout for a repository row's name, branch, favorite star, and merge marker.
///
/// The full project name always stays visible: it takes priority over the branch label
/// on a single line and wraps onto multiple lines instead of truncating when the row is
/// narrower than the name itself.
pub(super) struct NameLineLayout {
    name_galley: Arc<Galley>,
    branch_text: Option<String>,
    branch_width: f32,
    favorite: bool,
    marker: Option<Arc<Galley>>,
    meta_on_second_line: bool,
    line_height: f32,
    total_height: f32,
}

impl NameLineLayout {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn plan(
        ui: &Ui,
        label: &str,
        active: bool,
        branch: Option<&str>,
        favorite: bool,
        merging: bool,
        palette: Palette,
        available_width: f32,
        line_gap: f32,
    ) -> Self {
        let spacing = ui.spacing().item_spacing.x;
        let body_font = TextStyle::Body.resolve(ui.style());
        let line_height = ui.text_style_height(&TextStyle::Body);
        let mut name_font = body_font.clone();
        if active {
            name_font.family = semibold_family();
        }
        let full_name =
            ui.painter()
                .layout_no_wrap(label.to_owned(), name_font.clone(), palette.text);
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
        let marker = merging.then(|| {
            ui.painter()
                .layout_no_wrap("<merging>".into(), body_font, palette.outgoing)
        });
        let marker_width = marker.as_ref().map_or(0.0, |galley| galley.size().x);
        let mut meta_fixed = 0.0;
        if favorite {
            meta_fixed += star + spacing;
        }
        if marker.is_some() {
            meta_fixed += marker_width + spacing;
        }

        let single_line_budget = (available_width - meta_fixed).max(0.0);
        if full_name.size().x <= single_line_budget {
            let branch_budget = if branch_text.is_some() {
                (available_width - full_name.size().x - meta_fixed - spacing).max(0.0)
            } else {
                0.0
            };
            let branch_width = if branch_budget >= 12.0 {
                branch_budget.min(full_branch)
            } else {
                0.0
            };
            let total_height = line_height.max(full_name.size().y);
            return Self {
                name_galley: full_name,
                branch_text,
                branch_width,
                favorite,
                marker,
                meta_on_second_line: false,
                line_height,
                total_height,
            };
        }

        let job = LayoutJob::simple(
            label.to_owned(),
            name_font,
            palette.text,
            available_width.max(20.0),
        );
        let name_galley = ui.painter().layout_job(job);
        let name_height = name_galley.size().y.max(line_height);
        let has_meta = branch_text.is_some() || favorite || marker.is_some();
        if !has_meta {
            return Self {
                name_galley,
                branch_text: None,
                branch_width: 0.0,
                favorite: false,
                marker: None,
                meta_on_second_line: false,
                line_height,
                total_height: name_height,
            };
        }

        let mut second_fixed = star + marker_width;
        if favorite && marker.is_some() {
            second_fixed += spacing;
        }
        let branch_gap = if favorite || marker.is_some() {
            spacing
        } else {
            0.0
        };
        let branch_budget = if branch_text.is_some() {
            (available_width - second_fixed - branch_gap).max(0.0)
        } else {
            0.0
        };
        let branch_width = if branch_budget >= 12.0 {
            branch_budget.min(full_branch)
        } else {
            0.0
        };
        let show_meta_line = branch_width > 0.0 || favorite || marker.is_some();
        let total_height = if show_meta_line {
            name_height + line_gap + line_height
        } else {
            name_height
        };
        Self {
            name_galley,
            branch_text,
            branch_width,
            favorite,
            marker,
            meta_on_second_line: show_meta_line,
            line_height,
            total_height,
        }
    }

    pub(super) fn is_multiline(&self) -> bool {
        self.meta_on_second_line || self.name_galley.rows.len() > 1
    }

    pub(super) fn total_height(&self) -> f32 {
        self.total_height
    }

    pub(super) fn show(self, ui: &mut Ui, palette: Palette, single_line_height: f32) {
        if !self.is_multiline() {
            ui.allocate_ui_with_layout(
                eframe::egui::vec2(ui.available_width(), single_line_height),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.add(Label::new(self.name_galley));
                    paint_meta(
                        ui,
                        self.branch_text,
                        self.branch_width,
                        self.favorite,
                        self.marker,
                        palette,
                    );
                },
            );
            return;
        }
        ui.add(Label::new(self.name_galley));
        if self.meta_on_second_line {
            ui.allocate_ui_with_layout(
                eframe::egui::vec2(ui.available_width(), self.line_height),
                Layout::left_to_right(Align::Center),
                |ui| {
                    paint_meta(
                        ui,
                        self.branch_text,
                        self.branch_width,
                        self.favorite,
                        self.marker,
                        palette,
                    );
                },
            );
        }
    }
}

fn paint_meta(
    ui: &mut Ui,
    branch_text: Option<String>,
    branch_width: f32,
    favorite: bool,
    marker: Option<Arc<Galley>>,
    palette: Palette,
) {
    if branch_width > 0.0 {
        if let Some(branch_text) = branch_text {
            ui.scope(|ui| {
                ui.set_max_width(branch_width);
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
    if let Some(marker) = marker {
        ui.add(Label::new(marker))
            .help_text(crate::i18n::tr_msg("Merge in progress"));
    }
}
