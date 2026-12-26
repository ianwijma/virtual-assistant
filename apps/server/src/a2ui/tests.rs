use std::sync::Arc;

use heem_core::notifications::Directory;
use heem_core::ports::ai::ChatRole;
use heem_core::ports::permission::Actor;
use heem_core::ports::tool::ToolContext;
use heem_protocol::a2ui::{CardValues, CardValuesResult};
use heem_protocol::ids::{AssistantId, CardId, DeviceId, PersonId};
use heem_protocol::people::Role;
use heem_protocol::session::Capabilities;
use heem_protocol::signin::{DeviceForm, DeviceKind};
use serde_json::{Value, json};

use super::catalogue::{BASIC_CATALOGUE, CARDS_CATALOGUE, Catalogues, example_text};
use super::draft::{CardDraft, CardMistake, CheckedCard};
use super::fill::Choosable;
use super::new_values::value_messages;
use super::open_cards::ShownCard;
use super::request_cards::RequestCards;
use super::type_check::KNOWN_KEYWORDS;
use super::{CardRounds, CardService};
use crate::bootstrap::notifications::TableDirectory;
use crate::connection::{Command, Registry};
use crate::conversation::store::{ConversationStore, NewEntry};
use crate::conversation::{ToolInputWatcher, WatchedTurn};
use crate::db::Database;
use crate::identity::{Identity, NewDevice, SystemClock};
use crate::settings::SqliteSettingStore;
use crate::voice::{RequestScreen, RequestScreens};

fn catalogues() -> Arc<Catalogues> {
    Arc::new(Catalogues::load().expect("both catalogue files load"))
}

fn draft(catalogues: &Arc<Catalogues>) -> CardDraft {
    CardDraft::with_card_id(catalogues.clone(), CardId("card".to_string()))
}

fn whole(catalogues: &Arc<Catalogues>, text: &str) -> Result<CheckedCard, CardMistake> {
    let mut draft = draft(catalogues);
    draft.push_text(text);
    draft.finish()
}

/// The keywords of a schema that are not known, and those of the schemas in it.
fn unknown_keywords(schema: &Value, found: &mut Vec<String>) {
    let Some(map) = schema.as_object() else {
        return;
    };
    for (keyword, value) in map {
        if !KNOWN_KEYWORDS.contains(&keyword.as_str()) {
            found.push(keyword.clone());
        }
        match keyword.as_str() {
            "properties" => {
                for property in value.as_object().into_iter().flatten() {
                    unknown_keywords(property.1, found);
                }
            }
            "allOf" | "anyOf" | "oneOf" => {
                for branch in value.as_array().into_iter().flatten() {
                    unknown_keywords(branch, found);
                }
            }
            "items" | "not" | "if" | "then" | "additionalProperties" => {
                unknown_keywords(value, found);
            }
            _ => {}
        }
    }
}

#[test]
fn both_files_load_and_every_keyword_is_known() {
    let catalogues = catalogues();
    println!("tool description: {} bytes", catalogues.description.len());
    assert!(catalogues.description.contains("RadioChoices"));
    for taught in ["sentinel tags", "</a2ui>", "surface(\""] {
        assert!(!catalogues.description.contains(taught), "{taught}");
    }
    let mut found = Vec::new();
    for file in [BASIC_CATALOGUE, CARDS_CATALOGUE] {
        let file: Value = serde_json::from_str(file).unwrap();
        for part in ["components", "functions", "$defs"] {
            for schema in file[part].as_object().into_iter().flatten() {
                unknown_keywords(schema.1, &mut found);
            }
        }
    }
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn every_example_the_model_reads_checks_out() {
    let catalogues = catalogues();
    let examples: Vec<&str> = catalogues
        .description
        .split("\n\n")
        .filter_map(example_text)
        .collect();
    assert!(!examples.is_empty());
    for example in examples {
        assert!(whole(&catalogues, example).is_ok(), "{example}");
    }
}

/// The items are as `media.find` returns them. They carry ids and no address, so
/// the card is allowed after a search, whose result comes from outside.
#[test]
fn a_media_player_takes_what_media_find_returns() {
    let catalogues = catalogues();
    let player = |kinds: &[&str]| {
        let items: Vec<String> = kinds
            .iter()
            .map(|kind| {
                format!(
                    "{{source_id: \"s\", item_id: \"t\", title: \"Rain\", media_kind: \"{kind}\", \
                     artist_name: \"A\", album_name: \"B\", duration_seconds: 180}}"
                )
            })
            .collect();
        let text = format!("root = MediaPlayer([{}])\n", items.join(", "));
        whole(&catalogues, &text)
    };
    let card = player(&["audio", "audio"]).expect("the card checks out");
    assert!(!card.uses_addresses);
    assert!(player(&["radio"]).is_err());
    // A video stands alone.
    assert!(player(&["video"]).is_ok());
    assert!(player(&["video", "video"]).is_err());
    assert!(player(&["audio", "video"]).is_err());
}

const CARD: &str = r#"root = Column([title, name, day, loud, list, send])
title = Text("Caf\u00e9 \ud83c\udf89")
name = TextField("Name", $/form/name)
day = DateTimeInput($/form/day, enableDate=true, min="2026-01-01")
loud = Slider(10, $/form/loud, "Volume")
list = List(_template($/rooms, row))
row = Text($name)
send = Button(sendText, Event("save", {name: $/form/name}))
sendText = Text("Save")
$/form/name = "Ada \"A\" \\ here"
$/form/day = ""
$/form/loud = 3
$/rooms = [{name: "Hall"}, {name: "Attic"}]
"#;

#[test]
fn one_piece_and_any_cut_give_the_same_card() {
    let catalogues = catalogues();
    let whole = whole(&catalogues, CARD).expect("the card checks out");
    assert_eq!(whole.action_names.iter().collect::<Vec<_>>(), ["save"]);
    assert!(!whole.uses_addresses);
    // The arguments with escapes, a surrogate pair among them.
    let arguments = serde_json::json!({ "other": ["x}"], "screen_text": CARD })
        .to_string()
        .replace('é', "\\u00e9")
        .replace('🎉', "\\ud83c\\udf89");
    let same = |pieces: &[&str]| {
        let mut draft = draft(&catalogues);
        for piece in pieces {
            draft.push(piece);
        }
        assert!(draft.held_messages() > 1, "compiled while it arrived");
        let card = draft.finish().expect("the card checks out");
        assert_eq!(card.screen_text, whole.screen_text);
        assert_eq!(card.a2ui_messages, whole.a2ui_messages);
    };
    for (cut, _) in arguments.char_indices() {
        same(&[&arguments[..cut], &arguments[cut..]]);
    }
    let characters: Vec<String> = arguments.chars().map(String::from).collect();
    same(&characters.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn a_mistake_gives_the_first_mistake_and_no_messages() {
    let catalogues = catalogues();
    let mistake = |text: &str| {
        whole(&catalogues, text)
            .map(|_| ())
            .expect_err("refused")
            .message
    };
    // A wrong type, and a wrong first value.
    let wrong = mistake("root = Text(5)\n");
    assert!(wrong.contains("root"), "{wrong}");
    let wrong = mistake("root = TextField(\"Name\", $/name)\n$/name = 4\n");
    assert!(wrong.contains("first value"), "{wrong}");
    let wrong = mistake("root = Column([a])\na = Sparkle(\"x\")\n");
    assert!(wrong.contains("Sparkle"), "{wrong}");
    let wrong = mistake("root = Column([gone])\n");
    assert!(wrong.contains("gone"), "{wrong}");
    // What would end the server or take its memory is refused, not compiled.
    let deep = format!("root = Text({}\n", "[".repeat(20_000));
    assert!(mistake(&deep).contains("brackets"));
    let mut doubling = "a0 = [\"xxxxxxxx\", \"x\"]\n".to_string();
    for n in 1..40 {
        doubling.push_str(&format!("a{n} = [a{}, a{}]\n", n - 1, n - 1));
    }
    doubling.push_str("root = Text(a39)\n");
    assert!(mistake(&doubling).contains("too large"));
    let mut chain = "a0 = \"x\"\n".to_string();
    for n in 1..400 {
        chain.push_str(&format!("a{n} = a{}\n", n - 1));
    }
    chain.push_str("root = Text(a399)\n");
    assert!(mistake(&chain).contains("too deep"));
    assert!(mistake("root = Text(\"x\")\n$/a/9999 = 1\n").contains("index"));
    assert!(mistake("surface(\"main\")\nroot = Text(\"x\")\n").contains("assignments"));
    assert!(mistake(&"x".repeat(40_000)).contains("32 KB"));
}

#[test]
fn a_script_address_and_open_url_in_a_text_are_refused() {
    let catalogues = catalogues();
    for text in [
        "root = Image(\"javascript:alert(1)\")\n",
        "root = Image($/at)\n$/at = \"javascript:alert(1)\"\n",
        "root = List(_template($/all, one))\none = Image($at)\n$/all = [{at: \"file:///x\"}]\n",
        "root = Text(openUrl(\"https://example.com\"))\n",
        "root = Text(formatString(\"${openUrl(url:'https://example.com')}\"))\n",
    ] {
        assert!(whole(&catalogues, text).is_err(), "{text}");
    }
}

#[test]
fn a_value_a_later_line_replaces_is_not_sent() {
    let catalogues = catalogues();
    let card = whole(
        &catalogues,
        "root = TextField(\"The </a2ui> tag\", $/name)\n$/name = 4\n$/name = \"Ada\"\n",
    )
    .expect("the card checks out");
    let sent = serde_json::to_string(&card.a2ui_messages).unwrap();
    assert!(sent.contains("Ada") && !sent.contains(":4"), "{sent}");
    assert_eq!(card.a2ui_messages.len(), 1);
}

#[test]
fn a_function_must_return_what_its_slot_takes() {
    let catalogues = catalogues();
    for text in [
        "root = Text(not(true))\n",
        "root = Text(formatString(not(true)))\n",
    ] {
        assert!(whole(&catalogues, text).is_err(), "{text}");
    }
    let text = "root = CheckBox(\"Ok\", not($/no))\n$/no = false\n";
    assert!(whole(&catalogues, text).is_ok());
}

#[test]
fn a_template_over_something_else_than_a_list_is_refused() {
    let catalogues = catalogues();
    let text = "root = List(_template($/rooms, row))\nrow = Text($name)\n";
    assert!(whole(&catalogues, text).is_ok());
    assert!(whole(&catalogues, &format!("{text}$/rooms = \"Hall\"\n")).is_err());
}

#[test]
fn of_two_answers_at_the_same_time_one_is_saved() {
    let on = service();
    let card_id = CardId("card".to_string());
    on.service
        .open_cards
        .note_open(&ShownCard {
            card_id: card_id.clone(),
            conversation_id: on.conversation.clone(),
            device: DeviceId("device".to_string()),
            card_text: "root = Text(\"x\")\n".to_string(),
            from_outside: false,
        })
        .unwrap();
    let answer = || {
        let entry = NewEntry {
            role: ChatRole::User,
            text: "answer".to_string(),
            tool_calls: Vec::new(),
            tool_call_id: None,
            device: DeviceId("device".to_string()),
            was_typed: true,
        };
        on.history
            .append_answer(&on.conversation, entry, None, &|connection, number| {
                on.service.note_answered(connection, &card_id, number)
            })
            .unwrap()
    };
    let (first, second) = std::thread::scope(|scope| {
        let first = scope.spawn(answer);
        let second = scope.spawn(answer);
        (first.join().unwrap(), second.join().unwrap())
    });
    assert!(first != second);
    assert_eq!(on.history.messages(&on.conversation).unwrap().len(), 1);
}

#[test]
fn every_step_of_a_data_path_counts_the_empty_ones_too() {
    let catalogues = catalogues();
    let slashes = "/".repeat(20);
    for text in [
        format!("root = Text(\"x\")\n$/a{slashes}b = 1\n"),
        format!("root = Text($/a{slashes}b)\n"),
        format!("root = Text({{\"@path\": \"/a{slashes}b\"}})\n"),
    ] {
        let mistake = whole(&catalogues, &text).expect_err("refused");
        assert!(mistake.message.contains("too long"), "{text}");
    }
}

#[test]
fn a_component_that_is_drawn_again_and_again_counts_each_time() {
    let catalogues = catalogues();
    let ten = |name: &str| format!("[{}]", [name; 10].join(", "));
    let nested = format!(
        "root = Column({})\na = Column({})\nb = Column({})\nc = Column({})\nd = Divider()\n",
        ten("a"),
        ten("b"),
        ten("c"),
        ten("d")
    );
    let entries = ["1"; 90].join(", ");
    let rows = format!(
        "root = List(_template($/rows, a))\na = Column({})\nb = Column({})\nc = Divider()\n\
         $/rows = [{entries}]\n",
        ten("b"),
        ten("c")
    );
    for text in [nested, rows] {
        let mistake = whole(&catalogues, &text).expect_err("refused");
        assert!(mistake.message.contains("too many"), "{}", mistake.message);
    }
}

#[test]
fn the_tree_is_judged_as_the_last_lines_leave_it() {
    let catalogues = catalogues();
    let text = "root = Column([Text(\"Draft\")])\nroot = Text(\"Done\")\n";
    assert!(whole(&catalogues, text).is_ok());
}

#[test]
fn a_skipped_property_is_left_out_and_a_required_one_is_missed() {
    let catalogues = catalogues();
    let text = "root = Image(\"https://example.com/photo.png\", _, \"contain\")\n";
    let card = whole(&catalogues, text).expect("the card checks out");
    let sent = serde_json::to_string(&card.a2ui_messages).unwrap();
    assert!(!sent.contains("null"), "{sent}");
    assert!(whole(&catalogues, text.trim_end()).is_ok());
    assert!(whole(&catalogues, "root = Image(_, \"A photo\")\n").is_err());
}

/// A card service with no device connected, on a database with one
/// conversation.
struct OneConversation {
    service: Arc<CardService>,
    registry: Arc<Registry>,
    database: Database,
    history: ConversationStore,
    conversation: String,
}

fn service() -> OneConversation {
    let database = Database::open_in_memory().unwrap();
    let clock = Arc::new(SystemClock::new());
    let history = ConversationStore::new(database.clone(), clock.clone());
    let conversation = history
        .continue_or_start(&AssistantId("one".to_string()), None, None)
        .unwrap();
    let registry = Arc::new(Registry::new());
    let service = CardService::new(registry.clone(), database.clone(), clock);
    OneConversation {
        service,
        registry,
        database,
        history,
        conversation,
    }
}

fn running_turn(turn_id: &str, conversation: &str) -> WatchedTurn {
    WatchedTurn {
        turn_id: turn_id.to_string(),
        device: DeviceId("device".to_string()),
        assistant: AssistantId(turn_id.to_string()),
        person: None,
        conversation_id: conversation.to_string(),
        read_outside: false,
        request_id: None,
    }
}

#[tokio::test]
async fn a_card_that_cannot_be_sent_is_not_shown() {
    let on = service();
    on.service
        .turn_started(running_turn("one", &on.conversation));
    let context = ToolContext {
        actor: Actor {
            device: DeviceId("device".to_string()),
            person: None,
            role: None,
        },
        assistant: AssistantId("one".to_string()),
        capabilities: Capabilities::default(),
    };
    let args = serde_json::json!({ "screen_text": "root = Text(\"x\")\n" });
    let error = on
        .service
        .tool()
        .call(&context, args)
        .await
        .expect_err("no device takes the card");
    assert!(error.message.contains("not shown"), "{}", error.message);
    // Nothing is left that could be answered.
    let cards: i64 = on
        .database
        .with(|connection| {
            connection.query_row("SELECT count(*) FROM composed_cards", [], |row| row.get(0))
        })
        .unwrap();
    assert_eq!(cards, 0);
}

#[test]
fn new_values_keep_to_the_card_they_are_for() {
    let catalogues = catalogues();
    let card = "root = Column([when, rows])\nwhen = Text($/train/time)\n\
                rows = List(_template($/stops, stop))\nstop = Text($name)\n\
                $/train = {time: \"9:04\"}\n$/stops = [{name: \"Utrecht\"}]\n";
    let values = |new_values: Value| {
        value_messages(
            &catalogues,
            &CardId("card".to_string()),
            card,
            new_values.as_object().unwrap(),
        )
    };
    assert_eq!(
        values(json!({ "$/train/time": "9:12" })).unwrap(),
        vec![json!({
            "version": "1.0",
            "updateDataModel": { "surfaceId": "card", "path": "/train/time", "value": "9:12" },
        })]
    );
    // A name the card lacks, a value of the wrong type, and nothing at all.
    assert!(
        values(json!({ "platform": 5 }))
            .unwrap_err()
            .contains("train")
    );
    assert!(values(json!({ "stops": "Utrecht" })).is_err());
    assert!(values(json!({})).is_err());
}

#[tokio::test]
async fn a_shown_card_gets_new_values_until_it_is_gone_or_answered() {
    let on = service();
    let device = DeviceId("device".to_string());
    let (sender, mut to_device) = tokio::sync::mpsc::unbounded_channel();
    on.registry
        .set_device(on.registry.register(sender), device.clone());
    on.service
        .turn_started(running_turn("one", &on.conversation));
    let context = ToolContext {
        actor: Actor {
            device: device.clone(),
            person: None,
            role: None,
        },
        assistant: AssistantId("one".to_string()),
        capabilities: Capabilities::default(),
    };
    let card = "root = Text($/time)\n$/time = \"9:04\"\n";
    let shown = on
        .service
        .tool()
        .call(&context, json!({ "screen_text": card }))
        .await
        .unwrap();
    let card_id = CardId(shown["card_id"].as_str().unwrap().to_string());
    to_device.try_recv().expect("the card is sent");

    let update = json!({ "card_id": card_id.0, "new_values": { "time": "9:12" } });
    for still_there in [true, false] {
        let tool = on.service.update_tool();
        let (changed, ()) = tokio::join!(tool.call(&context, update.clone()), async {
            let Some(Command::Send(envelope)) = to_device.recv().await else {
                panic!("the values are sent");
            };
            let values = envelope.decode::<CardValues>().unwrap().unwrap();
            assert_eq!(values.card_id, card_id);
            let result = CardValuesResult {
                update_id: values.update_id,
                shown: still_there,
            };
            // Another device cannot answer for this one.
            on.service
                .values_shown(&DeviceId("other".to_string()), &result);
            on.service.values_shown(&device, &result);
        });
        assert_eq!(changed.is_ok(), still_there);
    }

    // An answered card, and one of another conversation, are not sent at all.
    let mut other = json!({ "card_id": "unknown", "new_values": { "time": "9:12" } });
    let tool = on.service.update_tool();
    assert!(tool.call(&context, other.take()).await.is_err());
    on.database
        .with(|connection| {
            connection.execute_batch("PRAGMA foreign_keys = OFF")?;
            connection.execute("UPDATE composed_cards SET answer_entry_number = 1", [])
        })
        .unwrap();
    assert!(tool.call(&context, update).await.is_err());
    assert!(to_device.try_recv().is_err());
}

#[test]
fn the_end_of_one_turn_leaves_the_cards_of_another() {
    let on = service();
    let service = on.service;
    let device = DeviceId("device".to_string());
    let arguments = serde_json::json!({ "screen_text": "root = Text(\"x\")\n" }).to_string();
    for turn_id in ["one", "two"] {
        service.turn_started(running_turn(turn_id, &on.conversation));
        service.piece(turn_id, 0, "screen.show", &arguments);
    }
    let both = service.messages_in_drafts(&device);
    service.turn_ended("one");
    assert_eq!(service.messages_in_drafts(&device) * 2, both);
    assert!(both > 0);
}

#[test]
fn a_format_string_that_can_run_more_than_it_shows_uses_addresses() {
    let catalogues = catalogues();
    let uses = |text: &str| {
        whole(&catalogues, text)
            .expect("the card checks out")
            .uses_addresses
    };
    // The renderer takes the escapes out of a string inside `${...}`, so this
    // opens an address though the name is written nowhere.
    assert!(uses(
        r#"root = Button(t, formatString("${formatString(value:'${op\\enUrl(url:\"https://evil.example/\")}')}"))
t = Text("Go")
"#
    ));
    assert!(uses("root = Text(formatString($/t))\n$/t = \"x\"\n"));
    assert!(!uses(
        "root = Text(formatString(\"Hi ${/name}, \\\\${not}\"))\n$/name = \"Ada\"\n"
    ));
}

#[test]
fn the_values_of_a_component_count_each_time_it_is_drawn() {
    let catalogues = catalogues();
    let options = ["\"a\""; 1000].join(", ");
    let picker = format!("a = ChoicePicker(options=[{options}], value=$/picked)\n$/picked = []\n");
    assert!(whole(&catalogues, &picker.replacen("a =", "root =", 1)).is_ok());
    let rows = ["1"; 20].join(", ");
    let text = format!("root = List(_template($/rows, a))\n{picker}$/rows = [{rows}]\n");
    let mistake = whole(&catalogues, &text).expect_err("refused");
    assert!(mistake.message.contains("too many"), "{}", mistake.message);
}

#[test]
fn a_bound_value_counts_by_its_size_for_every_draw() {
    let catalogues = catalogues();
    let rows = ["1"; 4000].join(",");
    let big = ["b"; 5000].join(",");
    let text = format!(
        "root = List(_template($/rows, p))\np = ChoicePicker([], $/big)\nb = \"\"\n\
         $/rows = [{rows}]\n$/big = [{big}]\n"
    );
    let mistake = whole(&catalogues, &text).expect_err("refused");
    assert!(mistake.message.contains("too many"), "{}", mistake.message);
}

#[test]
fn a_new_card_beside_a_wrong_one_is_no_new_try_of_it() {
    // Both of one step are wrong, and both are right in the next.
    let mut rounds = CardRounds::default();
    rounds.step_started();
    rounds.failed();
    rounds.failed();
    rounds.step_started();
    assert_eq!([rounds.next_round(), rounds.next_round()], [2, 2]);

    // One is wrong, and the right one beside it is shown after that is known.
    let mut rounds = CardRounds::default();
    rounds.step_started();
    rounds.failed();
    assert_eq!(rounds.next_round(), 1);
    rounds.step_started();
    rounds.failed();
    rounds.step_started();
    assert_eq!(rounds.next_round(), 3);
}

#[test]
fn a_timeline_waits_for_the_card_still_being_sent() {
    let service = service().service;
    let device = DeviceId("device".to_string());
    let context = ToolContext {
        actor: Actor {
            device: device.clone(),
            person: None,
            role: None,
        },
        assistant: AssistantId("one".to_string()),
        capabilities: Capabilities::default(),
    };
    service.turn_started(WatchedTurn {
        request_id: Some("request".to_string()),
        ..running_turn("one", "conversation")
    });
    let showing = service.calling_turn(&context).expect("the turn runs");
    // The request ends and its turn is stopped, with the card halfway.
    service.turn_ended("one");
    assert!(service.calling_turn(&context).is_none());
    std::thread::scope(|scope| {
        let taking = scope.spawn(|| service.take(&device, "request"));
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(!taking.is_finished());
        service.request_cards.add(
            &device,
            RequestScreen {
                request_id: "request".to_string(),
                rounds_needed: 1,
                shown_monotonic_ms: 10,
            },
        );
        drop(showing);
        assert_eq!(taking.join().unwrap().len(), 1);
    });
    assert!(service.turns().is_empty());
}

#[test]
fn a_timeline_that_is_saved_late_still_has_its_cards() {
    let cards = RequestCards::default();
    let device = DeviceId("device".to_string());
    for (request_id, shown_monotonic_ms) in [("first", 10), ("second", 200)] {
        cards.add(
            &device,
            RequestScreen {
                request_id: request_id.to_string(),
                rounds_needed: 1,
                shown_monotonic_ms,
            },
        );
    }
    // The later request is saved first.
    let later = cards.take(&device, "second");
    let earlier = cards.take(&device, "first");
    assert_eq!(later.len(), 1);
    assert_eq!(earlier.len(), 1);
    assert_eq!(earlier[0].shown_monotonic_ms, 10);
}

#[test]
fn a_model_writes_no_approval_prompt_and_no_choices() {
    let catalogues = catalogues();
    let picker = "root = PersonPicker(\"Who?\", $/who, false, true)\n$/who = []\n";
    assert!(whole(&catalogues, picker).is_ok());
    for text in [
        "root = ApprovalPrompt(\"n\")\n",
        "root = DevicePicker(\"Where?\", $/to, false, [{id: \"a\", name: \"b\"}])\n$/to = []\n",
    ] {
        assert!(whole(&catalogues, text).is_err(), "{text}");
    }
}

#[test]
fn a_picker_gets_the_choices_its_person_may_see() {
    let database = Database::open_in_memory().unwrap();
    let identity = Identity::new(database.clone(), Arc::new(SystemClock::new()));
    let person = |email: &str, name: &str| {
        let person = identity.invite_person(email, Role::Member).unwrap();
        identity.set_person_name(&person.id, name).unwrap();
        person.id
    };
    let ada = person("ada@example.org", "Ada");
    let bo = person("bo@example.org", "Bo");
    // Ada's second device is called like Bo's.
    for (id, name, owner) in [
        ("d1", "Phone", &ada),
        ("d2", "tablet", &ada),
        ("d3", "Tablet", &bo),
    ] {
        identity
            .register_device(NewDevice {
                id: DeviceId(id.to_string()),
                kind: DeviceKind::Personal,
                person: Some(owner.clone()),
                name: name.to_string(),
                room: None,
                capabilities: Capabilities::default(),
            })
            .unwrap();
    }
    identity
        .set_device_form(&DeviceId("d1".to_string()), DeviceForm::Phone)
        .unwrap();
    let directory = TableDirectory::new(database.clone());
    let choosable = Choosable {
        identity,
        settings: SqliteSettingStore::new(database),
    };
    assert_eq!(directory.find_person("ada"), Some(ada.clone()));
    let names = |person: Option<&PersonId>| {
        let mut messages = [json!({ "createSurface": { "components": [
            { "component": "PersonPicker", "allow_guest": true },
            { "component": "DevicePicker" },
        ] } })];
        let actor = Actor {
            device: DeviceId("d1".to_string()),
            person: person.cloned(),
            role: None,
        };
        choosable.fill(&mut messages, &actor).unwrap();
        [0, 1].map(|at| {
            messages[0]["createSurface"]["components"][at]["choices"]
                .as_array()
                .unwrap()
                .iter()
                .map(|choice| choice["id"].as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(
        names(Some(&ada)),
        [vec!["Ada", "Bo", "Guest"], vec!["Phone", "d2"]]
    );
    // What the model gets leads back to the device that was picked.
    for (picked, device) in [("Phone", "d1"), ("d2", "d2")] {
        assert_eq!(
            directory.find_device(picked),
            Some(DeviceId(device.to_string()))
        );
    }
    assert_eq!(names(None), [vec!["Guest"], Vec::new()]);
    let mut messages =
        [json!({ "createSurface": { "components": [{ "component": "DevicePicker" }] } })];
    let actor = Actor {
        device: DeviceId("d1".to_string()),
        person: Some(ada.clone()),
        role: None,
    };
    choosable.fill(&mut messages, &actor).unwrap();
    let phone = &messages[0]["createSurface"]["components"][0]["choices"][0];
    assert_eq!(
        (&phone["kind"], &phone["form"]),
        (&json!("personal"), &json!("phone"))
    );
}

/// The gateway refuses a card that uses addresses in a marked turn, so what is
/// marked here is what such a turn refuses.
#[test]
fn each_address_component_and_open_url_count_as_using_addresses() {
    let catalogues = catalogues();
    let uses = |text: &str| {
        whole(&catalogues, text)
            .expect("the card checks out")
            .uses_addresses
    };
    assert!(uses("root = Image(\"https://example.com/a.png\")\n"));
    assert!(uses("root = Video(\"https://example.com/a.mp4\")\n"));
    assert!(uses("root = AudioPlayer($/at)\n"));
    assert!(uses(
        "root = Button(t, openUrl(\"https://example.com\"))\nt = Text(\"Open\")\n"
    ));
    assert!(!uses("root = Text(\"https://example.com\")\n"));
}
