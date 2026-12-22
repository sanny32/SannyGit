use super::{Dialog, DraftUndo};
use crate::conflict::BlockEdit;
use std::ops::Range;

impl Dialog {
    pub fn begin_draft(&mut self, character: usize) {
        let (Some(review), Some(comparison)) = (&self.review, &self.comparison) else {
            return;
        };
        let Some(text) = review.text.as_deref() else {
            return;
        };
        self.draft_undo.clear();
        self.draft_selection = None;
        self.draft_navigation_offset = None;
        self.draft_recovered_spans = if review.has_recovered_conflicts() {
            comparison
                .conflict_spans
                .iter()
                .cloned()
                .map(Some)
                .collect()
        } else {
            Vec::new()
        };
        for (edit, rows) in self.block_edits.iter().zip(&comparison.applied_rows) {
            let start = comparison.result_offset_at(rows.start);
            let span = start..start + edit.replacement.len();
            if comparison.result.get(span.clone()) != Some(&edit.replacement) {
                continue;
            }
            self.draft_undo.push(DraftUndo {
                span,
                side: edit.side,
                previous: text[edit.original.clone()].to_owned(),
            });
        }
        for (index, undo) in self.conflict_undo.iter().enumerate() {
            if let (Some(undo), Some(replacement)) = (undo, &self.edits[index]) {
                let start = comparison.result_offset_at(comparison.conflict_rows[index].start);
                let span = start..start + replacement.len();
                if comparison.result.get(span.clone()) != Some(replacement) {
                    continue;
                }
                let previous = undo
                    .previous
                    .as_deref()
                    .unwrap_or_else(|| &text[review.blocks()[index].span.clone()]);
                self.draft_undo.push(DraftUndo {
                    span,
                    side: undo.side,
                    previous: previous.to_owned(),
                });
            }
        }
        self.draft = Some(comparison.result.clone());
        self.manual_edit_start = Some(character);
        self.manual_cursor = None;
        self.rebuild_draft_comparison();
    }

    pub fn apply_ai_draft(&mut self, text: String) {
        if self.draft.is_none() {
            self.begin_draft(0);
        }
        self.draft_undo.clear();
        self.draft_recovered_spans.clear();
        self.draft_selection = None;
        self.draft_navigation_offset = None;
        self.manual_edit_start = None;
        self.manual_cursor = None;
        self.draft = Some(text);
        self.rebuild_draft_comparison();
        self.ai_solving = false;
        self.ai_status = Some("AI draft applied. Review and save when ready.".into());
        self.change_row = None;
        self.conflict_navigation_row = None;
        self.jump_to_row = self
            .draft_comparison
            .as_ref()
            .and_then(|comparison| {
                comparison
                    .change_ranges
                    .iter()
                    .flatten()
                    .map(|range| range.start)
                    .min()
            })
            .or(Some(0));
    }

    pub fn draft_text_changed(&mut self) {
        if let (Some(draft), Some(comparison)) = (&self.draft, &self.draft_comparison) {
            let old = &comparison.result;
            if old == draft {
                return;
            }
            let prefix = old
                .bytes()
                .zip(draft.bytes())
                .take_while(|(a, b)| a == b)
                .count();
            let start = old.floor_char_boundary(prefix);
            let suffix: usize = old[start..]
                .chars()
                .rev()
                .zip(draft[start..].chars().rev())
                .take_while(|(a, b)| a == b)
                .map(|(character, _)| character.len_utf8())
                .sum();
            self.rebase_draft_ranges(start..old.len() - suffix, draft.len() - suffix - start);
        }
        self.ai_status = None;
        self.rebuild_draft_comparison();
    }

    pub fn apply_draft_block(&mut self, edit: BlockEdit) {
        let Some(previous) = self
            .draft
            .as_deref()
            .and_then(|draft| draft.get(edit.original.clone()))
        else {
            return;
        };
        if previous == edit.replacement {
            return;
        }
        let undo = DraftUndo {
            span: edit.original.start..edit.original.start + edit.replacement.len(),
            side: edit.side,
            previous: previous.to_owned(),
        };
        self.ai_status = None;
        self.replace_draft_range(edit.original, &edit.replacement);
        self.draft_undo.push(undo);
    }

    pub fn undo_draft_block(&mut self, index: usize) {
        if index < self.draft_undo.len() {
            let undo = self.draft_undo.remove(index);
            self.ai_status = None;
            self.replace_draft_range(undo.span, &undo.previous);
        }
    }

    fn replace_draft_range(&mut self, span: Range<usize>, replacement: &str) {
        if let Some(draft) = &mut self.draft {
            if let Some((cursor, _)) = self.manual_cursor {
                let start = draft[..span.start].chars().count();
                let end = start + draft[span.clone()].chars().count();
                let inserted = replacement.chars().count();
                self.manual_edit_start = Some(if cursor <= start {
                    cursor
                } else if cursor < end {
                    start + (cursor - start).min(inserted)
                } else {
                    cursor - (end - start) + inserted
                });
            }
            draft.replace_range(span.clone(), replacement);
            self.rebase_draft_ranges(span, replacement.len());
            self.rebuild_draft_comparison();
        }
    }

    fn rebase_draft_ranges(&mut self, changed: Range<usize>, replacement_len: usize) {
        let shift = |offset| offset - changed.len() + replacement_len;
        self.draft_undo.retain_mut(|undo| {
            if undo.span.is_empty() && undo.span.start == changed.start {
                return false;
            }
            if undo.span.end <= changed.start {
                return true;
            }
            if undo.span.start >= changed.end {
                undo.span = shift(undo.span.start)..shift(undo.span.end);
                return true;
            }
            false
        });
        for block in &mut self.draft_recovered_spans {
            let Some(span) = block else { continue };
            if *span == changed {
                span.end = span.start + replacement_len;
            } else if span.end <= changed.start {
                continue;
            } else if span.start >= changed.end {
                *span = shift(span.start)..shift(span.end);
            } else if span.start <= changed.start && changed.end <= span.end {
                span.end = shift(span.end);
            } else {
                *block = None;
            }
        }
    }

    pub(super) fn rebuild_draft_comparison(&mut self) {
        self.draft_selection = None;
        if let (Some(review), Some(comparison), Some(draft)) =
            (&self.review, &self.comparison, &self.draft)
        {
            self.draft_ready = review.can_stage(draft);
            self.draft_comparison = Some(review.compare_draft_with_whitespace(
                draft,
                comparison.sources.each_ref().map(String::as_str),
                self.whitespace,
            ));
        }
        self.refresh_find_matches();
    }
}
