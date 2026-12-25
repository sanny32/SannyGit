use super::{badges, markdown, BoardAction, ROW_HEIGHT};
use crate::{
    app::{review_board::ReviewBoardWindow, SannyGitApp},
    i18n,
    review::PullRequest,
    theme::Palette,
    ui::controls::{self, tooltips::TooltipResponse},
};
use eframe::egui::{
    self, Align, Frame, Label, Layout, Margin, Panel, RichText, ScrollArea, Sense, Stroke,
    TextStyle, Ui,
};

const COL_NUMBER_WIDTH: f32 = 58.0;
const COL_STATUS_WIDTH: f32 = 88.0;
const COL_AUTHOR_WIDTH: f32 = 116.0;
const COL_UPDATED_WIDTH: f32 = 86.0;
const COL_SPACING: f32 = 8.0;
const FILTER_BAR_HEIGHT: f32 = 34.0;
const HEADER_ROW_HEIGHT: f32 = 24.0;
const DEFAULT_LIST_HEIGHT: f32 = 220.0;
const MIN_LIST_HEIGHT: f32 = 120.0;

struct ColumnLayout {
    number: f32,
    status: f32,
    author: f32,
    branches: f32,
    title: f32,
    updated: f32,
}

impl ColumnLayout {
    fn compute(available_width: f32) -> Self {
        let fixed = COL_NUMBER_WIDTH
            + COL_STATUS_WIDTH
            + COL_AUTHOR_WIDTH
            + COL_UPDATED_WIDTH
            + COL_SPACING * 5.0;
        let remaining = (available_width - fixed).max(160.0);
        let branches = (remaining * 0.34).clamp(160.0, 280.0);
        let title = (remaining - branches).max(80.0);
        Self {
            number: COL_NUMBER_WIDTH,
            status: COL_STATUS_WIDTH,
            author: COL_AUTHOR_WIDTH,
            branches,
            title,
            updated: COL_UPDATED_WIDTH,
        }
    }

    fn rects(&self, inner: egui::Rect) -> [egui::Rect; 6] {
        let widths = [
            self.number,
            self.status,
            self.author,
            self.branches,
            self.title,
            self.updated,
        ];
        let mut x = inner.left();
        let mut out = [egui::Rect::NOTHING; 6];
        for (i, w) in widths.into_iter().enumerate() {
            let right = if i == 5 {
                inner.right()
            } else {
                (x + w).min(inner.right())
            };
            out[i] = egui::Rect::from_min_max(
                egui::pos2(x, inner.top()),
                egui::pos2(right.max(x), inner.bottom()),
            );
            x += w + COL_SPACING;
        }
        out
    }
}

pub(super) fn filtered_indices(board: &ReviewBoardWindow) -> Vec<usize> {
    let query = board.filter_query.trim().to_ascii_lowercase();
    if query.is_empty() {
        return (0..board.pulls.len()).collect();
    }
    board
        .pulls
        .iter()
        .enumerate()
        .filter(|(_, pr)| matches_filter(pr, &query))
        .map(|(idx, _)| idx)
        .collect()
}

fn matches_filter(pr: &PullRequest, query: &str) -> bool {
    let num = format!("#{}", pr.number);
    num.contains(query)
        || pr.title.to_ascii_lowercase().contains(query)
        || pr.author.to_ascii_lowercase().contains(query)
        || pr.head_branch.to_ascii_lowercase().contains(query)
        || pr.base_branch.to_ascii_lowercase().contains(query)
}

pub(super) fn pr_list(
    ui: &mut Ui,
    app: &mut SannyGitApp,
    palette: Palette,
    action: &mut BoardAction,
) {
    let max_height = (ui.available_height() - 180.0).max(240.0);
    let default_height = app
        .settings
        .preferences
        .review_board_list_height
        .map(f32::from)
        .unwrap_or(DEFAULT_LIST_HEIGHT)
        .clamp(MIN_LIST_HEIGHT, max_height);
    let resp = Panel::top("review_board.list")
        .resizable(true)
        .default_size(default_height)
        .size_range(MIN_LIST_HEIGHT..=max_height)
        .frame(Frame::new().fill(palette.panel).inner_margin(Margin::ZERO))
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            let Some(board) = app.dialogs.review_board.as_mut() else {
                return;
            };
            let visible = filtered_indices(board);
            filter_bar(ui, board, palette);

            if board.loading_list() && board.pulls.is_empty() {
                let avail = ui.available_rect_before_wrap();
                let text = i18n::tr_key("review.loading_prs");
                let font = TextStyle::Body.resolve(ui.style());
                let galley = ui
                    .painter()
                    .layout_no_wrap(text.clone(), font, palette.muted);
                let spinner_size = 15.0;
                let gap = 8.0;
                let total_w = spinner_size + gap + galley.size().x;
                let row_h = galley.size().y.max(spinner_size);
                let centered =
                    egui::Rect::from_center_size(avail.center(), egui::vec2(total_w, row_h));
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(centered)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                child.spacing_mut().item_spacing.x = gap;
                child.add(
                    crate::ui::controls::spinner::Spinner::new()
                        .size(spinner_size)
                        .color(palette.accent),
                );
                child.label(RichText::new(text).color(palette.muted));
                paint_bottom_border(ui, palette);
                return;
            }
            if let Some(target) = &board.target {
                if !target.supports_integrated_api() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(((ui.available_height() - 56.0) / 2.0).max(8.0));
                        ui.label(
                            RichText::new(i18n::tr_key("review.api_browser_only"))
                                .color(palette.muted),
                        );
                        ui.add_space(6.0);
                        if ui.button(i18n::tr_key("review.open_browser")).clicked() {
                            *action = BoardAction::OpenUrl(target.web_url());
                        }
                    });
                    paint_bottom_border(ui, palette);
                    return;
                }
            }
            if board.pulls.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(RichText::new(i18n::tr_key("review.no_prs")).color(palette.muted));
                });
                paint_bottom_border(ui, palette);
                return;
            }

            let inner_width = (ui.available_width() - 16.0).max(160.0);
            let cols = ColumnLayout::compute(inner_width);
            table_header_row(ui, &cols, palette);

            if visible.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new(i18n::tr_key("review.no_matching_prs")).color(palette.muted),
                    );
                });
                paint_bottom_border(ui, palette);
                return;
            }

            let mono = TextStyle::Monospace.resolve(ui.style());
            ScrollArea::vertical()
                .id_salt("review_board.prs.scroll")
                .auto_shrink([false, false])
                .show_rows(ui, ROW_HEIGHT, visible.len(), |ui, range| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (row_pos, &pr_idx) in visible[range.clone()].iter().enumerate() {
                        let visual_idx = range.start + row_pos;
                        pr_list_row(ui, board, pr_idx, visual_idx, &cols, &mono, palette, action);
                    }
                });
            paint_bottom_border(ui, palette);
        });
    let actual_height = resp.response.rect.height();
    if actual_height.is_finite() && actual_height >= MIN_LIST_HEIGHT {
        let rounded = actual_height.round().clamp(0.0, f32::from(u16::MAX)) as u16;
        if app.settings.preferences.review_board_list_height != Some(rounded) {
            app.settings.preferences.review_board_list_height = Some(rounded);
        }
    }
}

fn filter_bar(ui: &mut Ui, board: &mut ReviewBoardWindow, palette: Palette) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), FILTER_BAR_HEIGHT),
        Sense::hover(),
    );
    ui.painter().rect_filled(rect, 0.0, palette.header);
    let inner = rect.shrink2(egui::vec2(10.0, 0.0));
    let mut bar = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::left_to_right(Align::Center)),
    );
    bar.spacing_mut().item_spacing.x = 6.0;

    bar.label(
        RichText::new(i18n::tr_key("review.board_title"))
            .small()
            .strong()
            .color(palette.muted),
    );

    bar.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if !board.filter_query.is_empty()
            && ui
                .add(egui::Button::new(RichText::new("×").color(palette.muted)).frame(false))
                .clicked()
        {
            board.filter_query.clear();
        }
        let search_width = ui.available_width().clamp(140.0, 280.0);
        ui.add(
            controls::singleline(&mut board.filter_query)
                .id_salt("review_board.filter_input")
                .desired_width(search_width)
                .hint_text(i18n::tr_key("review.search_placeholder")),
        );
    });

    ui.painter().hline(
        rect.left()..=rect.right(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, palette.border),
    );
}

fn table_header_row(ui: &mut Ui, cols: &ColumnLayout, palette: Palette) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), HEADER_ROW_HEIGHT),
        Sense::hover(),
    );
    ui.painter().rect_filled(rect, 0.0, palette.header);
    let inner = rect.shrink2(egui::vec2(8.0, 0.0));
    let cell_rects = cols.rects(inner);
    let headers = [
        ("review.col_number", false),
        ("review.col_status", false),
        ("review.col_author", false),
        ("review.col_branches", false),
        ("review.col_title", false),
        ("review.col_updated", true),
    ];

    for (i, (key, align_right)) in headers.into_iter().enumerate() {
        let cell_rect = cell_rects[i];
        place_cell(ui, cell_rect, align_right, |ui| {
            ui.add(
                Label::new(
                    RichText::new(i18n::tr_key(key))
                        .small()
                        .strong()
                        .color(palette.muted),
                )
                .truncate()
                .selectable(false),
            );
        });
        if i + 1 < headers.len() {
            controls::table_header_divider(
                ui,
                cell_rect.right() + COL_SPACING * 0.5,
                rect,
                palette,
            );
        }
    }

    ui.painter().hline(
        rect.left()..=rect.right(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, palette.border),
    );
}

#[allow(clippy::too_many_arguments)]
fn pr_list_row(
    ui: &mut Ui,
    board: &ReviewBoardWindow,
    pr_idx: usize,
    visual_idx: usize,
    cols: &ColumnLayout,
    mono: &egui::FontId,
    palette: Palette,
    action: &mut BoardAction,
) {
    let pr = &board.pulls[pr_idx];
    let selected = board.selected == Some(pr_idx);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    let bg = if selected {
        palette.selection
    } else if response.hovered() {
        palette.hover
    } else if visual_idx % 2 == 1 {
        palette.panel_alt
    } else {
        palette.panel
    };
    ui.painter().rect_filled(rect, 0.0, bg);
    if selected {
        let bar = egui::Rect::from_min_max(rect.min, egui::pos2(rect.min.x + 2.5, rect.max.y));
        ui.painter().rect_filled(bar, 0.0, palette.accent);
    }

    let inner = rect.shrink2(egui::vec2(8.0, 0.0));
    let cell_rects = cols.rects(inner);

    list_cell(
        ui,
        cell_rects[0],
        RichText::new(format!("#{}", pr.number))
            .font(mono.clone())
            .color(palette.accent),
        false,
        None,
    );
    place_cell(ui, cell_rects[1], false, |ui| {
        badges::state_badge(ui, pr, palette);
    });
    list_cell(
        ui,
        cell_rects[2],
        RichText::new(&pr.author).color(palette.muted),
        false,
        None,
    );
    list_cell(
        ui,
        cell_rects[3],
        RichText::new(format!("{} → {}", pr.head_branch, pr.base_branch)).color(palette.muted),
        false,
        None,
    );
    list_cell(
        ui,
        cell_rects[4],
        RichText::new(&pr.title).color(palette.text),
        false,
        None,
    );
    let (updated_short, updated_full) = markdown::format_timestamp(&pr.updated_at);
    list_cell(
        ui,
        cell_rects[5],
        RichText::new(updated_short).small().color(palette.muted),
        true,
        updated_full,
    );
    if response.clicked() {
        *action = BoardAction::Select(pr_idx);
    }
}

fn place_cell(ui: &mut Ui, rect: egui::Rect, align_right: bool, contents: impl FnOnce(&mut Ui)) {
    let layout = if align_right {
        Layout::right_to_left(Align::Center)
    } else {
        Layout::left_to_right(Align::Center)
    };
    let mut cell = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout));
    cell.set_clip_rect(rect.intersect(ui.clip_rect()));
    contents(&mut cell);
}

fn list_cell(
    ui: &mut Ui,
    rect: egui::Rect,
    text: RichText,
    align_right: bool,
    tooltip: Option<String>,
) {
    place_cell(ui, rect, align_right, |ui| {
        let resp = ui.add(
            Label::new(text)
                .truncate()
                .show_tooltip_when_elided(true)
                .selectable(false),
        );
        if let Some(tip) = tooltip {
            resp.help_text(tip);
        }
    });
}

fn paint_bottom_border(ui: &Ui, palette: Palette) {
    let rect = ui.max_rect();
    ui.painter().hline(
        rect.left()..=rect.right(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, palette.border),
    );
}
