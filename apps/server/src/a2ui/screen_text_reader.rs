//! Takes `screen_text` out of a tool's JSON arguments while they arrive in
//! pieces. It keeps no more than the text it gives out and a few bytes of
//! state, whatever the arguments hold.

/// The longest key it needs to tell apart from `screen_text`.
const KEY_LIMIT: usize = 16;

/// Which string the reader is in.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Text {
    #[default]
    None,
    Key,
    Wanted,
    Other,
}

#[derive(Clone, Copy, Default)]
enum Escape {
    #[default]
    None,
    Backslash,
    Unicode {
        value: u32,
        digits: u8,
    },
}

#[derive(Default)]
pub(super) struct ScreenTextReader {
    depth: u32,
    text: Text,
    escape: Escape,
    /// The first half of a `\uXXXX` pair.
    high_surrogate: Option<u32>,
    expects_key: bool,
    key: String,
    /// The value that comes next is `screen_text`'s.
    wanted: bool,
    /// The outermost object has ended.
    closed: bool,
}

impl ScreenTextReader {
    /// Whether the arguments ended: what comes next belongs to another call.
    pub(super) fn is_closed(&self) -> bool {
        self.closed
    }

    /// Read a piece and add what it holds of `screen_text` to `out`. It stops
    /// adding once `out` is longer than `limit`.
    pub(super) fn push(&mut self, piece: &str, out: &mut String, limit: usize) {
        for c in piece.chars() {
            if self.text == Text::None {
                self.between(c);
                continue;
            }
            match self.escape {
                Escape::None => match c {
                    '\\' => self.escape = Escape::Backslash,
                    '"' => {
                        self.flush_surrogate(out, limit);
                        if self.text == Text::Key {
                            self.wanted = self.key == "screen_text";
                        }
                        self.text = Text::None;
                    }
                    c => self.character(c, out, limit),
                },
                Escape::Backslash => {
                    self.escape = Escape::None;
                    match c {
                        'u' => {
                            self.escape = Escape::Unicode {
                                value: 0,
                                digits: 0,
                            };
                        }
                        'n' => self.character('\n', out, limit),
                        't' => self.character('\t', out, limit),
                        'r' => self.character('\r', out, limit),
                        'b' => self.character('\u{8}', out, limit),
                        'f' => self.character('\u{c}', out, limit),
                        c => self.character(c, out, limit),
                    }
                }
                Escape::Unicode { value, digits } => {
                    let value = value * 16 + c.to_digit(16).unwrap_or(0);
                    if digits < 3 {
                        self.escape = Escape::Unicode {
                            value,
                            digits: digits + 1,
                        };
                    } else {
                        self.escape = Escape::None;
                        self.code_unit(value, out, limit);
                    }
                }
            }
        }
    }

    fn between(&mut self, c: char) {
        match c {
            '"' => {
                self.text = match self.depth {
                    1 if self.expects_key => {
                        self.key.clear();
                        Text::Key
                    }
                    1 if self.wanted => Text::Wanted,
                    _ => Text::Other,
                };
            }
            '{' | '[' => {
                self.depth = self.depth.saturating_add(1);
                if self.depth == 1 {
                    self.expects_key = c == '{';
                }
            }
            '}' | ']' => {
                self.depth = self.depth.saturating_sub(1);
                self.closed |= self.depth == 0;
            }
            ':' if self.depth == 1 => self.expects_key = false,
            ',' if self.depth == 1 => {
                self.expects_key = true;
                self.wanted = false;
            }
            _ => {}
        }
    }

    fn code_unit(&mut self, unit: u32, out: &mut String, limit: usize) {
        match (self.high_surrogate.take(), unit) {
            (Some(high), 0xDC00..=0xDFFF) => {
                let point = 0x10000 + ((high - 0xD800) << 10) + (unit - 0xDC00);
                self.character(
                    char::from_u32(point).unwrap_or(char::REPLACEMENT_CHARACTER),
                    out,
                    limit,
                );
            }
            (held, unit) => {
                if held.is_some() {
                    self.character(char::REPLACEMENT_CHARACTER, out, limit);
                }
                if (0xD800..=0xDBFF).contains(&unit) {
                    self.high_surrogate = Some(unit);
                } else {
                    self.character(
                        char::from_u32(unit).unwrap_or(char::REPLACEMENT_CHARACTER),
                        out,
                        limit,
                    );
                }
            }
        }
    }

    fn flush_surrogate(&mut self, out: &mut String, limit: usize) {
        if self.high_surrogate.take().is_some() {
            self.character(char::REPLACEMENT_CHARACTER, out, limit);
        }
    }

    fn character(&mut self, c: char, out: &mut String, limit: usize) {
        if self.high_surrogate.is_some() {
            self.flush_surrogate(out, limit);
        }
        match self.text {
            Text::Key if self.key.len() <= KEY_LIMIT => self.key.push(c),
            Text::Wanted if out.len() <= limit => out.push(c),
            _ => {}
        }
    }
}
