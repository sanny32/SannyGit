use super::{DETAILS_SEPARATOR, STDOUT_SEPARATOR};
use std::path::Path;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Recovery {
    IndexLocked,
    IndexPermissionDenied,
    IndexDiskFull,
    TrustRepository(String),
    SslCertificate(String),
}

pub(crate) fn is_ssl_certificate_error(error: &str) -> bool {
    let lower = error.to_ascii_lowercase();
    [
        "ssl certificate problem",
        "server certificate verification failed",
        "certificate verification failed",
        "certificate verify failed",
        "unable to get local issuer certificate",
        "self-signed certificate",
        "self signed certificate",
        "sec_e_untrusted_root",
        "cert_e_untrustedroot",
        "sec_e_cert_expired",
        "crypt_e_no_revocation_check",
        "crypt_e_revocation_offline",
        "the certificate is not trusted",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

pub(crate) fn for_error(error: &str) -> Option<Recovery> {
    let (summary, diagnostic) = error.split_once(DETAILS_SEPARATOR)?;
    let diagnostic = diagnostic
        .split_once(STDOUT_SEPARATOR)
        .map_or(diagnostic, |(stderr, _)| stderr);
    if is_ssl_certificate_error(diagnostic) {
        return crate::ssl_cert::extract_https_url(diagnostic).map(Recovery::SslCertificate);
    }
    if summary.starts_with("Git add failed.") {
        // Clean filters can write arbitrary stderr during add. Offer only advice.
        return diagnostic.lines().find_map(|line| {
            let lock = line.strip_prefix("fatal: Unable to create '")?;
            let (_, reason) = lock.rsplit_once("/index.lock': ")?;
            match reason.strip_suffix('.').unwrap_or(reason) {
                "File exists" => Some(Recovery::IndexLocked),
                "Permission denied" => Some(Recovery::IndexPermissionDenied),
                "No space left on device" => Some(Recovery::IndexDiskFull),
                _ => None,
            }
        });
    }
    if !summary.starts_with("Git rev-parse failed.") {
        return None;
    }
    let directory = dubious_ownership_directory(diagnostic)?;
    // The global exception must name a single absolute directory.
    (Path::new(&directory).is_absolute() && !directory.contains('*'))
        .then_some(Recovery::TrustRepository(directory))
}

/// Extract the repository path from a Git `detected dubious ownership` error.
pub(super) fn dubious_ownership_directory(error: &str) -> Option<String> {
    let details = error
        .split_once(DETAILS_SEPARATOR)
        .map_or(error, |(_, details)| details);
    let candidate = details
        .lines()
        .find_map(|line| {
            let (_, rest) = line.split_once("detected dubious ownership in repository at '")?;
            rest.strip_suffix('\'').map(str::to_owned)
        })
        .or_else(|| {
            // The suggested `git config` command stays untranslated across Git locales.
            details.lines().find_map(|line| {
                let raw = line
                    .trim()
                    .strip_prefix("git config --global --add safe.directory ")?
                    .trim();
                Some(unquote_shell_path(raw))
            })
        })?;
    if candidate.is_empty()
        || candidate == "*"
        || candidate.len() > 4096
        || candidate.chars().any(char::is_control)
    {
        return None;
    }
    Some(candidate)
}

fn unquote_shell_path(raw: &str) -> String {
    if let Some(inner) = raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
        inner.replace("'\\''", "'")
    } else if let Some(inner) = raw.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        inner.to_owned()
    } else {
        raw.to_owned()
    }
}
