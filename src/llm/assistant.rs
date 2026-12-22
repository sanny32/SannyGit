//! AI assistant helpers for commit rewording, commit/diff explanations, and stash descriptions.
use std::sync::atomic::AtomicBool;

use super::{
    client::{complete_prompt, PromptErrors},
    prompt::validate_generated_message,
    Config, TokenUsage,
};

const REWORD_SYSTEM_PROMPT: &str = "You rewrite Git commit messages. Improve clarity, grammar, and conciseness while preserving the original intent and matching the repository's commit style. Return only the rewritten commit message with no surrounding markdown fences or commentary.";
const EXPLAIN_COMMIT_SYSTEM_PROMPT: &str = "You explain Git commits for developers. Provide a concise, structured explanation covering: 1) Summary of the change, 2) Key technical details, and 3) Notable edge cases or risks (only if relevant). Be factual and grounded strictly in the provided commit metadata and diff.";
const EXPLAIN_DIFF_SYSTEM_PROMPT: &str = "You explain code diffs for developers. Provide a concise, structured explanation of what changed, why it matters, and any notable edge cases or potential bugs visible in the diff. Be factual and grounded strictly in the provided diff.";
const STASH_DESCRIPTION_SYSTEM_PROMPT: &str = "You write concise single-line Git stash descriptions (max 72 characters). Summarize the work-in-progress changes clearly. Return only one plain-text line with no quotes, prefixes, or markdown.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssistantResult {
    pub text: String,
    pub usage: Option<TokenUsage>,
    pub model: Option<String>,
}

pub fn truncate_for_limit(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let marker = "\n\n[diff truncated to fit AI request limit]";
    let budget = max_bytes.saturating_sub(marker.len());
    let mut end = budget.min(text.len());
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    let mut out = String::with_capacity(end + marker.len());
    out.push_str(&text[..end]);
    out.push_str(marker);
    out
}

pub fn reword_commit_message(
    config: &Config,
    current_message: &str,
    patch: Option<&str>,
    branch: Option<&str>,
    cancel: &AtomicBool,
) -> Result<AssistantResult, String> {
    config.validate_connection()?;
    let trimmed = current_message.trim();
    if trimmed.is_empty() {
        return Err("Enter a commit message to reword.".into());
    }
    let system = if config.instructions.trim().is_empty() {
        REWORD_SYSTEM_PROMPT.to_owned()
    } else {
        format!(
            "{REWORD_SYSTEM_PROMPT}\n\nAdditional style guidelines:\n{}",
            config.instructions.trim()
        )
    };
    let mut user = String::from("Rewrite and improve this Git commit message:\n\n");
    user.push_str(trimmed);
    if let Some(branch) = branch.filter(|name| !name.trim().is_empty()) {
        user.push_str("\n\nBranch: ");
        user.push_str(branch.trim());
    }
    if let Some(patch) = patch.filter(|diff| !diff.trim().is_empty()) {
        let budget = config
            .max_patch_bytes()
            .saturating_sub(user.len())
            .max(4096);
        user.push_str("\n\nCommit diff for context:\n\n");
        user.push_str(&truncate_for_limit(patch, budget));
    }
    let completion = complete_prompt(
        config,
        &system,
        &user,
        cancel,
        PromptErrors {
            cancelled: "AI reword cancelled",
            empty: "The AI provider did not return a rewritten commit message.",
            failed: "The AI provider could not reword the commit message.",
            incomplete: "The AI response ended before the rewritten message was complete.",
        },
    )?;
    let message = validate_generated_message(&strip_code_fences(&completion.message))?;
    Ok(AssistantResult {
        text: message,
        usage: completion.usage,
        model: completion.model,
    })
}

pub fn explain_commit(
    config: &Config,
    commit_id: &str,
    patch: &str,
    language: &str,
    cancel: &AtomicBool,
) -> Result<AssistantResult, String> {
    config.validate_connection()?;
    if patch.trim().is_empty() {
        return Err("There is no commit content to explain.".into());
    }
    let header = format!(
        "Respond in {language}.\nExplain commit {commit_id}:\n\n",
        language = language.trim()
    );
    let budget = config
        .max_patch_bytes()
        .saturating_sub(header.len())
        .max(4096);
    let user = format!("{header}{}", truncate_for_limit(patch, budget));
    let completion = complete_prompt(
        config,
        EXPLAIN_COMMIT_SYSTEM_PROMPT,
        &user,
        cancel,
        PromptErrors {
            cancelled: "AI commit explanation cancelled",
            empty: "The AI provider did not return an explanation.",
            failed: "The AI provider could not explain the commit.",
            incomplete: "The AI response ended before the explanation was complete.",
        },
    )?;
    let text = completion.message.trim().to_owned();
    if text.is_empty() {
        return Err("The AI provider did not return an explanation.".into());
    }
    Ok(AssistantResult {
        text,
        usage: completion.usage,
        model: completion.model,
    })
}

pub fn explain_diff(
    config: &Config,
    title: &str,
    patch: &str,
    language: &str,
    cancel: &AtomicBool,
) -> Result<AssistantResult, String> {
    config.validate_connection()?;
    if patch.trim().is_empty() {
        return Err("There is no diff content to explain.".into());
    }
    let header = format!(
        "Respond in {language}.\nExplain the diff for `{title}`:\n\n",
        language = language.trim()
    );
    let budget = config
        .max_patch_bytes()
        .saturating_sub(header.len())
        .max(4096);
    let user = format!("{header}{}", truncate_for_limit(patch, budget));
    let completion = complete_prompt(
        config,
        EXPLAIN_DIFF_SYSTEM_PROMPT,
        &user,
        cancel,
        PromptErrors {
            cancelled: "AI diff explanation cancelled",
            empty: "The AI provider did not return an explanation.",
            failed: "The AI provider could not explain the diff.",
            incomplete: "The AI response ended before the explanation was complete.",
        },
    )?;
    let text = completion.message.trim().to_owned();
    if text.is_empty() {
        return Err("The AI provider did not return an explanation.".into());
    }
    Ok(AssistantResult {
        text,
        usage: completion.usage,
        model: completion.model,
    })
}

pub fn generate_stash_description(
    config: &Config,
    patch: &str,
    branch: Option<&str>,
    cancel: &AtomicBool,
) -> Result<AssistantResult, String> {
    config.validate_connection()?;
    if patch.trim().is_empty() {
        return Err("There are no changes to describe for the stash.".into());
    }
    let mut header = String::from("Generate a concise single-line Git stash description");
    if let Some(branch) = branch.filter(|name| !name.trim().is_empty()) {
        header.push_str(" on branch ");
        header.push_str(branch.trim());
    }
    header.push_str(":\n\n");
    let budget = config
        .max_patch_bytes()
        .saturating_sub(header.len())
        .max(4096);
    let user = format!("{header}{}", truncate_for_limit(patch, budget));
    let completion = complete_prompt(
        config,
        STASH_DESCRIPTION_SYSTEM_PROMPT,
        &user,
        cancel,
        PromptErrors {
            cancelled: "AI stash description cancelled",
            empty: "The AI provider did not return a stash description.",
            failed: "The AI provider could not generate a stash description.",
            incomplete: "The AI response ended before the stash description was complete.",
        },
    )?;
    let description = sanitize_stash_description(&completion.message)?;
    Ok(AssistantResult {
        text: description,
        usage: completion.usage,
        model: completion.model,
    })
}

fn strip_code_fences(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("```") {
        let rest = rest.split_once('\n').map_or(rest, |(_, body)| body);
        if let Some(body) = rest.strip_suffix("```") {
            return body.trim().to_owned();
        }
    }
    trimmed.to_owned()
}

pub(crate) fn sanitize_stash_description(raw: &str) -> Result<String, String> {
    let cleaned = strip_code_fences(raw);
    let line = cleaned
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
        .trim_matches(|ch| matches!(ch, '"' | '\'' | '`'))
        .trim();
    if line.is_empty() {
        return Err("The AI provider did not return a stash description.".into());
    }
    Ok(line.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_for_limit_respects_utf8_boundaries() {
        let text = "Привет мир ".repeat(20);
        let truncated = truncate_for_limit(&text, 64);
        assert!(truncated.len() <= 64);
        assert!(truncated.ends_with("[diff truncated to fit AI request limit]"));
    }

    #[test]
    fn sanitize_stash_description_picks_first_line_and_strips_fences_and_quotes() {
        assert_eq!(
            sanitize_stash_description("```\n\"WIP: refactor proxy settings\"\nextra\n```")
                .unwrap(),
            "WIP: refactor proxy settings"
        );
        assert!(sanitize_stash_description("   \n\t ").is_err());
    }
}
