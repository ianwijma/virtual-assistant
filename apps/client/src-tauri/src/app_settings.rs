//! "Open settings" on the phone: the system's page for this app, where the
//! microphone can be allowed. The opener plugin only views https links, so the
//! intent is started by `MainActivity.openAppSettings` in Kotlin, which this
//! command calls through the webview's JNI handle.

use tauri::WebviewWindow;

/// Opens this app's page in the Android settings.
#[tauri::command]
pub fn open_app_settings(window: WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        window
            .with_webview(|webview| {
                webview.jni_handle().exec(|env, activity, _webview| {
                    let called = env.call_method(activity, "openAppSettings", "()V", &[]);
                    if called.is_err() {
                        // A Java exception stays pending until it is cleared.
                        let _ = env.exception_clear();
                    }
                });
            })
            .map_err(|error| error.to_string())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = window;
        Err("The app's settings page opens on Android only.".to_string())
    }
}
