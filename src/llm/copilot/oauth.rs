use super::{
    unix_time, Credential, TokenReply, AUTHORIZE_URL, CALLBACK, CALLBACK_PORT, MAX_LOGIN_TIME,
    OAUTH_TOKEN_URL,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use ring::{
    digest,
    rand::{SecureRandom, SystemRandom},
};
use std::{io, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
    time::{timeout, Instant},
};
pub(super) fn github_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|_| "Cannot initialize the GitHub sign-in connection.".into())
}

pub(super) fn client_secret() -> Option<String> {
    std::env::var("SANNYGIT_GITHUB_CLIENT_SECRET")
        .ok()
        .map(|secret| secret.trim().to_string())
        .filter(|secret| valid_client_secret(secret))
        .or_else(|| {
            option_env!("SANNYGIT_GITHUB_CLIENT_SECRET")
                .map(str::trim)
                .filter(|secret| valid_client_secret(secret))
                .map(str::to_string)
        })
}

pub(super) fn valid_client_secret(secret: &str) -> bool {
    !secret.is_empty() && secret.len() <= 256 && secret.bytes().all(|byte| byte.is_ascii_graphic())
}

pub(super) fn callback_url() -> String {
    format!("http://127.0.0.1:{CALLBACK_PORT}{CALLBACK}")
}

pub(super) async fn connect(client_id: &str) -> Result<Credential, String> {
    let secret = client_secret().ok_or(
        "GitHub Copilot sign-in needs the app client secret. Set SANNYGIT_GITHUB_CLIENT_SECRET and try again.",
    )?;
    let client = github_client()?;
    let listener = TcpListener::bind(("127.0.0.1", CALLBACK_PORT))
        .await
        .map_err(|_| format!("Cannot listen for GitHub sign-in on {}.", callback_url()))?;
    let redirect = callback_url();
    let state = random_token()?;
    let verifier = random_token()?;
    let url = authorize_url(client_id, &redirect, &state, &pkce_challenge(&verifier))?;
    webbrowser::open(&url).map_err(|_| "Cannot open the browser for GitHub sign-in.")?;
    let pending = receive_authorization(listener, &state, Instant::now() + MAX_LOGIN_TIME).await?;
    let saved = exchange_code(
        &client,
        OAUTH_TOKEN_URL,
        client_id,
        &pending.code,
        &redirect,
        &verifier,
        Some(&secret),
    )
    .await
    .and_then(|credential| {
        credential.save()?;
        Ok(credential)
    });
    let connected = saved.is_ok();
    pending.finish(connected).await;
    saved
}

pub(super) fn authorize_url(
    client_id: &str,
    redirect: &str,
    state: &str,
    challenge: &str,
) -> Result<String, String> {
    let mut url = reqwest::Url::parse(AUTHORIZE_URL)
        .map_err(|_| "Cannot build the GitHub sign-in URL.".to_owned())?;
    url.query_pairs_mut().extend_pairs([
        ("client_id", client_id),
        ("redirect_uri", redirect),
        ("state", state),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
        ("prompt", "select_account"),
    ]);
    Ok(url.into())
}

pub(super) fn pkce_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(digest::digest(&digest::SHA256, verifier.as_bytes()))
}

fn random_token() -> Result<String, String> {
    let mut bytes = [0; 32];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| "Cannot secure the GitHub sign-in request.")?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

const MAX_OAUTH_RESPONSE_BYTES: usize = 256 * 1024;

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

pub(super) async fn exchange_code(
    client: &reqwest::Client,
    url: &str,
    client_id: &str,
    code: &str,
    redirect: &str,
    verifier: &str,
    secret: Option<&str>,
) -> Result<Credential, String> {
    let mut params = vec![
        ("client_id", client_id),
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", redirect),
        ("code_verifier", verifier),
    ];
    if let Some(secret) = secret {
        params.push(("client_secret", secret));
    }
    match github_post(client, url, &params).await? {
        TokenReply::Token(response) => Credential::from_response(response, client_id, unix_time()?),
        TokenReply::Error { error } if error == "incorrect_client_credentials" => Err(
            "GitHub rejected the Copilot app credentials. Set SANNYGIT_GITHUB_CLIENT_SECRET and sign in again.".into(),
        ),
        TokenReply::Error { error }
            if matches!(error.as_str(), "bad_verification_code" | "expired_token") =>
        {
            Err("GitHub sign-in expired. Start it again in SannyGit.".into())
        }
        TokenReply::Error { .. } => {
            Err("GitHub could not authorize this app. Check its callback URL.".into())
        }
    }
}

pub(super) enum Callback {
    Ignore,
    Reject,
    Denied,
    Code(String),
}

pub(super) struct PendingAuthorization {
    stream: TcpStream,
    pub(super) code: String,
}

impl PendingAuthorization {
    pub(super) async fn finish(mut self, connected: bool) {
        let _ = write_html(&mut self.stream, "200 OK", &result_page(connected)).await;
    }
}

pub(super) async fn receive_authorization(
    listener: TcpListener,
    state: &str,
    deadline: Instant,
) -> Result<PendingAuthorization, String> {
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("GitHub sign-in expired. Start it again in SannyGit.".into());
        }
        let mut stream = match timeout(remaining, listener.accept()).await {
            Ok(Ok((stream, _))) => stream,
            Ok(Err(_)) => return Err("Cannot listen for GitHub sign-in on this computer.".into()),
            Err(_) => return Err("GitHub sign-in expired. Start it again in SannyGit.".into()),
        };
        let line = match timeout(Duration::from_secs(2), read_request_line(&mut stream)).await {
            Ok(Ok(line)) => line,
            _ => continue,
        };
        match classify_callback(&line, state) {
            Callback::Ignore => {
                let _ = write_html(&mut stream, "404 Not Found", "").await;
            }
            Callback::Reject => {
                let _ = write_html(&mut stream, "400 Bad Request", &result_page(false)).await;
            }
            Callback::Denied => {
                let _ = write_html(&mut stream, "200 OK", &result_page(false)).await;
                return Err("GitHub sign-in was declined.".into());
            }
            Callback::Code(code) => return Ok(PendingAuthorization { stream, code }),
        }
    }
}

async fn read_request_line(stream: &mut TcpStream) -> io::Result<String> {
    let mut request = BufReader::new((&mut *stream).take(8192));
    let mut line = String::new();
    request.read_line(&mut line).await?;
    loop {
        let mut header = String::new();
        if request.read_line(&mut header).await? == 0 || header == "\r\n" {
            break;
        }
    }
    Ok(line)
}

pub(super) fn classify_callback(line: &str, expected_state: &str) -> Callback {
    let Some(target) = request_target(line) else {
        return Callback::Ignore;
    };
    let Some(query) = target
        .strip_prefix(CALLBACK)
        .and_then(|rest| rest.strip_prefix('?'))
    else {
        return Callback::Ignore;
    };
    let Ok(url) = reqwest::Url::parse(&format!("http://127.0.0.1{CALLBACK}?{query}")) else {
        return Callback::Reject;
    };
    let mut code = None;
    let mut state = None;
    let mut denied = false;
    for (name, value) in url.query_pairs() {
        match name.as_ref() {
            "code" => {
                if code.is_some() {
                    return Callback::Reject;
                }
                code = Some(value.into_owned());
            }
            "state" => {
                if state.is_some() {
                    return Callback::Reject;
                }
                state = Some(value.into_owned());
            }
            "error" => denied = true,
            _ => {}
        }
    }
    if state.as_deref() != Some(expected_state) {
        return Callback::Reject;
    }
    if denied {
        return Callback::Denied;
    }
    match code {
        Some(code) if valid_auth_code(&code) => Callback::Code(code),
        _ => Callback::Reject,
    }
}

fn request_target(line: &str) -> Option<&str> {
    let mut parts = line.strip_suffix("\r\n")?.split(' ');
    if parts.next()? != "GET" {
        return None;
    }
    let target = parts.next()?;
    if !matches!(parts.next()?, "HTTP/1.1" | "HTTP/1.0") || parts.next().is_some() {
        return None;
    }
    Some(target)
}

pub(super) fn valid_auth_code(code: &str) -> bool {
    !code.is_empty()
        && code.len() <= 256
        && code
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

pub(super) fn result_page(connected: bool) -> String {
    let (tone, heading, message, note) = if connected {
        (
            "ok",
            "GitHub Copilot connected",
            "Return to SannyGit to generate commit messages with Copilot.",
            "You can close this tab.",
        )
    } else {
        (
            "bad",
            "GitHub sign-in did not complete",
            "Return to SannyGit to see the error or start again.",
            "You can close this tab.",
        )
    };
    include_str!("../../../assets/oauth-callback.html")
        .replace("__TONE__", tone)
        .replace("__HEADING__", heading)
        .replace("__MESSAGE__", message)
        .replace("__NOTE__", note)
}

async fn write_html(stream: &mut TcpStream, status: &str, body: &str) -> io::Result<()> {
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n\
         X-Content-Type-Options: nosniff\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; img-src data:; frame-ancestors 'none'\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len(),
    );
    stream.write_all(response.as_bytes()).await?;
    stream.shutdown().await
}
