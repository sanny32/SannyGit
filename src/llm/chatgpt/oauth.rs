use super::{
    http_error, save_secret, Access, TokenResponse, ACCESS, CALLBACK, ISSUER, PLAN_SCOPE, TOKEN_URL,
};
use crate::llm::read_response_body;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::{Client, RequestBuilder, Url};
use ring::signature;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    time::{Duration, Instant},
};
pub(super) fn wait_for_callback(
    listener: &TcpListener,
    state: &str,
    client: Option<&str>,
) -> Result<(String, String), String> {
    let deadline = Instant::now() + Duration::from_secs(180);
    while Instant::now() < deadline {
        let mut stream = match listener.accept() {
            Ok((stream, _)) => stream,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
            Err(_) => return Err("The ChatGPT sign-in listener stopped".into()),
        };
        if stream.set_nonblocking(false).is_err()
            || stream
                .set_read_timeout(Some(Duration::from_secs(1)))
                .is_err()
            || stream
                .set_write_timeout(Some(Duration::from_secs(1)))
                .is_err()
        {
            continue;
        }
        let mut line = String::new();
        if BufReader::new((&stream).take(8192))
            .read_line(&mut line)
            .is_err()
        {
            continue;
        }
        let result = parse_callback(&line, state, client);
        let success = result.is_some();
        let status = if success { "200 OK" } else { "400 Bad Request" };
        let page = callback_page(success);
        let _ = write!(
            stream,
            "HTTP/1.1 {status}\r\n\
             Connection: close\r\n\
             Cache-Control: no-store\r\n\
             Referrer-Policy: no-referrer\r\n\
             X-Content-Type-Options: nosniff\r\n\
             Content-Type: text/html; charset=utf-8\r\n\
             Content-Length: {}\r\n\
             \r\n\
             {page}",
            page.len()
        );
        if let Some(result) = result {
            return result;
        }
    }
    Err("ChatGPT sign-in timed out. Select Sign in to try again.".into())
}

pub(super) fn callback_page(success: bool) -> String {
    let (heading, message, note, tone) = if success {
        (
            "Sign-in received",
            "Return to SannyGit to see the result of ChatGPT sign-in.",
            "You can close this tab.",
            "ok",
        )
    } else {
        (
            "Sign-in was not accepted",
            "This request does not match the pending sign-in.",
            "Return to SannyGit and try again.",
            "bad",
        )
    };
    include_str!("../../../assets/oauth-callback.html")
        .replace("__TONE__", tone)
        .replace("__HEADING__", heading)
        .replace("__MESSAGE__", message)
        .replace("__NOTE__", note)
}

pub(super) fn parse_callback(
    line: &str,
    state: &str,
    existing: Option<&str>,
) -> Option<Result<(String, String), String>> {
    let mut parts = line.strip_suffix("\r\n")?.split(' ');
    if parts.next()? != "GET" {
        return None;
    }
    let query = parts.next()?.strip_prefix(CALLBACK)?.strip_prefix('?')?;
    if !matches!(parts.next()?, "HTTP/1.1" | "HTTP/1.0") || parts.next().is_some() {
        return None;
    }
    let url = Url::parse(&format!("http://127.0.0.1{CALLBACK}?{query}")).ok()?;
    let mut params = HashMap::new();
    for (name, value) in url.query_pairs() {
        if params
            .insert(name.into_owned(), value.into_owned())
            .is_some()
        {
            return None;
        }
    }
    if params.get("state").map(String::as_str) != Some(state) {
        return None;
    }
    if params.contains_key("error") {
        return Some(Err(
            "ChatGPT sign-in was declined or could not be completed".into(),
        ));
    }
    let supplied = params.get("client_id").map(String::as_str);
    let client = match (existing, supplied) {
        (Some(existing), Some(supplied)) if existing != supplied => None,
        (Some(existing), _) => Some(existing),
        (None, Some(supplied)) if supplied.starts_with("oaiapp_") => Some(supplied),
        _ => None,
    };
    Some(match (params.get("code"), client) {
        (Some(code), Some(client)) if !code.is_empty() => Ok((code.clone(), client.into())),
        _ => Err("ChatGPT returned an incomplete or mismatched authorization".into()),
    })
}

fn decode_json(encoded: &str) -> Option<Value> {
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(encoded).ok()?).ok()
}

pub(super) fn validate_id_token(
    token: &str,
    jwks: &Value,
    client: &str,
    nonce: &str,
) -> Option<String> {
    let (signed, signature) = token.rsplit_once('.')?;
    let (header, claims) = signed.split_once('.')?;
    let header = decode_json(header)?;
    if header["alg"].as_str()? != "RS256" {
        return None;
    }
    let kid = header["kid"].as_str()?;
    let key = jwks["keys"]
        .as_array()?
        .iter()
        .find(|key| key["kid"].as_str() == Some(kid) && key["kty"].as_str() == Some("RSA"))?;
    let rsa = signature::RsaPublicKeyComponents {
        n: URL_SAFE_NO_PAD.decode(key["n"].as_str()?).ok()?,
        e: URL_SAFE_NO_PAD.decode(key["e"].as_str()?).ok()?,
    };
    rsa.verify(
        &signature::RSA_PKCS1_2048_8192_SHA256,
        signed.as_bytes(),
        &URL_SAFE_NO_PAD.decode(signature).ok()?,
    )
    .ok()?;
    let claims = decode_json(claims)?;
    if claims["iss"].as_str()? != ISSUER
        || claims["nonce"].as_str()? != nonce
        || claims["exp"].as_i64()? <= chrono::Utc::now().timestamp()
    {
        return None;
    }
    let audience = &claims["aud"];
    if audience.as_str() != Some(client)
        && !audience.as_array().is_some_and(|values| {
            values.iter().any(|value| value.as_str() == Some(client))
                && (values.len() == 1 || claims["azp"].as_str() == Some(client))
        })
    {
        return None;
    }
    claims["sub"]
        .as_str()
        .filter(|subject| !subject.is_empty())
        .map(str::to_owned)
}

pub(super) async fn send(request: RequestBuilder) -> Result<reqwest::Response, String> {
    request
        .send()
        .await
        .map_err(|_| "Cannot reach ChatGPT. Check your network connection.".into())
}

pub(super) async fn read_json<T: DeserializeOwned>(request: RequestBuilder) -> Result<T, String> {
    let mut response = send(request).await?;
    if !response.status().is_success() {
        return Err(http_error(response.status()));
    }
    serde_json::from_slice(&read_response_body(&mut response).await?)
        .map_err(|_| "ChatGPT returned an invalid response".into())
}

pub(super) async fn exchange(
    client: &Client,
    form: &[(&str, &str)],
    refresh: bool,
) -> Result<TokenResponse, String> {
    let mut response = send(client.post(TOKEN_URL).form(form)).await?;
    let status = response.status();
    let body = read_response_body(&mut response).await?;
    if !status.is_success() {
        if serde_json::from_slice::<Value>(&body)
            .ok()
            .is_some_and(|value| value["error"] == "invalid_grant")
        {
            return Err(
                "The ChatGPT authorization expired or was revoked. Select Sign in to reconnect."
                    .into(),
            );
        }
        return Err(http_error(status));
    }
    let tokens: TokenResponse =
        serde_json::from_slice(&body).map_err(|_| "ChatGPT returned an invalid token response")?;
    let granted = tokens
        .scope
        .as_deref()
        .map(|scope| scope.split_whitespace().any(|item| item == PLAN_SCOPE));
    if !granted.unwrap_or(refresh) {
        return Err("ChatGPT plan access was not granted. Check your account, plan and workspace, then reconnect.".into());
    }
    if !tokens.token_type.eq_ignore_ascii_case("bearer")
        || tokens.access_token.is_empty()
        || tokens.expires_in == 0
    {
        return Err("ChatGPT returned an invalid access token".into());
    }
    Ok(tokens)
}

impl TokenResponse {
    pub(super) fn into_access(self, grant: String) -> Access {
        Access {
            grant,
            token: self.access_token,
            expires: chrono::Utc::now().timestamp() + i64::from(self.expires_in),
        }
    }
}

impl Access {
    pub(super) fn cache(&self) {
        // The renewable grant is stored separately so a platform credential
        // size limit on this short-lived cache cannot discard a rotated grant.
        if let Ok(data) = serde_json::to_string(self) {
            let _ = save_secret(ACCESS, &data);
        }
    }
}
