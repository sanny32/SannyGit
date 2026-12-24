//! llm credentials implementation.
use super::*;

pub(super) fn restore_credential(config: &mut Config, secret: String) -> Result<(), String> {
    if secret.starts_with('{') {
        let saved: SavedCredential = serde_json::from_str(&secret)
            .map_err(|_| "The saved LLM credential is invalid".to_owned())?;
        if config.model.trim().is_empty() {
            config.model = saved.model;
        }
        config.api_key = saved.api_key.into();
    } else {
        config.api_key = secret.into();
    }
    Ok(())
}

pub(super) fn credential_user(endpoint: &str, repository: Option<&str>) -> String {
    let endpoint = chat_completions_endpoint(endpoint);
    match repository {
        Some(path) => format!("llm-api-key:repository:{}:{path}:{endpoint}", path.len()),
        None => format!("llm-api-key:{endpoint}"),
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn credential_entry(user: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(KEYRING_SERVICE, user)
        .map_err(|error| format!("Cannot access the OS credential manager: {error}"))
}

#[cfg(any(target_os = "macos", test))]
pub(super) enum ProtectedKeychainError {
    Unavailable,
    Failed(String),
}

#[cfg(any(target_os = "macos", test))]
pub(super) fn with_keychain_fallback<T>(
    protected: impl FnOnce() -> Result<T, ProtectedKeychainError>,
    fallback: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    match protected() {
        Ok(value) => Ok(value),
        Err(ProtectedKeychainError::Unavailable) => fallback(),
        Err(ProtectedKeychainError::Failed(error)) => Err(error),
    }
}

#[cfg(target_os = "macos")]
pub(super) mod macos_credentials {
    use security_framework::access_control::{ProtectionMode, SecAccessControl};
    use security_framework::passwords::{
        delete_generic_password_options, generic_password, set_generic_password_options,
        AccessControlOptions, PasswordOptions,
    };

    use super::{
        with_keychain_fallback, ProtectedKeychainError, KEYRING_SERVICE, LEGACY_KEYRING_USER,
        PROTECTED_KEYRING_SERVICE,
    };

    use crate::secret_store::{ITEM_NOT_FOUND, MISSING_ENTITLEMENT};

    fn options(user: &str) -> PasswordOptions {
        let mut options = PasswordOptions::new_generic_password(PROTECTED_KEYRING_SERVICE, user);
        options.use_protected_keychain();
        options
    }

    pub fn has_entry(service: &str, user: &str, protected: bool) -> Result<bool, String> {
        use core_foundation::{
            base::TCFType, boolean::CFBoolean, dictionary::CFDictionary, string::CFString,
        };
        use security_framework_sys::item::{
            kSecAttrAccount, kSecAttrService, kSecClass, kSecClassGenericPassword,
            kSecUseAuthenticationUI, kSecUseDataProtectionKeychain,
        };

        use security_framework_sys::keychain_item::SecItemCopyMatching;

        #[link(name = "Security", kind = "framework")]
        unsafe extern "C" {
            static kSecUseAuthenticationUIFail: core_foundation::string::CFStringRef;
        }

        // Request only a match status. Fail non-interactively instead of
        // skipping a protected match and reporting it as missing.
        let status = unsafe {
            let string = |value| CFString::wrap_under_get_rule(value);
            let mut query = vec![
                (
                    string(kSecClass),
                    string(kSecClassGenericPassword).into_CFType(),
                ),
                (
                    string(kSecAttrService),
                    CFString::new(service).into_CFType(),
                ),
                (string(kSecAttrAccount), CFString::new(user).into_CFType()),
                (
                    string(kSecUseAuthenticationUI),
                    string(kSecUseAuthenticationUIFail).into_CFType(),
                ),
            ];
            if protected {
                query.push((
                    string(kSecUseDataProtectionKeychain),
                    CFBoolean::true_value().into_CFType(),
                ));
            }
            let query = CFDictionary::from_CFType_pairs(&query);
            SecItemCopyMatching(query.as_concrete_TypeRef(), std::ptr::null_mut())
        };
        entry_status(status)
    }

    fn entry_status(status: i32) -> Result<bool, String> {
        const INTERACTION_NOT_ALLOWED: i32 = -25_308;

        match status {
            0 | INTERACTION_NOT_ALLOWED => Ok(true),
            ITEM_NOT_FOUND | MISSING_ENTITLEMENT => Ok(false),
            code => {
                let error = security_framework::base::Error::from_code(code);
                Err(format!(
                    "Cannot check for saved AI credentials in Keychain: {error}"
                ))
            }
        }
    }

    pub fn has_protected_or_login_entry(user: &str) -> Result<bool, String> {
        Ok(has_entry(PROTECTED_KEYRING_SERVICE, user, true)?
            || has_entry(KEYRING_SERVICE, user, false)?)
    }

    pub fn load_unprotected(user: &str) -> Result<Option<String>, String> {
        match generic_password(PasswordOptions::new_generic_password(KEYRING_SERVICE, user)) {
            Ok(secret) => String::from_utf8(secret)
                .map(Some)
                .map_err(|_| "The saved LLM API key is not valid UTF-8".to_owned()),
            Err(error) if error.code() == ITEM_NOT_FOUND => Ok(None),
            Err(error) => Err(format!(
                "Cannot read the LLM API key from the OS credential manager: {error}"
            )),
        }
    }

    pub fn load_legacy() -> Result<Option<String>, String> {
        // Creator metadata does not determine which process may read an item.
        // Let Keychain authorize this single native read, including entries
        // originally created by /usr/bin/security. Do not inspect them through
        // a separate process before asking for the secret.
        load_unprotected(LEGACY_KEYRING_USER)
    }

    pub fn delete_legacy() -> Result<(), String> {
        delete_unprotected(LEGACY_KEYRING_USER)
    }

    pub fn delete_unprotected(user: &str) -> Result<(), String> {
        // keyring::Entry::delete_credential reads the secret again before
        // deleting it. SecItemDelete only needs the service/account query.
        delete_password(PasswordOptions::new_generic_password(KEYRING_SERVICE, user))
    }

    pub fn save(user: &str, secret: &str) -> Result<(), String> {
        with_keychain_fallback(
            || {
                let mut options = options(user);
                // Keychain itself authenticates the read; a separate LAContext policy
                // evaluation cannot authorize access to a login-keychain ACL.
                let access = SecAccessControl::create_with_protection(
                    Some(ProtectionMode::AccessibleWhenUnlockedThisDeviceOnly),
                    AccessControlOptions::BIOMETRY_CURRENT_SET.bits(),
                )
                .map_err(|error| {
                    ProtectedKeychainError::Failed(format!(
                        "Cannot configure Touch ID protection: {error}"
                    ))
                })?;
                options.set_access_control(access);
                options.set_label("SannyGit LLM API key");
                set_generic_password_options(secret.as_bytes(), options)
                    .map_err(|error| protected_error(error, "save"))?;
                // Retire the scoped login entry only after a successful promotion.
                delete_unprotected(user).map_err(ProtectedKeychainError::Failed)
            },
            || {
                // Ad-hoc builds cannot use the data protection keychain. Keep
                // their credentials in the OS login keychain instead.
                set_generic_password_options(
                    secret.as_bytes(),
                    PasswordOptions::new_generic_password(KEYRING_SERVICE, user),
                )
                .map_err(|error| {
                    format!("Cannot save the LLM API key in the macOS Keychain: {error}")
                })
            },
        )
    }

    fn protected_error(
        error: security_framework::base::Error,
        action: &str,
    ) -> ProtectedKeychainError {
        if error.code() == MISSING_ENTITLEMENT {
            ProtectedKeychainError::Unavailable
        } else {
            ProtectedKeychainError::Failed(format!(
                "Cannot {action} the LLM API key with Touch ID protection: {error}"
            ))
        }
    }

    pub fn load(user: &str) -> Result<Option<String>, String> {
        with_keychain_fallback(
            || match generic_password(options(user)) {
                Ok(secret) => String::from_utf8(secret).map(Some).map_err(|_| {
                    ProtectedKeychainError::Failed(
                        "The saved LLM API key is not valid UTF-8".into(),
                    )
                }),
                Err(error) if error.code() == ITEM_NOT_FOUND => Ok(None),
                Err(error) => Err(protected_error(error, "unlock")),
            },
            // Let the caller try the login entry exactly once. Reading here as
            // well would duplicate access when the entry is absent. Cancellation
            // and authentication errors must stop the lookup.
            || Ok(None),
        )
    }

    pub fn delete(user: &str) -> Result<(), String> {
        delete_password(options(user))
    }

    fn delete_password(options: PasswordOptions) -> Result<(), String> {
        match delete_generic_password_options(options) {
            Ok(()) => Ok(()),
            Err(error) if matches!(error.code(), ITEM_NOT_FOUND | MISSING_ENTITLEMENT) => Ok(()),
            Err(error) => Err(format!("Cannot remove the saved LLM API key: {error}")),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn protected_match_requiring_interaction_is_still_a_saved_entry() {
            assert!(entry_status(0).unwrap());
            assert!(entry_status(-25_308).unwrap());
            assert!(!entry_status(ITEM_NOT_FOUND).unwrap());
            assert!(!entry_status(MISSING_ENTITLEMENT).unwrap());
        }

        #[test]
        #[ignore = "requires an unlocked macOS login keychain"]
        fn native_keychain_round_trip_uses_an_isolated_test_account() {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let mut config = crate::llm::Config {
                endpoint: format!(
                    "https://keychain-test-{}-{nonce}.invalid/v1",
                    std::process::id()
                ),
                model: "test-model".into(),
                api_key: "sannygit-dummy-test-key".into(),
                ..Default::default()
            };
            let user = crate::llm::credential_user(&config.endpoint, None);
            let result = (|| -> Result<_, String> {
                crate::llm::save_api_key(&config, None)?;
                assert!(has_protected_or_login_entry(&user)?);
                let mut restored = config.clone();
                restored.api_key.clear();
                restored.model.clear();
                crate::llm::load_api_key_if_needed(&mut restored, None)?;
                config.api_key = "sannygit-updated-dummy-test-key".into();
                config.model = "updated-test-model".into();
                crate::llm::save_api_key(&config, None)?;
                let mut updated = config.clone();
                updated.api_key.clear();
                updated.model.clear();
                crate::llm::load_api_key_if_needed(&mut updated, None)?;
                config.store_api_key = false;
                crate::llm::save_api_key(&config, None)?;
                config.store_api_key = true;
                let removed = super::super::load_api_key(&config, None)?;
                Ok((restored, updated, removed))
            })();
            // Clean up only this generated account, including on a failed read.
            let protected_cleanup = delete(&user);
            let login_cleanup = delete_unprotected(&user);
            protected_cleanup.unwrap();
            login_cleanup.unwrap();
            let (restored, updated, removed) = result.unwrap();
            assert_eq!(restored.api_key, "sannygit-dummy-test-key");
            assert_eq!(restored.model, "test-model");
            assert_eq!(updated.api_key, "sannygit-updated-dummy-test-key");
            assert_eq!(updated.model, "updated-test-model");
            assert_eq!(removed, None);
        }

        #[test]
        fn only_missing_entitlements_mark_protected_keychain_unavailable() {
            assert!(matches!(
                protected_error(
                    security_framework::base::Error::from_code(MISSING_ENTITLEMENT),
                    "save"
                ),
                ProtectedKeychainError::Unavailable
            ));
            // errSecUserCanceled, errSecAuthFailed, errSecInteractionNotAllowed.
            for code in [-128, -25_293, -25_308] {
                assert!(matches!(
                    protected_error(security_framework::base::Error::from_code(code), "unlock"),
                    ProtectedKeychainError::Failed(_)
                ));
            }
        }
    }
}

#[cfg(any(target_os = "macos", test))]
pub(super) fn load_api_key_from_stores(
    protected: impl FnOnce() -> Result<Option<String>, String>,
    scoped: impl FnOnce() -> Result<Option<String>, String>,
    legacy: impl FnOnce() -> Result<Option<String>, String>,
) -> Result<Option<String>, String> {
    // Generation only reads credentials. Migrating or rewriting a login item
    // here can require additional authorization dialogs for the same key.
    if let Some(secret) = protected()? {
        return Ok(Some(secret));
    }
    if let Some(secret) = scoped()? {
        return Ok(Some(secret));
    }
    legacy()
}

fn load_api_key(config: &Config, repository: Option<&str>) -> Result<Option<String>, String> {
    if !config.store_api_key {
        return Ok(None);
    }
    let endpoint = chat_completions_endpoint(&config.endpoint);
    let user = credential_user(&endpoint, repository);
    #[cfg(test)]
    CREDENTIAL_READS.with(|reads| reads.set(reads.get() + 1));
    load_secret(&user, repository.is_none() && endpoint == DEFAULT_ENDPOINT)
}

pub(super) fn load_secret(user: &str, allow_legacy: bool) -> Result<Option<String>, String> {
    #[cfg(target_os = "macos")]
    {
        load_api_key_from_stores(
            || macos_credentials::load(user),
            || macos_credentials::load_unprotected(user),
            || {
                if allow_legacy {
                    macos_credentials::load_legacy()
                } else {
                    Ok(None)
                }
            },
        )
    }
    #[cfg(not(target_os = "macos"))]
    {
        let entry = credential_entry(user)?;
        match entry.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) if allow_legacy => {
                match credential_entry(LEGACY_KEYRING_USER)?.get_password() {
                    Ok(secret) => Ok(Some(secret)),
                    Err(keyring::Error::NoEntry) => Ok(None),
                    Err(error) => Err(format!(
                        "Cannot read the LLM API key from the OS credential manager: {error}"
                    )),
                }
            }
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(format!(
                "Cannot read the LLM API key from the OS credential manager: {error}"
            )),
        }
    }
}

pub fn load_api_key_if_needed(config: &mut Config, repository: Option<&str>) -> Result<(), String> {
    if !config.chatgpt_subscription && config.api_key.is_empty() {
        if let Some(api_key) = repository
            .is_none()
            .then(|| std::env::var_os("SANNYGIT_LLM_API_KEY"))
            .flatten()
        {
            config.api_key = api_key.to_string_lossy().into_owned().into();
        } else if let Some(api_key) = load_api_key(config, repository)? {
            restore_credential(config, api_key)?;
        }
    }
    Ok(())
}

pub fn save_api_key(config: &Config, repository: Option<&str>) -> Result<(), String> {
    let endpoint = chat_completions_endpoint(&config.endpoint);
    let user = credential_user(&endpoint, repository);
    let secret = if config.store_api_key && !config.api_key.is_empty() {
        let secret = serde_json::to_string(&SavedCredential {
            model: config.model.trim().to_owned(),
            api_key: config.api_key.as_str().to_owned(),
        })
        .map_err(|_| "Cannot encode the LLM credential".to_owned())?;
        Some(secret)
    } else {
        None
    };
    save_secret(&user, secret.as_deref())?;
    if repository.is_none() && endpoint == DEFAULT_ENDPOINT {
        #[cfg(target_os = "macos")]
        {
            macos_credentials::delete_legacy()
        }
        #[cfg(not(target_os = "macos"))]
        {
            match credential_entry(LEGACY_KEYRING_USER)?.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(error) => Err(format!("Cannot remove the saved LLM API key: {error}")),
            }
        }
    } else {
        Ok(())
    }
}

pub(super) fn save_secret(user: &str, secret: Option<&str>) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    match secret {
        Some(secret) => macos_credentials::save(user, secret),
        None => {
            macos_credentials::delete(user)?;
            macos_credentials::delete_unprotected(user)
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let entry = credential_entry(user)?;
        if let Some(secret) = secret {
            return entry
                .set_password(secret)
                .map_err(|error| format!("Cannot save the credential securely: {error}"));
        }
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(format!("Cannot remove the saved credential: {error}")),
        }
    }
}
