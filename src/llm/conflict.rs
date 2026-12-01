//! LLM-assisted conflict resolution over the shared provider transport.
use super::client::{complete_prompt, PromptErrors};
use super::{Config, TokenUsage};
use crate::conflict::{apply_resolutions, AiMode, AiRequest, AiResolution, Review};
use serde::Deserialize;
use std::sync::atomic::AtomicBool;

const CONFLICT_SOLVER_INSTRUCTIONS: &str =
    include_str!("../../assets/prompts/conflict-solver/en.txt");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictSolveResult {
    pub draft: String,
    pub usage: Option<TokenUsage>,
    pub model: Option<String>,
}

pub fn solve_conflict(
    config: &Config,
    current_text: &str,
    request: &AiRequest,
    review: &Review,
    cancel: &AtomicBool,
) -> Result<ConflictSolveResult, String> {
    config.validate_connection()?;
    let prompt = request.prompt_text();
    let limit = config.max_patch_bytes();
    if prompt.len() > limit {
        return Err(format!(
            "The conflict context exceeds the {} KiB AI request limit. Increase the AI context size in Settings or resolve some blocks manually.",
            limit / 1024
        ));
    }
    let completion = complete_prompt(
        config,
        CONFLICT_SOLVER_INSTRUCTIONS.trim(),
        &prompt,
        cancel,
        PromptErrors {
            cancelled: "AI conflict resolution cancelled",
            empty: "The AI provider did not return a conflict resolution.",
            failed: "The AI provider could not resolve this conflict.",
            incomplete: "The AI response ended before the conflict resolution was complete.",
        },
    )?;
    let parsed = parse_conflict_response(&completion.message, &request.mode)?;
    let draft = apply_resolutions(current_text, request, parsed, review)?;
    Ok(ConflictSolveResult {
        draft,
        usage: completion.usage,
        model: completion.model,
    })
}

#[derive(Deserialize)]
struct BlockResponse {
    resolutions: Vec<BlockEntry>,
}

#[derive(Deserialize)]
struct BlockEntry {
    id: usize,
    content: String,
}

#[derive(Deserialize)]
struct FullFileResponse {
    content: String,
}

pub(super) fn parse_conflict_response(raw: &str, mode: &AiMode) -> Result<AiResolution, String> {
    let json = strip_markdown_fence(raw.trim());
    match mode {
        AiMode::Blocks(_) => {
            let parsed: BlockResponse = serde_json::from_str(json).map_err(|_| {
                "The AI provider returned an unreadable conflict resolution. Try again or resolve manually."
                    .to_owned()
            })?;
            Ok(AiResolution::Blocks(
                parsed
                    .resolutions
                    .into_iter()
                    .map(|entry| (entry.id, entry.content))
                    .collect(),
            ))
        }
        AiMode::FullFile { .. } => {
            let parsed: FullFileResponse = serde_json::from_str(json).map_err(|_| {
                "The AI provider returned an unreadable conflict resolution. Try again or resolve manually."
                    .to_owned()
            })?;
            Ok(AiResolution::FullFile(parsed.content))
        }
    }
}

fn strip_markdown_fence(text: &str) -> &str {
    let Some(after_open) = text.strip_prefix("```") else {
        return text;
    };
    let Some(newline) = after_open.find('\n') else {
        return text;
    };
    let body = &after_open[newline + 1..];
    let Some(stripped) = body.trim_end().strip_suffix("```") else {
        return text;
    };
    stripped.trim()
}

#[cfg(test)]
mod tests;
