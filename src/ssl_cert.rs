//! Inspecting, importing, and persisting trusted SSL certificates for Git HTTPS remotes.
pub mod x509;

use rustls::{
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    DigitallySignedStruct, Error as RustlsError, SignatureScheme,
};
use rustls_pki_types::{CertificateDer, ServerName, UnixTime};
use std::{
    fs,
    io::Write,
    net::{TcpStream, ToSocketAddrs},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
pub use x509::CertificateInfo;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const IO_TIMEOUT: Duration = Duration::from_secs(10);
const TRUSTED_CERTS_DIR: &str = "trusted-certs";

/// Parsed HTTPS origin (`https://host[:port]/`) extracted from a Git remote URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpsOrigin {
    pub host: String,
    pub port: u16,
    /// Normalized Git `http.<url>` key prefix, e.g. `https://git.example.local/` or
    /// `https://git.example.local:8443/`.
    pub git_origin: String,
}

impl HttpsOrigin {
    /// Parse an `https://...` URL and return its host, port, and normalized Git origin.
    pub fn parse(raw_url: &str) -> Option<Self> {
        let url = reqwest::Url::parse(raw_url.trim()).ok()?;
        if url.scheme() != "https" {
            return None;
        }
        let host = url.host_str()?.trim();
        if host.is_empty() {
            return None;
        }
        let port = url.port().unwrap_or(443);
        let git_origin = match url.port() {
            Some(p) => format!("https://{host}:{p}/"),
            None => format!("https://{host}/"),
        };
        Some(Self {
            host: host.to_owned(),
            port,
            git_origin,
        })
    }

    pub fn display_host(&self) -> String {
        if self.port == 443 {
            self.host.clone()
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }

    /// Safe filename stem for persisting this origin's PEM bundle.
    pub fn file_stem(&self) -> String {
        let raw = if self.port == 443 {
            self.host.clone()
        } else {
            format!("{}_{}", self.host, self.port)
        };
        let sanitized: String = raw
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect();
        let trimmed = sanitized.trim_matches(['.', '_']);
        if trimmed.is_empty() {
            "server".to_owned()
        } else {
            trimmed.to_owned()
        }
    }
}

/// Extract an `https://...` URL from Git's error output (e.g. `unable to access 'https://...':`).
pub fn extract_https_url(text: &str) -> Option<String> {
    for line in text.lines() {
        let Some(start) = line.find("https://") else {
            continue;
        };
        let rest = &line[start..];
        let end = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '\'' | '"' | ')' | ']' | '>'))
            .unwrap_or(rest.len());
        let candidate = rest[..end].trim_end_matches([':', ',', ';']);
        if HttpsOrigin::parse(candidate).is_some() {
            return Some(candidate.to_owned());
        }
    }
    None
}

/// Connect to an HTTPS host, capture its presented TLS certificate chain, and close immediately.
///
/// No HTTP request or credentials are sent over this connection.
pub fn fetch_server_certificate(origin: &HttpsOrigin) -> Result<CertificateInfo, String> {
    let addrs: Vec<_> = (origin.host.as_str(), origin.port)
        .to_socket_addrs()
        .map_err(|e| format!("Could not resolve {}: {e}", origin.display_host()))?
        .collect();
    if addrs.is_empty() {
        return Err(format!("Could not resolve {}.", origin.display_host()));
    }
    let mut last_err = None;
    let mut stream = None;
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
            Ok(s) => {
                stream = Some(s);
                break;
            }
            Err(e) => last_err = Some(e),
        }
    }
    let mut stream = stream.ok_or_else(|| {
        format!(
            "Could not connect to {}: {}",
            origin.display_host(),
            last_err
                .map(|e| e.to_string())
                .unwrap_or_else(|| "connection failed".to_owned())
        )
    })?;
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));

    let captured = Arc::new(Mutex::new(Vec::<Vec<u8>>::new()));
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let schemes = provider
        .signature_verification_algorithms
        .supported_schemes();
    let verifier = Arc::new(CaptureVerifier {
        captured: Arc::clone(&captured),
        schemes,
    });
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("TLS configuration failed: {e}"))?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();

    let server_name = ServerName::try_from(origin.host.clone())
        .map_err(|_| format!("Invalid server hostname: {}", origin.host))?;
    let mut conn = rustls::ClientConnection::new(Arc::new(config), server_name)
        .map_err(|e| format!("TLS initialization failed: {e}"))?;

    let io_result = conn.complete_io(&mut stream);
    let _ = stream.shutdown(std::net::Shutdown::Both);

    let chain = captured
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    if chain.is_empty() {
        return match io_result {
            Err(e) => Err(format!(
                "TLS handshake with {} failed: {e}",
                origin.display_host()
            )),
            Ok(_) => Err(format!(
                "{} did not present an SSL certificate.",
                origin.display_host()
            )),
        };
    }
    x509::inspect_der_chain(&chain)
}

/// Read and inspect a PEM/CRT certificate file from disk.
pub fn load_pem_file(path: &Path) -> Result<CertificateInfo, String> {
    let content =
        fs::read_to_string(path).map_err(|e| format!("Could not read certificate file: {e}"))?;
    let chain = x509::decode_pem_chain(&content)?;
    x509::inspect_der_chain(&chain)
}

/// Directory where SannyGit stores user-trusted PEM certificate bundles.
pub fn trusted_certs_dir() -> Result<PathBuf, String> {
    let base = crate::persistence::config_dir()
        .ok_or_else(|| "Could not determine application configuration directory.".to_owned())?;
    Ok(base.join(TRUSTED_CERTS_DIR))
}

/// Save a PEM certificate chain for `origin` into SannyGit's trusted-certs directory.
pub fn save_trusted_certificate(origin: &HttpsOrigin, pem_chain: &str) -> Result<PathBuf, String> {
    let dir = trusted_certs_dir()?;
    save_trusted_certificate_in(&dir, origin, pem_chain)
}

pub(crate) fn save_trusted_certificate_in(
    dir: &Path,
    origin: &HttpsOrigin,
    pem_chain: &str,
) -> Result<PathBuf, String> {
    // Validate PEM before writing to disk.
    let _ = x509::decode_pem_chain(pem_chain)?;
    fs::create_dir_all(dir)
        .map_err(|e| format!("Could not create trusted certificates directory: {e}"))?;
    let target = dir.join(format!("{}.pem", origin.file_stem()));
    let temp = dir.join(format!(
        ".{}.{}.tmp",
        origin.file_stem(),
        std::process::id()
    ));
    let mut file =
        fs::File::create(&temp).map_err(|e| format!("Could not create certificate file: {e}"))?;
    file.write_all(pem_chain.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|e| {
            let _ = fs::remove_file(&temp);
            format!("Could not write certificate file: {e}")
        })?;
    drop(file);
    #[cfg(target_os = "windows")]
    if target.exists() {
        let _ = fs::remove_file(&target);
    }
    fs::rename(&temp, &target).map_err(|e| {
        let _ = fs::remove_file(&temp);
        format!("Could not save certificate file: {e}")
    })?;
    Ok(target)
}

/// Format a certificate path for Git config (forward slashes avoid backslash escaping in `.git/config`).
pub fn git_config_path(path: &Path) -> String {
    #[cfg(target_os = "windows")]
    {
        path.to_string_lossy().replace('\\', "/")
    }
    #[cfg(not(target_os = "windows"))]
    {
        path.to_string_lossy().into_owned()
    }
}

#[derive(Debug)]
struct CaptureVerifier {
    captured: Arc<Mutex<Vec<Vec<u8>>>>,
    schemes: Vec<SignatureScheme>,
}

impl ServerCertVerifier for CaptureVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, RustlsError> {
        let mut guard = self
            .captured
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.clear();
        guard.push(end_entity.as_ref().to_vec());
        for cert in intermediates {
            guard.push(cert.as_ref().to_vec());
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.schemes.clone()
    }
}

#[cfg(test)]
mod tests;
