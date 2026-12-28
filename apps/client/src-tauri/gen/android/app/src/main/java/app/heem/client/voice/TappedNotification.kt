package app.heem.client.voice

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.webkit.JavascriptInterface
import app.heem.client.MainActivity
import java.util.concurrent.atomic.AtomicReference

// The notification a person touched in the shade, until the page asks for it.
// It is only an id: the page finds what it is about among the notifications
// this device was sent, so an intent of another app can lead nowhere else.
object TappedNotification {
  private const val SCHEME = "heem-notification"
  // The page listens for this and then calls `window.HeemTapped?.take()`.
  const val PAGE_EVENT = "heem-notification-tapped"

  private val tapped = AtomicReference<String?>(null)

  // Opens the app, or brings it forward, for this notification. The id is in
  // the address, as Android takes two intents with other extras for the same.
  fun open(context: Context, notificationId: String): PendingIntent =
    PendingIntent.getActivity(
      context,
      0,
      Intent(context, MainActivity::class.java)
        .setData(Uri.fromParts(SCHEME, notificationId, null))
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
      PendingIntent.FLAG_IMMUTABLE,
    )

  // Whether the activity was opened by a touch on a notification. The list of
  // recent apps starts it with the old intent again: that is no new touch.
  fun note(intent: Intent?): Boolean {
    val address = intent?.data ?: return false
    if (address.scheme != SCHEME) return false
    if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return false
    tapped.set(address.schemeSpecificPart)
    return true
  }

  fun take(): String = tapped.getAndSet(null) ?: ""
}

class TappedNotificationChannel {
  // The id of the touched notification, once. Empty when there is none.
  @JavascriptInterface
  fun take(): String = TappedNotification.take()
}
