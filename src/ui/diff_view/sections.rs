use super::{render::Section, DiffClicks};
use crate::{diff_edit::Fragment, theme::Palette};
use eframe::egui::{Frame, Panel, RichText, Ui};

pub(super) fn show(
    ui: &mut Ui,
    palette: Palette,
    fragment: Option<&Fragment>,
    mut render: impl FnMut(&mut Ui, Section, Option<&Fragment>) -> DiffClicks,
) -> DiffClicks {
    let height = ui.available_height().max(0.0);
    let minimum = 76.0_f32.min(height / 2.0);
    let mut index = Panel::top(ui.scope_id().with("diff.index"))
        .resizable(true)
        .default_size(height / 2.0)
        .size_range(minimum..=height - minimum)
        .frame(Frame::NONE.fill(palette.panel))
        .show(ui, |ui| {
            heading(ui, palette, "Index changes");
            render(ui, Section::Index, fragment)
        })
        .inner;
    let worktree = ui
        .push_id("diff.worktree", |ui| {
            heading(ui, palette, "Working tree changes");
            render(ui, Section::WorkingTree, index.fragment.as_ref())
        })
        .inner;
    index.lines.extend(worktree.lines);
    index.hunks.extend(worktree.hunks);
    index.fragment = worktree.fragment;
    index
}

fn heading(ui: &mut Ui, palette: Palette, label: &str) {
    super::super::header(ui, 22.0, palette, |ui| {
        ui.label(RichText::new(crate::i18n::tr_msg(label)).family(crate::theme::semibold_family()));
    });
}
