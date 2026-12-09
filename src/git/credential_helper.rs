//! Git credential helper for HTTPS remotes SannyGit talks to.
//!
//! Git invokes `sannygit credential get|store|erase` and speaks the
//! `git-credential` attribute protocol on stdin/stdout. `store` runs only
//! after the remote accepts the password, so a cancelled or rejected prompt
//! is not written. Existing helpers stay first in the list; this one is
//! appended and does not rewrite Git config or SSH settings.

use std::io::{self, Read, Write};
use std::path::Path;

const SERVICE: &str = "SannyGit Git";
const INPUT_LIMIT: usize = 64 * 1024;
const ACCOUNT_LIMIT: usize = 512;

pub(crate) fn run_cli() {
    let mut args = std::env::args();
    let _executable = args.next();
    if args.next().as_deref() != Some("credential") {
        return;
    }
    let action = args.next().unwrap_or_default();
    let code = match serve(&action) {
        Ok(output) => {
            let mut stdout = io::stdout().lock();
            if stdout.write_all(output.as_bytes()).is_err() || stdout.flush().is_err() {
                1
            } else {
                0
            }
        }
        Err(HelperFailure::Rejected) => 1,
    };
    std::process::exit(code);
}

/// `-c` argument appended after the user's own credential helpers.
pub(crate) fn config_arguments() -> Vec<String> {
    let Ok(executable) = std::env::current_exe() else {
        return Vec::new();
    };
    let Some(spec) = helper_config_value(&executable) else {
        return Vec::new();
    };
    vec!["-c".into(), spec]
}

pub(super) fn helper_config_value(executable: &Path) -> Option<String> {
    let path = shell_executable(executable)?;
    Some(format!(
        "credential.helper=!{} credential",
        shell_single_quote(&path)
    ))
}

fn serve(action: &str) -> Result<String, HelperFailure> {
    if !matches!(action, "get" | "store" | "erase") {
        return Ok(String::new());
    }
    let input = read_input()?;
    let request = parse_request(&input)?;
    let store = OsStore;
    perform(action, &request, &store)
}

fn read_input() -> Result<String, HelperFailure> {
    let mut buffer = Vec::new();
    io::stdin()
        .take(u64::try_from(INPUT_LIMIT).unwrap_or(0))
        .read_to_end(&mut buffer)
        .map_err(|_| HelperFailure::Rejected)?;
    if buffer.len() == INPUT_LIMIT {
        return Err(HelperFailure::Rejected);
    }
    String::from_utf8(buffer).map_err(|_| HelperFailure::Rejected)
}

#[derive(Debug)]
enum HelperFailure {
    Rejected,
}

struct Request {
    protocol: String,
    host: String,
    path: Option<String>,
    username: Option<String>,
    password: Option<String>,
    ephemeral: bool,
    expiry_utc: Option<i64>,
}

fn parse_request(input: &str) -> Result<Request, HelperFailure> {
    let mut protocol = None;
    let mut host = None;
    let mut path = None;
    let mut username = None;
    let mut password = None;
    let mut ephemeral = false;
    let mut expiry_utc = None;
    for line in input.split_inclusive('\n') {
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            break;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(HelperFailure::Rejected);
        };
        if value_rejected(value) {
            return Err(HelperFailure::Rejected);
        }
        match key {
            "protocol" => protocol = Some(value.to_owned()),
            "host" => host = Some(value.to_owned()),
            "path" if !value.is_empty() => path = Some(value.to_owned()),
            "username" if !value.is_empty() => username = Some(value.to_owned()),
            "password" if !value.is_empty() => password = Some(value.to_owned()),
            "ephemeral" => ephemeral = value == "1" || value.eq_ignore_ascii_case("true"),
            "password_expiry_utc" => expiry_utc = value.parse().ok(),
            _ => {}
        }
    }
    let protocol = protocol.ok_or(HelperFailure::Rejected)?;
    let host = host.ok_or(HelperFailure::Rejected)?;
    if !valid_protocol(&protocol)
        || !valid_host(&host)
        || path.as_deref().is_some_and(value_rejected)
    {
        return Err(HelperFailure::Rejected);
    }
    Ok(Request {
        protocol,
        host,
        path,
        username,
        password,
        ephemeral,
        expiry_utc,
    })
}

fn value_rejected(value: &str) -> bool {
    value.chars().any(char::is_control) || value.len() > 16 * 1024
}

fn valid_protocol(protocol: &str) -> bool {
    !protocol.is_empty()
        && protocol.len() <= 32
        && protocol
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'))
}

fn valid_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 255
        && !host.contains(['/', ' ', '@', '\\'])
        && !host.chars().any(char::is_control)
}

fn account(request: &Request) -> Result<String, HelperFailure> {
    let account = match request.path.as_deref() {
        Some(path) => format!("{}://{}/{path}", request.protocol, request.host),
        None => format!("{}://{}", request.protocol, request.host),
    };
    if account.len() > ACCOUNT_LIMIT {
        return Err(HelperFailure::Rejected);
    }
    Ok(account)
}

fn perform(
    action: &str,
    request: &Request,
    store: &dyn SecretStore,
) -> Result<String, HelperFailure> {
    let account = account(request)?;
    match action {
        "get" => Ok(load_match(store, &account, request.username.as_deref()).unwrap_or_default()),
        "store" => {
            if !request.ephemeral {
                if let (Some(username), Some(password)) =
                    (request.username.as_deref(), request.password.as_deref())
                {
                    let secret = encode_secret(username, password, request.expiry_utc);
                    // A locked or missing OS store must not fail the Git command
                    // that already authenticated. The next operation asks again.
                    let _ = store.write(&account, &secret);
                }
            }
            Ok(String::new())
        }
        "erase" => {
            if let Some(saved) = store.read(&account)? {
                if let Some(secret) = decode_secret(&saved) {
                    let username_matches = request
                        .username
                        .as_deref()
                        .is_none_or(|username| username == secret.username);
                    if username_matches {
                        let _ = store.remove(&account);
                    }
                } else {
                    let _ = store.remove(&account);
                }
            }
            Ok(String::new())
        }
        _ => Ok(String::new()),
    }
}

fn load_match(
    store: &dyn SecretStore,
    account: &str,
    username: Option<&str>,
) -> Result<String, HelperFailure> {
    let Some(saved) = store.read(account)? else {
        return Ok(String::new());
    };
    let Some(secret) = decode_secret(&saved) else {
        let _ = store.remove(account);
        return Ok(String::new());
    };
    if username.is_some_and(|username| username != secret.username) {
        return Ok(String::new());
    }
    if secret.expiry_utc.is_some_and(|expiry| unix_now() >= expiry) {
        let _ = store.remove(account);
        return Ok(String::new());
    }
    Ok(format!(
        "username={}\npassword={}\n",
        secret.username, secret.password
    ))
}

struct SavedSecret {
    username: String,
    password: String,
    expiry_utc: Option<i64>,
}

fn encode_secret(username: &str, password: &str, expiry_utc: Option<i64>) -> String {
    serde_json::json!({
        "username": username,
        "password": password,
        "expiry_utc": expiry_utc,
    })
    .to_string()
}

fn decode_secret(saved: &str) -> Option<SavedSecret> {
    let value: serde_json::Value = serde_json::from_str(saved).ok()?;
    let username = value.get("username")?.as_str()?.to_owned();
    let password = value.get("password")?.as_str()?.to_owned();
    if username.is_empty()
        || password.is_empty()
        || value_rejected(&username)
        || value_rejected(&password)
    {
        return None;
    }
    let expiry_utc = value.get("expiry_utc").and_then(serde_json::Value::as_i64);
    Some(SavedSecret {
        username,
        password,
        expiry_utc,
    })
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| {
            i64::try_from(duration.as_secs()).unwrap_or(i64::MAX)
        })
}

trait SecretStore {
    fn read(&self, account: &str) -> Result<Option<String>, HelperFailure>;
    fn write(&self, account: &str, secret: &str) -> Result<(), HelperFailure>;
    fn remove(&self, account: &str) -> Result<(), HelperFailure>;
}

struct OsStore;

impl SecretStore for OsStore {
    fn read(&self, account: &str) -> Result<Option<String>, HelperFailure> {
        read_os(account).map_err(|_| HelperFailure::Rejected)
    }

    fn write(&self, account: &str, secret: &str) -> Result<(), HelperFailure> {
        write_os(account, secret).map_err(|_| HelperFailure::Rejected)
    }

    fn remove(&self, account: &str) -> Result<(), HelperFailure> {
        remove_os(account).map_err(|_| HelperFailure::Rejected)
    }
}

#[cfg(target_os = "macos")]
fn read_os(account: &str) -> Result<Option<String>, ()> {
    use security_framework::passwords::get_generic_password;
    const ITEM_NOT_FOUND: i32 = -25_300;
    match get_generic_password(SERVICE, account) {
        Ok(secret) => String::from_utf8(secret).map(Some).map_err(|_| ()),
        Err(error) if error.code() == ITEM_NOT_FOUND => Ok(None),
        Err(_) => Err(()),
    }
}

#[cfg(target_os = "macos")]
fn write_os(account: &str, secret: &str) -> Result<(), ()> {
    use security_framework::passwords::set_generic_password;
    set_generic_password(SERVICE, account, secret.as_bytes()).map_err(|_| ())
}

#[cfg(target_os = "macos")]
fn remove_os(account: &str) -> Result<(), ()> {
    use security_framework::passwords::delete_generic_password;
    const ITEM_NOT_FOUND: i32 = -25_300;
    match delete_generic_password(SERVICE, account) {
        Err(error) if error.code() == ITEM_NOT_FOUND => Ok(()),
        result => result.map_err(|_| ()),
    }
}

#[cfg(not(target_os = "macos"))]
fn read_os(account: &str) -> Result<Option<String>, ()> {
    let entry = keyring::Entry::new(SERVICE, account).map_err(|_| ())?;
    match entry.get_secret() {
        Ok(secret) => String::from_utf8(secret).map(Some).map_err(|_| ()),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err(()),
    }
}

#[cfg(not(target_os = "macos"))]
fn write_os(account: &str, secret: &str) -> Result<(), ()> {
    let entry = keyring::Entry::new(SERVICE, account).map_err(|_| ())?;
    entry.set_secret(secret.as_bytes()).map_err(|_| ())
}

#[cfg(not(target_os = "macos"))]
fn remove_os(account: &str) -> Result<(), ()> {
    let entry = keyring::Entry::new(SERVICE, account).map_err(|_| ())?;
    match entry.delete_credential() {
        Err(keyring::Error::NoEntry) => Ok(()),
        result => result.map_err(|_| ()),
    }
}

fn shell_executable(path: &Path) -> Option<String> {
    let text = path.to_str()?;
    let text = if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        text.to_owned()
    };
    if text.is_empty() || text.chars().any(char::is_control) {
        return None;
    }
    Some(text)
}

fn shell_single_quote(text: &str) -> String {
    let mut quoted = String::from("'");
    for ch in text.chars() {
        if ch == '\'' {
            quoted.push_str("'\\''");
        } else {
            quoted.push(ch);
        }
    }
    quoted.push('\'');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    struct MemoryStore {
        entries: RefCell<HashMap<String, String>>,
        fail_write: bool,
    }

    impl SecretStore for MemoryStore {
        fn read(&self, account: &str) -> Result<Option<String>, HelperFailure> {
            Ok(self.entries.borrow().get(account).cloned())
        }

        fn write(&self, account: &str, secret: &str) -> Result<(), HelperFailure> {
            if self.fail_write {
                return Err(HelperFailure::Rejected);
            }
            self.entries
                .borrow_mut()
                .insert(account.to_owned(), secret.to_owned());
            Ok(())
        }

        fn remove(&self, account: &str) -> Result<(), HelperFailure> {
            self.entries.borrow_mut().remove(account);
            Ok(())
        }
    }

    fn request(input: &str) -> Request {
        parse_request(input).unwrap()
    }

    #[test]
    fn store_then_get_round_trips_username_and_password_without_echoing_on_erase() {
        let store = MemoryStore {
            entries: RefCell::new(HashMap::new()),
            fail_write: false,
        };
        let input =
            "protocol=https\nhost=br-gitlab.nft.local\nusername=user-32\npassword=p@ss=wörd\n\n";
        let saved = request(input);
        assert_eq!(perform("store", &saved, &store).unwrap(), "");
        let filled = perform(
            "get",
            &request("protocol=https\nhost=br-gitlab.nft.local\n"),
            &store,
        )
        .unwrap();
        assert_eq!(filled, "username=user-32\npassword=p@ss=wörd\n");
        assert_eq!(
            perform(
                "get",
                &request("protocol=https\nhost=br-gitlab.nft.local\nusername=other\n"),
                &store,
            )
            .unwrap(),
            ""
        );
        assert_eq!(perform("erase", &saved, &store).unwrap(), "");
        assert_eq!(
            perform(
                "get",
                &request("protocol=https\nhost=br-gitlab.nft.local\n"),
                &store,
            )
            .unwrap(),
            ""
        );
        assert!(store.entries.borrow().is_empty());
    }

    #[test]
    fn rejected_prompt_ephemeral_and_expired_secrets_are_not_returned() {
        let store = MemoryStore {
            entries: RefCell::new(HashMap::new()),
            fail_write: false,
        };
        let ephemeral = request(
            "protocol=https\nhost=example.test\nusername=me\npassword=secret\nephemeral=1\n",
        );
        perform("store", &ephemeral, &store).unwrap();
        assert!(store.entries.borrow().is_empty());

        let expired = request(
            "protocol=https\nhost=example.test\nusername=me\npassword=secret\npassword_expiry_utc=1\n",
        );
        perform("store", &expired, &store).unwrap();
        assert_eq!(
            perform(
                "get",
                &request("protocol=https\nhost=example.test\n"),
                &store,
            )
            .unwrap(),
            ""
        );
        assert!(store.entries.borrow().is_empty());
    }

    #[test]
    fn path_scoped_credentials_do_not_match_the_host_entry() {
        let store = MemoryStore {
            entries: RefCell::new(HashMap::new()),
            fail_write: false,
        };
        perform(
            "store",
            &request(
                "protocol=https\nhost=example.test\npath=team/repo.git\nusername=me\npassword=one\n",
            ),
            &store,
        )
        .unwrap();
        assert_eq!(
            perform(
                "get",
                &request("protocol=https\nhost=example.test\n"),
                &store,
            )
            .unwrap(),
            ""
        );
        assert_eq!(
            perform(
                "get",
                &request("protocol=https\nhost=example.test\npath=team/repo.git\n"),
                &store,
            )
            .unwrap(),
            "username=me\npassword=one\n"
        );
    }

    #[test]
    fn erase_keeps_a_different_username_and_store_failure_does_not_fail() {
        let store = MemoryStore {
            entries: RefCell::new(HashMap::new()),
            fail_write: false,
        };
        perform(
            "store",
            &request("protocol=https\nhost=example.test\nusername=me\npassword=one\n"),
            &store,
        )
        .unwrap();
        perform(
            "erase",
            &request("protocol=https\nhost=example.test\nusername=other\npassword=one\n"),
            &store,
        )
        .unwrap();
        assert_eq!(
            perform(
                "get",
                &request("protocol=https\nhost=example.test\nusername=me\n"),
                &store,
            )
            .unwrap(),
            "username=me\npassword=one\n"
        );
        let failing = MemoryStore {
            entries: RefCell::new(HashMap::new()),
            fail_write: true,
        };
        assert_eq!(
            perform(
                "store",
                &request("protocol=https\nhost=example.test\nusername=me\npassword=one\n"),
                &failing,
            )
            .unwrap(),
            ""
        );
    }

    #[test]
    fn malformed_requests_are_rejected_and_unknown_actions_are_ignored() {
        assert!(parse_request("protocol=https\n").is_err());
        assert!(parse_request("protocol=https\nhost=bad host\n").is_err());
        assert!(parse_request("protocol=https\nhost=example.test\npassword=line\nbad\n").is_err());
        let store = MemoryStore {
            entries: RefCell::new(HashMap::new()),
            fail_write: false,
        };
        assert_eq!(
            perform(
                "approve",
                &request("protocol=https\nhost=example.test\nusername=me\npassword=one\n"),
                &store,
            )
            .unwrap(),
            ""
        );
        assert!(store.entries.borrow().is_empty());
    }

    #[test]
    fn helper_command_quotes_windows_prefixes_spaces_and_quotes() {
        assert_eq!(
            helper_config_value(Path::new(r"\\?\C:\Program Files\SannyGit\sannygit.exe")).unwrap(),
            r"credential.helper=!'C:\Program Files\SannyGit\sannygit.exe' credential"
        );
        assert_eq!(
            helper_config_value(Path::new("/opt/SannyGit's/sannygit")).unwrap(),
            r"credential.helper=!'/opt/SannyGit'\''s/sannygit' credential"
        );
        assert_eq!(
            helper_config_value(Path::new(r"\\?\UNC\server\share\sannygit.exe")).unwrap(),
            r"credential.helper=!'\\server\share\sannygit.exe' credential"
        );
    }
}
