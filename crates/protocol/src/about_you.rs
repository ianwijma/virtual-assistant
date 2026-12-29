//! What the assistants know about a person: the page "About you". Every message is
//! about the person who sends it. No message names another person, so nobody reads or
//! changes someone else's.
//!
//! Without a person the answer is `permission.denied`. A text that does not fit, a full
//! list or a fact that is gone is `admin.refused`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::calendar_date::CalendarDate;
use crate::envelope::Message;
use crate::ids::Timestamp;

/// The most characters a text about a person has.
pub const LONGEST_FACT: usize = 160;

/// The most sentences kept about one person.
pub const MOST_FACTS: usize = 30;

/// What has a field of its own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PersonDetails {
    /// What the assistants call the person, when that is not their name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub called_name: Option<String>,
    /// The birthday.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub birthday: Option<CalendarDate>,
    /// What the person does not eat, in their own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub food_to_avoid: Option<String>,
}

/// One sentence that is good to know about the person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RememberedFact {
    /// The id of the fact.
    pub fact_id: String,
    /// The sentence.
    pub fact_text: String,
    /// It was kept by an assistant, in a conversation. When false, the person wrote it.
    pub kept_by_assistant: bool,
    /// The name of that assistant, while it exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub assistant_name: Option<String>,
    /// When it was kept.
    pub kept_at: Timestamp,
}

/// Device to server: what is known about the person who asks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ReadAboutYou {}

impl Message for ReadAboutYou {
    const TYPE: &'static str = "about_you.read";
}

/// Device to server: save the fields. One that is left out, or blank, is cleared. When
/// `seen_details` is not what is saved now, nothing is saved and the answer is
/// `about_you.changed_meanwhile`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SavePersonDetails {
    /// The fields as the person saw them saved when they changed them.
    pub seen_details: PersonDetails,
    /// The fields as they are to be.
    pub details: PersonDetails,
}

impl Message for SavePersonDetails {
    const TYPE: &'static str = "about_you.save_details";
}

/// Device to server: add a sentence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct AddFact {
    /// The sentence.
    pub fact_text: String,
}

impl Message for AddFact {
    const TYPE: &'static str = "about_you.add_fact";
}

/// Device to server: change a sentence. From then on it counts as the person's own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ChangeFact {
    /// The id of the fact.
    pub fact_id: String,
    /// The new sentence.
    pub fact_text: String,
}

impl Message for ChangeFact {
    const TYPE: &'static str = "about_you.change_fact";
}

/// Device to server: remove a sentence for good.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct RemoveFact {
    /// The id of the fact.
    pub fact_id: String,
}

impl Message for RemoveFact {
    const TYPE: &'static str = "about_you.remove_fact";
}

/// Server to device: the fields were not saved, because an assistant or another page
/// changed them since the person saw them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AboutYouChangedMeanwhile {
    /// What is known now.
    pub known: AboutYou,
}

impl Message for AboutYouChangedMeanwhile {
    const TYPE: &'static str = "about_you.changed_meanwhile";
}

/// Server to device: all that is known about the person who asked. Answers every
/// `about_you` message that was done.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AboutYou {
    /// What has a field of its own.
    pub details: PersonDetails,
    /// The sentences, oldest first.
    pub facts: Vec<RememberedFact>,
}

impl Message for AboutYou {
    const TYPE: &'static str = "about_you.known";
}
