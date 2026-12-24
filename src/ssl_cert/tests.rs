use super::*;
use crate::test_support::{TempRepo, SYSTEM_GIT};

/// Build a minimal valid DER-encoded X.509 v3 certificate for testing metadata parsing.
fn sample_der_cert(cn: &str, org: &str, issuer_cn: &str) -> Vec<u8> {
    fn tlv(tag: u8, body: &[u8]) -> Vec<u8> {
        let mut out = vec![tag];
        if body.len() < 128 {
            out.push(body.len() as u8);
        } else if body.len() < 256 {
            out.push(0x81);
            out.push(body.len() as u8);
        } else {
            out.push(0x82);
            out.push((body.len() >> 8) as u8);
            out.push((body.len() & 0xFF) as u8);
        }
        out.extend_from_slice(body);
        out
    }

    fn rdn(oid: &[u8], value: &str) -> Vec<u8> {
        let mut seq = Vec::new();
        seq.extend_from_slice(&tlv(0x06, oid));
        seq.extend_from_slice(&tlv(0x0C, value.as_bytes()));
        tlv(0x31, &tlv(0x30, &seq))
    }

    fn name(cn: &str, org: Option<&str>) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend_from_slice(&rdn(&[0x55, 0x04, 0x03], cn));
        if let Some(o) = org {
            body.extend_from_slice(&rdn(&[0x55, 0x04, 0x0A], o));
        }
        tlv(0x30, &body)
    }

    let mut tbs = Vec::new();
    // [0] EXPLICIT version = v3 (2)
    tbs.extend_from_slice(&tlv(0xA0, &tlv(0x02, &[2])));
    // serialNumber
    tbs.extend_from_slice(&tlv(0x02, &[1]));
    // signature AlgorithmIdentifier (empty SEQUENCE)
    tbs.extend_from_slice(&tlv(0x30, &[]));
    // issuer
    tbs.extend_from_slice(&name(issuer_cn, Some(org)));
    // validity (UTCTime + GeneralizedTime)
    let mut validity = Vec::new();
    validity.extend_from_slice(&tlv(0x17, b"250101000000Z"));
    validity.extend_from_slice(&tlv(0x18, b"20271231235959Z"));
    tbs.extend_from_slice(&tlv(0x30, &validity));
    // subject
    tbs.extend_from_slice(&name(cn, Some(org)));

    let mut cert = Vec::new();
    cert.extend_from_slice(&tlv(0x30, &tbs));
    cert.extend_from_slice(&tlv(0x30, &[]));
    cert.extend_from_slice(&tlv(0x03, &[0]));
    tlv(0x30, &cert)
}

#[test]
fn parses_https_origins_and_extracts_urls_from_git_stderr() {
    let default_port =
        HttpsOrigin::parse("https://br-gitlab.nft.local/apps/naftasimulator.git/").unwrap();
    assert_eq!(default_port.host, "br-gitlab.nft.local");
    assert_eq!(default_port.port, 443);
    assert_eq!(default_port.git_origin, "https://br-gitlab.nft.local/");
    assert_eq!(default_port.display_host(), "br-gitlab.nft.local");
    assert_eq!(default_port.file_stem(), "br-gitlab.nft.local");

    let custom_port = HttpsOrigin::parse("https://Git.Internal:8443/team/repo.git").unwrap();
    assert_eq!(custom_port.port, 8443);
    assert_eq!(custom_port.git_origin, "https://git.internal:8443/");
    assert_eq!(custom_port.display_host(), "git.internal:8443");
    assert_eq!(custom_port.file_stem(), "git.internal_8443");

    assert!(HttpsOrigin::parse("http://insecure.local/repo.git").is_none());
    assert!(HttpsOrigin::parse("ssh://git@example.com/repo.git").is_none());

    let stderr = "fatal: unable to access 'https://br-gitlab.nft.local/apps/naftasimulator.git/': SSL certificate problem: self-signed certificate";
    assert_eq!(
        extract_https_url(stderr).as_deref(),
        Some("https://br-gitlab.nft.local/apps/naftasimulator.git/")
    );
}

#[test]
fn inspects_der_chain_and_roundtrips_pem_on_disk() {
    let der = sample_der_cert("br-gitlab.nft.local", "NFT", "br-gitlab.nft.local");
    let info = x509::inspect_der_chain(std::slice::from_ref(&der)).unwrap();
    assert_eq!(info.subject, "CN=br-gitlab.nft.local, O=NFT");
    assert_eq!(info.issuer, "CN=br-gitlab.nft.local, O=NFT");
    assert!(info.self_signed);
    assert_eq!(info.not_before, "2025-01-01");
    assert_eq!(info.not_after, "2027-12-31");
    assert_eq!(info.chain_len, 1);
    assert_eq!(info.sha256_fingerprint.split(':').count(), 32);

    let dir = TempRepo::new();
    let origin = HttpsOrigin::parse("https://br-gitlab.nft.local/repo.git").unwrap();
    let saved = save_trusted_certificate_in(&dir.0, &origin, &info.pem_chain).unwrap();
    assert!(saved.ends_with("br-gitlab.nft.local.pem"));
    let reloaded = load_pem_file(&saved).unwrap();
    assert_eq!(reloaded, info);
}

#[test]
fn trust_ssl_certificate_sets_origin_cainfo_and_clears_ssl_verify() {
    let repo = TempRepo::new();
    let origin = HttpsOrigin::parse("https://br-gitlab.nft.local/apps/repo.git").unwrap();
    let der = sample_der_cert("br-gitlab.nft.local", "NFT", "Corp Root CA");
    let info = x509::inspect_der_chain(&[der]).unwrap();
    assert!(!info.self_signed);
    let saved = save_trusted_certificate_in(&repo.0, &origin, &info.pem_chain).unwrap();

    let verify_key = format!("http.{}.sslVerify", origin.git_origin);
    crate::git::run(
        &SYSTEM_GIT,
        &repo.0,
        &["config", "--local", &verify_key, "false"],
    )
    .unwrap();
    assert_eq!(
        crate::git::run(
            &SYSTEM_GIT,
            &repo.0,
            &["config", "--local", "--get", &verify_key],
        )
        .unwrap(),
        b"false\n"
    );

    crate::repository::trust_ssl_certificate(&SYSTEM_GIT, &repo.0, &origin.git_origin, &saved)
        .unwrap();
    let ca_key = format!("http.{}.sslCAInfo", origin.git_origin);
    assert_eq!(
        String::from_utf8(
            crate::git::run(
                &SYSTEM_GIT,
                &repo.0,
                &["config", "--local", "--get", &ca_key],
            )
            .unwrap()
        )
        .unwrap()
        .trim(),
        git_config_path(&saved)
    );
    assert!(crate::git::run(
        &SYSTEM_GIT,
        &repo.0,
        &["config", "--local", "--get", &verify_key],
    )
    .is_err());
}
