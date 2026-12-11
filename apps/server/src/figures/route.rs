//! `GET /figures/{package_hash}.zip`: a figure package, for a device that signs in
//! with `Authorization: Bearer <device credential>`, as for the photos.

use axum::extract::{Path, State};
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use heem_protocol::ids::Credential;

use crate::bootstrap::AppState;

/// The figure package with the hash in the file name. 401 for a missing or unknown
/// credential, 404 for an unknown hash.
pub async fn get_figure_package(
    State(state): State<AppState>,
    Path(file_name): Path<String>,
    headers: HeaderMap,
) -> Response {
    let Some(credential) = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
    else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    match state
        .identity
        .device_by_credential(&Credential(credential.to_string()))
    {
        Ok(Some(_)) => {}
        Ok(None) => return StatusCode::UNAUTHORIZED.into_response(),
        Err(error) => {
            tracing::warn!("figure package: {error}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    }
    let Some(package) = file_name
        .strip_suffix(".zip")
        .and_then(|package_hash| state.figures.by_hash(package_hash))
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    (
        [(CONTENT_TYPE, HeaderValue::from_static("application/zip"))],
        package.package_bytes,
    )
        .into_response()
}
