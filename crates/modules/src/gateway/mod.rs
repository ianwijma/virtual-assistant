//! The tool gateway. Every tool call passes it.
//!
//! This builds three of the designed checks, in the designed order: the person
//! (check 2), the module (check 3) and the role and risk permission (check 4).
//! A tool also has a time limit (check 7). The others (audit log, result
//! cutting) come later.

mod arguments;
mod caller;

use std::collections::BTreeMap;
use std::sync::Arc;

use futures::future::{Either, select};
use futures_timer::Delay;
use heem_core::approvals::ApprovalKind;
use heem_core::ports::ai::ToolCall;
use heem_core::ports::permission::{Action, Decision, Owner, PermissionCheck, Risk};
use heem_core::ports::tool::{Tool, ToolContext, ToolSpec};

use arguments::checked_arguments;
pub use caller::{AssistantModules, Caller, ToolOutcome};

/// The gateway: the registered tools and the checks in front of them.
pub struct Gateway {
    permissions: Arc<dyn PermissionCheck>,
    tools: BTreeMap<String, Arc<dyn Tool>>,
}

impl Gateway {
    /// A gateway with no tools. Check 4 asks `permissions`.
    pub fn new(permissions: Arc<dyn PermissionCheck>) -> Self {
        Self {
            permissions,
            tools: BTreeMap::new(),
        }
    }

    /// Add a tool, keyed by its name. A tool of the same name is replaced.
    ///
    /// # Panics
    ///
    /// When the name holds `__`: the AI provider writes `.` as `__` and back, so
    /// such a name would not survive the round trip. It is a mistake in the
    /// program, found at start-up.
    pub fn register(&mut self, tool: Arc<dyn Tool>) {
        let name = tool.spec().name;
        assert!(
            !name.contains("__"),
            "the tool name {name:?} holds a double underscore, which the AI provider uses for a dot"
        );
        self.tools.insert(name, tool);
    }

    /// The names of the modules the registered tools belong to, sorted, each once.
    /// A tool of the system belongs to none: no module switches it off.
    pub fn module_names(&self) -> Vec<String> {
        let names: std::collections::BTreeSet<String> = self
            .tools
            .values()
            .filter(|tool| !tool.belongs_to_system())
            .map(|tool| tool.spec().module)
            .collect();
        names.into_iter().collect()
    }

    /// The tools the model sees this turn: the ones that pass the checks, sorted by name.
    pub async fn tools_for(&self, caller: &Caller) -> Vec<ToolSpec> {
        let mut specs = Vec::new();
        // The map is sorted by name, so the list has a stable order.
        for tool in self.tools.values() {
            let spec = tool.spec();
            if self.check(caller, tool.as_ref(), &spec).await.is_ok() {
                specs.push(spec);
            }
        }
        specs
    }

    /// Run one tool call. The checks run again here: showing a tool is not allowing it.
    ///
    /// A tool that needs an approval does not run: the outcome is `NeedsApproval`.
    pub async fn call(&self, caller: &Caller, call: &ToolCall) -> ToolOutcome {
        self.run(caller, call, false, || {}).await
    }

    /// The same, and `on_start` is called when the checks are passed and the tool itself is
    /// about to run. Before that, nothing can have happened.
    pub async fn call_noting_start(
        &self,
        caller: &Caller,
        call: &ToolCall,
        on_start: impl FnOnce() + Send,
    ) -> ToolOutcome {
        self.run(caller, call, false, on_start).await
    }

    /// Run one tool call whose approval was given. Checks 2, 3 and 4 run again,
    /// and the tool runs even when it needs an approval.
    pub async fn call_approved(&self, caller: &Caller, call: &ToolCall) -> ToolOutcome {
        self.run(caller, call, true, || {}).await
    }

    /// What the approval prompt reads back of a call: the tool's final text, if it has one.
    pub fn approval_read_back(&self, caller: &Caller, call: &ToolCall) -> Option<String> {
        let ctx = ToolContext {
            actor: caller.actor.clone(),
            assistant: caller.assistant.clone(),
            capabilities: caller.capabilities.clone(),
        };
        self.tools
            .get(&call.name)?
            .approval_read_back(&ctx, &call.args)
    }

    /// What the named tool does, as its spec says.
    pub fn description(&self, name: &str) -> Option<String> {
        self.tools.get(name).map(|tool| tool.spec().description)
    }

    /// Whether the named tool's result holds text from outside the house.
    pub fn result_comes_from_outside(&self, name: &str) -> bool {
        self.tools
            .get(name)
            .is_some_and(|tool| tool.result_comes_from_outside())
    }

    /// Whether the named tool does something that lasts, and does not only read.
    pub fn has_effect(&self, name: &str) -> bool {
        self.tools
            .get(name)
            .is_some_and(|tool| tool.spec().risk != Risk::Read)
    }

    /// Whether a mark on the turn changes how the named tool is called: it
    /// sends a message, spends money or touches security, or it has a rule for
    /// marked turns. A turn holds such a call until it knows whether the calls
    /// of the same batch read outside text.
    pub fn mark_matters(&self, name: &str) -> bool {
        self.tools.get(name).is_some_and(|tool| {
            tool.marked_turn_rule().is_some()
                || matches!(
                    tool.spec().risk,
                    Risk::Message | Risk::Money | Risk::Security
                )
        })
    }

    async fn run(
        &self,
        caller: &Caller,
        call: &ToolCall,
        approved: bool,
        on_start: impl FnOnce() + Send,
    ) -> ToolOutcome {
        let Some(tool) = self.tools.get(&call.name) else {
            return ToolOutcome::Failed {
                reason: format!("there is no tool {}", call.name),
            };
        };
        let spec = tool.spec();
        if let Err(reason) = self.check(caller, tool.as_ref(), &spec).await {
            return ToolOutcome::Refused { reason };
        }
        // Check 1: the arguments. Before the approval, so it shows what runs.
        let arguments = match checked_arguments(&spec.parameters, &call.args) {
            Ok(arguments) => arguments,
            Err(reason) => return ToolOutcome::Failed { reason },
        };
        // Another voice may speak for the person who started: "my phone" is nobody's then.
        if !caller.speaker_is_known && tool.means_the_speaker(&arguments) {
            return ToolOutcome::Failed {
                reason: "it is not certain who is speaking: ask them for their name, \
                         and use that name"
                    .to_string(),
            };
        }
        // A marked turn: the tool may refuse these arguments. Before the
        // approval, so nobody is asked to approve a call that cannot run.
        if caller.turn_read_outside
            && let Some(reason) = tool
                .marked_turn_rule()
                .and_then(|rule| rule.refusal(&arguments))
        {
            return ToolOutcome::Failed { reason };
        }
        // Check 6: the approval.
        // A marked turn asks before it sends a message, spends money or touches
        // security, and the person who asked must answer: Admin stays Admin,
        // anything else becomes Personal.
        let marked_and_risky = caller.turn_read_outside
            && matches!(spec.risk, Risk::Message | Risk::Money | Risk::Security);
        if !approved && (spec.approval.is_some() || marked_and_risky) {
            let kind = match spec.approval {
                Some(ApprovalKind::Admin) => ApprovalKind::Admin,
                _ if marked_and_risky => ApprovalKind::Personal,
                Some(kind) => kind,
                None => ApprovalKind::Personal,
            };
            let ctx = ToolContext {
                actor: caller.actor.clone(),
                assistant: caller.assistant.clone(),
                capabilities: caller.capabilities.clone(),
            };
            let arguments = match tool.settle_arguments(&ctx, arguments).await {
                Ok(arguments) => arguments,
                Err(error) => {
                    return ToolOutcome::Failed {
                        reason: error.message,
                    };
                }
            };
            return ToolOutcome::NeedsApproval {
                kind,
                touches_admin_matters: spec.touches_admin_matters,
                arguments,
            };
        }
        let mut actor = caller.actor.clone();
        if !caller.speaker_is_known && tool.runs_as_guest_when_unsure() {
            actor.person = None;
            actor.role = None;
        }
        let ctx = ToolContext {
            actor,
            assistant: caller.assistant.clone(),
            capabilities: caller.capabilities.clone(),
        };
        // Later checks go after the call: result cutting (8), audit log (9).
        on_start();
        // Check 7: the time limit. Only the tool itself is timed: a call that waits for an
        // approval has returned above.
        let limit = Delay::new(tool.time_limit());
        match select(tool.call(&ctx, arguments), limit).await {
            Either::Left((Ok(value), _)) => ToolOutcome::Done(value),
            Either::Left((Err(error), _)) => ToolOutcome::Failed {
                reason: error.message,
            },
            Either::Right(_) => {
                tracing::warn!(tool = %call.name, "a tool ran out of time");
                ToolOutcome::TimedOut {
                    may_have_happened: spec.risk != Risk::Read,
                }
            }
        }
    }

    /// Checks 2, 3 and 4, and whether the tool fits the device. The error is the
    /// reason, in one line.
    async fn check(&self, caller: &Caller, tool: &dyn Tool, spec: &ToolSpec) -> Result<(), String> {
        if !tool.fits_device(&caller.capabilities) {
            return Err("this device cannot use this tool".to_string());
        }
        // Check 2: the person. No person is a guest. Only a guest assistant serves one.
        // Device and household settings that allow guests do not exist yet.
        if caller.actor.person.is_none() && !caller.guest_assistant {
            return Err("this assistant does not serve guests".to_string());
        }
        // Check 3: the module. Every assistant has a tool of the system itself.
        if !tool.belongs_to_system() && !caller.assistant_modules.contains(&spec.module) {
            return Err(format!(
                "this assistant does not have the {} module",
                spec.module
            ));
        }
        // Check 4: the role and the risk.
        let action = Action {
            area: spec.module.clone(),
            verb: spec.risk,
            owner: Owner::Household,
        };
        match self.permissions.check(&caller.actor, &action).await {
            Decision::Allow => Ok(()),
            Decision::Deny { reason } => Err(reason),
        }
    }
}

#[cfg(test)]
mod tests;
