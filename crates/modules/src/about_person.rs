//! The tool `about_person.remember`: keep something about the person who talks, for
//! every assistant. The person sees it on their page "About you".

use std::sync::Arc;

use heem_core::ports::permission::Risk;
use heem_core::ports::tool::{MarkedTurnRule, Tool, ToolContext, ToolSpec};
use heem_core::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};
use heem_protocol::calendar_date::CalendarDate;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId};
use serde_json::{Value, json};

/// Something to keep about a person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThingToKeep {
    /// What the assistants call them.
    CalledName(String),
    /// Their birthday.
    Birthday(CalendarDate),
    /// Something they do not eat. It is added to what is known.
    FoodToAvoid(String),
    /// Anything else, as one sentence.
    Fact(String),
}

/// Keeps what the assistants know about people.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait AboutPersonKeeper: SendOutsideWasm + SyncOutsideWasm {
    /// Keep something about this person. `assistant` is the one they told it to, on
    /// `device`. An error says that it was not kept, for the model to tell.
    async fn keep(
        &self,
        person: &PersonId,
        assistant: &AssistantId,
        device: &DeviceId,
        thing: ThingToKeep,
    ) -> Result<(), PortError>;
}

/// The tool that keeps something about the person who talks.
pub fn tools(keeper: Arc<dyn AboutPersonKeeper>) -> Vec<Arc<dyn Tool>> {
    vec![Arc::new(RememberAboutPerson { keeper })]
}

struct RememberAboutPerson {
    keeper: Arc<dyn AboutPersonKeeper>,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for RememberAboutPerson {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "about_person.remember".to_string(),
            module: "about_person".to_string(),
            description: "Remember something lasting about the person you are talking to, so \
                that every assistant knows it from now on. Use it when they ask you to \
                remember something about themselves. When they tell you something lasting \
                that would help later, you may ask once, in one short sentence, whether you \
                shall remember it, and call this only after they said yes. Keep only what \
                they said themselves, never what you guess. Never keep a password, a code or \
                a number of a card. Something else to remember, such as a recipe or an idea, \
                is a note: use `lists.remember`. They see, change and remove what is kept on \
                the page \"About you\" of the admin panel."
                .to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "kind": {
                        "type": "string",
                        "enum": ["called_name", "birthday", "food_to_avoid", "fact"],
                        "description": "`called_name`: what they want to be called. \
                            `birthday`: their own birthday. `food_to_avoid`: something they \
                            do not eat, or an allergy. `fact`: anything else."
                    },
                    "text": {
                        "type": "string",
                        "description": "What to keep. The name alone, the birthday as \
                            YYYY-MM-DD, the food alone, or for a fact one short sentence as \
                            the person would write it, such as `I work from home on Mondays.`"
                    }
                },
                "required": ["kind", "text"]
            }),
            risk: Risk::Change,
            approval: None,
            touches_admin_matters: false,
        }
    }

    async fn call(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
        let Some(person) = &ctx.actor.person else {
            return Err(PortError::refused(
                "nothing is kept about somebody who is not known here",
            ));
        };
        let text = args["text"]
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .ok_or_else(|| PortError::other("the argument `text` is missing"))?
            .to_string();
        let thing = match args["kind"].as_str() {
            Some("called_name") => ThingToKeep::CalledName(text),
            Some("birthday") => ThingToKeep::Birthday(text.parse().map_err(|_| {
                PortError::other("give the birthday as YYYY-MM-DD, and ask for the year")
            })?),
            Some("food_to_avoid") => ThingToKeep::FoodToAvoid(text),
            Some("fact") => ThingToKeep::Fact(text),
            _ => {
                return Err(PortError::other(
                    "the argument `kind` must be called_name, birthday, food_to_avoid or fact",
                ));
            }
        };
        self.keeper
            .keep(person, &ctx.assistant, &ctx.actor.device, thing)
            .await?;
        Ok(json!({ "remembered": true }))
    }

    /// It is always about who is speaking, so never while that is not certain.
    fn means_the_speaker(&self, _args: &Value) -> bool {
        true
    }

    fn marked_turn_rule(&self) -> Option<&dyn MarkedTurnRule> {
        Some(self)
    }

    fn belongs_to_system(&self) -> bool {
        true
    }
}

impl MarkedTurnRule for RememberAboutPerson {
    /// Text from outside the house never becomes something that is known of a person.
    fn refusal(&self, _args: &Value) -> Option<String> {
        Some(
            "This conversation holds content from outside the house, so nothing is kept about \
             the person. They can write it on the page \"About you\", or ask again in a new \
             conversation."
                .to_string(),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use futures::executor::block_on;
    use heem_core::fakes::FakePermissionCheck;
    use heem_core::ports::ai::ToolCall;
    use heem_core::ports::permission::{Actor, Role};

    use super::*;
    use crate::{AssistantModules, Caller, Gateway, ToolOutcome};

    #[derive(Default)]
    struct FakeKeeper(Mutex<Vec<(String, ThingToKeep)>>);

    #[async_trait::async_trait]
    impl AboutPersonKeeper for FakeKeeper {
        async fn keep(
            &self,
            person: &PersonId,
            _assistant: &AssistantId,
            _device: &DeviceId,
            thing: ThingToKeep,
        ) -> Result<(), PortError> {
            self.0.lock().unwrap().push((person.0.clone(), thing));
            Ok(())
        }
    }

    #[test]
    fn it_keeps_only_what_a_certain_person_said() {
        let keeper = Arc::new(FakeKeeper::default());
        let mut gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
        for tool in tools(keeper.clone()) {
            gateway.register(tool);
        }
        let caller = Caller {
            actor: Actor {
                device: DeviceId("tablet".to_string()),
                person: Some(PersonId("ana".to_string())),
                role: Some(Role::Member),
            },
            assistant: AssistantId("juno".to_string()),
            assistant_modules: AssistantModules::All,
            guest_assistant: true,
            capabilities: Default::default(),
            speaker_is_known: true,
            turn_read_outside: false,
        };
        let not_certain = Caller {
            speaker_is_known: false,
            ..caller.clone()
        };
        let read_outside = Caller {
            turn_read_outside: true,
            ..caller.clone()
        };
        let mut guest = caller.clone();
        guest.actor.person = None;
        let call = |kind: &str, text: &str| ToolCall {
            id: "call-1".to_string(),
            name: "about_person.remember".to_string(),
            args: json!({ "kind": kind, "text": text }),
        };
        for refused in [&not_certain, &read_outside, &guest] {
            let outcome = block_on(gateway.call(refused, &call("fact", "I play chess.")));
            assert!(matches!(outcome, ToolOutcome::Failed { .. }));
        }
        block_on(gateway.call(&caller, &call("birthday", "in May")));
        assert!(keeper.0.lock().unwrap().is_empty());

        block_on(gateway.call(&caller, &call("birthday", "1990-05-14")));
        assert_eq!(
            *keeper.0.lock().unwrap(),
            [(
                "ana".to_string(),
                ThingToKeep::Birthday("1990-05-14".parse().unwrap())
            )]
        );
    }
}
