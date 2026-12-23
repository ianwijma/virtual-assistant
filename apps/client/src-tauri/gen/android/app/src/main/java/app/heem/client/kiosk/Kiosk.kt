package app.heem.client.kiosk

import android.app.Activity
import android.app.ActivityManager
import android.app.admin.DevicePolicyManager
import android.content.ComponentName
import android.content.Context
import android.net.Uri
import android.util.Log
import android.webkit.JavascriptInterface
import android.webkit.WebView
import app.heem.client.BuildConfig

// Holds the app in lock task mode. As device owner the app is allowed in
// lock task mode silently; otherwise Android pins the screen and asks to
// confirm. The way out is `release`.
object Kiosk {
  private const val TAG = "HeemKiosk"

  // Set when a hold was asked for but could not start yet, for example because
  // the activity is not in the foreground. `retryHold` (from onResume) tries again.
  private var holdPending = false
  private var warnedReleaseDisabled = false

  fun hold(activity: Activity) {
    holdPending = true
    tryHold(activity, requireFocus = true)
  }

  // As `hold`, but only as device owner, where locking is harmless: the
  // restart after a reset of a locked tablet.
  fun holdAsOwner(activity: Activity) {
    val policy = activity.getSystemService(Context.DEVICE_POLICY_SERVICE) as DevicePolicyManager
    if (policy.isDeviceOwnerApp(activity.packageName)) hold(activity)
  }

  // Called from the activity's onResume.
  fun retryHold(activity: Activity) {
    if (holdPending) tryHold(activity, requireFocus = false)
  }

  // Called from the activity's onWindowFocusChanged(hasFocus = true): a hold that
  // waited while a notification shade or another window had the focus.
  fun onFocusGained(activity: Activity) {
    if (holdPending) tryHold(activity, requireFocus = false)
  }

  private fun tryHold(activity: Activity, requireFocus: Boolean) {
    val manager = activity.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
    if (manager.lockTaskModeState != ActivityManager.LOCK_TASK_MODE_NONE) {
      holdPending = false
      return
    }
    if (requireFocus && !activity.hasWindowFocus()) return

    try {
      val policy = activity.getSystemService(Context.DEVICE_POLICY_SERVICE) as DevicePolicyManager
      if (policy.isDeviceOwnerApp(activity.packageName)) {
        val admin = ComponentName(activity, KioskAdminReceiver::class.java)
        policy.setLockTaskPackages(admin, arrayOf(activity.packageName))
      }
      activity.startLockTask()
      holdPending = false
    } catch (error: IllegalArgumentException) {
      // Not in the foreground: keep the request and retry from onResume.
      Log.w(TAG, "Cannot enter lock task mode now, will retry", error)
    } catch (error: IllegalStateException) {
      Log.w(TAG, "Cannot enter lock task mode now, will retry", error)
    }
  }

  // Leaves lock task mode. Does nothing when the app is not held.
  //
  // Fails closed. The server-verified exit (the admin's code check and the
  // admin-panel switch) is not built yet: see the issue "Check the admin's code
  // for leaving kiosk mode" (decisions 1824, 1825) and the admin-panel switch
  // (decision 1822). Until it is, a release build never leaves kiosk mode from
  // the web page, and a debuggable build does, for development.
  // Must run on the UI thread.
  fun release(activity: Activity, webView: WebView?) {
    if (!BuildConfig.DEBUG) {
      if (!warnedReleaseDisabled) {
        warnedReleaseDisabled = true
        Log.w(TAG, "Leaving kiosk mode from the page is disabled until the server-verified exit exists")
      }
      return
    }
    if (!isOwnOrigin(webView?.url)) {
      Log.w(TAG, "Refusing to leave kiosk mode: the page is not the app's own origin")
      return
    }
    val manager = activity.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
    if (manager.lockTaskModeState == ActivityManager.LOCK_TASK_MODE_NONE) return
    holdPending = false
    activity.stopLockTask()
  }

  // Ends screen pinning before the app restarts itself for a reset or sign
  // out: Android may refuse to start a cleared task while pinned. A device
  // owner's lock task mode stays. Must run on the UI thread.
  fun unpin(activity: Activity) {
    val manager = activity.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
    if (manager.lockTaskModeState != ActivityManager.LOCK_TASK_MODE_PINNED) return
    holdPending = false
    try {
      activity.stopLockTask()
    } catch (error: RuntimeException) {
      Log.w(TAG, "Cannot end screen pinning", error)
    }
  }

  // The origin Tauri serves the app from on Android: http://tauri.localhost
  // (or https with `useHttpsScheme`).
  private fun isOwnOrigin(url: String?): Boolean {
    if (url == null) return false
    val uri = Uri.parse(url)
    return (uri.scheme == "http" || uri.scheme == "https") && uri.host == "tauri.localhost"
  }
}

// The web page calls `window.HeemKiosk?.hold()` and `window.HeemKiosk?.release()`.
class KioskChannel(private val activity: Activity, private val webView: () -> WebView?) {
  @JavascriptInterface
  fun hold() {
    activity.runOnUiThread { Kiosk.hold(activity) }
  }

  @JavascriptInterface
  fun release() {
    activity.runOnUiThread { Kiosk.release(activity, webView()) }
  }
}
