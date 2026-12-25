//! The first-run set-up of the server: making the default assistant.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use heem_core::ports::PortError;

use crate::assistants::{
    Assistant, AssistantFigure, AssistantStore, AssistantWakePhrase, Guarded, NewAssistant,
};

/// The figure of the default assistant, as the shipped figures name it.
pub const DEFAULT_FIGURE_ID: &str = "butterfly";

/// What the admin chose for the default assistant at the end of set-up.
#[derive(Clone, Debug)]
pub struct DefaultAssistantChoice {
    /// The name of the assistant.
    pub assistant_name: String,
    /// The language it speaks, for example `en`.
    pub language: String,
    /// The AI provider, for example `openrouter`.
    pub provider_name: String,
    /// The model at that provider.
    pub model_name: String,
}

/// Whether an assistant with this name can be woken by it. The wake phrase is
/// matched on letters and digits, so without any of them only "Hey" is left.
pub fn can_be_called(assistant_name: &str) -> bool {
    assistant_name.chars().any(char::is_alphanumeric)
}

/// Held across the existence check and the insert, so two saves cannot both
/// make an assistant.
static MAKE_DEFAULT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Make the default household assistant: it serves guests, has every module,
/// is on every device, has the butterfly as its figure and wakes to "Hey" plus
/// its name.
///
/// When the store already holds a household assistant (one without an owner),
/// no second one is made: that one gets the chosen AI provider and model, and
/// keeps everything else it is set to.
pub fn make_default_assistant(
    store: &AssistantStore,
    choice: DefaultAssistantChoice,
) -> Result<Assistant, PortError> {
    let _guard = MAKE_DEFAULT_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(existing) = store
        .list()?
        .into_iter()
        .find(|assistant| assistant.owner.is_none())
    {
        let changed = store.update_merging(
            &existing.id,
            None,
            |stored| {
                let mut new = NewAssistant::from(stored.clone());
                new.provider_name = choice.provider_name;
                new.model_name = choice.model_name;
                new
            },
            |_, _| Ok(()),
        )?;
        return match changed {
            Guarded::Done(assistant) => Ok(assistant),
            Guarded::NotFound | Guarded::NotOwned => Err(PortError::other(
                "the default assistant was removed during the save",
            )),
        };
    }
    let wake_phrase = AssistantWakePhrase {
        phrase: format!("Hey {}", choice.assistant_name.trim()),
        other_spellings: Vec::new(),
    };
    let mut new = NewAssistant::default_household(
        choice.assistant_name,
        choice.provider_name,
        choice.model_name,
    );
    new.language = choice.language;
    new.wake_phrases = vec![wake_phrase];
    new.figure = Some(AssistantFigure {
        figure_id: DEFAULT_FIGURE_ID.to_string(),
        choices: BTreeMap::new(),
    });
    store.create(new)
}
