//! The joined path: the admin panel sets a new server up and the desktop pairs
//! and chats, both through a `Bridge` over a `RelayCore`, with the messages the
//! UI code sends. Only the AI provider is scripted.

#[path = "../common/mod.rs"]
mod common;
mod network;
mod ui;

use std::sync::Arc;
use std::time::Duration;

use common::client::code_sent_to;
use common::{SmtpSink, https_get};
use heem_bridge::native_network::PinnedNetwork;
use heem_core::fakes::{MemoryLastPage, MemorySignIn, ScriptedAiProvider};
use heem_core::ports::ai::{AiEvent, ChatRole, StopReason, ToolCall};
use heem_core::ports::network::Network;
use heem_protocol::assistants::AssistantsAssigned;
use heem_protocol::health::Pong;
use heem_protocol::people::PeopleListed;
use heem_protocol::session::{PageLocation, Welcome};
use heem_protocol::setup::{SetupNeeded, SetupRefused, SetupRefusedReason, SetupSaved};
use heem_protocol::signin::{CodeSent, Granted, SignInAccepted};
use heem_protocol::voice::{DeviceState, Speaker, VoiceState, VoiceText};
use heem_server::conversation::OPENROUTER_VAULT_SECRET_NAME;
use heem_server::{ServerConfig, start};
use network::TlsNetwork;
use serde_json::json;
use ui::Ui;

const MARKER: &str = "joined-path-admin-panel-marker";

/// How many mails reached an address so far.
fn mails_to(sink: &SmtpSink, email: &str) -> usize {
    let to = format!("To: <{}>", email.to_lowercase());
    sink.messages()
        .iter()
        .filter(|mail| mail.contains(&to))
        .count()
}

/// Wait until more than `before` mails reached an address.
async fn wait_for_mail(sink: &SmtpSink, email: &str, before: usize) {
    for _ in 0..100 {
        if mails_to(sink, email) > before {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no mail reached {email}");
}

#[tokio::test]
async fn the_panel_sets_the_server_up_and_the_desktop_chats() {
    let data = tempfile::tempdir().unwrap();
    let admin_dir = tempfile::tempdir().unwrap();
    std::fs::write(
        admin_dir.path().join("index.html"),
        format!("<html><body>{MARKER}</body></html>"),
    )
    .unwrap();
    let mut config = ServerConfig::new(data.path());
    config.https_port = 0;
    config.http_port = 0;
    config.announce_on_mdns = false;
    config.admin_dir = Some(admin_dir.path().to_path_buf());
    let server = start(config).await.expect("the server starts");
    let sink = SmtpSink::start().await;

    // 1. The server serves the panel.
    let page = https_get(&server, &server.ca_certificate_pem, "/").await;
    assert_eq!(page.status, 200);
    assert!(page.body.contains(MARKER), "{}", page.body);
    // An address of the panel gives it too. Nothing else does.
    for (path, status) in [
        ("/devices/some-device", 200),
        ("/ai-tools", 200),
        ("/assets/gone.js", 404),
        ("/vault/gone.js", 404),
        ("/people/some-person/photo/more", 404),
        ("/no-such-page", 404),
    ] {
        let page = https_get(&server, &server.ca_certificate_pem, path).await;
        assert_eq!(page.status, status, "{path}");
        assert_eq!(page.body.contains(MARKER), status == 200, "{path}");
    }

    let port = server.https_addr.port();
    let address = format!("wss://localhost:{port}/connection");
    // The panel runs in a browser, which trusts the server's authority.
    let panel_network = Arc::new(TlsNetwork {
        ca_pem: server.ca_certificate_pem.clone(),
        port,
    });
    // The desktop trusts only the server's key, whatever the authority.
    let desktop_network = Arc::new(PinnedNetwork::new(Some(
        server.server_key_fingerprint.clone(),
    )));
    let desktop_address = format!("wss://127.0.0.1:{port}/connection");

    // A wrong pin is refused, although the server's certificate is valid.
    assert!(
        PinnedNetwork::new(Some("0".repeat(64)))
            .connect(&desktop_address)
            .await
            .is_err()
    );

    // 2. The panel: firstRun.ts, in its order.
    // The tab's temporary storage, which a reload of the page keeps.
    let tab_sign_in = Arc::new(MemorySignIn::new());
    let tab_last_page = Arc::new(MemoryLastPage::new());
    let mut panel = Ui::start_with_stores(
        panel_network.clone(),
        &address,
        tab_sign_in.clone(),
        tab_last_page.clone(),
    );
    let (needed, _) = panel.expect::<SetupNeeded>().await;
    assert!(!needed.mail_account_set);
    let _: SetupSaved = panel
        .ask(
            "setup.mail_account",
            json!({
                "host": "127.0.0.1",
                "port": sink.port,
                "security": "none",
                "username": "",
                "password": "",
                "from_address": "heem@example.org",
            }),
        )
        .await;
    // Before the first admin confirmed a code, the AI provider is refused.
    let early: SetupRefused = panel
        .ask(
            "setup.ai_provider",
            json!({
                "assistant_name": "Heem",
                "language": "en",
                "provider_name": "openrouter",
                "model_name": "test-model",
                "api_key": "sk-test-key",
                "household_address": "joneses.invalid",
            }),
        )
        .await;
    assert_eq!(early.reason, SetupRefusedReason::AdminNotSignedIn);
    assert_eq!(server.state.vault.get(OPENROUTER_VAULT_SECRET_NAME), None);
    let email = "admin@example.org";
    let _: CodeSent = panel.ask("signin.email", json!({ "email": email })).await;
    wait_for_mail(&sink, email, 0).await;
    let code = code_sent_to(&sink, email);
    let _: SignInAccepted = panel
        .ask("signin.code", json!({ "email": email, "code": code }))
        .await;
    let _: SetupSaved = panel
        .ask(
            "setup.household",
            json!({
                "household_name": "The Joneses",
                "interface_language": "en",
                "household_address": "joneses.invalid",
                "household_address_confirmed": true,
            }),
        )
        .await;
    // The panel registers this browser and tells its core where the page is.
    let panel_granted: Granted = panel
        .ask(
            "signin.register",
            json!({
                "kind": "personal",
                "form": "desktop",
                "name": "Browser",
                "capabilities": { "screen": true, "text_input": true },
            }),
        )
        .await;
    assert!(panel_granted.person.is_some());
    panel
        .send(
            "session.page_location",
            json!({ "location": "setup/ai_provider" }),
        )
        .await;
    // An unsupported provider is refused.
    let refused: SetupRefused = panel
        .ask(
            "setup.ai_provider",
            json!({
                "assistant_name": "Heem",
                "language": "en",
                "provider_name": "nowhere",
                "model_name": "test-model",
                "api_key": "sk-test-key",
                "household_address": "joneses.invalid",
            }),
        )
        .await;
    assert_eq!(refused.reason, SetupRefusedReason::ProviderNotSupported);
    // Claude Code and Codex are set up from their own page: a key sent with
    // them is refused and is not kept as OpenRouter's.
    for vendor_tool in ["claude_code", "codex"] {
        let refused: SetupRefused = panel
            .ask(
                "setup.ai_provider",
                json!({
                    "assistant_name": "Heem",
                    "language": "en",
                    "provider_name": vendor_tool,
                    "model_name": "sonnet",
                    "api_key": "sk-vendor-key",
                    "household_address": "joneses.invalid",
                }),
            )
            .await;
        assert_eq!(refused.reason, SetupRefusedReason::ProviderNotSupported);
        assert_eq!(server.state.vault.get(OPENROUTER_VAULT_SECRET_NAME), None);
    }
    // A name that nobody can say is refused: "Hey" alone would wake it.
    let refused: SetupRefused = panel
        .ask(
            "setup.ai_provider",
            json!({
                "assistant_name": " !? ",
                "language": "en",
                "provider_name": "openrouter",
                "model_name": "test-model",
                "api_key": "sk-test-key",
                "household_address": "joneses.invalid",
            }),
        )
        .await;
    assert_eq!(refused.reason, SetupRefusedReason::AssistantNameNotValid);
    assert_eq!(server.state.vault.get(OPENROUTER_VAULT_SECRET_NAME), None);
    // OpenRouter without a key, and none in the vault, is refused.
    let refused: SetupRefused = panel
        .ask(
            "setup.ai_provider",
            json!({
                "assistant_name": "Heem",
                "language": "en",
                "provider_name": "openrouter",
                "model_name": "test-model",
                "api_key": "",
                "household_address": "joneses.invalid",
            }),
        )
        .await;
    assert_eq!(refused.reason, SetupRefusedReason::ApiKeyMissing);

    // The page reloads: a new core over the same temporary storage. It signs in
    // with the kept credential, with no new code, and the set-up goes on.
    drop(panel);
    let mails_before_reload = mails_to(&sink, email);
    let mut panel =
        Ui::start_with_stores(panel_network.clone(), &address, tab_sign_in, tab_last_page);
    let (kept, _) = panel.expect::<PageLocation>().await;
    assert_eq!(kept.location, "setup/ai_provider");
    let (needed, _) = panel.expect::<SetupNeeded>().await;
    assert!(needed.mail_account_set);
    assert_eq!(mails_to(&sink, email), mails_before_reload);
    let _: SetupSaved = panel
        .ask(
            "setup.ai_provider",
            json!({
                "assistant_name": "Heem",
                "language": "en",
                "provider_name": "openrouter",
                "model_name": "test-model",
                "api_key": "sk-test-key",
                "household_address": "joneses.invalid",
            }),
        )
        .await;
    assert_eq!(
        server
            .state
            .vault
            .get(OPENROUTER_VAULT_SECRET_NAME)
            .as_deref(),
        Some("sk-test-key")
    );

    // 3. A scripted model stands in for OpenRouter.
    let provider = Arc::new(ScriptedAiProvider::new(vec![
        vec![
            AiEvent::ToolCall(ToolCall {
                id: "call-1".to_string(),
                name: "lists.add_item".to_string(),
                args: json!({ "list": "Shopping", "text": "eggs" }),
            }),
            AiEvent::Done {
                stop: StopReason::ToolCalls,
            },
        ],
        vec![
            AiEvent::Text("I've added eggs to Shopping.".to_string()),
            AiEvent::Done {
                stop: StopReason::Finished,
            },
        ],
    ]));
    server
        .state
        .conversations
        .providers()
        .insert("openrouter", provider.clone());

    // 4. The desktop: pairing.ts, in its order.
    let mut desktop = Ui::start(desktop_network.clone(), &desktop_address);
    let before = mails_to(&sink, email);
    let _: CodeSent = desktop.ask("signin.email", json!({ "email": email })).await;
    wait_for_mail(&sink, email, before).await;
    let code = code_sent_to(&sink, email);
    let _: SignInAccepted = desktop
        .ask("signin.code", json!({ "email": email, "code": code }))
        .await;
    let granted: Granted = desktop
        .ask(
            "signin.register",
            json!({
                "kind": "personal",
                "form": "desktop",
                "name": "Desktop",
                "capabilities": {
                    "screen": true,
                    "character": "live",
                    "text_input": true,
                    "microphone": false,
                    "speaker": false,
                    "wake_word_on_device": false,
                    "media": false,
                    "notifications_source": false,
                    "notifications_actions": false,
                    "clipboard": false,
                    "window_control": false,
                    "open_settings": false,
                    "start_applications": false,
                    "always_on": false,
                    "idle_screen": false,
                },
            }),
        )
        .await;
    assert!(granted.person.is_some());
    let (assigned, envelope) = desktop.expect::<AssistantsAssigned>().await;
    assert_eq!(envelope.re, None);
    assert_eq!(assigned.assistants.len(), 1);
    assert_eq!(assigned.assistants[0].name, "Heem");

    // 5. The desktop types to that assistant: conversation.ts.
    desktop
        .send(
            "voice.typed",
            json!({
                "assistant": assigned.assistants[0].assistant,
                "text": "Add eggs to the shopping list",
            }),
        )
        .await;
    let mut said = String::new();
    loop {
        let envelope = desktop.next().await;
        if let Some(Ok(text)) = envelope.decode::<VoiceText>() {
            if text.from == Speaker::Assistant {
                said.push_str(&text.append);
            }
        } else if let Some(Ok(state)) = envelope.decode::<VoiceState>()
            && state.state == DeviceState::Idle
        {
            break;
        }
    }
    assert_eq!(said, "I've added eggs to Shopping.");

    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].model, "test-model");
    let last = requests[1].messages.last().unwrap();
    assert_eq!(last.role, ChatRole::Tool);
    assert!(last.text.contains("eggs"));

    // 6. A returning admin in a new tab (empty storage), the server set up:
    // the welcome has no device and no set-up is offered (the pong comes after
    // anything the server sends first). The sign-in form signs in again.
    let mut tab = Ui::start_with_stores(
        panel_network,
        &address,
        Arc::new(MemorySignIn::new()),
        Arc::new(MemoryLastPage::new()),
    );
    let (welcome, _) = tab.expect::<Welcome>().await;
    assert_eq!(welcome.device, None);
    let _: Pong = tab.ask("health.ping", json!({})).await;
    let before = mails_to(&sink, email);
    let _: CodeSent = tab.ask("signin.email", json!({ "email": email })).await;
    wait_for_mail(&sink, email, before).await;
    let code = code_sent_to(&sink, email);
    let _: SignInAccepted = tab
        .ask("signin.code", json!({ "email": email, "code": code }))
        .await;
    let signed_in: Granted = tab
        .ask(
            "signin.register",
            json!({
                "kind": "personal",
                "form": "desktop",
                "name": "Browser",
                "capabilities": { "screen": true, "text_input": true },
            }),
        )
        .await;
    assert!(signed_in.person.is_some());
    let listed: PeopleListed = tab.ask("people.list", json!({})).await;
    assert_eq!(listed.people.len(), 1);
    assert_eq!(listed.people[0].email, email);
}
