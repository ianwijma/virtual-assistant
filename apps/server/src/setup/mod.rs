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

/// Held across the existence check and the insert, so two saves cannot both
/// make an assistant.
static MAKE_DEFAULT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Make the default household assistant: it serves guests, has every module
/// and is on every device. Making it again is harmless: when the store already
/// holds a household assistant (one without an owner), that one is returned and
/// nothing is made.
///
/// A second save does not change the provider yet: `AssistantStore` has no
/// update, which needs a separate pull request. The record has no figure field
/// either, so the butterfly is not stored; that is a separate pull request too.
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
