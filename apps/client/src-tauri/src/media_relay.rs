//! The desktop's media relay: a small HTTP server on `127.0.0.1` for the
//! page's `<audio>`, cover pictures and YouTube frame. A `tauri://` page cannot
//! play from an address scheme of its own, a player cannot reach the pinned
//! server itself, and YouTube refuses a `tauri://` page.
//!
//! Every path starts with a random key made at each start of the app. There are
//! two keys. The media key opens only the streams and covers. The YouTube key
//! opens only our YouTube page: YouTube's script runs in that page and can read
//! its address (`history.replaceState` does not hide it from the navigation
//! timing), so what it reads must give no way to the media. The keys and the
//! play tokens are never logged: nothing here logs a request.
//!
//! Limits: every connection carries one request and is then closed. Until it
//! shows a valid key it has one of [`MAX_UNPROVEN_CONNECTIONS`] places, and when
//! all are taken the oldest of them is closed to make room, so a local program
//! cannot shut the player out. Media answers have places of their own
//! ([`MAX_MEDIA_CONNECTIONS`]). A request's head, the connection to the server
//! and the server's silence are each bounded. A player that reads slowly or not
//! at all is never cut off: a person may pause a track for an hour.
//!
//! Content Security Policy: the app has none now. When it gets one it needs
//! `media-src http://127.0.0.1:*` and `frame-src http://127.0.0.1:*`, and for
//! covers `img-src http://127.0.0.1:*` (not tested).

use std::collections::VecDeque;
use std::convert::Infallible;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use futures::stream;
use heem_bridge::native_network::pinned_client_config;
use http_body_util::combinators::UnsyncBoxBody;
use http_body_util::{BodyExt, Empty, Full, StreamBody};
use hyper::body::{Bytes, Frame, Incoming};
use hyper::header::{
    ACCEPT_RANGES, CACHE_CONTROL, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, HOST, HeaderValue,
    IF_RANGE, RANGE, REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS,
};
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::{TokioIo, TokioTimer};
use subtle::ConstantTimeEq;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::task::AbortHandle;
use tokio::time::timeout;

use crate::figures::ConnectionSource;

/// How long the relay waits to connect to the server. A stream has no time
/// limit in all: a long track takes as long as it takes.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// How long the server may send nothing while the relay waits for its answer or
/// for the next bytes. It does not run while the player is not reading.
const SERVER_SILENCE_TIMEOUT: Duration = Duration::from_secs(30);

/// How long a connection may take to send its request's head.
const REQUEST_HEAD_TIMEOUT: Duration = Duration::from_secs(10);

/// How many connections may be open that have not yet shown a valid key.
const MAX_UNPROVEN_CONNECTIONS: usize = 16;

/// How many media answers may be open at a time. A web view opens about six
/// connections to one host and an aborted Range request ends its connection at
/// once, so this leaves room for paused players too. Past it the answer is 503.
const MAX_MEDIA_CONNECTIONS: usize = 64;

/// A play token of the server: 32 random bytes as lowercase hex.
const PLAY_TOKEN_LENGTH: usize = 64;

/// The length of a YouTube video id.
const VIDEO_ID_LENGTH: usize = 11;

/// Our page around YouTube's player.
const YOUTUBE_PAGE: &str = include_str!("media_relay/youtube.html");

type Body = UnsyncBoxBody<Bytes, io::Error>;

/// The pinned server the media comes from.
struct MediaServer {
    /// Scheme and `host:port`, without a path.
    base_url: String,
    /// The fingerprint of the server's key.
    pinned_key: String,
}

type MediaServerSource = Arc<dyn Fn() -> Option<MediaServer> + Send + Sync>;

/// The addresses of a running relay, each with its own key.
#[derive(Clone, PartialEq, Eq)]
struct RelayAddresses {
    /// For `/media/...`.
    media: String,
    /// For `/youtube/...`.
    youtube: String,
}

/// The relay, kept in the app's state. It starts on first use.
pub struct MediaRelay {
    media_server: MediaServerSource,
    /// The addresses the page is given, once the relay runs.
    addresses: Mutex<Option<RelayAddresses>>,
}

impl MediaRelay {
    /// A relay to the server the app is connected to. The device's credential
    /// is not used: a play token is enough.
    pub fn new(connection: ConnectionSource) -> Self {
        Self::with_media_server(Arc::new(move || {
            connection().map(|current| MediaServer {
                base_url: format!("https://{}", current.identity.origin),
                pinned_key: current.identity.pinned_key,
            })
        }))
    }

    fn with_media_server(media_server: MediaServerSource) -> Self {
        Self {
            media_server,
            addresses: Mutex::new(None),
        }
    }

    /// `http://127.0.0.1:{port}/{key}` for the media and for the YouTube page,
    /// starting the relay if it does not run yet. `app_origin` is the page the
    /// YouTube frame may talk to. Called from inside the async runtime.
    fn start(&self, app_origin: &str) -> io::Result<RelayAddresses> {
        let mut addresses = lock(&self.addresses);
        if let Some(addresses) = addresses.as_ref() {
            return Ok(addresses.clone());
        }
        let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        let listener = TcpListener::from_std(listener)?;
        let bound: SocketAddr = listener.local_addr()?;
        let new_key = || uuid::Uuid::new_v4().simple().to_string();
        let (media_key, youtube_key) = (new_key(), new_key());
        let started = RelayAddresses {
            media: format!("http://{bound}/{media_key}"),
            youtube: format!("http://{bound}/{youtube_key}"),
        };
        let served = Arc::new(Served {
            host: bound.to_string(),
            media_key,
            youtube_key,
            app_origin: app_origin.to_owned(),
            media_server: self.media_server.clone(),
            client: Mutex::new(None),
            unproven: Mutex::new(VecDeque::new()),
            media_places: Arc::new(Semaphore::new(MAX_MEDIA_CONNECTIONS)),
        });
        tokio::spawn(accept(listener, served));
        *addresses = Some(started.clone());
        Ok(started)
    }
}

/// The relay's address for streams and covers, with the media key.
#[tauri::command]
pub async fn media_relay_address(
    webview: tauri::Webview,
    relay: tauri::State<'_, MediaRelay>,
) -> Result<String, String> {
    Ok(started_for(&webview, &relay)?.media)
}

/// The relay's address for the YouTube page, with the YouTube key.
#[tauri::command]
pub async fn media_relay_youtube_address(
    webview: tauri::Webview,
    relay: tauri::State<'_, MediaRelay>,
) -> Result<String, String> {
    Ok(started_for(&webview, &relay)?.youtube)
}

fn started_for(webview: &tauri::Webview, relay: &MediaRelay) -> Result<RelayAddresses, String> {
    let page = webview.url().map_err(|error| error.to_string())?;
    let app_origin = origin_of(&page).ok_or("the page has no origin")?;
    relay.start(&app_origin).map_err(|error| error.to_string())
}

/// The origin of the app's page as the web view names it. Not `Url::origin`,
/// which gives `null` for `tauri://`.
fn origin_of(page: &tauri::Url) -> Option<String> {
    let host = page.host_str()?;
    Some(match page.port() {
        Some(port) => format!("{}://{host}:{port}", page.scheme()),
        None => format!("{}://{host}", page.scheme()),
    })
}

fn lock<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// What every request of a running relay needs.
struct Served {
    /// The only `Host` the relay answers to, so a website cannot reach it under
    /// a name of its own (DNS rebinding).
    host: String,
    /// Opens `/media/...` and nothing else.
    media_key: String,
    /// Opens `/youtube/...` and nothing else.
    youtube_key: String,
    app_origin: String,
    media_server: MediaServerSource,
    /// One client for all requests, so its connections are kept. Made again
    /// when the pinned key changes.
    client: Mutex<Option<(String, reqwest::Client)>>,
    /// The connections that have not shown a valid key, the oldest first.
    unproven: Mutex<VecDeque<(u64, AbortHandle)>>,
    media_places: Arc<Semaphore>,
}

/// One open connection and the place it has.
struct Connection {
    connection_number: u64,
    served: Arc<Served>,
    /// Taken by a media answer, and held until the connection ends.
    media_place: OnceLock<OwnedSemaphorePermit>,
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.served.leave_unproven(self.connection_number);
    }
}

async fn accept(listener: TcpListener, served: Arc<Served>) {
    let mut connection_number = 0_u64;
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            // Out of file handles, say: do not spin.
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        };
        connection_number += 1;
        // Locked over the spawn, so the task cannot leave before it is listed.
        let mut unproven = lock(&served.unproven);
        if unproven.len() >= MAX_UNPROVEN_CONNECTIONS
            && let Some((_, oldest)) = unproven.pop_front()
        {
            oldest.abort();
        }
        let connection = Arc::new(Connection {
            connection_number,
            served: served.clone(),
            media_place: OnceLock::new(),
        });
        let task = tokio::spawn(serve(stream, connection));
        unproven.push_back((connection_number, task.abort_handle()));
    }
}

async fn serve(stream: TcpStream, connection: Arc<Connection>) {
    let service = service_fn(move |request| {
        let connection = connection.clone();
        async move { Ok::<_, Infallible>(connection.answer(request).await) }
    });
    // A player that hangs up ends this, which drops the answer in the making
    // and with it the request to the server. That is normal and not logged.
    // One request for each connection: none waits, kept open, for another.
    let _ = hyper::server::conn::http1::Builder::new()
        .keep_alive(false)
        .timer(TokioTimer::new())
        .header_read_timeout(REQUEST_HEAD_TIMEOUT)
        .serve_connection(TokioIo::new(stream), service)
        .await;
}

/// What a path asks for, once its key was right.
enum Wanted<'a> {
    /// A stream or a cover: the path on the server.
    Media(String),
    YoutubePage(&'a str),
}

impl Connection {
    async fn answer(&self, request: Request<Incoming>) -> Response<Body> {
        let served = &self.served;
        let Some(wanted) = served.wanted(&request) else {
            return empty(StatusCode::NOT_FOUND);
        };
        served.leave_unproven(self.connection_number);
        match wanted {
            Wanted::Media(path) => {
                let Ok(place) = served.media_places.clone().try_acquire_owned() else {
                    return empty(StatusCode::SERVICE_UNAVAILABLE);
                };
                // Empty: a connection carries one request.
                let _ = self.media_place.set(place);
                served.pass_on(&path, &request).await
            }
            Wanted::YoutubePage(video_id) => served.youtube_page(video_id),
        }
    }
}

impl Served {
    fn leave_unproven(&self, connection_number: u64) {
        lock(&self.unproven).retain(|(number, _)| *number != connection_number);
    }

    /// What the request asks for. None for everything the relay does not serve.
    fn wanted<'a>(&self, request: &'a Request<Incoming>) -> Option<Wanted<'a>> {
        let mut hosts = request.headers().get_all(HOST).iter();
        let host = hosts.next()?;
        if hosts.next().is_some() || host.as_bytes() != self.host.as_bytes() {
            return None;
        }
        let uri = request.uri();
        if request.method() != Method::GET || uri.authority().is_some() || uri.query().is_some() {
            return None;
        }
        let (given_key, rest) = uri.path().strip_prefix('/')?.split_once('/')?;
        let is = |key: &str| bool::from(given_key.as_bytes().ct_eq(key.as_bytes()));
        if let Some(video_id) = rest.strip_prefix("youtube/") {
            return (is(&self.youtube_key) && is_video_id(video_id))
                .then_some(Wanted::YoutubePage(video_id));
        }
        if !is(&self.media_key) {
            return None;
        }
        let play_token = rest
            .strip_prefix("media/stream/")
            .or_else(|| rest.strip_prefix("media/cover/"))?;
        // The token holds only hex, so it cannot lead to another path or host.
        is_play_token(play_token).then(|| Wanted::Media(format!("/{rest}")))
    }

    fn client(&self, pinned_key: &str) -> Option<reqwest::Client> {
        let mut client = lock(&self.client);
        if let Some((key, client)) = client.as_ref()
            && key == pinned_key
        {
            return Some(client.clone());
        }
        let made = reqwest::Client::builder()
            .use_preconfigured_tls(pinned_client_config(Some(pinned_key.to_owned())).ok()?)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .build()
            .ok()?;
        *client = Some((pinned_key.to_owned(), made.clone()));
        Some(made)
    }

    /// Ask the server, and send its answer on piece by piece.
    async fn pass_on(&self, path: &str, request: &Request<Incoming>) -> Response<Body> {
        let Some(server) = (self.media_server)() else {
            return empty(StatusCode::BAD_GATEWAY);
        };
        let Some(client) = self.client(&server.pinned_key) else {
            return empty(StatusCode::BAD_GATEWAY);
        };
        let mut upstream = client.get(format!("{}{path}", server.base_url));
        for name in [RANGE, IF_RANGE] {
            if let Some(value) = request.headers().get(&name) {
                upstream = upstream.header(name, value);
            }
        }
        // The error holds the address, and so the token: it is dropped.
        let Ok(Ok(upstream)) = timeout(SERVER_SILENCE_TIMEOUT, upstream.send()).await else {
            return empty(StatusCode::BAD_GATEWAY);
        };
        if upstream.status().is_redirection() {
            return empty(StatusCode::BAD_GATEWAY);
        }
        let status = upstream.status();
        let mut headers = Vec::new();
        for name in [CONTENT_TYPE, CONTENT_LENGTH, CONTENT_RANGE, ACCEPT_RANGES] {
            if let Some(value) = upstream.headers().get(&name) {
                headers.push((name, value.clone()));
            }
        }
        // `None` once the body ended or broke, so a broken body is not read again.
        let pieces = stream::unfold(Some(upstream), |upstream| async move {
            let mut upstream = upstream?;
            // The time runs only while a piece is asked for, and a player
            // that does not read asks for none.
            match timeout(SERVER_SILENCE_TIMEOUT, upstream.chunk()).await {
                Ok(Ok(Some(piece))) => Some((Ok(Frame::data(piece)), Some(upstream))),
                Ok(Ok(None)) => None,
                Ok(Err(error)) => Some((Err(io::Error::other(error.without_url())), None)),
                Err(_) => Some((Err(io::ErrorKind::TimedOut.into()), None)),
            }
        });
        let mut response = Response::new(StreamBody::new(pieces).boxed_unsync());
        *response.status_mut() = status;
        response.headers_mut().extend(headers);
        response
            .headers_mut()
            .insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
        response
    }

    fn youtube_page(&self, video_id: &str) -> Response<Body> {
        let page = YOUTUBE_PAGE
            .replace(
                "__VIDEO_ID__",
                &serde_json::Value::from(video_id).to_string(),
            )
            .replace(
                "__APP_ORIGIN__",
                &serde_json::Value::from(self.app_origin.as_str()).to_string(),
            );
        let mut response = Response::new(
            Full::new(Bytes::from(page))
                .map_err(|never| match never {})
                .boxed_unsync(),
        );
        for (name, value) in [
            (CONTENT_TYPE, "text/html; charset=utf-8"),
            (CACHE_CONTROL, "no-store"),
            (REFERRER_POLICY, "strict-origin-when-cross-origin"),
            (X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ] {
            response
                .headers_mut()
                .insert(name, HeaderValue::from_static(value));
        }
        response
    }
}

fn empty(status: StatusCode) -> Response<Body> {
    let mut response = Response::new(Empty::new().map_err(|never| match never {}).boxed_unsync());
    *response.status_mut() = status;
    response
}

fn is_play_token(play_token: &str) -> bool {
    play_token.len() == PLAY_TOKEN_LENGTH
        && play_token
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_video_id(video_id: &str) -> bool {
    video_id.len() == VIDEO_ID_LENGTH
        && video_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    const WAIT: Duration = Duration::from_secs(10);

    /// A relay to a server on this machine, which the test plays itself.
    /// The server, the relay's `host:port`, the media key and the YouTube key.
    async fn started() -> (TcpListener, String, String, String) {
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base_url = format!("http://{}", server.local_addr().unwrap());
        let relay = MediaRelay::with_media_server(Arc::new(move || {
            Some(MediaServer {
                base_url: base_url.clone(),
                pinned_key: "ab".repeat(32),
            })
        }));
        let addresses = relay.start("tauri://localhost").unwrap();
        assert!(relay.start("tauri://localhost").unwrap() == addresses);
        let parts = |address: &str| {
            let (host, key) = address
                .strip_prefix("http://")
                .unwrap()
                .split_once('/')
                .unwrap();
            (host.to_owned(), key.to_owned())
        };
        let (host, media_key) = parts(&addresses.media);
        let (_, youtube_key) = parts(&addresses.youtube);
        (server, host, media_key, youtube_key)
    }

    /// The head of an HTTP message, up to the empty line, and what came with it.
    async fn head_of(connection: &mut TcpStream) -> (String, Vec<u8>) {
        let mut read = Vec::new();
        loop {
            if let Some(end) = read.windows(4).position(|four| four == b"\r\n\r\n") {
                let rest = read.split_off(end + 4);
                return (String::from_utf8(read).unwrap().to_ascii_lowercase(), rest);
            }
            let mut piece = [0; 1024];
            let length = timeout(WAIT, connection.read(&mut piece))
                .await
                .unwrap()
                .unwrap();
            assert!(length > 0, "closed before the end of the head");
            read.extend_from_slice(&piece[..length]);
        }
    }

    async fn ask(host: &str, path: &str, more_headers: &str) -> TcpStream {
        let mut connection = TcpStream::connect(host).await.unwrap();
        let request = format!("GET {path} HTTP/1.1\r\n{more_headers}\r\n");
        connection.write_all(request.as_bytes()).await.unwrap();
        connection
    }

    async fn status_of(host: &str, path: &str, named_host: &str) -> String {
        let mut connection = ask(host, path, &format!("Host: {named_host}\r\n")).await;
        let (head, _) = head_of(&mut connection).await;
        head.split_whitespace().nth(1).unwrap().to_owned()
    }

    #[tokio::test]
    async fn a_range_request_gives_206_with_the_right_bytes() {
        let (server, host, relay_key, _) = started().await;
        let play_token = "0f".repeat(32);
        let path = format!("/{relay_key}/media/stream/{play_token}");
        let serving = tokio::spawn(async move {
            let (mut connection, _) = server.accept().await.unwrap();
            let (head, _) = head_of(&mut connection).await;
            connection
                .write_all(
                    b"HTTP/1.1 206 Partial Content\r\nContent-Type: audio/mpeg\r\n\
                      Content-Range: bytes 2-5/10\r\nContent-Length: 4\r\n\
                      Accept-Ranges: bytes\r\nSet-Cookie: kept=back\r\n\r\n2345",
                )
                .await
                .unwrap();
            (head, connection)
        });
        let headers = format!("Host: {host}\r\nRange: bytes=2-5\r\nCookie: not=sent\r\n");
        let mut connection = ask(&host, &path, &headers).await;
        let (head, mut body) = head_of(&mut connection).await;
        while body.len() < 4 {
            let mut piece = [0; 16];
            let length = timeout(WAIT, connection.read(&mut piece))
                .await
                .unwrap()
                .unwrap();
            assert!(length > 0);
            body.extend_from_slice(&piece[..length]);
        }
        assert_eq!(body, b"2345");
        assert!(head.starts_with("http/1.1 206"));
        for line in [
            "content-type: audio/mpeg",
            "content-range: bytes 2-5/10",
            "content-length: 4",
            "accept-ranges: bytes",
        ] {
            assert!(head.contains(line), "{line}");
        }
        assert!(!head.contains("set-cookie"));

        let (asked, _connection) = serving.await.unwrap();
        assert!(asked.starts_with(&format!("get /media/stream/{play_token} ")));
        assert!(asked.contains("range: bytes=2-5"));
        assert!(!asked.contains("cookie"));
        assert!(!asked.contains("authorization"));
    }

    #[tokio::test]
    async fn a_player_that_hangs_up_ends_the_request_to_the_server() {
        let (server, host, relay_key, _) = started().await;
        let path = format!("/{relay_key}/media/stream/{}", "0f".repeat(32));
        let headers = format!("Host: {host}\r\n");

        // Before the server answered.
        let player = ask(&host, &path, &headers).await;
        let (mut upstream, _) = timeout(WAIT, server.accept()).await.unwrap().unwrap();
        head_of(&mut upstream).await;
        drop(player);
        let mut piece = [0; 16];
        let read = timeout(WAIT, upstream.read(&mut piece)).await.unwrap();
        assert!(matches!(read, Ok(0) | Err(_)));

        // In the middle of a body that never ends.
        let mut player = ask(&host, &path, &headers).await;
        let (mut upstream, _) = timeout(WAIT, server.accept()).await.unwrap().unwrap();
        head_of(&mut upstream).await;
        let endless = tokio::spawn(async move {
            upstream
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\n\
                      Content-Length: 1000000000\r\n\r\n",
                )
                .await
                .unwrap();
            let piece = [7; 16 * 1024];
            while upstream.write_all(&piece).await.is_ok() {}
        });
        head_of(&mut player).await;
        drop(player);
        timeout(WAIT, endless).await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn a_wrong_key_host_or_path_gives_404() {
        let (_server, host, relay_key, youtube_key) = started().await;
        let token = "0f".repeat(32);
        let page = format!("/{youtube_key}/youtube/aqz-KE-bpKQ");
        assert_eq!(status_of(&host, &page, &host).await, "200");
        assert_eq!(status_of(&host, &page, "attacker.example").await, "404");
        let wrong_key = "0".repeat(relay_key.len());
        for path in [
            format!("/{wrong_key}/media/stream/{token}"),
            format!("/{wrong_key}/youtube/aqz-KE-bpKQ"),
            format!("/media/stream/{token}"),
            format!("/{relay_key}"),
            format!("/{relay_key}/"),
            format!("/{relay_key}/figures/{token}"),
            format!("/{relay_key}/media/stream/{token}/more"),
            format!("/{relay_key}/media/stream/{token}?query=1"),
            format!("/{relay_key}/media/stream/..%2f..%2fpeople"),
            format!("/{relay_key}/media/stream/@attacker.example"),
            format!("/{relay_key}/media/cover/{}", "g".repeat(64)),
            format!("http://attacker.example{page}"),
        ] {
            assert_eq!(status_of(&host, &path, &host).await, "404", "{path}");
        }
    }

    #[tokio::test]
    async fn a_bad_video_id_gives_404() {
        let (_server, host, _, youtube_key) = started().await;
        for video_id in ["", "short", "aqz-KE-bpKQQ", "aqz-KE-bp';", "aqz-KE-bp%2"] {
            let path = format!("/{youtube_key}/youtube/{video_id}");
            assert_eq!(status_of(&host, &path, &host).await, "404", "{video_id}");
        }
    }

    #[tokio::test]
    async fn each_key_opens_only_its_own_route() {
        let (_server, host, media_key, youtube_key) = started().await;
        let token = "0f".repeat(32);
        for path in [
            format!("/{youtube_key}/media/stream/{token}"),
            format!("/{youtube_key}/media/cover/{token}"),
            format!("/{media_key}/youtube/aqz-KE-bpKQ"),
        ] {
            assert_eq!(status_of(&host, &path, &host).await, "404", "{path}");
        }
    }

    #[tokio::test]
    async fn silent_connections_do_not_shut_the_player_out() {
        let (server, host, media_key, _) = started().await;
        let mut silent = Vec::new();
        for _ in 0..MAX_UNPROVEN_CONNECTIONS {
            silent.push(TcpStream::connect(&host).await.unwrap());
        }
        let serving = tokio::spawn(async move {
            let (mut connection, _) = server.accept().await.unwrap();
            head_of(&mut connection).await;
            connection
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\n\
                      Content-Length: 4\r\n\r\n2345",
                )
                .await
                .unwrap();
            connection
        });
        let path = format!("/{media_key}/media/stream/{}", "0f".repeat(32));
        let mut player = ask(&host, &path, &format!("Host: {host}\r\n")).await;
        let (head, mut body) = head_of(&mut player).await;
        assert!(head.starts_with("http/1.1 200"));
        // The connection is closed after its one answer.
        timeout(WAIT, player.read_to_end(&mut body))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(body, b"2345");
        serving.await.unwrap();

        // The oldest silent one made the room.
        let mut piece = [0; 16];
        let read = timeout(WAIT, silent[0].read(&mut piece)).await.unwrap();
        assert!(matches!(read, Ok(0) | Err(_)));
    }

    #[test]
    fn the_app_origin_keeps_a_custom_scheme() {
        for (page, origin) in [
            ("tauri://localhost/index.html?walk", "tauri://localhost"),
            ("http://localhost:1421/index.html", "http://localhost:1421"),
        ] {
            let page = tauri::Url::parse(page).unwrap();
            assert_eq!(origin_of(&page).as_deref(), Some(origin));
        }
    }
}
