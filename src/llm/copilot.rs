#[cfg(target_os = "macos")]
mod keychain;
mod oauth;
mod session;

pub use self::oauth::DevicePrompt;
use self::oauth::{connect, github_client, github_post};
#[cfg(test)]
use self::oauth::{poll_device_token, request_device_code, valid_verification_uri};
pub(super) use self::session::access_token;
use std::sync::{atomic::AtomicBool, Arc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
#[cfg(test)]
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
    time::Instant,
};

#[cfg(test)]
use super::generation_user_content;
#[cfg(not(target_os = "macos"))]
use super::load_secret;
use super::{save_secret, token_usage_from_json, Config, GenerationResult, COPILOT_KEYRING_USER};

const DEVICE_CODE_URL: &str = "https://github.com/login/device/code";
const OAUTH_TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const DEVICE_GRANT_TYPE: &str = "urn:ietf:params:oauth:grant-type:device_code";
const SESSION_TOKEN_URL: &str = "https://api.github.com/copilot_internal/v2/token";
const DEFAULT_CHAT_URL: &str = "https://api.githubcopilot.com/chat/completions";
const DEFAULT_CLIENT_ID: &str = "Ov23litfi6abHvriXjB1";
const MAX_LOGIN_TIME: Duration = Duration::from_secs(900);
pub(super) const MODEL: &str = "gpt-4.1";
/// Identity the Copilot chat endpoint accepts for an app OAuth token.
const CLIENT_IDENTITY: &str = "copilot/1.0.114";
static SESSION: tokio::sync::Mutex<Option<Credential>> = tokio::sync::Mutex::const_new(None);

const SIGN_IN_AGAIN: &str = "Sign in to GitHub Copilot again in Settings → AI.";
pub(crate) const SIGN_IN_CANCELED: &str = "GitHub Copilot sign-in canceled";

pub(super) async fn complete_prompt(
    config: &Config,
    instructions: &str,
    user_content: &str,
    github_token: &str,
    empty_error: &str,
) -> Result<GenerationResult, String> {
    let client = api_client(config.connect_timeout())?;
    let session = copilot_session(&client, github_token).await?;
    let body = prompt_request_body(instructions, user_content);
    let response = client
        .post(&session.chat_url)
        .bearer_auth(&session.token)
        .headers(identity_headers(true))
        .json(&body)
        .send()
        .await
        .map_err(|error| format!("GitHub Copilot request failed: {}", error.without_url()))?;
    let secrets = [github_token, session.token.as_str()];
    parse_raw_reply(
        &super::read_api_response(response, &secrets)
            .await
            .map_err(copilot_api_error)?,
        empty_error,
    )
}

#[derive(Deserialize)]
struct SessionToken {
    token: String,
    endpoints: Option<TokenEndpoints>,
}

#[derive(Deserialize)]
struct TokenEndpoints {
    api: Option<String>,
}

struct CopilotSession {
    token: String,
    chat_url: String,
}

impl Drop for CopilotSession {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.token.zeroize();
    }
}

fn identity_headers(chat: bool) -> HeaderMap {
    let mut headers = HeaderMap::new();
    let mut insert = |name: &'static str, value: &'static str| {
        headers.insert(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    };
    insert("user-agent", CLIENT_IDENTITY);
    insert("editor-version", CLIENT_IDENTITY);
    insert("copilot-integration-id", "copilot-developer-cli");
    insert("copilot-harness-id", "copilot-sdk");
    if chat {
        insert("openai-intent", "conversation-agent");
        insert("x-initiator", "user");
        insert("x-github-api-version", "2026-08-01");
    }
    headers
}

fn direct_session(github_token: &str) -> CopilotSession {
    CopilotSession {
        token: github_token.to_owned(),
        chat_url: DEFAULT_CHAT_URL.to_owned(),
    }
}

async fn copilot_session(
    client: &reqwest::Client,
    github_token: &str,
) -> Result<CopilotSession, String> {
    // This app's OAuth token cannot mint a Copilot session token. Individual
    // plans answer that exchange with 403, while the chat endpoint accepts the
    // same token when the request carries the Copilot CLI identity.
    let mut response = client
        .get(SESSION_TOKEN_URL)
        .header(
            reqwest::header::AUTHORIZATION,
            format!("token {github_token}"),
        )
        .header(reqwest::header::ACCEPT, "application/json")
        .headers(identity_headers(false))
        .send()
        .await
        .map_err(|_| "Cannot reach GitHub Copilot. Check your connection.".to_string())?;
    if !response.status().is_success() {
        return Ok(direct_session(github_token));
    }
    let bytes = oauth::read_bounded_bytes(&mut response, 256 * 1024)
        .await
        .map_err(|_| "GitHub Copilot returned an invalid session.".to_string())?;
    let body: SessionToken = serde_json::from_slice(&bytes)
        .map_err(|_| "GitHub Copilot returned an invalid session.".to_string())?;
    if body.token.trim().is_empty() {
        return Err("GitHub Copilot returned an invalid session.".into());
    }
    let chat_url = chat_url(body.endpoints.and_then(|endpoints| endpoints.api))?;
    Ok(CopilotSession {
        token: body.token,
        chat_url,
    })
}

fn chat_url(api: Option<String>) -> Result<String, String> {
    let Some(api) = api.filter(|api| !api.trim().is_empty()) else {
        return Ok(DEFAULT_CHAT_URL.to_owned());
    };
    let mut url = reqwest::Url::parse(api.trim())
        .map_err(|_| "GitHub Copilot returned an unsupported API endpoint.".to_owned())?;
    let host = url.host_str().unwrap_or_default();
    let allowed = host == "githubcopilot.com" || host.ends_with(".githubcopilot.com");
    if url.scheme() != "https"
        || !allowed
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("GitHub Copilot returned an unsupported API endpoint.".into());
    }
    let path = url.path().trim_end_matches('/');
    let path = if path.is_empty() || path == "/" {
        "/chat/completions".to_owned()
    } else {
        format!("{path}/chat/completions")
    };
    url.set_path(&path);
    Ok(url.into())
}

#[cfg(test)]
fn request_body(config: &Config, patch: &str, branch: Option<&str>) -> Value {
    prompt_request_body(
        config.instructions.trim(),
        &generation_user_content(config, patch, branch),
    )
}

fn prompt_request_body(instructions: &str, user_content: &str) -> Value {
    json!({
        "model": MODEL,
        "stream": false,
        "messages": [
            { "role": "system", "content": instructions },
            { "role": "user", "content": user_content }
        ]
    })
}

fn parse_raw_reply(value: &Value, empty_error: &str) -> Result<GenerationResult, String> {
    let message = value
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|message| !message.is_empty())
        .ok_or(empty_error)?;
    let model = value
        .get("model")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|model| !model.is_empty())
        .map(str::to_owned)
        .or_else(|| Some(MODEL.to_owned()));
    Ok(GenerationResult {
        message: message.to_owned(),
        usage: value.get("usage").and_then(token_usage_from_json),
        model,
    })
}

fn copilot_api_error(error: String) -> String {
    if error.starts_with("LLM API returned HTTP 401")
        || error.starts_with("LLM API returned HTTP 403")
    {
        format!("{SIGN_IN_AGAIN}\n{error}")
    } else {
        error
    }
}

fn api_client(connect_timeout: Duration) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(connect_timeout)
        .build()
        .map_err(|_| "Cannot initialize the GitHub Copilot connection.".to_string())
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TokenReply {
    Token(AccessTokenResponse),
    Error {
        error: String,
        interval: Option<u64>,
    },
}

#[derive(Deserialize)]
struct AccessTokenResponse {
    access_token: String,
    expires_in: Option<u64>,
    refresh_token: Option<String>,
    refresh_token_expires_in: Option<u64>,
}

#[derive(Deserialize, Serialize)]
struct Credential {
    access_token: String,
    expires_at: Option<u64>,
    refresh_token: Option<String>,
    refresh_expires_at: Option<u64>,
    client_id: Option<String>,
}

impl Drop for Credential {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.access_token.zeroize();
        if let Some(refresh) = &mut self.refresh_token {
            refresh.zeroize();
        }
    }
}

impl Credential {
    fn from_response(
        response: AccessTokenResponse,
        client_id: &str,
        now: u64,
    ) -> Result<Self, String> {
        if !valid_access_token(&response.access_token) {
            return Err("GitHub returned an invalid access token.".into());
        }
        Ok(Self {
            access_token: response.access_token,
            expires_at: response.expires_in.map(|ttl| now.saturating_add(ttl)),
            refresh_token: response.refresh_token.filter(|token| !token.is_empty()),
            refresh_expires_at: response
                .refresh_token_expires_in
                .map(|ttl| now.saturating_add(ttl)),
            client_id: Some(client_id.into()),
        })
    }

    fn decode(secret: String) -> Result<Self, String> {
        if valid_access_token(&secret) {
            return Ok(Self {
                access_token: secret,
                expires_at: None,
                refresh_token: None,
                refresh_expires_at: None,
                client_id: None,
            });
        }
        let credential: Self = serde_json::from_str(&secret).map_err(|_| SIGN_IN_AGAIN)?;
        if !valid_access_token(&credential.access_token) {
            return Err(SIGN_IN_AGAIN.into());
        }
        Ok(credential)
    }

    fn encode(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|_| "Cannot encode the GitHub credential.".into())
    }

    fn save(&self) -> Result<(), String> {
        save_secret(COPILOT_KEYRING_USER, Some(&self.encode()?))
    }

    fn needs_refresh(&self, now: u64) -> bool {
        self.expires_at
            .is_some_and(|expiry| expiry <= now.saturating_add(60))
    }
}

fn valid_access_token(token: &str) -> bool {
    token
        .strip_prefix("gho_")
        .or_else(|| token.strip_prefix("ghu_"))
        .is_some_and(|body| {
            !body.is_empty()
                && body
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        })
}

fn unix_time() -> Result<u64, String> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_secs())
        .map_err(|_| "Check the system clock before signing in to GitHub.".into())
}

async fn refresh_token(
    client: &reqwest::Client,
    url: &str,
    client_id: &str,
    credential: &Credential,
    now: u64,
    secret: Option<&str>,
) -> Result<Credential, String> {
    let refresh = credential
        .refresh_token
        .as_deref()
        .filter(|_| {
            credential
                .refresh_expires_at
                .is_none_or(|expiry| expiry > now)
        })
        .ok_or(SIGN_IN_AGAIN)?;
    let mut params = vec![
        ("client_id", client_id),
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh),
    ];
    if let Some(secret) = secret {
        params.push(("client_secret", secret));
    }
    let reply = github_post(client, url, &params).await?;
    match reply {
        TokenReply::Token(response) => {
            let rotated = Credential::from_response(response, client_id, unix_time()?)?;
            if rotated.refresh_token.is_none() || rotated.expires_at.is_none() {
                return Err("GitHub returned incomplete refreshed credentials.".into());
            }
            Ok(rotated)
        }
        TokenReply::Error { error, .. }
            if matches!(
                error.as_str(),
                "bad_refresh_token"
                    | "invalid_grant"
                    | "expired_token"
                    | "token_expired"
                    | "incorrect_client_credentials"
            ) =>
        {
            Err(SIGN_IN_AGAIN.into())
        }
        TokenReply::Error { .. } => {
            Err("GitHub could not refresh the Copilot session. Try again.".into())
        }
    }
}

fn client_id() -> Option<String> {
    let from_env = std::env::var("SANNYGIT_GITHUB_CLIENT_ID").ok();
    resolve_client_id(
        from_env
            .as_deref()
            .or(option_env!("SANNYGIT_GITHUB_CLIENT_ID")),
    )
}

fn resolve_client_id(override_id: Option<&str>) -> Option<String> {
    let id = override_id
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .unwrap_or(DEFAULT_CLIENT_ID);
    valid_client_id(id).then(|| id.to_string())
}

fn valid_client_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

pub fn can_sign_in() -> bool {
    client_id().is_some()
}

pub fn has_saved_session() -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    return super::macos_credentials::has_protected_or_login_entry(COPILOT_KEYRING_USER);
    #[cfg(not(target_os = "macos"))]
    Ok(load_secret(COPILOT_KEYRING_USER, false)?.is_some_and(|secret| !secret.is_empty()))
}

pub fn sign_in(
    on_prompt: impl FnOnce(DevicePrompt),
    cancel: Arc<AtomicBool>,
) -> Result<String, String> {
    let client_id = client_id().ok_or("GitHub Copilot sign-in is unavailable in this build.")?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "Cannot initialize GitHub sign-in.")?
        .block_on(async {
            let mut session = SESSION.lock().await;
            let credential = connect(&client_id, on_prompt, cancel).await?;
            *session = Some(credential);
            Ok("GitHub Copilot connected".into())
        })
}

pub fn sign_out() -> Result<String, String> {
    let mut session = SESSION.blocking_lock();
    save_secret(COPILOT_KEYRING_USER, None)?;
    *session = None;
    Ok("GitHub Copilot disconnected".into())
}

#[cfg(test)]
mod tests;
