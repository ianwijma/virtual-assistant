//! The character's tags: reading them out of a reply, what is offered, and when they fire.
//!
//! Pure logic with no input or output, so it also builds for the browser.

mod catalogue;
mod moment;
mod stripper;
mod voice_expression;

pub use catalogue::{
    COMMON_TAGS, FigureTag, FigureTagKind, MAX_CHARACTER_TAGS_PER_CLAUSE, ManifestTagsError,
    OfferedTag, SYSTEM_TAGS, SystemTag, TagLogContext, TagOffer, TagRefusal,
    figure_tags_from_manifest,
};
pub use moment::fire_at_sample;
pub use stripper::{
    PlacedTag, ReplyTag, StrippedPiece, TagStripper, strip_tags, without_tag_brackets,
};
pub use voice_expression::VoiceExpression;
