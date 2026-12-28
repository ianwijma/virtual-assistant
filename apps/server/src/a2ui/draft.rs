//! A card while the model writes it. Each finished line is compiled at once,
//! and every message is held back until the whole card has checked out.

use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use a2ui_express::response::{
    AfterRejectedBlock, ExpressParser, Part, ResponseError, ResponseStream,
};
use heem_protocol::ids::CardId;
use serde_json::{Map, Value};

use super::catalogue::Catalogues;
use super::screen_text_reader::ScreenTextReader;
use super::text_limits::{TEXT_LIMIT, check_characters, check_text, check_wrapper};
use super::type_check::check_components;
use super::way_to_send::add_way_to_send;
use crate::identity::secrets::new_id;

/// The longest mistake the model reads.
const MISTAKE_LIMIT: usize = 1000;

/// A card that checked out. Its `Debug` form leaves the card out, so its text
/// can never reach a log.
pub struct CheckedCard {
    pub screen_text: String,
    pub a2ui_messages: Vec<Value>,
    pub action_names: BTreeSet<String>,
    pub uses_addresses: bool,
    /// It has a password field.
    pub asks_password: bool,
}

impl std::fmt::Debug for CheckedCard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CheckedCard(..)")
    }
}

/// The first mistake of a card, in words for the model. Its `Debug` form leaves
/// the words out, as they quote the card.
#[derive(Clone, PartialEq, Eq)]
pub struct CardMistake {
    pub message: String,
}

impl std::fmt::Debug for CardMistake {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CardMistake(..)")
    }
}

impl CardMistake {
    fn new(mut message: String) -> Self {
        if message.len() > MISTAKE_LIMIT {
            let mut end = MISTAKE_LIMIT;
            while !message.is_char_boundary(end) {
                end -= 1;
            }
            message.truncate(end);
        }
        Self { message }
    }
}

/// One card being written.
pub struct CardDraft {
    catalogues: Arc<Catalogues>,
    card_id: CardId,
    reader: ScreenTextReader,
    screen_text: String,
    /// How much of the text the compiler has had.
    fed: usize,
    stream: ResponseStream,
    /// How many messages the stream has made. They are never sent.
    held_messages: usize,
    /// The text broke a bound: nothing more is read.
    refused: Option<String>,
    stream_ended: bool,
}

impl CardDraft {
    pub(super) fn new(catalogues: Arc<Catalogues>) -> Self {
        Self::with_card_id(catalogues, CardId(new_id()))
    }

    pub(super) fn with_card_id(catalogues: Arc<Catalogues>, card_id: CardId) -> Self {
        // No progressive keys: half a string is never compiled.
        let parser = ExpressParser::new(catalogues.compiler.clone(), &card_id.0)
            .with_progressive_keys([] as [&str; 0]);
        // `false`: the text has no `<a2ui>` tags.
        let stream = parser.open_stream_with(false, AfterRejectedBlock::End, parser.new_state());
        Self {
            catalogues,
            card_id,
            reader: ScreenTextReader::default(),
            screen_text: String::new(),
            fed: 0,
            stream,
            held_messages: 0,
            refused: None,
            stream_ended: false,
        }
    }

    pub fn card_id(&self) -> &CardId {
        &self.card_id
    }

    /// The text read so far.
    pub(super) fn screen_text(&self) -> &str {
        &self.screen_text
    }

    /// Whether the arguments this draft reads have ended.
    pub(super) fn is_closed(&self) -> bool {
        self.reader.is_closed()
    }

    /// How many messages compiled so far.
    pub(super) fn held_messages(&self) -> usize {
        self.held_messages
    }

    /// Read the next piece of the tool's arguments.
    pub fn push(&mut self, arguments_piece: &str) {
        if self.refused.is_some() {
            return;
        }
        let read_before = self.screen_text.len();
        self.reader
            .push(arguments_piece, &mut self.screen_text, TEXT_LIMIT);
        self.read_lines(read_before);
    }

    /// Read a piece of the card's text itself.
    pub(super) fn push_text(&mut self, piece: &str) {
        if self.refused.is_some() {
            return;
        }
        let read_before = self.screen_text.len();
        let mut end = piece.len().min(TEXT_LIMIT + 1);
        while !piece.is_char_boundary(end) {
            end += 1;
        }
        self.screen_text.push_str(&piece[..end]);
        self.read_lines(read_before);
    }

    /// Compile each line that the text after `read_before` finished. One line
    /// at a time, so the card does not depend on how the pieces were cut.
    fn read_lines(&mut self, read_before: usize) {
        if let Err(mistake) = check_characters(&self.screen_text) {
            self.refused = Some(mistake);
            return;
        }
        let ends: Vec<usize> = self.screen_text[read_before..]
            .match_indices('\n')
            .map(|(at, _)| read_before + at + 1)
            .collect();
        for end in ends {
            if self.refused.is_some() || self.stream_ended {
                return;
            }
            if let Err(mistake) = check_text(&self.catalogues, &self.screen_text[..end]) {
                self.refused = Some(mistake);
                return;
            }
            let line = &self.screen_text[self.fed..end];
            let stream = &mut self.stream;
            let parts = guarded(|| stream.push(line));
            self.fed = end;
            self.hold(parts);
        }
    }

    /// Count what the stream returned. When it rejects the text it ends, and
    /// what is wrong is for [`Self::finish`] to say.
    fn hold(&mut self, parts: Result<Vec<Part>, String>) {
        match parts {
            Ok(parts) => {
                for part in parts {
                    if let Part::A2ui(messages) = part {
                        self.held_messages += messages.len();
                    }
                }
            }
            Err(_) => self.stream_ended = true,
        }
    }

    /// The card, or the first mistake. Never both.
    pub fn finish(mut self) -> Result<CheckedCard, CardMistake> {
        if let Some(mistake) = self.refused.take() {
            return Err(CardMistake::new(mistake));
        }
        check_text(&self.catalogues, &self.screen_text).map_err(CardMistake::new)?;
        check_wrapper(&self.screen_text).map_err(CardMistake::new)?;
        // What the stream gave along the way may hold a component or a value
        // that a later line replaced, and it judges a tree that is not finished.
        // The card is the whole text compiled once, so that what is checked is
        // exactly what is sent.
        let mut message = self.compile_whole().map_err(CardMistake::new)?;
        // The card's own mistakes come first, before anything is added to it.
        self.surface(&message).map_err(CardMistake::new)?;
        self.check_tree(&message).map_err(CardMistake::new)?;
        add_way_to_send(&mut message);
        let (components, data_model) = self.surface(&message).map_err(CardMistake::new)?;
        let checked = check_components(&self.catalogues, &components, &data_model)
            .map_err(CardMistake::new)?;
        Ok(CheckedCard {
            screen_text: self.screen_text,
            a2ui_messages: vec![message],
            action_names: checked.action_names,
            uses_addresses: checked.uses_addresses,
            asks_password: components
                .values()
                .any(|component| component["variant"] == "obscured"),
        })
    }

    /// The one message the whole text makes, or the compiler's mistake with its
    /// hint.
    fn compile_whole(&self) -> Result<Value, String> {
        let compiler = &self.catalogues.compiler;
        let compiled = catch_unwind(AssertUnwindSafe(|| {
            compiler.compile(&self.screen_text, &self.card_id.0)
        }));
        let messages = compiled
            .map_err(|_| "The card could not be read.".to_string())?
            .map_err(|error| match &error.help {
                Some(help) => format!("{error} {help}"),
                None => error.to_string(),
            })?;
        <[Value; 1]>::try_from(messages)
            .map(|[message]| message)
            .map_err(|_| "A card has one surface of its own.".to_string())
    }

    /// The shape of the tree: no child missing, no cycle and no component that
    /// `root` does not lead to.
    pub(super) fn check_tree(&self, message: &Value) -> Result<(), String> {
        let parser = ExpressParser::new(self.catalogues.compiler.clone(), &self.card_id.0);
        let mut state = parser.new_state();
        state
            .apply(std::slice::from_ref(message))
            .and_then(|_| state.check_topology([self.card_id.0.as_str()]))
            .map_err(|error| error.to_string())
    }

    /// The components and the data of the message that creates the card.
    fn surface(&self, message: &Value) -> Result<(Map<String, Value>, Value), String> {
        let body = message
            .get("createSurface")
            .filter(|body| body["surfaceId"] == self.card_id.0.as_str())
            .ok_or("A card can only create its own surface.")?;
        let mut components = Map::new();
        for component in body["components"].as_array().into_iter().flatten() {
            let id = component["id"].as_str().unwrap_or_default();
            if components
                .insert(id.to_string(), component.clone())
                .is_some()
            {
                return Err(format!("Two components have the id '{id}'."));
            }
        }
        if !components.contains_key("root") {
            return Err("The card has no component named root.".to_string());
        }
        let data_model = body
            .get("dataModel")
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()));
        Ok((components, data_model))
    }
}

/// Run one step of the compiler. The crate is young and the text is from a
/// model, so a panic is a mistake in the card and not the end of the turn.
fn guarded(step: impl FnOnce() -> Result<Vec<Part>, ResponseError>) -> Result<Vec<Part>, String> {
    match catch_unwind(AssertUnwindSafe(step)) {
        Ok(Ok(parts)) => Ok(parts),
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => Err("The card could not be read.".to_string()),
    }
}
