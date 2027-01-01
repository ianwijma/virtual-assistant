//! Random ids, credentials and codes, and the hash a credential is stored as.

use heem_protocol::ids::Credential;
use sha2::{Digest, Sha256};

fn random_bytes<const LENGTH: usize>() -> [u8; LENGTH] {
    let mut bytes = [0u8; LENGTH];
    getrandom::fill(&mut bytes).expect("the system has a source of random numbers");
    bytes
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A new opaque id for a person or a device: 16 random bytes as hex.
pub fn new_id() -> String {
    hex(&random_bytes::<16>())
}

/// A new credential: 32 random bytes as hex.
pub fn new_credential() -> Credential {
    Credential(hex(&random_bytes::<32>()))
}

/// The SHA-256 of a credential, as lowercase hex. This is all the server stores.
pub fn hash_credential(credential: &Credential) -> String {
    hex(&Sha256::digest(credential.0.as_bytes()))
}

/// A random number below `limit`, which is more than zero. For a choice among a few: it is
/// no secret.
pub fn random_below(limit: usize) -> usize {
    u32::from_le_bytes(random_bytes::<4>()) as usize % limit
}

/// The SHA-256 of the key that a browser keeps to stay the same device, as lowercase hex.
pub fn hash_browser_key(browser_key: &str) -> String {
    hex(&Sha256::digest(browser_key.as_bytes()))
}

/// Six random digits, for a sign-in code or an invite code.
pub fn six_digits() -> String {
    // Values at or above this limit are skipped, so every code is equally likely.
    const LIMIT: u32 = 4_294_000_000;
    loop {
        let number = u32::from_le_bytes(random_bytes::<4>());
        if number < LIMIT {
            return format!("{:06}", number % 1_000_000);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_have_the_expected_shape() {
        assert_eq!(new_id().len(), 32);
        let credential = new_credential();
        assert_eq!(credential.0.len(), 64);
        assert_eq!(hash_credential(&credential).len(), 64);
        assert_ne!(new_credential(), credential);
        let code = six_digits();
        assert!(code.len() == 6 && code.chars().all(|c| c.is_ascii_digit()));
    }
}
