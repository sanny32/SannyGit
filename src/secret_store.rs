//! Cross-platform OS credential storage helpers (macOS Keychain, Windows/Linux keyring)
//! and zeroizing secret string wrapper.

use std::{
    fmt,
    ops::{Deref, DerefMut},
};
use zeroize::Zeroize;

/// A heap-allocated secret string that redacts itself in `Debug` output and
/// zeroizes its buffer on drop.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct SecretString(String);

impl SecretString {
    pub fn new() -> Self {
        Self(String::new())
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl Drop for SecretString {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() {
            f.write_str("\"\"")
        } else {
            f.write_str("\"[redacted]\"")
        }
    }
}

impl Deref for SecretString {
    type Target = String;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for SecretString {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl AsRef<str> for SecretString {
    fn as_ref(&self) -> &str {
        self.0.as_str()
    }
}

impl From<String> for SecretString {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl From<&str> for SecretString {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl PartialEq<&str> for SecretString {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl PartialEq<String> for SecretString {
    fn eq(&self, other: &String) -> bool {
        self.0 == *other
    }
}

impl eframe::egui::TextBuffer for SecretString {
    fn is_mutable(&self) -> bool {
        self.0.is_mutable()
    }

    fn as_str(&self) -> &str {
        self.0.as_str()
    }

    fn insert_text(&mut self, text: &str, char_index: eframe::egui::text::CharIndex) -> usize {
        self.0.insert_text(text, char_index)
    }

    fn delete_char_range(&mut self, char_range: std::ops::Range<eframe::egui::text::CharIndex>) {
        self.0.delete_char_range(char_range);
    }

    fn type_id(&self) -> std::any::TypeId {
        std::any::TypeId::of::<Self>()
    }
}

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
fn protected_options(
    service: &str,
    account: &str,
) -> security_framework::passwords::PasswordOptions {
    let mut options =
        security_framework::passwords::PasswordOptions::new_generic_password(service, account);
    options.use_protected_keychain();
    options
}

#[cfg(target_os = "macos")]
pub(crate) fn read(service: &str, account: &str) -> Result<Option<String>, SecretStoreError> {
    use security_framework::passwords::{generic_password, PasswordOptions};

    match generic_password(protected_options(service, account)) {
        Ok(secret) => {
            return String::from_utf8(secret)
                .map(Some)
                .map_err(|_| SecretStoreError::InvalidUtf8)
        }
        Err(error) if matches!(error.code(), ITEM_NOT_FOUND | MISSING_ENTITLEMENT) => {}
        Err(_) => return Err(SecretStoreError::Backend),
    }

    match generic_password(PasswordOptions::new_generic_password(service, account)) {
        Ok(secret) => String::from_utf8(secret)
            .map(Some)
            .map_err(|_| SecretStoreError::InvalidUtf8),
        Err(error) if error.code() == ITEM_NOT_FOUND => Ok(None),
        Err(_) => Err(SecretStoreError::Backend),
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn write(service: &str, account: &str, secret: &str) -> Result<(), SecretStoreError> {
    use security_framework::access_control::{ProtectionMode, SecAccessControl};
    use security_framework::passwords::{
        delete_generic_password_options, set_generic_password_options, PasswordOptions,
    };

    let mut options = protected_options(service, account);
    if let Ok(access) = SecAccessControl::create_with_protection(
        Some(ProtectionMode::AccessibleWhenUnlockedThisDeviceOnly),
        0,
    ) {
        options.set_access_control(access);
    }
    match set_generic_password_options(secret.as_bytes(), options) {
        Ok(()) => {
            let _ = delete_generic_password_options(PasswordOptions::new_generic_password(
                service, account,
            ));
            Ok(())
        }
        Err(error) if error.code() == MISSING_ENTITLEMENT => set_generic_password_options(
            secret.as_bytes(),
            PasswordOptions::new_generic_password(service, account),
        )
        .map_err(|_| SecretStoreError::Backend),
        Err(_) => Err(SecretStoreError::Backend),
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn delete(service: &str, account: &str) -> Result<(), SecretStoreError> {
    use security_framework::passwords::{delete_generic_password_options, PasswordOptions};

    match delete_generic_password_options(protected_options(service, account)) {
        Ok(()) => {}
        Err(error) if matches!(error.code(), ITEM_NOT_FOUND | MISSING_ENTITLEMENT) => {}
        Err(_) => return Err(SecretStoreError::Backend),
    }
    match delete_generic_password_options(PasswordOptions::new_generic_password(service, account)) {
        Ok(()) => Ok(()),
        Err(error) if error.code() == ITEM_NOT_FOUND => Ok(()),
        Err(_) => Err(SecretStoreError::Backend),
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
