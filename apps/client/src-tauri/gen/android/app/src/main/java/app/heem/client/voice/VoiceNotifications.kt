package app.heem.client.voice

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Handler
import android.os.Looper
import androidx.core.app.ActivityCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import uniffi.heem_bridge.VoiceListener
import uniffi.heem_bridge.voiceListen
import uniffi.heem_bridge.voiceNotificationShown

// Registers the one voice listener, so notifications arrive whether or not the
// microphone service runs (the two permissions are independent). Speech and
// state go on to the voice service when it runs and are dropped when it does
// not. The application class calls `install` once, at app start.
object VoiceNotifications {
  const val CHANNEL_VOICE = "voice"
  private const val CHANNEL_NOTIFICATIONS = "notifications"
  private const val CHANNEL_NOTIFICATIONS_SILENT = "notifications_silent"
  private const val ARRIVAL_SILENT = "silent"
  private const val PREFERENCES = "notifications"
  private const val KEY_SHOWN = "shown_deliveries"
  private const val MAX_SHOWN = 256

  private val mainHandler = Handler(Looper.getMainLooper())

  fun install(context: Context) {
    val application = context.applicationContext
    // Tauri loads the library too; UniFFI (JNA) needs it loaded by name.
    System.loadLibrary("heem_client_lib")
    val manager = application.getSystemService(NotificationManager::class.java)
    manager.createNotificationChannel(
      NotificationChannel(CHANNEL_VOICE, "Voice", NotificationManager.IMPORTANCE_LOW)
    )
    manager.createNotificationChannel(
      NotificationChannel(
        CHANNEL_NOTIFICATIONS_SILENT,
        "Notifications (silent)",
        NotificationManager.IMPORTANCE_LOW,
      )
    )
    manager.createNotificationChannel(
      NotificationChannel(
        CHANNEL_NOTIFICATIONS,
        "Notifications",
        NotificationManager.IMPORTANCE_DEFAULT,
      )
    )
    voiceListen(listener(application))
  }

  // Called on the relay's read task: only forward or post, never block.
  private fun listener(application: Context) = object : VoiceListener {
    override fun playSpeechFrame(pcm: ByteArray) {
      VoiceService.active?.speechFrame(pcm)
    }

    override fun speechStateChanged(state: String) {
      VoiceService.active?.speechState(state)
    }

    override fun voiceSessionEnded() {
      VoiceService.active?.sessionEnded()
    }

    override fun connectionChanged(connected: Boolean) {
      VoiceService.connectionChanged(connected)
    }

    override fun showNotification(
      notificationId: String,
      deliveryId: String,
      title: String,
      body: String,
      arrival: String,
    ) {
      mainHandler.post {
        // The server sends a delivery again until it is confirmed: one posted
        // before, also before a restart, is only confirmed again.
        if (wasShown(application, deliveryId) ||
          notify(application, notificationId, title, body, arrival)
        ) {
          rememberShown(application, deliveryId)
          voiceNotificationShown(deliveryId)
        }
      }
    }
  }

  // The deliveries posted, newest last, kept across restarts.
  private fun shownDeliveries(context: Context): List<String> =
    context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
      .getString(KEY_SHOWN, "")!!
      .split('\n')
      .filter { it.isNotEmpty() }

  private fun wasShown(context: Context, deliveryId: String) =
    deliveryId in shownDeliveries(context)

  private fun rememberShown(context: Context, deliveryId: String) {
    val shown = (shownDeliveries(context) - deliveryId + deliveryId).takeLast(MAX_SHOWN)
    // Written before the receipt is sent, so a restart never shows it twice.
    context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
      .edit()
      .putString(KEY_SHOWN, shown.joinToString("\n"))
      .commit()
  }

  // Silent notifications arrive quietly; one with a sound or spoken aloud arrives
  // audibly. Who speaks a spoken one is decision 1519: the phone only shows it.
  // Returns whether it was posted: without the permission it is not, and the
  // server sends it again at the next connection.
  private fun notify(
    context: Context,
    notificationId: String,
    title: String,
    body: String,
    arrival: String,
  ): Boolean {
    if (ActivityCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) !=
      PackageManager.PERMISSION_GRANTED
    ) {
      return false
    }
    val channel = if (arrival == ARRIVAL_SILENT) CHANNEL_NOTIFICATIONS_SILENT else CHANNEL_NOTIFICATIONS
    val notification = NotificationCompat.Builder(context, channel)
      .setSmallIcon(android.R.drawable.ic_dialog_info)
      .setContentTitle(title)
      .setContentText(body)
      .setStyle(NotificationCompat.BigTextStyle().bigText(body))
      .setAutoCancel(true)
      .build()
    NotificationManagerCompat.from(context).notify(notificationId.hashCode(), notification)
    return true
  }
}
