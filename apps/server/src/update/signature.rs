//! Checking a downloaded release against its minisign signature.

use heem_core::ports::PortError;
use minisign_verify::{PublicKey, Signature};

/// Check that `signature_text` (the content of the `.minisig` file) is a
/// signature of `archive_bytes` by the key `public_key` (the base64 key line of
/// a minisign public key file). The signed trusted comment must name
/// `file_name`, so a signature made for another release or machine is refused.
pub fn verify_archive(
    public_key: &str,
    archive_bytes: &[u8],
    signature_text: &str,
    file_name: &str,
) -> Result<(), PortError> {
    let key = PublicKey::from_base64(public_key.trim())
        .map_err(|e| PortError::other(format!("the update public key is not valid: {e}")))?;
    let signature = Signature::decode(signature_text)
        .map_err(|e| PortError::other(format!("the release signature is not valid: {e}")))?;
    key.verify(archive_bytes, &signature, false)
        .map_err(|e| PortError::other(format!("the release signature does not match: {e}")))?;
    let wanted = format!("file:{file_name}");
    if !signature
        .trusted_comment()
        .split('\t')
        .any(|part| part == wanted)
    {
        return Err(PortError::other(
            "the release signature is for another file",
        ));
    }
    Ok(())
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
        let signature = sign(
            Some(&keys.pk),
            &keys.sk,
            Cursor::new(&bytes),
            Some("timestamp:1\tfile:heem.tar.gz"),
            None,
        )
        .unwrap()
        .into_string();

        assert!(verify_archive(&public_key, &bytes, &signature, "heem.tar.gz").is_ok());
        assert!(
            verify_archive(&public_key, b"another release", &signature, "heem.tar.gz").is_err()
        );
        let other = KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap();
        assert!(verify_archive(&other.pk.to_base64(), &bytes, &signature, "heem.tar.gz").is_err());
    }

    #[test]
    fn signature_for_another_file_is_refused() {
        let keys = KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap();
        let bytes = b"the release".to_vec();
        let signature = sign(
            Some(&keys.pk),
            &keys.sk,
            Cursor::new(&bytes),
            Some("timestamp:1\tfile:heem-other.tar.gz"),
            None,
        )
        .unwrap()
        .into_string();

        assert!(verify_archive(&keys.pk.to_base64(), &bytes, &signature, "heem.tar.gz").is_err());
    }
}
