//! The bytes of copied images and files, over HTTP. The caller proves who they are with
//! `Authorization: Bearer <device credential>`. Only a device of the person whose
//! history holds the item may upload or fetch its bytes.

use std::path::Path as FsPath;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use heem_protocol::clipboard::MAX_CLIPBOARD_CONTENT_BYTES;
use heem_protocol::ids::{Credential, PersonId};
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};

use crate::bootstrap::AppState;
use crate::files::{create_private_dir, write_private_atomic};

/// The folder of the content bytes, inside the data folder.
pub fn content_dir(data_dir: &FsPath) -> std::path::PathBuf {
    data_dir.join("clipboard")
}

/// `PUT /clipboard/contents/{clipboard_item_id}`.
pub async fn put_content(
    State(state): State<AppState>,
    Path(clipboard_item_id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    match store_content(&state, &clipboard_item_id, &headers, &body) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(status) => status.into_response(),
    }
}

/// `GET /clipboard/contents/{clipboard_item_id}`.
pub async fn get_content(
    State(state): State<AppState>,
    Path(clipboard_item_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    match read_content(&state, &clipboard_item_id, &headers) {
        Ok((media_type, bytes)) => match HeaderValue::from_str(&media_type) {
            Ok(media_type) => ([(CONTENT_TYPE, media_type)], bytes).into_response(),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        },
        Err(status) => status.into_response(),
    }
}

fn server_error(error: impl std::fmt::Display) -> StatusCode {
    tracing::warn!("clipboard content: {error}");
    StatusCode::INTERNAL_SERVER_ERROR
}

/// The person of the device that holds the bearer credential.
fn caller(state: &AppState, headers: &HeaderMap) -> Result<PersonId, StatusCode> {
    let credential = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let device = state
        .identity
        .device_by_credential(&Credential(credential.to_string()))
        .map_err(server_error)?
        .ok_or(StatusCode::UNAUTHORIZED)?;
    // A household device has no clipboard history.
    device.person.ok_or(StatusCode::FORBIDDEN)
}

/// What the table says about an item of `person`: the media type, the announced size and
/// hash, and whether the bytes were uploaded. `None` when the person has no such item.
type Announced = (String, u64, String, bool);

fn announced(
    state: &AppState,
    person: &PersonId,
    clipboard_item_id: &str,
) -> Result<Option<Announced>, StatusCode> {
    state
        .database
        .with(|connection| {
            connection
                .query_row(
                    "SELECT c.media_type, c.size_bytes, c.content_sha256, c.uploaded_at IS NOT NULL
                     FROM clipboard_item_contents c
                     JOIN clipboard_items i ON i.clipboard_item_id = c.clipboard_item_id
                     WHERE c.clipboard_item_id = ?1 AND i.person_id = ?2",
                    params![clipboard_item_id, person.0],
                    |row| {
                        Ok((
                            row.get(0)?,
                            row.get::<_, i64>(1)? as u64,
                            row.get(2)?,
                            row.get(3)?,
                        ))
                    },
                )
                .optional()
        })
        .map_err(server_error)
}

fn store_content(
    state: &AppState,
    clipboard_item_id: &str,
    headers: &HeaderMap,
    bytes: &[u8],
) -> Result<(), StatusCode> {
    let person = caller(state, headers)?;
    // Another person's item looks like an item that does not exist.
    let (media_type, size_bytes, content_sha256, _) =
        announced(state, &person, clipboard_item_id)?.ok_or(StatusCode::NOT_FOUND)?;
    if bytes.len() as u64 > MAX_CLIPBOARD_CONTENT_BYTES {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    let sent_type = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.split(';').next().unwrap_or("").trim());
    if sent_type != Some(media_type.as_str()) {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    let digest = Sha256::digest(bytes);
    let sha256 = digest
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    if bytes.len() as u64 != size_bytes || sha256 != content_sha256 {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let folder = content_dir(&state.config.data_dir);
    create_private_dir(&folder)
        .and_then(|()| write_private_atomic(&folder.join(clipboard_item_id), bytes))
        .map_err(server_error)?;
    let now = state.clock.now().0;
    let updated = state
        .database
        .with(|connection| {
            connection.execute(
                "UPDATE clipboard_item_contents SET stored_file_name = ?2, uploaded_at = ?3
                 WHERE clipboard_item_id = ?1",
                params![clipboard_item_id, clipboard_item_id, now],
            )
        })
        .map_err(server_error)?;
    if updated == 0 {
        // The item was deleted or expired while the bytes came in.
        let _ = std::fs::remove_file(folder.join(clipboard_item_id));
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(())
}

fn read_content(
    state: &AppState,
    clipboard_item_id: &str,
    headers: &HeaderMap,
) -> Result<(String, Vec<u8>), StatusCode> {
    let person = caller(state, headers)?;
    let (media_type, _, _, uploaded) =
        announced(state, &person, clipboard_item_id)?.ok_or(StatusCode::NOT_FOUND)?;
    if !uploaded {
        return Err(StatusCode::NOT_FOUND);
    }
    let bytes = std::fs::read(content_dir(&state.config.data_dir).join(clipboard_item_id))
        .map_err(|_| StatusCode::NOT_FOUND)?;
    Ok((media_type, bytes))
}
