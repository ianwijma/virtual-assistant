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
use super::text_limits::{TEXT_LIMIT, check_characters, check_text};
use super::type_check::check_components;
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
    held_messages: Vec<Value>,
    /// The text broke a bound: nothing more is read.
    refused: Option<String>,
    /// What the stream said when it rejected the text.
    stream_mistake: Option<String>,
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
            held_messages: Vec::new(),
            refused: None,
            stream_mistake: None,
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

    /// How many messages wait for the card to check out.
    #[cfg(test)]
    pub(super) fn held_messages(&self) -> usize {
        self.held_messages.len()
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
            if self.refused.is_some() || self.stream_mistake.is_some() {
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

    /// Keep what the compiler returned. After a mistake nothing is kept.
    fn hold(&mut self, parts: Result<Vec<Part>, String>) {
        match parts {
            Ok(parts) => {
                for part in parts {
                    if let Part::A2ui(messages) = part {
                        self.held_messages.extend(messages);
                    }
                }
            }
            Err(mistake) => {
                self.held_messages.clear();
                self.stream_mistake = Some(mistake);
            }
        }
    }

    /// The card, or the first mistake. Never both.
    pub fn finish(mut self) -> Result<CheckedCard, CardMistake> {
        if let Some(mistake) = self.refused.take() {
            return Err(CardMistake::new(mistake));
        }
        check_text(&self.catalogues, &self.screen_text).map_err(CardMistake::new)?;
        if self.stream_mistake.is_none() {
            let rest = &self.screen_text[self.fed..];
            let stream = &mut self.stream;
            let parts = guarded(|| {
                let mut parts = stream.push(rest)?;
                parts.extend(stream.finish()?);
                Ok(parts)
            });
            self.hold(parts);
        }
        if let Some(stream_mistake) = self.stream_mistake.take() {
            return Err(CardMistake::new(
                self.compiler_mistake().unwrap_or(stream_mistake),
            ));
        }
        let (components, data_model) = match self.surface() {
            Ok(surface) => surface,
            Err(mistake) => {
                return Err(CardMistake::new(self.compiler_mistake().unwrap_or(mistake)));
            }
        };
        let checked = check_components(&self.catalogues, &components, &data_model)
            .map_err(CardMistake::new)?;
        Ok(CheckedCard {
            screen_text: self.screen_text,
            a2ui_messages: self.held_messages,
            action_names: checked.action_names,
            uses_addresses: checked.uses_addresses,
        })
    }

    /// The compiler's own words for the whole text, with its hint. The stream
    /// gives neither. `None` when only the stream sees the mistake, such as a
    /// child that is missing.
    fn compiler_mistake(&self) -> Option<String> {
        let compiler = &self.catalogues.compiler;
        let compiled = catch_unwind(AssertUnwindSafe(|| {
            compiler.compile(&self.screen_text, &self.card_id.0)
        }));
        let error = compiled.ok()?.err()?;
        Some(match &error.help {
            Some(help) => format!("{error} {help}"),
            None => error.to_string(),
        })
    }

    /// The components and the data the held messages make together.
    fn surface(&self) -> Result<(Map<String, Value>, Value), String> {
        let mut components = Map::new();
        let mut data_model = Value::Object(Map::new());
        let mut created = false;
        for message in &self.held_messages {
            let (kind, body) = ["createSurface", "updateComponents", "updateDataModel"]
                .into_iter()
                .find_map(|kind| message.get(kind).map(|body| (kind, body)))
                .ok_or("A card can only create its own surface.")?;
            if body["surfaceId"] != self.card_id.0.as_str() {
                return Err("A card has one surface of its own.".to_string());
            }
            if kind == "createSurface" {
                if created {
                    return Err("A card has one surface of its own.".to_string());
                }
                created = true;
                if let Some(first) = body.get("dataModel") {
                    data_model = first.clone();
                }
            }
            if let Some(list) = body.get("components").and_then(Value::as_array) {
                for component in list {
                    let id = component["id"].as_str().unwrap_or_default();
                    components.insert(id.to_string(), component.clone());
                }
            }
            if kind == "updateDataModel" {
                let path = body["path"].as_str().unwrap_or("/");
                set_value(&mut data_model, path, body["value"].clone());
            }
        }
        if !created || !components.contains_key("root") {
            return Err("The card has no component named root.".to_string());
        }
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

/// Set the value at a JSON pointer, making the maps and lists on the way. The
/// bounds on data paths keep the lists short.
fn set_value(model: &mut Value, path: &str, value: Value) {
    let mut place = model;
    for segment in path.split('/').filter(|s| !s.is_empty()) {
        let index = segment.parse::<usize>().ok();
        if !place.is_object() && !(place.is_array() && index.is_some()) {
            *place = match index {
                Some(_) => Value::Array(Vec::new()),
                None => Value::Object(Map::new()),
            };
        }
        place = match place {
            Value::Array(list) => {
                let index = index.unwrap_or_default();
                if list.len() <= index {
                    list.resize(index + 1, Value::Null);
                }
                &mut list[index]
            }
            Value::Object(map) => map.entry(segment.to_string()).or_insert(Value::Null),
            _ => return,
        };
    }
    *place = value;
}
