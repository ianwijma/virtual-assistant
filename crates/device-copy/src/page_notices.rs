//! The notices of the device's copy as messages to the page.

use std::sync::Arc;

use heem_bridge::Ui;
use heem_bridge::relay::RelayCore;
use heem_protocol::clipboard::ClipboardDeviceArrived;
use heem_protocol::device_copy::{
    DeviceFigurePackageChanged, DeviceLayoutsChanged, DeviceListsChanged, DevicePeopleChanged,
    DeviceSettingsChanged, DeviceSyncStateChanged, DeviceTimersChanged, DeviceWallpaperChanged,
};

use crate::DeviceCopy;

/// Tell the page when the device's copy changed, so that it reads it again.
pub fn tell_page_of_changes(core: &Arc<RelayCore>, ui: &Ui, copy: &DeviceCopy) {
    // After a sync changed the timers, the page reads them again.
    copy.timers_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move || core.tell_ui(&ui, &DeviceTimersChanged {})
    });
    copy.timer_rings_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move |rings| core.tell_ui(&ui, &rings)
    });
    // After a waiting setting change was settled, the page reads the settings
    // again; after a figure package was stored, it reads that package again.
    copy.settings_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move |results| core.tell_ui(&ui, &DeviceSettingsChanged { results })
    });
    copy.lists_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move |()| core.tell_ui(&ui, &DeviceListsChanged {})
    });
    copy.people_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move |()| core.tell_ui(&ui, &DevicePeopleChanged {})
    });
    // The outbox or the connection changed: the page reads the sync state again.
    copy.sync_state_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move |()| core.tell_ui(&ui, &DeviceSyncStateChanged {})
    });
    copy.wallpaper_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move |()| core.tell_ui(&ui, &DeviceWallpaperChanged {})
    });
    // An item another device sent here: the clipboard view shows a short notice.
    copy.clipboard_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move |(clipboard_item_id, from_device_id)| {
            core.tell_ui(
                &ui,
                &ClipboardDeviceArrived {
                    clipboard_item_id,
                    from_device_id,
                },
            );
        }
    });
    copy.layouts_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move |screen| core.tell_ui(&ui, &DeviceLayoutsChanged { screen })
    });
    copy.figure_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move |assistant_id| core.tell_ui(&ui, &DeviceFigurePackageChanged { assistant_id })
    });
}
