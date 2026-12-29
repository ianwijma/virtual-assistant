//! The two catalogues a composed card is written in, and what the model is told
//! about them.

use std::sync::Arc;

use a2ui_express::compile::Compiler;
use a2ui_express::prompt::{PromptOptions, PromptStyle, generate_prompt};
use a2ui_express::schema::Catalog;

use super::draft::CardDraft;

pub(super) const BASIC_CATALOGUE: &str = include_str!("catalogue/basic.json");
pub(super) const CARDS_CATALOGUE: &str = include_str!("catalogue/cards.json");

/// What the crate says about the surrounding tags. Here the text is the
/// argument of a tool, so it has none.
const TAGS_RULE: &str = "IMPORTANT: You MUST always surround the entire A2UI Express block with \
the literal sentinel tags `<a2ui>` and `</a2ui>` (always include both the opening and closing \
tags; do NOT wrap the tags in backticks or replace the opening tag with a markdown code fence \
such as ```a2ui).";

const NO_TAGS_RULE: &str = "Put only the Express lines in the screen_text argument: no <a2ui> \
tags, no code fence and no surface() line. Give each statement its own line.";

const INTRODUCTION: &str = "Show a card in the chat on the person's screen: a choice, a form, a \
picture or a summary. Use one without being asked for a list, a comparison, steps, or three or \
more facts, and say one short line next to it. A button with Event(...) sends the person's answer back to you, with what \
they entered. A card on which they choose or enter something always needs one; when you leave it \
out, a Done button with the event `done` is added. The words you say are the spoken form of the card.";

/// The catalogues, loaded once.
pub(super) struct Catalogues {
    pub(super) compiler: Compiler,
    /// The description of the tool that shows a card.
    pub(super) description: String,
}

impl Catalogues {
    pub(super) fn load() -> Result<Self, String> {
        let load = |text| Catalog::from_json_str(text).map_err(|error| error.to_string());
        let compiler = Compiler::new(vec![load(BASIC_CATALOGUE)?, load(CARDS_CATALOGUE)?], None)
            .map_err(|error| error.to_string())?;
        let options = PromptOptions {
            allowed_messages: Some(vec![
                "createSurface".to_string(),
                "updateDataModel".to_string(),
            ]),
            style: PromptStyle::Compact,
            ..PromptOptions::default()
        };
        let prompt =
            generate_prompt(compiler.catalogs(), &options).map_err(|error| error.to_string())?;
        // The examples are checked like any card, so the catalogues are needed
        // before there is a description.
        let checker = Arc::new(Self {
            compiler: compiler.clone(),
            description: String::new(),
        });
        let prompt = without_refused_examples(&checker, &without_surfaces(&prompt));
        Ok(Self {
            compiler,
            description: format!("{INTRODUCTION}\n\n{prompt}"),
        })
    }
}

/// The card text of a paragraph that is an example.
pub(super) fn example_text(paragraph: &str) -> Option<&str> {
    Some(paragraph.split_once("```\n")?.1.split_once("\n```")?.0)
}

/// Leave out the examples of the basic catalogue that our own check refuses:
/// the model must not learn a card it cannot show.
fn without_refused_examples(catalogues: &Arc<Catalogues>, prompt: &str) -> String {
    prompt
        .split("\n\n")
        .filter(|paragraph| {
            example_text(paragraph).is_none_or(|text| {
                let mut draft = CardDraft::new(catalogues.clone());
                draft.push_text(text);
                draft.finish().is_ok()
            })
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The crate teaches tags and `surface()` lines, in a rule and in the examples
/// of the basic catalogue. A card has neither, so the model must not read of
/// them.
fn without_surfaces(prompt: &str) -> String {
    prompt
        .replace(TAGS_RULE, NO_TAGS_RULE)
        .split("\n\n")
        .filter(|paragraph| !paragraph.contains("Surface targeting:"))
        .collect::<Vec<_>>()
        .join("\n\n")
        .replace(
            "A surface has no catalog of its own: do not name a catalog on a `surface` line. ",
            "",
        )
        .replace("<a2ui>\n", "")
        .replace("\n</a2ui>", "")
        .replace("surface(\"main\")\n", "")
}
