//! What is known of the tags of one answer, shared by the wrappers.
//!
//! Every kept tag has one place, worked out the same way for the device and for the
//! history (see [`AnswerTags::place_of`]):
//!
//! - `listen` and `end` take effect after the whole answer, wherever they stand;
//! - a character tag or a pause belongs to the first clause that ends after it;
//! - one that stands after the last words of the reply takes effect after the answer.
//!
//! A clause's tags are sent when its last chunk arrives, unless it got no sound, in which
//! case they are dropped as if it was never played. The history keeps the tags of the
//! clauses that were heard, and the tags that come after the answer only when the whole
//! answer was heard.

use std::ops::Range;

use heem_core::character::{
    MAX_CHARACTER_TAGS_PER_CLAUSE, OfferedTag, PlacedTag, SystemTag, VoiceExpression,
};
use heem_core::ports::text_to_speech::PlacedExpression;

use super::pause::Pause;

/// A tag that passed the check.
#[derive(Clone, Debug)]
pub struct KeptTag {
    /// The tag and where it stood in the stripped text.
    pub placed: PlacedTag,
    /// What the check made of it.
    pub offered: OfferedTag,
    /// The tag has been dealt with for the device: sent, or dropped.
    pub settled: bool,
}

impl KeptTag {
    /// `listen`, `end` or `converse`: these take effect after the whole answer.
    fn is_listen_or_end(&self) -> bool {
        matches!(
            self.offered,
            OfferedTag::System(SystemTag::Listen | SystemTag::End | SystemTag::Converse)
        )
    }
}

/// Where a kept tag takes effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TagPlace {
    /// In the clause at this index of the clause list.
    Clause(usize),
    /// After the whole answer.
    AfterAnswer,
    /// In text no clause has been found for (yet).
    Unplaced,
}

/// Where a clause stands in the stripped answer text.
#[derive(Clone, Debug)]
pub struct ClauseSpan {
    /// The clause's number.
    pub id: u32,
    /// The clause's text, as the voice got it.
    pub text: String,
    /// Where the clause starts in the stripped answer text, in bytes.
    pub start: usize,
    /// Where the clause ends in the stripped answer text, in bytes.
    pub end: usize,
    /// The clause got no sound.
    pub silent: bool,
}

/// The tags of the answer being given.
#[derive(Debug, Default)]
pub struct AnswerTags {
    /// The answer text so far, with the tags cut out.
    text: String,
    /// The tags that were kept, in the order they stand.
    kept: Vec<KeptTag>,
    /// The clauses the voice was given, in the order they stand.
    clauses: Vec<ClauseSpan>,
    /// Where in `text` the next clause is looked for.
    cursor: usize,
}

/// The tags of one clause, when its last chunk has arrived.
#[derive(Debug, Default)]
pub struct ClauseTags {
    /// Tags to send for the clause.
    pub fire: Vec<KeptTag>,
    /// Character tags beyond the limit for a clause.
    pub over_limit: Vec<KeptTag>,
}

impl AnswerTags {
    /// Forget the last answer.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// The answer text so far.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Add stripped text.
    pub fn push_text(&mut self, text: &str) {
        self.text.push_str(text);
    }

    /// Keep a tag.
    pub fn keep(&mut self, placed: PlacedTag, offered: OfferedTag) {
        self.kept.push(KeptTag {
            placed,
            offered,
            settled: false,
        });
    }

    /// The tags kept so far.
    pub fn kept(&self) -> &[KeptTag] {
        &self.kept
    }

    /// The voice was given a clause: find where it stands in the text.
    pub fn note_clause(&mut self, id: u32, clause_text: &str) {
        let Some(found) = self.text[self.cursor..].find(clause_text) else {
            return;
        };
        let start = self.cursor + found;
        let end = start + clause_text.len();
        self.cursor = end;
        self.clauses.push(ClauseSpan {
            id,
            text: clause_text.to_owned(),
            start,
            end,
            silent: false,
        });
    }

    /// The text of a clause, as the voice got it.
    pub fn clause_text(&self, id: u32) -> Option<String> {
        let clause = self.clauses.iter().find(|clause| clause.id == id)?;
        Some(clause.text.clone())
    }

    /// Where the clauses without sound stand in the text, as byte ranges.
    pub fn silent_ranges(&self) -> Vec<Range<usize>> {
        self.clauses
            .iter()
            .filter(|clause| clause.silent)
            .map(|clause| clause.start..clause.end)
            .collect()
    }

    /// Where a tag takes effect.
    fn place_of(&self, tag: &KeptTag) -> TagPlace {
        if tag.is_listen_or_end() {
            return TagPlace::AfterAnswer;
        }
        let offset = tag.placed.offset;
        if let Some(index) = self.clauses.iter().position(|clause| offset < clause.end) {
            TagPlace::Clause(index)
        } else if offset >= self.text.trim_end().len() {
            TagPlace::AfterAnswer
        } else {
            TagPlace::Unplaced
        }
    }

    /// Whether the tag at `index` of `kept` is a character tag beyond the limit for its
    /// clause.
    fn is_over_limit(&self, index: usize) -> bool {
        let tag = &self.kept[index];
        let TagPlace::Clause(clause) = self.place_of(tag) else {
            return false;
        };
        tag.offered == OfferedTag::Character
            && self.kept[..index]
                .iter()
                .filter(|before| {
                    before.offered == OfferedTag::Character
                        && self.place_of(before) == TagPlace::Clause(clause)
                })
                .count()
                >= MAX_CHARACTER_TAGS_PER_CLAUSE
    }

    /// A clause's last chunk arrived, with sound or `silent`. Gives where the clause stands
    /// and its tags. A clause without sound is never played, so its tags are dropped.
    pub fn finish_clause(&mut self, id: u32, silent: bool) -> Option<(ClauseSpan, ClauseTags)> {
        let index = self.clauses.iter().position(|clause| clause.id == id)?;
        self.clauses[index].silent = silent;
        let mut taken = ClauseTags::default();
        for tag_index in 0..self.kept.len() {
            let tag = &self.kept[tag_index];
            if tag.settled || self.place_of(tag) != TagPlace::Clause(index) {
                continue;
            }
            let over_limit = self.is_over_limit(tag_index);
            let tag = &mut self.kept[tag_index];
            tag.settled = true;
            if silent {
                continue;
            }
            if over_limit {
                taken.over_limit.push(tag.clone());
            } else {
                taken.fire.push(tag.clone());
            }
        }
        Some((self.clauses[index].clone(), taken))
    }

    /// The pauses in a clause. They stand before the clause's end, so they are known when the
    /// clause is given to the voice.
    pub(super) fn pauses_in(&self, id: u32) -> Vec<Pause> {
        let Some(index) = self.clauses.iter().position(|clause| clause.id == id) else {
            return Vec::new();
        };
        let start = self.clauses[index].start;
        let mut pauses: Vec<Pause> = Vec::new();
        let mut last_sound_at = None;
        for tag in &self.kept {
            if self.place_of(tag) != TagPlace::Clause(index) {
                continue;
            }
            let place = tag.placed.offset.saturating_sub(start);
            if let OfferedTag::System(SystemTag::Pause { ms }) = tag.offered {
                pauses.push(Pause {
                    follows_sound: last_sound_at == Some(place),
                    ..Pause::new(place, ms)
                });
            } else if let Some(expression) = VoiceExpression::of_tag(&tag.placed.tag.name) {
                // Only a sound comes before the pause. A way of saying the words is not
                // heard until the words are, so the pause can still lead the clause.
                if !expression.holds_for_the_sentence() {
                    last_sound_at = Some(place);
                }
                for pause in &mut pauses {
                    if pause.place == place {
                        pause
                            .before
                            .get_or_insert(PlacedExpression { place, expression });
                    }
                }
            }
        }
        pauses
    }

    /// What the voice does in a clause besides saying the words, in the order of the text.
    /// A way of saying the words goes on into the clauses after it, until the sentence ends.
    pub fn expressions_in(&self, id: u32) -> Vec<PlacedExpression> {
        let Some(index) = self.clauses.iter().position(|clause| clause.id == id) else {
            return Vec::new();
        };
        let start = self.clauses[index].start;
        let mut carried = None;
        let mut placed = Vec::new();
        for (tag_index, tag) in self.kept.iter().enumerate() {
            if matches!(tag.offered, OfferedTag::System(_)) || self.is_over_limit(tag_index) {
                continue;
            }
            let Some(expression) = VoiceExpression::of_tag(&tag.placed.tag.name) else {
                continue;
            };
            let offset = tag.placed.offset;
            match self.place_of(tag) {
                TagPlace::Clause(at) if at == index => placed.push(PlacedExpression {
                    place: offset.saturating_sub(start),
                    expression,
                }),
                TagPlace::Clause(at) if at < index && expression.holds_for_the_sentence() => {
                    carried =
                        (!ends_a_sentence(&self.text[offset..start])).then_some(PlacedExpression {
                            place: 0,
                            expression,
                        });
                }
                _ => {}
            }
        }
        // Another way of saying the words, right at the start, takes its place.
        let is_replaced = placed
            .iter()
            .any(|one| one.place == 0 && one.expression.holds_for_the_sentence());
        if let Some(carried) = carried.filter(|_| !is_replaced) {
            placed.insert(0, carried);
        }
        placed
    }

    /// The voice is done. Gives the character tags and pauses that come after the answer.
    pub fn take_after_speech(&mut self) -> Vec<KeptTag> {
        self.take_where(|ledger, tag| {
            !tag.is_listen_or_end() && ledger.place_of(tag) == TagPlace::AfterAnswer
        })
    }

    /// The voice is done. Gives the tags that never got a moment: their clause was not
    /// found in the text, or never got its last chunk.
    pub fn take_never_placed(&mut self) -> Vec<KeptTag> {
        self.take_where(|_, tag| !tag.is_listen_or_end())
    }

    /// The text has ended. Gives the `listen` and `end` tags, for after the answer.
    pub fn take_listen_and_end(&mut self) -> Vec<KeptTag> {
        self.take_where(|_, tag| tag.is_listen_or_end())
    }

    /// Settle the unsettled tags that pass a test, and give them.
    fn take_where(&mut self, wanted: impl Fn(&Self, &KeptTag) -> bool) -> Vec<KeptTag> {
        let chosen: Vec<usize> = (0..self.kept.len())
            .filter(|&index| !self.kept[index].settled && wanted(self, &self.kept[index]))
            .collect();
        chosen
            .into_iter()
            .map(|index| {
                self.kept[index].settled = true;
                self.kept[index].clone()
            })
            .collect()
    }

    /// Whether the history keeps the tag at `index` of `kept`, when the first `length`
    /// bytes were heard and `whole` says the answer was completed.
    fn history_keeps(&self, index: usize, length: usize, whole: bool) -> bool {
        let tag = &self.kept[index];
        match self.place_of(tag) {
            TagPlace::AfterAnswer => whole,
            TagPlace::Clause(clause) => {
                !self.clauses[clause].silent
                    && tag.placed.offset < length
                    && !self.is_over_limit(index)
            }
            TagPlace::Unplaced => tag.placed.offset < length,
        }
    }

    /// Where the clauses without sound stand, as byte ranges, widened over the whitespace
    /// that follows each, so that skipping them leaves no double space.
    fn skipped_ranges(&self) -> Vec<Range<usize>> {
        self.clauses
            .iter()
            .filter(|clause| clause.silent)
            .map(|clause| {
                let after = &self.text[clause.end..];
                clause.start..clause.end + (after.len() - after.trim_start().len())
            })
            .collect()
    }

    /// Add the text from `from` to `to`, leaving out the clauses without sound.
    fn push_heard(&self, out: &mut String, from: usize, to: usize, skipped: &[Range<usize>]) {
        let mut position = from;
        for range in skipped {
            if range.end <= position || range.start >= to {
                continue;
            }
            if range.start > position {
                out.push_str(&self.text[position..range.start]);
            }
            position = range.end.min(to).max(position);
        }
        if position < to {
            out.push_str(&self.text[position..to]);
        }
    }

    /// The text for the model's history: the first `length` bytes of the answer text as
    /// they were heard, without the clauses that got no sound, and with the tags the
    /// history keeps put back where they stood. `whole` is true when the answer was
    /// completed, not interrupted.
    pub fn text_with_tags_up_to(&self, length: usize, whole: bool) -> String {
        let length = length.min(self.text.len());
        let skipped = self.skipped_ranges();
        let mut out = String::new();
        let mut position = 0;
        for (index, tag) in self.kept.iter().enumerate() {
            if !self.history_keeps(index, length, whole) {
                continue;
            }
            let offset = tag.placed.offset.clamp(position, length.max(position));
            self.push_heard(&mut out, position, offset, &skipped);
            if offset >= length {
                trim_before_cut(&mut out, length, &skipped);
            }
            position = offset;
            match &tag.placed.tag.value {
                Some(value) => out.push_str(&format!("[[{}:{value}]]", tag.placed.tag.name)),
                None => out.push_str(&format!("[[{}]]", tag.placed.tag.name)),
            }
        }
        self.push_heard(&mut out, position, length, &skipped);
        trim_before_cut(&mut out, length, &skipped);
        // A clause without sound at the start leaves the space after its tag behind.
        out.trim_start().to_owned()
    }
}

/// Whether a sentence ends somewhere in the text: a line that ends, or a word with a full
/// stop, a question mark or an exclamation mark after it. Those of Chinese and Japanese have
/// no space behind them.
fn ends_a_sentence(text: &str) -> bool {
    text.contains(['\n', '。', '！', '？'])
        || text.split_whitespace().any(|word| {
            word.trim_end_matches(['"', '\'', ')', '”', '’'])
                .ends_with(['.', '!', '?', '…'])
        })
}

/// A clause without sound at the cut leaves the space before it behind: remove it.
fn trim_before_cut(out: &mut String, length: usize, skipped: &[Range<usize>]) {
    if skipped
        .iter()
        .any(|range| range.start < length && range.end >= length)
    {
        out.truncate(out.trim_end().len());
    }
}

#[cfg(test)]
mod tests {
    use heem_core::character::{TagOffer, strip_tags};

    use super::*;

    #[test]
    fn only_a_sound_before_a_pause_keeps_it_from_leading_the_clause() {
        let offer = TagOffer::new(true, None).with_voice_expressions();
        for (reply, leads) in [
            ("[[sad]][[pause:500]]Oh.", true),
            ("[[laugh]][[pause:500]]Oh.", false),
        ] {
            let (text, tags) = strip_tags(reply);
            let mut ledger = AnswerTags::default();
            ledger.push_text(&text);
            for placed in tags {
                let offered = offer.check(&placed.tag).unwrap();
                ledger.keep(placed, offered);
            }
            ledger.note_clause(0, "Oh.");
            assert_eq!(ledger.pauses_in(0)[0].is_lead(), leads, "{reply}");
        }
    }
}
