//! The media sources against fake servers.

use std::sync::Arc;

use heem_core::ports::media::{MediaFindKind, MediaSearch};
use heem_core::ports::permission::{Actor, Role};
use heem_protocol::ids::{DeviceId, PersonId};
use heem_protocol::media::{
    MediaFind, MediaFound, MediaPlay, MediaPlayReady, MediaPlayback, MediaSourceConnect,
    MediaSourceKind, MediaSourceRemove,
};
use heem_protocol::{Envelope, Message, MessageId};
use tokio::net::TcpListener;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use super::jellyfin::JellyfinClient;
use super::opensubsonic::{OpenSubsonicClient, login_token};
use super::play_tokens::PlayKind;
use super::testing::{
    JELLYFIN_ALBUM_ID, JELLYFIN_ARTIST_ID, JELLYFIN_TOKEN, JELLYFIN_TRACK_ID, JELLYFIN_USER_ID,
    fake_jellyfin, fake_opensubsonic, fake_youtube,
};
use super::youtube::YouTubeClient;
use super::{InMemoryMediaSourceStore, MediaService, MediaSourceStore, route, secret_name};
use crate::connection::{Command, Registry};
use crate::vault::Vault;

struct World {
    service: Arc<MediaService>,
    store: Arc<InMemoryMediaSourceStore>,
    vault: Vault,
    replies: UnboundedReceiver<Command>,
    _dir: tempfile::TempDir,
}

fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(dir.path().join("vault.json")).unwrap();
    let registry = Arc::new(Registry::new());
    let (commands, replies) = unbounded_channel();
    let connection = registry.register(commands);
    registry.set_device(connection, DeviceId("d1".into()));
    let store = Arc::new(InMemoryMediaSourceStore::new());
    let service = Arc::new(MediaService::new(store.clone(), vault.clone(), registry));
    World {
        service,
        store,
        vault,
        replies,
        _dir: dir,
    }
}

impl World {
    async fn send<M: Message>(&mut self, actor: &Actor, message: M) -> Envelope {
        let envelope = Envelope::new(MessageId(1), &message).unwrap();
        assert!(self.service.handle(actor, true, &envelope).await.unwrap());
        match self.replies.try_recv().unwrap() {
            Command::Send(reply) => reply,
            other => panic!("not a reply: {other:?}"),
        }
    }
}

fn actor(role: Role) -> Actor {
    Actor {
        device: DeviceId("d1".into()),
        person: Some(PersonId("ann".into())),
        role: Some(role),
    }
}

fn connect(base_url: &str, password: &str) -> MediaSourceConnect {
    MediaSourceConnect {
        source_kind: MediaSourceKind::OpenSubsonic,
        display_name: "Home music".into(),
        base_url: Some(base_url.to_owned()),
        account_name: Some("ian".into()),
        secret: password.to_owned(),
    }
}

#[tokio::test]
async fn the_opensubsonic_client_signs_in_searches_and_browses() {
    // The example of the Subsonic API documentation.
    assert_eq!(
        login_token("sesame", "c19b2d"),
        "26719a1196d2a940705a59634eb18eab"
    );
    let fake = fake_opensubsonic("ian", "secret").await;
    let http = reqwest::Client::new();
    let client = OpenSubsonicClient::new(http.clone(), &fake.base_url, "ian", "secret");
    client.ping().await.unwrap();

    let tracks = client.search("tone").await.unwrap();
    assert_eq!(tracks.len(), 1);
    let track = &tracks[0];
    assert_eq!(track.track_id, "s1");
    assert_eq!(track.title, "Tone A");
    assert_eq!(track.artist_name.as_deref(), Some("Tester"));
    assert_eq!(track.album_name.as_deref(), Some("Tones"));
    assert_eq!(track.duration_seconds, Some(3));
    assert_eq!(track.cover_id.as_deref(), Some("c1"));
    // The login is a token and a salt: the password is never sent.
    let search = fake
        .seen()
        .into_iter()
        .find(|s| s.path == "search3")
        .unwrap();
    assert_eq!(search.query["songCount"], "10");
    assert!(search.query.contains_key("t") && search.query.contains_key("s"));
    assert!(!search.query.contains_key("p"));
    assert!(!search.query.values().any(|value| value == "secret"));

    let (album, tracks) = client.album_tracks("a1").await.unwrap();
    assert_eq!(
        (album.album_name.as_str(), album.release_year),
        ("Tones", Some(2020))
    );
    assert_eq!(tracks.len(), 2);
    assert_eq!(
        client.search_albums("tones").await.unwrap()[0].album_id,
        "a1"
    );
    let artists = client.artists(1, 5).await.unwrap();
    assert_eq!(artists.len(), 1);
    assert_eq!(artists[0].artist_name, "Tom");
    assert_eq!(client.albums(None, 0, 10).await.unwrap().len(), 1);
    assert_eq!(client.albums(Some("r1"), 0, 10).await.unwrap().len(), 1);

    let wrong = OpenSubsonicClient::new(http, &fake.base_url, "ian", "nope");
    assert!(wrong.ping().await.is_err());
}

#[tokio::test]
async fn the_jellyfin_client_signs_in_searches_and_browses() {
    let fake = fake_jellyfin("ian", "secret").await;
    let http = reqwest::Client::new();
    assert!(
        JellyfinClient::authenticate(&http, &fake.base_url, "ian", "nope")
            .await
            .is_err()
    );
    let (token, user_id) = JellyfinClient::authenticate(&http, &fake.base_url, "ian", "secret")
        .await
        .unwrap();
    assert_eq!(
        (token.as_str(), user_id.as_str()),
        (JELLYFIN_TOKEN, JELLYFIN_USER_ID)
    );

    let client = JellyfinClient::new(http.clone(), &fake.base_url, &token, &user_id);
    client.ping().await.unwrap();
    let tracks = client.search("tone").await.unwrap();
    assert_eq!(tracks.len(), 1);
    let track = &tracks[0];
    assert_eq!(track.title, "Tone A");
    assert_eq!(track.artist_name.as_deref(), Some("Tester"));
    assert_eq!(track.duration_seconds, Some(3));
    // The track has no picture of its own: it shows its album's.
    assert_eq!(track.cover_id.as_deref(), Some(JELLYFIN_ALBUM_ID));
    let search = fake
        .seen()
        .into_iter()
        .find(|s| s.path == "/Items")
        .unwrap();
    assert_eq!(search.query["userId"], JELLYFIN_USER_ID);
    assert_eq!(search.query["limit"], "10");

    let (album, tracks) = client.album_tracks(JELLYFIN_ALBUM_ID).await.unwrap();
    assert_eq!(album.track_count, Some(2));
    assert_eq!(tracks.len(), 2);
    assert_eq!(
        client.artists(0, 10).await.unwrap()[0].artist_name,
        "Tester"
    );
    assert_eq!(
        client
            .albums(Some(JELLYFIN_ARTIST_ID), 0, 10)
            .await
            .unwrap()
            .len(),
        1
    );
    let request = client.stream_request(JELLYFIN_TRACK_ID).unwrap();
    assert!(
        request.headers()["authorization"]
            .to_str()
            .unwrap()
            .contains(JELLYFIN_TOKEN)
    );

    let wrong = JellyfinClient::new(http, &fake.base_url, "other", &user_id);
    assert!(wrong.ping().await.is_err());
}

#[test]
fn a_jellyfin_id_cannot_reach_another_path() {
    // The server may sit under a path of its own.
    let client = JellyfinClient::new(
        reqwest::Client::new(),
        "http://host:8096/jellyfin/",
        "token",
        JELLYFIN_USER_ID,
    );
    let request = client.stream_request(JELLYFIN_TRACK_ID).unwrap();
    assert_eq!(
        request.url().path(),
        format!("/jellyfin/Audio/{JELLYFIN_TRACK_ID}/stream")
    );
    // GUIDs with and without dashes are fine. Anything else is refused,
    // before a request is made.
    assert!(client.cover_request(JELLYFIN_ALBUM_ID).is_ok());
    for bad in ["../Users/Me", "a/b", "t1", "", "%2e%2e", "?x=1"] {
        assert!(client.stream_request(bad).is_err(), "{bad}");
        assert!(client.cover_request(bad).is_err(), "{bad}");
    }
}

#[tokio::test]
async fn a_youtube_thumbnail_comes_from_the_fixed_host_by_the_video_id() {
    let client = YouTubeClient::new(reqwest::Client::new(), "http://127.0.0.1:1", "key");
    let request = client.cover_request("dQw4w9WgXcQ").unwrap();
    assert_eq!(request.url().host_str(), Some("i.ytimg.com"));
    assert_eq!(request.url().path(), "/vi/dQw4w9WgXcQ/mqdefault.jpg");
    assert!(request.url().query().is_none());
    assert!(client.cover_request("../x").is_err());
}

#[tokio::test]
async fn the_youtube_client_searches_with_the_key() {
    let fake = fake_youtube("yt-key").await;
    let http = reqwest::Client::new();
    let client = YouTubeClient::new(http.clone(), &fake.base_url, "yt-key");
    client.ping().await.unwrap();
    let items = client.search("src1", "clip").await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "Clip");
    assert_eq!(items[0].artist_name.as_deref(), Some("Chan"));
    assert_eq!(items[0].item_id, "vid1");
    let search = fake
        .seen()
        .into_iter()
        .find(|s| s.path == "/search")
        .unwrap();
    assert_eq!(search.query["videoEmbeddable"], "true");
    assert_eq!(search.query["maxResults"], "10");

    let wrong = YouTubeClient::new(http, &fake.base_url, "bad");
    let error = wrong.ping().await.unwrap_err();
    // The text of YouTube's answer is not passed on.
    assert!(!error.message.contains("API key not valid"));
    assert!(error.message.starts_with("YouTube did not accept"));
}

#[tokio::test]
async fn a_wrong_password_stores_nothing() {
    let fake = fake_opensubsonic("ian", "secret").await;
    let mut world = world();

    let denied = world
        .send(&actor(Role::Member), connect(&fake.base_url, "secret"))
        .await;
    assert_eq!(denied.kind, "permission.denied");

    let failed = world
        .send(&actor(Role::Admin), connect(&fake.base_url, "nope"))
        .await;
    assert_eq!(failed.kind, "media.source.tested");
    assert_eq!(failed.body["works"], false);
    assert!(world.store.list().unwrap().is_empty());
    assert!(world.vault.names().is_empty());

    let connected = world
        .send(&actor(Role::Admin), connect(&fake.base_url, "secret"))
        .await;
    assert_eq!(connected.kind, "media.source.connected");
    let source_id = connected.body["source"]["source_id"].as_str().unwrap();
    assert_eq!(
        world
            .vault
            .get(&secret_name(source_id, MediaSourceKind::OpenSubsonic))
            .as_deref(),
        Some("secret")
    );
    assert!(!connected.to_json().unwrap().contains("secret"));
}

#[tokio::test]
async fn the_stream_route_passes_range_on_and_answers_206() {
    let fake = fake_opensubsonic("ian", "secret").await;
    let mut world = world();
    let connected = world
        .send(&actor(Role::Admin), connect(&fake.base_url, "secret"))
        .await;
    assert_eq!(connected.kind, "media.source.connected");

    let found = world
        .service
        .search(
            MediaSearch {
                query: "tone".into(),
                find_kind: MediaFindKind::Track,
                source_id: None,
                with_screen: false,
            },
            false,
        )
        .await
        .unwrap();
    // What the assistant's tool gets holds no cover address and no token.
    assert!(found.items.iter().all(|item| item.cover_url.is_none()));
    assert!(!serde_json::to_string(&found).unwrap().contains("/media/"));

    // A device gets the stream address from `media.play`.
    let item_id = found.items[0].item_id.clone();
    let ready = world
        .send(
            &actor(Role::Member),
            MediaPlay {
                source_id: found.items[0].source_id.clone(),
                item_id,
            },
        )
        .await;
    assert_eq!(ready.kind, "media.play_ready");
    let ready: MediaPlayReady = ready.decode().unwrap().unwrap();
    let MediaPlayback::Stream { stream_url } = &ready.playback else {
        panic!("a music server item streams");
    };
    assert!(stream_url.starts_with("/media/stream/"));
    let cover_url = ready.cover_url.clone().unwrap();
    assert!(cover_url.starts_with("/media/cover/"));

    // A device's own `media.find` gets cover addresses.
    let device_found = world
        .send(
            &actor(Role::Member),
            MediaFind {
                query: "tone".into(),
                find_kind: MediaFindKind::Track,
                source_id: None,
            },
        )
        .await;
    let device_found: MediaFound = device_found.decode().unwrap().unwrap();
    assert!(
        device_found.items[0]
            .cover_url
            .as_deref()
            .is_some_and(|url| url.starts_with("/media/cover/"))
    );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = route::router(world.service.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let http = reqwest::Client::new();

    let response = http
        .get(format!("http://{address}{stream_url}"))
        .header("Range", "bytes=10-19")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 206);
    assert_eq!(response.headers()["content-range"], "bytes 10-19/100");
    assert_eq!(response.headers()["content-type"], "audio/mpeg");
    assert_eq!(response.headers()["accept-ranges"], "bytes");
    assert_eq!(
        response.bytes().await.unwrap().to_vec(),
        (10..20).collect::<Vec<u8>>()
    );
    let stream = fake
        .seen()
        .into_iter()
        .find(|s| s.path == "stream")
        .unwrap();
    assert_eq!(stream.range.as_deref(), Some("bytes=10-19"));
    assert_eq!(stream.query["format"], "raw");

    let whole = http
        .get(format!("http://{address}{stream_url}"))
        .send()
        .await
        .unwrap();
    assert_eq!(whole.status(), 200);
    assert_eq!(whole.bytes().await.unwrap().len(), 100);

    let cover = http
        .get(format!("http://{address}{cover_url}"))
        .send()
        .await
        .unwrap();
    assert_eq!(cover.headers()["content-type"], "image/jpeg");

    assert_eq!(cover.headers()["x-content-type-options"], "nosniff");

    // What is not audio or a raster picture is not passed on.
    let source_id = found.items[0].source_id.clone();
    let html = world
        .service
        .play_tokens
        .issue(&source_id, "html", PlayKind::Stream);
    let svg = world
        .service
        .play_tokens
        .issue(&source_id, "svg", PlayKind::Cover);
    for path in [
        format!("/media/stream/{html}"),
        format!("/media/cover/{svg}"),
    ] {
        let response = http
            .get(format!("http://{address}{path}"))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 502, "{path}");
        assert_eq!(response.headers()["x-content-type-options"], "nosniff");
    }

    // A cover token is no stream token, and an unknown token is nothing.
    let wrong_kind = stream_url.replace("/stream/", "/cover/");
    for path in [wrong_kind.as_str(), "/media/stream/unknown"] {
        let response = http
            .get(format!("http://{address}{path}"))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 404);
    }
}

#[tokio::test]
async fn an_address_with_a_login_a_query_or_a_fragment_is_refused() {
    let mut world = world();
    for address in [
        "http://ian:pw@127.0.0.1:1",
        "http://127.0.0.1:1/?key=1",
        "http://127.0.0.1:1/#x",
        "ftp://127.0.0.1",
        "file:///etc",
    ] {
        let reply = world
            .send(&actor(Role::Admin), connect(address, "secret"))
            .await;
        assert_eq!(reply.kind, "admin.refused", "{address}");
        assert!(!reply.to_json().unwrap().contains("pw@"));
    }
    assert!(world.store.list().unwrap().is_empty());
}

#[tokio::test]
async fn a_remove_waits_while_a_source_is_being_stored() {
    let fake = fake_opensubsonic("ian", "secret").await;
    let mut world = world();
    let connected = world
        .send(&actor(Role::Admin), connect(&fake.base_url, "secret"))
        .await;
    let remove = MediaSourceRemove {
        source_id: connected.body["source"]["source_id"]
            .as_str()
            .unwrap()
            .to_owned(),
    };
    let envelope = Envelope::new(MessageId(2), &remove).unwrap();
    let admin = actor(Role::Admin);

    let storing = world.service.storing.lock().await;
    let early = tokio::time::timeout(
        std::time::Duration::from_millis(50),
        world.service.handle(&admin, true, &envelope),
    )
    .await;
    assert!(early.is_err());
    assert_eq!(world.store.list().unwrap().len(), 1);
    drop(storing);

    let removed = world.send(&admin, remove).await;
    assert_eq!(removed.kind, "media.source.removed");
}

#[tokio::test]
async fn youtube_plays_only_a_video_id_on_a_device_with_a_screen() {
    let fake = fake_youtube("yt-key").await;
    let mut world = world();
    let service = Arc::into_inner(world.service).unwrap();
    world.service = Arc::new(service.with_youtube_base_url(&fake.base_url));
    let connected = world
        .send(
            &actor(Role::Admin),
            MediaSourceConnect {
                source_kind: MediaSourceKind::YouTube,
                display_name: "YouTube".into(),
                base_url: None,
                account_name: None,
                secret: "yt-key".into(),
            },
        )
        .await;
    assert_eq!(connected.kind, "media.source.connected");
    let play = |item_id: &str| MediaPlay {
        source_id: connected.body["source"]["source_id"]
            .as_str()
            .unwrap()
            .to_owned(),
        item_id: item_id.to_owned(),
    };
    let member = actor(Role::Member);

    let ready = world.send(&member, play("dQw4w9WgXcQ")).await;
    assert_eq!(ready.kind, "media.play_ready");
    let bad = world.send(&member, play("../x")).await;
    assert_eq!(bad.kind, "admin.refused");

    let envelope = Envelope::new(MessageId(2), &play("dQw4w9WgXcQ")).unwrap();
    assert!(
        world
            .service
            .handle(&member, false, &envelope)
            .await
            .unwrap()
    );
    let Ok(Command::Send(refused)) = world.replies.try_recv() else {
        panic!("no reply");
    };
    assert_eq!(refused.kind, "admin.refused");
}

#[tokio::test]
async fn a_failed_vault_leaves_a_row_to_remove_and_never_a_hidden_secret() {
    let fake = fake_opensubsonic("ian", "secret").await;
    let mut world = world();
    let connected = world
        .send(&actor(Role::Admin), connect(&fake.base_url, "secret"))
        .await;
    let source_id = connected.body["source"]["source_id"]
        .as_str()
        .unwrap()
        .to_owned();

    // The vault cannot be written.
    std::fs::remove_dir_all(world._dir.path()).unwrap();

    // Connecting: the row is taken back, so nothing is left at all.
    let failed = world
        .send(&actor(Role::Admin), connect(&fake.base_url, "secret"))
        .await;
    assert_eq!(failed.kind, "admin.refused");
    assert_eq!(world.store.list().unwrap().len(), 1);

    // Removing: the secret goes first. It failed, so the row is still there.
    let remove = || MediaSourceRemove {
        source_id: source_id.clone(),
    };
    let failed = world.send(&actor(Role::Admin), remove()).await;
    assert_eq!(failed.kind, "admin.refused");
    assert_eq!(world.store.list().unwrap().len(), 1);

    // A retry works once the vault does.
    std::fs::create_dir_all(world._dir.path()).unwrap();
    let removed = world.send(&actor(Role::Admin), remove()).await;
    assert_eq!(removed.kind, "media.source.removed");
    assert!(world.store.list().unwrap().is_empty());
    assert!(world.vault.names().is_empty());
}
