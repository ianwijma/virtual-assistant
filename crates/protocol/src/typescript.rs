//! The TypeScript types, generated from the Rust types.
//!
//! The text goes to `packages/bridge/src/types/protocol.ts`. The test
//! `generated_types_are_current` checks that the file is up to date.

use ts_rs::TS;

use crate::{Envelope, MessageId};

const HEADER: &str = "\
// biome-ignore-all format: generated
// biome-ignore-all lint: generated
// Generated from crates/protocol. Do not edit by hand.
// To regenerate, run:
//   HEEM_UPDATE_TYPES=1 cargo nextest run -p heem-protocol generated_types_are_current
";

/// The declaration of one type, ready to export.
fn declaration<T: TS + 'static>() -> String {
    format!("export {}", T::decl(&ts_rs::Config::default()))
}

/// The full text of `protocol.ts`. To export a new type, add one line.
pub fn protocol_ts() -> String {
    let declarations = [
        declaration::<MessageId>(),
        declaration::<Envelope>(),
        // Add new types here.
    ];
    format!("{HEADER}\n{}\n", declarations.join("\n\n"))
}
