use crate::{
    app::{index_editor::Layout, Action, SannyGitApp},
    diff_edit::DiffEdit,
    git::index_editor::{Block, Versions},
    i18n,
    models::DiffLineKind,
};
use eframe::egui::{RichText, Ui};
use std::collections::{BTreeMap, BTreeSet};

mod panes;

pub(super) fn visible_block_indices(versions: &Versions, layout: Layout) -> Vec<usize> {
    versions
        .comparison
        .blocks
        .iter()
        .enumerate()
        .filter_map(|(index, block)| layout.shows_pair(block.pair).then_some(index))
        .collect()
}

pub(super) fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    let palette = app.palette();
    let allows_mutate = app.allows(Action::MutateOpen);
    let Some(editor) = app.dialogs.index_editor.as_ref() else {
        return;
    };
    let Some(versions) = editor.versions.as_ref() else {
        ui.centered_and_justified(|ui| {
            ui.label(RichText::new(i18n::tr_msg("Waiting for file versions")).color(palette.muted));
        });
        return;
    };
    let layout = editor.layout;
    let blocks = &versions.comparison.blocks;
    let mut selected = editor
        .selected_block
        .filter(|&index| blocks.get(index).is_some_and(|b| layout.shows_pair(b.pair)));
    let selected_block = selected.map(|index| &blocks[index]);
    let jump = editor
        .reveal_selected
        .then(|| selected_block.map(|block| block.rows.clone()))
        .flatten();
    let ready_for_edits = !editor.loading()
        && allows_mutate
        && app
            .workspace
            .changes
            .get(app.workspace.selection.active)
            .is_some_and(|change| change.path == editor.path);
    let language = std::path::Path::new(&editor.path)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("txt");
    let mut scroll_y = editor.scroll_y;
    let outcome = panes::show(
        ui,
        &panes::PaneView {
            app,
            versions,
            palette,
            layout,
            selection: selected_block,
            jump,
            ready_for_edits,
            language,
        },
        &mut scroll_y,
    );
    if let Some((row, column)) = outcome.clicked {
        let preferred = match (layout, column) {
            (Layout::HeadIndex, _) => 0,
            (Layout::IndexWorktree, _) => 1,
            (Layout::ThreeWay, 2) => 1,
            (Layout::ThreeWay, _) => 0,
        };
        selected = blocks
            .iter()
            .position(|block| {
                layout.shows_pair(block.pair)
                    && block.pair == preferred
                    && block.rows.contains(&row)
            })
            .or_else(|| {
                blocks
                    .iter()
                    .position(|block| layout.shows_pair(block.pair) && block.rows.contains(&row))
            });
    }
    if let Some((block_index, _, _)) = &outcome.ribbon_edit {
        selected = Some(*block_index);
    }
    if let Some(editor) = &mut app.dialogs.index_editor {
        editor.selected_block = selected;
        editor.reveal_selected = false;
        editor.scroll_y = scroll_y;
    }
    if let Some((_, edit, selection)) = outcome.ribbon_edit {
        apply_edit(app, edit, selection);
    }
}

pub(super) fn apply_edit(app: &mut SannyGitApp, edit: DiffEdit, selection: BTreeSet<usize>) {
    app.workspace.diff_line_selection = selection;
    app.workspace.diff_fragment = None;
    app.open_diff_edit(edit);
    if app.dialogs.diff_discard.is_some() {
        if let Some(editor) = &mut app.dialogs.index_editor {
            editor.reviewing_discard = true;
        }
    }
}

pub(super) fn patch_selection(
    app: &SannyGitApp,
    versions: &Versions,
    block: &Block,
) -> BTreeSet<usize> {
    let Some(preview) = app.selected_diff() else {
        return BTreeSet::new();
    };
    let sides = versions.sides();
    let mut expected = BTreeMap::new();
    for row in &versions.comparison.rows[block.rows.clone()] {
        for side in 0..2 {
            let column = block.pair + side;
            if let Some(number) = row.lines[column] {
                expected.insert((side, number + 1), sides[column].lines()[number].as_str());
            }
        }
    }
    let mut section = None;
    let mut selected = BTreeSet::new();
    for (index, line) in preview.lines.iter().enumerate() {
        if line.kind == DiffLineKind::Header {
            if line.text.starts_with("Staged changes") {
                section = Some(0);
            } else if line.text.starts_with("Working tree changes") || line.text == "Untracked file"
            {
                section = Some(1);
            } else if line.text.starts_with("Conflict:") {
                section = None;
            }
        }
        if section != Some(block.pair) {
            continue;
        }
        let key = match line.kind {
            DiffLineKind::Removed => line.old_line.map(|number| (0, number as usize)),
            DiffLineKind::Added => line.new_line.map(|number| (1, number as usize)),
            _ => None,
        };
        if let Some(key) = key {
            if expected.get(&key) == Some(&line.text.as_str()) {
                expected.remove(&key);
                selected.insert(index);
            }
        }
    }
    if !expected.is_empty() {
        selected.clear();
    }
    selected
}
