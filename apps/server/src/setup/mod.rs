//! The first-run set-up of the server: making the default assistant.

#[cfg(test)]
mod tests;

use heem_core::ports::PortError;

use crate::assistants::{Assistant, AssistantStore, NewAssistant};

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

/// Make the default household assistant: it serves guests, has every module
/// and is on every device. Making it again is harmless: when the store already
/// holds a household assistant (one without an owner), that one is returned and
/// nothing is made.
pub fn make_default_assistant(
    store: &AssistantStore,
    choice: DefaultAssistantChoice,
) -> Result<Assistant, PortError> {
    if let Some(existing) = store
        .list()?
        .into_iter()
        .find(|assistant| assistant.owner.is_none())
    {
        return Ok(existing);
    }
    let mut new = NewAssistant::default_household(
        choice.assistant_name,
        choice.provider_name,
        choice.model_name,
    );
    new.language = choice.language;
    store.create(new)
}
