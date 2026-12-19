//! Grep-friendly, secret-safe log line formatting.
use chrono::{DateTime, SecondsFormat, Utc};
use std::fmt::Write;

use super::{Event, OperationContext};

const PATH_LIMIT: usize = 240;

pub(super) fn format_event(
    timestamp: DateTime<Utc>,
    event: &Event<'_>,
    ambient: Option<&OperationContext>,
) -> String {
    let ts = timestamp.to_rfc3339_opts(SecondsFormat::Millis, true);
    let mut line = String::with_capacity(160);
    let _ = write!(
        line,
        "{ts} [{}] cat={} event={}",
        event.level.tag(),
        event.category.as_str(),
        event.name
    );

    let op = event.operation.or_else(|| ambient.map(|ctx| ctx.id));
    if let Some(op) = op {
        let _ = write!(line, " op={op}");
    }

    let repo = event
        .repo
        .or_else(|| ambient.and_then(|ctx| ctx.repo.as_deref()))
        .filter(|value| !value.trim().is_empty());
    if let Some(repo) = repo {
        append_field(&mut line, "repo", &sanitize_path_or_ref(repo), true);
    }

    let branch = event
        .branch
        .or_else(|| ambient.and_then(|ctx| ctx.branch.as_deref()))
        .filter(|value| !value.trim().is_empty());
    if let Some(branch) = branch {
        append_field(&mut line, "branch", &sanitize_path_or_ref(branch), true);
    }

    if let Some(duration_ms) = event.duration_ms {
        let _ = write!(line, " duration_ms={duration_ms}");
    }

    if let Some(outcome) = event.outcome {
        let _ = write!(line, " outcome={}", outcome.as_str());
    }

    for (key, value) in &event.fields {
        if value.is_empty() {
            continue;
        }
        let sanitized = sanitize_text(value);
        if !sanitized.is_empty() {
            let force_quote = matches!(*key, "detail" | "stderr" | "argv");
            append_field(&mut line, key, &sanitized, force_quote);
        }
    }

    line.push('\n');
    line
}

fn sanitize_text(text: &str) -> String {
    let Some((summary, payload)) = provider_sections(text) else {
        return crate::git::diagnostics::redact_for_log(text);
    };
    // The fixed summary mentions "API key", and provider JSON often has a
    // token count. Git redaction would hide that whole diagnostic.
    let summary = bounded_log_words(&crate::llm::redact_secrets(summary, &[]), 240);
    let payload = bounded_log_words(&crate::llm::redact_secrets(payload, &[]), 4_096);
    if payload.is_empty() {
        summary
    } else {
        format!("{summary} {payload}")
    }
}

fn provider_sections(text: &str) -> Option<(&str, &str)> {
    let shown = text.split_once(crate::llm::PROVIDER_DETAILS_SEPARATOR);
    let logged = text.split_once(crate::llm::PROVIDER_LOG_SEPARATOR);
    match (shown, logged) {
        (Some((summary, _)), Some((logged_summary, payload)))
            if logged_summary.len() < summary.len() =>
        {
            Some((logged_summary, payload))
        }
        (Some(sections), _) => Some(sections),
        (None, Some(sections)) => Some(sections),
        (None, None) => None,
    }
}

fn bounded_log_words(text: &str, limit: usize) -> String {
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() {
            line.push(' ');
        }
        if word.contains("://") {
            line.push_str("[URL hidden]");
        } else {
            line.push_str(word);
        }
    }
    if line.len() <= limit {
        return line;
    }
    let mut end = limit;
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    line.truncate(end);
    line.push_str("...");
    line
}

fn sanitize_path_or_ref(text: &str) -> String {
    if text.chars().any(|c| {
        c.is_control() && !matches!(c, '\n' | '\r' | '\t')
            || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    }) {
        return "[Hidden: unsupported control characters]".into();
    }
    let lowered = text.to_ascii_lowercase();
    if [
        "://",
        "sk-",
        "ghp_",
        "gho_",
        "ghu_",
        "ghs_",
        "glpat-",
        "github_pat_",
        "eyj",
        "-----begin",
        "bearer ",
    ]
    .iter()
    .any(|marker| lowered.contains(marker))
    {
        return "[Hidden: sensitive value]".into();
    }
    let mut collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.len() > PATH_LIMIT {
        let mut end = PATH_LIMIT;
        while !collapsed.is_char_boundary(end) {
            end -= 1;
        }
        collapsed.truncate(end);
        collapsed.push_str("...");
    }
    collapsed
}

fn append_field(line: &mut String, key: &str, value: &str, force_quote: bool) {
    let _ = write!(line, " {key}=");
    if !force_quote && is_bare_token(value) {
        line.push_str(value);
        return;
    }
    line.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => line.push_str("\\\\"),
            '"' => line.push_str("\\\""),
            '\n' | '\r' | '\t' => line.push(' '),
            other => line.push(other),
        }
    }
    line.push('"');
}

fn is_bare_token(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':' | b'/'))
}
