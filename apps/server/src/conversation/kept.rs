//! A person's kept conversations: the list, the lines of one as they saw them, and which
//! one their typed words go into.

use std::collections::HashMap;

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_protocol::conversations::{
    ChosenConversation, ConversationLine, ConversationLines, ConversationPlace,
    ConversationSummary, ConversationsPage,
};
use heem_protocol::ids::{AssistantId, ConversationId, PersonId, Timestamp};
use heem_protocol::voice::Speaker;
use rusqlite::params;

use super::store::ConversationStore;
use super::{Conversations, turn};
use crate::admin_logs::without_tags;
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
/// Why a conversation of their own does not go on.
const ONLY_TO_READ: &str =
    "the assistant of this conversation does not answer here any more: it can only be read";
/// Why no new conversation starts.
const ANSWERS_NOBODY_HERE: &str = "the assistant does not answer here any more";

impl Conversations {
    /// A page of the conversations of this person, newest first, from after `after` on.
    pub fn kept_page(
        &self,
        actor: &Actor,
        after: Option<&ConversationPlace>,
    ) -> Result<ConversationsPage, PortError> {
        let mut conversations = match &actor.person {
            None => Vec::new(),
            Some(person) => {
                self.store
                    .kept_of(person, after, CONVERSATIONS_ON_A_PAGE as i64 + 1)?
            }
        };
        let has_more = conversations.len() > CONVERSATIONS_ON_A_PAGE;
        conversations.truncate(CONVERSATIONS_ON_A_PAGE);
        let mut answering = HashMap::new();
        for conversation in &mut conversations {
            let assistant = &conversation.assistant;
            conversation.can_go_on = match answering.get(assistant) {
                Some(answers) => *answers,
                None => {
                    let answers = self.answers_here(actor, assistant)?;
                    answering.insert(assistant.clone(), answers);
                    answers
                }
            };
        }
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
        let mut too_many = lines.len().saturating_sub(LINES_ON_A_PAGE);
        // Two lines with one number stay together: the next page asks by number.
        while too_many > 0 && lines[too_many - 1].line == lines[too_many].line {
            too_many -= 1;
        }
        lines.drain(..too_many);
        Ok(Some(ConversationLines {
            conversation_id: conversation.clone(),
            assistant,
            lines,
            has_more: too_many > 0,
        }))
    }

    /// Whether the assistant is still there and answers this person on this device.
    fn answers_here(&self, actor: &Actor, assistant: &AssistantId) -> Result<bool, PortError> {
        let found = self.assistants.get(assistant)?;
        Ok(found.is_some_and(|found| turn::refusal(actor, &found).is_none()))
    }

    /// Why words to this assistant may not go into the chosen conversation. `None` when
    /// they may.
    pub fn why_not_into(
        &self,
        actor: &Actor,
        assistant: &AssistantId,
        chosen: &ChosenConversation,
    ) -> Result<Option<&'static str>, PortError> {
        let when_away = match chosen {
            // It may be chosen long before its first words.
            ChosenConversation::New => ANSWERS_NOBODY_HERE,
            ChosenConversation::Kept { conversation_id } => {
                let owner = self.store.speaker(&conversation_id.0)?;
                let speaker = (assistant.clone(), actor.person.clone());
                if actor.person.is_none() || owner != Some(speaker) {
                    return Ok(Some(NO_SUCH_CONVERSATION));
                }
                ONLY_TO_READ
            }
        };
        let answers = self.answers_here(actor, assistant)?;
        Ok((!answers).then_some(when_away))
    }

    /// The conversation that was chosen for this person's words: a new one, or a kept one
    /// that goes on again.
    pub(super) fn enter_chosen(
        &self,
        actor: &Actor,
        assistant: &AssistantId,
        chosen: &ChosenConversation,
    ) -> Result<String, PortError> {
        if let Some(reason) = self.why_not_into(actor, assistant, chosen)? {
            return Err(PortError::refused(reason));
        }
        match chosen {
            ChosenConversation::New => self.store.start(assistant, actor.person.as_ref()),
            ChosenConversation::Kept { conversation_id } => {
                self.store.go_on_again(&conversation_id.0)?;
                Ok(conversation_id.0.clone())
            }
        }
    }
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
                            // Filled in by the caller, who knows the assistants.
                            can_go_on: false,
                        })
                    },
                )?
                .collect()
        })
    }

    /// The lines of a conversation as they were shown, oldest first, with the numbers the
    /// device was told (see [`Self::lines_used`]). An answer that used tools was saved in
    /// steps and is one line. One that was cut off between two steps has no number of its
    /// own: it comes with the number of the line after it.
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
            let mut push = |line, from, words: &str, said_at| {
                let line_text = words.trim().to_string();
                if !line_text.is_empty() {
                    lines.push(ConversationLine {
                        line,
                        from,
                        line_text,
                        said_at: Timestamp(said_at),
                    });
                }
            };
            let mut number = 0;
            // The words of the steps of an answer that has not ended, and when they were
            // said.
            let mut steps: Vec<String> = Vec::new();
            let mut step_at = 0;
            while let Some(row) = rows.next()? {
                let is_person = row.get::<_, String>(0)? == "user";
                let words: String = row.get(1)?;
                let said_at = row.get(4)?;
                if row.get(2)? {
                    steps.push(words);
                    step_at = said_at;
                    continue;
                }
                number += 1;
                if is_person {
                    let cut_off = std::mem::take(&mut steps).join(" ");
                    push(number, Speaker::Assistant, &without_tags(&cut_off), step_at);
                    let from = if row.get(3)? {
                        Speaker::Typed
                    } else {
                        Speaker::Heard
                    };
                    push(number, from, &words, said_at);
                } else {
                    steps.push(words);
                    let said = without_tags(&std::mem::take(&mut steps).join(" "));
                    push(number, Speaker::Assistant, &said, said_at);
                }
            }
            let cut_off = without_tags(&steps.join(" "));
            push(number + 1, Speaker::Assistant, &cut_off, step_at);
            Ok(lines)
        })
    }
}
