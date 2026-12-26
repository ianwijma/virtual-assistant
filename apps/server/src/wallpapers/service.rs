//! The wallpaper service: galleries, pictures, assignment and the push to devices.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::event_log::NewEvent;
use heem_core::ports::permission::{Actor, Role};
use heem_core::settings::SettingOwner;
use heem_protocol::admin::{AdminRefused, AdminRefusedReason};
use heem_protocol::admin_logs::AdminAccessKind;
use heem_protocol::devices::HouseholdDeviceName;
use heem_protocol::ids::{ChangeId, DeviceId, GalleryId, PersonId, PictureId};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::signin::DeviceKind;
use heem_protocol::wallpapers::{
    GALLERY_PICTURE_ADDED, GALLERY_PICTURE_REMOVED, GALLERY_PICTURES_REORDERED, GALLERY_REMOVED,
    GALLERY_SAVED, GalleryPictureAddedEvent, GalleryPictureRemovedEvent,
    GalleryPicturesReorderedEvent, GalleryRemovedEvent, GallerySavedEvent,
    WALLPAPER_CHANGE_STEPS_MINUTES, WALLPAPER_PICTURE_MAX_BYTES, WallpaperAssign,
    WallpaperAssigned, WallpaperGalleries, WallpaperGalleriesRead, WallpaperGallery,
    WallpaperGalleryRemove, WallpaperGalleryRemoved, WallpaperGallerySave, WallpaperGallerySaved,
    WallpaperPicture, WallpaperPictureRemove, WallpaperPictureRemoved, WallpaperPicturesReorder,
    WallpaperPicturesReordered, gallery_key, gallery_order_key, gallery_picture_key,
    wallpaper_picture_path,
};
use heem_protocol::{Envelope, Message, MessageId, MessageIds};
use serde::Serialize;
use serde_json::Value;

use super::store::{GalleryRow, PictureRow, ReorderOutcome, WallpaperStore};
use crate::access_log::AccessLog;
use crate::admin::permit::admin_only;
use crate::admin::photos::extension_of;
use crate::connection::Registry;
use crate::db::Database;
use crate::files::{create_private_dir, write_private_atomic};
use crate::identity::Identity;
use crate::identity::secrets::new_id;
use crate::settings::{SettingWrite, SettingsService};

/// The setting that says which gallery a device, or the household, shows.
const GALLERY_SETTING: &str = "wallpaper_gallery_id";

/// Whether the actor may assign a gallery to this owner: only an admin, and only to the
/// household or to a household device. The one rule for the assign message and for a
/// setting write that arrives by sync.
pub fn may_assign(actor: &Actor, owner: &SettingOwner, is_household_device: bool) -> bool {
    admin_only(actor)
        && match owner {
            SettingOwner::Household => true,
            SettingOwner::Device(_) => is_household_device,
            SettingOwner::Person(_) => false,
        }
}

/// Why a picture was not added.
#[derive(Debug)]
pub enum AddError {
    /// There is no such gallery.
    NotFound,
    /// This person may not add to the gallery.
    Forbidden,
    /// The body is empty.
    Empty,
    /// The file is over 20 MB.
    TooLarge,
    /// The content type is not `image/jpeg`, `image/png` or `image/webp`.
    Unsupported,
    /// The database or the disk failed.
    Server(PortError),
}

impl From<PortError> for AddError {
    fn from(error: PortError) -> Self {
        AddError::Server(error)
    }
}

/// Whether a person with this role may add a picture to this gallery (`None`: it is gone).
/// Admins to every gallery, members where the gallery allows it, guests never.
pub(super) fn may_add(role: Option<Role>, gallery: Option<&GalleryRow>) -> bool {
    match (role, gallery) {
        (_, None) | (None, _) => false,
        (Some(Role::Admin), Some(_)) => true,
        (Some(Role::Member), Some(gallery)) => gallery.members_may_add,
    }
}

/// The wallpapers of the household.
pub struct WallpaperService {
    store: WallpaperStore,
    identity: Identity,
    settings: Arc<SettingsService>,
    registry: Arc<Registry>,
    access_log: AccessLog,
    clock: Arc<dyn Clock>,
    /// The folder of the pictures.
    folder: PathBuf,
    ids: Mutex<MessageIds>,
}

impl WallpaperService {
    /// A service over the database. Pictures are kept in `<data_dir>/wallpapers`.
    pub fn new(
        database: Database,
        identity: Identity,
        settings: Arc<SettingsService>,
        registry: Arc<Registry>,
        access_log: AccessLog,
        clock: Arc<dyn Clock>,
        data_dir: PathBuf,
    ) -> Self {
        Self {
            store: WallpaperStore::new(database),
            identity,
            settings,
            registry,
            access_log,
            clock,
            folder: data_dir.join("wallpapers"),
            ids: Mutex::new(MessageIds::new()),
        }
    }

    // ---- Messages -------------------------------------------------------------------

    /// Handle a `wallpapers.*` message. `false` means it is not one.
    pub async fn handle(&self, actor: &Actor, envelope: &Envelope) -> Result<bool, PortError> {
        let re = envelope.id;
        match envelope.kind.as_str() {
            WallpaperGalleriesRead::TYPE => {
                if actor.role.is_none() {
                    self.deny(
                        actor,
                        re,
                        "only a member or an admin may read the wallpapers",
                    );
                } else if self.decode::<WallpaperGalleriesRead>(envelope).is_some() {
                    let galleries = self.galleries()?;
                    self.reply(actor, re, &galleries);
                }
            }
            WallpaperGallerySave::TYPE => {
                if let Some(message) = self.admin_message::<WallpaperGallerySave>(actor, envelope) {
                    self.save_gallery(actor, re, message)?;
                }
            }
            WallpaperGalleryRemove::TYPE => {
                if let Some(message) = self.admin_message::<WallpaperGalleryRemove>(actor, envelope)
                {
                    self.remove_gallery(actor, re, message.gallery_id).await?;
                }
            }
            WallpaperPictureRemove::TYPE => {
                if let Some(message) = self.decode::<WallpaperPictureRemove>(envelope) {
                    self.remove_picture(actor, re, message.picture_id)?;
                }
            }
            WallpaperPicturesReorder::TYPE => {
                if let Some(message) =
                    self.admin_message::<WallpaperPicturesReorder>(actor, envelope)
                {
                    self.reorder_pictures(actor, re, message)?;
                }
            }
            WallpaperAssign::TYPE => {
                if let Some(message) = self.admin_message::<WallpaperAssign>(actor, envelope) {
                    self.assign(actor, re, message).await?;
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn admin_message<M: Message>(&self, actor: &Actor, envelope: &Envelope) -> Option<M> {
        if !admin_only(actor) {
            self.deny(
                actor,
                envelope.id,
                "only an admin may change the wallpapers",
            );
            return None;
        }
        self.decode(envelope)
    }

    fn decode<M: Message>(&self, envelope: &Envelope) -> Option<M> {
        match envelope.decode::<M>()? {
            Ok(message) => Some(message),
            Err(error) => {
                tracing::warn!("bad {}: {error}", envelope.kind);
                None
            }
        }
    }

    fn reply<M: Message>(&self, actor: &Actor, re: MessageId, message: &M) {
        let id = self.ids.lock().unwrap().next();
        if let Ok(envelope) = Envelope::reply(id, re, message) {
            self.registry.send_to_device(&actor.device, envelope);
        }
    }

    fn deny(&self, actor: &Actor, re: MessageId, reason: &str) {
        self.reply(
            actor,
            re,
            &PermissionDenied {
                reason: reason.to_string(),
            },
        );
    }

    fn refuse(&self, actor: &Actor, re: MessageId, reason: AdminRefusedReason, detail: &str) {
        self.reply(
            actor,
            re,
            &AdminRefused {
                reason,
                detail: Some(detail.to_string()),
            },
        );
    }

    // ---- Reading --------------------------------------------------------------------

    fn household_devices(&self) -> Result<Vec<HouseholdDeviceName>, PortError> {
        Ok(self
            .identity
            .list_devices()?
            .into_iter()
            .filter(|device| device.kind == DeviceKind::Household && !device.revoked)
            .map(|device| HouseholdDeviceName {
                device_id: device.id,
                device_name: device.name,
            })
            .collect())
    }

    /// The gallery a setting value of this owner names. A value that names a gallery that
    /// does not exist (for instance after an undo) counts as no value.
    fn assigned(&self, owner: &SettingOwner) -> Result<Option<GalleryId>, PortError> {
        let named = self
            .settings
            .values()
            .value(owner, GALLERY_SETTING)?
            .and_then(|value| value.as_str().map(|id| GalleryId(id.to_string())))
            .filter(|id| !id.0.is_empty());
        match named {
            Some(id) if self.store.gallery(&id)?.is_none() => Ok(None),
            other => Ok(other),
        }
    }

    fn picture_of(row: &PictureRow) -> WallpaperPicture {
        WallpaperPicture {
            picture_id: row.picture_id.clone(),
            added_by: row.added_by.clone(),
            picture_path: wallpaper_picture_path(&row.picture_id),
        }
    }

    /// Every gallery, with where it is assigned, and the household devices.
    pub fn galleries(&self) -> Result<WallpaperGalleries, PortError> {
        let household_devices = self.household_devices()?;
        let household = self.assigned(&SettingOwner::Household)?;
        let mut by_device = Vec::new();
        for device in &household_devices {
            if let Some(gallery) = self.assigned(&SettingOwner::Device(device.device_id.clone()))? {
                by_device.push((device.device_id.clone(), gallery));
            }
        }
        let mut galleries = Vec::new();
        for row in self.store.galleries()? {
            galleries.push(WallpaperGallery {
                pictures: self
                    .store
                    .pictures(&row.gallery_id)?
                    .iter()
                    .map(Self::picture_of)
                    .collect(),
                assigned_device_ids: by_device
                    .iter()
                    .filter(|(_, gallery)| *gallery == row.gallery_id)
                    .map(|(device, _)| device.clone())
                    .collect(),
                assigned_to_all_household_devices: household.as_ref() == Some(&row.gallery_id),
                gallery_id: row.gallery_id,
                gallery_name: row.gallery_name,
                change_every_minutes: row.change_every_minutes,
                members_may_add: row.members_may_add,
            });
        }
        Ok(WallpaperGalleries {
            galleries,
            household_devices,
        })
    }

    fn is_household_device(&self, device: &DeviceId) -> Result<bool, PortError> {
        Ok(self
            .identity
            .device_record(device)?
            .is_some_and(|record| record.kind == DeviceKind::Household && !record.revoked))
    }

    // ---- The household log ------------------------------------------------------------

    /// A gallery event for the household log.
    fn log_event<P: Serialize>(
        kind: &str,
        record_key: String,
        by: Option<PersonId>,
        payload: &P,
    ) -> NewEvent {
        NewEvent {
            change: None,
            kind: kind.to_string(),
            record_key: Some(record_key),
            based_on: None,
            creates_record: false,
            by,
            data: serde_json::to_value(payload).unwrap_or(Value::Null),
        }
    }

    fn saved_event(actor: &Actor, row: &GalleryRow) -> NewEvent {
        Self::log_event(
            GALLERY_SAVED,
            gallery_key(&row.gallery_id),
            actor.person.clone(),
            &GallerySavedEvent {
                gallery_id: row.gallery_id.clone(),
                gallery_name: row.gallery_name.clone(),
                change_every_minutes: row.change_every_minutes,
                members_may_add: row.members_may_add,
            },
        )
    }

    /// The event is in the log: wake the devices that follow it.
    fn wake_followers(&self) {
        self.registry.wake_all();
    }

    // ---- Changing ---------------------------------------------------------------------

    fn save_gallery(
        &self,
        actor: &Actor,
        re: MessageId,
        message: WallpaperGallerySave,
    ) -> Result<(), PortError> {
        let name = message.gallery_name.trim().to_string();
        if name.is_empty()
            || !WALLPAPER_CHANGE_STEPS_MINUTES.contains(&message.change_every_minutes)
        {
            self.refuse(
                actor,
                re,
                AdminRefusedReason::InvalidValue,
                "a gallery needs a name and one of the change intervals",
            );
            return Ok(());
        }
        let row = GalleryRow {
            gallery_id: message
                .gallery_id
                .clone()
                .unwrap_or_else(|| GalleryId(new_id())),
            gallery_name: name,
            change_every_minutes: message.change_every_minutes,
            members_may_add: message.members_may_add,
        };
        let at = self.clock.now();
        let event = Self::saved_event(actor, &row);
        if message.gallery_id.is_some() {
            if !self.store.update_gallery(&row, at, &event)? {
                self.refuse(actor, re, AdminRefusedReason::NotFound, "no such gallery");
                return Ok(());
            }
        } else {
            self.store.insert_gallery(&row, at, &event)?;
        }
        self.wake_followers();
        self.reply(
            actor,
            re,
            &WallpaperGallerySaved {
                gallery_id: row.gallery_id,
            },
        );
        Ok(())
    }

    async fn remove_gallery(
        &self,
        actor: &Actor,
        re: MessageId,
        gallery_id: GalleryId,
    ) -> Result<(), PortError> {
        if self.store.gallery(&gallery_id)?.is_none() {
            self.refuse(actor, re, AdminRefusedReason::NotFound, "no such gallery");
            return Ok(());
        }
        // Nothing may point at the gallery any more. The clearing, the removal and its
        // event are one transaction: when the removal fails, the devices keep their gallery.
        // Who still points at the gallery is judged inside it, so a device that was moved
        // to another gallery meanwhile keeps that one.
        let mut owners = vec![SettingOwner::Household];
        owners.extend(
            self.household_devices()?
                .into_iter()
                .map(|device| SettingOwner::Device(device.device_id)),
        );
        let mut cleared = Vec::new();
        let event = Self::log_event(
            GALLERY_REMOVED,
            gallery_key(&gallery_id),
            actor.person.clone(),
            &GalleryRemovedEvent {
                gallery_id: gallery_id.clone(),
            },
        );
        let files =
            self.store
                .delete_gallery(&gallery_id, self.clock.now(), &event, |transaction| {
                    for owner in &owners {
                        if self.settings.clear_in(
                            transaction,
                            actor,
                            owner,
                            GALLERY_SETTING,
                            &gallery_id.0,
                        )? {
                            cleared.push(owner.clone());
                        }
                    }
                    Ok(())
                })?;
        for owner in &cleared {
            self.settings.note_written(owner);
        }
        for file_name in files {
            self.remove_file(&file_name);
        }
        self.wake_followers();
        self.reply(actor, re, &WallpaperGalleryRemoved { gallery_id });
        Ok(())
    }

    fn remove_picture(
        &self,
        actor: &Actor,
        re: MessageId,
        picture_id: PictureId,
    ) -> Result<(), PortError> {
        let Some(picture) = self.store.picture(&picture_id)? else {
            self.refuse(actor, re, AdminRefusedReason::NotFound, "no such picture");
            return Ok(());
        };
        let own = actor.person.as_ref() == Some(&picture.added_by);
        let allowed = admin_only(actor) || (actor.role == Some(Role::Member) && own);
        if !allowed {
            self.deny(
                actor,
                re,
                "only an admin or the person who added it may remove it",
            );
            return Ok(());
        }
        let event = Self::log_event(
            GALLERY_PICTURE_REMOVED,
            gallery_picture_key(&picture_id),
            actor.person.clone(),
            &GalleryPictureRemovedEvent {
                picture_id: picture_id.clone(),
                gallery_id: picture.gallery_id.clone(),
            },
        );
        self.store
            .delete_picture(&picture_id, self.clock.now(), &event)?;
        self.remove_file(&picture.file_name);
        if !own {
            self.access_log.note(
                actor,
                &picture.added_by,
                AdminAccessKind::Change,
                WallpaperPictureRemove::TYPE,
            );
        }
        self.wake_followers();
        self.reply(actor, re, &WallpaperPictureRemoved { picture_id });
        Ok(())
    }

    fn reorder_pictures(
        &self,
        actor: &Actor,
        re: MessageId,
        message: WallpaperPicturesReorder,
    ) -> Result<(), PortError> {
        let WallpaperPicturesReorder {
            gallery_id,
            picture_ids,
        } = message;
        let event = Self::log_event(
            GALLERY_PICTURES_REORDERED,
            gallery_order_key(&gallery_id),
            actor.person.clone(),
            &GalleryPicturesReorderedEvent {
                gallery_id: gallery_id.clone(),
                picture_ids: picture_ids.clone(),
            },
        );
        match self
            .store
            .reorder_pictures(&gallery_id, &picture_ids, self.clock.now(), &event)?
        {
            ReorderOutcome::Saved => self.wake_followers(),
            ReorderOutcome::SameOrder => {}
            ReorderOutcome::OtherPictures => {
                self.refuse(
                    actor,
                    re,
                    AdminRefusedReason::GalleryChanged,
                    "these are not the pictures the gallery has now",
                );
                return Ok(());
            }
            ReorderOutcome::NoGallery => {
                self.refuse(actor, re, AdminRefusedReason::NotFound, "no such gallery");
                return Ok(());
            }
        }
        self.reply(
            actor,
            re,
            &WallpaperPicturesReordered {
                gallery_id,
                picture_ids,
            },
        );
        Ok(())
    }

    async fn assign(
        &self,
        actor: &Actor,
        re: MessageId,
        message: WallpaperAssign,
    ) -> Result<(), PortError> {
        if let Some(gallery) = &message.gallery_id
            && self.store.gallery(gallery)?.is_none()
        {
            self.refuse(actor, re, AdminRefusedReason::NotFound, "no such gallery");
            return Ok(());
        }
        let owner = match message.device_id {
            None => SettingOwner::Household,
            Some(device) => {
                let owner = SettingOwner::Device(device.clone());
                if !may_assign(actor, &owner, self.is_household_device(&device)?) {
                    self.refuse(
                        actor,
                        re,
                        AdminRefusedReason::InvalidValue,
                        "only a household device shows a wallpaper",
                    );
                    return Ok(());
                }
                owner
            }
        };
        self.write_assignment(actor, owner, message.gallery_id.as_ref())
            .await?;
        self.wake_followers();
        self.reply(actor, re, &WallpaperAssigned {});
        Ok(())
    }

    /// Write the `wallpaper_gallery_id` setting through the settings service, so the audit
    /// log has it. `None` clears it. A write that was stale is sent again once.
    async fn write_assignment(
        &self,
        actor: &Actor,
        owner: SettingOwner,
        gallery: Option<&GalleryId>,
    ) -> Result<(), PortError> {
        if self.assigned(&owner)?.as_ref() == gallery {
            return Ok(());
        }
        let value = gallery.map_or(Value::Null, |id| Value::String(id.0.clone()));
        let mut based_on = None;
        for _ in 0..2 {
            let outcome = self
                .settings
                .save(
                    actor,
                    vec![SettingWrite {
                        change: ChangeId(new_id()),
                        owner: owner.clone(),
                        setting_key: GALLERY_SETTING.to_string(),
                        value: value.clone(),
                        based_on,
                    }],
                )
                .await?;
            if !outcome.applied.is_empty() {
                return Ok(());
            }
            if let Some(refused) = outcome.refused.first() {
                based_on = Some(refused.version);
                continue;
            }
            return Err(PortError::refused("the assignment cannot be saved"));
        }
        Err(PortError::refused("the assignment changed meanwhile"))
    }

    // ---- Pictures ---------------------------------------------------------------------

    fn remove_file(&self, file_name: &str) {
        let _ = std::fs::remove_file(self.folder.join(file_name));
    }

    /// Add a picture to a gallery for this person. The file is kept as it was uploaded; its
    /// type comes from the content type, as for a person's photo.
    /// Admins may add to every gallery, members where the gallery allows it, guests never.
    pub fn add_picture(
        &self,
        actor: &Actor,
        gallery_id: &GalleryId,
        content_type: Option<&str>,
        bytes: &[u8],
    ) -> Result<WallpaperPicture, AddError> {
        let gallery = self.store.gallery(gallery_id)?.ok_or(AddError::NotFound)?;
        let person: PersonId = actor.person.clone().ok_or(AddError::Forbidden)?;
        if !may_add(actor.role, Some(&gallery)) {
            return Err(AddError::Forbidden);
        }
        if bytes.is_empty() {
            return Err(AddError::Empty);
        }
        if bytes.len() > WALLPAPER_PICTURE_MAX_BYTES {
            return Err(AddError::TooLarge);
        }
        let media_type = content_type
            .map(|value| value.split(';').next().unwrap_or("").trim())
            .unwrap_or_default();
        let extension = extension_of(media_type).ok_or(AddError::Unsupported)?;
        let picture_id = PictureId(new_id());
        let file_name = format!("{}.{extension}", picture_id.0);
        create_private_dir(&self.folder)
            .and_then(|()| write_private_atomic(&self.folder.join(&file_name), bytes))
            .map_err(|error| PortError::other(format!("wallpaper file: {error}")))?;
        let row = PictureRow {
            picture_id,
            gallery_id: gallery.gallery_id,
            file_name: file_name.clone(),
            media_type: media_type.to_string(),
            added_by: person,
        };
        let picture = Self::picture_of(&row);
        let event = Self::log_event(
            GALLERY_PICTURE_ADDED,
            gallery_picture_key(&row.picture_id),
            Some(row.added_by.clone()),
            &GalleryPictureAddedEvent {
                picture_id: row.picture_id.clone(),
                gallery_id: row.gallery_id.clone(),
                picture_path: picture.picture_path.clone(),
                added_by: row.added_by.clone(),
            },
        );
        // The permission is judged again in the transaction of the insert, with the role
        // the device has then: the gallery may have been closed to members or removed, or
        // the device revoked, since the first check.
        match self
            .store
            .insert_picture(&row, &actor.device, self.clock.now(), &event, may_add)
        {
            Ok(true) => {}
            Ok(false) => {
                self.remove_file(&file_name);
                return Err(match self.store.gallery(gallery_id) {
                    Ok(Some(_)) => AddError::Forbidden,
                    _ => AddError::NotFound,
                });
            }
            Err(error) => {
                self.remove_file(&file_name);
                return Err(error.into());
            }
        }
        self.wake_followers();
        Ok(picture)
    }

    /// A picture as uploaded: its media type and bytes.
    pub fn picture_file(
        &self,
        picture_id: &PictureId,
    ) -> Result<Option<(String, Vec<u8>)>, PortError> {
        let Some(row) = self.store.picture(picture_id)? else {
            return Ok(None);
        };
        Ok(std::fs::read(self.folder.join(row.file_name))
            .ok()
            .map(|bytes| (row.media_type, bytes)))
    }

    /// Who a device credential is, when it belongs to an active device.
    pub fn actor_of_credential(&self, credential: &str) -> Result<Option<Actor>, PortError> {
        let credential = heem_protocol::ids::Credential(credential.to_string());
        let Some(device) = self.identity.device_by_credential(&credential)? else {
            return Ok(None);
        };
        Ok(Some(
            self.identity.actor(&device.id, device.person.as_ref())?,
        ))
    }
}
