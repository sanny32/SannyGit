//! Cross-platform OS credential storage helpers (macOS Keychain, Windows/Linux keyring).

#[cfg(target_os = "macos")]
pub(crate) const ITEM_NOT_FOUND: i32 = -25_300;
#[cfg(target_os = "macos")]
pub(crate) const MISSING_ENTITLEMENT: i32 = -34_018;

#[derive(Debug)]
pub(crate) enum SecretStoreError {
    InvalidUtf8,
    Backend,
}

#[cfg(target_os = "macos")]
pub(crate) fn read(service: &str, account: &str) -> Result<Option<String>, SecretStoreError> {
    use security_framework::passwords::get_generic_password;

    match get_generic_password(service, account) {
        Ok(secret) => String::from_utf8(secret)
            .map(Some)
            .map_err(|_| SecretStoreError::InvalidUtf8),
        Err(error) if error.code() == ITEM_NOT_FOUND => Ok(None),
        Err(_) => Err(SecretStoreError::Backend),
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn write(service: &str, account: &str, secret: &str) -> Result<(), SecretStoreError> {
    use security_framework::passwords::set_generic_password;

    set_generic_password(service, account, secret.as_bytes()).map_err(|_| SecretStoreError::Backend)
}

#[cfg(target_os = "macos")]
pub(crate) fn delete(service: &str, account: &str) -> Result<(), SecretStoreError> {
    use security_framework::passwords::delete_generic_password;

    match delete_generic_password(service, account) {
        Err(error) if error.code() == ITEM_NOT_FOUND => Ok(()),
        result => result.map_err(|_| SecretStoreError::Backend),
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn read(service: &str, account: &str) -> Result<Option<String>, SecretStoreError> {
    let entry = keyring::Entry::new(service, account).map_err(|_| SecretStoreError::Backend)?;
    match entry.get_secret() {
        Ok(secret) => String::from_utf8(secret)
            .map(Some)
            .map_err(|_| SecretStoreError::InvalidUtf8),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err(SecretStoreError::Backend),
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn write(service: &str, account: &str, secret: &str) -> Result<(), SecretStoreError> {
    let entry = keyring::Entry::new(service, account).map_err(|_| SecretStoreError::Backend)?;
    entry
        .set_secret(secret.as_bytes())
        .map_err(|_| SecretStoreError::Backend)
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn delete(service: &str, account: &str) -> Result<(), SecretStoreError> {
    let entry = keyring::Entry::new(service, account).map_err(|_| SecretStoreError::Backend)?;
    match entry.delete_credential() {
        Err(keyring::Error::NoEntry) => Ok(()),
        result => result.map_err(|_| SecretStoreError::Backend),
    }
}
