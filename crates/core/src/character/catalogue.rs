//! The tags on offer to a model, and the check of a tag against the offer.

use std::fmt;

use serde::Deserialize;

use super::stripper::ReplyTag;
use super::voice_expression::{self, VoiceExpression};

/// The tags of the system. `end` is always offered; `listen` only when the device can
/// listen, `pause` only when it speaks, and `converse` only where a conversation may
/// listen on.
pub const SYSTEM_TAGS: [&str; 4] = ["listen", "end", "pause", "converse"];

/// The common tags of a figure. A figure uses these names when it has the tag.
pub const COMMON_TAGS: [&str; 9] = [
    "smile",
    "laugh",
    "think",
    "surprised",
    "sad",
    "wink",
    "eye-roll",
    "nod",
    "shake",
];

/// The longest `[[pause:ms]]`, in milliseconds. A longer pause is refused.
pub const MAX_PAUSE_MS: u32 = 5000;

/// The most character tags kept in one clause.
pub const MAX_CHARACTER_TAGS_PER_CLAUSE: usize = 2;

/// A figure offers at most this many tags to the model.
const MAX_FIGURE_TAGS: usize = 20;

/// What kind of tag a figure declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FigureTagKind {
    /// Held on the face.
    Expression,
    /// A clip that plays once.
    Gesture,
    /// Both an expression and a gesture.
    Reaction,
    /// Any other kind a figure declares, such as a body part or a beat.
    #[serde(other)]
    Other,
}

/// A tag a figure declares in its manifest, as the model is told it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct FigureTag {
    /// The tag's name.
    pub name: String,
    /// What the tag does, written for the model.
    pub does: String,
    /// When to use the tag, written for the model.
    pub when: String,
    /// The kind of tag.
    pub kind: FigureTagKind,
    /// The optional parts of the figure the tag needs, such as `arms`.
    #[serde(default)]
    pub needs: Vec<String>,
}

/// Why the tags of a manifest could not be read.
#[derive(Debug, PartialEq, Eq)]
pub enum ManifestTagsError {
    /// The manifest is not valid TOML, or a tag lacks a field.
    Parse(String),
    /// A figure tag reuses the name of a tag of the system.
    ReservedName(String),
}

impl fmt::Display for ManifestTagsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(message) => write!(formatter, "the manifest cannot be read: {message}"),
            Self::ReservedName(name) => {
                write!(formatter, "the figure tag `{name}` is a tag of the system")
            }
        }
    }
}

impl std::error::Error for ManifestTagsError {}

/// Only the tags of a manifest.
#[derive(Deserialize)]
struct ManifestTags {
    /// The `[[tag]]` tables.
    #[serde(default, rename = "tag")]
    tags: Vec<FigureTag>,
}

/// Read the `[[tag]]` tables of a `figure.toml`, for a view that cannot show
/// `hidden_parts` (empty when the view shows the whole figure). A tag that needs a hidden
/// part is left out. At most the first 20 that remain are kept.
///
/// # Errors
///
/// When the TOML is invalid or a tag reuses the name of a tag of the system.
pub fn figure_tags_from_manifest(
    manifest_toml: &str,
    hidden_parts: &[&str],
) -> Result<Vec<FigureTag>, ManifestTagsError> {
    let manifest: ManifestTags = toml::from_str(manifest_toml)
        .map_err(|error| ManifestTagsError::Parse(error.to_string()))?;
    if let Some(tag) = manifest
        .tags
        .iter()
        .find(|tag| SYSTEM_TAGS.contains(&tag.name.as_str()))
    {
        return Err(ManifestTagsError::ReservedName(tag.name.clone()));
    }
    let mut tags = manifest.tags;
    tags.retain(|tag| {
        !tag.needs
            .iter()
            .any(|part| hidden_parts.contains(&part.as_str()))
    });
    tags.truncate(MAX_FIGURE_TAGS);
    Ok(tags)
}

/// A tag of the system, checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemTag {
    /// Keep listening for an answer.
    Listen,
    /// End the conversation.
    End,
    /// Listen on after every answer, until the conversation ends.
    Converse,
    /// A silence.
    Pause {
        /// The length of the silence, in milliseconds.
        ms: u32,
    },
}

/// A tag that passed the check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfferedTag {
    /// A tag of the system.
    System(SystemTag),
    /// A tag of the figure. With the name of an expression of the voice, the voice does it
    /// too where it can.
    Character,
    /// An expression of the voice only.
    Voice,
}

/// Why a tag was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagRefusal {
    /// The tag is not offered in this request.
    NotOffered,
    /// The tag is offered, but its value is missing, wrong or not allowed.
    BadValue,
}

/// Who answers, named in the log of a tag that was removed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagLogContext {
    /// The assistant's name or id.
    pub assistant: String,
    /// The id of the assistant's figure, when it has one.
    pub figure: Option<String>,
    /// The model that writes the reply.
    pub model: String,
}

/// The tags offered to the model in one request.
#[derive(Clone, Debug)]
pub struct TagOffer {
    /// The device can listen, so `listen` is offered.
    device_listens: bool,
    /// The device speaks, so `pause` is offered.
    device_speaks: bool,
    /// The conversation may listen on without the wake word, so `converse` is offered.
    may_listen_on: bool,
    /// The voice can laugh and whisper, so its expressions are offered.
    voice_expresses: bool,
    /// The tags of the figure.
    figure_tags: Option<Vec<FigureTag>>,
}

impl TagOffer {
    /// An offer. `figure_tags` is `None` when the device shows no character, or the
    /// assistant has no figure: the caller decides.
    #[must_use]
    pub fn new(device_speaks: bool, figure_tags: Option<Vec<FigureTag>>) -> Self {
        Self {
            device_listens: true,
            device_speaks,
            may_listen_on: false,
            voice_expresses: false,
            figure_tags: figure_tags.filter(|tags| !tags.is_empty()),
        }
    }

    /// Do not offer `listen`: the device has no microphone.
    #[must_use]
    pub fn without_listen(mut self) -> Self {
        self.device_listens = false;
        self
    }

    /// Offer `converse` too: the person can ask for a conversation that listens on.
    #[must_use]
    pub fn with_converse(mut self) -> Self {
        self.may_listen_on = true;
        self
    }

    /// Offer the expressions of the voice too: the voice of this answer can do them.
    #[must_use]
    pub fn with_voice_expressions(mut self) -> Self {
        self.voice_expresses = true;
        self
    }

    /// Check a tag from the reply against the offer.
    ///
    /// # Errors
    ///
    /// [`TagRefusal::NotOffered`] for an unknown tag, [`TagRefusal::BadValue`] for a
    /// wrong value.
    pub fn check(&self, tag: &ReplyTag) -> Result<OfferedTag, TagRefusal> {
        let value = tag.value.as_deref();
        match tag.name.as_str() {
            "listen" if self.device_listens => {
                no_value(value).map(|()| OfferedTag::System(SystemTag::Listen))
            }
            "end" => no_value(value).map(|()| OfferedTag::System(SystemTag::End)),
            "converse" if self.may_listen_on => {
                no_value(value).map(|()| OfferedTag::System(SystemTag::Converse))
            }
            "pause" if self.device_speaks => value
                .and_then(|text| text.parse::<u32>().ok())
                .filter(|ms| *ms <= MAX_PAUSE_MS)
                .map(|ms| OfferedTag::System(SystemTag::Pause { ms }))
                .ok_or(TagRefusal::BadValue),
            name => {
                let figure_has_it = self
                    .figure_tags
                    .as_ref()
                    .is_some_and(|tags| tags.iter().any(|figure| figure.name == name));
                let offered = if figure_has_it {
                    OfferedTag::Character
                } else if self.voice_expresses && VoiceExpression::of_tag(name).is_some() {
                    OfferedTag::Voice
                } else {
                    return Err(TagRefusal::NotOffered);
                };
                no_value(value).map(|()| offered)
            }
        }
    }

    /// The tag section of the system prompt.
    #[must_use]
    pub fn prompt_section(&self) -> String {
        let mut section =
            String::from("You can put these tags in your reply. They are never spoken.\n");
        if self.device_listens {
            section.push_str(
                "[[listen]] keep listening for an answer. Use it when you expect the person to answer.\n",
            );
        }
        section.push_str(
            "[[end]] end the conversation and stop listening, such as after the person says goodbye.\n",
        );
        if self.may_listen_on {
            section.push_str(
                "[[converse]] go on listening after every answer, without the wake word, until \
                 the conversation ends. Use it only when the person asks to have a conversation \
                 or to keep talking.\n",
            );
        }
        if self.device_speaks {
            section.push_str("[[pause:ms]] a silence of that many milliseconds.\n");
        }
        if self.voice_expresses {
            section.push_str(&voice_expression::prompt_lines());
        }
        if let Some(tags) = &self.figure_tags {
            section.push_str(
                "\nYou appear on this screen as a small character. You can make it act by\n\
                 putting a tag in your reply where the action should happen. Most\n\
                 sentences need none; use at most one in a sentence. When the person asks\n\
                 you to do something a tag here shows, do it: put that tag in your reply.\n",
            );
            for tag in tags {
                section.push_str(&format!(
                    "[[{}]] {}. When {}.\n",
                    tag.name,
                    sentence_part(&tag.does),
                    sentence_part(&tag.when),
                ));
            }
        }
        section
    }
}

/// A tag with no value must have none.
fn no_value(value: Option<&str>) -> Result<(), TagRefusal> {
    if value.is_some() {
        Err(TagRefusal::BadValue)
    } else {
        Ok(())
    }
}

/// Lowercase the first letter and drop a closing full stop, so the line can add its own.
fn sentence_part(text: &str) -> String {
    let text = text.trim().trim_end_matches('.');
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEE: &str = include_str!("../../../../figures/bee/figure.toml");

    fn tag(name: &str, value: Option<&str>) -> ReplyTag {
        ReplyTag {
            name: name.to_owned(),
            value: value.map(str::to_owned),
        }
    }

    fn bee_offer() -> TagOffer {
        TagOffer::new(true, Some(figure_tags_from_manifest(BEE, &[]).unwrap()))
    }

    #[test]
    fn the_bee_manifest_gives_its_tags_and_a_system_name_is_refused() {
        let tags = figure_tags_from_manifest(BEE, &[]).unwrap();
        assert!(tags.len() > 9);
        assert!(tags.iter().any(|tag| tag.name == "smile"));
        let clash = "[[tag]]\nname = \"listen\"\ndoes = \"x\"\nwhen = \"y\"\nkind = \"gesture\"\n";
        assert_eq!(
            figure_tags_from_manifest(clash, &[]),
            Err(ManifestTagsError::ReservedName("listen".to_owned()))
        );
    }

    #[test]
    fn a_view_that_cannot_show_a_part_is_not_offered_the_tags_that_need_it() {
        let whole = figure_tags_from_manifest(BEE, &[]).unwrap();
        let wave = whole.iter().find(|tag| tag.name == "wave").unwrap();
        assert_eq!(wave.needs, ["arms"]);
        let head_only = figure_tags_from_manifest(BEE, &["arms", "legs", "wings"]).unwrap();
        assert!(head_only.iter().all(|tag| tag.needs.is_empty()));
        assert!(head_only.iter().any(|tag| tag.name == "smile"));
        let offer = TagOffer::new(true, Some(head_only));
        assert!(!offer.prompt_section().contains("[[wave]]"));
        assert_eq!(offer.check(&tag("wave", None)), Err(TagRefusal::NotOffered));
    }

    #[test]
    fn the_offer_refuses_what_it_does_not_offer() {
        let offer = bee_offer();
        assert_eq!(
            offer.check(&tag("dance-wildly", None)),
            Err(TagRefusal::NotOffered)
        );
        assert_eq!(offer.check(&tag("pause", None)), Err(TagRefusal::BadValue));
        assert_eq!(
            offer.check(&tag("pause", Some(""))),
            Err(TagRefusal::BadValue)
        );
        assert_eq!(
            offer.check(&tag("pause", Some("500"))),
            Ok(OfferedTag::System(SystemTag::Pause { ms: 500 }))
        );
        assert_eq!(
            offer.check(&tag("pause", Some("5000"))),
            Ok(OfferedTag::System(SystemTag::Pause { ms: 5000 }))
        );
        assert_eq!(
            offer.check(&tag("pause", Some("5001"))),
            Err(TagRefusal::BadValue)
        );
        let no_figure = TagOffer::new(true, None);
        assert_eq!(
            no_figure.check(&tag("smile", None)),
            Err(TagRefusal::NotOffered)
        );
    }

    #[test]
    fn the_prompt_section_lists_the_figure_tags() {
        let section = bee_offer().prompt_section();
        assert!(section.contains(
            "[[smile]] smiles warmly, eyes open. When something is pleasant, or you are thanked."
        ));
        assert!(section.contains("You appear on this screen as a small character."));
        let plain = TagOffer::new(false, None).prompt_section();
        assert!(plain.contains("[[listen]]"));
        assert!(!plain.contains("small character"));
    }

    #[test]
    fn a_device_that_cannot_listen_is_not_offered_to_keep_listening() {
        let offer = TagOffer::new(false, None).without_listen();
        assert!(!offer.prompt_section().contains("[[listen]]"));
        assert!(offer.prompt_section().contains("[[end]]"));
        assert_eq!(
            offer.check(&tag("listen", None)),
            Err(TagRefusal::NotOffered)
        );
    }

    #[test]
    fn a_voice_that_can_laugh_is_offered_it_and_shares_the_laugh_with_the_figure() {
        let whisper = tag("whisper", None);
        assert_eq!(bee_offer().check(&whisper), Err(TagRefusal::NotOffered));
        assert!(!bee_offer().prompt_section().contains("[[whisper]]"));

        let offer = bee_offer().with_voice_expressions();
        assert!(offer.prompt_section().contains("[[whisper]]"));
        assert_eq!(offer.check(&whisper), Ok(OfferedTag::Voice));
        // The figure has this one: the device is told, and the voice does it too.
        assert_eq!(offer.check(&tag("laugh", None)), Ok(OfferedTag::Character));
        assert_eq!(
            offer.check(&tag("gunshot", None)),
            Err(TagRefusal::NotOffered)
        );
    }

    #[test]
    fn a_conversation_that_listens_on_is_offered_only_where_it_may() {
        let plain = TagOffer::new(true, None);
        assert!(!plain.prompt_section().contains("[[converse]]"));
        assert_eq!(
            plain.check(&tag("converse", None)),
            Err(TagRefusal::NotOffered)
        );
        let offer = plain.with_converse();
        assert!(offer.prompt_section().contains("[[converse]]"));
        assert_eq!(
            offer.check(&tag("converse", None)),
            Ok(OfferedTag::System(SystemTag::Converse))
        );
    }
}
