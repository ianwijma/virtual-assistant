package app.heem.client.voice

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.media.AudioAttributes
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.service.notification.StatusBarNotification
import android.util.Log
import java.util.concurrent.Executors
import androidx.core.app.ActivityCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import app.heem.client.MainActivity
import app.heem.client.R
import app.heem.client.alarm.PhoneAlarms
import app.heem.client.alarm.Ring
import uniffi.heem_bridge.RingOccurrence
import uniffi.heem_bridge.VoiceListener
import uniffi.heem_bridge.voiceAlertSettings
import uniffi.heem_bridge.voiceDeliveryWritten
import uniffi.heem_bridge.voiceEnrolmentFailed
import uniffi.heem_bridge.voiceListen
import uniffi.heem_bridge.voiceNotificationShown
import uniffi.heem_bridge.voiceReceiptsAgain
import uniffi.heem_client_lib.phoneRingIsAlarm

// Registers the one voice listener, so notifications arrive whether or not the
// microphone service runs (the two permissions are independent). Speech and
// state go on to the voice service when it runs and are dropped when it does
// not. The application class calls `install` once, at app start.
object VoiceNotifications {
  const val CHANNEL_VOICE = "voice"
  // The channel before our own sound. Its settings cannot be changed once it
  // is made, so it is replaced by CHANNEL_NOTIFICATIONS_SOUND and deleted.
  private const val CHANNEL_NOTIFICATIONS_OLD = "notifications"
  private const val CHANNEL_NOTIFICATIONS_SOUND = "notifications_sound"
  private const val CHANNEL_NOTIFICATIONS_SILENT = "notifications_silent"
  private const val ARRIVAL_SILENT = "silent"
  private const val ARRIVAL_SPOKEN = "spoken"
  private const val PREFERENCES = "notifications"
  private const val KEY_SHOWN = "shown_deliveries"
  private const val KEY_WRITTEN = "written_deliveries"
  private const val EXTRA_DELIVERY_ID = "app.heem.client.delivery_id"
  // The system notification of a notification is known by its tag, the full
  // notification id, and this one number.
  private const val SYSTEM_NOTIFICATION_ID = 1
  // The app's own group (decision 2008). Without one Android makes one, and
  // mutes a notification that joins it. The summary never makes a sound.
  private const val GROUP = "app.heem.client.notifications"
  private const val SUMMARY_TAG = "app.heem.client.summary"
  private const val TAG = "HeemNotifications"

  private val mainHandler = Handler(Looper.getMainLooper())

  // The enrolment recorder's microphone state, applied on the main thread only.
  // Rust numbers each change with its capture generation; the highest applied
  // so far wins and older ones that arrive late are ignored.
  private var appliedGeneration = 0uL
  // The generation of the run that wants the microphone, 0 for none. Main
  // thread only.
  private var wantedRun = 0uL
  // The voice service was started for a run (not for listening), so the end
  // of the run stops it again. Main thread only.
  private var ownsService = false

  // Whether a conversation runs, while the voice service runs. Start and stop
  // are called by the service, state changes on the relay's read task.
  private val conversation = ConversationTracker()

  const val TITLE_STOPPED = "Heem stopped listening. Tap to open."
  private const val STOPPED_TAG = "app.heem.client.stopped"

  // Opens the app, or brings it forward. Its opening starts the voice service.
  fun openApp(context: Context): PendingIntent =
    PendingIntent.getActivity(
      context,
      0,
      Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
      PendingIntent.FLAG_IMMUTABLE,
    )

  // The voice service ended by itself and no screen says so. It stays when the
  // process ends. Silent: it may come at night.
  fun showStopped(context: Context) {
    val notification = NotificationCompat.Builder(context, CHANNEL_NOTIFICATIONS_SILENT)
      .setSmallIcon(android.R.drawable.ic_dialog_info)
      .setContentTitle(TITLE_STOPPED)
      .setContentIntent(openApp(context))
      .setAutoCancel(true)
      .setSilent(true)
      .build()
    context.getSystemService(NotificationManager::class.java)
      .notify(STOPPED_TAG, SYSTEM_NOTIFICATION_ID, notification)
  }

  fun clearStopped(context: Context) =
    NotificationManagerCompat.from(context).cancel(STOPPED_TAG, SYSTEM_NOTIFICATION_ID)

  // For a pending reset or sign out: takes down every notification of the app
  // and forgets which deliveries were shown. Call before anything reads the
  // preferences. Rust checks that the file is gone (reset/wipe.rs).
  fun clearForReset(context: Context) {
    NotificationManagerCompat.from(context).cancelAll()
    context.deleteSharedPreferences(PREFERENCES)
  }

  // Main thread. A service ended that served run `run`, but its recorder was
  // never made for it: when the run still wants the microphone, capture for
  // it again instead of failing it.
  fun captureAgain(application: Context, run: ULong) {
    if (run == wantedRun) serveRun(application, run)
  }

  // Main thread. Bring the service in line with the newest state Rust told.
  private fun applyMicrophoneWanted(application: Context, generation: ULong, wanted: Boolean) {
    if (generation <= appliedGeneration) return
    appliedGeneration = generation
    wantedRun = if (wanted) generation else 0uL
    if (!wanted) {
      VoiceService.runEnded()
      if (ownsService) {
        ownsService = false
        VoiceService.stopForEnrolment(application)
      }
      return
    }
    serveRun(application, generation)
  }

  // Main thread. A service that runs (or is starting) and is not being
  // stopped serves the run, whoever started it; otherwise one is started.
  private fun serveRun(application: Context, run: ULong) {
    if (VoiceService.serve(run)) return
    ownsService = false
    if (ActivityCompat.checkSelfPermission(application, Manifest.permission.RECORD_AUDIO) !=
      PackageManager.PERMISSION_GRANTED
    ) {
      voiceEnrolmentFailed(run, "microphone_not_allowed")
      return
    }
    try {
      VoiceService.start(application, run)
      ownsService = true
    } catch (error: RuntimeException) {
      Log.e(TAG, "could not start the voice service for the enrolment", error)
      voiceEnrolmentFailed(run, "microphone_not_found")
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
      ).apply { enableVibration(false) }
    )
    createSoundChannel(application, manager)
    voiceListen(listener(application))
  }

  // The channel that plays our own sound, made once. It has vibration off:
  // the app vibrates by itself, by the setting. The old channel is deleted. A
  // person who blocked the old one keeps that choice: the new channel is made
  // blocked too (they can switch it on again in the system settings). The
  // other things a person changed on the old channel (importance, sound) are
  // not carried over: that was the point of the new channel.
  private fun createSoundChannel(application: Context, manager: NotificationManager) {
    val old = manager.getNotificationChannel(CHANNEL_NOTIFICATIONS_OLD)
    val blockedBefore = old?.importance == NotificationManager.IMPORTANCE_NONE
    if (old != null) manager.deleteNotificationChannel(CHANNEL_NOTIFICATIONS_OLD)
    // Importance is only read from a channel made now: one that exists stays.
    val importance =
      if (blockedBefore && manager.getNotificationChannel(CHANNEL_NOTIFICATIONS_SOUND) == null) {
        NotificationManager.IMPORTANCE_NONE
      } else {
        NotificationManager.IMPORTANCE_DEFAULT
      }
    val channel = NotificationChannel(CHANNEL_NOTIFICATIONS_SOUND, "Notifications", importance)
    channel.setSound(
      Uri.parse("android.resource://${application.packageName}/${R.raw.notification}"),
      AudioAttributes.Builder()
        .setUsage(AudioAttributes.USAGE_NOTIFICATION)
        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
        .build(),
    )
    channel.enableVibration(false)
    manager.createNotificationChannel(channel)
  }

  // Called on the relay's read task: only forward or post, never block.
  private fun listener(application: Context) = object : VoiceListener {
    override fun playSpeechFrame(pcm: ByteArray) {
      VoiceService.active?.speechFrame(pcm)
    }

    override fun speechStateChanged(state: String) {
      VoiceService.active?.speechState(state)
      conversationMoment(application, state)
    }

    override fun voiceSessionEnded() {
      conversation.reset()
      VoiceService.active?.sessionEnded()
    }

    // An admin removed this phone. With the screens open they say so; without
    // them there is nothing left to listen for. What was posted for its person
    // comes down, after the posts that came before.
    override fun signInRefused() {
      inOrder {
        mainHandler.post {
          // First: nothing of it may ring once the process is gone.
          PhoneAlarms.signedOut(application)
          if (MainActivity.openScreens == 0) VoiceService.stopForGood(application)
        }
      }
    }

    // A run of the enrolment recorder started (`wanted`) or ended. The calls
    // may cross between threads: all are applied on the main thread, newest
    // generation wins, so a late start of an ended run starts nothing.
    override fun enrolmentMicrophoneWanted(generation: ULong, wanted: Boolean) {
      mainHandler.post { applyMicrophoneWanted(application, generation, wanted) }
    }

    override fun connectionChanged(connected: Boolean) {
      VoiceService.connectionChanged(connected)
      if (!connected) {
        conversation.reset()
        return
      }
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
      ring: RingOccurrence?,
    ) {
      // An alarm or a timer always rings, whatever the sound settings say.
      if (ring != null) {
        inOrder {
          val isAlarm = phoneRingIsAlarm(ring.timerId)
          mainHandler.post {
            val rings = Ring(
              ring.timerId,
              ring.dueAt,
              System.currentTimeMillis(),
              title.ifBlank { body },
              isAlarm,
              notificationId,
            )
            ringOnMain(application, deliveryId, rings)
          }
        }
        return
      }
      // Read now, on the relay's task, in order with the state changes: later
      // on the main thread the conversation may have moved on.
      val inConversation = conversation.inConversation()
      // The settings are read at this moment, off the relay's task and the main
      // thread (the database may be busy), then the post is made on the main
      // thread. The executor keeps the order of what came.
      inOrder {
        val alerts = voiceAlertSettings()
        val otherSounds = alerts.otherSounds
        val vibration = alerts.vibration
        mainHandler.post {
          showOnMain(
            application, notificationId, deliveryId, title, body, arrival,
            otherSounds, vibration, inConversation,
          )
        }
      }
    }

    override fun changeNotification(
      notificationId: String,
      deliveryId: String,
      title: String,
      body: String,
    ) {
      inOrder { mainHandler.post { changeOnMain(application, notificationId, deliveryId, title, body) } }
    }

    // A notification deleted, or settled here or on another device: its system
    // notification comes down.
    override fun removeNotification(
      notificationId: String,
      deliveryId: String,
      ringSnoozed: Boolean,
    ) {
      inOrder {
        mainHandler.post {
          // Also when it was never posted: confirmed, the server stops sending it.
          NotificationManagerCompat.from(application).cancel(notificationId, SYSTEM_NOTIFICATION_ID)
          clearSummaryWithoutChildren(application, notificationId)
          PhoneAlarms.serverRingGone(application, notificationId, ringSnoozed)
          voiceNotificationShown(deliveryId)
        }
      }
    }

    // The server saved these receipts and never sends them again: they are
    // forgotten. On the main thread, after the posts that came before.
    override fun deliveriesConfirmed(deliveryIds: List<String>) {
      inOrder {
        mainHandler.post {
          forget(application, KEY_SHOWN, deliveryIds)
          forget(application, KEY_WRITTEN, deliveryIds)
        }
      }
    }
  }

  // One background thread for what reads the settings: everything that reaches
  // the main thread goes through it, so the order of what came is kept.
  private val executor = Executors.newSingleThreadExecutor { Thread(it, "heem-alerts") }

  private fun inOrder(block: () -> Unit) {
    executor.execute {
      try {
        block()
      } catch (error: RuntimeException) {
        Log.e(TAG, "a notification step failed", error)
      }
    }
  }

  // Main thread. The server sent the ring of an alarm or a timer that was set
  // on another device: it rings here as one of the phone's own does.
  private fun ringOnMain(application: Context, deliveryId: String, ring: Ring) {
    if (!wasShown(application, deliveryId)) PhoneAlarms.ringFromServer(application, ring)
    if (remember(application, KEY_SHOWN, deliveryId)) confirmWritten(application, deliveryId)
  }

  // Main thread.
  private fun showOnMain(
    application: Context,
    notificationId: String,
    deliveryId: String,
    title: String,
    body: String,
    arrival: String,
    otherSounds: Boolean,
    vibration: String?,
    inConversation: Boolean,
  ) {
    // The server sends a delivery again until it is confirmed: one posted
    // before, also before a restart or still in the shade, is only
    // confirmed again.
    val posted = wasShown(application, deliveryId) || isPosted(application, deliveryId)
    if (!posted) {
      val where = notify(application, notificationId, deliveryId, title, body, arrival, otherSounds)
      if (where == null) {
        // The person switched notifications or this channel off: received,
        // not shown. It stays in the app's list and is not sent again. The
        // bridge sends no receipt for one the app's list could not take:
        // the server sends it again, and the list takes it then.
        Log.i(TAG, "notifications are off: a delivery is confirmed without an alert")
        voiceNotificationShown(deliveryId)
        return
      }
      // Really posted for the first time, and not silent: the one place a
      // notification vibrates by hand. When the person made the channel
      // vibrate in Android's settings, and the post is not silent, Android
      // vibrates: not twice, and not against their choice of channel.
      val androidVibrates = !where.silent && channelVibrates(application, where.channel)
      // A spoken one does not: when it is not spoken after all, it comes again
      // with a sound, and vibrates then.
      if (arrival != ARRIVAL_SILENT && arrival != ARRIVAL_SPOKEN && !androidVibrates &&
        Vibration.shouldVibrate(vibration, VibrationMoment.NOTIFICATION, inConversation)
      ) {
        Vibration.vibrate(application, VibrationMoment.NOTIFICATION)
      }
    }
    // Written before the receipt is sent, so a restart never shows it
    // twice. Not written, the server sends it again and the shade has it.
    if (remember(application, KEY_SHOWN, deliveryId)) {
      confirmWritten(application, deliveryId)
    }
  }

  // Main thread. A change never alerts, also when it is sent again: it only
  // updates a notification that is still posted, on the silent channel, and it
  // keeps the delivery id of the post. One that is not posted stays away. With
  // notifications off it is confirmed all the same. Explicitly silent, on the
  // channel of the post, also when the person made the silent channel alert in
  // the system settings.
  private fun changeOnMain(
    application: Context,
    notificationId: String,
    deliveryId: String,
    title: String,
    body: String,
  ) {
    val posted = postedNotification(application, notificationId)
    if (posted != null) {
      val postedDelivery = posted.notification.extras.getString(EXTRA_DELIVERY_ID) ?: ""
      val channel = posted.notification.channelId ?: CHANNEL_NOTIFICATIONS_SILENT
      post(application, notificationId, postedDelivery, title, body, channel, silent = true)
    }
    voiceNotificationShown(deliveryId)
  }

  // The voice service started: a conversation counts from idle.
  fun serviceStarted() = conversation.start()

  // The voice service was torn down while the connection may stay up: no
  // conversation holds, and a late state change is ignored.
  fun serviceStopped() = conversation.stop()

  // The assistant's state changed. Only idle to listening is the moment an
  // assistant starts to listen: in a call the state returns to listening after
  // every answer. Called on the relay's read task: nothing here blocks. The
  // tracker only counts while the voice service runs: a conversation that the
  // phone does not take part in gives no tone and no buzz.
  private fun conversationMoment(application: Context, state: String) {
    if (!conversation.changed(state)) return
    // The edge is decided here, in order; the settings are read when the sound
    // is due, on the background thread, which keeps the order of the sounds.
    inOrder {
      val alerts = voiceAlertSettings()
      if (Vibration.shouldVibrate(alerts.vibration, VibrationMoment.LISTENING, true)) {
        Vibration.vibrate(application, VibrationMoment.LISTENING)
      }
      if (alerts.conversationSounds) ListeningTone.play(application)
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

  // Take down every notification of the server. The app's own, such as the
  // voice service's, stay.
  fun takeDownPosted(context: Context) {
    val manager = context.getSystemService(NotificationManager::class.java)
    manager.activeNotifications
      .filter { it.notification.extras.containsKey(EXTRA_DELIVERY_ID) }
      .forEach { manager.cancel(it.tag, it.id) }
    manager.cancel(SUMMARY_TAG, SYSTEM_NOTIFICATION_ID)
  }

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

  // One with a sound arrives audibly. A silent one arrives quietly, and so does a
  // spoken one: the server speaks it over the voice path (decision 1519), and
  // sends it again with a sound when that did not work out. Returns where it was posted, or null when it was not: the person switched
  // notifications, or this channel, off.
  private fun notify(
    context: Context,
    notificationId: String,
    deliveryId: String,
    title: String,
    body: String,
    arrival: String,
    otherSounds: Boolean,
  ): Posted? {
    // Sounds off in this device's settings: the silent channel, for all. Such
    // a notification is also posted silent, so a silent channel the person
    // made alert in the system settings cannot sound (or vibrate) for it.
    val quiet = arrival == ARRIVAL_SILENT || arrival == ARRIVAL_SPOKEN || !otherSounds
    val channel = if (quiet) CHANNEL_NOTIFICATIONS_SILENT else CHANNEL_NOTIFICATIONS_SOUND
    if (!post(context, notificationId, deliveryId, title, body, channel, silent = quiet)) return null
    return Posted(channel, quiet)
  }

  // Where a notification was posted, and whether it was posted silent.
  private class Posted(val channel: String, val silent: Boolean)

  // Whether the channel, as the person has it now, vibrates by itself.
  private fun channelVibrates(context: Context, channel: String): Boolean =
    context.getSystemService(NotificationManager::class.java)
      .getNotificationChannel(channel)?.shouldVibrate() == true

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
      .setContentIntent(TappedNotification.open(context, notificationId))
      .setAutoCancel(true)
      .setSilent(silent)
      .setOnlyAlertOnce(silent)
      .setGroup(GROUP)
      .setGroupAlertBehavior(
        if (silent) NotificationCompat.GROUP_ALERT_SUMMARY else NotificationCompat.GROUP_ALERT_CHILDREN
      )
      .addExtras(Bundle().apply { putString(EXTRA_DELIVERY_ID, deliveryId) })
      .build()
    // Before its first child, so that Android never groups the child itself.
    showSummary(context, manager)
    manager.notify(notificationId, SYSTEM_NOTIFICATION_ID, notification)
    return true
  }

  // Silent, on the silent channel. Posted again it changes nothing.
  private fun showSummary(context: Context, manager: NotificationManagerCompat) {
    val summary = NotificationCompat.Builder(context, CHANNEL_NOTIFICATIONS_SILENT)
      .setSmallIcon(android.R.drawable.ic_dialog_info)
      .setContentTitle("Notifications")
      .setGroup(GROUP)
      .setGroupSummary(true)
      .setGroupAlertBehavior(NotificationCompat.GROUP_ALERT_CHILDREN)
      .setOnlyAlertOnce(true)
      .setSilent(true)
      .setAutoCancel(true)
      .build()
    try {
      manager.notify(SUMMARY_TAG, SYSTEM_NOTIFICATION_ID, summary)
    } catch (error: SecurityException) {
      Log.w(TAG, "the summary was not posted", error)
    }
  }

  // The summary goes with the last notification. `gone` was cancelled just now
  // and may still be in the list.
  private fun clearSummaryWithoutChildren(context: Context, gone: String) {
    val left = context.getSystemService(NotificationManager::class.java)
      .activeNotifications
      .any { it.notification.group == GROUP && it.tag != SUMMARY_TAG && it.tag != gone }
    if (!left) NotificationManagerCompat.from(context).cancel(SUMMARY_TAG, SYSTEM_NOTIFICATION_ID)
  }
}
