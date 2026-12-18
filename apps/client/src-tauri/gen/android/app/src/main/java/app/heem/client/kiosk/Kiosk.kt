package app.heem.client.kiosk

import android.app.Activity
import android.app.ActivityManager
import android.app.admin.DevicePolicyManager
import android.content.ComponentName
import android.content.Context
import android.webkit.JavascriptInterface

// Holds the app in lock task mode. As device owner the app is allowed in
// lock task mode silently; otherwise Android pins the screen and asks to
// confirm. The way out is `release`; the web page decides when to call it.
object Kiosk {
  fun hold(activity: Activity) {
    val manager = activity.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
    if (manager.lockTaskModeState != ActivityManager.LOCK_TASK_MODE_NONE) return

    val policy = activity.getSystemService(Context.DEVICE_POLICY_SERVICE) as DevicePolicyManager
    if (policy.isDeviceOwnerApp(activity.packageName)) {
      val admin = ComponentName(activity, KioskAdminReceiver::class.java)
      policy.setLockTaskPackages(admin, arrayOf(activity.packageName))
    }
    activity.startLockTask()
  }

  // Leaves lock task mode. Does nothing when the app is not held.
  fun release(activity: Activity) {
    val manager = activity.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
    if (manager.lockTaskModeState == ActivityManager.LOCK_TASK_MODE_NONE) return
    activity.stopLockTask()
  }
}

// The web page calls `window.HeemKiosk?.hold()` and `window.HeemKiosk?.release()`.
class KioskChannel(private val activity: Activity) {
  @JavascriptInterface
  fun hold() {
    activity.runOnUiThread { Kiosk.hold(activity) }
  }

  @JavascriptInterface
  fun release() {
    activity.runOnUiThread { Kiosk.release(activity) }
  }
}
