//! Checking a downloaded release against its minisign signature.

use heem_core::ports::PortError;
use minisign_verify::{PublicKey, Signature};

/// Check that `signature_text` (the content of the `.minisig` file) is a
/// signature of `archive_bytes` by the key `public_key` (the base64 key line of
/// a minisign public key file).
pub fn verify_archive(
    public_key: &str,
    archive_bytes: &[u8],
    signature_text: &str,
) -> Result<(), PortError> {
    let key = PublicKey::from_base64(public_key.trim())
        .map_err(|e| PortError::other(format!("the update public key is not valid: {e}")))?;
    let signature = Signature::decode(signature_text)
        .map_err(|e| PortError::other(format!("the release signature is not valid: {e}")))?;
    key.verify(archive_bytes, &signature, false)
        .map_err(|e| PortError::other(format!("the release signature does not match: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use minisign::{KeyPair, sign};
    use std::io::Cursor;

    #[test]
    fn bad_signature_is_refused() {
        let keys = KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap();
        let public_key = keys.pk.to_base64();
        let bytes = b"the release".to_vec();
        let signature = sign(Some(&keys.pk), &keys.sk, Cursor::new(&bytes), None, None)
            .unwrap()
            .into_string();

        assert!(verify_archive(&public_key, &bytes, &signature).is_ok());
        assert!(verify_archive(&public_key, b"another release", &signature).is_err());
        let other = KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap();
        assert!(verify_archive(&other.pk.to_base64(), &bytes, &signature).is_err());
    }
}
