//! Token usage counters, formatting, and provider attribution.
use super::{base_endpoint, Config, SubscriptionProvider, PROVIDER_PRESETS};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const PROVIDER_KEY_CHATGPT: &str = "chatgpt_subscription";
pub const PROVIDER_KEY_COPILOT: &str = "copilot_subscription";
pub const PROVIDER_KEY_LOCAL: &str = "local";
pub const PROVIDER_KEY_CUSTOM: &str = "custom";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TokenUsage {
    pub input: u32,
    pub output: u32,
    pub total: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TokenTotals {
    pub requests: u64,
    pub input: u64,
    pub output: u64,
    pub total: u64,
}

impl TokenTotals {
    pub fn from_usage(usage: TokenUsage) -> Self {
        Self {
            requests: 1,
            input: u64::from(usage.input),
            output: u64::from(usage.output),
            total: u64::from(usage.total),
        }
    }

    pub fn record(&mut self, usage: TokenUsage) {
        self.requests = self.requests.saturating_add(1);
        self.input = self.input.saturating_add(u64::from(usage.input));
        self.output = self.output.saturating_add(u64::from(usage.output));
        self.total = self.total.saturating_add(u64::from(usage.total));
    }

    pub fn is_empty(self) -> bool {
        self.requests == 0 && self.input == 0 && self.output == 0 && self.total == 0
    }
}

/// Lifetime token usage counters persisted across application restarts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TokenUsageStats {
    pub total: TokenTotals,
    pub by_provider: BTreeMap<String, TokenTotals>,
    pub by_model: BTreeMap<String, TokenTotals>,
    pub by_repository: BTreeMap<String, TokenTotals>,
    pub by_repository_model: BTreeMap<String, BTreeMap<String, TokenTotals>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub by_repository_provider: BTreeMap<String, BTreeMap<String, TokenTotals>>,
}

impl TokenUsageStats {
    pub fn record(
        &mut self,
        usage: TokenUsage,
        provider_key: &str,
        model_key: &str,
        repository: Option<&str>,
    ) {
        self.total.record(usage);
        if !provider_key.is_empty() {
            self.by_provider
                .entry(provider_key.to_owned())
                .or_default()
                .record(usage);
        }
        let model_key = model_key.trim();
        if !model_key.is_empty() {
            self.by_model
                .entry(model_key.to_owned())
                .or_default()
                .record(usage);
        }
        if let Some(path) = repository.filter(|path| !path.is_empty()) {
            let key = self
                .by_repository
                .keys()
                .find(|existing| crate::repository::same_path(existing, path))
                .cloned()
                .unwrap_or_else(|| path.to_owned());
            self.by_repository
                .entry(key.clone())
                .or_default()
                .record(usage);
            if !model_key.is_empty() {
                self.by_repository_model
                    .entry(key.clone())
                    .or_default()
                    .entry(model_key.to_owned())
                    .or_default()
                    .record(usage);
            }
            if !provider_key.is_empty() {
                self.by_repository_provider
                    .entry(key)
                    .or_default()
                    .entry(provider_key.to_owned())
                    .or_default()
                    .record(usage);
            }
        }
    }

    pub fn repository(&self, path: &str) -> TokenTotals {
        let mut combined = TokenTotals::default();
        for (stored, totals) in &self.by_repository {
            if crate::repository::same_path(stored, path) {
                combined.requests = combined.requests.saturating_add(totals.requests);
                combined.input = combined.input.saturating_add(totals.input);
                combined.output = combined.output.saturating_add(totals.output);
                combined.total = combined.total.saturating_add(totals.total);
            }
        }
        combined
    }

    pub fn repository_models(&self, path: &str) -> BTreeMap<String, TokenTotals> {
        combine_repository_breakdown(&self.by_repository_model, path)
    }

    pub fn repository_providers(&self, path: &str) -> BTreeMap<String, TokenTotals> {
        combine_repository_breakdown(&self.by_repository_provider, path)
    }

    pub fn clear(&mut self) {
        self.total = TokenTotals::default();
        self.by_provider.clear();
        self.by_model.clear();
        self.by_repository.clear();
        self.by_repository_model.clear();
        self.by_repository_provider.clear();
    }

    pub fn clear_repository(&mut self, path: &str) {
        self.by_repository
            .retain(|stored, _| !crate::repository::same_path(stored, path));
        self.by_repository_model
            .retain(|stored, _| !crate::repository::same_path(stored, path));
        self.by_repository_provider
            .retain(|stored, _| !crate::repository::same_path(stored, path));
    }

    pub fn is_empty(&self) -> bool {
        self.total.is_empty()
            && self.by_provider.is_empty()
            && self.by_model.is_empty()
            && self.by_repository.is_empty()
            && self.by_repository_model.is_empty()
            && self.by_repository_provider.is_empty()
    }
}

fn combine_repository_breakdown(
    entries: &BTreeMap<String, BTreeMap<String, TokenTotals>>,
    path: &str,
) -> BTreeMap<String, TokenTotals> {
    let mut combined = BTreeMap::<String, TokenTotals>::new();
    for (stored, buckets) in entries {
        if crate::repository::same_path(stored, path) {
            for (key, totals) in buckets {
                let entry = combined.entry(key.clone()).or_default();
                entry.requests = entry.requests.saturating_add(totals.requests);
                entry.input = entry.input.saturating_add(totals.input);
                entry.output = entry.output.saturating_add(totals.output);
                entry.total = entry.total.saturating_add(totals.total);
            }
        }
    }
    combined
}

/// Token usage recorded during the current application run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionTokenUsage {
    pub last: Option<TokenUsage>,
    pub last_model: Option<String>,
    pub total: TokenTotals,
    pub by_repository: BTreeMap<String, TokenTotals>,
}

impl SessionTokenUsage {
    pub fn record(&mut self, usage: TokenUsage, model_key: &str, repository: Option<&str>) {
        self.last = Some(usage);
        let model_key = model_key.trim();
        self.last_model = (!model_key.is_empty()).then(|| model_key.to_owned());
        self.total.record(usage);
        if let Some(path) = repository.filter(|path| !path.is_empty()) {
            let key = self
                .by_repository
                .keys()
                .find(|existing| crate::repository::same_path(existing, path))
                .cloned()
                .unwrap_or_else(|| path.to_owned());
            self.by_repository.entry(key).or_default().record(usage);
        }
    }

    pub fn repository(&self, path: &str) -> TokenTotals {
        let mut combined = TokenTotals::default();
        for (stored, totals) in &self.by_repository {
            if crate::repository::same_path(stored, path) {
                combined.requests = combined.requests.saturating_add(totals.requests);
                combined.input = combined.input.saturating_add(totals.input);
                combined.output = combined.output.saturating_add(totals.output);
                combined.total = combined.total.saturating_add(totals.total);
            }
        }
        combined
    }

    pub fn clear(&mut self) {
        self.last = None;
        self.last_model = None;
        self.total = TokenTotals::default();
        self.by_repository.clear();
    }

    pub fn clear_repository(&mut self, path: &str) {
        self.by_repository
            .retain(|stored, _| !crate::repository::same_path(stored, path));
    }

    pub fn is_empty(&self) -> bool {
        self.last.is_none() && self.total.is_empty() && self.by_repository.is_empty()
    }
}

pub fn format_token_count(tokens: u32) -> String {
    format_token_count_u64(u64::from(tokens))
}

pub fn format_token_count_u64(tokens: u64) -> String {
    if tokens < 1_000 {
        return tokens.to_string();
    }
    if tokens < 1_000_000 {
        let thousands = tokens as f64 / 1_000.0;
        if tokens.is_multiple_of(1_000) {
            format!("{}k", tokens / 1_000)
        } else if thousands >= 100.0 {
            format!("{:.0}k", thousands)
        } else {
            format!("{:.1}k", thousands)
        }
    } else {
        format!("{:.1}M", tokens as f64 / 1_000_000.0)
    }
}

/// Stable provider identifier for token statistics without storing raw custom URLs.
pub fn provider_usage_key(config: &Config) -> String {
    if config.chatgpt_subscription {
        return match config.subscription_provider {
            SubscriptionProvider::ChatGpt => PROVIDER_KEY_CHATGPT.into(),
            SubscriptionProvider::Copilot => PROVIDER_KEY_COPILOT.into(),
        };
    }
    let endpoint = base_endpoint(&config.endpoint);
    if let Some(preset) = PROVIDER_PRESETS
        .iter()
        .find(|preset| preset.endpoint == endpoint)
    {
        return preset.name.clone();
    }
    if config.is_local() {
        PROVIDER_KEY_LOCAL.into()
    } else {
        PROVIDER_KEY_CUSTOM.into()
    }
}

pub fn provider_usage_label(key: &str) -> String {
    match key {
        PROVIDER_KEY_CHATGPT => "OpenAI (ChatGPT)".into(),
        PROVIDER_KEY_COPILOT => "GitHub Copilot".into(),
        PROVIDER_KEY_LOCAL => crate::i18n::tr_msg("Local server"),
        PROVIDER_KEY_CUSTOM => crate::i18n::tr_msg("Custom endpoint"),
        other => other.to_owned(),
    }
}

/// Model identifier for token statistics, preferring the model reported by the provider.
pub fn model_usage_key(config: &Config, reported_model: Option<&str>) -> String {
    if let Some(model) = reported_model.map(str::trim).filter(|m| !m.is_empty()) {
        return model.to_owned();
    }
    if config.chatgpt_subscription {
        return match config.subscription_provider {
            SubscriptionProvider::Copilot => super::copilot::MODEL.into(),
            SubscriptionProvider::ChatGpt => config
                .subscription_models
                .get(super::chatgpt::PROVIDER_ID)
                .map(|settings| settings.model.trim())
                .filter(|model| !model.is_empty())
                .unwrap_or_default()
                .to_owned(),
        };
    }
    config.model.trim().to_owned()
}
