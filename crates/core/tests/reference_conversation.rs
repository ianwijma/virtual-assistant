//! The reference conversation: its key facts, and the TypeScript fixture made from it.

use std::path::PathBuf;

use futures::executor::block_on;
use heem_core::fakes::reference_conversation;
use heem_core::ports::lists::Lists;
use heem_core::ports::permission::Actor;
use heem_protocol::ids::{DeviceId, ListId, Seq};
use heem_protocol::reference::Step;
use heem_protocol::signin::Granted;
use heem_protocol::sync::{LogEvent, PushResult};
use heem_protocol::voice::{Speaker, VoiceText};

const HEADER: &str = "\
// biome-ignore-all format: generated
// biome-ignore-all lint: generated
// Generated from crates/core. Do not edit by hand.
// To regenerate, run:
//   HEEM_UPDATE_TYPES=1 cargo nextest run -p heem-core reference_conversation_fixture_is_current
";

fn server_messages<M: heem_protocol::Message>(steps: &[Step]) -> Vec<M> {
    steps
        .iter()
        .filter_map(|step| match step {
            Step::Server { envelope } => envelope.decode::<M>().map(|body| body.unwrap()),
            _ => None,
        })
        .collect()
}

#[test]
fn reference_conversation_key_facts() {
    block_on(async {
        let run = reference_conversation().await.unwrap();

        // Pairing was granted.
        let granted = server_messages::<Granted>(&run.steps);
        assert_eq!(granted.len(), 1);
        assert_eq!(granted[0].device.0, "device-1");

        // The push was accepted with a position.
        let results = server_messages::<PushResult>(&run.steps);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].accepted.len(), 1);
        assert_eq!(results[0].accepted[0].seq, Seq(2));
        assert!(results[0].refused.is_empty());

        // The tool was called once, and "eggs" is on the list.
        assert_eq!(run.server.list_tool().calls().len(), 1);
        assert_eq!(run.server.permission().checks().len(), 1);
        assert_eq!(run.server.ai().requests().len(), 2);
        let actor = Actor {
            device: DeviceId("device-1".into()),
            person: None,
            role: None,
        };
        let items = run
            .server
            .lists()
            .items(&actor, &ListId("list-shopping".into()))
            .await
            .unwrap();
        let texts: Vec<&str> = items.iter().map(|item| item.text.as_str()).collect();
        assert_eq!(texts, ["milk", "eggs"]);

        // The model was told what the device can do.
        let first = &run.server.ai().requests()[0];
        assert!(first.messages[0].text.contains("text_input"));

        // The reply pieces join to the scripted reply, and the last piece is done.
        let pieces: Vec<VoiceText> = server_messages::<VoiceText>(&run.steps)
            .into_iter()
            .filter(|text| text.from == Speaker::Assistant)
            .collect();
        let reply: String = pieces.iter().map(|text| text.append.as_str()).collect();
        assert_eq!(reply, "I've added eggs to Shopping.");
        assert!(pieces.last().unwrap().done);
        assert!(pieces[..pieces.len() - 1].iter().all(|text| !text.done));

        // The tool's event reached the device as `sync.events`.
        let seen_eggs = server_messages::<heem_protocol::sync::Events>(&run.steps)
            .iter()
            .flat_map(|events| events.events.iter())
            .any(|event: &LogEvent| event.kind == "list.item_added" && event.seq == Seq(3));
        assert!(seen_eggs);
    });
}

#[test]
fn reference_conversation_fixture_is_current() {
    let run = block_on(reference_conversation()).unwrap();
    let json = serde_json::to_string_pretty(&run.steps).unwrap();
    let expected = format!(
        "{HEADER}\nimport type {{ Step }} from \"./protocol\";\n\nexport const referenceConversation: Step[] = {json};\n"
    );
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/bridge/src/types/reference-conversation.ts");

    if std::env::var("HEEM_UPDATE_TYPES").as_deref() == Ok("1") {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, expected).unwrap();
        return;
    }

    let actual = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        actual == expected,
        "packages/bridge/src/types/reference-conversation.ts is out of date. Regenerate it with:\n  \
         HEEM_UPDATE_TYPES=1 cargo nextest run -p heem-core reference_conversation_fixture_is_current"
    );
}
