//! The modules message of the admin panel. Any signed-in actor may read it.
//! Turning a module on or off for an assistant is changing the assistant.

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_protocol::Envelope;
use heem_protocol::admin::{ListModules, ListedModule, ModulesListed};

use super::Admin;

impl Admin {
    pub(super) fn handle_modules(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        if self.decode::<ListModules>(envelope).is_some() {
            let modules = self
                .module_names
                .iter()
                .map(|module_name| ListedModule {
                    module_name: module_name.clone(),
                })
                .collect();
            self.reply(actor, envelope.id, &ModulesListed { modules });
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use heem_protocol::admin::ListModules;

    use super::super::testing::Harness;

    #[tokio::test]
    async fn a_member_may_list_the_modules() {
        let harness = Harness::new();
        harness.send(&harness.as_member, ListModules {}).await;
        let reply = harness.next();
        assert_eq!(reply.kind, "modules.listed");
        assert_eq!(reply.body["modules"][0]["module_name"], "lists");
    }
}
