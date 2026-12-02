//! The server's own certificate authority and the certificate it serves.
//!
//! On first start the server makes a certificate authority (`ca.key`, `ca.crt`)
//! and its own key (`server.key`). They never change. On every start a fresh
//! certificate for the server's key is signed by the authority. Browsers trust
//! the authority once; native apps pin the key's fingerprint instead.

use std::fmt;
use std::fs;
use std::io;
use std::net::IpAddr;
use std::path::Path;
use std::sync::Arc;

use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa,
    Issuer, KeyPair, KeyUsagePurpose, PublicKeyData, date_time_ymd,
};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use sha2::{Digest, Sha256};

use crate::calendar::{civil_from_days, days_since_epoch_now};
use crate::files::write_private_atomic;
use crate::network::{host_name, interface_addresses};

/// How many days the server's certificate is valid. Browsers refuse a
/// privately-trusted certificate that lives much longer than a year.
const SERVER_CERTIFICATE_DAYS: i64 = 365;

/// Why the certificates could not be set up.
#[derive(Debug)]
pub enum TlsError {
    /// A file could not be read or written.
    Io(io::Error),
    /// A key or certificate could not be made or read.
    Certificate(String),
}

impl fmt::Display for TlsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "certificate file: {error}"),
            Self::Certificate(reason) => write!(f, "certificate: {reason}"),
        }
    }
}

impl std::error::Error for TlsError {}

impl From<io::Error> for TlsError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<rcgen::Error> for TlsError {
    fn from(error: rcgen::Error) -> Self {
        Self::Certificate(error.to_string())
    }
}

/// What the server serves HTTPS with.
pub struct TlsIdentity {
    /// The certificate authority's certificate, in PEM, for devices to trust.
    pub ca_certificate_pem: String,
    /// The SHA-256 of the server key's public key (its SubjectPublicKeyInfo), as
    /// lowercase hex. It stays the same across restarts.
    pub server_key_fingerprint: String,
    /// The configuration for the HTTPS listener.
    pub server_config: Arc<rustls::ServerConfig>,
}

/// Load the certificate authority and the server's key from the data folder,
/// making them on first start, and sign a fresh certificate for the server.
pub fn load_or_create(data_dir: &Path) -> Result<TlsIdentity, TlsError> {
    let ca_key = load_or_create_key(&data_dir.join("ca.key"))?;
    let server_key = load_or_create_key(&data_dir.join("server.key"))?;

    let ca_certificate_path = data_dir.join("ca.crt");
    let ca_certificate_pem = match fs::read_to_string(&ca_certificate_path) {
        Ok(pem) => pem,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let pem = ca_params().self_signed(&ca_key)?.pem();
            write_private_atomic(&ca_certificate_path, pem.as_bytes())?;
            pem
        }
        Err(error) => return Err(error.into()),
    };

    let ca_parameters = ca_params();
    let issuer = Issuer::from_params(&ca_parameters, &ca_key);
    let server_certificate =
        server_params(&host_name(), &interface_addresses())?.signed_by(&server_key, &issuer)?;

    let server_key_fingerprint = fingerprint(&server_key.subject_public_key_info());
    let private_key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(server_key.serialize_der()));
    let mut server_config = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|e| TlsError::Certificate(e.to_string()))?
    .with_no_client_auth()
    .with_single_cert(vec![server_certificate.der().clone()], private_key)
    .map_err(|e| TlsError::Certificate(e.to_string()))?;
    server_config.alpn_protocols = vec![b"http/1.1".to_vec()];

    Ok(TlsIdentity {
        ca_certificate_pem,
        server_key_fingerprint,
        server_config: Arc::new(server_config),
    })
}

/// The SHA-256 of a DER encoded public key, as lowercase hex.
pub fn fingerprint(public_key_der: &[u8]) -> String {
    Sha256::digest(public_key_der)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Read a key from a file, or make one and keep it there.
fn load_or_create_key(path: &Path) -> Result<KeyPair, TlsError> {
    match fs::read_to_string(path) {
        Ok(pem) => Ok(KeyPair::from_pem(&pem)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let key = KeyPair::generate()?;
            write_private_atomic(path, key.serialize_pem().as_bytes())?;
            Ok(key)
        }
        Err(error) => Err(error.into()),
    }
}

/// The certificate authority's name and uses. Fixed, so that the authority can
/// sign again on a later start without its certificate being read back.
fn ca_params() -> CertificateParams {
    let mut params = CertificateParams::default();
    let mut name = DistinguishedName::new();
    name.push(DnType::OrganizationName, "Heem");
    name.push(DnType::CommonName, "Heem local certificate authority");
    params.distinguished_name = name;
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    params.not_before = date_time_ymd(2020, 1, 1);
    params.not_after = date_time_ymd(2120, 1, 1);
    params
}

/// The server certificate's parameters: names for the machine and its addresses.
fn server_params(host: &str, addresses: &[IpAddr]) -> Result<CertificateParams, TlsError> {
    let mut names = vec!["localhost".to_string()];
    if is_plain_host_name(host) {
        names.push(host.to_string());
        if !host.ends_with(".local") {
            names.push(format!("{host}.local"));
        }
    }
    names.push("127.0.0.1".to_string());
    names.push("::1".to_string());
    names.extend(addresses.iter().map(IpAddr::to_string));
    let mut seen = std::collections::HashSet::new();
    names.retain(|name| seen.insert(name.clone()));

    let mut params = CertificateParams::new(names)?;
    let mut name = DistinguishedName::new();
    name.push(DnType::OrganizationName, "Heem");
    name.push(DnType::CommonName, "Heem server");
    params.distinguished_name = name;
    params.is_ca = IsCa::NoCa;
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];

    let today = days_since_epoch_now();
    let (year, month, day) = civil_from_days(today - 1);
    params.not_before = date_time_ymd(year, month, day);
    let (year, month, day) = civil_from_days(today + SERVER_CERTIFICATE_DAYS);
    params.not_after = date_time_ymd(year, month, day);
    Ok(params)
}

/// Whether a host name is safe to put in a certificate as a DNS name.
fn is_plain_host_name(host: &str) -> bool {
    !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
}
