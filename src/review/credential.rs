use super::Target;

const SERVICE: &str = "SannyGit GitHub Review";

fn account(target: &Target) -> String {
    format!("{}/{}", target.owner, target.repo).to_ascii_lowercase()
}

#[cfg(target_os = "macos")]
pub(crate) fn load_token(target: &Target) -> Result<Option<String>, String> {
    use security_framework::passwords::get_generic_password;

    match get_generic_password(SERVICE, &account(target)) {
        Ok(secret) => String::from_utf8(secret)
            .map(Some)
            .map_err(|_| "review.token_read_error".into()),
        Err(error) if error.code() == -25300 => Ok(None),
        Err(_) => Err("review.token_read_error".into()),
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn update_token(target: &Target, token: Option<&str>) -> Result<(), String> {
    use security_framework::passwords::{delete_generic_password, set_generic_password};

    let user = account(target);
    match token {
        Some(token) => set_generic_password(SERVICE, &user, token.as_bytes()),
        None => match delete_generic_password(SERVICE, &user) {
            Err(error) if error.code() == -25300 => Ok(()),
            result => result,
        },
    }
    .map_err(|_| "review.token_write_error".into())
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn load_token(target: &Target) -> Result<Option<String>, String> {
    let entry =
        keyring::Entry::new(SERVICE, &account(target)).map_err(|_| "review.token_read_error")?;
    match entry.get_secret() {
        Ok(secret) => String::from_utf8(secret)
            .map(Some)
            .map_err(|_| "review.token_read_error".into()),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err("review.token_read_error".into()),
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn update_token(target: &Target, token: Option<&str>) -> Result<(), String> {
    let entry =
        keyring::Entry::new(SERVICE, &account(target)).map_err(|_| "review.token_write_error")?;
    match token {
        Some(token) => entry.set_secret(token.as_bytes()),
        None => match entry.delete_credential() {
            Err(keyring::Error::NoEntry) => Ok(()),
            result => result,
        },
    }
    .map_err(|_| "review.token_write_error".into())
}
