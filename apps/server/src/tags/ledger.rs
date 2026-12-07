//! What is known of the tags of one answer, shared by the wrappers.

use heem_core::character::{OfferedTag, PlacedTag, SystemTag};

/// A tag that passed the check, and whether the device has been told of it.
#[derive(Clone, Debug)]
pub struct KeptTag {
    /// The tag and where it stood in the stripped text.
    pub placed: PlacedTag,
    /// What the check made of it.
    pub offered: OfferedTag,
    /// The device has been sent this tag.
    pub sent: bool,
    /// The tag was taken out after the check (over the limit for its clause): the device
    /// never gets it, and the history does not keep it.
    pub dropped: bool,
}

impl KeptTag {
    /// A tag that belongs to the speech: a character tag or a pause.
    fn is_spoken_kind(&self) -> bool {
        matches!(
            self.offered,
            OfferedTag::Character | OfferedTag::System(SystemTag::Pause { .. })
        )
    }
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
    /// The tags that were kept.
    kept: Vec<KeptTag>,
    /// The clauses the voice was given.
    clauses: Vec<ClauseSpan>,
    /// Where in `text` the next clause is looked for.
    cursor: usize,
}

/// The tags that belong to one clause, and those over the limit.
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
            sent: false,
            dropped: false,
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

    /// The clause got no sound: it is never played.
    pub fn mark_silent(&mut self, id: u32) {
        for clause in self.clauses.iter_mut().filter(|clause| clause.id == id) {
            clause.silent = true;
        }
    }

    /// Where the clauses without sound stand in the text, as byte ranges.
    pub fn silent_ranges(&self) -> Vec<std::ops::Range<usize>> {
        self.clauses
            .iter()
            .filter(|clause| clause.silent)
            .map(|clause| clause.start..clause.end)
            .collect()
    }

    /// Where a clause stands.
    pub fn clause(&self, id: u32) -> Option<ClauseSpan> {
        self.clauses.iter().find(|clause| clause.id == id).cloned()
    }

    /// Take the tags of a clause that have not been sent: those standing before its end.
    /// At most `limit` character tags are kept; the rest are handed back as over the limit.
    pub fn take_for_clause(&mut self, clause_end: usize, limit: usize) -> ClauseTags {
        let mut taken = ClauseTags::default();
        let mut characters = 0;
        for tag in &mut self.kept {
            if tag.sent || !tag.is_spoken_kind() || tag.placed.offset >= clause_end {
                continue;
            }
            tag.sent = true;
            if tag.offered == OfferedTag::Character {
                characters += 1;
                if characters > limit {
                    tag.dropped = true;
                    taken.over_limit.push(tag.clone());
                    continue;
                }
            }
            taken.fire.push(tag.clone());
        }
        taken
    }

    /// The voice is done. Take the spoken-kind tags that stand at the end of the reply, to
    /// fire after the answer. Those of a clause that never got its last chunk are dropped.
    pub fn take_leftover(&mut self) -> Vec<KeptTag> {
        // Trailing whitespace after a tag is not speech.
        let end = self.text.trim_end().len();
        let at_end = self.take_where(|tag| tag.is_spoken_kind() && tag.placed.offset >= end);
        for tag in &mut self.kept {
            tag.sent |= tag.is_spoken_kind();
        }
        at_end
    }

    /// Take the `listen` and `end` tags not yet sent.
    pub fn take_listen_and_end(&mut self) -> Vec<KeptTag> {
        self.take_where(|tag| {
            matches!(
                tag.offered,
                OfferedTag::System(SystemTag::Listen | SystemTag::End)
            )
        })
    }

    /// Take the unsent tags that pass a test.
    fn take_where(&mut self, wanted: impl Fn(&KeptTag) -> bool) -> Vec<KeptTag> {
        let mut taken = Vec::new();
        for tag in &mut self.kept {
            if !tag.sent && wanted(tag) {
                tag.sent = true;
                taken.push(tag.clone());
            }
        }
        taken
    }

    /// Where the clauses without sound stand, as byte ranges, widened over the whitespace
    /// that follows each, so that skipping them leaves no double space.
    fn skipped_ranges(&self) -> Vec<std::ops::Range<usize>> {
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
    fn push_heard(
        &self,
        out: &mut String,
        from: usize,
        to: usize,
        skipped: &[std::ops::Range<usize>],
    ) {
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

    /// The answer text that was heard, with the tags that were kept put back where they
    /// stood.
    pub fn text_with_tags(&self) -> String {
        self.text_with_tags_up_to(self.text.len(), true)
    }

    /// The first `length` bytes of the answer text as it was heard: the clauses without
    /// sound are left out, and so are the tags the device never got (refused, over the
    /// limit) and those of a clause without sound. The tags of the end of the reply (and
    /// `listen` and `end`) come only when `whole` is true: the answer was completed, not
    /// interrupted.
    pub fn text_with_tags_up_to(&self, length: usize, whole: bool) -> String {
        let length = length.min(self.text.len());
        let skipped = self.skipped_ranges();
        let silent = self.silent_ranges();
        let mut out = String::new();
        let mut position = 0;
        for tag in &self.kept {
            let offset = tag.placed.offset.min(self.text.len());
            // A tag exactly at the cut stands before the unheard text, unless nothing is cut.
            if tag.dropped || !(offset < length || whole) {
                continue;
            }
            // The tags of a clause that got no sound were never heard.
            if tag.is_spoken_kind() && silent.iter().any(|range| range.contains(&offset)) {
                continue;
            }
            let offset = offset.max(position);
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
        out
    }
}

/// A clause without sound at the cut leaves the space before it behind: remove it, unless
/// before the tags of the end are written.
fn trim_before_cut(out: &mut String, length: usize, skipped: &[std::ops::Range<usize>]) {
    if skipped
        .iter()
        .any(|range| range.start < length && range.end >= length)
    {
        out.truncate(out.trim_end().len());
    }
}
