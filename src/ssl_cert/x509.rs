//! Minimal X.509 DER metadata extraction, SHA-256 fingerprinting, and PEM encoding/decoding.
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use ring::digest;

const PEM_BEGIN: &str = "-----BEGIN CERTIFICATE-----";
const PEM_END: &str = "-----END CERTIFICATE-----";

/// Human-readable summary of a leaf X.509 certificate and its chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CertificateInfo {
    pub subject: String,
    pub issuer: String,
    pub not_before: String,
    pub not_after: String,
    pub sha256_fingerprint: String,
    pub self_signed: bool,
    pub chain_len: usize,
    pub pem_chain: String,
}

/// Build `CertificateInfo` from a non-empty DER certificate chain (leaf first).
pub fn inspect_der_chain(chain: &[Vec<u8>]) -> Result<CertificateInfo, String> {
    let leaf = chain
        .first()
        .ok_or_else(|| "Server did not present any SSL certificate.".to_owned())?;
    let sha256_fingerprint = sha256_colon_hex(leaf);
    let parsed = parse_leaf_fields(leaf);
    let (subject, issuer, not_before, not_after) = match parsed {
        Some(fields) => (
            fields.subject,
            fields.issuer,
            fields.not_before,
            fields.not_after,
        ),
        None => (String::new(), String::new(), String::new(), String::new()),
    };
    let self_signed = !subject.is_empty() && subject == issuer;
    let pem_chain = encode_pem_chain(chain);
    Ok(CertificateInfo {
        subject,
        issuer,
        not_before,
        not_after,
        sha256_fingerprint,
        self_signed,
        chain_len: chain.len(),
        pem_chain,
    })
}

/// Decode one or more PEM-encoded certificates from text (e.g. an imported `.pem` / `.crt` file).
pub fn decode_pem_chain(pem: &str) -> Result<Vec<Vec<u8>>, String> {
    let mut certs = Vec::new();
    let mut in_block = false;
    let mut b64 = String::new();
    for line in pem.lines() {
        let trimmed = line.trim();
        if trimmed == PEM_BEGIN {
            in_block = true;
            b64.clear();
        } else if trimmed == PEM_END && in_block {
            in_block = false;
            let der = BASE64
                .decode(b64.as_bytes())
                .map_err(|e| format!("Invalid PEM certificate data: {e}"))?;
            if der.is_empty() {
                return Err("PEM certificate block is empty.".into());
            }
            certs.push(der);
        } else if in_block {
            b64.push_str(trimmed);
        }
    }
    if certs.is_empty() {
        return Err("No PEM certificate blocks found in the selected file.".into());
    }
    Ok(certs)
}

/// Encode a slice of DER certificates as concatenated PEM blocks.
pub fn encode_pem_chain(chain: &[Vec<u8>]) -> String {
    let mut out = String::new();
    for der in chain {
        out.push_str(PEM_BEGIN);
        out.push('\n');
        let encoded = BASE64.encode(der);
        for chunk in encoded.as_bytes().chunks(64) {
            if let Ok(line) = std::str::from_utf8(chunk) {
                out.push_str(line);
                out.push('\n');
            }
        }
        out.push_str(PEM_END);
        out.push('\n');
    }
    out
}

pub fn sha256_colon_hex(der: &[u8]) -> String {
    let hash = digest::digest(&digest::SHA256, der);
    hash.as_ref()
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

struct LeafFields {
    subject: String,
    issuer: String,
    not_before: String,
    not_after: String,
}

fn parse_leaf_fields(der: &[u8]) -> Option<LeafFields> {
    let (tag, cert_body, _) = read_tlv(der)?;
    if tag != 0x30 {
        return None;
    }
    let (tbs_tag, mut tbs, _) = read_tlv(cert_body)?;
    if tbs_tag != 0x30 {
        return None;
    }
    // Optional explicit [0] version tag.
    if tbs.first().copied() == Some(0xA0) {
        let (_, _, rest) = read_tlv(tbs)?;
        tbs = rest;
    }
    // serialNumber (INTEGER)
    let (_, _, rest) = read_tlv(tbs)?;
    // signature (AlgorithmIdentifier)
    let (_, _, rest) = read_tlv(rest)?;
    // issuer (Name)
    let (issuer_tag, issuer_body, rest) = read_tlv(rest)?;
    if issuer_tag != 0x30 {
        return None;
    }
    // validity (Validity)
    let (validity_tag, validity_body, rest) = read_tlv(rest)?;
    if validity_tag != 0x30 {
        return None;
    }
    // subject (Name)
    let (subject_tag, subject_body, _) = read_tlv(rest)?;
    if subject_tag != 0x30 {
        return None;
    }
    let (nb_tag, nb_body, val_rest) = read_tlv(validity_body)?;
    let (na_tag, na_body, _) = read_tlv(val_rest)?;
    Some(LeafFields {
        subject: format_name(subject_body),
        issuer: format_name(issuer_body),
        not_before: format_time(nb_tag, nb_body).unwrap_or_default(),
        not_after: format_time(na_tag, na_body).unwrap_or_default(),
    })
}

fn format_name(mut body: &[u8]) -> String {
    let mut cn = None;
    let mut org = None;
    let mut ou = None;
    let mut country = None;
    while !body.is_empty() {
        let Some((set_tag, mut set_body, rest)) = read_tlv(body) else {
            break;
        };
        body = rest;
        if set_tag != 0x31 {
            continue;
        }
        while !set_body.is_empty() {
            let Some((seq_tag, seq_body, set_rest)) = read_tlv(set_body) else {
                break;
            };
            set_body = set_rest;
            if seq_tag != 0x30 {
                continue;
            }
            let Some((oid_tag, oid, val_slice)) = read_tlv(seq_body) else {
                continue;
            };
            if oid_tag != 0x06 {
                continue;
            }
            let Some((val_tag, val_bytes, _)) = read_tlv(val_slice) else {
                continue;
            };
            let Some(value) = decode_asn1_string(val_tag, val_bytes) else {
                continue;
            };
            match oid {
                [0x55, 0x04, 0x03] => cn = Some(value),
                [0x55, 0x04, 0x0A] => org = Some(value),
                [0x55, 0x04, 0x0B] => ou = Some(value),
                [0x55, 0x04, 0x06] => country = Some(value),
                _ => {}
            }
        }
    }
    let mut parts = Vec::new();
    if let Some(v) = cn {
        parts.push(format!("CN={v}"));
    }
    if let Some(v) = org {
        parts.push(format!("O={v}"));
    }
    if let Some(v) = ou {
        parts.push(format!("OU={v}"));
    }
    if let Some(v) = country {
        parts.push(format!("C={v}"));
    }
    parts.join(", ")
}

fn decode_asn1_string(tag: u8, bytes: &[u8]) -> Option<String> {
    match tag {
        // UTF8String, PrintableString, TeletexString, IA5String
        0x0C | 0x13 | 0x14 | 0x16 => std::str::from_utf8(bytes).ok().map(str::to_owned),
        // BMPString (UTF-16BE)
        0x1E if bytes.len().is_multiple_of(2) => {
            let units: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_be_bytes(*pair))
                .collect();
            String::from_utf16(&units).ok()
        }
        _ => None,
    }
}

fn format_time(tag: u8, bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    match tag {
        // UTCTime: YYMMDDHHMMSSZ
        0x17 if text.len() >= 6 => {
            let yy: u16 = text.get(0..2)?.parse().ok()?;
            let year = if yy >= 50 { 1900 + yy } else { 2000 + yy };
            let month = text.get(2..4)?;
            let day = text.get(4..6)?;
            Some(format!("{year:04}-{month}-{day}"))
        }
        // GeneralizedTime: YYYYMMDDHHMMSSZ
        0x18 if text.len() >= 8 => {
            let year = text.get(0..4)?;
            let month = text.get(4..6)?;
            let day = text.get(6..8)?;
            Some(format!("{year}-{month}-{day}"))
        }
        _ => None,
    }
}

fn read_tlv(input: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let &tag = input.first()?;
    let &first_len = input.get(1)?;
    let (len, header_len) = if first_len & 0x80 == 0 {
        (first_len as usize, 2usize)
    } else {
        let octets = (first_len & 0x7F) as usize;
        if octets == 0 || octets > 4 || input.len() < 2 + octets {
            return None;
        }
        let mut len = 0usize;
        for &b in &input[2..2 + octets] {
            len = (len << 8) | (b as usize);
        }
        (len, 2 + octets)
    };
    let end = header_len.checked_add(len)?;
    if end > input.len() {
        return None;
    }
    Some((tag, &input[header_len..end], &input[end..]))
}
