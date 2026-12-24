mod models;
mod oauth;

pub(super) use self::models::complete_prompt;
pub use self::models::{
    cheapest_effort, list_models, selected_model, Model, PROVIDER_ID, REASONING_EFFORT_XHIGH,
};
#[cfg(test)]
use self::models::{parse_models, parse_response, request_body};
#[cfg(test)]
use self::oauth::{callback_page, parse_callback};
use self::oauth::{exchange, read_json, send, validate_id_token, wait_for_callback};
#[cfg(test)]
use super::Config;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::{Client, Url};
use ring::{digest, rand};
use serde::{Deserialize, Serialize};
#[cfg(test)]
use serde_json::json;
use serde_json::Value;
use std::{
    fs::{self, File, OpenOptions},
    net::TcpListener,
    sync::Mutex,
    time::Duration,
};

const ISSUER: &str = "https://auth.openai.com";
const TOKEN_URL: &str = "https://auth.openai.com/api/accounts/oauth/token";
const RESOURCE: &str = "https://api.openai.com/v1";
const PLAN_SCOPE: &str = "chatgpt.tokens.use.direct";
const SCOPES: &str =
    "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
const HOST: &str = "chatgpt-oauth-host";
const CONNECTION: &str = "chatgpt-oauth-session";
const ACCESS: &str = "chatgpt-oauth-access";
const CALLBACK: &str = "/auth/callback";

static SESSION: Mutex<Session> = Mutex::new(Session {
    connection: None,
    access: None,
});

struct Session {
    connection: Option<Connection>,
    access: Option<Access>,
}

struct Access {
    token: String,
    expires: i64,
}

impl Drop for Access {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.token.zeroize();
    }
}

fn lock_session() -> Result<File, String> {
    let directory = crate::persistence::data_dir().ok_or("Cannot locate SannyGit settings")?;
    fs::create_dir_all(&directory).map_err(|_| "Cannot prepare the ChatGPT session directory")?;
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(directory.join("chatgpt-session.lock"))
        .map_err(|_| "Cannot open the ChatGPT session lock")?;
    file.try_lock()
        .map_err(|_| "Another SannyGit window is using the ChatGPT session. Try again shortly.")?;
    Ok(file)
}

#[derive(Serialize, Deserialize)]
struct Connection {
    client_id: String,
    subject: String,
    refresh_token: String,
}

impl Drop for Connection {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.refresh_token.zeroize();
    }
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: String,
    #[serde(default)]
    id_token: String,
    scope: Option<String>,
    token_type: String,
    expires_in: u32,
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "Cannot initialize the ChatGPT connection".into())
}

fn client() -> Result<Client, String> {
    client_builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|_| "Cannot initialize the ChatGPT HTTP client".into())
}

fn client_builder() -> reqwest::ClientBuilder {
    Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
}

fn random<const N: usize>() -> Result<[u8; N], String> {
    use ring::rand::SecureRandom;
    let mut bytes = [0; N];
    rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| "Cannot generate secure random data for ChatGPT sign-in")?;
    Ok(bytes)
}

fn host_id() -> Result<String, String> {
    if let Some(host) = load_secret(HOST)? {
        return Ok(host);
    }
    let mut bytes = random::<16>()?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let value = format!("{:032x}", u128::from_be_bytes(bytes));
    let host = format!(
        "urn:uuid:{}-{}-{}-{}-{}",
        &value[..8],
        &value[8..12],
        &value[12..16],
        &value[16..20],
        &value[20..],
    );
    save_secret(HOST, &host)?;
    Ok(host)
}

fn load_connection() -> Result<Option<Connection>, String> {
    load_secret(CONNECTION)?
        .map(|data| serde_json::from_str(&data).map_err(|_| "Invalid saved ChatGPT session".into()))
        .transpose()
}

pub fn has_saved_session() -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    return super::macos_credentials::has_protected_or_login_entry(CONNECTION);
    #[cfg(not(target_os = "macos"))]
    load_connection().map(|connection| connection.is_some())
}

fn save_connection(connection: &Connection) -> Result<(), String> {
    let data =
        serde_json::to_string(connection).map_err(|_| "Cannot encode the ChatGPT session")?;
    save_secret(CONNECTION, &data)
}

#[cfg(target_os = "macos")]
fn load_secret(key: &str) -> Result<Option<String>, String> {
    if key == CONNECTION {
        if let Some(secret) = super::macos_credentials::load(key)
            .map_err(|_| "Cannot read ChatGPT credentials from Keychain".to_owned())?
        {
            return Ok(Some(secret));
        }
    }
    super::macos_credentials::load_unprotected(key)
        .map_err(|_| "Cannot read ChatGPT credentials from Keychain".into())
}

#[cfg(target_os = "macos")]
fn save_secret(key: &str, value: &str) -> Result<(), String> {
    if key == CONNECTION {
        return super::macos_credentials::save(key, value)
            .map_err(|_| "Cannot save ChatGPT credentials in Keychain".into());
    }
    security_framework::passwords::set_generic_password(
        super::KEYRING_SERVICE,
        key,
        value.as_bytes(),
    )
    .map_err(|_| "Cannot save ChatGPT credentials in Keychain".into())
}

#[cfg(target_os = "macos")]
fn delete_secret(key: &str) -> Result<(), String> {
    if key == CONNECTION {
        super::macos_credentials::delete(key)
            .map_err(|_| "Cannot remove the ChatGPT session from Keychain".to_owned())?;
    }
    super::macos_credentials::delete_unprotected(key)
        .map_err(|_| "Cannot remove the ChatGPT session from Keychain".into())
}

#[cfg(not(target_os = "macos"))]
fn load_secret(key: &str) -> Result<Option<String>, String> {
    match super::credential_entry(key)?.get_secret() {
        Ok(secret) => String::from_utf8(secret)
            .map(Some)
            .map_err(|_| "Invalid saved ChatGPT credentials".into()),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err("Cannot read ChatGPT credentials from the OS credential manager".into()),
    }
}

#[cfg(not(target_os = "macos"))]
fn save_secret(key: &str, value: &str) -> Result<(), String> {
    super::credential_entry(key)?
        .set_secret(value.as_bytes())
        .map_err(|_| "Cannot save ChatGPT credentials in the OS credential manager".into())
}

#[cfg(not(target_os = "macos"))]
fn delete_secret(key: &str) -> Result<(), String> {
    match super::credential_entry(key)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err("Cannot remove the ChatGPT session from the OS credential manager".into()),
    }
}

pub fn sign_in() -> Result<String, String> {
    let mut session = SESSION
        .lock()
        .map_err(|_| "Cannot access the ChatGPT session")?;
    let _lock = lock_session()?;
    let previous = load_connection()?;
    let host = host_id()?;
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|_| "Cannot listen for ChatGPT sign-in on this computer")?;
    listener
        .set_nonblocking(true)
        .map_err(|_| "Cannot initialize the sign-in listener")?;
    let port = listener
        .local_addr()
        .map_err(|_| "Cannot read the sign-in listener address")?
        .port();
    let redirect = format!("http://127.0.0.1:{port}{CALLBACK}");

    let state = URL_SAFE_NO_PAD.encode(random::<32>()?);
    let nonce = URL_SAFE_NO_PAD.encode(random::<32>()?);
    let verifier = URL_SAFE_NO_PAD.encode(random::<32>()?);
    let challenge = URL_SAFE_NO_PAD.encode(digest::digest(&digest::SHA256, verifier.as_bytes()));
    let mut url = Url::parse(&format!("{ISSUER}/api/accounts/authorize"))
        .map_err(|_| "Invalid ChatGPT authorization URL")?;
    let existing_id = previous.as_ref().map(|session| session.client_id.as_str());
    url.query_pairs_mut().extend_pairs([
        ("client_id", existing_id.unwrap_or("dynamic_agent_client")),
        ("ext_agent_host_id", &host),
        ("response_type", "code"),
        ("redirect_uri", &redirect),
        ("scope", SCOPES),
        ("resource", RESOURCE),
        ("state", &state),
        ("nonce", &nonce),
        ("code_challenge_method", "S256"),
        ("code_challenge", &challenge),
    ]);
    if existing_id.is_none() {
        url.query_pairs_mut()
            .append_pair("agent_name_hint", "SannyGit");
    }
    webbrowser::open(url.as_str()).map_err(|_| "Cannot open the browser for ChatGPT sign-in")?;
    let (code, client_id) = wait_for_callback(&listener, &state, existing_id)?;
    runtime()?.block_on(async {
        let client = client()?;
        let tokens = exchange(
            &client,
            &[
                ("grant_type", "authorization_code"),
                ("client_id", &client_id),
                ("code", &code),
                ("code_verifier", &verifier),
                ("redirect_uri", &redirect),
                ("resource", RESOURCE),
            ],
            false,
        )
        .await?;
        let jwks: Value =
            read_json(client.get(format!("{ISSUER}/.well-known/jwks.json")), &[]).await?;
        let subject = validate_id_token(&tokens.id_token, &jwks, &client_id, &nonce)
            .ok_or("ChatGPT returned an invalid identity token")?;
        if previous
            .as_ref()
            .is_some_and(|previous| previous.subject != subject)
        {
            return Err(
                "ChatGPT returned a different account. Sign out before changing accounts.".into(),
            );
        }
        if tokens.refresh_token.is_empty() {
            return Err("ChatGPT did not return a renewable session".into());
        }
        let connection = Connection {
            client_id,
            subject,
            refresh_token: tokens.refresh_token.clone(),
        };
        save_connection(&connection)?;
        session.connection = Some(connection);
        session.access = Some(tokens.into_access());
        Ok("ChatGPT connected".into())
    })
}

pub(super) fn access_token(runtime: &tokio::runtime::Runtime) -> Result<String, String> {
    let mut session = SESSION
        .lock()
        .map_err(|_| "Cannot access the ChatGPT session")?;
    if let Some(token) = session.access.as_ref().and_then(Access::valid_token) {
        return Ok(token.to_owned());
    }
    let _lock = lock_session()?;
    if session.connection.is_none() {
        session.connection = load_connection()?;
    }
    let connection = session
        .connection
        .as_mut()
        .ok_or("Connect your ChatGPT account in AI settings first")?;
    let tokens = runtime.block_on(async {
        exchange(
            &client()?,
            &[
                ("grant_type", "refresh_token"),
                ("client_id", &connection.client_id),
                ("refresh_token", &connection.refresh_token),
                ("resource", RESOURCE),
            ],
            true,
        )
        .await
    })?;
    if !tokens.refresh_token.is_empty() && tokens.refresh_token != connection.refresh_token {
        let rotated = Connection {
            client_id: connection.client_id.clone(),
            subject: connection.subject.clone(),
            refresh_token: tokens.refresh_token.clone(),
        };
        save_connection(&rotated)?;
        *connection = rotated;
    }
    let fresh = tokens.into_access();
    let token = fresh.token.clone();
    session.access = Some(fresh);
    Ok(token)
}

impl Access {
    fn valid_token(&self) -> Option<&str> {
        (self.expires > chrono::Utc::now().timestamp() + 30).then_some(self.token.as_str())
    }
}

pub(crate) fn cached_access_token() -> Option<String> {
    SESSION
        .try_lock()
        .ok()?
        .access
        .as_ref()?
        .valid_token()
        .map(str::to_owned)
}

pub fn sign_out() -> Result<String, String> {
    let mut session = SESSION
        .lock()
        .map_err(|_| "Cannot access the ChatGPT session")?;
    let _lock = lock_session()?;
    session.access = None;
    session.connection = None;
    let Some(connection) = load_connection()? else {
        delete_secret(ACCESS)?;
        return Ok("ChatGPT disconnected".into());
    };
    let revoke = runtime()?.block_on(async {
        let client = client()?;
        let metadata: Value = read_json(
            client.get(format!("{ISSUER}/.well-known/openid-configuration")),
            &[],
        )
        .await?;
        let endpoint = metadata["revocation_endpoint"]
            .as_str()
            .and_then(|url| Url::parse(url).ok())
            .filter(|url| {
                url.origin().ascii_serialization() == ISSUER
                    && url.username().is_empty()
                    && url.password().is_none()
            })
            .ok_or("ChatGPT did not return a valid revocation endpoint")?;
        let response = send(client.post(endpoint).form(&[
            ("token", connection.refresh_token.as_str()),
            ("token_type_hint", "refresh_token"),
            ("client_id", &connection.client_id),
        ]))
        .await?;
        if response.status().is_success() {
            Ok(())
        } else {
            Err(http_error(response.status()))
        }
    });
    delete_secret(CONNECTION)?;
    delete_secret(ACCESS)?;
    revoke.map_err(|_| {
        "Disconnected locally. To revoke access on the server, open ChatGPT Settings > Usage."
            .to_owned()
    })?;
    Ok("ChatGPT disconnected".into())
}

fn http_error(status: reqwest::StatusCode) -> String {
    match status.as_u16() {
        401 => "ChatGPT rejected the session. Select Sign in to reconnect.".into(),
        403 => "Your ChatGPT plan or workspace does not allow this request.".into(),
        429 => "The ChatGPT usage limit was reached. Check ChatGPT Settings > Usage.".into(),
        _ => format!("ChatGPT returned HTTP {}", status.as_u16()),
    }
}

fn http_error_with_body(status: reqwest::StatusCode, body: &str, secrets: &[&str]) -> String {
    crate::llm::format_provider_failure(&http_error(status), body, secrets)
}

#[cfg(test)]
mod tests;
