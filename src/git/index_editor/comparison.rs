use super::Version;
use crate::diff::matching::SideAlignment;
use std::ops::Range;

pub(crate) struct Row {
    pub lines: [Option<usize>; 3],
    pub changed: [bool; 2],
}

pub(crate) struct Block {
    /// 0 is HEAD → Index, 1 is Index → Working Tree.
    pub pair: usize,
    pub rows: Range<usize>,
}

pub(crate) struct Comparison {
    pub rows: Vec<Row>,
    pub blocks: Vec<Block>,
    pub max_columns: [usize; 3],
}

impl Comparison {
    pub(super) fn new(sides: [&Version; 3]) -> Self {
        let max_columns = sides.map(|side| {
            side.lines()
                .iter()
                .map(|line| {
                    line.chars()
                        .map(|ch| match ch {
                            '\t' => 4,
                            ch if ch.is_ascii() => 1,
                            _ => 2,
                        })
                        .sum()
                })
                .max()
                .unwrap_or(0)
        });
        let [head, index, worktree] =
            sides.map(|side| side.lines().iter().map(String::as_str).collect::<Vec<_>>());
        let valid = [0, 2].map(|outer| {
            !matches!(sides[1], Version::Unsupported)
                && !matches!(sides[outer], Version::Unsupported)
        });
        let left = SideAlignment::new(&head, &index);
        let right = SideAlignment::new(&worktree, &index);
        let mut rows = Vec::new();
        for line in 0..=index.len() {
            let before = [&left.removed[line], &right.removed[line]];
            for gap in 0..before[0].len().max(before[1].len()) {
                let outer = before.map(|range| (gap < range.len()).then_some(range.start + gap));
                rows.push(Row {
                    lines: [outer[0], None, outer[1]],
                    changed: [
                        valid[0] && outer[0].is_some(),
                        valid[1] && outer[1].is_some(),
                    ],
                });
            }
            if line < index.len() {
                let paired = [left.paired[line], right.paired[line]];
                rows.push(Row {
                    lines: [
                        paired[0].map(|(line, _)| line),
                        Some(line),
                        paired[1].map(|(line, _)| line),
                    ],
                    changed: [0, 1]
                        .map(|pair| valid[pair] && !paired[pair].is_some_and(|(_, equal)| equal)),
                });
            }
        }
        let mut blocks = Vec::new();
        for pair in 0..2 {
            let mut start = None;
            for (row, changed) in rows
                .iter()
                .map(|row| row.changed[pair])
                .chain([false])
                .enumerate()
            {
                if changed {
                    start.get_or_insert(row);
                } else if let Some(first) = start.take() {
                    blocks.push(Block {
                        pair,
                        rows: first..row,
                    });
                }
            }
        }
        blocks.sort_by_key(|block| (block.rows.start, block.pair));
        Self {
            rows,
            blocks,
            max_columns,
        }
    }
}
