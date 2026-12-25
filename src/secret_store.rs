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

/// File-based login keychain only.
///
/// Signed builds keep hosting and review tokens in the data protection keychain.
/// Setting `kSecUseDataProtectionKeychain` to false keeps removal of an older
/// login item from also deleting that saved token.
#[cfg(target_os = "macos")]
fn login_options(service: &str, account: &str) -> security_framework::passwords::PasswordOptions {
    use core_foundation::base::TCFType;
    use core_foundation::boolean::CFBoolean;
    use core_foundation::string::CFString;
    use security_framework_sys::item::kSecUseDataProtectionKeychain;

    let mut options =
        security_framework::passwords::PasswordOptions::new_generic_password(service, account);
    #[allow(deprecated)]
    unsafe {
        options.query.push((
            CFString::wrap_under_get_rule(kSecUseDataProtectionKeychain),
            CFBoolean::from(false).into_CFType(),
        ));
    }
    options
}

#[cfg(target_os = "macos")]
pub(crate) fn read(service: &str, account: &str) -> Result<Option<String>, SecretStoreError> {
    use security_framework::passwords::generic_password;

    match generic_password(protected_options(service, account)) {
        Ok(secret) => {
            return String::from_utf8(secret)
                .map(Some)
                .map_err(|_| SecretStoreError::InvalidUtf8)
        }
        Err(error) if matches!(error.code(), ITEM_NOT_FOUND | MISSING_ENTITLEMENT) => {}
        Err(_) => return Err(SecretStoreError::Backend),
    }

    match generic_password(login_options(service, account)) {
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
        delete_generic_password_options, set_generic_password_options,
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
            let _ = delete_generic_password_options(login_options(service, account));
            Ok(())
        }
        Err(error) if error.code() == MISSING_ENTITLEMENT => {
            set_generic_password_options(secret.as_bytes(), login_options(service, account))
                .map_err(|_| SecretStoreError::Backend)
        }
        Err(_) => Err(SecretStoreError::Backend),
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn delete(service: &str, account: &str) -> Result<(), SecretStoreError> {
    use security_framework::passwords::delete_generic_password_options;

    match delete_generic_password_options(protected_options(service, account)) {
        Ok(()) => {}
        Err(error) if matches!(error.code(), ITEM_NOT_FOUND | MISSING_ENTITLEMENT) => {}
        Err(_) => return Err(SecretStoreError::Backend),
    }
    match delete_generic_password_options(login_options(service, account)) {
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

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use core_foundation::base::TCFType;
    use core_foundation::boolean::CFBoolean;
    use core_foundation::string::CFString;
    use security_framework_sys::item::kSecUseDataProtectionKeychain;

    use super::login_options;

    #[test]
    fn login_query_stays_on_the_file_keychain() {
        let options = login_options("SannyGit test", "account");
        let expected = unsafe { CFString::wrap_under_get_rule(kSecUseDataProtectionKeychain) };
        #[allow(deprecated)]
        let flag = options.query.iter().find_map(|(key, value)| {
            (key == &expected).then(|| {
                bool::from(
                    value
                        .downcast::<CFBoolean>()
                        .expect("data protection attribute is a boolean"),
                )
            })
        });
        assert_eq!(flag, Some(false));
    }

    #[test]
    #[ignore = "writes an entry in the macOS keychain"]
    fn token_round_trip_keeps_the_saved_secret() {
        let service = "SannyGit Hosting Server Test";
        let account = format!(
            "round-trip-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        );
        let result = (|| -> Result<(), super::SecretStoreError> {
            super::write(service, &account, "first-token")?;
            assert_eq!(
                super::read(service, &account)?.as_deref(),
                Some("first-token")
            );
            super::write(service, &account, "updated-token")?;
            assert_eq!(
                super::read(service, &account)?.as_deref(),
                Some("updated-token")
            );
            super::delete(service, &account)?;
            assert_eq!(super::read(service, &account)?, None);
            Ok(())
        })();
        let _ = super::delete(service, &account);
        result.expect("keychain round trip");
    }
}
