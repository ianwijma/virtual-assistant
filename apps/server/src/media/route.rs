//! The stream and cover addresses of the media sources. The server adds the
//! login of the source and passes the bytes on. The play token in the address
//! is the only login a device's player needs: an `<audio>` element cannot send
//! a `Bearer` header.

use std::io;
use std::sync::Arc;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{Path, State};
use axum::http::header::{
    ACCEPT_RANGES, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, IF_RANGE, RANGE,
    X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::map_response;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use futures::stream;

use super::MediaService;
use super::play_tokens::PlayKind;

/// The routes of the media sources, ready to be merged into the server's router.
pub fn router(service: Arc<MediaService>) -> Router {
    Router::new()
        .route("/media/stream/{token}", get(get_stream))
        .route("/media/cover/{token}", get(get_cover))
        .layer(map_response(no_sniffing))
        .with_state(service)
}

/// Every answer tells the browser to trust the content type and not to guess.
async fn no_sniffing(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    response
}

/// `GET /media/stream/{token}`. `Range` and `If-Range` go on to the source.
pub async fn get_stream(
    State(service): State<Arc<MediaService>>,
    Path(token): Path<String>,
    headers: HeaderMap,
) -> Response {
    pass_on(&service, &token, PlayKind::Stream, &headers).await
}

/// `GET /media/cover/{token}`.
pub async fn get_cover(
    State(service): State<Arc<MediaService>>,
    Path(token): Path<String>,
) -> Response {
    pass_on(&service, &token, PlayKind::Cover, &HeaderMap::new()).await
}

/// Ask the source for what the token stands for, and send its answer on.
async fn pass_on(
    service: &MediaService,
    token: &str,
    kind: PlayKind,
    headers: &HeaderMap,
) -> Response {
    let Some(target) = service
        .play_tokens
        .resolve(token)
        .filter(|target| target.kind == kind)
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let record = match service.store.get(&target.source_id) {
        Ok(Some(record)) => record,
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Err(error) => return failed(error),
    };
    let request = service.client_for(&record).and_then(|client| match kind {
        PlayKind::Stream => client.stream_request(&target.remote_item_id),
        PlayKind::Cover => client.cover_request(&target.remote_item_id),
    });
    let mut request = match request {
        Ok(request) => request,
        Err(error) => return failed(error),
    };
    for name in [RANGE, IF_RANGE] {
        if let Some(value) = headers.get(&name) {
            request.headers_mut().insert(name, value.clone());
        }
    }
    match service.http.execute(request).await {
        Ok(upstream) => answer(upstream, kind),
        Err(error) => failed(super::remote::unreachable(error)),
    }
}

fn failed(error: heem_core::ports::PortError) -> Response {
    tracing::warn!("media stream: {error}");
    StatusCode::BAD_GATEWAY.into_response()
}

/// The content type to send on, when the source may send its one for what the
/// token stands for. A stream is audio. A cover is a raster picture, never SVG,
/// which can hold a script. Only the type itself goes on, without parameters. A
/// list of types is refused: a browser takes the last one. Servers send audio as
/// `application/ogg`, which can also hold video: it goes on as `audio/ogg`.
fn allowed_content_type(upstream: &reqwest::Response, kind: PlayKind) -> Option<HeaderValue> {
    let essence = upstream
        .headers()
        .get(CONTENT_TYPE)?
        .to_str()
        .ok()?
        .split(';')
        .next()?
        .trim()
        .to_ascii_lowercase();
    let allowed = match kind {
        PlayKind::Stream => essence.starts_with("audio/") || essence == "application/ogg",
        PlayKind::Cover => matches!(
            essence.as_str(),
            "image/jpeg" | "image/png" | "image/gif" | "image/webp" | "image/avif"
        ),
    };
    if !allowed || essence.contains(',') {
        return None;
    }
    if essence == "application/ogg" {
        return Some(HeaderValue::from_static("audio/ogg"));
    }
    HeaderValue::from_str(&essence).ok()
}

/// The source's answer as ours: its status, the headers a player needs, and the
/// body passed on chunk by chunk.
fn answer(upstream: reqwest::Response, kind: PlayKind) -> Response {
    if upstream.status().is_redirection() {
        return failed(super::remote::status_error(upstream.status()));
    }
    // A range past the end: the player needs the status and the length, not the
    // source's error body.
    if upstream.status() == StatusCode::RANGE_NOT_SATISFIABLE {
        let mut headers = HeaderMap::new();
        if let Some(value) = upstream.headers().get(CONTENT_RANGE) {
            headers.insert(CONTENT_RANGE, value.clone());
        }
        return (StatusCode::RANGE_NOT_SATISFIABLE, headers).into_response();
    }
    let Some(content_type) = allowed_content_type(&upstream, kind) else {
        tracing::warn!("media stream: the source sent a content type we do not pass on");
        return StatusCode::BAD_GATEWAY.into_response();
    };
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, content_type);
    for name in [CONTENT_LENGTH, CONTENT_RANGE, ACCEPT_RANGES] {
        if let Some(value) = upstream.headers().get(&name) {
            headers.insert(name, value.clone());
        }
    }
    let status = upstream.status();
    // `None` once the body ended or broke, so a broken body is not read again.
    let chunks = stream::unfold(Some(upstream), |upstream| async move {
        let mut upstream = upstream?;
        match upstream.chunk().await {
            Ok(Some(chunk)) => Some((Ok::<Bytes, io::Error>(chunk), Some(upstream))),
            Ok(None) => None,
            Err(error) => Some((Err(io::Error::other(error.without_url())), None)),
        }
    });
    (status, headers, Body::from_stream(chunks)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passed_on(content_type: &str) -> Option<HeaderValue> {
        let upstream = axum::http::Response::builder()
            .header(CONTENT_TYPE, content_type)
            .body("")
            .unwrap();
        allowed_content_type(&upstream.into(), PlayKind::Stream)
    }

    #[test]
    fn a_list_of_content_types_is_not_passed_on() {
        assert!(passed_on("audio/mpeg, text/html").is_none());
        assert_eq!(
            passed_on("Audio/MPEG; x=1, text/html").unwrap(),
            "audio/mpeg"
        );
    }

    #[test]
    fn ogg_goes_on_as_audio() {
        assert_eq!(passed_on("application/ogg").unwrap(), "audio/ogg");
    }

    #[test]
    fn a_range_past_the_end_stays_a_416() {
        let upstream = axum::http::Response::builder()
            .status(StatusCode::RANGE_NOT_SATISFIABLE)
            .header(CONTENT_RANGE, "bytes */100")
            .body("")
            .unwrap();
        let response = answer(upstream.into(), PlayKind::Stream);
        assert_eq!(response.status(), StatusCode::RANGE_NOT_SATISFIABLE);
        assert_eq!(response.headers()[CONTENT_RANGE], "bytes */100");
    }
}
