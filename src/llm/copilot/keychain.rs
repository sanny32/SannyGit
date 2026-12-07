use core_foundation::{
    base::{CFType, TCFType},
    boolean::CFBoolean,
    data::CFData,
    dictionary::CFDictionary,
    string::CFString,
};
use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
use security_framework_sys::{
    item::{
        kSecAttrAccount, kSecAttrService, kSecClass, kSecClassGenericPassword, kSecReturnData,
        kSecUseAuthenticationContext, kSecUseDataProtectionKeychain, kSecValueData,
    },
    keychain_item::{SecItemCopyMatching, SecItemUpdate},
};

use super::{Credential, COPILOT_KEYRING_USER};
use crate::llm::{macos_credentials, PROTECTED_KEYRING_SERVICE};

#[link(name = "LocalAuthentication", kind = "framework")]
unsafe extern "C" {}

const ITEM_NOT_FOUND: i32 = -25_300;
const MISSING_ENTITLEMENT: i32 = -34_018;

/// Keeps Keychain's authorization alive through a single OAuth refresh.
pub(super) struct Authorization(Retained<AnyObject>);

impl Authorization {
    fn new() -> Result<Self, String> {
        // SAFETY: LAContext is supplied by LocalAuthentication and supports +new.
        let context: Option<Retained<AnyObject>> = unsafe { msg_send![class!(LAContext), new] };
        context
            .map(Self)
            .ok_or_else(|| "Cannot create a Keychain authentication context".into())
    }

    pub(super) fn load() -> Result<(Option<String>, Option<Self>), String> {
        let authorization = Self::new()?;
        let mut attributes = authorization.query();
        // SAFETY: Security supplies a live CFString constant.
        attributes.push(unsafe {
            (
                CFString::wrap_under_get_rule(kSecReturnData),
                CFBoolean::true_value().into_CFType(),
            )
        });
        let query = CFDictionary::from_CFType_pairs(&attributes);
        let mut result = std::ptr::null();
        // SAFETY: query is a valid dictionary and result is writable.
        let status = unsafe { SecItemCopyMatching(query.as_concrete_TypeRef(), &mut result) };
        match status {
            0 if !result.is_null() => {
                // SAFETY: A successful Copy call transfers ownership to the caller.
                let value = unsafe { CFType::wrap_under_create_rule(result) };
                let data = value
                    .downcast_into::<CFData>()
                    .ok_or("Unexpected GitHub credential data from Keychain")?;
                let secret = String::from_utf8(data.bytes().to_vec())
                    .map_err(|_| "The saved GitHub credential is not valid UTF-8")?;
                Ok((Some(secret), Some(authorization)))
            }
            ITEM_NOT_FOUND | MISSING_ENTITLEMENT => Ok((
                macos_credentials::load_unprotected(COPILOT_KEYRING_USER)?,
                None,
            )),
            0 => Err("Missing GitHub credential data from Keychain".into()),
            error => Err(keychain_error("unlock", error)),
        }
    }

    pub(super) fn update(&self, credential: &Credential) -> Result<(), String> {
        let secret = credential.encode()?;
        let query = CFDictionary::from_CFType_pairs(&self.query());
        // SAFETY: Security supplies a live CFString constant.
        let value_key = unsafe { CFString::wrap_under_get_rule(kSecValueData) };
        let update = CFDictionary::from_CFType_pairs(&[(
            value_key,
            CFData::from_buffer(secret.as_bytes()).into_CFType(),
        )]);
        // SAFETY: Both dictionaries are valid for the duration of the call.
        let status =
            unsafe { SecItemUpdate(query.as_concrete_TypeRef(), update.as_concrete_TypeRef()) };
        if status == 0 {
            Ok(())
        } else {
            Err(keychain_error("update", status))
        }
    }

    fn query(&self) -> Vec<(CFString, CFType)> {
        // SAFETY: Security's keys are live CFStrings. Keychain accepts an
        // LAContext object as a CFDictionary value and the dictionary retains it.
        unsafe {
            let key = |value| CFString::wrap_under_get_rule(value);
            vec![
                (key(kSecClass), key(kSecClassGenericPassword).into_CFType()),
                (
                    key(kSecAttrService),
                    CFString::new(PROTECTED_KEYRING_SERVICE).into_CFType(),
                ),
                (
                    key(kSecAttrAccount),
                    CFString::new(COPILOT_KEYRING_USER).into_CFType(),
                ),
                (
                    key(kSecUseDataProtectionKeychain),
                    CFBoolean::true_value().into_CFType(),
                ),
                (
                    key(kSecUseAuthenticationContext),
                    CFType::wrap_under_get_rule(Retained::as_ptr(&self.0).cast()),
                ),
            ]
        }
    }
}

fn keychain_error(action: &str, status: i32) -> String {
    let error = security_framework::base::Error::from_code(status);
    format!("Cannot {action} the GitHub credential in the protected Keychain: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protected_queries_keep_the_same_native_context() {
        let authorization = Authorization::new().unwrap();
        let pointer = Retained::as_ptr(&authorization.0).cast();
        // SAFETY: Security supplies live CFString constants.
        let (context_key, protected_key) = unsafe {
            (
                CFString::wrap_under_get_rule(kSecUseAuthenticationContext),
                CFString::wrap_under_get_rule(kSecUseDataProtectionKeychain),
            )
        };
        for _ in 0..2 {
            let query = CFDictionary::from_CFType_pairs(&authorization.query());
            assert_eq!(query.get(&context_key).as_CFTypeRef(), pointer);
            assert_eq!(
                query.get(&protected_key).as_CFTypeRef(),
                CFBoolean::true_value().as_CFTypeRef()
            );
        }
    }
}
