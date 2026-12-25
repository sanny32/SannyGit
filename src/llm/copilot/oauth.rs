use super::{
    unix_time, Credential, TokenReply, DEVICE_CODE_URL, DEVICE_GRANT_TYPE, MAX_LOGIN_TIME,
    OAUTH_TOKEN_URL, SIGN_IN_CANCELED,
};
use serde::Deserialize;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::time::{sleep, Instant};

const MAX_OAUTH_RESPONSE_BYTES: usize = 256 * 1024;
const DEFAULT_POLL_INTERVAL: Duration = Duration::from_secs(5);
const MIN_POLL_INTERVAL: Duration = Duration::from_secs(1);
const MAX_POLL_INTERVAL: Duration = Duration::from_secs(60);
const SLOW_DOWN_STEP: Duration = Duration::from_secs(5);
const CANCEL_CHECK_STEP: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DevicePrompt {
    pub user_code: String,
    pub verification_uri: String,
}

#[derive(Deserialize)]
pub(super) struct DeviceCodeResponse {
    pub(super) device_code: String,
    pub(super) user_code: String,
    pub(super) verification_uri: String,
    pub(super) expires_in: Option<u64>,
    pub(super) interval: Option<u64>,
}

pub(super) fn github_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|_| "Cannot initialize the GitHub sign-in connection.".into())
}

pub(super) async fn connect(
    client_id: &str,
    on_prompt: impl FnOnce(DevicePrompt),
    cancel: Arc<AtomicBool>,
) -> Result<Credential, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err(SIGN_IN_CANCELED.into());
    }
    let client = github_client()?;
    let device = request_device_code(&client, DEVICE_CODE_URL, client_id).await?;
    let prompt = DevicePrompt {
        user_code: device.user_code,
        verification_uri: device.verification_uri,
    };
    let verification_uri = prompt.verification_uri.clone();
    on_prompt(prompt);
    let _ = webbrowser::open(&verification_uri);
    let interval = device
        .interval
        .map(Duration::from_secs)
        .unwrap_or(DEFAULT_POLL_INTERVAL)
        .clamp(MIN_POLL_INTERVAL, MAX_POLL_INTERVAL);
    let lifetime = device
        .expires_in
        .map(Duration::from_secs)
        .unwrap_or(MAX_LOGIN_TIME)
        .min(MAX_LOGIN_TIME);
    let credential = poll_device_token(
        &client,
        OAUTH_TOKEN_URL,
        client_id,
        &device.device_code,
        interval,
        Instant::now() + lifetime,
        &cancel,
    )
    .await?;
    credential.save()?;
    Ok(credential)
}

pub(super) async fn request_device_code(
    client: &reqwest::Client,
    url: &str,
    client_id: &str,
) -> Result<DeviceCodeResponse, String> {
    let response: DeviceCodeResponse =
        github_post(client, url, &[("client_id", client_id)]).await?;
    if response.device_code.trim().is_empty()
        || response.user_code.trim().is_empty()
        || !valid_verification_uri(&response.verification_uri)
    {
        return Err("GitHub returned an invalid device sign-in response.".into());
    }
    Ok(response)
}

pub(super) fn valid_verification_uri(uri: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(uri.trim()) else {
        return false;
    };
    let host = url.host_str().unwrap_or_default();
    let allowed_host = host == "github.com" || host.ends_with(".github.com");
    url.scheme() == "https" && allowed_host && url.username().is_empty() && url.password().is_none()
}

pub(super) async fn poll_device_token(
    client: &reqwest::Client,
    url: &str,
    client_id: &str,
    device_code: &str,
    initial_interval: Duration,
    deadline: Instant,
    cancel: &AtomicBool,
) -> Result<Credential, String> {
    let mut interval = initial_interval.clamp(Duration::from_millis(10), MAX_POLL_INTERVAL);
    let params = [
        ("client_id", client_id),
        ("device_code", device_code),
        ("grant_type", DEVICE_GRANT_TYPE),
    ];
    loop {
        if !sleep_or_cancel(interval, deadline, cancel).await {
            if cancel.load(Ordering::Relaxed) {
                return Err(SIGN_IN_CANCELED.into());
            }
            return Err("GitHub sign-in expired. Start it again in SannyGit.".into());
        }
        if cancel.load(Ordering::Relaxed) {
            return Err(SIGN_IN_CANCELED.into());
        }
        match github_post::<TokenReply>(client, url, &params).await? {
            TokenReply::Token(response) => {
                return Credential::from_response(response, client_id, unix_time()?);
            }
            TokenReply::Error { error, .. } if error == "authorization_pending" => continue,
            TokenReply::Error {
                error,
                interval: suggested,
            } if error == "slow_down" => {
                interval = suggested
                    .map(Duration::from_secs)
                    .unwrap_or_else(|| interval.saturating_add(SLOW_DOWN_STEP))
                    .clamp(MIN_POLL_INTERVAL, MAX_POLL_INTERVAL);
            }
            TokenReply::Error { error, .. } if error == "access_denied" => {
                return Err("GitHub sign-in was declined.".into());
            }
            TokenReply::Error { error, .. } if error == "expired_token" => {
                return Err("GitHub sign-in expired. Start it again in SannyGit.".into());
            }
            TokenReply::Error { error, .. }
                if matches!(
                    error.as_str(),
                    "device_flow_disabled"
                        | "unsupported_grant_type"
                        | "incorrect_client_credentials"
                ) =>
            {
                return Err("GitHub Device Flow is not enabled for this app.".into());
            }
            TokenReply::Error { .. } => {
                return Err("GitHub could not authorize this app. Try again.".into());
            }
        }
    }
}

async fn sleep_or_cancel(duration: Duration, deadline: Instant, cancel: &AtomicBool) -> bool {
    let target = (Instant::now() + duration).min(deadline);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return false;
        }
        let now = Instant::now();
        if now >= deadline {
            return false;
        }
        if now >= target {
            return true;
        }
        sleep((target - now).min(CANCEL_CHECK_STEP)).await;
    }
}

pub(super) async fn read_bounded_bytes(
    response: &mut reqwest::Response,
    limit: usize,
) -> Result<Vec<u8>, ()> {
    if response
        .content_length()
        .is_some_and(|len| len > limit as u64)
    {
        return Err(());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| ())? {
        if bytes.len().saturating_add(chunk.len()) > limit {
            return Err(());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

pub(super) async fn github_post<T: serde::de::DeserializeOwned>(
    client: &reqwest::Client,
    url: &str,
    params: &[(&str, &str)],
) -> Result<T, String> {
    let mut response = client
        .post(url)
        .header(reqwest::header::ACCEPT, "application/json")
        .form(params)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|_| "GitHub OAuth request failed. Check your connection and try again.")?;
    let bytes = read_bounded_bytes(&mut response, MAX_OAUTH_RESPONSE_BYTES)
        .await
        .map_err(|_| "GitHub returned an invalid sign-in response.".to_owned())?;
    serde_json::from_slice(&bytes)
        .map_err(|_| "GitHub returned an invalid sign-in response.".into())
}
