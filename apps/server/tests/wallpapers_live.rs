//! Wallpapers over real connections: an admin makes a gallery, uploads pictures over
//! HTTPS, assigns the gallery to a household device, and the device follows the
//! household log, folds the gallery and changes picture at the gallery's interval.

mod common;

use common::client::TestClient;
use common::{SmtpSink, https_request, start_server};
use heem_core::settings::{SETTING_CHANGED, SettingChanged, SettingOwner};
use heem_core::wallpapers::{WallpaperBook, WallpaperRotation};
use heem_protocol::devices::{ApproveDevice, DeviceDone, ListWaitingDevices, WaitingDevices};
use heem_protocol::ids::{GalleryId, LogId, Timestamp};
use heem_protocol::session::Capabilities;
use heem_protocol::signin::{DeviceForm, DeviceKind, Granted, Register, WaitingForApproval};
use heem_protocol::sync::{Events, Follow, LogEvent};
use heem_protocol::wallpapers::{
    WallpaperAssign, WallpaperAssigned, WallpaperGalleries, WallpaperGalleriesRead,
    WallpaperGallerySave, WallpaperGallerySaved, WallpaperPictureAdded, wallpaper_upload_path,
};

/// The start of a PNG file. The server keeps the bytes as they are and never decodes them.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x40\0\0\0\x40\x08\x02\0\0\0";
/// A second picture, with other bytes.
const PNG_OTHER: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x20\0\0\0\x20\x08\x02\0\0\0";

#[tokio::test]
async fn an_uploaded_picture_reaches_the_assigned_device_which_changes_it_on_time() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    let granted = admin.sign_in_personal(&sink, "admin@example.org").await;

    // A household device, approved by the admin.
    let mut device = TestClient::connect(&server).await;
    device.hello(None).await;
    let _: WaitingForApproval = device
        .ask(&Register {
            kind: DeviceKind::Household,
            form: DeviceForm::Desktop,
            name: "Kitchen".to_string(),
            room: None,
            capabilities: Capabilities::default(),
            waiting_token: None,
        })
        .await;
    let waiting: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    let device_id = waiting.devices[0].device.clone();
    let _: DeviceDone = admin
        .ask(&ApproveDevice {
            device: device_id.clone(),
        })
        .await;
    let device_granted = device.expect::<Granted>().await.0;
    assert_eq!(device_granted.device, device_id);
    device.send(&Follow { from: vec![] }).await;

    // The admin makes a gallery that changes every minute and uploads two pictures.
    let saved: WallpaperGallerySaved = admin
        .ask(&WallpaperGallerySave {
            gallery_id: None,
            gallery_name: "Kitchen".to_string(),
            change_every_minutes: 1,
            members_may_add: false,
        })
        .await;
    let ca = server.ca_certificate_pem.clone();
    let bearer = format!("Bearer {}", granted.credential.0);
    let upload_path = wallpaper_upload_path(&saved.gallery_id);
    let mut added = Vec::new();
    // A type that is not JPEG, PNG or WebP is refused.
    let refused = https_request(
        &server,
        &ca,
        "POST",
        &upload_path,
        &[("Authorization", &bearer), ("Content-Type", "image/gif")],
        PNG,
    )
    .await;
    assert_eq!(refused.status, 415);
    // An empty body is refused.
    let empty = https_request(
        &server,
        &ca,
        "POST",
        &upload_path,
        &[("Authorization", &bearer), ("Content-Type", "image/png")],
        &[],
    )
    .await;
    assert_eq!(empty.status, 400);
    for file in [PNG, PNG_OTHER] {
        let response = https_request(
            &server,
            &ca,
            "POST",
            &upload_path,
            &[("Authorization", &bearer), ("Content-Type", "image/png")],
            file,
        )
        .await;
        assert_eq!(response.status, 200);
        let body: WallpaperPictureAdded = serde_json::from_slice(&response.body_bytes).unwrap();
        added.push(body.picture);
    }

    // The picture comes back byte for byte, with its content type.
    let download = https_request(
        &server,
        &ca,
        "GET",
        &added[0].picture_path,
        &[("Authorization", &bearer)],
        &[],
    )
    .await;
    assert_eq!(download.status, 200);
    assert_eq!(download.body_bytes, PNG);
    assert!(
        download
            .headers
            .to_ascii_lowercase()
            .contains("content-type: image/png")
    );
    // A picture needs a credential.
    let anonymous = https_request(&server, &ca, "GET", &added[0].picture_path, &[], &[]).await;
    assert_eq!(anonymous.status, 401);

    // The admin lists the galleries and assigns the gallery to the device.
    let listed: WallpaperGalleries = admin.ask(&WallpaperGalleriesRead {}).await;
    assert_eq!(listed.galleries.len(), 1);
    assert_eq!(listed.galleries[0].pictures.len(), 2);
    assert_eq!(listed.household_devices.len(), 1);
    let _: WallpaperAssigned = admin
        .ask(&WallpaperAssign {
            gallery_id: Some(saved.gallery_id.clone()),
            device_id: Some(device_id.clone()),
        })
        .await;

    // The device follows the household log: the gallery events and its own assignment.
    let mut events: Vec<LogEvent> = Vec::new();
    let gallery = loop {
        let (page, _) = device.expect::<Events>().await;
        assert_eq!(page.log, LogId::Household);
        events.extend(page.events);
        let book = WallpaperBook::from_events(events.clone());
        let mut device_value = None;
        for event in events.iter().filter(|event| event.kind == SETTING_CHANGED) {
            let Ok(change) = serde_json::from_value::<SettingChanged>(event.data.clone()) else {
                continue;
            };
            if change.setting_key == "wallpaper_gallery_id"
                && change.owner == SettingOwner::Device(device_id.clone())
            {
                device_value = change.value.as_str().map(|id| GalleryId(id.to_string()));
            }
        }
        if let Some(gallery) = book.gallery_for(device_value.as_ref(), None)
            && gallery.pictures.len() == 2
        {
            break gallery;
        }
    };
    assert_eq!(gallery.gallery_id, saved.gallery_id);
    assert_eq!(gallery.change_every_minutes, 1);

    // The device downloads both pictures with its own credential, from the paths it got
    // through the household log, and they are the bytes that were uploaded.
    let device_bearer = format!("Bearer {}", device_granted.credential.0);
    for (picture, uploaded) in gallery.pictures.iter().zip([PNG, PNG_OTHER]) {
        let download = https_request(
            &server,
            &ca,
            "GET",
            &picture.picture_path,
            &[("Authorization", &device_bearer)],
            &[],
        )
        .await;
        assert_eq!(download.status, 200);
        assert_eq!(download.body_bytes, uploaded);
    }

    // Its rotation shows the first picture and changes to the second after a minute.
    let ids = gallery
        .pictures
        .iter()
        .map(|picture| picture.picture_id.clone())
        .collect::<Vec<_>>();
    let mut rotation =
        WallpaperRotation::new(ids.clone(), gallery.change_every_minutes, Timestamp(0));
    assert_eq!(rotation.current(), Some(&ids[0]));
    assert!(!rotation.tick(Timestamp(59_999)));
    assert!(rotation.tick(Timestamp(60_000)));
    assert_eq!(rotation.current(), Some(&ids[1]));

    server.shutdown().await;
}
