package app.heem.client.alarm

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log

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
  }

  companion object {
    const val STOP = "app.heem.client.alarm.STOP"
    const val SNOOZE = "app.heem.client.alarm.SNOOZE"
  }
}
