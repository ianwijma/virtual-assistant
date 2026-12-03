//! The vault keeps secrets across a reopen.

use heem_server::vault::Vault;

#[test]
fn secret_survives_reopen() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("vault.json");

    let vault = Vault::open(&path).unwrap();
    assert_eq!(vault.get("api_key"), None);
    vault.set("api_key", "s3cret").unwrap();
    vault.set("other", "x").unwrap();
    assert!(vault.remove("other").unwrap());
    assert!(!vault.remove("other").unwrap());

    let reopened = Vault::open(&path).unwrap();
    assert_eq!(reopened.get("api_key").as_deref(), Some("s3cret"));
    assert_eq!(reopened.get("other"), None);

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"format\": 1"));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
