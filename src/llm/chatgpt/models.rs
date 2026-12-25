use super::{
    client, http_error_with_body,
    oauth::{read_json, send},
    runtime, RESOURCE,
};
use crate::llm::{read_response_body, token_usage_from_json, Config, GenerationResult};
use reqwest::Client;
use serde_json::{json, Value};
pub const PROVIDER_ID: &str = "openai-chatgpt";
pub const REASONING_EFFORT_XHIGH: &str = "xhigh";

pub struct Model {
    pub slug: String,
    pub display_name: String,
    pub reasoning_efforts: Vec<String>,
    pub(crate) input_cost_rank: u32,
}

const EFFORT_COST_ORDER: &[&str] = &[
    "none",
    "minimal",
    "low",
    "medium",
    "high",
    REASONING_EFFORT_XHIGH,
    "max",
];

pub fn list_models() -> Result<Vec<Model>, String> {
    let runtime = runtime()?;
    let token = super::access_token(&runtime)?;
    runtime.block_on(async { fetch_models(&client()?, &token).await })
}

async fn fetch_models(client: &Client, token: &str) -> Result<Vec<Model>, String> {
    let catalog = read_json(
        client.get(format!("{RESOURCE}/models")).bearer_auth(token),
        &[token],
    )
    .await?;
    parse_models(&catalog)
}

pub(super) fn parse_models(catalog: &Value) -> Result<Vec<Model>, String> {
    let models: Vec<_> = catalog["models"]
        .as_array()
        .ok_or("ChatGPT returned an invalid model list")?
        .iter()
        .filter(|entry| entry["visibility"] == "list")
        .filter_map(|entry| {
            let slug = entry["slug"].as_str().filter(|slug| !slug.is_empty())?;
            let display_name = entry["display_name"].as_str().unwrap_or(slug);
            let reasoning_efforts =
                if let Some(levels) = entry["supported_reasoning_levels"].as_array() {
                    levels
                        .iter()
                        .filter_map(|level| level.as_str().or_else(|| level["effort"].as_str()))
                        .filter(|effort| {
                            matches!(
                                *effort,
                                "none" | "minimal" | "low" | "medium" | "high" | "xhigh" | "max"
                            )
                        })
                        .map(str::to_owned)
                        .collect()
                } else {
                    documented_reasoning_efforts(slug)
                        .iter()
                        .map(|effort| (*effort).to_owned())
                        .collect()
                };
            Some(Model {
                slug: slug.into(),
                display_name: display_name.into(),
                reasoning_efforts,
                input_cost_rank: parse_input_cost_rank(entry, slug),
            })
        })
        .collect();
    if models.is_empty() {
        return Err("No eligible models were returned for this ChatGPT account".into());
    }
    Ok(models)
}

fn parse_input_cost_rank(entry: &Value, slug: &str) -> u32 {
    for key in ["input_cost_per_million", "input_price_per_million"] {
        if let Some(price) = entry.get(key).and_then(Value::as_f64) {
            return price.clamp(0.0, f64::from(u32::MAX)) as u32;
        }
    }
    if let Some(price) = entry
        .get("pricing")
        .and_then(|pricing| pricing.get("input_per_million"))
        .and_then(Value::as_f64)
    {
        return price.clamp(0.0, f64::from(u32::MAX)) as u32;
    }
    documented_model_cost_rank(slug)
}

fn documented_model_cost_rank(slug: &str) -> u32 {
    match slug {
        "gpt-6-luna" => 10,
        "gpt-6.1-terra" => 50,
        "gpt-6.2-sol" | "gpt-6.1-sol" | "gpt-6-sol" => 200,
        "gpt-6.2-astra" | "gpt-6-astra" => 800,
        _ => u32::MAX,
    }
}

impl Model {
    fn cost_rank(&self) -> u32 {
        self.input_cost_rank
    }
}

pub fn cheapest_model(models: &[Model]) -> Option<&Model> {
    models
        .iter()
        .min_by_key(|model| (model.cost_rank(), model.slug.as_str()))
}

pub fn cheapest_effort(model: &Model) -> Option<&str> {
    model
        .reasoning_efforts
        .iter()
        .min_by_key(|effort| {
            EFFORT_COST_ORDER
                .iter()
                .position(|level| level == effort)
                .unwrap_or(EFFORT_COST_ORDER.len())
        })
        .map(String::as_str)
}

fn documented_reasoning_efforts(slug: &str) -> &'static [&'static str] {
    match slug {
        "gpt-6.2-sol" | "gpt-6.2-astra" | "gpt-6.1-sol" => {
            &["low", "medium", "high", "xhigh", "max"]
        }
        "gpt-6.1-terra" | "gpt-6-luna" | "gpt-6-sol" => {
            &["none", "low", "medium", "high", "xhigh", "max"]
        }
        _ => &[],
    }
}

pub fn selected_model<'a>(models: &'a [Model], slug: &str) -> Option<&'a Model> {
    if slug.is_empty() {
        cheapest_model(models)
    } else {
        models.iter().find(|model| model.slug == slug)
    }
}

pub(in crate::llm) async fn complete_prompt(
    config: &Config,
    instructions: &str,
    user_content: &str,
    token: &str,
    empty_error: &str,
    failed_error: &str,
    incomplete_error: &str,
) -> Result<GenerationResult, String> {
    let client = super::client_builder()
        .connect_timeout(config.connect_timeout())
        .build()
        .map_err(|_| "Cannot initialize the ChatGPT HTTP client")?;
    let models = fetch_models(&client, token).await?;
    let body = prompt_request_body(config, instructions, user_content, &models)?;
    let requested_model = body["model"].as_str().map(str::to_owned);
    let mut response = send(
        client
            .post(format!("{RESOURCE}/responses"))
            .bearer_auth(token)
            .json(&body),
    )
    .await?;
    if !response.status().is_success() {
        let status = response.status();
        let body = crate::llm::read_error_text(&mut response).await;
        return Err(http_error_with_body(status, &body, &[token]));
    }
    let mut result = parse_raw_response(
        &read_response_body(&mut response).await?,
        empty_error,
        failed_error,
        incomplete_error,
    )?;
    if result.model.is_none() {
        result.model = requested_model;
    }
    Ok(result)
}

#[cfg(test)]
pub(super) fn request_body(
    config: &Config,
    patch: &str,
    branch: Option<&str>,
    models: &[Model],
) -> Result<Value, String> {
    let user_content = crate::llm::generation_user_content(config, patch, branch);
    prompt_request_body(config, config.instructions.trim(), &user_content, models)
}

fn prompt_request_body(
    config: &Config,
    instructions: &str,
    user_content: &str,
    models: &[Model],
) -> Result<Value, String> {
    let settings = config.subscription_models.get(PROVIDER_ID);
    let slug = settings.map_or("", |settings| settings.model.as_str());
    let model = selected_model(models, slug)
        .ok_or("The selected ChatGPT model is unavailable. Choose another model in AI settings.")?;
    let effort = if slug.is_empty() {
        cheapest_effort(model).unwrap_or("")
    } else {
        settings.map_or("", |settings| settings.reasoning_effort.as_str())
    };
    let mut body = json!({
        "model": model.slug,
        "instructions": instructions,
        "input": [{
            "role": "user",
            "content": user_content
        }],
        "store": false,
        "stream": true
    });
    if !effort.is_empty() {
        if !model
            .reasoning_efforts
            .iter()
            .any(|allowed| allowed == effort)
        {
            return Err("The selected ChatGPT model does not support that reasoning effort. Choose another level in AI settings.".into());
        }
        body["reasoning"] = json!({ "effort": effort });
    }
    Ok(body)
}

#[cfg(test)]
pub(super) fn parse_response(body: &[u8]) -> Result<GenerationResult, String> {
    let mut result = parse_raw_response(
        body,
        "ChatGPT did not return a commit message",
        "ChatGPT could not complete the commit message.",
        "The ChatGPT response ended before the commit message was complete",
    )?;
    result.message = crate::llm::validate_generated_message(&result.message)?;
    Ok(result)
}

fn parse_raw_response(
    body: &[u8],
    empty_error: &str,
    failed_error: &str,
    incomplete_error: &str,
) -> Result<GenerationResult, String> {
    let mut message = String::new();
    let body = std::str::from_utf8(body).map_err(|_| "ChatGPT returned invalid response text")?;
    for data in body.lines().filter_map(|line| line.strip_prefix("data:")) {
        let event: Value = serde_json::from_str(data.trim())
            .map_err(|_| "ChatGPT returned an invalid response event")?;
        match event["type"].as_str() {
            Some("response.output_text.delta") => {
                message.push_str(
                    event["delta"]
                        .as_str()
                        .ok_or("ChatGPT returned invalid response text")?,
                );
            }
            Some("response.completed") => {
                let message = message.trim();
                if message.is_empty() {
                    return Err(empty_error.into());
                }
                let usage = event
                    .pointer("/response/usage")
                    .and_then(token_usage_from_json);
                let model = event
                    .pointer("/response/model")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|model| !model.is_empty())
                    .map(str::to_owned);
                return Ok(GenerationResult {
                    message: message.into(),
                    usage,
                    model,
                });
            }
            Some("response.failed" | "response.incomplete" | "error") => {
                let code = event
                    .pointer("/response/error/code")
                    .or_else(|| event.pointer("/error/code"))
                    .or_else(|| event.get("code"))
                    .and_then(Value::as_str);
                let base = match code {
                    Some(
                        "subscription_sharing_usage_limit_exceeded"
                        | "subscription_sharing_usage_unavailable",
                    ) => {
                        "ChatGPT plan usage is unavailable or its limit was reached. Check ChatGPT Settings > Usage."
                    }
                    _ => failed_error,
                };
                return Err(crate::llm::format_provider_failure(
                    base,
                    &event.to_string(),
                    &[],
                ));
            }
            _ => {}
        }
    }
    Err(incomplete_error.into())
}
