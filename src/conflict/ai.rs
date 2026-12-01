//! Bounded conflict context extraction and resolution splicing for AI Solver.
use super::compare::{matching_lines, numbered_lines};
use super::{parse, Conflict, Review, LIMIT};
use std::ops::Range;

const CONTEXT_BUDGETS: [usize; 4] = [20, 8, 3, 0];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictBlockInput {
    pub id: usize,
    pub span: Range<usize>,
    pub before: String,
    pub after: String,
    pub base: Option<String>,
    pub ours: String,
    pub theirs: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AiMode {
    Blocks(Vec<ConflictBlockInput>),
    FullFile {
        base: Option<String>,
        ours: String,
        theirs: String,
        working_tree: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiRequest {
    pub path: String,
    pub branch: Option<String>,
    pub mode: AiMode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AiResolution {
    Blocks(Vec<(usize, String)>),
    FullFile(String),
}

impl AiRequest {
    pub fn block_count(&self) -> usize {
        match &self.mode {
            AiMode::Blocks(blocks) => blocks.len(),
            AiMode::FullFile { .. } => 1,
        }
    }

    pub fn mode_tag(&self) -> &'static str {
        match &self.mode {
            AiMode::Blocks(_) => "blocks",
            AiMode::FullFile { .. } => "full_file",
        }
    }

    pub fn prompt_text(&self) -> String {
        let mut text = String::new();
        text.push_str("File: ");
        text.push_str(&self.path);
        text.push('\n');
        if let Some(branch) = self.branch.as_deref().filter(|name| !name.is_empty()) {
            text.push_str("Repository branch: ");
            text.push_str(branch);
            text.push('\n');
        }
        match &self.mode {
            AiMode::Blocks(blocks) => {
                text.push_str("Mode: blocks\n");
                text.push_str(
                    "Resolve every conflict block below and return JSON {\"resolutions\":[{\"id\":N,\"content\":\"...\"}]}.\n",
                );
                for block in blocks {
                    text.push_str(&format!("\n=== CONFLICT {} ===\n", block.id));
                    if !block.before.is_empty() {
                        append_section(&mut text, "CONTEXT_BEFORE", &block.before);
                    }
                    if let Some(base) = block.base.as_deref() {
                        append_section(&mut text, "BASE", base);
                    }
                    append_section(&mut text, "OURS", &block.ours);
                    append_section(&mut text, "THEIRS", &block.theirs);
                    if !block.after.is_empty() {
                        append_section(&mut text, "CONTEXT_AFTER", &block.after);
                    }
                }
            }
            AiMode::FullFile {
                base,
                ours,
                theirs,
                working_tree,
            } => {
                text.push_str("Mode: full_file\n");
                text.push_str(
                    "Merge this conflicted file and return JSON {\"content\":\"...\"}.\n\n",
                );
                if let Some(base) = base.as_deref() {
                    append_section(&mut text, "BASE", base);
                }
                append_section(&mut text, "OURS", ours);
                append_section(&mut text, "THEIRS", theirs);
                append_section(&mut text, "WORKING_TREE", working_tree);
            }
        }
        text
    }
}

fn append_section(out: &mut String, name: &str, body: &str) {
    out.push_str("--- ");
    out.push_str(name);
    out.push_str(" ---\n");
    out.push_str(body);
    if !body.ends_with('\n') {
        out.push('\n');
    }
}

pub fn build_request(
    path: &str,
    current_text: &str,
    review: &Review,
    recovered_spans: &[Option<Range<usize>>],
    allow_full_file: bool,
    branch: Option<String>,
    max_bytes: usize,
) -> Result<AiRequest, String> {
    let raw_blocks = collect_raw_blocks(current_text, review, recovered_spans)?;
    if !raw_blocks.is_empty() {
        let base_hunks = align_base_hunks(current_text, &raw_blocks, review.versions[0].as_deref());
        for context_lines in CONTEXT_BUDGETS {
            let blocks = raw_blocks
                .iter()
                .enumerate()
                .map(|(id, block)| {
                    let prev_end = id
                        .checked_sub(1)
                        .map_or(0, |prev| raw_blocks[prev].span.end);
                    let next_start = raw_blocks
                        .get(id + 1)
                        .map_or(current_text.len(), |next| next.span.start);
                    ConflictBlockInput {
                        id,
                        span: block.span.clone(),
                        before: tail_lines(
                            &current_text[prev_end..block.span.start],
                            context_lines,
                        ),
                        after: head_lines(&current_text[block.span.end..next_start], context_lines),
                        base: block
                            .base
                            .clone()
                            .or_else(|| base_hunks.get(id).cloned().flatten()),
                        ours: block.ours.clone(),
                        theirs: block.theirs.clone(),
                    }
                })
                .collect();
            let request = AiRequest {
                path: path.to_owned(),
                branch: branch.clone(),
                mode: AiMode::Blocks(blocks),
            };
            if request.prompt_text().len() <= max_bytes {
                return Ok(request);
            }
        }
        return Err(limit_error(max_bytes));
    }

    if allow_full_file {
        if let (Some(ours), Some(theirs)) =
            (review.versions[1].as_deref(), review.versions[2].as_deref())
        {
            if ours != theirs {
                let request = AiRequest {
                    path: path.to_owned(),
                    branch,
                    mode: AiMode::FullFile {
                        base: review.versions[0].clone(),
                        ours: ours.to_owned(),
                        theirs: theirs.to_owned(),
                        working_tree: current_text.to_owned(),
                    },
                };
                if request.prompt_text().len() <= max_bytes {
                    return Ok(request);
                }
                return Err(limit_error(max_bytes));
            }
        }
    }

    Err("No unresolved conflict blocks remain.".into())
}

pub fn apply_resolutions(
    current_text: &str,
    request: &AiRequest,
    resolution: AiResolution,
    review: &Review,
) -> Result<String, String> {
    let crlf = uses_crlf(current_text);
    let resolved = match (&request.mode, resolution) {
        (AiMode::Blocks(blocks), AiResolution::Blocks(entries)) => {
            if entries.len() != blocks.len() {
                return Err(
                    "The AI response did not include resolutions for every conflict block.".into(),
                );
            }
            let mut by_id: Vec<Option<String>> = vec![None; blocks.len()];
            for (id, content) in entries {
                let slot = by_id
                    .get_mut(id)
                    .ok_or("The AI response referenced an unknown conflict block.")?;
                if slot.is_some() {
                    return Err("The AI response contained duplicate conflict block IDs.".into());
                }
                if content.contains('\0') {
                    return Err("The AI response contained invalid NUL bytes.".into());
                }
                *slot = Some(content);
            }
            let mut result = current_text.to_owned();
            for (block, replacement) in blocks.iter().zip(by_id).rev() {
                let replacement = replacement.ok_or(
                    "The AI response did not include resolutions for every conflict block.",
                )?;
                if block.span.end > result.len() || block.span.start > block.span.end {
                    return Err("The conflict spans no longer match the current draft.".into());
                }
                let formatted = format_block_replacement(current_text, block, &replacement, crlf);
                result.replace_range(block.span.clone(), &formatted);
            }
            result
        }
        (AiMode::FullFile { .. }, AiResolution::FullFile(content)) => {
            if content.contains('\0') {
                return Err("The AI response contained invalid NUL bytes.".into());
            }
            normalize_line_endings(&content, crlf)
        }
        _ => return Err("The AI response did not match the requested conflict format.".into()),
    };

    if resolved.len() > LIMIT || resolved.contains('\0') {
        return Err("The AI resolution must be text and at most 2 MiB.".into());
    }
    if !parse(&resolved, review.marker_size)?.is_empty() {
        return Err(
            "The AI response still contained conflict markers. Try again or resolve the remaining blocks manually."
                .into(),
        );
    }
    Ok(resolved)
}

struct RawBlock {
    span: Range<usize>,
    ours: String,
    base: Option<String>,
    theirs: String,
}

fn collect_raw_blocks(
    current_text: &str,
    review: &Review,
    recovered_spans: &[Option<Range<usize>>],
) -> Result<Vec<RawBlock>, String> {
    let parsed = parse(current_text, review.marker_size)?;
    if !parsed.is_empty() {
        return Ok(parsed
            .into_iter()
            .map(|block| RawBlock {
                span: block.span,
                ours: current_text[block.ours].to_owned(),
                base: block.base.map(|range| current_text[range].to_owned()),
                theirs: current_text[block.theirs].to_owned(),
            })
            .collect());
    }
    if !review.has_recovered_conflicts() {
        return Ok(Vec::new());
    }
    let mut blocks = Vec::new();
    let source = review.merge_snapshot.as_deref().or(review.text.as_deref());
    let Some(source) = source else {
        return Ok(blocks);
    };
    if !recovered_spans.is_empty() {
        for (index, span) in recovered_spans.iter().enumerate() {
            let Some(span) = span.clone() else {
                continue;
            };
            let Some(conflict) = review.blocks().get(index) else {
                continue;
            };
            if span.end <= current_text.len() && span.start <= span.end {
                blocks.push(raw_from_snapshot(span, conflict, source));
            }
        }
        return Ok(blocks);
    }
    if review.text.as_deref() == Some(current_text) {
        for conflict in review.blocks() {
            if conflict.span.end <= current_text.len() && conflict.span.start <= conflict.span.end {
                blocks.push(raw_from_snapshot(conflict.span.clone(), conflict, source));
            }
        }
    }
    Ok(blocks)
}

fn raw_from_snapshot(span: Range<usize>, conflict: &Conflict, source: &str) -> RawBlock {
    RawBlock {
        span,
        ours: source[conflict.ours.clone()].to_owned(),
        base: conflict
            .base
            .as_ref()
            .map(|range| source[range.clone()].to_owned()),
        theirs: source[conflict.theirs.clone()].to_owned(),
    }
}

fn align_base_hunks(
    current_text: &str,
    blocks: &[RawBlock],
    base_text: Option<&str>,
) -> Vec<Option<String>> {
    let Some(base_text) = base_text else {
        return vec![None; blocks.len()];
    };
    if blocks.iter().all(|block| block.base.is_some()) {
        return vec![None; blocks.len()];
    }
    let current_lines = numbered_lines(current_text);
    let base_lines = numbered_lines(base_text);
    let current_slices: Vec<_> = current_lines
        .iter()
        .map(|line| &current_text[line.span.clone()])
        .collect();
    let base_slices: Vec<_> = base_lines
        .iter()
        .map(|line| &base_text[line.span.clone()])
        .collect();
    let matches = matching_lines(&current_slices, &base_slices);
    blocks
        .iter()
        .map(|block| {
            if block.base.is_some() {
                return None;
            }
            let start = current_lines.partition_point(|line| line.span.start < block.span.start);
            let end = current_lines.partition_point(|line| line.span.start < block.span.end);
            let before = matches.partition_point(|&(current, _)| current < start);
            let after = matches.partition_point(|&(current, _)| current < end);
            let first = before
                .checked_sub(1)
                .map_or(0, |index| matches[index].1 + 1);
            let last = matches
                .get(after)
                .map_or(base_lines.len(), |&(_, index)| index);
            if first > last {
                return None;
            }
            let offset = |line: usize| {
                base_lines
                    .get(line)
                    .map_or(base_text.len(), |line| line.span.start)
            };
            Some(base_text[offset(first)..offset(last)].to_owned())
        })
        .collect()
}

fn tail_lines(text: &str, max_lines: usize) -> String {
    if max_lines == 0 || text.is_empty() {
        return String::new();
    }
    let lines: Vec<_> = text.split_inclusive('\n').collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].concat()
}

fn head_lines(text: &str, max_lines: usize) -> String {
    if max_lines == 0 || text.is_empty() {
        return String::new();
    }
    text.split_inclusive('\n').take(max_lines).collect()
}

fn uses_crlf(text: &str) -> bool {
    text.split_once('\n')
        .is_some_and(|(first, _)| first.ends_with('\r'))
}

fn normalize_line_endings(text: &str, crlf: bool) -> String {
    let lf = text.replace("\r\n", "\n");
    if crlf {
        lf.replace('\n', "\r\n")
    } else {
        lf
    }
}

fn format_block_replacement(
    current_text: &str,
    block: &ConflictBlockInput,
    replacement: &str,
    crlf: bool,
) -> String {
    if replacement.is_empty() {
        return String::new();
    }
    let mut normalized = replacement.replace("\r\n", "\n");
    let span_had_newline = current_text[block.span.clone()].ends_with('\n');
    let has_following_text = block.span.end < current_text.len();
    if (span_had_newline || has_following_text) && !normalized.ends_with('\n') {
        normalized.push('\n');
    }
    if crlf {
        normalized.replace('\n', "\r\n")
    } else {
        normalized
    }
}

fn limit_error(max_bytes: usize) -> String {
    format!(
        "The conflict context exceeds the {} KiB AI request limit. Increase the AI context size in Settings or resolve some blocks manually.",
        max_bytes / 1024
    )
}

#[cfg(test)]
mod tests;
