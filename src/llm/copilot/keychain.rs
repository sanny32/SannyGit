use super::COPILOT_KEYRING_USER;
use crate::llm::macos_credentials;

pub(super) fn load() -> Result<Option<String>, String> {
    // Shared with the LLM key: no biometric or password prompt. An older
    // Touch ID item is removed on this read; the user stores it again.
    if let Some(secret) = macos_credentials::load(COPILOT_KEYRING_USER)? {
        return Ok(Some(secret));
    }
    macos_credentials::load_unprotected(COPILOT_KEYRING_USER)
}
