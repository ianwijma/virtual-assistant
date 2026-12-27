package app.heem.client.alarm

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log
import app.heem.client.voice.VoiceService

// The system's alarm went off, Stop or Snooze was pressed on the notification,
// or something happened that takes the system's alarms away or moves the clock:
// a restart of the phone, an update of the app, a new time.
class AlarmReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    Log.i("HeemAlarms", "received ${intent.action ?: "the system's alarm"}")
    when (intent.action) {
      STOP -> PhoneAlarms.act(context, snoozed = false)
      SNOOZE -> PhoneAlarms.act(context, snoozed = true)
      else -> PhoneAlarms.wake(context)
    }
    // The phone was unlocked the first time, or the app is new: connect
    // without waiting for the app to be opened. A stop made before the unlock
    // goes to the server, and what was changed meanwhile comes here.
    if (intent.action == Intent.ACTION_BOOT_COMPLETED ||
      intent.action == Intent.ACTION_MY_PACKAGE_REPLACED
    ) {
      VoiceService.startWithoutScreens(context)
    }
  }

  companion object {
    const val STOP = "app.heem.client.alarm.STOP"
    const val SNOOZE = "app.heem.client.alarm.SNOOZE"
  }
}
