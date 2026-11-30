//! conflict compare implementation.
use super::*;

impl Review {
    pub fn blocks(&self) -> &[Conflict] {
        if self.merge_snapshot.is_some() {
            &self.recovered_conflicts
        } else {
            &self.conflicts
        }
    }

    pub fn has_recovered_conflicts(&self) -> bool {
        self.merge_snapshot.is_some()
    }

    pub fn conflict_sides(&self, index: usize) -> Option<[&str; 2]> {
        let source = self.merge_snapshot.as_deref().or(self.text.as_deref())?;
        let block = self.blocks().get(index)?;
        Some([&source[block.ours.clone()], &source[block.theirs.clone()]])
    }

    pub fn can_stage(&self, text: &str) -> bool {
        text.len() <= LIMIT
            && !text.contains('\0')
            && parse(text, self.marker_size).is_ok_and(|conflicts| conflicts.is_empty())
    }

    pub fn compare_draft(&self, text: &str, sources: [&str; 2]) -> Comparison {
        let conflicts = parse(text, self.marker_size).unwrap_or_default();
        Comparison::new(
            text,
            &conflicts,
            &vec![None; conflicts.len()],
            sources.map(Some),
            &[],
        )
    }

    pub fn draft_conflict_edit(
        &self,
        text: &str,
        index: usize,
        side: usize,
        both: bool,
    ) -> Option<BlockEdit> {
        let conflicts = parse(text, self.marker_size).ok()?;
        let block = conflicts.get(index)?;
        let sides = [&text[block.ours.clone()], &text[block.theirs.clone()]];
        Some(BlockEdit {
            original: block.span.clone(),
            replacement: take_sides(sides, side, both),
            side,
        })
    }
}

pub fn take_sides(sides: [&str; 2], side: usize, both: bool) -> String {
    if both {
        [sides[side], sides[1 - side]].concat()
    } else {
        sides[side].to_owned()
    }
}

pub(super) fn project_conflicts(
    snapshot: &str,
    conflicts: &[Conflict],
    text: &str,
) -> Vec<Conflict> {
    if conflicts.is_empty() {
        return Vec::new();
    }
    let source_lines = numbered_lines(snapshot);
    let result_lines = numbered_lines(text);
    let source: Vec<_> = source_lines
        .iter()
        .map(|line| &snapshot[line.span.clone()])
        .collect();
    let result: Vec<_> = result_lines
        .iter()
        .map(|line| &text[line.span.clone()])
        .collect();
    let matches = matching_lines(&source, &result);
    let mut projected: Vec<Conflict> = Vec::new();
    for conflict in conflicts {
        let start = source_lines.partition_point(|line| line.span.start < conflict.span.start);
        let end = source_lines.partition_point(|line| line.span.start < conflict.span.end);
        let before = matches.partition_point(|&(source, _)| source < start);
        let after = matches.partition_point(|&(source, _)| source < end);
        let first = before
            .checked_sub(1)
            .map_or(0, |index| matches[index].1 + 1);
        let last = matches
            .get(after)
            .map_or(result_lines.len(), |&(_, index)| index);
        let offset = |line: usize| {
            result_lines
                .get(line)
                .map_or(text.len(), |line| line.span.start)
        };
        let span = offset(first)..offset(last);
        if projected
            .last()
            .is_none_or(|previous| previous.span.end <= span.start && previous.span != span)
        {
            projected.push(Conflict {
                span,
                ours: conflict.ours.clone(),
                theirs: conflict.theirs.clone(),
            });
        }
    }
    projected
}

impl Comparison {
    pub fn result_offset_at(&self, row: usize) -> usize {
        self.rows
            .get(row)
            .map_or(self.result.len(), |row| row.result_offset)
    }

    pub fn rows_for_result_span(&self, span: &Range<usize>) -> Range<usize> {
        let boundary = |offset| self.rows.partition_point(|row| row.result_offset < offset);
        boundary(span.start)..boundary(span.end)
    }

    pub fn new(
        text: &str,
        conflicts: &[Conflict],
        edits: &[Option<String>],
        versions: [Option<&str>; 2],
        block_edits: &[BlockEdit],
    ) -> Self {
        let sources = std::array::from_fn(|side| {
            versions[side].map(str::to_owned).unwrap_or_else(|| {
                let mut source = String::new();
                let mut end = 0;
                for block in conflicts {
                    source.push_str(&text[end..block.span.start]);
                    let range = if side == 0 {
                        &block.ours
                    } else {
                        &block.theirs
                    };
                    source.push_str(&text[range.clone()]);
                    end = block.span.end;
                }
                source.push_str(&text[end..]);
                source
            })
        });

        let mut result = String::with_capacity(text.len());
        let mut blocks = Vec::with_capacity(conflicts.len());
        let mut excluded = Vec::new();
        let mut applied = Vec::with_capacity(block_edits.len());
        let mut original_context = Vec::new();
        let mut patches = block_edits.iter().peekable();
        let mut append_context = |result: &mut String, mut start: usize, end: usize| {
            while let Some(patch) = patches.next_if(|patch| patch.original.end <= end) {
                let context_start = result.len();
                result.push_str(&text[start..patch.original.start]);
                original_context.push((context_start..result.len(), start));
                let applied_start = result.len();
                result.push_str(&patch.replacement);
                applied.push(applied_start..result.len());
                start = patch.original.end;
            }
            let context_start = result.len();
            result.push_str(&text[start..end]);
            original_context.push((context_start..result.len(), start));
        };
        let mut end = 0;
        for (id, (block, edit)) in conflicts.iter().zip(edits).enumerate() {
            append_context(&mut result, end, block.span.start);
            let start = result.len();
            if let Some(edit) = edit {
                result.push_str(edit);
            } else {
                result.push_str(&text[block.span.clone()]);
                // Keep marker rows in the editor and its line numbers, outside content comparison.
                excluded.extend([
                    start..start + block.ours.start - block.span.start,
                    start + block.ours.end - block.span.start
                        ..start + block.theirs.start - block.span.start,
                    start + block.theirs.end - block.span.start..result.len(),
                ]);
            }
            blocks.push((start..result.len(), id));
            end = block.span.end;
        }
        append_context(&mut result, end, text.len());

        let source_lines = sources.each_ref().map(|source| numbered_lines(source));
        let result_lines = numbered_lines(&result);
        let mut excluded = excluded.iter().peekable();
        let mut result_blocks = blocks.iter().peekable();
        let mut included = Vec::new();
        let mut row_info = Vec::with_capacity(result_lines.len());
        for (index, line) in result_lines.iter().enumerate() {
            let start = line.span.start;
            while excluded.peek().is_some_and(|span| span.end <= start) {
                excluded.next();
            }
            while result_blocks
                .peek()
                .is_some_and(|(span, _)| span.end <= start)
            {
                result_blocks.next();
            }
            let marker = excluded.peek().is_some_and(|span| span.contains(&start));
            let block = result_blocks
                .peek()
                .filter(|(span, _)| span.contains(&start))
                .map(|(_, id)| *id);
            row_info.push((start, marker, block));
            if !marker {
                included.push(index);
            }
        }

        let result_text: Vec<_> = included
            .iter()
            .map(|&index| &result[result_lines[index].span.clone()])
            .collect();
        let alignments: [SideAlignment; 2] = std::array::from_fn(|side| {
            let source: Vec<_> = source_lines[side]
                .iter()
                .map(|line| &sources[side][line.span.clone()])
                .collect();
            SideAlignment::new(&source, &result_text)
        });
        let mut source_lines =
            source_lines.map(|lines| lines.into_iter().map(Some).collect::<Vec<_>>());
        let mut rows = Vec::with_capacity(result_lines.len());
        let mut conflict_rows = vec![0..0; blocks.len()];
        let mut block_starts = blocks.iter().peekable();
        let mut content_index = 0;
        for item in result_lines
            .into_iter()
            .zip(row_info)
            .map(Some)
            .chain(std::iter::once(None))
        {
            let (start, marker, block) = item
                .as_ref()
                .map_or((result.len(), false, None), |(_, info)| *info);
            let mut empty_block = None;
            while let Some((span, id)) = block_starts.next_if(|(span, _)| span.start <= start) {
                conflict_rows[*id] = rows.len()..rows.len();
                if span.is_empty() && span.start == start {
                    empty_block = Some(*id);
                }
            }
            if !marker {
                let [mut ours, mut theirs] = alignments
                    .each_ref()
                    .map(|side| side.removed[content_index].clone());
                while !ours.is_empty() || !theirs.is_empty() {
                    let lines = [
                        ours.next().and_then(|index| source_lines[0][index].take()),
                        theirs
                            .next()
                            .and_then(|index| source_lines[1][index].take()),
                        None,
                    ];
                    let changes = std::array::from_fn(|side| {
                        lines[side].as_ref().map(|_| LineChange::Removed)
                    });
                    rows.push(CompareRow {
                        lines,
                        conflict: block.or(empty_block),
                        marker: false,
                        changes,
                        result_offset: start,
                    });
                }
            }
            if let Some((line, _)) = item {
                let mut changes = [None; 2];
                let [ours, theirs] = std::array::from_fn(|side| {
                    if marker {
                        return None;
                    }
                    match alignments[side].paired[content_index] {
                        Some((index, same)) => {
                            changes[side] = (!same).then_some(LineChange::Replaced);
                            source_lines[side][index].take()
                        }
                        None => {
                            changes[side] = Some(LineChange::Added);
                            None
                        }
                    }
                });
                rows.push(CompareRow {
                    lines: [ours, theirs, Some(line)],
                    conflict: block,
                    marker,
                    changes,
                    result_offset: start,
                });
                content_index += usize::from(!marker);
            }
            if let Some(id) = block.or(empty_block) {
                conflict_rows[id].end = rows.len();
            }
        }
        let change_ranges = std::array::from_fn(|view| {
            let mut ranges: Vec<Range<usize>> = Vec::new();
            let mut previous = None;
            for (index, row) in rows.iter().enumerate() {
                let changed = row.marker
                    || match view {
                        0 | 1 => row.changes[view].is_some(),
                        _ => row.changes.iter().any(Option::is_some),
                    };
                // Do not split a conflict at an unchanged row between its marker lines.
                let group = row.conflict.map(Some).or_else(|| changed.then_some(None));
                if group.is_some() {
                    if group == previous {
                        if let Some(range) = ranges.last_mut() {
                            range.end = index + 1;
                        }
                    } else {
                        ranges.push(index..index + 1);
                    }
                }
                previous = group;
            }
            ranges
        });
        let applied_rows = applied
            .into_iter()
            .map(|range| {
                let start = rows.partition_point(|row| row.result_offset < range.start);
                let end = rows.partition_point(|row| row.result_offset < range.end);
                start..end
            })
            .collect();
        let mut result_row_boundaries = Vec::with_capacity(rows.len() + 1);
        result_row_boundaries.push(0);
        for row in &rows {
            let next = result_row_boundaries.last().copied().unwrap_or_default()
                + usize::from(row.lines[2].is_some());
            result_row_boundaries.push(next);
        }
        let mut comparison = Self {
            rows,
            result_row_boundaries,
            conflict_rows,
            conflict_spans: blocks.into_iter().map(|(span, _)| span).collect(),
            change_ranges,
            sources,
            result,
            connectors: Default::default(),
            applied_rows,
            original_context,
        };
        comparison.connectors = std::array::from_fn(|pair| {
            let mut runs: Vec<Connector> = Vec::new();
            for (index, row) in comparison.rows.iter().enumerate() {
                let change = if pair < 2 {
                    row.changes[pair]
                } else {
                    comparison.between_sides(row)
                };
                if let Some(change) = change {
                    if let Some(last) = runs.last_mut().filter(|run| {
                        run.change == change
                            && run.rows.end == index
                            && run.conflict == row.conflict
                    }) {
                        last.rows.end += 1;
                    } else {
                        runs.push(Connector {
                            rows: index..index + 1,
                            change,
                            conflict: row.conflict,
                        });
                    }
                }
            }
            runs
        });
        comparison
    }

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

fn line_end(text: &str, line: &CompareLine) -> usize {
    let tail = &text[line.span.end..];
    line.span.end
        + if tail.starts_with("\r\n") {
            2
        } else {
            usize::from(tail.starts_with('\n'))
        }
}

fn numbered_lines(text: &str) -> Vec<CompareLine> {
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

struct SideAlignment {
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
fn matching_lines(source: &[&str], result: &[&str]) -> Vec<(usize, usize)> {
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
