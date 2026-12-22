use super::*;
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WhitespaceMode {
    #[default]
    Exact,
    IgnoreChange,
    IgnoreAll,
}

impl WhitespaceMode {
    pub fn normalize(self, line: &str) -> Cow<'_, str> {
        match self {
            Self::Exact => Cow::Borrowed(line),
            Self::IgnoreChange => {
                let trimmed = line.trim_end_matches(char::is_whitespace);
                let mut normalized = String::with_capacity(trimmed.len());
                let mut in_space = false;
                for ch in trimmed.chars() {
                    if ch.is_whitespace() {
                        if !in_space {
                            normalized.push(' ');
                            in_space = true;
                        }
                    } else {
                        normalized.push(ch);
                        in_space = false;
                    }
                }
                Cow::Owned(normalized)
            }
            Self::IgnoreAll => Cow::Owned(line.chars().filter(|ch| !ch.is_whitespace()).collect()),
        }
    }

    pub fn lines_equal(self, left: &str, right: &str) -> bool {
        match self {
            Self::Exact => left == right,
            Self::IgnoreChange | Self::IgnoreAll => self.normalize(left) == self.normalize(right),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InnerChange {
    pub side_bytes: Range<usize>,
    pub side_chars: Range<usize>,
    pub result_bytes: Range<usize>,
    pub result_chars: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InnerLineEdit {
    pub result_span: Range<usize>,
    pub original_span: Option<Range<usize>>,
    pub replacement: String,
    pub side: usize,
}

pub fn inner_line_changes(
    side: &str,
    result: &str,
    whitespace: WhitespaceMode,
) -> Vec<InnerChange> {
    if whitespace.lines_equal(side, result) {
        return Vec::new();
    }
    let side_chars: Vec<(usize, char)> = side.char_indices().collect();
    let result_chars: Vec<(usize, char)> = result.char_indices().collect();
    let side_len = side_chars.len();
    let result_len = result_chars.len();

    let byte_at = |chars: &[(usize, char)], total_bytes: usize, index: usize| -> usize {
        chars.get(index).map_or(total_bytes, |&(byte, _)| byte)
    };

    let prefix = side_chars
        .iter()
        .zip(&result_chars)
        .take_while(|((_, a), (_, b))| a == b)
        .count();
    let suffix = side_chars[prefix..]
        .iter()
        .rev()
        .zip(result_chars[prefix..].iter().rev())
        .take_while(|((_, a), (_, b))| a == b)
        .count();

    let a_end = side_len - suffix;
    let b_end = result_len - suffix;
    let a = &side_chars[prefix..a_end];
    let b = &result_chars[prefix..b_end];

    let mut raw: Vec<InnerChange> = Vec::new();
    let width = b.len() + 1;
    let cells = (a.len() + 1).saturating_mul(width);
    const MAX_CELLS: usize = 250_000;

    if a.is_empty() || b.is_empty() || cells > MAX_CELLS {
        raw.push(InnerChange {
            side_bytes: byte_at(&side_chars, side.len(), prefix)
                ..byte_at(&side_chars, side.len(), a_end),
            side_chars: prefix..a_end,
            result_bytes: byte_at(&result_chars, result.len(), prefix)
                ..byte_at(&result_chars, result.len(), b_end),
            result_chars: prefix..b_end,
        });
    } else {
        let mut cost = vec![0_u32; cells];
        for i in (0..=a.len()).rev() {
            for j in (0..=b.len()).rev() {
                let k = i * width + j;
                cost[k] = match (a.get(i), b.get(j)) {
                    (Some((_, x)), Some((_, y))) if x == y => cost[k + width + 1],
                    (Some(_), Some(_)) => {
                        1 + cost[k + width + 1].min(cost[k + width]).min(cost[k + 1])
                    }
                    (None, _) => (b.len() - j) as u32,
                    (_, None) => (a.len() - i) as u32,
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        let mut active: Option<(usize, usize)> = None;
        let flush = |active: &mut Option<(usize, usize)>,
                     i: usize,
                     j: usize,
                     out: &mut Vec<InnerChange>| {
            if let Some((start_i, start_j)) = active.take() {
                let sc_start = prefix + start_i;
                let sc_end = prefix + i;
                let rc_start = prefix + start_j;
                let rc_end = prefix + j;
                out.push(InnerChange {
                    side_bytes: byte_at(&side_chars, side.len(), sc_start)
                        ..byte_at(&side_chars, side.len(), sc_end),
                    side_chars: sc_start..sc_end,
                    result_bytes: byte_at(&result_chars, result.len(), rc_start)
                        ..byte_at(&result_chars, result.len(), rc_end),
                    result_chars: rc_start..rc_end,
                });
            }
        };
        while i < a.len() || j < b.len() {
            let k = i * width + j;
            let both = i < a.len() && j < b.len();
            let equal = both && a[i].1 == b[j].1;
            if equal {
                flush(&mut active, i, j, &mut raw);
                i += 1;
                j += 1;
            } else {
                active.get_or_insert((i, j));
                let paired = both && cost[k] == 1 + cost[k + width + 1];
                let take_a = paired || (i < a.len() && cost[k] == 1 + cost[k + width]);
                let take_b = paired || !take_a;
                i += usize::from(take_a);
                j += usize::from(take_b);
            }
        }
        flush(&mut active, i, j, &mut raw);
    }

    if whitespace == WhitespaceMode::Exact {
        raw
    } else {
        raw.into_iter()
            .filter(|change| {
                !whitespace.lines_equal(
                    &side[change.side_bytes.clone()],
                    &result[change.result_bytes.clone()],
                )
            })
            .collect()
    }
}

impl Comparison {
    pub fn inner_line_changes(&self, row: usize, side: usize) -> Vec<InnerChange> {
        let Some(row) = self.rows.get(row) else {
            return Vec::new();
        };
        if row.marker || side >= 2 || row.changes[side] != Some(LineChange::Replaced) {
            return Vec::new();
        }
        let (Some(side_line), Some(result_line)) = (&row.lines[side], &row.lines[2]) else {
            return Vec::new();
        };
        inner_line_changes(
            &self.sources[side][side_line.span.clone()],
            &self.result[result_line.span.clone()],
            self.whitespace,
        )
    }

    pub fn between_sides_inner_changes(&self, row: usize) -> Vec<InnerChange> {
        let Some(row) = self.rows.get(row) else {
            return Vec::new();
        };
        if self.between_sides(row) != Some(LineChange::Replaced) {
            return Vec::new();
        }
        let (Some(left), Some(right)) = (&row.lines[0], &row.lines[1]) else {
            return Vec::new();
        };
        inner_line_changes(
            &self.sources[0][left.span.clone()],
            &self.sources[1][right.span.clone()],
            self.whitespace,
        )
    }

    pub fn inner_line_edit(
        &self,
        row_index: usize,
        side: usize,
        change: &InnerChange,
    ) -> Option<InnerLineEdit> {
        if side >= 2 {
            return None;
        }
        let row = self.rows.get(row_index)?;
        if row.marker {
            return None;
        }
        let side_line = row.lines[side].as_ref()?;
        let result_line = row.lines[2].as_ref()?;
        let result_span = result_line.span.start + change.result_bytes.start
            ..result_line.span.start + change.result_bytes.end;
        let side_span = side_line.span.start + change.side_bytes.start
            ..side_line.span.start + change.side_bytes.end;
        let replacement = self.sources[side].get(side_span)?.to_owned();
        if self.result.get(result_span.clone())? == replacement {
            return None;
        }
        let original_span = if row.conflict.is_none() {
            self.original_span(&result_span)
        } else {
            None
        };
        Some(InnerLineEdit {
            result_span,
            original_span,
            replacement,
            side,
        })
    }
}
