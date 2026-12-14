//! People's photos, over HTTP. The caller proves who they are with
//! `Authorization: Bearer <device credential>`, as a device that reconnects
//! does. A person may upload their own photo and an admin anyone's; any
//! active device of the household may fetch one.

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use heem_core::ports::PortError;
use heem_core::ports::permission::{Actor, Role as CoreRole};
use heem_protocol::admin_logs::AdminAccessKind;
use heem_protocol::ids::{Credential, DeviceId, PersonId};
use heem_protocol::people::Role;
use rusqlite::{OptionalExtension, params};

use super::Admin;
use crate::bootstrap::AppState;
use crate::files::{create_private_dir, write_private_atomic};
use crate::identity::secrets::new_id;

/// The largest photo: 2 MB.
pub const MAX_PHOTO_BYTES: usize = 2 * 1024 * 1024;

/// `PUT /people/{person_id}/photo`.
pub async fn put_photo(
    State(state): State<AppState>,
    Path(person_id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let content_type = headers.get(CONTENT_TYPE).and_then(|v| v.to_str().ok());
    match state
        .admin
        .store_photo(bearer(&headers), &person_id, content_type, &body)
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(status) => status.into_response(),
    }
}

/// `GET /people/{person_id}/photo`.
pub async fn get_photo(
    State(state): State<AppState>,
    Path(person_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    match state.admin.read_photo(bearer(&headers), &person_id) {
        Ok((media_type, bytes)) => match HeaderValue::from_str(&media_type) {
            Ok(media_type) => ([(CONTENT_TYPE, media_type)], bytes).into_response(),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        },
        Err(status) => status.into_response(),
    }
}

/// The credential of an `Authorization: Bearer ...` header.
fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

fn server_error(error: PortError) -> StatusCode {
    tracing::warn!("photo: {error}");
    StatusCode::INTERNAL_SERVER_ERROR
}

pub(crate) fn extension_of(media_type: &str) -> Option<&'static str> {
    match media_type {
        "image/jpeg" => Some("jpg"),
        "image/png" => Some("png"),
        "image/webp" => Some("webp"),
        _ => None,
    }
}

impl Admin {
    /// Whether the person has a photo.
    pub(super) fn has_photo(&self, person: &PersonId) -> Result<bool, PortError> {
        self.database.with(|c| {
            c.query_row(
                "SELECT EXISTS (SELECT 1 FROM person_photos WHERE person_id = ?1)",
                [&person.0],
                |row| row.get(0),
            )
        })
    }

    /// The device's person, when the credential belongs to an active device.
    fn person_of_credential(
        &self,
        credential: Option<&str>,
    ) -> Result<Option<(PersonId, Role, DeviceId)>, StatusCode> {
        let credential = credential.ok_or(StatusCode::UNAUTHORIZED)?;
        let device = self
            .identity
            .device_by_credential(&Credential(credential.to_string()))
            .map_err(server_error)?
            .ok_or(StatusCode::UNAUTHORIZED)?;
        let Some(person) = device.person else {
            return Ok(None);
        };
        let person = self
            .identity
            .person_by_id(&person)
            .map_err(server_error)?
            .filter(|person| !person.removed);
        Ok(person.map(|person| (person.id, person.role, device.id)))
    }

    /// Save a person's photo over the earlier one. The error is the HTTP status.
    pub fn store_photo(
        &self,
        credential: Option<&str>,
        person_id: &str,
        content_type: Option<&str>,
        bytes: &[u8],
    ) -> Result<(), StatusCode> {
        let person = PersonId(person_id.to_string());
        let caller = self.person_of_credential(credential)?;
        let allowed = caller
            .as_ref()
            .is_some_and(|(id, role, _)| *role == Role::Admin || *id == person);
        if !allowed {
            return Err(StatusCode::FORBIDDEN);
        }
        let media_type = content_type.map(|value| value.split(';').next().unwrap_or("").trim());
        let extension = media_type
            .and_then(extension_of)
            .ok_or(StatusCode::UNSUPPORTED_MEDIA_TYPE)?;
        if bytes.len() > MAX_PHOTO_BYTES {
            return Err(StatusCode::PAYLOAD_TOO_LARGE);
        }
        let known = self.identity.person_by_id(&person).map_err(server_error)?;
        if known.is_none() {
            return Err(StatusCode::NOT_FOUND);
        }
        let folder = self.data_dir.join("photos");
        let file_name = format!("{}.{extension}", new_id());
        create_private_dir(&folder)
            .and_then(|()| write_private_atomic(&folder.join(&file_name), bytes))
            .map_err(|error| {
                tracing::warn!("photo file: {error}");
                StatusCode::INTERNAL_SERVER_ERROR
            })?;
        let now = self.clock.now().0;
        let media_type = media_type.unwrap_or_default();
        let earlier = self
            .database
            .with(|c| {
                let tx = c.transaction()?;
                let earlier: Option<String> = tx
                    .query_row(
                        "SELECT photo_file_name FROM person_photos WHERE person_id = ?1",
                        [&person.0],
                        |row| row.get(0),
                    )
                    .optional()?;
                tx.execute(
                    "INSERT INTO person_photos (person_id, photo_file_name, media_type, byte_size, uploaded_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT (person_id) DO UPDATE SET photo_file_name = excluded.photo_file_name,
                         media_type = excluded.media_type, byte_size = excluded.byte_size,
                         uploaded_at = excluded.uploaded_at",
                    params![person.0, file_name, media_type, bytes.len() as i64, now],
                )?;
                tx.commit()?;
                Ok(earlier)
            })
            .map_err(server_error)?;
        if let Some(earlier) = earlier {
            let _ = std::fs::remove_file(folder.join(earlier));
        }
        if let Some((admin, Role::Admin, device)) = caller {
            let actor = Actor {
                device,
                person: Some(admin),
                role: Some(CoreRole::Admin),
            };
            self.access_log
                .note(&actor, &person, AdminAccessKind::Change, "people.put_photo");
        }
        Ok(())
    }

    /// A person's photo: its media type and bytes. The error is the HTTP status.
    pub fn read_photo(
        &self,
        credential: Option<&str>,
        person_id: &str,
    ) -> Result<(String, Vec<u8>), StatusCode> {
        // Any active device may fetch, also a household device.
        let credential = credential.ok_or(StatusCode::UNAUTHORIZED)?;
        self.identity
            .device_by_credential(&Credential(credential.to_string()))
            .map_err(server_error)?
            .ok_or(StatusCode::UNAUTHORIZED)?;
        let row: Option<(String, String)> = self
            .database
            .with(|c| {
                c.query_row(
                    "SELECT photo_file_name, media_type FROM person_photos WHERE person_id = ?1",
                    [person_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
            })
            .map_err(server_error)?;
        let (file_name, media_type) = row.ok_or(StatusCode::NOT_FOUND)?;
        let bytes = std::fs::read(self.data_dir.join("photos").join(file_name))
            .map_err(|_| StatusCode::NOT_FOUND)?;
        // An admin looking at another person's photo is noted, as the upload is.
        if let Some((admin, Role::Admin, device)) = self.person_of_credential(Some(credential))? {
            let actor = Actor {
                device,
                person: Some(admin),
                role: Some(CoreRole::Admin),
            };
            self.access_log.note(
                &actor,
                &PersonId(person_id.to_string()),
                AdminAccessKind::Read,
                "people.get_photo",
            );
        }
        Ok((media_type, bytes))
    }
}
