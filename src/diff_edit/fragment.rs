use super::{is_banner, Area, DiffEdit};
use crate::diff::{hunk_ranges, parse_unified_diff};
use crate::models::DiffLine;
use crate::models::DiffLineKind::{Added, Context, Header, Hunk, Removed};
use std::ops::Range;

#[derive(Clone, Debug)]
pub struct Fragment {
    pub line: usize,
    /// Unicode scalar offsets, as returned by the text layout.
    pub chars: Range<usize>,
}

pub fn fragment_blocker(
    lines: &[DiffLine],
    selection: &Fragment,
    edit: DiffEdit,
) -> Result<usize, &'static str> {
    let index = selection.line;
    let line = lines.get(index).ok_or("Select a changed text fragment.")?;
    let start = lines[..index]
        .iter()
        .rposition(|line| is_banner(line).is_some())
        .ok_or("Select a changed text fragment.")?;
    let area = is_banner(&lines[start]);
    match (area, edit) {
        (Some(Area::Staged), DiffEdit::Unstage)
        | (Some(Area::Worktree | Area::Untracked), DiffEdit::Stage | DiffEdit::Discard) => {}
        _ => return Err("Select a fragment from the diff section for this action."),
    }
    if lines[start + 1..index].iter().any(|line| {
        line.kind == Header
            && (line.text.starts_with("index ") || line.text.contains(" mode "))
            && matches!(line.text.rsplit(' ').next(), Some("120000" | "160000"))
    }) {
        return Err("Fragment edits are unavailable for symbolic links and submodules.");
    }
    if !matches!(line.kind, Added | Removed)
        || selection.chars.is_empty()
        || selection.chars.end > line.text.chars().count()
    {
        return Err("Select a changed text fragment.");
    }
    (start..index)
        .rev()
        .find(|&i| lines[i].kind == Hunk)
        .ok_or("Select a changed text fragment.")
}

pub fn fragment_patch(
    path: &str,
    diff: &str,
    selection: &Fragment,
    edit: DiffEdit,
) -> Result<String, String> {
    let lines = parse_unified_diff(diff);
    let hunk = fragment_blocker(&lines, selection, edit)?;
    let index = selection.line;
    let line = &lines[index];
    let raw: Vec<_> = diff.split_terminator('\n').collect();
    let no_newline = |i: usize| {
        raw.get(i + 1)
            .is_some_and(|line| line.starts_with("\\ No newline"))
    };
    let is_change =
        |i: usize| matches!(lines[i].kind, Added | Removed) || raw[i].starts_with("\\ No newline");
    let block_start = (hunk + 1..index)
        .rev()
        .take_while(|&i| is_change(i))
        .last()
        .unwrap_or(index);
    let block_end = (index + 1..lines.len())
        .find(|&i| !is_change(i))
        .unwrap_or(lines.len());
    let rank = (block_start..index)
        .filter(|&i| lines[i].kind == line.kind)
        .count();
    let counterpart = (block_start..block_end)
        .filter(|&i| matches!(lines[i].kind, Added | Removed) && lines[i].kind != line.kind)
        .nth(rank);
    let (old, new) = if line.kind == Removed {
        (Some(index), counterpart)
    } else {
        (counterpart, Some(index))
    };
    let reverse = edit != DiffEdit::Stage;
    let (source, other, source_kind) = if reverse {
        (new, old, Added)
    } else {
        (old, new, Removed)
    };
    let raw_text = |i: usize| &raw[i][1..];
    let source_text = source.map(raw_text).unwrap_or_default();
    let display = |i: Option<usize>| i.map(|i| lines[i].text.as_str()).unwrap_or_default();
    let mut result = splice(
        display(source),
        display(other),
        source == Some(index),
        &selection.chars,
    )?;
    if source
        .or(other)
        .is_some_and(|i| raw_text(i).ends_with('\r'))
    {
        result.push('\r');
    }
    let (old_range, new_range) =
        hunk_ranges(&lines[hunk].text).ok_or("Could not read the hunk header.")?;
    let (start, count) = if reverse { new_range } else { old_range };
    let insertion = (block_start..block_end)
        .rfind(|&i| lines[i].kind == source_kind)
        .map_or(block_start, |i| i + 1);
    let before = (hunk + 1..source.unwrap_or(insertion))
        .filter(|&i| lines[i].kind == Context || lines[i].kind == source_kind)
        .count() as u32;
    let position = super::cursor(start, count) + before;
    let source_terminated = source.is_none_or(|i| !no_newline(i));
    let result_terminated = source.or(other).is_none_or(|i| !no_newline(i));
    let missing = if reverse {
        lines
            .get(hunk - 1)
            .is_some_and(|line| line.text == "+++ /dev/null")
    } else {
        hunk >= 2 && lines[hunk - 2].text == "--- /dev/null"
    };
    // Generate a forward patch for staging and a reverse-applicable patch for
    // unstaging/discarding, following the existing Git apply pipeline.
    let left = super::untracked::quote_git_path(&format!("a/{path}"));
    let right = super::untracked::quote_git_path(&format!("b/{path}"));
    let mut patch = format!("diff --git {left} {right}\n");
    if missing && reverse {
        let mode = lines[..hunk]
            .iter()
            .rev()
            .find_map(|line| line.text.strip_prefix("deleted file mode "))
            .unwrap_or("100644");
        patch.push_str(&format!(
            "deleted file mode {mode}\n--- {left}\n+++ /dev/null\n"
        ));
    } else if missing {
        patch.push_str(&format!(
            "new file mode 100644\n--- /dev/null\n+++ {right}\n"
        ));
    } else {
        patch.push_str(&format!("--- {left}\n+++ {right}\n"));
    }
    if source.is_none() {
        let is_source_row = |i: usize| lines[i].kind == Context || lines[i].kind == source_kind;
        if let Some(previous) = (hunk + 1..insertion).rfind(|&i| is_source_row(i)) {
            if no_newline(previous) {
                let position = position - 1;
                let previous_text = raw_text(previous);
                if reverse {
                    patch.push_str(&format!("@@ -{position},2 +{position},1 @@\n"));
                    push_row(&mut patch, '-', previous_text, true);
                    push_row(&mut patch, '-', &result, result_terminated);
                    push_row(&mut patch, '+', previous_text, false);
                } else {
                    patch.push_str(&format!("@@ -{position},1 +{position},2 @@\n"));
                    push_row(&mut patch, '-', previous_text, false);
                    push_row(&mut patch, '+', previous_text, true);
                    push_row(&mut patch, '+', &result, result_terminated);
                }
                return Ok(patch);
            }
        }
    }
    let source_range = if source.is_some() {
        format!("{position},1")
    } else {
        format!("{},0", position.saturating_sub(1))
    };
    let target_range = format!("{position},1");
    let mut source_row = String::new();
    if source.is_some() {
        push_row(
            &mut source_row,
            if reverse { '+' } else { '-' },
            source_text,
            source_terminated,
        );
    }
    let mut result_row = String::new();
    push_row(
        &mut result_row,
        if reverse { '-' } else { '+' },
        &result,
        result_terminated,
    );
    if reverse {
        patch.push_str(&format!(
            "@@ -{target_range} +{source_range} @@\n{result_row}{source_row}"
        ));
    } else {
        patch.push_str(&format!(
            "@@ -{source_range} +{target_range} @@\n{source_row}{result_row}"
        ));
    }
    Ok(patch)
}

pub fn untracked_replacement(diff: &str, selection: &Fragment) -> Result<(String, String), String> {
    let lines = parse_unified_diff(diff);
    let hunk = fragment_blocker(&lines, selection, DiffEdit::Discard)?;
    let mut expected = String::new();
    let mut replacement = String::new();
    let mut rows = diff
        .split_terminator('\n')
        .enumerate()
        .skip(hunk + 1)
        .peekable();
    while let Some((index, row)) = rows.next() {
        let text = row
            .strip_prefix('+')
            .ok_or("Could not read the untracked file preview.")?;
        let terminated = !rows
            .peek()
            .is_some_and(|(_, next)| next.starts_with("\\ No newline"));
        let display = if terminated {
            text.strip_suffix('\r').unwrap_or(text)
        } else {
            text
        };
        expected.push_str(text);
        if index == selection.line {
            replacement.extend(
                display
                    .chars()
                    .enumerate()
                    .filter_map(|(i, c)| (!selection.chars.contains(&i)).then_some(c)),
            );
            replacement.push_str(&text[display.len()..]);
        } else {
            replacement.push_str(text);
        }
        if terminated {
            expected.push('\n');
            replacement.push('\n');
        } else {
            rows.next();
        }
    }
    Ok((expected, replacement))
}

fn push_row(patch: &mut String, prefix: char, text: &str, terminated: bool) {
    patch.push(prefix);
    patch.push_str(text);
    patch.push('\n');
    if !terminated {
        patch.push_str("\\ No newline at end of file\n");
    }
}

fn splice(
    source: &str,
    other: &str,
    select_source: bool,
    selection: &Range<usize>,
) -> Result<String, String> {
    let source: Vec<_> = source.chars().collect();
    let other: Vec<_> = other.chars().collect();
    let prefix = source
        .iter()
        .zip(&other)
        .take_while(|(a, b)| a == b)
        .count();
    let suffix = source[prefix..]
        .iter()
        .rev()
        .zip(other[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let a = &source[prefix..source.len() - suffix];
    let b = &other[prefix..other.len() - suffix];
    let width = b.len() + 1;
    let size = (a.len() + 1) * width;
    if size > 1_000_000 {
        return Err("The changed part of this line is too long to align.".into());
    }
    // Compute a minimum character edit script. Keep the unselected columns
    // from the source side, and take selected changes from the other side.
    let mut cost = vec![0_u16; size];
    for i in (0..=a.len()).rev() {
        for j in (0..=b.len()).rev() {
            let k = i * width + j;
            cost[k] = match (a.get(i), b.get(j)) {
                (Some(x), Some(y)) if x == y => cost[k + width + 1],
                (Some(_), Some(_)) => 1 + cost[k + width + 1].min(cost[k + width]).min(cost[k + 1]),
                (None, _) => (b.len() - j) as u16,
                (_, None) => (a.len() - i) as u16,
            };
        }
    }
    let mut result: String = source[..prefix].iter().collect();
    let (mut i, mut j) = (0, 0);
    let mut changed = false;
    while i < a.len() || j < b.len() {
        let k = i * width + j;
        let both = i < a.len() && j < b.len();
        let equal = both && a[i] == b[j];
        let paired = both && (equal || cost[k] == 1 + cost[k + width + 1]);
        let take_a = paired || (i < a.len() && cost[k] == 1 + cost[k + width]);
        let take_b = paired || !take_a;
        let selected = if select_source {
            take_a && selection.contains(&(prefix + i))
        } else {
            take_b && selection.contains(&(prefix + j))
        };
        if selected && !equal {
            changed = true;
            if take_b {
                result.push(b[j]);
            }
        } else if take_a {
            result.push(a[i]);
        }
        i += usize::from(take_a);
        j += usize::from(take_b);
    }
    result.extend(&source[source.len() - suffix..]);
    if !changed {
        return Err("Select characters that differ between the two versions.".into());
    }
    Ok(result)
}
