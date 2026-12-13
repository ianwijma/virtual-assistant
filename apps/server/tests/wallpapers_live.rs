//! Wallpapers over real connections: an admin makes a gallery, uploads pictures over
//! HTTPS, assigns the gallery to a household device, and the device follows the
//! household log, folds the gallery and changes picture at the gallery's interval.

mod common;

use std::io::Cursor;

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
use image::{ImageFormat, RgbImage};

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    RgbImage::new(width, height)
        .write_to(&mut bytes, ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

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
    for (width, height) in [(4000, 3000), (800, 600)] {
        let response = https_request(
            &server,
            &ca,
            "POST",
            &upload_path,
            &[("Authorization", &bearer)],
            &png(width, height),
        )
        .await;
        assert_eq!(response.status, 200);
        let body: WallpaperPictureAdded = serde_json::from_slice(&response.body_bytes).unwrap();
        added.push(body.picture);
    }

    // The scaled copy comes back as a JPEG that fits inside 2560 pixels.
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
    let scaled = image::load_from_memory_with_format(&download.body_bytes, ImageFormat::Jpeg)
        .expect("a JPEG");
    assert_eq!((scaled.width(), scaled.height()), (2560, 1920));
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
