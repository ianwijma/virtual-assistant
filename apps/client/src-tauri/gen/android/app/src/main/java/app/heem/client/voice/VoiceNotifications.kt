package app.heem.client.voice

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.service.notification.StatusBarNotification
import android.util.Log
import androidx.core.app.ActivityCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import uniffi.heem_bridge.VoiceListener
import uniffi.heem_bridge.voiceDeliveryWritten
import uniffi.heem_bridge.voiceEnrolmentFailed
import uniffi.heem_bridge.voiceListen
import uniffi.heem_bridge.voiceNotificationShown
import uniffi.heem_bridge.voiceReceiptsAgain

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
  private const val KEY_WRITTEN = "written_deliveries"
  private const val EXTRA_DELIVERY_ID = "app.heem.client.delivery_id"
  // The system notification of a notification is known by its tag, the full
  // notification id, and this one number.
  private const val SYSTEM_NOTIFICATION_ID = 1
  private const val TAG = "HeemNotifications"

  private val mainHandler = Handler(Looper.getMainLooper())

  // The enrolment recorder's microphone state, applied on the main thread only.
  // Rust numbers each change with its capture generation; the highest applied
  // so far wins and older ones that arrive late are ignored.
  private var appliedGeneration = 0uL
  // The generation of the run that wants the microphone, 0 for none. Main
  // thread only, like the retiring of a service, so a service that is still
  // serving is matched with the run it serves.
  private var wantedRun = 0uL
  // The voice service was started for a run (not for listening), so the end
  // of the run stops it again. Main thread only.
  private var ownsService = false

  // Main thread, from a service that is not retired: it could not start or
  // ended, so the run it serves is told, and the take does not wait for ever.
  // Rust ignores a report of a run that is already over.
  fun enrolmentFailed(reason: String) {
    val run = wantedRun
    if (run != 0uL) voiceEnrolmentFailed(run, reason)
  }

  // Main thread. Bring the service in line with the newest state Rust told.
  private fun applyMicrophoneWanted(application: Context, generation: ULong, wanted: Boolean) {
    if (generation <= appliedGeneration) return
    appliedGeneration = generation
    wantedRun = if (wanted) generation else 0uL
    if (!wanted) {
      if (ownsService) {
        ownsService = false
        VoiceService.stopForEnrolment(application)
      }
      return
    }
    // A service that runs (or is starting) and is not being stopped serves
    // the run, whoever started it.
    if (VoiceService.usable()) return
    ownsService = false
    if (ActivityCompat.checkSelfPermission(application, Manifest.permission.RECORD_AUDIO) !=
      PackageManager.PERMISSION_GRANTED
    ) {
      voiceEnrolmentFailed(generation, "microphone_not_allowed")
      return
    }
    try {
      VoiceService.start(application, forListening = false)
      ownsService = true
    } catch (error: RuntimeException) {
      Log.e(TAG, "could not start the voice service for the enrolment", error)
      voiceEnrolmentFailed(generation, "microphone_not_found")
    }
  }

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

    // A run of the enrolment recorder started (`wanted`) or ended. The calls
    // may cross between threads: all are applied on the main thread, newest
    // generation wins, so a late start of an ended run starts nothing.
    override fun enrolmentMicrophoneWanted(generation: ULong, wanted: Boolean) {
      mainHandler.post { applyMicrophoneWanted(application, generation, wanted) }
    }

    override fun connectionChanged(connected: Boolean) {
      VoiceService.connectionChanged(connected)
      if (!connected) return
      // A confirmation lost with the connection never comes by itself: the
      // receipts of what is still kept go again, and the server answers them.
      // Only of what the app's own list wrote: one shown but not written stays
      // unconfirmed, so the server sends it again and the list takes it then.
      mainHandler.post {
        val written = deliveries(application, KEY_WRITTEN)
        if (written.isNotEmpty()) voiceReceiptsAgain(written)
      }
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
        // before, also before a restart or still in the shade, is only
        // confirmed again.
        val posted = wasShown(application, deliveryId) || isPosted(application, deliveryId)
        if (!posted && !notify(application, notificationId, deliveryId, title, body, arrival)) {
          // The person switched notifications or this channel off: received,
          // not shown. It stays in the app's list and is not sent again. The
          // bridge sends no receipt for one the app's list could not take:
          // the server sends it again, and the list takes it then.
          Log.i(TAG, "notifications are off: a delivery is confirmed without an alert")
          voiceNotificationShown(deliveryId)
          return@post
        }
        // Written before the receipt is sent, so a restart never shows it
        // twice. Not written, the server sends it again and the shade has it.
        if (remember(application, KEY_SHOWN, deliveryId)) {
          confirmWritten(application, deliveryId)
        }
      }
    }

    override fun changeNotification(
      notificationId: String,
      deliveryId: String,
      title: String,
      body: String,
    ) {
      mainHandler.post {
        // A change never alerts, also when it is sent again: it only updates
        // a notification that is still posted, on the silent channel, and it
        // keeps the delivery id of the post. One that is not posted stays
        // away. With notifications off it is confirmed all the same.
        // Explicitly silent, on the channel of the post, also when the person
        // made the silent channel alert in the system settings.
        val posted = postedNotification(application, notificationId)
        if (posted != null) {
          val postedDelivery = posted.notification.extras.getString(EXTRA_DELIVERY_ID) ?: ""
          val channel = posted.notification.channelId ?: CHANNEL_NOTIFICATIONS_SILENT
          post(application, notificationId, postedDelivery, title, body, channel, silent = true)
        }
        voiceNotificationShown(deliveryId)
      }
    }

    // A notification deleted, or settled here or on another device: its system
    // notification comes down.
    override fun removeNotification(notificationId: String, deliveryId: String) {
      mainHandler.post {
        // Also when it was never posted: confirmed, the server stops sending it.
        NotificationManagerCompat.from(application).cancel(notificationId, SYSTEM_NOTIFICATION_ID)
        voiceNotificationShown(deliveryId)
      }
    }

    // The server saved these receipts and never sends them again: they are
    // forgotten. On the main thread, after the posts that came before.
    override fun deliveriesConfirmed(deliveryIds: List<String>) {
      mainHandler.post {
        forget(application, KEY_SHOWN, deliveryIds)
        forget(application, KEY_WRITTEN, deliveryIds)
      }
    }
  }

  // A shown delivery is confirmed only when the app's own list wrote it, and
  // it is kept as written first, so a receipt sent again after a restart is
  // always of one the list holds. Not written, it stays unconfirmed: the server
  // sends it again, the list takes it then, and it does not alert twice.
  private fun confirmWritten(context: Context, deliveryId: String) {
    if (!voiceDeliveryWritten(deliveryId)) return
    if (remember(context, KEY_WRITTEN, deliveryId)) voiceNotificationShown(deliveryId)
  }

  // The system notification still posted for a notification, or null when
  // none is. Found by its tag, the full notification id: a hash could match
  // another one.
  private fun postedNotification(context: Context, notificationId: String): StatusBarNotification? =
    context.getSystemService(NotificationManager::class.java)
      .activeNotifications
      .firstOrNull { it.tag == notificationId && it.id == SYSTEM_NOTIFICATION_ID }

  // Kept across restarts, newest last: under KEY_SHOWN the deliveries posted,
  // under KEY_WRITTEN those of them the app's own list wrote, whose receipts
  // may go again.
  private fun deliveries(context: Context, key: String): List<String> =
    context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
      .getString(key, "")!!
      .split('\n')
      .filter { it.isNotEmpty() }

  private fun wasShown(context: Context, deliveryId: String) =
    deliveryId in deliveries(context, KEY_SHOWN)

  // Kept until the server says the receipt is saved, however many come
  // after it, so one the server may still send again never alerts twice.
  // Returns whether it was written.
  private fun remember(context: Context, key: String, deliveryId: String): Boolean {
    val kept = deliveries(context, key)
    if (deliveryId in kept) return true
    return write(context, key, kept + deliveryId)
  }

  private fun forget(context: Context, key: String, deliveryIds: List<String>) {
    val kept = deliveries(context, key)
    val left = kept - deliveryIds.toSet()
    if (left.size != kept.size) write(context, key, left)
  }

  private fun write(context: Context, key: String, deliveryIds: List<String>): Boolean =
    context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
      .edit()
      .putString(key, deliveryIds.joinToString("\n"))
      .commit()

  // Whether the system notification of this delivery is still in the shade:
  // posted just before the app stopped, before it was remembered.
  private fun isPosted(context: Context, deliveryId: String) =
    context.getSystemService(NotificationManager::class.java)
      .activeNotifications
      .any { it.notification.extras.getString(EXTRA_DELIVERY_ID) == deliveryId }

  // Silent notifications arrive quietly; one with a sound or spoken aloud arrives
  // audibly. Who speaks a spoken one is decision 1519: the phone only shows it.
  // Returns whether it was posted: not when the person switched notifications,
  // or this channel, off.
  private fun notify(
    context: Context,
    notificationId: String,
    deliveryId: String,
    title: String,
    body: String,
    arrival: String,
  ): Boolean {
    val channel = if (arrival == ARRIVAL_SILENT) CHANNEL_NOTIFICATIONS_SILENT else CHANNEL_NOTIFICATIONS
    return post(context, notificationId, deliveryId, title, body, channel)
  }

  // Posts or replaces the system notification. Returns whether it was posted:
  // not when the person switched notifications, or this channel, off.
  private fun post(
    context: Context,
    notificationId: String,
    deliveryId: String,
    title: String,
    body: String,
    channel: String,
    silent: Boolean = false,
  ): Boolean {
    val manager = NotificationManagerCompat.from(context)
    val channelOff =
      manager.getNotificationChannel(channel)?.importance == NotificationManager.IMPORTANCE_NONE
    if (ActivityCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) !=
      PackageManager.PERMISSION_GRANTED ||
      !manager.areNotificationsEnabled() ||
      channelOff
    ) {
      return false
    }
    val notification = NotificationCompat.Builder(context, channel)
      .setSmallIcon(android.R.drawable.ic_dialog_info)
      .setContentTitle(title)
      .setContentText(body)
      .setStyle(NotificationCompat.BigTextStyle().bigText(body))
      .setAutoCancel(true)
      .setSilent(silent)
      .setOnlyAlertOnce(silent)
      .addExtras(Bundle().apply { putString(EXTRA_DELIVERY_ID, deliveryId) })
      .build()
    manager.notify(notificationId, SYSTEM_NOTIFICATION_ID, notification)
    return true
  }
}
