use super::{avatar::draw_avatar_initial, details::graph};
use crate::{
    app::SannyGitApp,
    theme::Palette,
    ui::controls::tooltips::{HelpBlock, HelpCard, TooltipResponse},
};
use eframe::egui::{Color32, Label, Response, RichText, Role, Sense, Ui, Vec2, WidgetInfo};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Graph,
    Message,
    Author,
    Date,
    Hash,
}

impl Kind {
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Graph => "Graph",
            Self::Message => "Message",
            Self::Author => "Author",
            Self::Date => "Date",
            Self::Hash => "Hash",
        }
    }
}

pub(super) struct Widths {
    pub graph: f32,
    pub author: f32,
    pub date: f32,
    pub hash: f32,
}

pub(super) fn visible(preferences: &crate::preferences::Preferences) -> Vec<Kind> {
    let mut columns = vec![Kind::Graph, Kind::Message];
    if preferences.journal_column_author {
        columns.push(Kind::Author);
    }
    if preferences.journal_column_date {
        columns.push(Kind::Date);
    }
    if preferences.journal_column_hash {
        columns.push(Kind::Hash);
    }
    columns
}

pub(super) fn cell(
    ui: &mut Ui,
    app: &SannyGitApp,
    kind: Kind,
    index: usize,
    connected: bool,
    palette: Palette,
) {
    match kind {
        Kind::Graph => graph(ui, app, index, connected, palette),
        Kind::Message => message_cell(ui, app, index),
        Kind::Author | Kind::Date | Kind::Hash => commit_cell(ui, app, kind, index, palette),
    }
}

fn commit_cell(ui: &mut Ui, app: &SannyGitApp, kind: Kind, index: usize, palette: Palette) {
    let commit = &app.workspace.history.commits[index];
    match kind {
        Kind::Author => {
            if app.settings.preferences.journal_show_author_avatar {
                avatar(ui, &commit.author, &commit.email);
            }
            ui.add(
                Label::new(RichText::new(&commit.author).color(palette.muted))
                    .show_tooltip_when_elided(false),
            )
            .help_text(&commit.email);
        }
        Kind::Date => {
            let date = app.settings.preferences.commit_date(&commit.date);
            ui.add(
                Label::new(RichText::new(date).color(palette.muted))
                    .show_tooltip_when_elided(false),
            )
            .help_text(&commit.date);
        }
        Kind::Hash => {
            ui.add(
                Label::new(
                    RichText::new(commit.hash.get(..8).unwrap_or(&commit.hash))
                        .monospace()
                        .color(palette.muted),
                )
                .show_tooltip_when_elided(false),
            )
            .help_text(&commit.hash);
        }
        Kind::Graph | Kind::Message => {}
    }
}

pub(super) fn apply_resize(
    index: usize,
    delta: f32,
    columns: &[Kind],
    widths: &mut Widths,
    graph_range: std::ops::RangeInclusive<f32>,
) {
    let (Some(left), Some(right)) = (columns.get(index).copied(), columns.get(index + 1).copied())
    else {
        return;
    };
    match (left, right) {
        (Kind::Graph, _) => {
            widths.graph = (widths.graph + delta).clamp(*graph_range.start(), *graph_range.end());
        }
        (Kind::Message, Kind::Author) => {
            widths.author = (widths.author - delta).clamp(50.0, 260.0);
        }
        (Kind::Message, Kind::Date) => widths.date = (widths.date - delta).clamp(96.0, 240.0),
        (Kind::Message, Kind::Hash) => widths.hash = (widths.hash - delta).clamp(48.0, 200.0),
        (Kind::Author, Kind::Date) => {
            let delta = pair_drag_delta(
                widths.author,
                widths.date,
                50.0..=260.0,
                96.0..=240.0,
                delta,
            );
            widths.author += delta;
            widths.date -= delta;
        }
        (Kind::Author, Kind::Hash) => {
            let delta = pair_drag_delta(
                widths.author,
                widths.hash,
                50.0..=260.0,
                48.0..=200.0,
                delta,
            );
            widths.author += delta;
            widths.hash -= delta;
        }
        (Kind::Date, Kind::Hash) => {
            let delta =
                pair_drag_delta(widths.date, widths.hash, 96.0..=240.0, 48.0..=200.0, delta);
            widths.date += delta;
            widths.hash -= delta;
        }
        _ => {}
    }
}

fn pair_drag_delta(
    left: f32,
    right: f32,
    left_range: std::ops::RangeInclusive<f32>,
    right_range: std::ops::RangeInclusive<f32>,
    delta: f32,
) -> f32 {
    // Dragging a divider moves the boundary: the left column grows by the
    // returned delta and the right column shrinks by the same amount.
    let min = (*left_range.start() - left).max(right - *right_range.end());
    let max = (*left_range.end() - left).min(right - *right_range.start());
    if min > max {
        0.0
    } else {
        delta.clamp(min, max)
    }
}

fn message_cell(ui: &mut Ui, app: &SannyGitApp, index: usize) {
    use crate::models::CommitRelation;
    ui.spacing_mut().item_spacing.x = 4.0;
    let palette = app.palette();
    let commit = &app.workspace.history.commits[index];
    if app.settings.preferences.journal_show_branch_labels {
        crate::ui::controls::branch_badges::branch_badges(
            ui,
            &app.branches.entries,
            &app.branches.head_commit,
            &commit.hash,
            palette,
        );
    }
    match commit.relation {
        CommitRelation::Outgoing => {
            ui.label(RichText::new("↑").color(palette.outgoing).small())
                .help_text(crate::i18n::tr_msg("Outgoing commit (ahead of upstream)"));
        }
        CommitRelation::Incoming => {
            ui.label(RichText::new("↓").color(palette.incoming).small())
                .help_text(crate::i18n::tr_msg(
                    "Incoming commit (not yet on current branch)",
                ));
        }
        CommitRelation::Rewritten => {
            ui.label(RichText::new("↺").color(palette.muted).small())
                .help_text(crate::i18n::tr_msg("Rewritten commit (from reflog)"));
        }
        CommitRelation::Recyclable => {
            ui.label(
                RichText::new("♻")
                    .color(palette.warning.gamma_multiply(0.85))
                    .small(),
            )
            .help_text(crate::i18n::tr_msg(
                "Recyclable commit (unreachable from branches or tags)",
            ));
        }
        CommitRelation::Normal => {}
    }
    // A trailing newline is how Git stores a one-line message. That still repeats
    // the subject. A body after the subject is extra text and keeps its tooltip.
    let body = commit.message.split_once('\n').map_or("", |(_, body)| {
        body.trim_end().trim_start_matches(['\r', '\n'])
    });
    let subject = match commit.relation {
        CommitRelation::Rewritten | CommitRelation::Recyclable => RichText::new(commit.subject())
            .italics()
            .color(palette.muted),
        CommitRelation::Normal | CommitRelation::Outgoing | CommitRelation::Incoming => {
            RichText::new(commit.subject())
        }
    };
    let (response, elided) = subject_label(ui, subject);
    if elided || !body.is_empty() {
        response.help_card(HelpCard {
            title: commit.subject().to_owned(),
            blocks: body.lines().map(|line| HelpBlock::text(line, 0)).collect(),
            ..HelpCard::default()
        });
    }
}

fn subject_label(ui: &mut Ui, subject: RichText) -> (Response, bool) {
    let (pos, galley, response) = Label::new(subject)
        .truncate()
        .show_tooltip_when_elided(false)
        .layout_in_ui(ui);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), galley.text()));
    let elided = galley.elided;
    if ui.is_rect_visible(response.rect) {
        ui.painter()
            .galley(pos, galley, ui.style().visuals.text_color());
    }
    (response, elided)
}

fn avatar(ui: &mut Ui, author: &str, email: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
    ui.painter()
        .circle_filled(rect.center(), 7.0, avatar_color(email));
    draw_avatar_initial(ui.painter(), rect.center(), author, 9.0, Color32::WHITE);
    ui.add_space(4.0);
}

fn avatar_color(email: &str) -> Color32 {
    const COLORS: [Color32; 8] = [
        Color32::from_rgb(28, 131, 242),
        Color32::from_rgb(46, 160, 67),
        Color32::from_rgb(191, 87, 0),
        Color32::from_rgb(130, 80, 223),
        Color32::from_rgb(207, 34, 46),
        Color32::from_rgb(0, 130, 167),
        Color32::from_rgb(111, 66, 193),
        Color32::from_rgb(176, 98, 18),
    ];
    let mut hash = 0u32;
    for byte in email.bytes() {
        hash = hash.wrapping_mul(16777619) ^ u32::from(byte);
    }
    COLORS[hash as usize % COLORS.len()]
}
