package app.heem.client.kiosk

import android.app.Activity
import android.app.ActivityManager
import android.app.admin.DevicePolicyManager
import android.content.ComponentName
import android.content.Context
import android.util.Log
import android.webkit.JavascriptInterface

// Holds the app in lock task mode. As device owner the app is allowed in
// lock task mode silently; otherwise Android pins the screen and asks to
// confirm. The way out is `release`, which only Rust reaches.
object Kiosk {
  private const val TAG = "HeemKiosk"

  // Set when a hold was asked for but could not start yet, for example because
  // the activity is not in the foreground. `retryHold` (from onResume) tries again.
  private var holdPending = false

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

  // Leaves lock task mode, and drops a hold that still waits. Rust calls it
  // through MainActivity.leaveKiosk after the server accepted an admin's code
  // or an admin switched kiosk mode off in the admin panel (kiosk_exit.rs,
  // decisions 1822, 1824, 1825). Must run on the UI thread.
  fun release(activity: Activity) {
    holdPending = false
    val manager = activity.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
    if (manager.lockTaskModeState == ActivityManager.LOCK_TASK_MODE_NONE) return
    try {
      activity.stopLockTask()
    } catch (error: RuntimeException) {
      Log.w(TAG, "Cannot leave lock task mode", error)
    }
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
}

// The web page calls `window.HeemKiosk?.hold()`. It has no way to leave.
class KioskChannel(private val activity: Activity) {
  @JavascriptInterface
  fun hold() {
    activity.runOnUiThread { Kiosk.hold(activity) }
  }
}
