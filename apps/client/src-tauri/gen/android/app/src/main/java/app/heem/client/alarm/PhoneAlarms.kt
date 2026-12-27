package app.heem.client.alarm

import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Handler
import android.os.Looper
import android.os.UserManager
import android.text.format.DateFormat
import android.util.Log
import androidx.core.app.NotificationCompat
import app.heem.client.MainActivity
import app.heem.client.voice.VoiceNotifications
import app.heem.client.voice.VoiceService
import java.util.Date
import uniffi.heem_client_lib.AlarmAct
import uniffi.heem_client_lib.PhoneRing
import uniffi.heem_client_lib.phoneAlarmsActed
import uniffi.heem_client_lib.phoneRingsThroughDoNotDisturb
import uniffi.heem_client_lib.phoneServerRingActed
import uniffi.heem_client_lib.startRelayWithoutScreens

// The alarms and timers of this phone. Rust tells what rings and what waits;
// this sets an exact alarm of the system for the next one, and makes it ring:
// `AlarmService` has the sound, `AlarmActivity` the screen over the lock screen.
//
// The list is kept in storage that is readable before the first unlock, so it
// also rings after a restart of the phone at night.
//
// Everything here runs on the main thread, except where it says otherwise.
object PhoneAlarms {
  private const val TAG = "HeemAlarms"
  private const val PREFERENCES = "alarms"
  private const val KEY_LIST = "list"
  private const val CHANNEL = "alarms"
  private const val CHANNEL_THROUGH = "alarms_through_do_not_disturb"
  private const val CHANNEL_MISSED = "alarms_missed"
  const val NOTIFICATION_ID = 2

  private val mainHandler = Handler(Looper.getMainLooper())
  private var list: AlarmList? = null

  // Told after each change: the alarm screen.
  var onChanged: (() -> Unit)? = null

  fun install(context: Context) {
    val manager = context.getSystemService(NotificationManager::class.java)
    // The service plays the sound, on the alarm volume and repeating.
    manager.createNotificationChannel(alarmChannel(CHANNEL, "Alarms and timers"))
    manager.createNotificationChannel(
      NotificationChannel(CHANNEL_MISSED, "Missed alarms", NotificationManager.IMPORTANCE_LOW)
    )
  }

  private fun alarmChannel(id: String, name: String) =
    NotificationChannel(id, name, NotificationManager.IMPORTANCE_HIGH).apply {
      setSound(null, null)
      enableVibration(false)
      lockscreenVisibility = Notification.VISIBILITY_PUBLIC
    }

  // For a pending reset or sign out: nothing of the old sign-in rings.
  fun clear(context: Context) {
    storage(context).deleteSharedPreferences(PREFERENCES)
    list = AlarmList()
    schedule(context)
  }

  // The acts Rust has not taken in yet.
  fun waitingActs(context: Context): List<AlarmAct> = list(context).acts.map { it.toRust() }

  fun fromRust(context: Context, ringing: List<PhoneRing>, waiting: List<PhoneRing>) =
    change(context) { it.fromRust(ringing.map(::ring), waiting.map(::ring)) }

  fun settled(context: Context, acts: List<AlarmAct>) =
    change(context) { list ->
      list.settled(acts.map { Act(it.timerId, it.dueAt, it.snoozed, it.actedAt) })
    }

  // The system's alarm went off, or the phone restarted.
  fun wake(context: Context) {
    change(context) {}
    if (ringing(context).isNotEmpty()) startRust(context)
  }

  // A ring the server sent for an alarm of another device.
  fun ringFromServer(context: Context, ring: Ring) = change(context) { it.ringFromServer(ring) }

  fun serverRingGone(context: Context, notificationId: String) {
    if (list(context).ringing.any { it.notificationId == notificationId }) {
      change(context) { it.serverRingGone(notificationId) }
    }
  }

  // Stop or Snooze was pressed.
  fun act(context: Context, snoozed: Boolean) {
    val now = System.currentTimeMillis()
    var over = emptyList<Ring>()
    change(context) { over = it.act(now, snoozed) }
    phoneAlarmsActed(waitingActs(context))
    for (ring in over.filter { it.notificationId != "" }) {
      phoneServerRingActed(ring.notificationId, snoozed, now)
    }
  }

  fun ringing(context: Context): List<Ring> = list(context).ringing

  fun sounds(context: Context) = list(context).sounds(System.currentTimeMillis())

  // Also when nothing changed: the sound of a ring ends after a while.
  fun refresh(context: Context) = change(context) {}

  private fun change(context: Context, edit: (AlarmList) -> Unit) {
    val now = System.currentTimeMillis()
    val list = list(context)
    edit(list)
    list.ringDue(now)
    // Written before it rings, so a stop is never forgotten by a restart.
    storage(context).getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
      .edit().putString(KEY_LIST, list.write()).commit()
    schedule(context)
    show(context, list, now)
    onChanged?.invoke()
  }

  private fun list(context: Context): AlarmList = list ?: AlarmList.read(
    storage(context).getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
      .getString(KEY_LIST, "")!!
  ).also { list = it }

  private fun storage(context: Context) =
    context.applicationContext.createDeviceProtectedStorageContext()

  private fun schedule(context: Context) {
    val manager = context.getSystemService(AlarmManager::class.java)
    val fire = PendingIntent.getBroadcast(
      context, 0, Intent(context, AlarmReceiver::class.java), PendingIntent.FLAG_IMMUTABLE,
    )
    val next = list(context).nextAt()
    if (next == null) {
      manager.cancel(fire)
      return
    }
    // An alarm clock: exact, also in Doze and battery saving, and it may start
    // the service that rings.
    val clock = AlarmManager.AlarmClockInfo(next, VoiceNotifications.openApp(context))
    try {
      manager.setAlarmClock(clock, fire)
    } catch (error: SecurityException) {
      Log.e(TAG, "no exact alarms: it may ring late without a connection", error)
      manager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, next, fire)
    }
  }

  private fun show(context: Context, list: AlarmList, now: Long) {
    val manager = context.getSystemService(NotificationManager::class.java)
    val service = Intent(context, AlarmService::class.java)
    if (list.sounds(now)) {
      try {
        context.startForegroundService(service)
      } catch (error: RuntimeException) {
        Log.e(TAG, "could not start ringing", error)
        manager.notify(NOTIFICATION_ID, notification(context))
      }
      return
    }
    context.stopService(service)
    if (list.ringing.isEmpty()) {
      manager.cancel(NOTIFICATION_ID)
    } else {
      manager.notify(NOTIFICATION_ID, notification(context))
    }
  }

  // Rust rings it too, so the other devices hear of it, and it takes in a stop.
  // Before the first unlock there is no store to open: the acts wait.
  private fun startRust(context: Context) {
    if (VoiceService.active != null || MainActivity.openScreens > 0) return
    if (!context.getSystemService(UserManager::class.java).isUserUnlocked) return
    val dataFolder = context.applicationContext.dataDir.absolutePath
    Thread({
      val started = startRelayWithoutScreens(dataFolder)
      Log.i(TAG, "the relay for a ring: $started")
    }, "heem-alarm-relay").start()
  }

  // What it is called. Several that ring together are one.
  fun names(rings: List<Ring>): String =
    rings.map { it.label.trim() }.filter { it.isNotEmpty() }.distinct().joinToString(", ")

  fun kind(rings: List<Ring>): String = if (rings.any { it.isAlarm }) "Alarm" else "Timer"

  fun notification(context: Context): Notification {
    val rings = ringing(context)
    val sounds = sounds(context)
    val names = names(rings).ifEmpty { kind(rings) }
    val at = rings.minOfOrNull { it.dueAt } ?: System.currentTimeMillis()
    val time = DateFormat.getTimeFormat(context).format(Date(at))
    val stop = action(context, AlarmReceiver.STOP)
    val builder = NotificationCompat.Builder(context, if (sounds) channel(context) else CHANNEL_MISSED)
      .setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
      .setContentTitle(names)
      .setContentText(if (sounds) "${kind(rings)}, $time" else "${kind(rings)}, rang at $time")
      .setCategory(NotificationCompat.CATEGORY_ALARM)
      .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
      .setPriority(NotificationCompat.PRIORITY_MAX)
      .setOngoing(sounds)
      .setOnlyAlertOnce(true)
      .setContentIntent(VoiceNotifications.openApp(context))
      // Android 14 lets a person swipe an ongoing one away too: that stops it.
      .setDeleteIntent(stop)
      .addAction(0, "Stop", stop)
      .addAction(0, "Snooze", action(context, AlarmReceiver.SNOOZE))
    if (sounds) {
      val screen = PendingIntent.getActivity(
        context,
        0,
        Intent(context, AlarmActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        PendingIntent.FLAG_IMMUTABLE,
      )
      builder.setFullScreenIntent(screen, true)
        .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
    }
    return builder.build()
  }

  private fun action(context: Context, name: String) = PendingIntent.getBroadcast(
    context,
    0,
    Intent(context, AlarmReceiver::class.java).setAction(name),
    PendingIntent.FLAG_IMMUTABLE,
  )

  // Whether the person let alarms through Do Not Disturb: here, and in
  // Android's settings.
  private fun mayPass(manager: NotificationManager) =
    phoneRingsThroughDoNotDisturb() && manager.isNotificationPolicyAccessGranted

  // Whether Do Not Disturb blocks alarms now, and this one is to ring anyway.
  fun passesBlockedAlarms(context: Context): Boolean {
    val manager = context.getSystemService(NotificationManager::class.java)
    if (!mayPass(manager)) return false
    return when (manager.currentInterruptionFilter) {
      NotificationManager.INTERRUPTION_FILTER_NONE -> true
      NotificationManager.INTERRUPTION_FILTER_PRIORITY ->
        manager.consolidatedNotificationPolicy.priorityCategories and
          NotificationManager.Policy.PRIORITY_CATEGORY_ALARMS == 0
      else -> false
    }
  }

  // The card passes Do Not Disturb on a channel of its own, which can only be
  // made once Android's permission is given.
  private fun channel(context: Context): String {
    val manager = context.getSystemService(NotificationManager::class.java)
    if (!mayPass(manager)) {
      try {
        manager.deleteNotificationChannel(CHANNEL_THROUGH)
      } catch (error: SecurityException) {
        // It rings on that channel now: Android keeps it until the next ring.
        Log.w(TAG, "the channel through Do Not Disturb is in use", error)
      }
      return CHANNEL
    }
    val channel = alarmChannel(CHANNEL_THROUGH, "Alarms and timers, through Do Not Disturb")
    channel.setBypassDnd(true)
    manager.createNotificationChannel(channel)
    return CHANNEL_THROUGH
  }

  // Any thread.
  fun onMain(block: () -> Unit) {
    mainHandler.post(block)
  }

  private fun ring(ring: PhoneRing) =
    Ring(ring.timerId, ring.dueAt, ring.ringsAt, ring.label, ring.isAlarm)

  private fun Act.toRust() = AlarmAct(timerId, dueAt, snoozed, actedAt)
}
