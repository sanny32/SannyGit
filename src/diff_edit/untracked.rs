use super::{is_banner, Area, PatchPlan};
use crate::models::{DiffLine, DiffLineKind};
use std::collections::BTreeSet;
pub(super) fn untracked_stage(
    lines: &[DiffLine],
    selected: &BTreeSet<usize>,
) -> Result<String, String> {
    let path = untracked_path(lines)?;
    let added = untracked_added(lines);
    if added.is_empty() {
        return Err("This untracked file has no text lines to stage.".into());
    }
    if !selected
        .iter()
        .all(|index| added.iter().any(|(i, _)| i == index))
    {
        return Err("Select lines from the untracked file.".into());
    }
    let kept: Vec<_> = added
        .iter()
        .filter(|(index, _)| selected.contains(index))
        .map(|(_, text)| *text)
        .collect();
    if kept.is_empty() {
        return Err("Select one or more lines to stage.".into());
    }
    let left = quote_git_path(&format!("a/{path}"));
    let right = quote_git_path(&format!("b/{path}"));
    let mut patch = format!(
        "diff --git {left} {right}\nnew file mode 100644\n--- /dev/null\n+++ {right}\n@@ -0,0 +1,{} @@\n",
        kept.len()
    );
    for line in kept {
        patch.push('+');
        patch.push_str(line);
        patch.push('\n');
    }
    Ok(patch)
}

pub(super) fn untracked_rewrite(
    lines: &[DiffLine],
    selected: &BTreeSet<usize>,
) -> Result<PatchPlan, String> {
    let path = untracked_path(lines)?;
    let added = untracked_added(lines);
    if !selected
        .iter()
        .all(|index| added.iter().any(|(i, _)| i == index))
    {
        return Err("Select lines from the untracked file.".into());
    }
    if !selected
        .iter()
        .any(|index| added.iter().any(|(i, _)| i == index))
    {
        return Err("Select one or more lines to discard.".into());
    }
    Ok(PatchPlan::RewriteUntracked {
        path,
        kept_lines: added
            .into_iter()
            .filter(|(index, _)| !selected.contains(index))
            .map(|(_, text)| text.to_owned())
            .collect(),
    })
}

fn untracked_path(lines: &[DiffLine]) -> Result<String, String> {
    lines
        .iter()
        .filter(|line| line.kind == DiffLineKind::Header)
        .find_map(|line| line.text.strip_prefix("+++ ").map(str::trim))
        .filter(|path| !path.is_empty() && *path != "/dev/null")
        .map(str::to_owned)
        .ok_or_else(|| "Could not identify the untracked file.".into())
}

pub(super) fn untracked_added(lines: &[DiffLine]) -> Vec<(usize, &str)> {
    let mut area = Area::None;
    lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            if let Some(next) = is_banner(line) {
                area = next;
            }
            (area == Area::Untracked && line.kind == DiffLineKind::Added)
                .then_some((index, line.text.as_str()))
        })
        .collect()
}

pub(crate) fn quote_git_path(path: &str) -> String {
    if path
        .bytes()
        .all(|byte| matches!(byte, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'@' | b'%' | b'+' | b'=' | b',' | b'~' | b'/' | b'-'))
    {
        path.to_owned()
    } else {
        let mut quoted = String::from("\"");
        for ch in path.chars() {
            match ch {
                '\\' | '"' => {
                    quoted.push('\\');
                    quoted.push(ch);
                }
                ch if ch.is_ascii_control() => quoted.push_str(&format!("\\{:03o}", ch as u32)),
                ch => quoted.push(ch),
            }
        }
        quoted.push('"');
        quoted
    }
}

pub(super) fn cursor(start: u32, count: u32) -> u32 {
    if count == 0 {
        start + 1
    } else {
        start
    }
}

pub(super) fn hunk_suffix(header: &str) -> &str {
    let mut rest = header;
    for _ in 0..2 {
        if let Some(position) = rest.find("@@") {
            rest = &rest[position + 2..];
        }
    }
    rest
}
