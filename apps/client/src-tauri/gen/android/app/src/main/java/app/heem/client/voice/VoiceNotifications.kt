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

// Registers the one voice listener, so notifications arrive whether or not the
// microphone service runs (the two permissions are independent). Speech and
// state go on to the voice service when it runs and are dropped when it does
// not. The application class calls `install` once, at app start.
object VoiceNotifications {
  const val CHANNEL_VOICE = "voice"
  private const val CHANNEL_NOTIFICATIONS = "notifications"
  private const val CHANNEL_NOTIFICATIONS_SILENT = "notifications_silent"
  private const val ARRIVAL_SILENT = "silent"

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
      title: String,
      body: String,
      arrival: String,
    ) {
      mainHandler.post { notify(application, notificationId, title, body, arrival) }
    }
  }

  // Silent notifications arrive quietly; one with a sound or spoken aloud arrives
  // audibly. Who speaks a spoken one is open question 34: the phone only shows it.
  private fun notify(
    context: Context,
    notificationId: String,
    title: String,
    body: String,
    arrival: String,
  ) {
    if (ActivityCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) !=
      PackageManager.PERMISSION_GRANTED
    ) {
      return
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
  }
}
