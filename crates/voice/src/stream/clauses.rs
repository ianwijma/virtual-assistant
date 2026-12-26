use heem_core::ports::text_to_speech::Clause;

/// Cuts streamed answer text into clauses for the voice.
///
/// A clause ends after `,` `.` `!` `?` `;` or `:` followed by whitespace, or at
/// a newline. Chinese and Japanese put no space between sentences: there a
/// clause ends after `。` `！` or `？`, unless a closing quote follows. Clause
/// ids count from 0 for each answer, so use one splitter per answer.
#[derive(Debug, Default)]
pub struct ClauseSplitter {
    buffer: String,
    next_id: u32,
}

impl ClauseSplitter {
    /// A splitter for a new answer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add the next piece of text. Gives back the clauses that are complete.
    pub fn push(&mut self, piece: &str) -> Vec<Clause> {
        self.buffer.push_str(piece);
        let mut clauses = Vec::new();
        while let Some(end) = self.cut_point() {
            let rest = self.buffer.split_off(end);
            let text = std::mem::replace(&mut self.buffer, rest);
            clauses.extend(self.clause_from(&text));
        }
        clauses
    }

    /// The answer is over. Gives back the rest, if there is any.
    pub fn finish(&mut self) -> Option<Clause> {
        let text = std::mem::take(&mut self.buffer);
        self.clause_from(&text)
    }

    fn cut_point(&self) -> Option<usize> {
        let mut chars = self.buffer.char_indices().peekable();
        while let Some((index, character)) = chars.next() {
            if character == '\n' {
                return Some(index + 1);
            }
            let ends_clause = matches!(character, ',' | '.' | '!' | '?' | ';' | ':');
            let Some((next_index, next)) = chars.peek().copied() else {
                break;
            };
            if ends_clause && next.is_whitespace() {
                return Some(index + 1);
            }
            let closes = matches!(next, '」' | '』' | '）' | '”' | '’' | '。' | '！' | '？');
            if matches!(character, '。' | '！' | '？') && !closes {
                return Some(next_index);
            }
        }
        None
    }

    fn clause_from(&mut self, text: &str) -> Option<Clause> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let id = self.next_id;
        self.next_id += 1;
        Some(Clause {
            id,
            text: text.to_owned(),
        })
    }
}
