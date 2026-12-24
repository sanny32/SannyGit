mod ai;
mod draft;
mod tools;
use super::{SannyGitApp, WorkerResult};
use crate::app::operation::OperationKind;
use crate::{
    conflict::{self, Action, BlockEdit, Comparison, Review, WhitespaceMode},
    git,
    models::ChangeKind,
};
pub(super) use ai::AiSolveMessage;
use std::{ops::Range, path::PathBuf, sync::Arc};
pub use tools::FindState;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Layout {
    #[default]
    OursResult,
    ThreeWay,
    ResultTheirs,
    ResultBelow,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowGeometry {
    pub inner_size: eframe::egui::Vec2,
    pub outer_position: Option<eframe::egui::Pos2>,
    pub maximized: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaneCaret {
    pub column: usize,
    pub row: usize,
    pub character: usize,
}

pub struct Dialog {
    pub root: PathBuf,
    pub path: String,
    pub action: Action,
    pub review: Option<Arc<Review>>,
    pub selected: Option<usize>,
    pub edits: Vec<Option<String>>,
    pub block_edits: Vec<BlockEdit>,
    pub conflict_undo: Vec<Option<ConflictUndo>>,
    pub draft: Option<String>,
    pub draft_comparison: Option<Comparison>,
    pub draft_undo: Vec<DraftUndo>,
    pub draft_recovered_spans: Vec<Option<Range<usize>>>,
    pub draft_selection: Option<Range<usize>>,
    pub draft_navigation_offset: Option<f32>,
    pub draft_ready: bool,
    pub cursor_position: Option<(usize, usize)>,
    pub pane_caret: Option<PaneCaret>,
    pub manual_edit_start: Option<usize>,
    pub manual_cursor: Option<(usize, usize)>,
    pub comparison: Option<Comparison>,
    pub layout: Layout,
    pub whitespace: WhitespaceMode,
    pub show_whitespace: bool,
    pub find: FindState,
    pub show_base: bool,
    alternate_comparison: Option<Comparison>,
    alternate_scroll: [f32; 2],
    pub change_row: Option<usize>,
    pub conflict_navigation_row: Option<usize>,
    pub jump_to_row: Option<usize>,
    pub scroll_y: [f32; 2],
    pub initial_window_geometry: Option<WindowGeometry>,
    pub revealed: bool,
    pub confirm_close: bool,
    pub ai_solving: bool,
    pub ai_status: Option<String>,
    /// Tokens from the last successful AI solve in this dialog. Cleared when the next run starts.
    pub last_ai_tokens: Option<crate::llm::TokenUsage>,
}

pub struct ConflictUndo {
    pub side: usize,
    previous: Option<String>,
}

pub struct DraftUndo {
    pub span: Range<usize>,
    pub side: usize,
    previous: String,
}

impl Dialog {
    pub fn new(root: PathBuf, path: String, action: Action) -> Self {
        Self {
            root,
            path,
            action,
            review: None,
            selected: None,
            edits: Vec::new(),
            block_edits: Vec::new(),
            conflict_undo: Vec::new(),
            draft: None,
            draft_comparison: None,
            draft_undo: Vec::new(),
            draft_recovered_spans: Vec::new(),
            draft_selection: None,
            draft_navigation_offset: None,
            draft_ready: false,
            cursor_position: None,
            pane_caret: None,
            manual_edit_start: None,
            manual_cursor: None,
            comparison: None,
            layout: Layout::default(),
            whitespace: WhitespaceMode::default(),
            show_whitespace: false,
            find: FindState::default(),
            show_base: false,
            alternate_comparison: None,
            alternate_scroll: [0.0; 2],
            change_row: None,
            conflict_navigation_row: None,
            jump_to_row: None,
            scroll_y: [0.0; 2],
            initial_window_geometry: None,
            revealed: false,
            confirm_close: false,
            ai_solving: false,
            ai_status: None,
            last_ai_tokens: None,
        }
    }

    pub fn set_review(&mut self, review: Arc<Review>) {
        self.edits = review
            .blocks()
            .iter()
            .map(|block| {
                review
                    .text
                    .as_deref()
                    .filter(|_| review.has_recovered_conflicts())
                    .map(|text| text[block.span.clone()].to_owned())
            })
            .collect();
        self.cursor_position = review.text.as_ref().map(|_| (1, 1));
        self.conflict_undo
            .resize_with(review.blocks().len(), || None);
        self.review = Some(review);
        self.update_comparison();
    }

    pub fn go_to_conflict(&mut self, index: usize) {
        self.selected = Some(index);
        self.change_row = None;
        self.jump_to_row = self
            .comparison
            .as_ref()
            .and_then(|comparison| comparison.conflict_rows.get(index))
            .map(|rows| rows.start);
        self.conflict_navigation_row = self.jump_to_row;
    }

    pub fn update_comparison(&mut self) {
        self.conflict_navigation_row = None;
        let Some(review) = &self.review else {
            return;
        };
        if let Some(text) = &review.text {
            let mut sources = git_sides(review);
            if review.has_recovered_conflicts() {
                // The side ranges for these blocks refer to the merge snapshot.
                sources = sources.map(|source| source.or(Some(text)));
            }
            self.comparison = Some(Comparison::new_with_whitespace(
                text,
                review.blocks(),
                &self.edits,
                sources,
                &self.block_edits,
                self.whitespace,
            ));
        }
        self.refresh_find_matches();
    }

    pub(super) fn rebuild_base_comparison(&mut self) {
        let Some(review) = &self.review else {
            return;
        };
        let Some(base) = review.versions[0].as_deref() else {
            return;
        };
        self.comparison = Some(Comparison::new_with_whitespace(
            base,
            &[],
            &[],
            git_sides(review),
            &[],
            self.whitespace,
        ));
    }

    pub fn toggle_base(&mut self) {
        if self.draft.is_some() {
            return;
        }
        if self.alternate_comparison.is_none() {
            let Some(review) = &self.review else {
                return;
            };
            let Some(base) = review.versions[0].as_deref() else {
                return;
            };
            self.alternate_comparison = Some(Comparison::new_with_whitespace(
                base,
                &[],
                &[],
                git_sides(review),
                &[],
                self.whitespace,
            ));
        }
        std::mem::swap(&mut self.comparison, &mut self.alternate_comparison);
        std::mem::swap(&mut self.scroll_y, &mut self.alternate_scroll);
        self.show_base = !self.show_base;
        self.ai_status = None;
        self.cursor_position = Some((1, 1));
        self.pane_caret = None;
        self.change_row = None;
        self.conflict_navigation_row = None;
        self.jump_to_row = None;
        self.refresh_find_matches();
    }

    pub fn take_conflict(&mut self, index: usize, side: usize) {
        self.take_conflict_sides(index, side, false);
    }

    pub fn take_conflict_sides(&mut self, index: usize, side: usize, both: bool) {
        let Some(review) = &self.review else {
            return;
        };
        let Some(sides) = review.conflict_sides(index) else {
            return;
        };
        let recovered = review.has_recovered_conflicts();
        let replacement = conflict::take_sides(sides, side, both);
        if self.edits[index].as_deref() == Some(&replacement) {
            return;
        }
        let previous = self.edits[index].replace(replacement);
        self.conflict_undo[index] = Some(ConflictUndo { side, previous });
        self.ai_status = None;
        self.selected = Some(index);
        self.change_row = None;
        self.update_comparison();
        if recovered {
            self.go_to_conflict(index);
        }
    }

    pub fn undo_conflict(&mut self, index: usize) {
        if let Some(undo) = self.conflict_undo.get_mut(index).and_then(Option::take) {
            self.edits[index] = undo.previous;
            self.ai_status = None;
            self.selected = Some(index);
            self.change_row = None;
            self.update_comparison();
        }
    }

    pub fn apply_block(&mut self, edit: BlockEdit) {
        if !self.can_edit_block(&edit.original) {
            return;
        }
        let index = self
            .block_edits
            .partition_point(|other| other.original.start < edit.original.start);
        self.block_edits.insert(index, edit);
        self.ai_status = None;
        self.change_row = None;
        self.update_comparison();
    }

    pub fn can_edit_block(&self, span: &std::ops::Range<usize>) -> bool {
        !self.block_edits.iter().any(|edit| {
            let existing = &edit.original;
            if span.is_empty() || existing.is_empty() {
                existing.start <= span.end && span.start <= existing.end
            } else {
                existing.start < span.end && span.start < existing.end
            }
        })
    }

    pub fn undo_block(&mut self, index: usize) {
        if index < self.block_edits.len() {
            self.block_edits.remove(index);
            self.ai_status = None;
            self.change_row = None;
            self.update_comparison();
        }
    }

    pub fn has_resolvable_conflict(&self) -> bool {
        let Some(review) = &self.review else {
            return false;
        };
        if review.text.is_none() {
            return false;
        }
        if self.draft.is_some() {
            return !self.draft_ready
                || (review.has_recovered_conflicts()
                    && self.draft_recovered_spans.iter().any(Option::is_some));
        }
        self.edits.iter().any(Option::is_none)
            || (review.has_recovered_conflicts() && !review.blocks().is_empty())
            || (!self.dirty()
                && review.versions[1]
                    .as_deref()
                    .zip(review.versions[2].as_deref())
                    .is_some_and(|(ours, theirs)| ours != theirs))
    }

    pub fn ready(&self) -> bool {
        !self.show_base
            && self.review.is_some()
            && (self.action != Action::Edit
                || if self.draft.is_some() {
                    self.draft_ready
                } else {
                    self.comparison.is_some() && self.edits.iter().all(Option::is_some)
                })
    }

    pub fn dirty(&self) -> bool {
        let changed_conflicts = if let Some(review) = self
            .review
            .as_ref()
            .filter(|review| review.has_recovered_conflicts())
        {
            review.text.as_deref().is_some_and(|text| {
                review
                    .blocks()
                    .iter()
                    .zip(&self.edits)
                    .any(|(block, edit)| edit.as_deref() != Some(&text[block.span.clone()]))
            })
        } else {
            self.edits.iter().any(Option::is_some)
        };
        !self.block_edits.is_empty()
            || changed_conflicts
            || self
                .draft
                .as_ref()
                .zip(self.comparison.as_ref())
                .is_some_and(|(draft, comparison)| draft != &comparison.result)
    }
}

fn git_sides(review: &Review) -> [Option<&str>; 2] {
    [2, 3].map(|stage| {
        if review.stages[stage] {
            review.versions[stage - 1].as_deref()
        } else {
            Some("")
        }
    })
}

impl SannyGitApp {
    pub fn conflict_solver_open(&self) -> bool {
        !self.workspace.background_progress_only
            && self
                .dialogs
                .conflict_dialog
                .as_ref()
                .is_some_and(|dialog| dialog.action == Action::Edit)
    }

    pub fn can_open_conflict(&self, index: usize, action: Action) -> bool {
        !self.busy()
            && self.dialogs.conflict_dialog.is_none()
            && self.view_is_current()
            && self.selected_change_indices().len() == 1
            && self.workspace.changes.get(index).is_some_and(|change| {
                change.kind == ChangeKind::Conflicted
                    || (action == Action::Recreate && change.staged)
            })
    }

    pub fn can_open_selected_conflict(&self, action: Action) -> bool {
        self.active_selected_change_index()
            .is_some_and(|index| self.can_open_conflict(index, action))
    }

    pub fn open_selected_conflict(&mut self, action: Action) {
        if let Some(index) = self.active_selected_change_index() {
            self.open_conflict(index, action);
        }
    }

    pub fn open_conflict(&mut self, index: usize, action: Action) {
        if !self.can_open_conflict(index, action) {
            return;
        }
        let Some(repository) = self
            .repository_list
            .repositories
            .get(self.repository_list.selected_repository)
        else {
            return;
        };
        let root = PathBuf::from(&repository.path);
        let path = self.workspace.changes[index].path.clone();
        let reviewed_path = path.clone();
        let reviewed_root = root.clone();
        if self.start_worker(move |git| {
            WorkerResult::ConflictReview(
                conflict::prepare(git, &reviewed_root, &reviewed_path, action).map(Box::new),
            )
        }) {
            self.dialogs.conflict_dialog = Some(Dialog::new(root, path, action));
        }
    }

    pub(super) fn finish_conflict_review(&mut self, result: Result<Box<Review>, String>) {
        let Some(dialog) = &mut self.dialogs.conflict_dialog else {
            return;
        };
        match result {
            Ok(review) => {
                dialog.set_review(Arc::from(review));
            }
            Err(error) => {
                self.dialogs.conflict_dialog = None;
                self.workspace.error = Some(error);
            }
        }
    }

    pub fn apply_conflict(&mut self) {
        if self.busy() {
            return;
        }
        let (Some(dialog), Some(repository)) = (
            &self.dialogs.conflict_dialog,
            self.repository_list
                .repositories
                .get(self.repository_list.selected_repository),
        ) else {
            return;
        };
        let Some(review) = dialog.review.clone() else {
            return;
        };
        if !dialog.ready() || dialog.root != std::path::Path::new(&repository.path) {
            return;
        }
        let action = dialog.action;
        let draft = if action == Action::Edit {
            dialog.draft.clone().or_else(|| {
                dialog
                    .comparison
                    .as_ref()
                    .map(|comparison| comparison.result.clone())
            })
        } else {
            None
        };
        let path = dialog.path.clone();
        let Some(launch) = self.begin_operation("Applying conflict resolution…", false) else {
            return;
        };
        let root = launch.root.clone();
        let started = self.start_background_operation(move |git| {
            let outcome = conflict::apply(git, &root, &path, action, &review, draft);
            WorkerResult::Operation {
                committed: false,
                kind: if action == Action::Recreate {
                    OperationKind::ConflictRecreated
                } else {
                    OperationKind::ConflictResolved
                },
                outcome,
                snapshot: git::load(git, &root),
            }
        });
        self.finish_operation_launch(launch, started);
    }
}
