//! llm client implementation.
use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenerationResult {
    pub message: String,
    pub usage: Option<TokenUsage>,
    pub model: Option<String>,
}

pub(crate) fn token_usage_from_json(usage: &Value) -> Option<TokenUsage> {
    let total = usage
        .get("total_tokens")
        .and_then(Value::as_u64)
        .map(|count| count as u32);
    let input = usage
        .get("input_tokens")
        .or_else(|| usage.get("prompt_tokens"))
        .and_then(Value::as_u64)
        .map(|count| count as u32);
    let output = usage
        .get("output_tokens")
        .or_else(|| usage.get("completion_tokens"))
        .and_then(Value::as_u64)
        .map(|count| count as u32);
    let total = total.or_else(|| {
        let input = input?;
        let output = output.unwrap_or(0);
        Some(input.saturating_add(output))
    })?;
    if total == 0 {
        return None;
    }
    Some(TokenUsage {
        input: input.unwrap_or(0),
        output: output.unwrap_or(0),
        total,
    })
}

pub(super) struct PromptErrors {
    pub(super) cancelled: &'static str,
    pub(super) empty: &'static str,
    pub(super) failed: &'static str,
    pub(super) incomplete: &'static str,
}

pub fn generate(
    config: &Config,
    patch: &str,
    branch: Option<&str>,
    cancel: &AtomicBool,
) -> Result<GenerationResult, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Commit message generation cancelled".into());
    }
    config.validate()?;
    if patch.trim().is_empty() {
        return Err("The staged diff is empty".into());
    }
    let patch = prepare_patch_for_llm(config, patch.to_owned())?;
    let user_content = generation_user_content(config, &patch, branch);
    let mut result = complete_prompt(
        config,
        config.instructions.trim(),
        &user_content,
        cancel,
        PromptErrors {
            cancelled: "Commit message generation cancelled",
            empty: "LLM API response does not contain a commit message",
            failed: "ChatGPT could not complete the commit message.",
            incomplete: "The ChatGPT response ended before the commit message was complete",
        },
    )?;
    result.message = validate_generated_message(&result.message)?;
    Ok(result)
}

pub(super) fn complete_prompt(
    config: &Config,
    instructions: &str,
    user_content: &str,
    cancel: &AtomicBool,
    errors: PromptErrors,
) -> Result<GenerationResult, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err(errors.cancelled.into());
    }
    config.validate_connection()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("Cannot initialize the LLM runtime: {error}"))?;
    let copilot = config.chatgpt_subscription
        && config.subscription_provider == SubscriptionProvider::Copilot;
    let token = if copilot {
        Some(runtime.block_on(copilot::access_token())?)
    } else if config.chatgpt_subscription {
        Some(chatgpt::access_token(&runtime)?)
    } else {
        None
    };
    let deadline = config.response_timeout();
    runtime.block_on(async {
        let request = async {
            if let Some(token) = token {
                if copilot {
                    return copilot::complete_prompt(config, instructions, user_content, &token, errors.empty)
                        .await;
                }
                chatgpt::complete_prompt(
                    config,
                    instructions,
                    user_content,
                    &token,
                    errors.empty,
                    errors.failed,
                    errors.incomplete,
                )
                .await
            } else {
                complete_chat_response(config, instructions, user_content, errors.empty).await
            }
        };
        let mut request = std::pin::pin!(tokio::time::timeout(deadline, request));
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(errors.cancelled.into());
            }
            // Dropping the future on cancellation closes the HTTP request,
            // including while waiting for headers or reading the response body.
            if let Ok(result) = tokio::time::timeout(Duration::from_millis(50), &mut request).await
            {
                return result.unwrap_or_else(|_| {
                    Err(crate::i18n::tr_args(
                        "The AI server did not complete its response within %{seconds} seconds. Increase the response timeout in AI settings and try again.",
                        &[("seconds", &deadline.as_secs().to_string())],
                    ))
                });
            }
        }
    })
}

async fn complete_chat_response(
    config: &Config,
    instructions: &str,
    user_content: &str,
    empty_error: &str,
) -> Result<GenerationResult, String> {
    let request = json!({
        "model": config.model.trim(),
        "stream": false,
        "messages": [
            { "role": "system", "content": instructions },
            { "role": "user", "content": user_content }
        ]
    });
    let client = api_client(config)?;
    let request = client.post(request_endpoint(config)?).json(&request);
    let request = if config.api_key.trim().is_empty() {
        request
    } else {
        request.bearer_auth(config.api_key.trim())
    };
    let response = request
        .send()
        .await
        .map_err(|error| format!("LLM request failed: {}", error.without_url()))?;
    let secrets = [config.api_key.trim()];
    let mut result =
        parse_raw_chat_completion(&read_api_response(response, &secrets).await?, empty_error)?;
    if result.model.is_none() {
        let configured = config.model.trim();
        if !configured.is_empty() {
            result.model = Some(configured.to_owned());
        }
    }
    Ok(result)
}

/// Fetch the provider's OpenAI-compatible model catalogue without generating text.
pub fn list_models(config: &Config) -> Result<Vec<String>, String> {
    let endpoint = models_endpoint(&config.endpoint)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("Cannot initialize the LLM runtime: {error}"))?;
    runtime.block_on(async {
        let client = api_client(config)?;
        let request = client.get(endpoint).timeout(Duration::from_secs(20));
        let request = if config.api_key.trim().is_empty() {
            request
        } else {
            request.bearer_auth(config.api_key.trim())
        };
        let response = request
            .send()
            .await
            .map_err(|error| format!("Cannot load models: {}", error.without_url()))?;
        let secrets = [config.api_key.trim()];
        parse_models(&read_api_response(response, &secrets).await?)
    })
}

pub fn models_endpoint(endpoint: &str) -> Result<String, String> {
    let mut url = validated_endpoint(endpoint)?;
    let path = url.path().trim_end_matches('/');
    let base = path.strip_suffix("/chat/completions").unwrap_or(path);
    let path = format!("{base}/models");
    url.set_path(&path);
    url.set_fragment(None);
    Ok(url.into())
}

pub(super) fn parse_models(value: &Value) -> Result<Vec<String>, String> {
    let data = value
        .get("data")
        .and_then(Value::as_array)
        .ok_or("LLM API response does not contain a model list")?;
    let mut models = Vec::with_capacity(data.len());
    for model in data {
        let id = model
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .ok_or("LLM API model list contains an invalid model ID")?;
        models.push(id.to_owned());
    }
    models.sort();
    models.dedup();
    Ok(models)
}

fn api_client(config: &Config) -> Result<Client, String> {
    validated_endpoint(&config.endpoint)?;
    let local = config.is_local();
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(config.connect_timeout());
    // Local diffs must not pass through an environment-configured proxy or
    // follow a server redirect to a different host.
    if local { client.no_proxy() } else { client }
        .build()
        .map_err(|error| format!("Cannot initialize the LLM client: {error}"))
}

pub(crate) async fn read_api_response(
    mut response: reqwest::Response,
    secrets: &[&str],
) -> Result<Value, String> {
    let status = response.status();
    if !status.is_success() {
        let body = read_error_text(&mut response).await;
        return Err(api_error(status.as_u16(), &body, secrets));
    }
    let bytes = read_response_body(&mut response).await?;
    serde_json::from_slice(&bytes)
        .map_err(|error| format!("LLM API returned invalid JSON: {error}"))
}

/// Read a failed response without failing the status report when the body is huge.
pub(crate) async fn read_error_text(response: &mut reqwest::Response) -> String {
    const LIMIT: usize = 8 * 1024;
    let mut bytes = Vec::new();
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                if bytes.len() >= LIMIT {
                    break;
                }
                let room = LIMIT - bytes.len();
                bytes.extend_from_slice(&chunk[..chunk.len().min(room)]);
                if chunk.len() > room {
                    break;
                }
            }
            _ => break,
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

pub(super) async fn read_response_body(
    response: &mut reqwest::Response,
) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("Cannot read the LLM response: {}", error.without_url()))?
    {
        if bytes.len() + chunk.len() > MAX_RESPONSE_BYTES {
            return Err("LLM response exceeds the 1 MiB limit".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

pub(super) fn chat_completions_endpoint(endpoint: &str) -> String {
    let endpoint = endpoint.trim().trim_end_matches('/');
    if endpoint.ends_with("/chat/completions") {
        endpoint.to_owned()
    } else {
        format!("{endpoint}/chat/completions")
    }
}

/// Splits a short summary from a provider payload shown in the error dialog.
pub(crate) const PROVIDER_DETAILS_SEPARATOR: &str = "\n\nProvider diagnostic:\n";

/// Splits a parsed provider message from the payload kept for the log only.
pub(crate) const PROVIDER_LOG_SEPARATOR: &str = "\n\nProvider log:\n";

const PROVIDER_DETAIL_LIMIT: usize = 4_096;

/// Provider failure for the error dialog.
/// A parsed message is shown directly and its payload is kept for the log.
/// A complex or unparsed body stays in the details block.
/// Configured secrets and common credential tokens are replaced in place.
pub(super) fn api_error(status: u16, body: &str, secrets: &[&str]) -> String {
    let status_line = format!("LLM API returned HTTP {status}.");
    if body.trim().is_empty() {
        return format!("{status_line} Check the endpoint, model, API key and provider limits.");
    }
    let redacted = redact_secrets(body.trim(), secrets);
    if provider_message_from_body(&redacted).is_some() {
        format_provider_failure(&status_line, &redacted, &[])
    } else {
        format_provider_failure(
            &format!("{status_line} Check the endpoint, model, API key and provider limits."),
            &redacted,
            &[],
        )
    }
}

pub(crate) fn format_provider_failure(summary: &str, body: &str, secrets: &[&str]) -> String {
    let redacted = redact_secrets(body.trim(), secrets);
    if redacted.is_empty() {
        return summary.to_owned();
    }
    if let Some(message) = provider_message_from_body(&redacted) {
        let shown = if summary.contains(&message) {
            summary.to_owned()
        } else {
            format!("{summary} {message}")
        };
        let log = display_payload(&redacted);
        if log.is_empty() || log == message {
            shown
        } else {
            format!("{shown}{PROVIDER_LOG_SEPARATOR}{log}")
        }
    } else {
        let detail = display_payload(&redacted);
        if detail.is_empty() {
            summary.to_owned()
        } else {
            format!("{summary}{PROVIDER_DETAILS_SEPARATOR}{detail}")
        }
    }
}

fn provider_message_from_body(body: &str) -> Option<String> {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        return provider_message(&expand_pure_json_strings(&value), 0);
    }
    embedded_json(trimmed).and_then(|value| provider_message(&expand_pure_json_strings(&value), 0))
}

fn provider_message(value: &Value, depth: u8) -> Option<String> {
    if depth > 4 {
        return None;
    }
    if let Some(text) = value.as_str() {
        return message_from_text(text, depth);
    }
    for pointer in [
        "/error/message",
        "/response/error/message",
        "/error/error/message",
        "/message",
        "/error_description",
    ] {
        if let Some(child) = value.pointer(pointer) {
            if let Some(message) = message_from_text_value(child, depth) {
                return Some(message);
            }
        }
    }
    if let Some(message) = value
        .get("detail")
        .and_then(|detail| detail_message(detail, depth))
    {
        return Some(message);
    }
    value
        .get("error")
        .and_then(|error| message_from_text_value(error, depth))
}

fn message_from_text_value(value: &Value, depth: u8) -> Option<String> {
    match value {
        Value::String(text) => message_from_text(text, depth),
        Value::Object(_) | Value::Array(_) => provider_message(value, depth + 1),
        _ => None,
    }
}

fn message_from_text(text: &str, depth: u8) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || depth > 4 {
        return None;
    }
    if let Some(inner) = embedded_json(text) {
        return provider_message(&inner, depth + 1);
    }
    if text.starts_with('{') || text.starts_with('[') {
        return None;
    }
    Some(text.to_owned())
}

fn detail_message(detail: &Value, depth: u8) -> Option<String> {
    if let Some(text) = detail.as_str() {
        return message_from_text(text, depth);
    }
    let items = detail.as_array()?;
    let mut messages = items.iter().filter_map(|item| {
        item.get("msg")
            .and_then(Value::as_str)
            .or_else(|| item.as_str())
            .map(str::trim)
            .filter(|text| !text.is_empty())
    });
    let message = messages.next()?.to_owned();
    messages.next().is_none().then_some(message)
}

fn embedded_json(text: &str) -> Option<Value> {
    let trimmed = text.trim();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
            if value.is_object() || value.is_array() {
                return Some(value);
            }
        }
    }
    let mut start = 0;
    while let Some(offset) = trimmed[start..].find('{') {
        let index = start + offset;
        if let Ok(value) = serde_json::from_str::<Value>(&trimmed[index..]) {
            if value.is_object() || value.is_array() {
                return Some(value);
            }
        }
        start = index + 1;
    }
    None
}

fn display_payload(body: &str) -> String {
    let extracted = match serde_json::from_str::<Value>(body.trim()) {
        Ok(value) => pretty_payload(&value),
        Err(_) => pretty_embedded_json(body.trim()),
    };
    finish_provider_detail(&extracted, &[])
}

pub(crate) fn redact_secrets(text: &str, secrets: &[&str]) -> String {
    let mut needles: Vec<&str> = secrets
        .iter()
        .copied()
        .map(str::trim)
        .filter(|secret| secret.len() >= 4)
        .collect();
    needles.sort_unstable_by_key(|secret| std::cmp::Reverse(secret.len()));
    needles.dedup();
    let mut redacted = text.to_owned();
    for secret in needles {
        if redacted.contains(secret) {
            redacted = redacted.replace(secret, "[redacted]");
        }
    }
    redact_credential_patterns(&redacted)
}

fn finish_provider_detail(extracted: &str, secrets: &[&str]) -> String {
    let sanitized: String = extracted
        .chars()
        .map(|ch| {
            if ch.is_control() && ch != '\n' && ch != '\t' {
                ' '
            } else {
                ch
            }
        })
        .collect();
    let sanitized = sanitized.trim();
    if sanitized.is_empty() {
        return String::new();
    }
    truncate_detail(&redact_secrets(sanitized, secrets))
}

fn pretty_payload(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Object(map) if map.is_empty() => String::new(),
        Value::Array(items) if items.is_empty() => String::new(),
        Value::String(text) => pretty_embedded_json(text.trim()),
        other => {
            let expanded = expand_pure_json_strings(other);
            if let Some(rendered) = render_sole_embedded(&expanded) {
                return rendered;
            }
            serde_json::to_string_pretty(&expanded).unwrap_or_default()
        }
    }
}

/// A one-field error string often wraps another JSON document in escaped quotes.
fn render_sole_embedded(value: &Value) -> Option<String> {
    let map = value.as_object()?;
    if map.len() != 1 {
        return None;
    }
    let (key, child) = map.iter().next()?;
    if !matches!(
        key.as_str(),
        "error" | "message" | "detail" | "error_description"
    ) {
        return None;
    }
    let text = child.as_str()?.trim();
    let rendered = pretty_embedded_json(text);
    (rendered != text).then_some(rendered)
}

fn expand_pure_json_strings(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut expanded = serde_json::Map::new();
            for (key, child) in map {
                expanded.insert(key.clone(), expand_pure_json_strings(child));
            }
            Value::Object(expanded)
        }
        Value::Array(items) => Value::Array(items.iter().map(expand_pure_json_strings).collect()),
        Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.starts_with('{') || trimmed.starts_with('[') {
                if let Ok(inner) = serde_json::from_str::<Value>(trimmed) {
                    if inner.is_object() || inner.is_array() {
                        return expand_pure_json_strings(&inner);
                    }
                }
            }
            value.clone()
        }
        other => other.clone(),
    }
}

fn pretty_embedded_json(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let mut start = 0;
    while let Some(offset) = text[start..].find('{') {
        let index = start + offset;
        if let Ok(value) = serde_json::from_str::<Value>(&text[index..]) {
            let pretty = pretty_payload(&value);
            let prefix = text[..index].trim().trim_end_matches(':').trim();
            if prefix.is_empty() {
                return pretty;
            }
            if pretty.is_empty() {
                return prefix.to_owned();
            }
            return format!("{prefix}\n{pretty}");
        }
        start = index + 1;
    }
    text.to_owned()
}

fn truncate_detail(text: &str) -> String {
    let mut chars = text.chars();
    let truncated: String = chars.by_ref().take(PROVIDER_DETAIL_LIMIT).collect();
    if chars.next().is_some() {
        format!("{truncated}…")
    } else {
        truncated
    }
}

fn redact_credential_patterns(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut output = String::with_capacity(text.len());
    let mut index = 0;
    while index < chars.len() {
        if let Some(len) = credential_len(&chars, index) {
            output.push_str("[redacted]");
            index += len;
        } else {
            output.push(chars[index]);
            index += 1;
        }
    }
    output
}

fn credential_len(chars: &[char], index: usize) -> Option<usize> {
    if index > 0 && chars[index - 1].is_ascii_alphanumeric() {
        return None;
    }
    if let Some(len) = bearer_len(chars, index) {
        return Some(len);
    }
    for prefix in [
        "github_pat_",
        "sk-",
        "ghp_",
        "gho_",
        "ghu_",
        "ghs_",
        "ghr_",
        "xai-",
    ] {
        let prefix: Vec<char> = prefix.chars().collect();
        if chars[index..].starts_with(&prefix) {
            let mut end = index + prefix.len();
            while end < chars.len() && is_token_char(chars[end]) {
                end += 1;
            }
            if end - index - prefix.len() >= 8 {
                return Some(end - index);
            }
        }
    }
    if chars[index..].starts_with(&['A', 'K', 'I', 'A']) {
        let mut end = index + 4;
        while end < chars.len() && (chars[end].is_ascii_uppercase() || chars[end].is_ascii_digit())
        {
            end += 1;
        }
        if end - index == 20 {
            return Some(20);
        }
    }
    None
}

fn bearer_len(chars: &[char], index: usize) -> Option<usize> {
    const WORD: [char; 6] = ['b', 'e', 'a', 'r', 'e', 'r'];
    if chars.len() < index + WORD.len() {
        return None;
    }
    if !chars[index..index + WORD.len()]
        .iter()
        .zip(WORD)
        .all(|(ch, expected)| ch.to_ascii_lowercase() == expected)
    {
        return None;
    }
    let mut end = index + WORD.len();
    if end >= chars.len() || !chars[end].is_whitespace() {
        return None;
    }
    while end < chars.len() && chars[end].is_whitespace() {
        end += 1;
    }
    let token_start = end;
    while end < chars.len() && is_token_char(chars[end]) {
        end += 1;
    }
    (end - token_start >= 8).then_some(end - index)
}

fn is_token_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '.'
}

pub fn request_endpoint(config: &Config) -> Result<String, String> {
    let mut url = validated_endpoint(&config.endpoint)?;
    let path = url.path().trim_end_matches('/').to_owned();
    if !path.ends_with("/chat/completions") {
        url.set_path(&format!("{path}/chat/completions"));
    } else {
        url.set_path(&path);
    }
    Ok(url.into())
}

#[cfg(test)]
pub(super) fn parse_chat_completion(value: &Value) -> Result<GenerationResult, String> {
    let mut result =
        parse_raw_chat_completion(value, "LLM API response does not contain a commit message")?;
    result.message = validate_generated_message(&result.message)?;
    Ok(result)
}

fn parse_raw_chat_completion(value: &Value, empty_error: &str) -> Result<GenerationResult, String> {
    let message = value
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|message| !message.is_empty())
        .ok_or(empty_error)?;
    let usage = value.get("usage").and_then(token_usage_from_json);
    let model = value
        .get("model")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|model| !model.is_empty())
        .map(str::to_owned);
    Ok(GenerationResult {
        message: message.to_owned(),
        usage,
        model,
    })
}
