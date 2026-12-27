//! "Open settings" on the phone: the system's page for this app, where the
//! microphone can be allowed. The opener plugin only views https links, so the
//! intent is started by `MainActivity.openAppSettings` in Kotlin, which this
//! command calls through the webview's JNI handle.

use tauri::WebviewWindow;

/// Calls a `MainActivity` method without arguments or result, by name.
#[cfg(target_os = "android")]
pub(crate) fn call_activity(window: &WebviewWindow, method: &'static str) -> Result<(), String> {
    call_activity_or(window, method, || {})
}

/// Like [`call_activity`], and runs `failed` when the method threw or is not
/// there.
#[cfg(target_os = "android")]
pub(crate) fn call_activity_or(
    window: &WebviewWindow,
    method: &'static str,
    failed: impl FnOnce() + Send + 'static,
) -> Result<(), String> {
    window
        .with_webview(move |webview| {
            webview.jni_handle().exec(move |env, activity, _webview| {
                let called = env.call_method(activity, method, "()V", &[]);
                if called.is_err() {
                    // A Java exception stays pending until it is cleared.
                    let _ = env.exception_clear();
                    failed();
                }
            });
        })
        .map_err(|error| error.to_string())
}

/// Opens Android's page where the person lets this app past Do Not Disturb.
#[tauri::command]
pub fn open_do_not_disturb_settings(window: WebviewWindow) -> Result<(), String> {
    open_settings_page(&window, "openDoNotDisturbSettings")
}

/// Opens this app's page in the Android settings.
#[tauri::command]
pub fn open_app_settings(window: WebviewWindow) -> Result<(), String> {
    open_settings_page(&window, "openAppSettings")
}

fn open_settings_page(window: &WebviewWindow, method: &'static str) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        call_activity(window, method)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (window, method);
        Err("The app's settings page opens on Android only.".to_string())
    }
}
