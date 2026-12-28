//! Media sources against real servers. A test against a real source is
//! `#[ignore]`: it needs a running Navidrome or Jellyfin, or a YouTube key, and
//! reads its address and login from the environment. The one test that always
//! runs checks that the server offers `media.find` to the assistant.
//!
//! A live test starts the server in-process, signs in an admin with a real device
//! connection, connects the source with the real `media.source.connect`
//! message, runs the real `media.find` tool, asks `media.play` for the stream
//! address, and fetches the stream with a `Range` header.
//!
//! ```text
//! HEEM_TEST_SUBSONIC_URL=http://127.0.0.1:14533 HEEM_TEST_SUBSONIC_USER=heem \
//! HEEM_TEST_SUBSONIC_PASSWORD=... cargo nextest run -p heem-server \
//!   --test media_live --run-ignored only opensubsonic
//! ```
//!
//! Jellyfin: `HEEM_TEST_JELLYFIN_URL`, `_USER`, `_PASSWORD`. YouTube:
//! `HEEM_TEST_YOUTUBE_API_KEY`. The servers hold the tracks "Alpha Tone" and
//! friends, which are sine tones. `HEEM_TEST_MEDIA_QUERY` changes the search.

mod common;

use std::sync::Arc;

use common::client::TestClient;
use common::{SmtpSink, https_request, start_server};
use heem_core::fakes::ScriptedAiProvider;
use heem_core::ports::ai::{AiEvent, StopReason};
use heem_core::ports::permission::{Actor, Role};
use heem_core::ports::tool::{Tool, ToolContext};
use heem_protocol::ids::AssistantId;
use heem_protocol::media::{
    MediaPlay, MediaPlayReady, MediaPlayback, MediaSourceConnect, MediaSourceConnected,
    MediaSourceKind,
};
use heem_protocol::session::Capabilities;
use heem_protocol::voice::{DeviceState, Typed, VoiceState};
use heem_server::assistants::NewAssistant;
use serde_json::{Value, json};

#[tokio::test]
async fn the_server_offers_media_find_to_the_assistant() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut device = TestClient::connect(&server).await;
    device.hello(None).await;
    device.set_mail_account(&sink).await;
    let capabilities = Capabilities {
        media: true,
        ..Capabilities::default()
    };
    device
        .sign_in_personal_with(&sink, "admin@example.org", capabilities)
        .await;
    let assistant = server
        .state
        .assistants
        .create(NewAssistant::default_household(
            "Heem",
            "scripted",
            "test-model",
        ))
        .unwrap();
    let provider = Arc::new(ScriptedAiProvider::new(vec![vec![
        AiEvent::Text("Hello.".to_string()),
        AiEvent::Done {
            stop: StopReason::Finished,
        },
    ]]));
    server
        .state
        .conversations
        .providers()
        .insert("scripted", provider.clone());

    device
        .send(&Typed {
            about_email: None,
            conversation: None,
            assistant: assistant.id,
            text: "Hi".to_string(),
        })
        .await;
    while device.expect::<VoiceState>().await.0.state != DeviceState::Idle {}

    let offered = &provider.requests()[0].tools;
    assert!(
        offered.iter().any(|tool| tool.name == "media.find"),
        "{offered:?}"
    );
    server.shutdown().await;
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("set {name} to run this test"))
}

/// A signed-in admin device of a running server, with a media source connected.
struct Setup {
    server: heem_server::RunningServer,
    device: TestClient,
    context: ToolContext,
    tool: Arc<dyn Tool>,
    source_id: String,
    // Kept so the folders and the mail server outlive the test.
    _folder: tempfile::TempDir,
    _sink: SmtpSink,
}

/// Start the server, sign an admin in and connect one source.
async fn connect(connect: MediaSourceConnect) -> Setup {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut device = TestClient::connect(&server).await;
    device.hello(None).await;
    device.set_mail_account(&sink).await;
    let capabilities = Capabilities {
        screen: true,
        media: true,
        ..Capabilities::default()
    };
    let granted = device
        .sign_in_personal_with(&sink, "admin@example.org", capabilities.clone())
        .await;
    let connected: MediaSourceConnected = device.ask(&connect).await;
    let tool = heem_modules::media::tools(server.state.media.clone())
        .into_iter()
        .next()
        .expect("the media module has a tool");
    assert_eq!(tool.spec().name, "media.find");
    let context = ToolContext {
        actor: Actor {
            device: granted.device.clone(),
            person: granted.person.clone(),
            role: Some(Role::Admin),
        },
        assistant: AssistantId("live-test".to_string()),
        capabilities,
    };
    Setup {
        server,
        device,
        context,
        tool,
        source_id: connected.source.source_id,
        _folder: folder,
        _sink: sink,
    }
}

/// Run the tool and check that nothing in the result reaches a stream.
async fn find(setup: &Setup, find_kind: &str, query: &str) -> Value {
    let result = setup
        .tool
        .call(
            &setup.context,
            json!({ "query": query, "find_kind": find_kind }),
        )
        .await
        .expect("the tool answers");
    let text = result.to_string();
    assert!(!text.contains("/media/"), "no address in the tool result");
    assert!(
        !text.contains("stream_url"),
        "no playback in the tool result"
    );
    result
}

/// A music server: find a track, ask for playback, fetch the stream in ranges.
async fn play_from_music_server(connect_message: MediaSourceConnect, expected_title: &str) {
    let mut setup = connect(connect_message).await;
    let query = std::env::var("HEEM_TEST_MEDIA_QUERY").unwrap_or_else(|_| "Alpha".to_string());
    let found = find(&setup, "track", &query).await;
    let items = found["items"].as_array().expect("items");
    let item = items
        .iter()
        .find(|item| item["title"] == expected_title)
        .unwrap_or_else(|| panic!("{expected_title} is among {items:?}"));
    assert_eq!(item["source_id"], setup.source_id.as_str());
    let item_id = item["item_id"].as_str().unwrap().to_string();

    let ready: MediaPlayReady = setup
        .device
        .ask(&MediaPlay {
            source_id: setup.source_id.clone(),
            item_id,
        })
        .await;
    let MediaPlayback::Stream { stream_url } = ready.playback else {
        panic!("a music server plays as a stream");
    };
    assert!(stream_url.starts_with("/media/stream/"), "{stream_url}");

    let ca = setup.server.ca_certificate_pem.clone();
    let first = https_request(
        &setup.server,
        &ca,
        "GET",
        &stream_url,
        &[("Range", "bytes=0-1023")],
        &[],
    )
    .await;
    assert_eq!(first.status, 206, "{}", first.headers);
    assert_eq!(first.body_bytes.len(), 1024);
    let headers = first.headers.to_lowercase();
    assert!(
        headers.contains("content-range: bytes 0-1023/"),
        "{headers}"
    );
    // MP3: an ID3 tag, or a frame sync.
    let start = &first.body_bytes;
    assert!(
        start.starts_with(b"ID3") || (start[0] == 0xFF && start[1] & 0xE0 == 0xE0),
        "audio bytes, got {:02x?}",
        &start[..8]
    );

    // A second range further in, to see that the range is passed on.
    let second = https_request(
        &setup.server,
        &ca,
        "GET",
        &stream_url,
        &[("Range", "bytes=2048-3071")],
        &[],
    )
    .await;
    assert_eq!(second.status, 206);
    assert_eq!(second.body_bytes.len(), 1024);
    assert_ne!(first.body_bytes, second.body_bytes);

    // The cover goes through our server too, when the source has one.
    if let Some(cover_url) = ready.cover_url {
        assert!(cover_url.starts_with("/media/cover/"), "{cover_url}");
    }

    // An unknown token is not found.
    let unknown = https_request(&setup.server, &ca, "GET", "/media/stream/nope", &[], &[]).await;
    assert_eq!(unknown.status, 404);

    // An album search gives the album and its tracks.
    let album = find(&setup, "album", "Test Album").await;
    assert!(album["album"].is_object(), "{album}");
    assert_eq!(album["items"].as_array().map(Vec::len), Some(3));

    setup.server.shutdown().await;
}

#[tokio::test]
#[ignore = "needs a running Navidrome (HEEM_TEST_SUBSONIC_*)"]
async fn opensubsonic_find_play_and_range() {
    play_from_music_server(
        MediaSourceConnect {
            source_kind: MediaSourceKind::OpenSubsonic,
            display_name: "Live Navidrome".to_string(),
            base_url: Some(env("HEEM_TEST_SUBSONIC_URL")),
            account_name: Some(env("HEEM_TEST_SUBSONIC_USER")),
            secret: env("HEEM_TEST_SUBSONIC_PASSWORD"),
        },
        "Alpha Tone",
    )
    .await;
}

#[tokio::test]
#[ignore = "needs a running Jellyfin (HEEM_TEST_JELLYFIN_*)"]
async fn jellyfin_find_play_and_range() {
    play_from_music_server(
        MediaSourceConnect {
            source_kind: MediaSourceKind::Jellyfin,
            display_name: "Live Jellyfin".to_string(),
            base_url: Some(env("HEEM_TEST_JELLYFIN_URL")),
            account_name: Some(env("HEEM_TEST_JELLYFIN_USER")),
            secret: env("HEEM_TEST_JELLYFIN_PASSWORD"),
        },
        "Alpha Tone",
    )
    .await;
}

#[tokio::test]
#[ignore = "needs a YouTube Data API v3 key (HEEM_TEST_YOUTUBE_API_KEY)"]
async fn youtube_find_gives_a_video_id() {
    let mut setup = connect(MediaSourceConnect {
        source_kind: MediaSourceKind::YouTube,
        display_name: "Live YouTube".to_string(),
        base_url: None,
        account_name: None,
        secret: env("HEEM_TEST_YOUTUBE_API_KEY"),
    })
    .await;
    let found = find(&setup, "video", "relaxing piano music").await;
    let items = found["items"].as_array().expect("items");
    assert!(!items.is_empty(), "YouTube returned no videos");
    let video_id = items[0]["item_id"]
        .as_str()
        .expect("a video id")
        .to_string();
    assert!(!video_id.is_empty());

    let ready: MediaPlayReady = setup
        .device
        .ask(&MediaPlay {
            source_id: setup.source_id.clone(),
            item_id: video_id.clone(),
        })
        .await;
    assert_eq!(ready.playback, MediaPlayback::YouTube { video_id });
    setup.server.shutdown().await;
}
