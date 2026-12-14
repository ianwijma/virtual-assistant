//! The wallpaper pictures over HTTP. The caller proves who they are with
//! `Authorization: Bearer <device credential>`, as a device that reconnects does.

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use heem_core::ports::PortError;
use heem_protocol::ids::{GalleryId, PictureId};
use heem_protocol::wallpapers::{WALLPAPER_PICTURE_MAX_BYTES, WallpaperPictureAdded};

use super::service::AddError;
use crate::bootstrap::AppState;

/// The body limit of an upload: the largest file, and a small margin.
pub const WALLPAPER_UPLOAD_LIMIT_BYTES: usize = WALLPAPER_PICTURE_MAX_BYTES + 64 * 1024;

fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

fn server_error(error: PortError) -> StatusCode {
    tracing::warn!("wallpapers: {error}");
    StatusCode::INTERNAL_SERVER_ERROR
}

/// `POST /wallpapers/galleries/{gallery_id}/pictures`: the body is the picture file.
pub async fn post_picture(
    State(state): State<AppState>,
    Path(gallery_id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let service = state.wallpapers.clone();
    let Some(credential) = bearer(&headers).map(str::to_string) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let content_type = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    // Writing a large picture takes a while: off the async threads.
    let added = tokio::task::spawn_blocking(move || {
        let actor = service
            .actor_of_credential(&credential)
            .map_err(AddError::Server)?
            .ok_or(AddError::Forbidden)?;
        service.add_picture(
            &actor,
            &GalleryId(gallery_id),
            content_type.as_deref(),
            &body,
        )
    })
    .await;
    match added {
        Ok(Ok(picture)) => match serde_json::to_vec(&WallpaperPictureAdded { picture }) {
            Ok(json) => (
                [(CONTENT_TYPE, HeaderValue::from_static("application/json"))],
                json,
            )
                .into_response(),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        },
        Ok(Err(AddError::NotFound)) => StatusCode::NOT_FOUND.into_response(),
        Ok(Err(AddError::Forbidden)) => StatusCode::FORBIDDEN.into_response(),
        Ok(Err(AddError::Empty)) => StatusCode::BAD_REQUEST.into_response(),
        Ok(Err(AddError::TooLarge)) => StatusCode::PAYLOAD_TOO_LARGE.into_response(),
        Ok(Err(AddError::Unsupported)) => StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response(),
        Ok(Err(AddError::Server(error))) => server_error(error).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET /wallpapers/pictures/{picture_id}`: the picture as uploaded, for any signed-in device.
pub async fn get_picture(
    State(state): State<AppState>,
    Path(picture_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let Some(credential) = bearer(&headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    match state.wallpapers.actor_of_credential(credential) {
        Ok(Some(_)) => {}
        Ok(None) => return StatusCode::UNAUTHORIZED.into_response(),
        Err(error) => return server_error(error).into_response(),
    }
    match state.wallpapers.picture_file(&PictureId(picture_id)) {
        Ok(Some((media_type, bytes))) => match HeaderValue::from_str(&media_type) {
            Ok(media_type) => ([(CONTENT_TYPE, media_type)], bytes).into_response(),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        },
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(error) => server_error(error).into_response(),
    }
}
