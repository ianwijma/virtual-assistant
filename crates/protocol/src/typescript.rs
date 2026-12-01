//! The TypeScript types, generated from the Rust types.
//!
//! The text goes to `packages/bridge/src/types/protocol.ts`. The test
//! `generated_types_are_current` checks that the file is up to date.

use ts_rs::TS;

use crate::{Envelope, MessageId};
use crate::{audio, figure, health, ids, reference, session, signin, sync, voice};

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
        // Envelope and ids.
        declaration::<MessageId>(),
        declaration::<Envelope>(),
        declaration::<ids::PersonId>(),
        declaration::<ids::DeviceId>(),
        declaration::<ids::AssistantId>(),
        declaration::<ids::ListId>(),
        declaration::<ids::ChangeId>(),
        declaration::<ids::Credential>(),
        declaration::<ids::LogId>(),
        declaration::<ids::Seq>(),
        declaration::<ids::Version>(),
        declaration::<ids::Timestamp>(),
        // Session.
        declaration::<session::ProtocolVersion>(),
        declaration::<session::CharacterView>(),
        declaration::<session::Capabilities>(),
        declaration::<session::Hello>(),
        declaration::<session::Welcome>(),
        declaration::<session::Side>(),
        declaration::<session::UpdateNeeded>(),
        declaration::<session::CapabilitiesChanged>(),
        // Sign-in.
        declaration::<signin::DeviceKind>(),
        declaration::<signin::SignInEmail>(),
        declaration::<signin::CodeSent>(),
        declaration::<signin::SignInCode>(),
        declaration::<signin::SignInInvite>(),
        declaration::<signin::Register>(),
        declaration::<signin::WaitingForApproval>(),
        declaration::<signin::Granted>(),
        declaration::<signin::RefusedReason>(),
        declaration::<signin::Refused>(),
        // Sync.
        declaration::<sync::Change>(),
        declaration::<sync::Push>(),
        declaration::<sync::Accepted>(),
        declaration::<sync::RefusedChange>(),
        declaration::<sync::PushResult>(),
        declaration::<sync::LogPosition>(),
        declaration::<sync::Follow>(),
        declaration::<sync::LogEvent>(),
        declaration::<sync::Events>(),
        declaration::<sync::ReadTo>(),
        // Voice.
        declaration::<voice::Typed>(),
        declaration::<voice::Speaker>(),
        declaration::<voice::VoiceText>(),
        declaration::<voice::DeviceState>(),
        declaration::<voice::VoiceState>(),
        declaration::<voice::Closed>(),
        // Health.
        declaration::<health::Ping>(),
        declaration::<health::Pong>(),
        // Audio.
        declaration::<audio::AudioFrame>(),
        // Figure.
        declaration::<figure::BonePose>(),
        declaration::<figure::ExpressionWeight>(),
        declaration::<figure::Pose>(),
        // Reference conversation.
        declaration::<reference::Step>(),
        // Add new types here.
    ];
    format!("{HEADER}\n{}\n", declarations.join("\n\n"))
}
