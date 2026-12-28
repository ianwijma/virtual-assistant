//! Cutting reply tags out of text, also while the text is still arriving.

/// The longest a tag's inside may be, in bytes: `name` or `name:value`.
const MAX_TAG_BYTES: usize = 64;

/// A tag from a reply, such as `[[smile]]` or `[[pause:500]]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplyTag {
    /// The tag's name, in lowercase and with `-` between its words.
    pub name: String,
    /// The value after the colon, when there is one.
    pub value: Option<String>,
}

/// A tag, and where it stood in the stripped text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacedTag {
    /// The byte offset in the whole stripped answer text, counted across pushes. For
    /// `a [[smile]] b` the text is `a b`, and the offset is 2: where `b` begins.
    pub offset: usize,
    /// The tag.
    pub tag: ReplyTag,
}

/// What a push or a finish gives back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StrippedPiece {
    /// Text that is now certain, with the tags cut out.
    pub text: String,
    /// The tags found in this step.
    pub tags: Vec<PlacedTag>,
}

/// Cuts `[[name]]` and `[[name:value]]` out of text that arrives in pieces.
///
/// Anything between `[[` and `]]` that is not a valid tag, and a `[[` with no `]]` within
/// 64 bytes, is plain text. A possible tag at the end of a piece is held back until it
/// resolves. When a tag has white space on both sides, one of the two is dropped. When
/// punctuation follows a tag, the space before the tag is dropped too: `funny [[smile]].`
/// is `funny.`. For that, a space at the end of a piece is held back until more text
/// comes, with the tags after it. After punctuation it is not held, so that a finished
/// clause is spoken at once.
#[derive(Debug, Default)]
pub struct TagStripper {
    /// A space is held back: it comes after the text given out so far.
    held_space: bool,
    /// The tags cut out right after the held space.
    waiting: Vec<ReplyTag>,
    /// Text held back: a possible start of a tag.
    held: String,
    /// Bytes of stripped text given out so far, in all pushes.
    emitted: usize,
    /// The last text given out ended in white space.
    last_was_space: bool,
    /// A tag was cut right after white space: skip one white space char that follows.
    skip_next_space: bool,
}

impl TagStripper {
    /// A stripper at the start of an answer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Give the next piece of text.
    pub fn push(&mut self, piece: &str) -> StrippedPiece {
        let mut buffer = std::mem::take(&mut self.held);
        buffer.push_str(piece);
        let mut result = StrippedPiece::default();
        let mut at = 0;
        while at < buffer.len() {
            let Some(found) = buffer[at..].find('[') else {
                self.emit(&buffer[at..], &mut result);
                break;
            };
            let start = at + found;
            self.emit(&buffer[at..start], &mut result);
            at = start;
            let rest = &buffer[start..];
            if rest == "[" {
                self.held = rest.to_owned();
                return result;
            }
            if !rest.starts_with("[[") {
                self.emit("[", &mut result);
                at += 1;
                continue;
            }
            let inside = &rest[2..];
            match inside.find("]]") {
                Some(length) if length <= MAX_TAG_BYTES => {
                    if let Some(tag) = parse_tag(&inside[..length]) {
                        if self.held_space {
                            self.waiting.push(tag);
                        } else {
                            result.tags.push(PlacedTag {
                                offset: self.emitted,
                                tag,
                            });
                        }
                        self.skip_next_space = self.last_was_space;
                        at = start + 2 + length + 2;
                    } else {
                        self.emit("[", &mut result);
                        at += 1;
                    }
                }
                None if inside.len() < MAX_TAG_BYTES + 2 => {
                    self.held = rest.to_owned();
                    return result;
                }
                _ => {
                    self.emit("[", &mut result);
                    at += 1;
                }
            }
        }
        result
    }

    /// The text has ended. A lone `[` is text; an unclosed `[[` is dropped, never spoken.
    pub fn finish(&mut self) -> StrippedPiece {
        let held = std::mem::take(&mut self.held);
        let mut result = StrippedPiece::default();
        if !held.starts_with("[[") {
            self.emit(&held, &mut result);
        }
        self.settle_space(true, &mut result);
        result
    }

    /// Give out the held space, or drop it, and then the tags that waited for it.
    fn settle_space(&mut self, keep: bool, result: &mut StrippedPiece) {
        if std::mem::take(&mut self.held_space) && keep {
            self.emitted += 1;
            result.text.push(' ');
        }
        for tag in self.waiting.drain(..) {
            result.tags.push(PlacedTag {
                offset: self.emitted,
                tag,
            });
        }
    }

    /// Give out text, keeping count.
    fn emit(&mut self, text: &str, result: &mut StrippedPiece) {
        let mut text = text;
        if text.is_empty() {
            return;
        }
        if std::mem::take(&mut self.skip_next_space)
            && let Some(first) = text.chars().next()
            && first.is_whitespace()
            && first != '\n'
            && first != '\r'
        {
            text = &text[first.len_utf8()..];
        }
        let (Some(first), Some(last)) = (text.chars().next(), text.chars().last()) else {
            return;
        };
        let after_tag = !self.waiting.is_empty();
        self.settle_space(!(after_tag && is_closing_mark(first)), result);
        self.last_was_space = last.is_whitespace();
        if let Some(words) = text.strip_suffix(' ')
            && !words.ends_with(is_closing_mark)
        {
            self.held_space = true;
            text = words;
        }
        self.emitted += text.len();
        result.text.push_str(text);
    }
}

/// A mark that stands right against the word before it.
fn is_closing_mark(mark: char) -> bool {
    matches!(mark, '.' | ',' | '!' | '?' | ';' | ':' | '…')
}

/// Cut the tags out of a whole text, such as a typed reply.
#[must_use]
pub fn strip_tags(text: &str) -> (String, Vec<PlacedTag>) {
    let mut stripper = TagStripper::new();
    let mut piece = stripper.push(text);
    let last = stripper.finish();
    piece.text.push_str(&last.text);
    piece.tags.extend(last.tags);
    (piece.text, piece.tags)
}

/// Read the inside of a tag, or `None` when it is not one. A model does not always write a
/// tag as it was told: `[[Clear throat]]` is `clear-throat`. Any words count, so that a tag
/// nobody knows is never spoken or shown either.
fn parse_tag(inside: &str) -> Option<ReplyTag> {
    let (name, value) = match inside.split_once(':') {
        Some((name, value)) => (name, Some(value.trim().to_owned())),
        None => (inside, None),
    };
    let name = name.trim();
    // A test in a shell command, such as `[[ -f notes ]]`.
    if name.starts_with('-') {
        return None;
    }
    // `[[laugh!]]` is `laugh`. `[[/whisper]]` keeps its mark: it is no second whisper.
    let name: String = name
        .chars()
        .filter(|character| !matches!(character, '!' | '.' | '\''))
        .map(|character| match character {
            ' ' | '_' => '-',
            other => other,
        })
        .flat_map(char::to_lowercase)
        .collect();
    let has_words = name.chars().any(char::is_alphabetic);
    let is_plain = name
        .chars()
        .all(|character| character.is_alphanumeric() || matches!(character, '-' | '/'));
    (has_words && is_plain).then_some(ReplyTag { name, value })
}

/// The text without anything that could be read as a tag: a space comes between brackets that
/// open together. For text of others, such as an email, before the model gets it: what the
/// model repeats of it is then no tag of its own. JSON stays the same JSON.
#[must_use]
pub fn without_tag_brackets(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last_opened = false;
    for character in text.chars() {
        let opens = character == '[';
        if opens && last_opened {
            out.push(' ');
        }
        out.push(character);
        last_opened = opens;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_split_over_three_pieces_is_cut_out() {
        let mut stripper = TagStripper::new();
        let mut text = String::new();
        let mut tags = Vec::new();
        for piece in ["Hi [", "[smi", "le]] there"] {
            let step = stripper.push(piece);
            text.push_str(&step.text);
            tags.extend(step.tags);
        }
        let last = stripper.finish();
        text.push_str(&last.text);
        assert_eq!(text, "Hi there");
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].offset, 3);
        assert_eq!(tags[0].tag.name, "smile");
        assert_eq!(&text[tags[0].offset..], "there");
    }

    #[test]
    fn no_space_is_left_before_punctuation_after_a_tag() {
        for pieces in [
            vec!["That is funny [[smile]]. Bye"],
            vec!["That is funny ", "[[smi", "le]]", ". ", "Bye"],
        ] {
            let mut stripper = TagStripper::new();
            let mut text = String::new();
            let mut tags = Vec::new();
            for piece in pieces {
                let step = stripper.push(piece);
                text.push_str(&step.text);
                tags.extend(step.tags);
            }
            text.push_str(&stripper.finish().text);
            assert_eq!(text, "That is funny. Bye");
            assert_eq!(tags.len(), 1);
            assert_eq!(&text[tags[0].offset..], ". Bye");
        }
        // Without a tag, a space before punctuation is the writer's own.
        assert_eq!(strip_tags("so ... yes").0, "so ... yes");
    }

    #[test]
    fn a_newline_after_a_tag_is_kept() {
        let (text, tags) = strip_tags("Hi [[smile]]\nthere");
        assert_eq!(text, "Hi \nthere");
        assert_eq!(tags.len(), 1);
    }

    #[test]
    fn an_empty_value_is_a_tag_with_that_value() {
        let (text, tags) = strip_tags("a [[pause:]] b");
        assert_eq!(text, "a b");
        assert_eq!(tags[0].tag.value.as_deref(), Some(""));
    }

    #[test]
    fn values_are_read_and_odd_brackets_are_text() {
        let (text, tags) = strip_tags("a [[pause:500]] b [[1, 2], [3]] c [[4]] d [[open");
        assert_eq!(text, "a b [[1, 2], [3]] c [[4]] d ");
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].tag.value.as_deref(), Some("500"));
        assert_eq!(tags[0].offset, 2);
    }

    #[test]
    fn a_tag_written_another_way_is_the_same_tag_and_an_unknown_one_is_cut_too() {
        let (text, tags) = strip_tags(
            "[[Whisper]]a [[breathe in]] b [[clear_throat]] c [[Pause: 500]] d [[Dürüm x]]",
        );
        assert_eq!(text, "a b c d ");
        let names: Vec<&str> = tags.iter().map(|placed| placed.tag.name.as_str()).collect();
        assert_eq!(
            names,
            ["whisper", "breathe-in", "clear-throat", "pause", "dürüm-x"]
        );
        assert_eq!(tags[3].tag.value.as_deref(), Some("500"));
    }

    #[test]
    fn a_tag_with_a_mark_is_cut_and_a_shell_command_is_kept() {
        let (text, tags) = strip_tags("[[laugh!]]So [[/whisper]]yes [[don't.]]no");
        assert_eq!(text, "So yes no");
        let names: Vec<&str> = tags.iter().map(|placed| placed.tag.name.as_str()).collect();
        assert_eq!(names, ["laugh", "/whisper", "dont"]);
        for command in ["if [[ -f notes ]]; then", "[[ $a == b ]]"] {
            assert_eq!(strip_tags(command).0, command);
        }
    }

    #[test]
    fn text_of_others_holds_no_tag() {
        let harmless = without_tag_brackets(r#"{"subject":"[[angry]] [[[x]]]","ids":[[1]]}"#);
        assert_eq!(
            harmless,
            r#"{"subject":"[ [angry]] [ [ [x]]]","ids":[ [1]]}"#
        );
        assert!(strip_tags(&harmless).1.is_empty());
    }
}
