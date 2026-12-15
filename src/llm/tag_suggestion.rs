//! Propose the next tag name and annotated message from tag history.
use super::client::{complete_prompt, PromptErrors};
use super::{Config, TokenUsage};
use crate::branches::TagSuggestionSource;
use std::sync::atomic::AtomicBool;

const TAG_SUGGESTION_INSTRUCTIONS: &str =
    include_str!("../../assets/prompts/tag-suggestion/en.txt");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagSuggestion {
    pub name: String,
    pub message: String,
    pub usage: Option<TokenUsage>,
    pub model: Option<String>,
}

pub fn tag_suggestion_prompt(source: &TagSuggestionSource, language: &str) -> String {
    let mut text = format!("Current date: {}\n", source.today);
    text.push_str("Requested language: ");
    text.push_str(language.trim());
    text.push_str("\n\n");
    if source.selected_commit {
        text.push_str("Create the tag on the selected commit ");
    } else {
        text.push_str("Create the tag on the current commit ");
    }
    text.push_str(&source.target);
    if let Some(branch) = source.branch.as_deref().filter(|name| !name.is_empty()) {
        text.push_str(" (branch ");
        text.push_str(branch);
        text.push(')');
    }
    text.push_str(
        ".\n\nAnnotated tag messages, newest first. Continue this structure in the new message:\n",
    );
    if source.tags.is_empty() {
        text.push_str("(none)\n");
    }
    for tag in &source.tags {
        text.push_str(&tag.name);
        if !tag.created_on.is_empty() {
            text.push_str(" | ");
            text.push_str(&tag.created_on);
        }
        text.push('\n');
        if tag.message.trim().is_empty() {
            text.push_str("(no message)\n");
        } else {
            text.push_str(tag.message.trim());
            text.push('\n');
        }
        text.push('\n');
    }
    match source.since_tag.as_deref() {
        Some(name) => {
            text.push_str("Commits the new message must describe since ");
            text.push_str(name);
            text.push_str(":\n");
        }
        None => text.push_str("Commits the new message must describe:\n"),
    }
    if source.commits.is_empty() {
        text.push_str("(none)\n");
    } else {
        for commit in &source.commits {
            text.push_str(commit);
            text.push('\n');
        }
    }
    text
}

pub fn suggest_tag(
    config: &Config,
    prompt: &str,
    cancel: &AtomicBool,
) -> Result<TagSuggestion, String> {
    config.validate_connection()?;
    let limit = config.max_patch_bytes();
    if prompt.len() > limit {
        return Err(format!(
            "The tag history exceeds the {} KiB AI request limit",
            limit / 1024
        ));
    }
    let completion = complete_prompt(
        config,
        TAG_SUGGESTION_INSTRUCTIONS.trim(),
        prompt,
        cancel,
        PromptErrors {
            cancelled: "Tag suggestion cancelled",
            empty: "The AI provider did not return a tag suggestion.",
            failed: "The AI provider could not suggest a tag.",
            incomplete: "The AI response ended before the tag suggestion was complete.",
        },
    )?;
    let (name, message) = parse_tag_suggestion(&completion.message)?;
    Ok(TagSuggestion {
        name,
        message,
        usage: completion.usage,
        model: completion.model,
    })
}

pub(super) fn parse_tag_suggestion(raw: &str) -> Result<(String, String), String> {
    let json = json_object(raw)
        .ok_or("The AI provider returned an unreadable tag suggestion. Try again.")?;
    let parsed: SuggestionBody = serde_json::from_str(json).map_err(|_| {
        "The AI provider returned an unreadable tag suggestion. Try again.".to_owned()
    })?;
    let name = parsed.name.trim();
    let message = parsed.message.replace("\r\n", "\n");
    let message = message.trim();
    if message.is_empty() {
        return Err("The suggested tag message is empty.".into());
    }
    if let Some(reason) = crate::branches::tag_hint(name, message) {
        return Err(reason.into());
    }
    Ok((name.to_owned(), message.to_owned()))
}

#[derive(serde::Deserialize)]
struct SuggestionBody {
    name: String,
    message: String,
}

fn json_object(raw: &str) -> Option<&str> {
    let text = strip_markdown_fence(raw.trim());
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    (end > start).then(|| &text[start..=end])
}

fn strip_markdown_fence(text: &str) -> &str {
    let Some(after_open) = text.strip_prefix("```") else {
        return text;
    };
    let Some(newline) = after_open.find('\n') else {
        return text;
    };
    let body = &after_open[newline + 1..];
    body.trim_end()
        .strip_suffix("```")
        .map(str::trim)
        .unwrap_or(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::branches::{TagHistoryEntry, TagSuggestionSource};

    fn source() -> TagSuggestionSource {
        TagSuggestionSource {
            today: "2026-12-15".into(),
            branch: Some("main".into()),
            target: "abcdef1234567890abcdef1234567890abcdef12".into(),
            selected_commit: false,
            tags: vec![
                TagHistoryEntry {
                    name: "2026.09.29".into(),
                    created_on: "2026-09-29".into(),
                    commit: "a".repeat(40),
                    message: "Сентябрьский выпуск".into(),
                },
                TagHistoryEntry {
                    name: "2026.09.23".into(),
                    created_on: "2026-09-23".into(),
                    commit: "b".repeat(40),
                    message: String::new(),
                },
            ],
            since_tag: Some("2026.09.29".into()),
            commits: vec!["abc1234 Add the tag dialog".into()],
        }
    }

    #[test]
    fn prompt_lists_tags_newest_first_and_includes_the_current_date() {
        let prompt = tag_suggestion_prompt(&source(), "Russian");
        let newest = prompt.find("2026.09.29").unwrap();
        let older = prompt.find("2026.09.23").unwrap();
        assert!(newest < older);
        assert!(prompt.contains("Current date: 2026-12-15"));
        assert!(prompt.contains("Requested language: Russian"));
        assert!(prompt.contains("branch main"));
        assert!(prompt.contains("Сентябрьский выпуск"));
        assert!(prompt.contains("Commits the new message must describe since 2026.09.29"));
        assert!(prompt.contains("Add the tag dialog"));
    }

    #[test]
    fn parses_a_fenced_json_suggestion_and_rejects_an_invalid_name() {
        let (name, message) = parse_tag_suggestion(
            "```json\n{\"name\":\"2026.12.15\",\"message\":\"Зимний выпуск\"}\n```",
        )
        .unwrap();
        assert_eq!(name, "2026.12.15");
        assert_eq!(message, "Зимний выпуск");
        assert!(parse_tag_suggestion(r#"{"name":"bad name","message":"text"}"#).is_err());
        assert!(parse_tag_suggestion(r#"{"name":"2026.12.15","message":"  "}"#).is_err());
        assert!(parse_tag_suggestion("not json").is_err());
    }
}
