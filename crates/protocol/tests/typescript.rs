//! Checks that the committed TypeScript types match the Rust types.

use std::path::PathBuf;

#[test]
fn generated_types_are_current() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/bridge/src/types/protocol.ts");
    let expected = heem_protocol::typescript::protocol_ts();

    if std::env::var("HEEM_UPDATE_TYPES").as_deref() == Ok("1") {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, expected).unwrap();
        return;
    }

    let actual = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        actual == expected,
        "packages/bridge/src/types/protocol.ts is out of date. Regenerate it with:\n  \
         HEEM_UPDATE_TYPES=1 cargo nextest run -p heem-protocol generated_types_are_current"
    );
}
