//! Small fake OpenSubsonic, Jellyfin and YouTube servers for the tests, on local
//! ports. They check the login, answer the calls the clients make and serve one
//! small "audio file" of 100 bytes, with `Range`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, RawQuery, State};
use axum::http::header::{ACCEPT_RANGES, AUTHORIZATION, CONTENT_RANGE, CONTENT_TYPE, RANGE};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::{Value, json};
use tokio::net::TcpListener;

use super::opensubsonic::login_token;

/// One call a fake server got.
#[derive(Clone, Debug)]
pub struct Seen {
    pub path: String,
    pub query: HashMap<String, String>,
    pub range: Option<String>,
}

type Log = Arc<Mutex<Vec<Seen>>>;

/// A running fake server.
pub struct Fake {
    /// Its address, without a trailing slash.
    pub base_url: String,
    log: Log,
}

impl Fake {
    /// The calls it got, in order.
    pub fn seen(&self) -> Vec<Seen> {
        self.log.lock().unwrap().clone()
    }
}

async fn serve(app: Router, log: Log) -> Fake {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    Fake {
        base_url: format!("http://127.0.0.1:{port}"),
        log,
    }
}

fn parse(query: Option<String>) -> HashMap<String, String> {
    let query = query.unwrap_or_default();
    reqwest::Url::parse(&format!("http://fake/?{query}"))
        .unwrap()
        .query_pairs()
        .into_owned()
        .collect()
}

fn note(log: &Log, path: &str, query: &HashMap<String, String>, headers: &HeaderMap) {
    log.lock().unwrap().push(Seen {
        path: path.to_owned(),
        query: query.clone(),
        range: headers
            .get(RANGE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned),
    });
}

fn json_response(status: StatusCode, body: Value) -> Response {
    (
        status,
        [(CONTENT_TYPE, "application/json")],
        body.to_string(),
    )
        .into_response()
}

/// The 100 bytes `0..100`, or the part of them a `Range` asks for.
fn audio(headers: &HeaderMap, content_type: &str) -> Response {
    let bytes: Vec<u8> = (0..100).collect();
    let range = headers
        .get(RANGE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("bytes="))
        .and_then(|value| value.split_once('-'));
    if let Some((start, end)) = range {
        let start: usize = start.parse().unwrap();
        let end = end.parse::<usize>().unwrap_or(99).min(99);
        return (
            StatusCode::PARTIAL_CONTENT,
            [
                (CONTENT_TYPE, content_type.to_owned()),
                (CONTENT_RANGE, format!("bytes {start}-{end}/100")),
                (ACCEPT_RANGES, "bytes".to_owned()),
            ],
            bytes[start..=end].to_vec(),
        )
            .into_response();
    }
    (
        StatusCode::OK,
        [
            (CONTENT_TYPE, content_type.to_owned()),
            (ACCEPT_RANGES, "bytes".to_owned()),
        ],
        bytes,
    )
        .into_response()
}

// ---------------------------------------------------------------------------
// OpenSubsonic
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct SubsonicState {
    user: String,
    password: String,
    log: Log,
}

fn subsonic_song(id: &str, title: &str) -> Value {
    json!({"id": id, "title": title, "artist": "Tester", "album": "Tones",
           "duration": 3, "coverArt": "c1"})
}

fn subsonic_album() -> Value {
    json!({"id": "a1", "name": "Tones", "artist": "Tester", "year": 2020,
           "songCount": 2, "coverArt": "c1"})
}

fn subsonic_ok(mut body: Value) -> Response {
    body["status"] = json!("ok");
    json_response(StatusCode::OK, json!({ "subsonic-response": body }))
}

async fn subsonic(
    State(state): State<SubsonicState>,
    Path(endpoint): Path<String>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
) -> Response {
    let query = parse(query);
    note(&state.log, &endpoint, &query, &headers);
    let expected = login_token(&state.password, query.get("s").map_or("", String::as_str));
    if query.get("u") != Some(&state.user) || query.get("t") != Some(&expected) {
        return json_response(
            StatusCode::OK,
            json!({"subsonic-response": {"status": "failed",
                "error": {"code": 40, "message": "Wrong username or password"}}}),
        );
    }
    let wants = |key: &str| query.get(key).is_some_and(|count| count != "0");
    match endpoint.as_str() {
        "ping" => subsonic_ok(json!({})),
        "search3" => {
            let mut result = json!({});
            if wants("songCount") {
                result["song"] = json!([subsonic_song("s1", "Tone A")]);
            }
            if wants("albumCount") {
                result["album"] = json!([subsonic_album()]);
            }
            subsonic_ok(json!({ "searchResult3": result }))
        }
        "getAlbum" => {
            let mut album = subsonic_album();
            album["song"] = json!([subsonic_song("s1", "Tone A"), subsonic_song("s2", "Tone B")]);
            subsonic_ok(json!({ "album": album }))
        }
        "getArtists" => subsonic_ok(json!({"artists": {"index": [{"name": "T", "artist": [
            {"id": "r1", "name": "Tester", "albumCount": 1},
            {"id": "r2", "name": "Tom", "albumCount": 3},
        ]}]}})),
        "getAlbumList2" => subsonic_ok(json!({"albumList2": {"album": [subsonic_album()]}})),
        "getArtist" => subsonic_ok(json!({"artist": {"id": "r1", "album": [subsonic_album()]}})),
        // The ids `html` and `svg` make the fake send what the route must not pass on.
        "stream" if query.get("id").is_some_and(|id| id == "html") => audio(&headers, "text/html"),
        "getCoverArt" if query.get("id").is_some_and(|id| id == "svg") => {
            audio(&headers, "image/svg+xml")
        }
        "stream" => audio(&headers, "audio/mpeg"),
        "getCoverArt" => audio(&headers, "image/jpeg"),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

/// A fake OpenSubsonic server for one account.
pub async fn fake_opensubsonic(user: &str, password: &str) -> Fake {
    let log = Log::default();
    let state = SubsonicState {
        user: user.to_owned(),
        password: password.to_owned(),
        log: log.clone(),
    };
    let app = Router::new()
        .route("/rest/{endpoint}", get(subsonic))
        .with_state(state);
    serve(app, log).await
}

// ---------------------------------------------------------------------------
// Jellyfin
// ---------------------------------------------------------------------------

/// The access token the fake Jellyfin gives, and the user id it signs in.
pub const JELLYFIN_TOKEN: &str = "jf-token";
pub const JELLYFIN_USER_ID: &str = "11111111111111111111111111111111";

/// The ids of the fake Jellyfin's items. Jellyfin's ids are GUIDs.
pub const JELLYFIN_ALBUM_ID: &str = "22222222-2222-2222-2222-222222222222";
pub const JELLYFIN_TRACK_ID: &str = "33333333333333333333333333333331";
pub const JELLYFIN_TRACK_B_ID: &str = "33333333333333333333333333333332";
pub const JELLYFIN_ARTIST_ID: &str = "44444444444444444444444444444444";

#[derive(Clone)]
struct JellyfinState {
    user: String,
    password: String,
    log: Log,
}

fn jellyfin_track(id: &str, name: &str) -> Value {
    json!({"Id": id, "Name": name, "Artists": ["Tester"], "Album": "Tones",
           "AlbumId": JELLYFIN_ALBUM_ID, "AlbumPrimaryImageTag": "x", "ImageTags": {},
           "RunTimeTicks": 30_000_000u64})
}

fn jellyfin_album() -> Value {
    json!({"Id": JELLYFIN_ALBUM_ID, "Name": "Tones", "AlbumArtist": "Tester",
           "ProductionYear": 2020, "ChildCount": 2, "ImageTags": {"Primary": "x"}})
}

async fn jellyfin_sign_in(State(state): State<JellyfinState>, body: Bytes) -> Response {
    let body: Value = serde_json::from_slice(&body).unwrap();
    if body["Username"] == state.user.as_str() && body["Pw"] == state.password.as_str() {
        json_response(
            StatusCode::OK,
            json!({"AccessToken": JELLYFIN_TOKEN, "User": {"Id": JELLYFIN_USER_ID}}),
        )
    } else {
        StatusCode::UNAUTHORIZED.into_response()
    }
}

async fn jellyfin(
    State(state): State<JellyfinState>,
    uri: Uri,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
) -> Response {
    let query = parse(query);
    note(&state.log, uri.path(), &query, &headers);
    let signed_in = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.contains(&format!("Token=\"{JELLYFIN_TOKEN}\"")));
    if !signed_in {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let path = uri.path();
    let items = |items: Vec<Value>| json_response(StatusCode::OK, json!({ "Items": items }));
    match path {
        "/Users/Me" => json_response(StatusCode::OK, json!({"Id": JELLYFIN_USER_ID})),
        "/Items" if query.contains_key("parentId") => items(vec![
            jellyfin_track(JELLYFIN_TRACK_ID, "Tone A"),
            jellyfin_track(JELLYFIN_TRACK_B_ID, "Tone B"),
        ]),
        "/Items" if query.get("includeItemTypes").map(String::as_str) == Some("Audio") => {
            items(vec![jellyfin_track(JELLYFIN_TRACK_ID, "Tone A")])
        }
        "/Items" => items(vec![jellyfin_album()]),
        "/Artists/AlbumArtists" => items(vec![json!({"Id": JELLYFIN_ARTIST_ID, "Name": "Tester"})]),
        _ if path.ends_with("/stream") => audio(&headers, "audio/flac"),
        _ if path.ends_with("/Images/Primary") => audio(&headers, "image/jpeg"),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

/// A fake Jellyfin server for one account.
pub async fn fake_jellyfin(user: &str, password: &str) -> Fake {
    let log = Log::default();
    let state = JellyfinState {
        user: user.to_owned(),
        password: password.to_owned(),
        log: log.clone(),
    };
    let app = Router::new()
        .route("/Users/AuthenticateByName", post(jellyfin_sign_in))
        .fallback(jellyfin)
        .with_state(state);
    serve(app, log).await
}

// ---------------------------------------------------------------------------
// YouTube
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct YouTubeState {
    api_key: String,
    log: Log,
}

async fn youtube(
    State(state): State<YouTubeState>,
    uri: Uri,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
) -> Response {
    let query = parse(query);
    note(&state.log, uri.path(), &query, &headers);
    if query.get("key") != Some(&state.api_key) {
        return json_response(
            StatusCode::FORBIDDEN,
            json!({"error": {"message": "API key not valid"}}),
        );
    }
    match uri.path() {
        "/search" => json_response(
            StatusCode::OK,
            json!({"items": [{"id": {"videoId": "vid1"}, "snippet": {
                "title": "Clip", "channelTitle": "Chan",
                "thumbnails": {"medium": {"url": "https://img.example/vid1.jpg"}}}}]}),
        ),
        "/videos" => json_response(StatusCode::OK, json!({"items": [{"id": "dQw4w9WgXcQ"}]})),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

/// A fake YouTube API that accepts one key.
pub async fn fake_youtube(api_key: &str) -> Fake {
    let log = Log::default();
    let state = YouTubeState {
        api_key: api_key.to_owned(),
        log: log.clone(),
    };
    let app = Router::new().fallback(youtube).with_state(state);
    serve(app, log).await
}
