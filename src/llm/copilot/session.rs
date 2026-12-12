#[cfg(target_os = "macos")]
use super::keychain;
use super::{
    client_id, client_secret, github_client, refresh_token, unix_time, Credential, OAUTH_TOKEN_URL,
    SESSION, SIGN_IN_AGAIN,
};
#[cfg(not(target_os = "macos"))]
use super::{load_secret, COPILOT_KEYRING_USER};

pub(in crate::llm) async fn access_token() -> Result<String, String> {
    let mut session = SESSION.lock().await;
    #[cfg(target_os = "macos")]
    let mut authorization = None;
    if session.is_none() {
        #[cfg(target_os = "macos")]
        let (secret, context) = keychain::Authorization::load()?;
        #[cfg(target_os = "macos")]
        {
            authorization = context;
        }
        #[cfg(not(target_os = "macos"))]
        let secret = load_secret(COPILOT_KEYRING_USER, false)?;
        let secret = secret
            .filter(|value| !value.is_empty())
            .ok_or("Sign in to GitHub Copilot in Settings → AI.")?;
        *session = Some(Credential::decode(secret)?);
    }
    let credential = session.as_ref().ok_or(SIGN_IN_AGAIN)?;
    let now = unix_time()?;
    if !credential.needs_refresh(now) {
        return Ok(credential.access_token.clone());
    }
    let client_id = credential
        .client_id
        .as_deref()
        .filter(|id| client_id().as_deref() == Some(*id))
        .ok_or(SIGN_IN_AGAIN)?;
    let secret = client_secret();
    let rotated = refresh_token(
        &github_client()?,
        OAUTH_TOKEN_URL,
        client_id,
        credential,
        now,
        secret.as_deref(),
    )
    .await?;
    #[cfg(target_os = "macos")]
    if let Some(authorization) = authorization {
        authorization.update(&rotated)?;
    } else {
        rotated.save()?;
    }
    #[cfg(not(target_os = "macos"))]
    rotated.save()?;
    let token = rotated.access_token.clone();
    *session = Some(rotated);
    Ok(token)
}
