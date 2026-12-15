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
    let ephemeral =
        request("protocol=https\nhost=example.test\nusername=me\npassword=secret\nephemeral=1\n");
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
