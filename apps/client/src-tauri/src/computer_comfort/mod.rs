//! Volume and Brightness in the settings of a household computer (decision
//! 2190): the volume of the sound output in use, and the brightness of the
//! built-in screen. The computer keeps both itself. Heem reads them while the
//! settings are open and sets them only when somebody moves a slider.
//!
//! Linux only. Windows would need `IAudioEndpointVolume` for the volume and
//! `WmiMonitorBrightnessMethods` for a built-in screen. macOS would need
//! CoreAudio's main volume of the default output; for the brightness of a
//! built-in screen it has only a private API (DisplayServices). The rows stay
//! hidden there.

#[cfg(target_os = "linux")]
mod screen_brightness;
#[cfg(target_os = "linux")]
mod sound_output;

use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewWindow};

use crate::storage::DeviceStore;

/// What the computer has now, each a percent from 0 to 100.
#[derive(Serialize)]
pub struct ComputerComfort {
    /// None: the computer has no sound output.
    volume_percent: Option<u8>,
    /// None: the brightness of the screen the app is on cannot be set.
    brightness_percent: Option<u8>,
}

/// The sound server and the screen, one call at a time.
#[derive(Default)]
struct Controls {
    #[cfg(target_os = "linux")]
    sound: sound_output::SoundOutput,
    #[cfg(target_os = "linux")]
    screen: screen_brightness::ScreenBrightness,
}

/// The app's state behind the commands.
#[derive(Clone, Default)]
pub struct ComputerControls(Arc<Mutex<Controls>>);

/// Runs `work` away from the page's thread. None on a computer that is not a
/// household one: a personal computer's volume and brightness are left alone.
async fn with_controls<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce(&mut Controls) -> T + Send + 'static,
) -> Option<T> {
    let household = app
        .try_state::<Arc<DeviceStore>>()
        .is_some_and(|store| crate::signed_in_as_household(&store));
    if !household {
        return None;
    }
    let controls = app.state::<ComputerControls>().inner().clone();
    tauri::async_runtime::spawn_blocking(move || work(&mut crate::lock(&controls.0)))
        .await
        .ok()
}

/// The monitor the window is on, as the desktop names it.
#[cfg(target_os = "linux")]
fn monitor_name(window: &WebviewWindow) -> Option<String> {
    window.current_monitor().ok().flatten()?.name().cloned()
}

/// What the computer has now. None where Heem cannot set either.
#[tauri::command]
pub async fn computer_comfort_read(
    app: AppHandle,
    window: WebviewWindow,
) -> Option<ComputerComfort> {
    #[cfg(target_os = "linux")]
    {
        let monitor = monitor_name(&window);
        with_controls(&app, move |controls| ComputerComfort {
            volume_percent: controls.sound.volume_percent(),
            brightness_percent: controls.screen.brightness_percent(monitor.as_deref()),
        })
        .await
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = window;
        with_controls(&app, |_| None).await.flatten()
    }
}

/// Set the volume of the sound output in use. A muted output is heard again,
/// unless the volume is 0.
#[tauri::command]
pub async fn computer_volume_set(app: AppHandle, volume_percent: u8) {
    #[cfg(target_os = "linux")]
    with_controls(&app, move |controls| {
        controls.sound.set_volume_percent(volume_percent.min(100));
    })
    .await;
    #[cfg(not(target_os = "linux"))]
    let _ = (app, volume_percent);
}

/// Set the brightness of the screen the window is on, where that can be done.
#[tauri::command]
pub async fn computer_brightness_set(
    app: AppHandle,
    window: WebviewWindow,
    brightness_percent: u8,
) {
    #[cfg(target_os = "linux")]
    {
        let monitor = monitor_name(&window);
        with_controls(&app, move |controls| {
            controls
                .screen
                .set_brightness_percent(monitor.as_deref(), brightness_percent.min(100));
        })
        .await;
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (app, window, brightness_percent);
}
