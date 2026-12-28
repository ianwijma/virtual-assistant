//! A person's kept conversations: the list, the lines of one as they saw them, and which
//! one their typed words go into.

use heem_core::character::TagStripper;
use heem_core::ports::PortError;
use heem_protocol::conversations::{
    ChosenConversation, ConversationLine, ConversationLines, ConversationPlace,
    ConversationSummary, ConversationsPage,
};
use heem_protocol::ids::{AssistantId, ConversationId, PersonId, Timestamp};
use heem_protocol::voice::Speaker;
use rusqlite::params;

use super::store::ConversationStore;
use super::{Conversations, SpeakerKey};
use crate::identity::secrets::new_id;

/// The conversations on one page of the list.
const CONVERSATIONS_ON_A_PAGE: usize = 30;
/// The lines on one page of a conversation.
const LINES_ON_A_PAGE: usize = 50;
/// The most characters of the first words that the list gets.
const FIRST_WORDS_CHARS_MAX: usize = 120;

/// Why a person does not get a conversation. The same words for another person's as for one
/// that does not exist, so that nobody learns that it does.
pub const NO_SUCH_CONVERSATION: &str = "the conversation does not exist";

impl Conversations {
    /// A page of the conversations of this person, newest first, from after `after` on.
    pub fn kept_page(
        &self,
        person: &PersonId,
        after: Option<&ConversationPlace>,
    ) -> Result<ConversationsPage, PortError> {
        let mut conversations =
            self.store
                .kept_of(person, after, CONVERSATIONS_ON_A_PAGE as i64 + 1)?;
        let has_more = conversations.len() > CONVERSATIONS_ON_A_PAGE;
        conversations.truncate(CONVERSATIONS_ON_A_PAGE);
        Ok(ConversationsPage {
            conversations,
            has_more,
        })
    }

    /// The newest lines of this person's conversation before `before_line`. `None` when it
    /// is another person's or not there.
    pub fn kept_lines(
        &self,
        person: &PersonId,
        conversation: &ConversationId,
        before_line: Option<u32>,
    ) -> Result<Option<ConversationLines>, PortError> {
        let Some((assistant, Some(owner))) = self.store.speaker(&conversation.0)? else {
            return Ok(None);
        };
        if owner != *person {
            return Ok(None);
        }
        let mut lines = self.store.shown_lines(&conversation.0)?;
        if let Some(before_line) = before_line {
            lines.retain(|line| line.line < before_line);
        }
        let too_many = lines.len().saturating_sub(LINES_ON_A_PAGE);
        lines.drain(..too_many);
        Ok(Some(ConversationLines {
            conversation_id: conversation.clone(),
            assistant,
            lines,
            has_more: too_many > 0,
        }))
    }

    /// Whether this person's words to this assistant may go into the chosen conversation.
    pub fn may_go_into(
        &self,
        person: Option<&PersonId>,
        assistant: &AssistantId,
        chosen: &ChosenConversation,
    ) -> Result<bool, PortError> {
        let ChosenConversation::Kept { conversation_id } = chosen else {
            return Ok(true);
        };
        let owner = self.store.speaker(&conversation_id.0)?;
        Ok(person.is_some() && owner == Some((assistant.clone(), person.cloned())))
    }

    /// The conversation that was chosen for this speaker's words: a new one, or a kept one
    /// that goes on again.
    pub(super) fn enter_chosen(
        &self,
        speaker: &SpeakerKey,
        chosen: &ChosenConversation,
    ) -> Result<String, PortError> {
        let (assistant, person) = speaker;
        if !self.may_go_into(person.as_ref(), assistant, chosen)? {
            return Err(PortError::not_found(NO_SUCH_CONVERSATION));
        }
        match chosen {
            ChosenConversation::New => self.store.start(assistant, person.as_ref()),
            ChosenConversation::Kept { conversation_id } => {
                self.store.go_on_again(&conversation_id.0)?;
                Ok(conversation_id.0.clone())
            }
        }
    }
}

/// An answer as it was shown: a typed one is saved with its reply tags, such as
/// `[[smile]]`.
fn without_tags(answer: &str) -> String {
    let mut stripper = TagStripper::new();
    let mut shown = stripper.push(answer).text;
    shown.push_str(&stripper.finish().text);
    shown.trim().to_string()
}

impl ConversationStore {
    /// Start a new conversation, whatever goes on.
    fn start(
        &self,
        assistant: &AssistantId,
        person: Option<&PersonId>,
    ) -> Result<String, PortError> {
        let now = self.clock.now().0;
        let id = new_id();
        self.db.with(|connection| {
            connection.execute(
                "INSERT INTO conversations
                    (conversation_id, assistant_id, person_id, started_at, last_active_at)
                 VALUES (?1, ?2, ?3, ?4, ?4)",
                params![id, assistant.0, person.map(|person| &person.0), now],
            )?;
            Ok(id.clone())
        })
    }

    /// A conversation that was ended or stopped goes on: the next words go into it.
    fn go_on_again(&self, conversation: &str) -> Result<(), PortError> {
        let now = self.clock.now().0;
        self.db.with(|connection| {
            connection.execute(
                "UPDATE conversations SET ended_at = NULL, last_active_at = ?2
                 WHERE conversation_id = ?1",
                params![conversation, now],
            )?;
            Ok(())
        })
    }

    fn kept_of(
        &self,
        person: &PersonId,
        after: Option<&ConversationPlace>,
        at_most: i64,
    ) -> Result<Vec<ConversationSummary>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT conversation_id, assistant_id, last_active_at,
                        (SELECT substr(trim(coalesce(shown_text, entry_text)), 1, ?5)
                         FROM conversation_entries entry
                         WHERE entry.conversation_id = conversations.conversation_id
                           AND role = 'user' AND trim(coalesce(shown_text, entry_text)) <> ''
                         ORDER BY entry_number LIMIT 1)
                 FROM conversations
                 WHERE person_id = ?1
                   AND (?2 IS NULL OR (last_active_at, conversation_id) < (?2, ?3))
                   AND EXISTS (SELECT 1 FROM conversation_entries entry
                               WHERE entry.conversation_id = conversations.conversation_id)
                 ORDER BY last_active_at DESC, conversation_id DESC LIMIT ?4",
            )?;
            statement
                .query_map(
                    params![
                        person.0,
                        after.map(|after| after.last_active_at.0),
                        after.map(|after| &after.conversation_id.0),
                        at_most,
                        FIRST_WORDS_CHARS_MAX as i64,
                    ],
                    |row| {
                        Ok(ConversationSummary {
                            conversation_id: ConversationId(row.get(0)?),
                            assistant: AssistantId(row.get(1)?),
                            last_active_at: Timestamp(row.get(2)?),
                            first_words: row.get(3)?,
                        })
                    },
                )?
                .collect()
        })
    }

    /// The lines of a conversation as they were shown, oldest first, with the numbers the
    /// device was told (see [`Self::lines_used`]). An answer that used tools was saved in
    /// steps and is one line.
    fn shown_lines(&self, conversation: &str) -> Result<Vec<ConversationLine>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT role, coalesce(shown_text, entry_text), tool_calls_json IS NOT NULL,
                        was_typed, created_at
                 FROM conversation_entries
                 WHERE conversation_id = ?1 AND role <> 'tool' ORDER BY entry_number",
            )?;
            let mut rows = statement.query([conversation])?;
            let mut lines = Vec::new();
            let mut number = 0;
            let mut steps: Vec<String> = Vec::new();
            while let Some(row) = rows.next()? {
                let is_person = row.get::<_, String>(0)? == "user";
                let words: String = row.get(1)?;
                if row.get(2)? {
                    steps.push(words);
                    continue;
                }
                number += 1;
                let (from, line_text) = if is_person {
                    steps.clear();
                    let typed = row.get(3)?;
                    let from = if typed {
                        Speaker::Typed
                    } else {
                        Speaker::Heard
                    };
                    (from, words.trim().to_string())
                } else {
                    steps.push(words);
                    let said = without_tags(&std::mem::take(&mut steps).join(" "));
                    (Speaker::Assistant, said)
                };
                if !line_text.is_empty() {
                    lines.push(ConversationLine {
                        line: number,
                        from,
                        line_text,
                        said_at: Timestamp(row.get(4)?),
                    });
                }
            }
            Ok(lines)
        })
    }
}
