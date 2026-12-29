//! The server's own certificate authority and the certificate it serves.
//!
//! On first start the server makes a certificate authority (`ca.key`, `ca.crt`)
//! and its own key (`server.key`). They never change. On every start, and when
//! the machine's addresses change (`pairing/addresses.rs`), a fresh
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
    Issuer, KeyPair, KeyUsagePurpose, PublicKeyData, SerialNumber, date_time_ymd,
};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use sha2::{Digest, Sha256};

use crate::calendar::{civil_from_days, days_since_epoch_now};
use crate::files::write_private_atomic;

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
    /// The SHA-256 of the authority's certificate (DER) as upper-case hex pairs
    /// separated by colons, the way browsers and operating systems show it.
    pub ca_certificate_fingerprint: String,
    /// The SHA-256 of the server key's public key (its SubjectPublicKeyInfo), as
    /// lowercase hex. It stays the same across restarts.
    pub server_key_fingerprint: String,
    /// Signs the certificate the HTTPS listener serves.
    pub signer: CertificateSigner,
}

/// Signs certificates for the server's key with the certificate authority.
/// The key stays the same, so a device that pins it takes every one of them.
pub struct CertificateSigner {
    server_key: KeyPair,
    ca_key: KeyPair,
}

impl CertificateSigner {
    /// The configuration for the HTTPS listener, with a fresh certificate that
    /// names the machine, these addresses and the household's address.
    pub fn server_config(
        &self,
        host: &str,
        addresses: &[IpAddr],
        household: Option<&str>,
    ) -> Result<Arc<rustls::ServerConfig>, TlsError> {
        let ca_parameters = ca_params();
        let issuer = Issuer::from_params(&ca_parameters, &self.ca_key);
        let mut leaf_parameters = server_params(host, addresses, household)?;
        leaf_parameters.serial_number = Some(random_serial_number()?);
        let certificate = leaf_parameters.signed_by(&self.server_key, &issuer)?;
        let private_key =
            PrivateKeyDer::from(PrivatePkcs8KeyDer::from(self.server_key.serialize_der()));
        let mut server_config = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .map_err(|e| TlsError::Certificate(e.to_string()))?
        .with_no_client_auth()
        .with_single_cert(vec![certificate.der().clone()], private_key)
        .map_err(|e| TlsError::Certificate(e.to_string()))?;
        server_config.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(Arc::new(server_config))
    }
}

/// Load the certificate authority and the server's key from the data folder,
/// making them on first start.
pub fn load_or_create(data_dir: &Path) -> Result<TlsIdentity, TlsError> {
    let server_key_path = data_dir.join("server.key");
    if !server_key_path.exists()
        && (data_dir.join("ca.key").exists() || data_dir.join("ca.crt").exists())
    {
        return Err(TlsError::Certificate(format!(
            "{} is missing, but the certificate authority exists. Restore it from a backup. \
             To start over knowingly, remove ca.key and ca.crt too (every device must then \
             pair again and every browser trust the new certificate)",
            server_key_path.display()
        )));
    }
    let server_key = load_or_create_key(&server_key_path)?;
    let (ca_key, ca_certificate_pem) = load_or_create_authority(data_dir)?;
    let ca_certificate_fingerprint = certificate_fingerprint(&ca_certificate_pem)?;
    tracing::info!("certificate authority fingerprint (SHA-256): {ca_certificate_fingerprint}");

    let server_key_fingerprint = fingerprint(&server_key.subject_public_key_info());
    Ok(TlsIdentity {
        ca_certificate_pem,
        ca_certificate_fingerprint,
        server_key_fingerprint,
        signer: CertificateSigner { server_key, ca_key },
    })
}

/// The SHA-256 of a DER encoded public key, as lowercase hex.
pub fn fingerprint(public_key_der: &[u8]) -> String {
    Sha256::digest(public_key_der)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The certificate authority's key and certificate. Both are made on first start.
/// When only one of the two files exists, or the certificate is not for the key,
/// this fails: a new key would silently make every trusted device distrust us.
fn load_or_create_authority(data_dir: &Path) -> Result<(KeyPair, String), TlsError> {
    let key_path = data_dir.join("ca.key");
    let certificate_path = data_dir.join("ca.crt");
    let restore = "Restore the data folder from a backup, or make the certificate authority \
                   again by removing both ca.key and ca.crt (every device must then trust the \
                   new certificate again)";
    match (key_path.exists(), certificate_path.exists()) {
        (false, false) => {
            let key = KeyPair::generate()?;
            let pem = ca_params().self_signed(&key)?.pem();
            write_private_atomic(&key_path, key.serialize_pem().as_bytes())?;
            write_private_atomic(&certificate_path, pem.as_bytes())?;
            Ok((key, pem))
        }
        (true, true) => {
            let key = KeyPair::from_pem(&fs::read_to_string(&key_path)?)?;
            let pem = fs::read_to_string(&certificate_path)?;
            let der = certificate_der(&pem)?;
            let public_key = key.subject_public_key_info();
            if !der.windows(public_key.len()).any(|w| w == public_key) {
                return Err(TlsError::Certificate(format!(
                    "{} does not belong to {}. {restore}.",
                    certificate_path.display(),
                    key_path.display()
                )));
            }
            Ok((key, pem))
        }
        (true, false) => Err(TlsError::Certificate(format!(
            "{} exists but {} is missing. {restore}.",
            key_path.display(),
            certificate_path.display()
        ))),
        (false, true) => Err(TlsError::Certificate(format!(
            "{} exists but {} is missing. {restore}.",
            certificate_path.display(),
            key_path.display()
        ))),
    }
}

/// The DER bytes of the first certificate in a PEM text.
fn certificate_der(pem: &str) -> Result<Vec<u8>, TlsError> {
    use rustls::pki_types::pem::PemObject;
    rustls::pki_types::CertificateDer::from_pem_slice(pem.as_bytes())
        .map(|der| der.as_ref().to_vec())
        .map_err(|e| TlsError::Certificate(format!("ca.crt is not a certificate: {e}")))
}

/// The SHA-256 of a certificate in PEM, as upper-case hex pairs with colons.
pub fn certificate_fingerprint(pem: &str) -> Result<String, TlsError> {
    let der = certificate_der(pem)?;
    Ok(Sha256::digest(der)
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(":"))
}

/// A fresh random serial number: 16 random bytes, positive and not zero.
fn random_serial_number() -> Result<SerialNumber, TlsError> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes)
        .map_err(|e| TlsError::Certificate(format!("no random numbers: {e}")))?;
    bytes[0] = (bytes[0] & 0x7f) | 0x40;
    Ok(SerialNumber::from_slice(&bytes))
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
/// A household address that is a number gets an IP name, any other a DNS name.
fn server_params(
    host: &str,
    addresses: &[IpAddr],
    household: Option<&str>,
) -> Result<CertificateParams, TlsError> {
    let mut names = vec!["localhost".to_string()];
    if is_plain_host_name(host) {
        names.push(host.to_string());
        names.push(format!("{host}.local"));
    }
    names.push("127.0.0.1".to_string());
    names.push("::1".to_string());
    names.extend(addresses.iter().map(IpAddr::to_string));
    names.extend(household.map(str::to_owned));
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
