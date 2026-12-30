//! The answers of a device that home removed, until somebody pairs it: those
//! of a device that is not signed in. What it holds stays on the disk, for the
//! same person. Nothing of it is read out, and nothing new is saved.

use heem_bridge::relay::DeviceCopyReply;
use heem_core::ports::PortError;
use heem_protocol::Envelope;
use heem_protocol::clipboard::{ClipboardDeviceHistory, ClipboardDeviceHistoryRead};
use heem_protocol::device_copy::{
    DeviceFigurePackage, DeviceFigurePackageRead, DeviceIdentity, DeviceIdentityRead,
    DeviceListSaved, DeviceLists, DeviceListsRead, DeviceNotifications, DeviceNotificationsRead,
    DevicePeople, DevicePeopleRead, DevicePersonPhotoRead, DeviceRefusedChangeDismiss,
    DeviceRefusedChangeSettled, DeviceRefusedChangeUseMine, DeviceRoomLightReadingSave,
    DeviceRoomLightReadings, DeviceRoomLightReadingsRead, DeviceSettingResult,
    DeviceSettingSaveOutcome, DeviceSettings, DeviceSettingsRead, DeviceSettingsSave,
    DeviceSettingsSaved, DeviceSyncState, DeviceSyncStateRead, DeviceTimerRings,
    DeviceTimerRingsRead, DeviceTimerSaved, DeviceTimers, DeviceTimersRead, DeviceTimersSounding,
    DeviceWallpaper, DeviceWallpaperPictureBytes, DeviceWallpaperPictureRead, DeviceWallpaperRead,
};
use heem_protocol::feedback::{DeviceFeedbackFile, DeviceFeedbackOutcome, FeedbackOutcome};
use heem_protocol::ids::{ListId, TimerId};

use super::{photo_answer, read_failed};

const NOT_SIGNED_IN: &str = "this device is not signed in";

/// The id a timer or list write names. One that makes a new record names none.
fn written_id(message: &Envelope, field: &str) -> String {
    let id = message.body.get(field).and_then(|id| id.as_str());
    id.unwrap_or_default().to_owned()
}

/// The answer to a message of the page about the device's copy. A message that
/// has no answer of its own here is refused.
pub(super) fn answer(message: &Envelope) -> Option<DeviceCopyReply> {
    // The reads: there is nothing.
    if message.is::<DeviceIdentityRead>() {
        return DeviceCopyReply::of(&DeviceIdentity {
            device_id: None,
            person_id: None,
            assistant_id: None,
            household: None,
        });
    }
    if message.is::<DeviceSettingsRead>() {
        return DeviceCopyReply::of(&DeviceSettings {
            settings: Vec::new(),
            waiting_changes: Vec::new(),
        });
    }
    if message.is::<DeviceTimersRead>() {
        return DeviceCopyReply::of(&DeviceTimers { timers: Vec::new() });
    }
    if message.is::<DeviceTimerRingsRead>() {
        return DeviceCopyReply::of(&DeviceTimerRings::default());
    }
    if message.is::<DeviceTimersSounding>() {
        return None;
    }
    if message.is::<DeviceListsRead>() {
        return DeviceCopyReply::of(&DeviceLists {
            lists: Vec::new(),
            ended_shares: Vec::new(),
        });
    }
    if message.is::<DeviceSyncStateRead>() {
        return DeviceCopyReply::of(&DeviceSyncState {
            copy_up_to_date_at: None,
            waiting_changes: Vec::new(),
            refused_changes: Vec::new(),
        });
    }
    if message.is::<DeviceNotificationsRead>() {
        return DeviceCopyReply::of(&DeviceNotifications {
            notifications: Vec::new(),
        });
    }
    if message.is::<DevicePeopleRead>() {
        return DeviceCopyReply::of(&DevicePeople { people: Vec::new() });
    }
    if let Some(Ok(read)) = message.decode::<DevicePersonPhotoRead>() {
        return DeviceCopyReply::of(&photo_answer(read.person_id, None));
    }
    if let Some(Ok(read)) = message.decode::<DeviceFigurePackageRead>() {
        return DeviceCopyReply::of(&DeviceFigurePackage {
            assistant_id: read.assistant_id,
            figure: None,
            package_base64: None,
        });
    }
    if message.is::<DeviceWallpaperRead>() {
        return DeviceCopyReply::of(&DeviceWallpaper { gallery: None });
    }
    if let Some(Ok(read)) = message.decode::<DeviceWallpaperPictureRead>() {
        return DeviceCopyReply::of(&DeviceWallpaperPictureBytes {
            picture_id: read.picture_id,
            media_type: None,
            picture_base64: None,
        });
    }
    if message.is::<ClipboardDeviceHistoryRead>() {
        return DeviceCopyReply::of(&ClipboardDeviceHistory {
            clipboard_items: Vec::new(),
        });
    }
    if message.is::<DeviceRoomLightReadingsRead>() || message.is::<DeviceRoomLightReadingSave>() {
        return DeviceCopyReply::of(&DeviceRoomLightReadings {
            readings: Vec::new(),
        });
    }

    // The saves: nothing is kept.
    if let Some(Ok(save)) = message.decode::<DeviceSettingsSave>() {
        let refused = save.changes.into_iter().map(|change| DeviceSettingResult {
            owner: change.owner,
            setting_key: change.setting_key,
            outcome: DeviceSettingSaveOutcome::Invalid {
                reason: format!("not saved: {NOT_SIGNED_IN}"),
            },
        });
        return DeviceCopyReply::of(&DeviceSettingsSaved {
            results: refused.collect(),
        });
    }
    if message.is::<DeviceFeedbackFile>() {
        return DeviceCopyReply::of(&DeviceFeedbackOutcome {
            outcome: FeedbackOutcome::NotSent,
        });
    }
    if message.is::<DeviceRefusedChangeUseMine>() || message.is::<DeviceRefusedChangeDismiss>() {
        return DeviceCopyReply::of(&DeviceRefusedChangeSettled { settled: false });
    }
    if message.kind.starts_with("device_copy.timer_") {
        return DeviceCopyReply::of(&DeviceTimerSaved {
            saved: false,
            timer_id: TimerId(written_id(message, "timer_id")),
        });
    }
    if message.kind.starts_with("device_copy.list_") {
        return DeviceCopyReply::of(&DeviceListSaved {
            saved: false,
            list_id: ListId(written_id(message, "list_id")),
            item_id: None,
        });
    }
    read_failed(&PortError::other(NOT_SIGNED_IN))
}
