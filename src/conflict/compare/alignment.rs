use crate::conflict::*;

impl Comparison {
    pub fn block_target(&self, run: &Connector) -> Option<Range<usize>> {
        if run.conflict.is_some() {
            return None;
        }
        let rows = &self.rows[run.rows.clone()];
        let start = rows.first()?.result_offset;
        let end = rows.last()?.lines[2]
            .as_ref()
            .map_or(start, |line| line_end(&self.result, line));
        let (context, offset) = self
            .original_context
            .iter()
            .find(|(context, _)| context.start <= start && end <= context.end)?;
        Some(offset + start - context.start..offset + end - context.start)
    }

    pub fn block_edit(
        &self,
        run: &Connector,
        side: usize,
        original: &str,
        target: Range<usize>,
    ) -> Option<BlockEdit> {
        let rows = &self.rows[run.rows.clone()];
        let source = &self.sources[side];
        let mut replacement = match rows.first()?.lines[side].as_ref() {
            Some(first) => {
                let last = rows.last()?.lines[side].as_ref()?;
                source[first.span.start..line_end(source, last)].replace("\r\n", "\n")
            }
            None => String::new(),
        };
        let crlf = original
            .split_once('\n')
            .is_some_and(|(first, _)| first.ends_with('\r'));
        if !replacement.is_empty() && !replacement.ends_with('\n') && target.end < original.len() {
            replacement.push('\n');
        }
        if target.is_empty()
            && target.start == original.len()
            && original
                .as_bytes()
                .last()
                .is_some_and(|&byte| byte != b'\n')
            && !replacement.is_empty()
        {
            replacement.insert(0, '\n');
        }
        if crlf {
            replacement = replacement.replace('\n', "\r\n");
        }
        (original[target.clone()] != replacement).then_some(BlockEdit {
            original: target,
            replacement,
            side,
        })
    }

    pub fn between_sides(&self, row: &CompareRow) -> Option<LineChange> {
        match (&row.lines[0], &row.lines[1]) {
            (Some(left), Some(right)) => (self.sources[0][left.span.clone()]
                != self.sources[1][right.span.clone()])
            .then_some(LineChange::Replaced),
            (Some(_), None) => Some(LineChange::Removed),
            (None, Some(_)) => Some(LineChange::Added),
            (None, None) => None,
        }
    }
}

pub(super) fn line_end(text: &str, line: &CompareLine) -> usize {
    let tail = &text[line.span.end..];
    line.span.end
        + if tail.starts_with("\r\n") {
            2
        } else {
            usize::from(tail.starts_with('\n'))
        }
}

pub(in crate::conflict) fn numbered_lines(text: &str) -> Vec<CompareLine> {
    let mut offset = 0;
    text.split_inclusive('\n')
        .enumerate()
        .map(|(index, text)| {
            let start = offset;
            offset += text.len();
            CompareLine {
                number: index + 1,
                span: start..start + text.trim_end_matches(['\r', '\n']).len(),
            }
        })
        .collect()
}

pub(super) struct SideAlignment {
    pub(super) paired: Vec<Option<(usize, bool)>>,
    pub(super) removed: Vec<Range<usize>>,
}

impl SideAlignment {
    pub(super) fn new(source: &[&str], result: &[&str]) -> Self {
        let mut diff = Self {
            paired: vec![None; result.len()],
            removed: vec![0..0; result.len() + 1],
        };
        let (mut old, mut new) = (0, 0);
        let anchors = matching_lines(source, result);
        for (left, right) in anchors.into_iter().chain([(source.len(), result.len())]) {
            let replacements = (left - old).min(right - new);
            for index in 0..replacements {
                diff.paired[new + index] = Some((old + index, false));
            }
            diff.removed[new + replacements] = old + replacements..left;
            if right < result.len() {
                diff.paired[right] = Some((left, true));
            }
            old = left + 1;
            new = right + 1;
        }
        diff
    }
}

// Unique lines anchor large regions. Small gaps also match repeated lines
// through a bounded LCS, so isolated insertions do not shift later rows.
pub(in crate::conflict) fn matching_lines(source: &[&str], result: &[&str]) -> Vec<(usize, usize)> {
    use std::collections::HashMap;
    let mut positions = HashMap::new();
    for (index, &text) in source.iter().enumerate() {
        positions
            .entry(text)
            .and_modify(|entry: &mut (Option<usize>, Option<usize>, bool)| entry.0 = None)
            .or_insert((Some(index), None, false));
    }
    for (index, &text) in result.iter().enumerate() {
        if let Some((_, position, duplicate)) = positions.get_mut(text) {
            *duplicate |= position.replace(index).is_some();
        }
    }
    let mut candidates = Vec::new();
    let mut ends: Vec<usize> = Vec::new();
    for (left, text) in source.iter().enumerate() {
        if let Some((Some(unique), Some(right), false)) = positions.get(text).copied() {
            if unique == left {
                let slot = ends.partition_point(|&index| {
                    let (_, end, _): (usize, usize, Option<usize>) = candidates[index];
                    end < right
                });
                let previous = slot.checked_sub(1).map(|index| ends[index]);
                let candidate = candidates.len();
                candidates.push((left, right, previous));
                if slot == ends.len() {
                    ends.push(candidate);
                } else {
                    ends[slot] = candidate;
                }
            }
        }
    }
    let mut anchors = Vec::new();
    let mut current = ends.last().copied();
    while let Some(index) = current {
        let (left, right, previous) = candidates[index];
        anchors.push((left, right));
        current = previous;
    }
    let mut matched = Vec::new();
    let mut budget = 1_000_000;
    let (mut old, mut new) = (0, 0);
    for (left, right) in anchors
        .into_iter()
        .rev()
        .chain([(source.len(), result.len())])
    {
        match_gap(
            source,
            result,
            old..left,
            new..right,
            &mut matched,
            &mut budget,
        );
        if left < source.len() {
            matched.push((left, right));
        }
        old = left + 1;
        new = right + 1;
    }
    matched
}

fn match_gap(
    source: &[&str],
    result: &[&str],
    mut old: Range<usize>,
    mut new: Range<usize>,
    matched: &mut Vec<(usize, usize)>,
    budget: &mut usize,
) {
    while !old.is_empty() && !new.is_empty() && source[old.start] == result[new.start] {
        matched.push((old.start, new.start));
        old.start += 1;
        new.start += 1;
    }
    let mut suffix = 0;
    while !old.is_empty() && !new.is_empty() && source[old.end - 1] == result[new.end - 1] {
        old.end -= 1;
        new.end -= 1;
        suffix += 1;
    }
    let stride = new.len() + 1;
    let cells = (old.len() + 1).saturating_mul(stride);
    if !old.is_empty() && !new.is_empty() && cells <= (*budget).min(65_536) {
        *budget -= cells;
        let mut lengths = vec![0_u32; cells];
        for left in (0..old.len()).rev() {
            for right in (0..new.len()).rev() {
                let cell = left * stride + right;
                lengths[cell] = if source[old.start + left] == result[new.start + right] {
                    lengths[cell + stride + 1] + 1
                } else {
                    lengths[cell + 1].max(lengths[cell + stride])
                };
            }
        }
        let (mut left, mut right) = (0, 0);
        while left < old.len() && right < new.len() {
            let cell = left * stride + right;
            if source[old.start + left] == result[new.start + right] {
                matched.push((old.start + left, new.start + right));
                left += 1;
                right += 1;
            } else if lengths[cell + stride] >= lengths[cell + 1] {
                left += 1;
            } else {
                right += 1;
            }
        }
    }
    matched.extend((0..suffix).map(|index| (old.end + index, new.end + index)));
}
