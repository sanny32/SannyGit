//! llm config implementation.
use super::*;

pub const DEFAULT_ENDPOINT: &str = "https://api.openai.com/v1";

/// Cap for one new untracked file inside a commit patch sent to the model.
pub const DEFAULT_MAX_NEW_FILE_CONTENT_BYTES: u32 = 64 * 1024;

pub const PATCH_BYTE_LIMITS: &[(u32, &str)] = &[
    (64 * 1024, "64 KiB"),
    (128 * 1024, "128 KiB"),
    (256 * 1024, "256 KiB"),
    (512 * 1024, "512 KiB"),
    (1024 * 1024, "1 MiB"),
];

pub fn patch_byte_limit_label(bytes: u32) -> String {
    PATCH_BYTE_LIMITS
        .iter()
        .find(|(value, _)| *value == bytes)
        .map(|(_, label)| (*label).to_owned())
        .unwrap_or_else(|| format!("{bytes} bytes"))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CommitGenerationScope {
    #[default]
    #[serde(rename = "panel")]
    FollowCommitPanel,
    #[serde(rename = "all")]
    AllChanges,
    #[serde(rename = "staged")]
    StagedOnly,
}

impl CommitGenerationScope {
    pub fn label(self) -> &'static str {
        match self {
            Self::FollowCommitPanel => "Same as commit panel",
            Self::AllChanges => "All changes",
            Self::StagedOnly => "Staged only",
        }
    }

    pub fn resolve(self, panel: crate::git::CommitContents) -> crate::git::CommitContents {
        match self {
            Self::FollowCommitPanel => panel,
            Self::AllChanges => crate::git::CommitContents::All,
            Self::StagedOnly => crate::git::CommitContents::Staged,
        }
    }
}

pub static PROVIDER_PRESETS: std::sync::LazyLock<Vec<ProviderPreset>> =
    std::sync::LazyLock::new(|| {
        serde_json::from_str(include_str!("../../assets/ai-providers.json"))
            .unwrap_or_else(|error| panic!("Invalid bundled AI provider presets: {error}"))
    });

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CommitMessageLanguage {
    #[default]
    #[serde(rename = "en")]
    English,
    #[serde(rename = "de")]
    German,
    #[serde(rename = "ru")]
    Russian,
    #[serde(rename = "zh-CN")]
    ChineseSimplified,
}

impl CommitMessageLanguage {
    pub const ALL: [Self; 4] = [
        Self::English,
        Self::German,
        Self::Russian,
        Self::ChineseSimplified,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::German => "Deutsch",
            Self::Russian => "Русский",
            Self::ChineseSimplified => "简体中文",
        }
    }

    pub fn instructions(self) -> String {
        let template = match self {
            Self::English => include_str!("../../assets/prompts/commit-message/en.txt"),
            Self::German => include_str!("../../assets/prompts/commit-message/de.txt"),
            Self::Russian => include_str!("../../assets/prompts/commit-message/ru.txt"),
            Self::ChineseSimplified => {
                include_str!("../../assets/prompts/commit-message/zh-CN.txt")
            }
        };
        template.trim().to_owned()
    }

    pub fn matches_instructions(self, text: &str) -> bool {
        self.instructions() == text.trim()
    }

    pub fn from_instructions(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|language| language.matches_instructions(text))
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Config {
    pub chatgpt_subscription: bool,
    pub subscription_provider: SubscriptionProvider,
    pub subscription_models: std::collections::BTreeMap<String, SubscriptionModelSettings>,
    pub endpoint: String,
    pub model: String,
    pub commit_message_language: CommitMessageLanguage,
    pub connect_timeout_seconds: u32,
    pub response_timeout_seconds: u32,
    pub max_patch_bytes: u32,
    pub generation_scope: CommitGenerationScope,
    pub include_branch_in_prompt: bool,
    pub patch_path_excludes: String,
    pub instructions: String,
    pub store_api_key: bool,
    #[serde(skip)]
    pub api_key: crate::secret_store::SecretString,
}

impl Default for Config {
    fn default() -> Self {
        let commit_message_language = CommitMessageLanguage::default();
        Self {
            chatgpt_subscription: false,
            subscription_provider: SubscriptionProvider::default(),
            subscription_models: Default::default(),
            endpoint: DEFAULT_ENDPOINT.into(),
            model: DEFAULT_MODEL.into(),
            commit_message_language,
            connect_timeout_seconds: 10,
            response_timeout_seconds: 60,
            max_patch_bytes: DEFAULT_MAX_PATCH_BYTES,
            generation_scope: CommitGenerationScope::default(),
            include_branch_in_prompt: false,
            patch_path_excludes: String::new(),
            instructions: commit_message_language.instructions(),
            store_api_key: true,
            api_key: crate::secret_store::SecretString::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum SubscriptionProvider {
    #[default]
    ChatGpt,
    Copilot,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct SubscriptionModelSettings {
    pub model: String,
    pub reasoning_effort: String,
}

impl Config {
    pub const CONNECT_TIMEOUT_RANGE: std::ops::RangeInclusive<u32> = 1..=300;

    pub fn connect_timeout(&self) -> std::time::Duration {
        let range = Self::CONNECT_TIMEOUT_RANGE;
        std::time::Duration::from_secs(
            self.connect_timeout_seconds
                .clamp(*range.start(), *range.end())
                .into(),
        )
    }

    pub const RESPONSE_TIMEOUT_RANGE: std::ops::RangeInclusive<u32> = 1..=1800;

    pub fn response_timeout(&self) -> std::time::Duration {
        let range = Self::RESPONSE_TIMEOUT_RANGE;
        std::time::Duration::from_secs(
            self.response_timeout_seconds
                .clamp(*range.start(), *range.end())
                .into(),
        )
    }

    pub fn apply_commit_message_language(&mut self, language: CommitMessageLanguage) {
        self.commit_message_language = language;
        self.instructions = language.instructions();
    }

    pub fn selected_commit_message_language(&self) -> CommitMessageLanguage {
        CommitMessageLanguage::from_instructions(&self.instructions)
            .unwrap_or(self.commit_message_language)
    }

    pub fn max_patch_bytes(&self) -> usize {
        self.max_patch_bytes as usize
    }

    pub fn patch_path_excludes(&self) -> Vec<String> {
        self.patch_path_excludes
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect()
    }

    pub fn commit_context_matches(&self, other: &Self) -> bool {
        self.max_patch_bytes == other.max_patch_bytes
            && self.generation_scope == other.generation_scope
            && self.include_branch_in_prompt == other.include_branch_in_prompt
            && self.patch_path_excludes == other.patch_path_excludes
    }

    pub fn is_local(&self) -> bool {
        reqwest::Url::parse(self.endpoint.trim())
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
            .is_some_and(|host| {
                host.eq_ignore_ascii_case("localhost")
                    || host
                        .trim_matches(['[', ']'])
                        .parse::<std::net::IpAddr>()
                        .is_ok_and(|address| address.is_loopback())
            })
    }

    pub fn validate_connection(&self) -> Result<(), String> {
        if !self.chatgpt_subscription {
            validated_endpoint(&self.endpoint)?;
            if self.model.trim().is_empty() {
                return Err("Enter an LLM model name".into());
            }
        }
        if !PATCH_BYTE_LIMITS
            .iter()
            .any(|(limit, _)| *limit == self.max_patch_bytes)
        {
            return Err("Choose a supported commit context size".into());
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        self.validate_connection()?;
        if self.instructions.trim().is_empty() {
            return Err("Enter instructions for commit message generation".into());
        }
        Ok(())
    }
}

pub fn base_endpoint(endpoint: &str) -> &str {
    let endpoint = endpoint.trim().trim_end_matches('/');
    endpoint
        .strip_suffix("/chat/completions")
        .unwrap_or(endpoint)
}

pub(super) fn validated_endpoint(endpoint: &str) -> Result<reqwest::Url, String> {
    let url = reqwest::Url::parse(endpoint.trim())
        .map_err(|_| "Enter a valid LLM endpoint URL".to_owned())?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err("LLM endpoint must use http:// or https://".into());
    }
    if !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("LLM endpoint must not contain credentials, a query or a fragment. Use the API key field for authentication.".into());
    }
    let local = Config {
        endpoint: url.to_string(),
        ..Config::default()
    }
    .is_local();
    if url.scheme() == "http" && !local {
        return Err("LLM endpoints outside loopback require HTTPS".into());
    }
    Ok(url)
}
