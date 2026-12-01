//! llm prompt implementation.
use super::*;

pub fn prepare_patch_for_llm(config: &Config, patch: String) -> Result<String, String> {
    let limit = config.max_patch_bytes();
    if patch.len() <= limit {
        return Ok(patch);
    }
    Err(format!(
        "The commit diff exceeds the {} KiB LLM request limit",
        limit / 1024
    ))
}

pub fn generation_user_content(config: &Config, patch: &str, branch: Option<&str>) -> String {
    let mut text = String::from("Generate a commit message for these changes:");
    if config.include_branch_in_prompt {
        if let Some(branch) = branch.filter(|name| !name.is_empty()) {
            text.push_str("\n\nRepository branch: ");
            text.push_str(branch);
        }
    }
    text.push_str("\n\n");
    text.push_str(patch);
    text
}

#[cfg(test)]
pub(super) fn request_body(config: &Config, patch: &str, branch: Option<&str>) -> Value {
    json!({
        "model": config.model.trim(),
        "stream": false,
        "messages": [
            { "role": "system", "content": config.instructions.trim() },
            { "role": "user", "content": generation_user_content(config, patch, branch) }
        ]
    })
}

pub(crate) fn validate_generated_message(message: &str) -> Result<String, String> {
    let message = message.trim();
    crate::git::validate_message(message)?;
    Ok(message.to_owned())
}
