use super::{Dialog, Layout, PaneCaret};
use crate::conflict::{BlockEdit, InnerLineEdit, WhitespaceMode};
use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindMatch {
    pub row: usize,
    pub column: usize,
    pub byte_range: Range<usize>,
    pub char_range: Range<usize>,
}

#[derive(Default)]
pub struct FindState {
    pub open: bool,
    pub query: String,
    pub case_sensitive: bool,
    pub focus_input: bool,
    pub active: Option<usize>,
    pub matches: Vec<FindMatch>,
}

impl Dialog {
    pub fn set_whitespace_mode(&mut self, mode: WhitespaceMode) {
        if self.whitespace == mode {
            return;
        }
        self.whitespace = mode;
        self.alternate_comparison = None;
        if self.show_base {
            self.rebuild_base_comparison();
        } else {
            self.update_comparison();
            if self.draft.is_some() {
                self.rebuild_draft_comparison();
            }
        }
        self.refresh_find_matches();
    }

    pub fn apply_inner_line(&mut self, edit: InnerLineEdit) {
        if self.show_base {
            return;
        }
        if self.draft.is_some() {
            self.apply_draft_block(BlockEdit {
                original: edit.result_span,
                replacement: edit.replacement,
                side: edit.side,
            });
            return;
        }
        if let Some(original) = edit.original_span.filter(|span| self.can_edit_block(span)) {
            self.apply_block(BlockEdit {
                original,
                replacement: edit.replacement,
                side: edit.side,
            });
            return;
        }
        self.begin_draft(0);
        self.apply_draft_block(BlockEdit {
            original: edit.result_span,
            replacement: edit.replacement,
            side: edit.side,
        });
    }

    pub fn open_find(&mut self) {
        self.find.open = true;
        self.find.focus_input = true;
        self.refresh_find_matches();
    }

    pub fn close_find(&mut self) {
        self.find.open = false;
        self.find.focus_input = false;
    }

    pub fn visible_columns(&self) -> &'static [usize] {
        let single_only = self.edits.is_empty()
            && self
                .review
                .as_ref()
                .is_some_and(|review| review.versions.iter().all(Option::is_none));
        if single_only {
            return &[2];
        }
        match self.layout {
            Layout::OursResult => &[0, 2],
            Layout::ThreeWay => &[0, 2, 1],
            Layout::ResultTheirs => &[2, 1],
            Layout::ResultBelow => &[0, 1, 2],
        }
    }

    pub fn refresh_find_matches(&mut self) {
        self.find.matches.clear();
        if self.find.query.is_empty() {
            self.find.active = None;
            return;
        }
        let Some(comparison) = self.draft_comparison.as_ref().or(self.comparison.as_ref()) else {
            self.find.active = None;
            return;
        };
        let columns = self.visible_columns();
        let query = &self.find.query;
        let case_sensitive = self.find.case_sensitive;
        for (row_index, row) in comparison.rows.iter().enumerate() {
            for &column in columns {
                let Some(line) = row.lines[column].as_ref() else {
                    continue;
                };
                let text = if column == 2 {
                    &comparison.result[line.span.clone()]
                } else {
                    &comparison.sources[column][line.span.clone()]
                };
                for (byte_range, char_range) in find_line_matches(text, query, case_sensitive) {
                    self.find.matches.push(FindMatch {
                        row: row_index,
                        column,
                        byte_range,
                        char_range,
                    });
                }
            }
        }
        self.find.active = if self.find.matches.is_empty() {
            None
        } else {
            Some(
                self.find
                    .active
                    .map_or(0, |index| index.min(self.find.matches.len() - 1)),
            )
        };
    }

    pub fn step_find_match(&mut self, forward: bool) {
        let count = self.find.matches.len();
        if count == 0 {
            self.find.active = None;
            return;
        }
        let next = match self.find.active {
            Some(index) if forward => (index + 1) % count,
            Some(index) => (index + count - 1) % count,
            None if forward => 0,
            None => count - 1,
        };
        self.find.active = Some(next);
        self.jump_to_active_find_match();
    }

    pub fn jump_to_active_find_match(&mut self) {
        let Some(active) = self.find.active else {
            return;
        };
        let Some(found) = self.find.matches.get(active).cloned() else {
            return;
        };
        self.jump_to_row = Some(found.row);
        self.pane_caret = Some(PaneCaret {
            column: found.column,
            row: found.row,
            character: found.char_range.start,
        });
        if let Some(comparison) = self.draft_comparison.as_ref().or(self.comparison.as_ref()) {
            if let Some(line) = comparison
                .rows
                .get(found.row)
                .and_then(|row| row.lines[found.column].as_ref())
            {
                self.cursor_position = Some((line.number, found.char_range.start + 1));
            }
        }
    }
}

pub(crate) fn find_line_matches(
    line: &str,
    query: &str,
    case_sensitive: bool,
) -> Vec<(Range<usize>, Range<usize>)> {
    if query.is_empty() || line.is_empty() {
        return Vec::new();
    }
    if case_sensitive {
        let mut results = Vec::new();
        let mut char_offsets: Option<Vec<(usize, usize)>> = None;
        for (start, matched) in line.match_indices(query) {
            let end = start + matched.len();
            let offsets = char_offsets.get_or_insert_with(|| {
                line.char_indices()
                    .enumerate()
                    .map(|(char_idx, (byte_idx, _))| (byte_idx, char_idx))
                    .chain(std::iter::once((line.len(), line.chars().count())))
                    .collect()
            });
            let char_start = offsets
                .binary_search_by_key(&start, |&(byte_idx, _)| byte_idx)
                .map(|idx| offsets[idx].1)
                .unwrap_or(0);
            let char_end = offsets
                .binary_search_by_key(&end, |&(byte_idx, _)| byte_idx)
                .map(|idx| offsets[idx].1)
                .unwrap_or(char_start);
            results.push((start..end, char_start..char_end));
        }
        return results;
    }

    let needle = query.to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    let mut lowered = String::with_capacity(line.len());
    let mut map: Vec<(usize, usize, usize, usize)> = Vec::new();
    for (char_idx, (byte_idx, ch)) in line.char_indices().enumerate() {
        let orig_end_byte = byte_idx + ch.len_utf8();
        let orig_end_char = char_idx + 1;
        for lower_ch in ch.to_lowercase() {
            let lower_start = lowered.len();
            lowered.push(lower_ch);
            map.push((lower_start, byte_idx, orig_end_byte, char_idx));
            let _ = orig_end_char;
        }
    }
    let total_chars = line.chars().count();
    let mut results = Vec::new();
    for (start, matched) in lowered.match_indices(&needle) {
        let end = start + matched.len();
        let start_idx = map.partition_point(|&(lower_start, _, _, _)| lower_start < start);
        let end_idx = map.partition_point(|&(lower_start, _, _, _)| lower_start < end);
        let Some(&(_, orig_start_byte, _, orig_start_char)) = map.get(start_idx) else {
            continue;
        };
        let (orig_end_byte, orig_end_char) =
            if let Some(&(_, next_byte, _, next_char)) = map.get(end_idx) {
                (next_byte, next_char)
            } else if let Some(&(_, _, last_end_byte, last_char)) = map.last() {
                (last_end_byte, (last_char + 1).min(total_chars))
            } else {
                continue;
            };
        if orig_start_byte < orig_end_byte {
            results.push((
                orig_start_byte..orig_end_byte,
                orig_start_char..orig_end_char,
            ));
        }
    }
    results
}
