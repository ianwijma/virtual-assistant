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
    /// Which sound output the volume is of. It goes back with a new volume.
    sound_output_name: Option<String>,
    /// None: no sound output was found.
    volume_percent: Option<u8>,
    /// None: the brightness of the screen the app is on cannot be set.
    brightness_percent: Option<u8>,
    /// Whether the app is on a separate monitor, not on a built-in screen.
    on_separate_monitor: bool,
}

/// The sound server and the screen behind the commands. Each has a lock of its
/// own, so that one that is slow does not hold up the other.
#[derive(Default)]
pub struct ComputerControls {
    #[cfg(target_os = "linux")]
    sound: Arc<Mutex<sound_output::SoundOutput>>,
    #[cfg(target_os = "linux")]
    screen: Arc<Mutex<screen_brightness::ScreenBrightness>>,
}

/// A personal computer's volume and brightness are left alone.
fn is_household(app: &AppHandle) -> bool {
    app.try_state::<Arc<DeviceStore>>()
        .is_some_and(|store| crate::signed_in_as_household(&store))
}

/// Runs `work` on one of the controls, away from the page's thread.
#[cfg(target_os = "linux")]
async fn with_control<C: Send + 'static, T: Send + 'static>(
    control: &Arc<Mutex<C>>,
    work: impl FnOnce(&mut C) -> T + Send + 'static,
) -> Option<T> {
    let control = control.clone();
    tauri::async_runtime::spawn_blocking(move || work(&mut crate::lock(&control)))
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
    if !is_household(&app) {
        return None;
    }
    #[cfg(target_os = "linux")]
    {
        use screen_brightness::ScreenNow;

        let controls = app.state::<ComputerControls>();
        let monitor = monitor_name(&window);
        let (sound, screen) = futures::join!(
            with_control(&controls.sound, |sound| sound.now()),
            with_control(&controls.screen, move |screen| screen
                .now(monitor.as_deref())),
        );
        let (sound_output_name, volume_percent) = sound.flatten().unzip();
        Some(ComputerComfort {
            sound_output_name,
            volume_percent,
            brightness_percent: match screen {
                Some(ScreenNow::Percent(percent)) => Some(percent),
                _ => None,
            },
            on_separate_monitor: matches!(screen, Some(ScreenNow::SeparateMonitor)),
        })
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = window;
        None
    }
}

/// Set the volume of the sound output the page showed. False when that was not
/// done, such as when another output is in use by now. A muted output is heard
/// again, unless the volume is 0.
#[tauri::command]
pub async fn computer_volume_set(
    app: AppHandle,
    sound_output_name: String,
    volume_percent: u8,
) -> bool {
    if !is_household(&app) {
        return false;
    }
    #[cfg(target_os = "linux")]
    {
        let controls = app.state::<ComputerControls>();
        with_control(&controls.sound, move |sound| {
            sound.set_volume_percent(&sound_output_name, volume_percent.min(100))
        })
        .await
        .unwrap_or(false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (sound_output_name, volume_percent);
        false
    }
}

/// Set the brightness of the screen the window is on, where that can be done.
#[tauri::command]
pub async fn computer_brightness_set(
    app: AppHandle,
    window: WebviewWindow,
    brightness_percent: u8,
) {
    if !is_household(&app) {
        return;
    }
    #[cfg(target_os = "linux")]
    {
        let controls = app.state::<ComputerControls>();
        let monitor = monitor_name(&window);
        with_control(&controls.screen, move |screen| {
            screen.set_brightness_percent(monitor.as_deref(), brightness_percent.min(100));
        })
        .await;
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (window, brightness_percent);
}
