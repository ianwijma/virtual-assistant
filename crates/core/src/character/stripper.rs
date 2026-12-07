//! Cutting reply tags out of text, also while the text is still arriving.

/// The longest a tag's inside may be, in bytes: `name` or `name:value`.
const MAX_TAG_BYTES: usize = 64;

/// A tag from a reply, such as `[[smile]]` or `[[pause:500]]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplyTag {
    /// The tag's name: lowercase letters, digits and `-`.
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
/// resolves. When a tag has white space on both sides, one of the two is dropped.
#[derive(Debug, Default)]
pub struct TagStripper {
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
                        result.tags.push(PlacedTag {
                            offset: self.emitted,
                            tag,
                        });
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
        result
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
        if let Some(last) = text.chars().last() {
            self.last_was_space = last.is_whitespace();
            self.emitted += text.len();
            result.text.push_str(text);
        }
    }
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

/// Read the inside of a tag, or `None` when it is not one.
fn parse_tag(inside: &str) -> Option<ReplyTag> {
    let (name, value) = match inside.split_once(':') {
        Some((name, value)) => (name, Some(value.to_owned())),
        None => (inside, None),
    };
    let valid = !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    valid.then(|| ReplyTag {
        name: name.to_owned(),
        value,
    })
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
        let (text, tags) = strip_tags("a [[pause:500]] b [[Not A Tag]] c [[open");
        assert_eq!(text, "a b [[Not A Tag]] c ");
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].tag.value.as_deref(), Some("500"));
        assert_eq!(tags[0].offset, 2);
    }
}
