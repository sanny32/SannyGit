use std::{
    fs::{self, OpenOptions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::Duration,
};

use reqwest::Url;
use ring::digest::{Context, SHA256};

use super::{
    evaluate_release, select_latest_release, GitHubRelease, ReleaseAsset, UpdateCheckOutcome,
    Version, RELEASES_API_URL,
};

const MAX_CHECKSUM_BYTES: usize = 256 * 1024;
const MAX_RELEASES_JSON_BYTES: usize = 2 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadResult {
    pub path: PathBuf,
    pub sha256_verified: bool,
    pub sha256_hex: String,
}

/// Enforces HTTPS-only URLs (with loopback HTTP allowed only in unit tests).
pub(crate) fn validate_https_url(raw: &str) -> Result<Url, String> {
    let url = Url::parse(raw.trim()).map_err(|_| "updates.error.invalid_url".to_owned())?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err("updates.error.invalid_url".to_owned());
    }
    match url.scheme() {
        "https" if url.has_host() => Ok(url),
        #[cfg(test)]
        "http"
            if matches!(
                url.host_str(),
                Some("127.0.0.1" | "localhost" | "::1" | "[::1]")
            ) =>
        {
            Ok(url)
        }
        _ => Err("updates.error.https_required".to_owned()),
    }
}

/// Enforces HTTPS and restricts release asset downloads to trusted GitHub hosts.
pub(crate) fn validate_download_url(raw: &str) -> Result<Url, String> {
    let url = validate_https_url(raw)?;
    let host = url
        .host_str()
        .unwrap_or_default()
        .trim_end_matches('.')
        .to_ascii_lowercase();
    let allowed = host == "github.com"
        || host.ends_with(".github.com")
        || host.ends_with(".githubusercontent.com");
    #[cfg(test)]
    let allowed = allowed || matches!(host.as_str(), "127.0.0.1" | "localhost" | "::1" | "[::1]");
    if !allowed {
        return Err("Update download host is not allowed.".to_owned());
    }
    Ok(url)
}

fn api_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(format!("SannyGit/{}", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(20))
        .redirect(https_only_redirects())
        .build()
        .map_err(|error| format!("Failed to initialize HTTP client: {error}"))
}

fn download_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(format!("SannyGit/{}", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(20))
        .redirect(safe_download_redirects())
        .build()
        .map_err(|error| format!("Failed to initialize HTTP client: {error}"))
}

fn https_only_redirects() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= MAX_REDIRECTS {
            return attempt.error("Too many redirects");
        }
        if validate_https_url(attempt.url().as_str()).is_err() {
            return attempt.error("Redirect target must use HTTPS");
        }
        attempt.follow()
    })
}

fn safe_download_redirects() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= MAX_REDIRECTS {
            return attempt.error("Too many redirects");
        }
        if validate_download_url(attempt.url().as_str()).is_err() {
            return attempt.error("Redirect target host is not allowed");
        }
        attempt.follow()
    })
}

async fn read_bounded_bytes(
    response: &mut reqwest::Response,
    limit: usize,
    too_large_error: &str,
) -> Result<Vec<u8>, String> {
    if response
        .content_length()
        .is_some_and(|len| len > limit as u64)
    {
        return Err(too_large_error.to_owned());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("Failed to read update response: {error}"))?
    {
        if bytes.len().saturating_add(chunk.len()) > limit {
            return Err(too_large_error.to_owned());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// Checks GitHub Releases (or a custom HTTPS manifest URL) for a newer version.
pub fn check_for_updates(
    current: Version,
    include_prerelease: bool,
    api_url: Option<&str>,
) -> Result<UpdateCheckOutcome, String> {
    let url = validate_https_url(api_url.unwrap_or(RELEASES_API_URL))?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("Failed to start update runtime: {error}"))?;
    runtime.block_on(async move {
        let client = api_client()?;
        let mut response = client
            .get(url)
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|error| format!("Could not reach update server: {error}"))?;
        let status = response.status();
        if !status.is_success() {
            return Err(format!("Update server returned HTTP {}", status.as_u16()));
        }
        let bytes = read_bounded_bytes(
            &mut response,
            MAX_RELEASES_JSON_BYTES,
            "Update catalog response exceeds the 2 MiB limit.",
        )
        .await?;
        let body = String::from_utf8(bytes)
            .map_err(|_| "Update server returned non-UTF-8 response.".to_owned())?;
        let releases = parse_releases_payload(&body)?;
        let latest = select_latest_release(releases, include_prerelease);
        Ok(evaluate_release(current, latest))
    })
}

pub(crate) fn parse_releases_payload(body: &str) -> Result<Vec<GitHubRelease>, String> {
    let trimmed = body.trim_start();
    if trimmed.starts_with('[') {
        serde_json::from_str::<Vec<GitHubRelease>>(trimmed)
            .map_err(|error| format!("Invalid release catalog format: {error}"))
    } else {
        serde_json::from_str::<GitHubRelease>(trimmed)
            .map(|single| vec![single])
            .map_err(|error| format!("Invalid release format: {error}"))
    }
}

/// Parses a `SHA256SUMS` file (`<64-hex>  <filename>` or `<64-hex> *<filename>`)
/// and returns the expected lowercase hex digest for `asset_name`.
pub fn parse_sha256sums(contents: &str, asset_name: &str) -> Option<String> {
    let target = asset_name.trim();
    for line in contents.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(2, char::is_whitespace);
        let digest = parts.next()?.trim();
        let file = parts.next()?.trim().trim_start_matches('*');
        let basename = file.rsplit(['/', '\\']).next().unwrap_or(file);
        if basename.eq_ignore_ascii_case(target) && is_valid_sha256_hex(digest) {
            return Some(digest.to_ascii_lowercase());
        }
    }
    None
}

fn is_valid_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Computes lowercase hex SHA-256 of a file and verifies it against `expected_hex`.
#[cfg(test)]
pub fn verify_sha256(path: &Path, expected_hex: &str) -> Result<String, String> {
    let mut file =
        fs::File::open(path).map_err(|error| format!("Cannot read downloaded file: {error}"))?;
    let mut context = Context::new(&SHA256);
    let mut buffer = [0u8; 32 * 1024];
    loop {
        let read = std::io::Read::read(&mut file, &mut buffer)
            .map_err(|error| format!("Failed reading downloaded file: {error}"))?;
        if read == 0 {
            break;
        }
        context.update(&buffer[..read]);
    }
    let actual = encode_hex(context.finish().as_ref());
    if !actual.eq_ignore_ascii_case(expected_hex.trim()) {
        return Err(format!(
            "SHA-256 checksum mismatch for {} (expected {}, got {actual})",
            path.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("update file"),
            expected_hex.trim()
        ));
    }
    Ok(actual)
}

/// Downloads `asset` into `destination_dir`, requiring SHA-256 verification against
/// `checksum_asset`. Deletes partial/corrupt files on error or cancel.
pub fn download_and_verify(
    asset: &ReleaseAsset,
    checksum_asset: Option<&ReleaseAsset>,
    destination_dir: &Path,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(DownloadProgress),
) -> Result<DownloadResult, String> {
    let download_url = validate_download_url(&asset.download_url)?;
    let checksum_entry = checksum_asset
        .ok_or_else(|| "Release is missing a SHA-256 checksum manifest.".to_owned())?;
    let checksum_url = validate_download_url(&checksum_entry.download_url)?;

    fs::create_dir_all(destination_dir)
        .map_err(|error| format!("Cannot prepare update directory: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(destination_dir, fs::Permissions::from_mode(0o700));
    }
    let file_name = sanitize_asset_filename(&asset.name)?;
    let final_path = destination_dir.join(&file_name);
    static NEXT_PART: AtomicU64 = AtomicU64::new(0);
    let (temp_path, mut file) = loop {
        let candidate = destination_dir.join(format!(
            ".sannygit-update-{}-{}.part",
            std::process::id(),
            NEXT_PART.fetch_add(1, Ordering::Relaxed)
        ));
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        match opts.open(&candidate) {
            Ok(file) => break (candidate, file),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(format!("Cannot create temporary update file: {error}"));
            }
        }
    };

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("Failed to start download runtime: {error}"))?;

    let temp_for_cleanup = temp_path.clone();
    let result = runtime.block_on(async move {
        let client = download_client()?;

        if cancel.load(Ordering::Relaxed) {
            return Err("Update download cancelled.".to_owned());
        }
        let mut checksum_response = client
            .get(checksum_url)
            .send()
            .await
            .map_err(|error| format!("Failed to download SHA-256 checksums: {error}"))?;
        if !checksum_response.status().is_success() {
            return Err(format!(
                "Checksum download returned HTTP {}",
                checksum_response.status().as_u16()
            ));
        }
        let bytes = read_bounded_bytes(
            &mut checksum_response,
            MAX_CHECKSUM_BYTES,
            "SHA-256 checksum file is unexpectedly large.",
        )
        .await?;
        let text = String::from_utf8_lossy(&bytes);
        let expected_sha256 = parse_sha256sums(&text, &asset.name)
            .ok_or_else(|| format!("SHA-256 checksum missing for {}.", asset.name))?;

        let mut response = client
            .get(download_url)
            .send()
            .await
            .map_err(|error| format!("Failed to download update: {error}"))?;
        if !response.status().is_success() {
            return Err(format!(
                "Download server returned HTTP {}",
                response.status().as_u16()
            ));
        }

        let total = response
            .content_length()
            .or_else(|| (asset.size > 0).then_some(asset.size));
        let mut downloaded: u64 = 0;
        let mut hasher = Context::new(&SHA256);

        on_progress(DownloadProgress { downloaded, total });
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| format!("Download interrupted: {error}"))?
        {
            if cancel.load(Ordering::Relaxed) {
                return Err("Update download cancelled.".to_owned());
            }
            file.write_all(&chunk)
                .map_err(|error| format!("Failed writing update file: {error}"))?;
            hasher.update(&chunk);
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            on_progress(DownloadProgress { downloaded, total });
        }
        file.flush()
            .map_err(|error| format!("Failed flushing update file: {error}"))?;
        drop(file);

        let actual_hex = encode_hex(hasher.finish().as_ref());
        if !actual_hex.eq_ignore_ascii_case(&expected_sha256) {
            return Err(format!(
                "SHA-256 checksum mismatch for {} (expected {expected_sha256}, got {actual_hex})",
                asset.name
            ));
        }

        if final_path.exists() {
            let _ = fs::remove_file(&final_path);
        }
        fs::rename(&temp_path, &final_path)
            .map_err(|error| format!("Failed finalizing update file: {error}"))?;

        Ok(DownloadResult {
            path: final_path,
            sha256_verified: true,
            sha256_hex: actual_hex,
        })
    });

    if result.is_err() {
        let _ = fs::remove_file(&temp_for_cleanup);
    }
    result
}

pub(crate) fn sanitize_asset_filename(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return Err("Invalid update asset filename.".to_owned());
    }
    Ok(trimmed.to_owned())
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}
