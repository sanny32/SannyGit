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
    let mut result = parse_raw_chat_completion(&read_api_response(response).await?, empty_error)?;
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
        parse_models(&read_api_response(response).await?)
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

pub(crate) async fn read_api_response(mut response: reqwest::Response) -> Result<Value, String> {
    let status = response.status();
    if !status.is_success() {
        return Err(api_error(status.as_u16()));
    }
    let bytes = read_response_body(&mut response).await?;
    serde_json::from_slice(&bytes)
        .map_err(|error| format!("LLM API returned invalid JSON: {error}"))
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

pub(super) fn api_error(status: u16) -> String {
    format!(
        "LLM API returned HTTP {status}. Check the endpoint, model, API key and provider limits. Provider error details are hidden because they may contain credentials or submitted changes."
    )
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
