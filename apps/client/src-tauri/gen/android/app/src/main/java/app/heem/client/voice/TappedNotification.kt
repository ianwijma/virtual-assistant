package app.heem.client.voice

import android.app.Activity
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.webkit.JavascriptInterface
import app.heem.client.MainActivity
import java.util.concurrent.atomic.AtomicReference

// The notification a person touched in the shade, until the page asks for it.
// It is only an id: the page asks the server what it is about.
object TappedNotification {
  // The page listens for this and then calls `window.HeemTapped?.take()`.
  const val PAGE_EVENT = "heem-notification-tapped"

  private val tapped = AtomicReference<String?>(null)

  // Opens the app, or brings it forward, for this notification. The id is in
  // the address, as Android takes two intents with other extras for the same.
  fun open(context: Context, notificationId: String): PendingIntent =
    PendingIntent.getActivity(
      context,
      0,
      Intent(context, TappedNotificationActivity::class.java)
        .setData(Uri.fromParts("heem-notification", notificationId, null))
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
      PendingIntent.FLAG_IMMUTABLE,
    )

  fun note(notificationId: String) = tapped.set(notificationId)

  val isWaiting get() = tapped.get() != null

  fun take(): String = tapped.getAndSet(null) ?: ""
}

// Notes the touch and opens the app. It shows nothing. It is not exported, so no
// other app can name a notification. A receiver could not do this: Android opens
// no screen from one that a notification started.
class TappedNotificationActivity : Activity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    intent.data?.schemeSpecificPart?.let { TappedNotification.note(it) }
    startActivity(
      Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    )
    finish()
  }
}

class TappedNotificationChannel {
  // The id of the touched notification, once. Empty when there is none.
  @JavascriptInterface
  fun take(): String = TappedNotification.take()
}
