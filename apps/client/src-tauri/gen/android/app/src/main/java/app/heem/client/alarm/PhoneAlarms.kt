package app.heem.client.alarm

import android.app.AlarmManager
import android.app.KeyguardManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.media.AudioAttributes
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.UserManager
import android.provider.Settings
import android.text.format.DateFormat
import android.util.Log
import androidx.core.app.NotificationCompat
import app.heem.client.MainActivity
import app.heem.client.R
import app.heem.client.voice.VoiceNotifications
import app.heem.client.voice.VoiceService
import java.util.Date
import java.util.concurrent.atomic.AtomicInteger
import uniffi.heem_client_lib.AlarmAct
import uniffi.heem_client_lib.PhoneRing
import uniffi.heem_client_lib.RelayStart
import uniffi.heem_client_lib.ServerRingAct
import uniffi.heem_client_lib.SoundingRing
import uniffi.heem_client_lib.phoneAlarmsActed
import uniffi.heem_client_lib.phoneAlarmsSounding
import uniffi.heem_client_lib.phoneCanShowRings
import uniffi.heem_client_lib.phoneServerRingsActed
import uniffi.heem_client_lib.startRelayWithoutScreens

// The alarms and timers of this phone. Rust tells what waits; this sets an
// exact alarm of the system for the next one, because Android always lets that
// start the sound. A ring the server sends starts it at once, with the same
// alarm behind it. `AlarmService` has the sound, `AlarmActivity` the screen
// over the lock screen. Rust hears of a ring once it is heard, and only then
// does the server count it as rung.
//
// The list is kept in storage that is readable before the first unlock, so it
// also rings after a restart of the phone at night.
//
// Everything here runs on the main thread, except where it says otherwise.
object PhoneAlarms {
  private const val TAG = "HeemAlarms"
  private const val PREFERENCES = "alarms"
  private const val KEY_LIST = "list"
  // Nobody is signed in: nothing rings, whatever the list says.
  private const val KEY_SIGNED_OUT = "signed_out"
  private const val KEY_VOLUME_BEFORE = "volume_before"
  private const val CHANNEL = "alarms"
  private const val CHANNEL_THROUGH = "alarms_through_do_not_disturb"
  private const val CHANNEL_WITH_SOUND = "alarms_with_sound"
  private const val CHANNEL_MISSED = "alarms_missed"
  const val NOTIFICATION_ID = 2

  private val mainHandler = Handler(Looper.getMainLooper())

  // Held while the list or the mark that nobody is signed in changes, with
  // what is written and set of them. Nothing of Rust is called under it.
  private val lock = Any()

  @Volatile private var list: AlarmList? = null

  // Counts the ends of a sign-in. Any thread.
  private val signOuts = AtomicInteger()

  // Told after each change: the alarm screen.
  var onChanged: (() -> Unit)? = null

  // At the start of the process.
  fun install(context: Context) {
    val manager = context.getSystemService(NotificationManager::class.java)
    // The service plays the sound, on the alarm volume and repeating.
    manager.createNotificationChannel(alarmChannel(CHANNEL, "Alarms and timers"))
    // For when Android does not let the service start: the channel sounds.
    manager.createNotificationChannel(
      alarmChannel(CHANNEL_WITH_SOUND, "Alarms and timers, by the notification").apply {
        setSound(
          Uri.parse("android.resource://${context.packageName}/${R.raw.alarm}"),
          AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_ALARM)
            .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
            .build(),
        )
      }
    )
    manager.createNotificationChannel(
      NotificationChannel(CHANNEL_MISSED, "Missed alarms", NotificationManager.IMPORTANCE_LOW)
    )
    // An earlier process may have ended while the volume was raised.
    AlarmSound.putVolumeBack(context)
    tellRust(context)
  }

  private fun alarmChannel(id: String, name: String) =
    NotificationChannel(id, name, NotificationManager.IMPORTANCE_HIGH).apply {
      setSound(null, null)
      enableVibration(false)
    }

  // For a pending reset or sign out: nothing of the old sign-in rings.
  fun clear(context: Context) {
    preferences(context).edit().remove(KEY_LIST).commit()
    list = AlarmList()
    schedule(context)
  }

  // The acts Rust has not taken in yet.
  fun waitingActs(context: Context): List<AlarmAct> =
    list(context).acts.filter { it.isOwn }
      .map { AlarmAct(it.timerId, it.dueAt, it.snoozed, it.actedAt) }

  // On a thread of Rust. A phone that is only not signed in yet has an empty
  // list, and no mark.
  fun alarmsChanged(context: Context, alarms: uniffi.heem_client_lib.PhoneAlarms) {
    val told = signOuts.get()
    // A list from before the sign-in ended says nothing any more.
    onMain { if (told == signOuts.get()) fromRust(context, alarms) }
  }

  // On a thread of Rust: home removed the phone, or another person pairs it.
  // Nothing may ring from the moment this returns, also when the process ends
  // right after: Rust keeps the removal only then. The rest follows on the main
  // thread. The mark stays until home signs the phone in: a start without home
  // may tell the old alarms again, and none of them is set.
  fun signInEnded(context: Context) {
    synchronized(lock) {
      signOuts.incrementAndGet()
      val written = preferences(context).edit()
        .putBoolean(KEY_SIGNED_OUT, true)
        .remove(KEY_LIST)
        .commit()
      if (!written) Log.e(TAG, "could not write that nobody is signed in")
      list = AlarmList()
      context.getSystemService(AlarmManager::class.java).cancel(systemAlarm(context))
    }
    onMain { signedOut(context) }
  }

  // On a thread of Rust: home signed the phone in, and that is kept. Rust tells
  // the alarms anew after this. A phone without the mark goes on as it is.
  fun signedIn(context: Context) = synchronized(lock) {
    if (isSignedOut(context)) {
      preferences(context).edit().remove(KEY_SIGNED_OUT).commit()
    }
    Unit
  }

  private fun isSignedOut(context: Context) =
    preferences(context).getBoolean(KEY_SIGNED_OUT, false)

  private fun fromRust(context: Context, alarms: uniffi.heem_client_lib.PhoneAlarms) {
    if (!alarms.signedIn) {
      signedOut(context)
      return
    }
    val own = OwnRings(
      alarms.ringing.map(::ring),
      alarms.waiting.map(::ring),
      alarms.timersHere.toSet(),
      alarms.ended.map { Ended(it.timerId, it.dueAt, it.butDueAt, it.stoppedAt) },
      alarms.throughDoNotDisturb,
    )
    change(context) { it.fromRust(own, System.currentTimeMillis()) }
  }

  // The server does not know this phone any more, or it signed out: nothing
  // rings, nothing waits, also not what was snoozed.
  // What was posted for its person comes down too. Rust says so at each start
  // for as long as nobody is signed in, so it also happens when the process
  // ended before it could.
  fun signedOut(context: Context) {
    list = AlarmList()
    change(context) {}
    VoiceNotifications.takeDownPosted(context)
  }

  fun settled(context: Context, acts: List<AlarmAct>) =
    change(context) { list ->
      list.settled(acts.map { Act(it.timerId, it.dueAt, it.snoozed, it.actedAt) })
    }

  // The system's alarm went off, or the phone restarted.
  fun wake(context: Context) {
    if (isSignedOut(context)) {
      signedOut(context)
      return
    }
    change(context) { it.ringDue(System.currentTimeMillis()) }
    if (ringing(context).isNotEmpty()) startRust(context)
  }

  // The sound plays: from now on what rings counts as rung.
  fun heard(context: Context) {
    if (ringing(context).none { it.soundedAt == 0L }) return
    change(context) { it.heard(System.currentTimeMillis()) }
    SendJob.schedule(context)
  }

  // A ring the server sent for an alarm of another device, or of this phone
  // when the server did not hear in time that it rang.
  fun ringFromServer(context: Context, ring: Ring) =
    change(context) { it.ringFromServer(ring, System.currentTimeMillis()) }

  fun serverRingGone(context: Context, notificationId: String, snoozed: Boolean) {
    val list = list(context)
    val known = (list.ringing + list.waiting).any { it.notificationId == notificationId } ||
      list.acts.any { it.notificationId == notificationId }
    if (known) change(context) { it.serverRingGone(notificationId, snoozed) }
  }

  // Stop or Snooze was pressed.
  fun act(context: Context, snoozed: Boolean) {
    change(context) { it.act(System.currentTimeMillis(), snoozed) }
    SendJob.schedule(context)
  }

  fun ringing(context: Context): List<Ring> = list(context).ringing

  fun sounds(context: Context) = list(context).sounds(System.currentTimeMillis())

  // Also when nothing changed: the sound of a ring ends after a while.
  fun refresh(context: Context) = change(context) {}

  // The app came to the screen. When Android may not show a ring, this is
  // where the person finds its buttons.
  fun appOpened(context: Context) {
    val canShow = canShow(context)
    phoneCanShowRings(canShow)
    if (!canShow && sounds(context)) context.startActivity(screen(context))
  }

  private fun canShow(context: Context): Boolean {
    val manager = context.getSystemService(NotificationManager::class.java)
    val channelOff = manager.getNotificationChannel(CHANNEL)?.importance ==
      NotificationManager.IMPORTANCE_NONE
    val overTheLockScreen = Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE ||
      manager.canUseFullScreenIntent()
    return manager.areNotificationsEnabled() && !channelOff && overTheLockScreen
  }

  private fun change(context: Context, edit: (AlarmList) -> Unit) {
    synchronized(lock) {
      // While nobody is signed in there is nothing to change.
      if (isSignedOut(context)) list = AlarmList() else edit(list(context))
      // Written before anything else, so nothing is forgotten by a restart.
      preferences(context).edit().putString(KEY_LIST, list(context).write()).commit()
      schedule(context)
    }
    tellRust(context)
    show(context, list(context))
    onChanged?.invoke()
  }

  private fun tellRust(context: Context) {
    val list = list(context)
    phoneAlarmsSounding(
      list.ringing.filter { it.isOwn && it.soundedAt != 0L }
        .map { SoundingRing(it.timerId, it.dueAt, it.soundedAt) }
    )
    phoneAlarmsActed(waitingActs(context))
    phoneServerRingsActed(
      list.acts.filterNot { it.isOwn }
        .map { ServerRingAct(it.notificationId, it.snoozed, it.actedAt) }
    )
  }

  private fun list(context: Context): AlarmList = synchronized(lock) {
    list ?: (
      if (isSignedOut(context)) AlarmList()
      else AlarmList.read(preferences(context).getString(KEY_LIST, "")!!)
      ).also { list = it }
  }

  private fun preferences(context: Context): SharedPreferences =
    context.applicationContext.createDeviceProtectedStorageContext()
      .getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)

  // The media volume before a ring raised it, -1 when none did. Kept before it
  // is raised, so it can always be put back.
  fun volumeBefore(context: Context): Int = preferences(context).getInt(KEY_VOLUME_BEFORE, -1)

  fun keepVolumeBefore(context: Context, volume: Int) {
    preferences(context).edit().putInt(KEY_VOLUME_BEFORE, volume).commit()
  }

  private fun systemAlarm(context: Context) = PendingIntent.getBroadcast(
    context, 0, Intent(context, AlarmReceiver::class.java), PendingIntent.FLAG_IMMUTABLE,
  )

  private fun schedule(context: Context) {
    val manager = context.getSystemService(AlarmManager::class.java)
    val fire = systemAlarm(context)
    val next = list(context).nextAt(System.currentTimeMillis())
    if (next == null) {
      manager.cancel(fire)
      return
    }
    // An alarm clock: exact, also in Doze and battery saving, and it may start
    // the service that rings. One in the past goes off at once.
    val clock = AlarmManager.AlarmClockInfo(next, VoiceNotifications.openApp(context))
    try {
      manager.setAlarmClock(clock, fire)
    } catch (error: SecurityException) {
      Log.e(TAG, "no exact alarms: it may ring late without a connection", error)
      manager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, next, fire)
    }
  }

  private fun show(context: Context, list: AlarmList) {
    val manager = context.getSystemService(NotificationManager::class.java)
    val service = Intent(context, AlarmService::class.java)
    if (list.sounds(System.currentTimeMillis())) {
      try {
        context.startForegroundService(service)
      } catch (error: RuntimeException) {
        Log.e(TAG, "could not start ringing", error)
        ringByNotification(context)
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

  // Android refused the service. The notification itself sounds then, over and
  // over. It does not count as heard: the system's alarm tries the service
  // again, and the server delivers the ring too.
  fun ringByNotification(context: Context) {
    val notification = notification(context, CHANNEL_WITH_SOUND)
    notification.flags = notification.flags or Notification.FLAG_INSISTENT
    context.getSystemService(NotificationManager::class.java).notify(NOTIFICATION_ID, notification)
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
      // Nobody is signed in here: an alarm that outlived the last sign-in,
      // such as when the process ended just then, is not to ring.
      if (started == RelayStart.NOT_SIGNED_IN) {
        onMain { signedOut(context.applicationContext) }
      }
    }, "heem-alarm-relay").start()
  }

  // What it is called. Several that ring together are one.
  fun names(rings: List<Ring>): String =
    rings.map { it.label.trim() }.filter { it.isNotEmpty() }.distinct().joinToString(", ")

  // The names, or none while the phone is locked and the person hides the
  // texts of notifications there.
  fun namesToShow(context: Context, rings: List<Ring>): String {
    val locked = context.getSystemService(KeyguardManager::class.java).isKeyguardLocked
    return if (locked && !textsOnTheLockScreen(context)) "" else names(rings)
  }

  // Android's own setting for notifications on the lock screen. Not readable:
  // hidden, the careful side.
  private fun textsOnTheLockScreen(context: Context): Boolean = try {
    Settings.Secure.getInt(context.contentResolver, LOCK_SCREEN_TEXTS, 1) != 0 &&
      Settings.Secure.getInt(context.contentResolver, LOCK_SCREEN_NOTIFICATIONS, 1) != 0
  } catch (error: SecurityException) {
    Log.w(TAG, "the lock screen's setting cannot be read", error)
    false
  }

  private const val LOCK_SCREEN_TEXTS = "lock_screen_allow_private_notifications"
  private const val LOCK_SCREEN_NOTIFICATIONS = "lock_screen_show_notifications"

  fun kind(rings: List<Ring>): String = if (rings.any { it.isAlarm }) "Alarm" else "Timer"

  private fun screen(context: Context) =
    Intent(context, AlarmActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

  fun notification(context: Context, onChannel: String? = null): Notification {
    val rings = ringing(context)
    val sounds = sounds(context)
    val at = rings.minOfOrNull { it.dueAt } ?: System.currentTimeMillis()
    val time = DateFormat.getTimeFormat(context).format(Date(at))
    val text = if (sounds) "${kind(rings)}, $time" else "${kind(rings)}, rang at $time"
    val stop = action(context, AlarmReceiver.STOP)
    val channel = onChannel ?: if (sounds) channel(context) else CHANNEL_MISSED
    fun build(title: String) = NotificationCompat.Builder(context, channel)
      .setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
      .setContentTitle(title)
      .setContentText(text)
      .setCategory(NotificationCompat.CATEGORY_ALARM)
      .setPriority(NotificationCompat.PRIORITY_MAX)
      .setOngoing(sounds)
      .setOnlyAlertOnce(onChannel == null)
      .setContentIntent(VoiceNotifications.openApp(context))
      // Android 14 lets a person swipe an ongoing one away too: that stops it.
      .setDeleteIntent(stop)
      .addAction(0, "Stop", stop)
      .addAction(0, "Snooze", action(context, AlarmReceiver.SNOOZE))
    val builder = build(names(rings).ifEmpty { kind(rings) })
      // Where the person hides texts on the lock screen, Android shows the one
      // without a name.
      .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
      .setPublicVersion(build(kind(rings)).build())
    if (sounds) {
      val screen = PendingIntent.getActivity(
        context, 0, screen(context), PendingIntent.FLAG_IMMUTABLE,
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

  // Whether the person let alarms through Do Not Disturb: in the app, and in
  // Android's settings. Kept in the list, so it also holds before the first
  // unlock.
  private fun mayPass(context: Context, manager: NotificationManager) =
    list(context).through && manager.isNotificationPolicyAccessGranted

  // Whether Do Not Disturb blocks alarms now, and this one is to ring anyway.
  fun passesBlockedAlarms(context: Context): Boolean {
    val manager = context.getSystemService(NotificationManager::class.java)
    if (!mayPass(context, manager)) return false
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
    if (!mayPass(context, manager)) {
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
    Ring(
      ring.timerId, ring.dueAt, ring.ringsAt, ring.label, ring.isAlarm,
      snoozedAt = ring.snoozedAt ?: 0,
    )
}
