package app.heem.client.kiosk

import android.app.Activity
import android.app.ActivityManager
import android.app.admin.DevicePolicyManager
import android.content.ComponentName
import android.content.Context
import android.webkit.JavascriptInterface

// Holds the app in lock task mode. As device owner the app is allowed in
// lock task mode silently; otherwise Android pins the screen and asks to
// confirm. There is no way out built here.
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
}

// The web page calls `window.HeemKiosk?.hold()`.
class KioskChannel(private val activity: Activity) {
  @JavascriptInterface
  fun hold() {
    activity.runOnUiThread { Kiosk.hold(activity) }
  }
}
