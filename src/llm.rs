use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

mod assistant;
mod client;
mod config;
mod conflict;
mod credentials;
mod prompt;
mod tag_suggestion;
mod usage;

pub use assistant::{
    explain_commit, explain_diff, generate_stash_description, reword_commit_message,
    AssistantResult,
};
#[cfg(test)]
use client::api_error;
use client::chat_completions_endpoint;
pub(crate) use client::format_provider_failure;
pub use client::generate;
pub use client::list_models;
pub use client::models_endpoint;
#[cfg(test)]
use client::parse_chat_completion;
#[cfg(test)]
use client::parse_models;
pub(crate) use client::read_api_response;
pub(crate) use client::read_error_text;
use client::read_response_body;
pub(crate) use client::redact_secrets;
pub use client::request_endpoint;
pub(crate) use client::token_usage_from_json;
pub use client::GenerationResult;
pub(crate) use client::PROVIDER_DETAILS_SEPARATOR;
pub(crate) use client::PROVIDER_LOG_SEPARATOR;
pub use config::base_endpoint;
pub use config::patch_byte_limit_label;
use config::validated_endpoint;
pub use config::CommitGenerationScope;
pub use config::CommitMessageLanguage;
pub use config::Config;
pub use config::SubscriptionModelSettings;
pub use config::SubscriptionProvider;
pub use config::DEFAULT_ENDPOINT;
pub use config::DEFAULT_MAX_NEW_FILE_CONTENT_BYTES;
pub use config::PATCH_BYTE_LIMITS;
pub use config::PROVIDER_PRESETS;
pub use conflict::{solve_conflict, ConflictSolveResult};
#[cfg(not(target_os = "macos"))]
use credentials::credential_entry;
#[cfg(test)]
use credentials::credential_user;
#[cfg(test)]
#[cfg(any(target_os = "macos", test))]
use credentials::load_api_key_from_stores;
pub use credentials::load_api_key_if_needed;
#[cfg(not(target_os = "macos"))]
use credentials::load_secret;
#[cfg(target_os = "macos")]
use credentials::macos_credentials;
#[cfg(test)]
use credentials::restore_credential;
pub use credentials::save_api_key;
use credentials::save_secret;
#[cfg(test)]
#[cfg(any(target_os = "macos", test))]
use credentials::with_keychain_fallback;
#[cfg(test)]
#[cfg(any(target_os = "macos", test))]
use credentials::ProtectedKeychainError;
pub use prompt::generation_user_content;
pub use prompt::prepare_patch_for_llm;
#[cfg(test)]
use prompt::request_body;
pub(crate) use prompt::validate_generated_message;
pub use tag_suggestion::suggest_tag;
pub use tag_suggestion::tag_suggestion_prompt;
pub use tag_suggestion::TagSuggestion;
pub use usage::{
    format_token_count, format_token_count_u64, model_usage_key, provider_usage_key,
    provider_usage_label, SessionTokenUsage, TokenTotals, TokenUsage, TokenUsageStats,
};

pub mod chatgpt;

pub mod copilot;

pub const DEFAULT_MODEL: &str = "gpt-4.1-mini";

pub const DEFAULT_MAX_PATCH_BYTES: u32 = 256 * 1024;

const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

const KEYRING_SERVICE: &str = "SannyGit";

#[cfg(target_os = "macos")]
const PROTECTED_KEYRING_SERVICE: &str = "SannyGit LLM API keys";

const LEGACY_KEYRING_USER: &str = "llm-api-key";

const COPILOT_KEYRING_USER: &str = "github-copilot-oauth";

#[derive(Deserialize)]
pub struct ProviderPreset {
    pub name: String,
    pub endpoint: String,
    pub model: String,
}

// Keep the saved model as a fallback for credentials from older versions.
// A model selected in settings takes precedence without reading the key.
// Plain secrets from older versions remain readable.
#[derive(Deserialize, Serialize)]
struct SavedCredential {
    model: String,
    api_key: String,
}

#[cfg(test)]
std::thread_local! {
    pub(crate) static CREDENTIAL_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod tests;
