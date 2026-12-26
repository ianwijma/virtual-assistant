//! The bounds a card's text must keep before the compiler sees it.
//!
//! The text comes from a model, so it may be anything. The compiler has no
//! bounds of its own where it matters: it reads nested brackets by recursion,
//! it writes a variable's value out wherever the variable is named, and it
//! fills a list up to the index a data path names. Each of these could end the
//! server or take its memory, so each is bounded here.

use std::collections::HashMap;

use a2ui_express::schema::SymbolKind;
use a2ui_express::syntax::lexer::{TokenType, lex};
use a2ui_express::syntax::{self, Expr, ExprKind, Pos, StatementKind, Target};

use super::catalogue::Catalogues;

/// The largest card text.
pub(super) const TEXT_LIMIT: usize = 32 * 1024;
/// How many `(`, `[` and `{` a text may hold, inside strings or not. No count
/// of nesting can then be fooled, and no nesting can be deeper than this.
pub(super) const BRACKET_LIMIT: usize = 512;
const LINE_LIMIT: usize = 500;
/// How deep a value may nest once its variables are written out.
pub(super) const DEPTH_LIMIT: usize = 64;
/// How large all values together may be once their variables are written out.
pub(super) const WRITTEN_OUT_LIMIT: usize = 256 * 1024;
const PATH_SEGMENT_LIMIT: usize = 8;
const PATH_INDEX_LIMIT: usize = 99;
/// What one value costs on top of its text.
const VALUE_COST: usize = 16;

/// The bounds that can be told from the characters alone.
pub(super) fn check_characters(text: &str) -> Result<(), String> {
    if text.len() > TEXT_LIMIT {
        return Err("The card is larger than 32 KB. Make it smaller.".to_string());
    }
    let brackets = text.bytes().filter(|b| matches!(b, b'(' | b'[' | b'{'));
    if brackets.count() > BRACKET_LIMIT {
        return Err("The card holds too many brackets. Make it smaller.".to_string());
    }
    if text.bytes().filter(|b| *b == b'\n').count() > LINE_LIMIT {
        return Err("The card holds too many lines. Make it smaller.".to_string());
    }
    if text.trim_start().starts_with('`') {
        return Err(NO_WRAPPER.to_string());
    }
    Ok(())
}

const NO_WRAPPER: &str = "Write the Express lines only, with no tags and no code fence.";

/// No `<a2ui>` tags around the card. Inside a string they are the card's own
/// words. It takes the whole text, as half a string cannot be told from a tag.
pub(super) fn check_wrapper(text: &str) -> Result<(), String> {
    let has_tag = |text: &[u8]| {
        text.windows(5)
            .any(|w| w.eq_ignore_ascii_case(b"<a2ui") || w.eq_ignore_ascii_case(b"/a2ui"))
    };
    if !has_tag(text.as_bytes()) {
        return Ok(());
    }
    let mut outside_strings = text.as_bytes().to_vec();
    for token in lex(text, Pos::START).tokens {
        if matches!(
            token.ty,
            TokenType::StandardString
                | TokenType::TripleString
                | TokenType::RawString
                | TokenType::RawTripleString
        ) {
            outside_strings[token.span.start.offset..token.span.end.offset].fill(b' ');
        }
    }
    if has_tag(&outside_strings) {
        return Err(NO_WRAPPER.to_string());
    }
    Ok(())
}

/// All bounds, and the rule that a card is assignments only: no `surface`, no
/// `deleteSurface` and no standalone call. `text` may end mid statement.
pub(super) fn check_text(catalogues: &Catalogues, text: &str) -> Result<(), String> {
    check_characters(text)?;
    let parsed = syntax::parse(text);
    // A statement that is not finished yet parses as other things, so what a
    // statement is counts only when all of the text parses. The compiler
    // refuses a text that does not.
    let complete = parsed.errors.is_empty();
    let mut variables = HashMap::new();
    let mut values = Vec::new();
    let mut spent = 0usize;
    for statement in &parsed.program.statements {
        match &statement.kind {
            StatementKind::Assign { target, value } => {
                match target {
                    Target::Variable { name, .. } => {
                        variables.insert(name.as_str(), value);
                    }
                    Target::Path { path, .. } => {
                        spent = spent.saturating_add(path_cost(path)?);
                    }
                }
                values.push(value);
            }
            StatementKind::Expr(_) if complete => {
                return Err("A card is made of assignments only: no surface(), no \
                            deleteSurface() and no call on a line of its own."
                    .to_string());
            }
            StatementKind::Expr(_) => {}
        }
    }
    let mut measure = Measure {
        catalogues,
        variables,
        sizes: HashMap::new(),
    };
    for value in values {
        let (size, _) = measure.value(value, 0)?;
        spent = spent.saturating_add(size);
        if spent > WRITTEN_OUT_LIMIT {
            return Err(too_large());
        }
    }
    Ok(())
}

fn too_large() -> String {
    "The card is too large once its variables are written out.".to_string()
}

fn too_deep() -> String {
    "A value refers to itself or is nested too deep.".to_string()
}

/// The steps of a data path. Every `/` after the first one is a step, also
/// with nothing between two: the compiler makes a map of each.
pub(super) fn path_segments(path: &str) -> Result<Vec<&str>, String> {
    let path = path.strip_prefix('/').unwrap_or(path);
    if path.is_empty() {
        return Ok(Vec::new());
    }
    let segments: Vec<&str> = path.split('/').take(PATH_SEGMENT_LIMIT + 1).collect();
    if segments.len() > PATH_SEGMENT_LIMIT {
        return Err("A data path is too long.".to_string());
    }
    Ok(segments)
}

/// What the maps and lists on the way of an assigned data path cost.
fn path_cost(path: &str) -> Result<usize, String> {
    let segments = path_segments(path)?;
    let mut cost = VALUE_COST * segments.len();
    for segment in segments {
        if segment.bytes().all(|b| b.is_ascii_digit()) {
            let index = segment.parse::<usize>().unwrap_or(usize::MAX);
            if index > PATH_INDEX_LIMIT {
                return Err("A list index in a data path is too large.".to_string());
            }
            cost += VALUE_COST * index;
        }
    }
    Ok(cost)
}

struct Measure<'a> {
    catalogues: &'a Catalogues,
    variables: HashMap<&'a str, &'a Expr>,
    /// The size and height of each variable measured so far.
    sizes: HashMap<&'a str, (usize, usize)>,
}

impl<'a> Measure<'a> {
    /// The size and height of a value once its variables are written out.
    fn value(&mut self, value: &'a Expr, depth: usize) -> Result<(usize, usize), String> {
        if depth > DEPTH_LIMIT {
            return Err(too_deep());
        }
        let mut size = VALUE_COST;
        let mut height = 1;
        let mut children: Vec<&'a Expr> = Vec::new();
        match &value.kind {
            ExprKind::String(text) => size += text.len(),
            ExprKind::Path(path) => {
                path_segments(path)?;
                size += path.len();
            }
            ExprKind::List(items) => children.extend(items),
            ExprKind::Map(entries) => {
                // A map can be a binding or a list's template written out.
                let template = entries.iter().any(|entry| entry.key == "componentId");
                for entry in entries {
                    if let ExprKind::String(path) = &entry.value.kind
                        && (entry.key == "@path" || (template && entry.key == "path"))
                    {
                        path_segments(path)?;
                    }
                    size = size.saturating_add(entry.key.len());
                    children.push(&entry.value);
                }
            }
            ExprKind::Call(call) => children.extend(call.args.iter().map(|arg| &arg.value)),
            ExprKind::Check { args, .. } => children.extend(args),
            ExprKind::Variable(name) => {
                let Some((&name, &definition)) = self.variables.get_key_value(name.as_str()) else {
                    return Ok((size + name.len(), 1));
                };
                // A component is named by its id wherever it is used.
                if self.is_component(definition) {
                    return Ok((size + name.len(), 1));
                }
                let measured = match self.sizes.get(name) {
                    Some(measured) => *measured,
                    None => {
                        let measured = self.value(definition, depth + 1)?;
                        self.sizes.insert(name, measured);
                        measured
                    }
                };
                // Following a variable is a level too: the compiler follows
                // a chain of them by recursion.
                let height = measured.1 + 1;
                if depth + height > DEPTH_LIMIT {
                    return Err(too_deep());
                }
                return Ok((measured.0, height));
            }
            _ => {}
        }
        for child in children {
            let (child_size, child_height) = self.value(child, depth + 1)?;
            size = size.saturating_add(child_size);
            height = height.max(child_height + 1);
            if size > WRITTEN_OUT_LIMIT {
                return Err(too_large());
            }
        }
        Ok((size, height))
    }

    fn is_component(&self, definition: &Expr) -> bool {
        let ExprKind::Call(call) = &definition.kind else {
            return false;
        };
        !self
            .catalogues
            .compiler
            .catalogs()
            .catalogs_defining(SymbolKind::Component, &call.name)
            .is_empty()
    }
}
