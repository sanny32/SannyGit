use crate::theme::{semibold_family, Palette, ThemeChoice, TOOLTIP_WIDTH as TIP_WIDTH};
use eframe::egui::{
    text::{LayoutJob, TextFormat},
    Color32, FontFamily, FontId, Pos2, Response, Sense, Stroke, TextStyle, Ui, Vec2,
};

const LABEL_GAP: f32 = 12.0;
const TITLE_GAP: f32 = 7.0;
const GROUP_GAP: f32 = 8.0;
const FIELD_GAP: f32 = 2.0;
const STACK_GAP: f32 = 1.0;
const NOTE_GAP: f32 = 6.0;

/// A tooltip whose title, fields and closing note stay visually separate.
#[derive(Clone, Debug, Default)]
pub(in crate::ui) struct HelpCard {
    pub title: String,
    pub blocks: Vec<HelpBlock>,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug)]
pub(in crate::ui) enum HelpBlock {
    Field {
        label: String,
        value: HelpValue,
        group: u8,
    },
    Text {
        text: String,
        group: u8,
    },
}

impl HelpBlock {
    pub(in crate::ui) fn field(label: impl Into<String>, value: HelpValue, group: u8) -> Self {
        Self::Field {
            label: label.into(),
            value,
            group,
        }
    }

    pub(in crate::ui) fn text(text: impl Into<String>, group: u8) -> Self {
        Self::Text {
            text: text.into(),
            group,
        }
    }

    pub(in crate::ui) fn group(&self) -> u8 {
        match self {
            Self::Field { group, .. } | Self::Text { group, .. } => *group,
        }
    }

    fn shifted(&self, by: u8) -> Self {
        let mut block = self.clone();
        match &mut block {
            Self::Field { group, .. } | Self::Text { group, .. } => {
                *group = group.saturating_add(by);
            }
        }
        block
    }

    #[cfg(test)]
    fn contains(&self, needle: &str) -> bool {
        match self {
            Self::Field { label, value, .. } => label.contains(needle) || value.contains(needle),
            Self::Text { text, .. } => text.contains(needle),
        }
    }
}

#[derive(Clone, Debug)]
pub(in crate::ui) enum HelpValue {
    Plain(String),
    Mono(String),
    Spans(Vec<HelpSpan>),
}

impl HelpValue {
    #[cfg(test)]
    fn contains(&self, needle: &str) -> bool {
        match self {
            Self::Plain(text) | Self::Mono(text) => text.contains(needle),
            Self::Spans(spans) => spans.iter().any(|span| span.text.contains(needle)),
        }
    }
}

#[derive(Clone, Debug)]
pub(in crate::ui) struct HelpSpan {
    pub text: String,
    pub tone: HelpTone,
}

impl HelpSpan {
    pub(in crate::ui) fn new(text: impl Into<String>, tone: HelpTone) -> Self {
        Self {
            text: text.into(),
            tone,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(in crate::ui) enum HelpTone {
    Text,
    Muted,
    Outgoing,
    Incoming,
    Warning,
}

impl HelpCard {
    pub(in crate::ui) fn is_empty(&self) -> bool {
        self.title.is_empty() && self.blocks.is_empty() && self.notes.is_empty()
    }

    #[cfg(test)]
    pub(in crate::ui) fn contains(&self, needle: &str) -> bool {
        self.title.contains(needle)
            || self.notes.iter().any(|note| note.contains(needle))
            || self.blocks.iter().any(|block| block.contains(needle))
    }

    /// Append another card under this one, keeping its groups apart from ours.
    pub(in crate::ui) fn append(&mut self, other: &Self) {
        let base = self
            .blocks
            .iter()
            .map(HelpBlock::group)
            .max()
            .map_or(0, |group| group.saturating_add(1));
        if !other.title.is_empty() {
            if self.title.is_empty() {
                self.title.clone_from(&other.title);
            } else {
                self.blocks.push(HelpBlock::text(other.title.clone(), base));
            }
        }
        self.blocks
            .extend(other.blocks.iter().map(|block| block.shifted(base)));
        self.notes.extend(other.notes.iter().cloned());
    }
}

pub trait TooltipResponse {
    fn help_text(self, text: impl Into<String>) -> Self;
    fn disabled_help_text(self, text: impl Into<String>) -> Self;
    fn help_card(self, card: HelpCard) -> Self;
}

fn palette_of_ui(ui: &Ui) -> Palette {
    if ui.visuals().dark_mode {
        ThemeChoice::Dark
    } else {
        ThemeChoice::Light
    }
    .palette()
}

fn title_font(font: &FontId) -> FontId {
    FontId::new(font.size, semibold_family())
}

fn note_font(font: &FontId) -> FontId {
    FontId::proportional((font.size - 1.0).max(11.0))
}

pub(in crate::ui) fn paint_card(ui: &mut Ui, card: &HelpCard, palette: Palette) {
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    ui.set_max_width(TIP_WIDTH);
    let font = TextStyle::Body.resolve(ui.style());
    let label_col = label_column(ui, card, &font, palette.muted);

    let mut painted = false;
    if !card.title.is_empty() {
        paint_wrapped(ui, &card.title, &title_font(&font), palette.text);
        painted = true;
    }
    let mut previous_group = None;
    for block in &card.blocks {
        if painted {
            let gap = match previous_group {
                Some(group) if group == block.group() => FIELD_GAP,
                Some(_) => GROUP_GAP,
                None => TITLE_GAP,
            };
            ui.add_space(gap);
        }
        match block {
            HelpBlock::Field { label, value, .. } => {
                paint_field(ui, label, value, &font, label_col, palette);
            }
            HelpBlock::Text { text, .. } => {
                paint_wrapped(ui, text, &font, palette.text);
            }
        }
        previous_group = Some(block.group());
        painted = true;
    }
    if card.notes.is_empty() {
        return;
    }
    let note_font = note_font(&font);
    if painted {
        let width = card
            .notes
            .iter()
            .map(|note| {
                ui.painter()
                    .layout(note.clone(), note_font.clone(), palette.muted, TIP_WIDTH)
                    .size()
                    .x
            })
            .fold(ui.min_rect().width(), f32::max);
        ui.add_space(NOTE_GAP);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width.max(1.0), 1.0), Sense::hover());
        ui.painter().hline(
            rect.x_range(),
            rect.center().y,
            Stroke::new(1.0, palette.border),
        );
        ui.add_space(NOTE_GAP);
    }
    for (index, note) in card.notes.iter().enumerate() {
        if index > 0 {
            ui.add_space(FIELD_GAP);
        }
        paint_wrapped(ui, note, &note_font, palette.muted);
    }
}

fn label_column(ui: &Ui, card: &HelpCard, font: &FontId, color: Color32) -> f32 {
    card.blocks
        .iter()
        .filter_map(|block| match block {
            HelpBlock::Field { label, .. } if !label.is_empty() => Some(
                ui.painter()
                    .layout_no_wrap(label.clone(), font.clone(), color)
                    .size()
                    .x,
            ),
            _ => None,
        })
        .fold(0.0, f32::max)
}

fn paint_field(
    ui: &mut Ui,
    label: &str,
    value: &HelpValue,
    font: &FontId,
    label_col: f32,
    palette: Palette,
) {
    let natural = value_width(ui, value, font, palette);
    let side_by_side = !label.is_empty() && label_col + LABEL_GAP + natural <= TIP_WIDTH;
    if !side_by_side {
        if !label.is_empty() {
            paint_wrapped(ui, label, font, palette.muted);
            ui.add_space(STACK_GAP);
        }
        paint_value(ui, value, font, TIP_WIDTH, palette);
        return;
    }
    let value_galley = value_galley(ui, value, font, TIP_WIDTH - label_col - LABEL_GAP, palette);
    let label_galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), palette.muted);
    let height = label_galley.size().y.max(value_galley.size().y);
    let width = label_col + LABEL_GAP + value_galley.size().x;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let label_pos = Pos2::new(rect.left(), rect.center().y - label_galley.size().y * 0.5);
    ui.painter().galley(label_pos, label_galley, palette.muted);
    let value_pos = Pos2::new(
        rect.left() + label_col + LABEL_GAP,
        rect.center().y - value_galley.size().y * 0.5,
    );
    ui.painter().galley(value_pos, value_galley, palette.text);
}

fn paint_value(ui: &mut Ui, value: &HelpValue, font: &FontId, max_width: f32, palette: Palette) {
    let galley = value_galley(ui, value, font, max_width, palette);
    let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(rect.min, galley, palette.text);
}

fn paint_wrapped(ui: &mut Ui, text: &str, font: &FontId, color: Color32) {
    let galley = ui
        .painter()
        .layout(text.to_owned(), font.clone(), color, TIP_WIDTH);
    let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(rect.min, galley, color);
}

fn value_width(ui: &Ui, value: &HelpValue, font: &FontId, palette: Palette) -> f32 {
    value_galley(ui, value, font, f32::INFINITY, palette)
        .size()
        .x
}

fn value_galley(
    ui: &Ui,
    value: &HelpValue,
    font: &FontId,
    max_width: f32,
    palette: Palette,
) -> std::sync::Arc<eframe::egui::Galley> {
    let job = match value {
        HelpValue::Plain(text) => text_job(text, font, palette.text, max_width, false),
        HelpValue::Mono(text) => {
            let mono = FontId::new(font.size, FontFamily::Monospace);
            text_job(text, &mono, palette.text, max_width, true)
        }
        HelpValue::Spans(spans) => {
            let mut job = LayoutJob::default();
            job.wrap.max_width = max_width;

            for span in spans {
                job.append(
                    &span.text,
                    0.0,
                    text_format(font, tone_color(span.tone, palette)),
                );
            }
            job
        }
    };
    ui.painter().layout_job(job)
}

fn text_job(
    text: &str,
    font: &FontId,
    color: Color32,
    max_width: f32,
    break_anywhere: bool,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = max_width;
    job.wrap.break_anywhere = break_anywhere;
    job.append(text, 0.0, text_format(font, color));
    job
}

fn text_format(font: &FontId, color: Color32) -> TextFormat {
    TextFormat {
        font_id: font.clone(),
        color,
        ..Default::default()
    }
}

fn tone_color(tone: HelpTone, palette: Palette) -> Color32 {
    match tone {
        HelpTone::Text => palette.text,
        HelpTone::Muted => palette.muted,
        HelpTone::Outgoing => palette.outgoing,
        HelpTone::Incoming => palette.incoming,
        HelpTone::Warning => palette.removed_text,
    }
}

impl TooltipResponse for Response {
    fn help_text(self, text: impl Into<String>) -> Self {
        self.on_hover_text(text.into())
    }

    fn disabled_help_text(self, text: impl Into<String>) -> Self {
        self.on_disabled_hover_text(text.into())
    }

    fn help_card(self, card: HelpCard) -> Self {
        if card.is_empty() {
            return self;
        }
        self.on_hover_ui(|ui| {
            let mut palette = palette_of_ui(ui);
            palette.text = ui.visuals().text_color();
            palette.border = ui.visuals().window_stroke.color;
            paint_card(ui, &card, palette);
        })
    }
}

#[cfg(test)]
mod tests;
