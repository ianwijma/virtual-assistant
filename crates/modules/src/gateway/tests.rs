use std::collections::BTreeSet;

use futures::executor::block_on;
use heem_core::approvals::ApprovalKind;
use heem_core::fakes::{FakeClock, FakeLists, FakePermissionCheck, FakeTool, MemoryEventLog};
use heem_core::ports::PortError;
use heem_core::ports::lists::Lists;
use heem_core::ports::permission::{Action, Actor, Decision, PermissionCheck, Risk, Role};
use heem_core::ports::tool::MarkedTurnRule;
use heem_protocol::ids::{AssistantId, DeviceId, ListId, PersonId, Timestamp};
use serde_json::json;

use super::*;
use crate::AddListItem;

struct DenyAll;

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl PermissionCheck for DenyAll {
    async fn check(&self, _actor: &Actor, _action: &Action) -> Decision {
        Decision::Deny {
            reason: "no way".to_string(),
        }
    }
}

fn caller(person: Option<&str>, modules: AssistantModules, guest_assistant: bool) -> Caller {
    Caller {
        actor: Actor {
            device: DeviceId("device-1".to_string()),
            person: person.map(|id| PersonId(id.to_string())),
            role: person.map(|_| Role::Member),
        },
        assistant: AssistantId("assistant-1".to_string()),
        assistant_modules: modules,
        guest_assistant,
        capabilities: Default::default(),
        speaker_is_known: true,
        turn_read_outside: false,
    }
}

fn lists_module() -> AssistantModules {
    AssistantModules::Named(BTreeSet::from(["lists".to_string()]))
}

fn add_call(list: &str) -> ToolCall {
    ToolCall {
        id: "call-1".to_string(),
        name: "lists.add_item".to_string(),
        args: json!({ "list": list, "text": "milk" }),
    }
}

fn fake_lists() -> Arc<FakeLists> {
    let clock = Arc::new(FakeClock::new(Timestamp(1)));
    let log = Arc::new(MemoryEventLog::new(clock.clone()));
    Arc::new(FakeLists::new(log, clock))
}

fn gateway(lists: Arc<FakeLists>, permissions: Arc<dyn PermissionCheck>) -> Gateway {
    let mut gateway = Gateway::new(permissions);
    gateway.register(Arc::new(AddListItem::new(lists)));
    gateway
}

#[test]
fn a_member_adds_an_item() {
    let lists = fake_lists();
    let gateway = gateway(lists.clone(), Arc::new(FakePermissionCheck::by_role()));
    let member = caller(Some("person-1"), lists_module(), false);
    let outcome = block_on(gateway.call(&member, &add_call("shopping")));
    assert!(matches!(outcome, ToolOutcome::Done(_)), "{outcome:?}");
    let items = block_on(lists.items(&member.actor, &ListId("list-shopping".to_string()))).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].text, "milk");
    assert_eq!(block_on(gateway.tools_for(&member)).len(), 1);
}

#[test]
fn a_guest_needs_a_guest_assistant() {
    let gateway = gateway(fake_lists(), Arc::new(FakePermissionCheck::allow_all()));
    let guest = caller(None, AssistantModules::All, false);
    assert!(block_on(gateway.tools_for(&guest)).is_empty());
    let outcome = block_on(gateway.call(&guest, &add_call("shopping")));
    assert!(
        matches!(outcome, ToolOutcome::Refused { .. }),
        "{outcome:?}"
    );

    let guest = caller(None, AssistantModules::All, true);
    assert_eq!(block_on(gateway.tools_for(&guest)).len(), 1);
    let outcome = block_on(gateway.call(&guest, &add_call("shopping")));
    assert!(matches!(outcome, ToolOutcome::Done(_)), "{outcome:?}");
}

#[test]
fn an_assistant_needs_the_module() {
    let gateway = gateway(fake_lists(), Arc::new(FakePermissionCheck::allow_all()));
    let other = AssistantModules::Named(BTreeSet::from(["music".to_string()]));
    let member = caller(Some("person-1"), other, false);
    assert!(block_on(gateway.tools_for(&member)).is_empty());
    let outcome = block_on(gateway.call(&member, &add_call("shopping")));
    assert!(
        matches!(outcome, ToolOutcome::Refused { .. }),
        "{outcome:?}"
    );
}

/// A tool that fits only a device with a screen.
struct NeedsScreen;

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for NeedsScreen {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "lists.show".to_string(),
            module: "lists".to_string(),
            description: String::new(),
            parameters: json!({ "type": "object", "properties": {} }),
            risk: Risk::Read,
            approval: None,
            touches_admin_matters: false,
        }
    }

    async fn call(
        &self,
        _ctx: &ToolContext,
        _args: serde_json::Value,
    ) -> Result<serde_json::Value, heem_core::ports::PortError> {
        Ok(json!({}))
    }

    fn fits_device(&self, capabilities: &heem_protocol::session::Capabilities) -> bool {
        capabilities.screen
    }
}

#[test]
fn a_tool_that_does_not_fit_the_device_is_not_listed_and_is_refused() {
    let mut gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
    gateway.register(Arc::new(NeedsScreen));
    let call = ToolCall {
        id: "call-1".to_string(),
        name: "lists.show".to_string(),
        args: json!({}),
    };

    let without_screen = caller(Some("person-1"), lists_module(), false);
    assert!(block_on(gateway.tools_for(&without_screen)).is_empty());
    let outcome = block_on(gateway.call(&without_screen, &call));
    assert!(
        matches!(outcome, ToolOutcome::Refused { .. }),
        "{outcome:?}"
    );

    let mut with_screen = caller(Some("person-1"), lists_module(), false);
    with_screen.capabilities.screen = true;
    assert_eq!(block_on(gateway.tools_for(&with_screen)).len(), 1);
    let outcome = block_on(gateway.call(&with_screen, &call));
    assert!(matches!(outcome, ToolOutcome::Done(_)), "{outcome:?}");
}

/// A tool of the system that refuses an address in a marked turn.
struct ShowCard;

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for ShowCard {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "screen.show".to_string(),
            module: "screen".to_string(),
            description: String::new(),
            parameters: json!({ "type": "object", "properties": { "address": { "type": "string" } } }),
            risk: Risk::Read,
            approval: None,
            touches_admin_matters: false,
        }
    }

    async fn call(
        &self,
        _ctx: &ToolContext,
        _args: serde_json::Value,
    ) -> Result<serde_json::Value, heem_core::ports::PortError> {
        Ok(json!({}))
    }

    fn marked_turn_rule(&self) -> Option<&dyn MarkedTurnRule> {
        Some(self)
    }

    fn belongs_to_system(&self) -> bool {
        true
    }
}

impl MarkedTurnRule for ShowCard {
    fn refusal(&self, args: &serde_json::Value) -> Option<String> {
        args.get("address").map(|_| "no address".to_string())
    }
}

fn show_card_call(args: serde_json::Value) -> ToolCall {
    ToolCall {
        id: "call-1".to_string(),
        name: "screen.show".to_string(),
        args,
    }
}

#[test]
fn a_tool_refuses_its_arguments_only_in_a_marked_turn() {
    let mut gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
    gateway.register(Arc::new(ShowCard));
    let call = show_card_call(json!({ "address": "https://example.org" }));
    let mut member = caller(Some("person-1"), AssistantModules::All, false);
    let outcome = block_on(gateway.call(&member, &call));
    assert!(matches!(outcome, ToolOutcome::Done(_)), "{outcome:?}");

    member.turn_read_outside = true;
    let refused = ToolOutcome::Failed {
        reason: "no address".to_string(),
    };
    assert_eq!(block_on(gateway.call(&member, &call)), refused);
    assert_eq!(block_on(gateway.call_approved(&member, &call)), refused);
    let outcome = block_on(gateway.call(&member, &show_card_call(json!({}))));
    assert!(matches!(outcome, ToolOutcome::Done(_)), "{outcome:?}");
}

#[test]
fn a_call_for_my_phone_needs_to_know_who_is_speaking() {
    struct MyPhone;

    #[async_trait::async_trait]
    impl Tool for MyPhone {
        fn spec(&self) -> ToolSpec {
            ToolSpec {
                name: "notifications.send".to_string(),
                module: "lists".to_string(),
                description: "Sends.".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": { "device": { "type": "string" } }
                }),
                risk: Risk::Message,
                approval: None,
                touches_admin_matters: false,
            }
        }
        fn means_the_speaker(&self, args: &serde_json::Value) -> bool {
            args["device"] == "my phone"
        }
        async fn call(
            &self,
            _ctx: &ToolContext,
            _args: serde_json::Value,
        ) -> Result<serde_json::Value, PortError> {
            Ok(json!("sent"))
        }
    }

    let mut gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
    gateway.register(Arc::new(MyPhone));
    // Ada started, and a voice nobody knows answers in the follow-up.
    let mut caller = caller(Some("ada"), AssistantModules::All, false);
    caller.speaker_is_known = false;
    let send = |device: &str| ToolCall {
        id: "call-1".to_string(),
        name: "notifications.send".to_string(),
        args: json!({ "device": device }),
    };
    let asked = block_on(gateway.call(&caller, &send("my phone")));
    assert!(matches!(asked, ToolOutcome::Failed { reason } if reason.contains("who is speaking")));
    let named = block_on(gateway.call(&caller, &send("Pixel")));
    assert_eq!(named, ToolOutcome::Done(json!("sent")));
    caller.speaker_is_known = true;
    let known = block_on(gateway.call(&caller, &send("my phone")));
    assert_eq!(known, ToolOutcome::Done(json!("sent")));
}

#[test]
fn an_assistant_without_modules_has_a_system_tool() {
    let mut gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
    gateway.register(Arc::new(ShowCard));
    // No admin can switch its module off: there is none to choose.
    assert!(gateway.module_names().is_empty());
    let none = AssistantModules::Named(BTreeSet::new());
    let member = caller(Some("person-1"), none.clone(), false);
    assert_eq!(block_on(gateway.tools_for(&member)).len(), 1);
    let outcome = block_on(gateway.call(&member, &show_card_call(json!({}))));
    assert!(matches!(outcome, ToolOutcome::Done(_)), "{outcome:?}");

    // The other checks stay.
    let guest = caller(None, none, false);
    assert!(block_on(gateway.tools_for(&guest)).is_empty());
    let outcome = block_on(gateway.call(&guest, &show_card_call(json!({}))));
    assert!(
        matches!(outcome, ToolOutcome::Refused { .. }),
        "{outcome:?}"
    );
}

#[test]
#[should_panic(expected = "double underscore")]
fn a_tool_name_with_a_double_underscore_is_refused() {
    let tool = Arc::new(FakeTool::new(
        ToolSpec {
            name: "lists.add__item".to_string(),
            module: "lists".to_string(),
            description: String::new(),
            parameters: json!({}),
            risk: Risk::Change,
            approval: None,
            touches_admin_matters: false,
        },
        Ok(json!({})),
    ));
    Gateway::new(Arc::new(FakePermissionCheck::allow_all())).register(tool);
}

#[test]
fn a_denied_permission_stops_the_tool() {
    let tool = Arc::new(FakeTool::new(
        ToolSpec {
            name: "lists.fake".to_string(),
            module: "lists".to_string(),
            description: String::new(),
            parameters: json!({}),
            risk: Risk::Change,
            approval: None,
            touches_admin_matters: false,
        },
        Ok(json!({})),
    ));
    let mut gateway = Gateway::new(Arc::new(DenyAll));
    gateway.register(tool.clone());
    let member = caller(Some("person-1"), lists_module(), false);
    let call = ToolCall {
        name: "lists.fake".to_string(),
        ..add_call("shopping")
    };
    let outcome = block_on(gateway.call(&member, &call));
    assert_eq!(
        outcome,
        ToolOutcome::Refused {
            reason: "no way".to_string()
        }
    );
    assert!(tool.calls().is_empty());
}

#[test]
fn a_tool_that_needs_an_approval_waits_for_it() {
    let tool = Arc::new(FakeTool::new(
        ToolSpec {
            name: "lists.fake".to_string(),
            module: "lists".to_string(),
            description: String::new(),
            parameters: json!({}),
            risk: Risk::Change,
            approval: Some(ApprovalKind::Personal),
            touches_admin_matters: true,
        },
        Ok(json!({})),
    ));
    let mut gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
    gateway.register(tool.clone());
    let member = caller(Some("person-1"), lists_module(), false);
    let call = ToolCall {
        name: "lists.fake".to_string(),
        ..add_call("shopping")
    };
    let outcome = block_on(gateway.call(&member, &call));
    assert_eq!(
        outcome,
        ToolOutcome::NeedsApproval {
            kind: ApprovalKind::Personal,
            touches_admin_matters: true,
            arguments: call.args.clone(),
        }
    );
    assert_eq!(outcome.for_model(), json!({ "approval": "asked" }));
    assert!(tool.calls().is_empty());

    let outcome = block_on(gateway.call_approved(&member, &call));
    assert!(matches!(outcome, ToolOutcome::Done(_)), "{outcome:?}");
    assert_eq!(tool.calls().len(), 1);
}

#[test]
fn unknown_tools_and_tool_errors_fail() {
    let gateway = gateway(fake_lists(), Arc::new(FakePermissionCheck::allow_all()));
    let member = caller(Some("person-1"), AssistantModules::All, false);
    let unknown = ToolCall {
        name: "nope".to_string(),
        ..add_call("shopping")
    };
    let outcome = block_on(gateway.call(&member, &unknown));
    assert!(matches!(outcome, ToolOutcome::Failed { .. }), "{outcome:?}");
    let outcome = block_on(gateway.call(&member, &add_call("garden")));
    assert!(matches!(outcome, ToolOutcome::Failed { .. }), "{outcome:?}");
    assert!(outcome.for_model()["error"].is_string());
}
