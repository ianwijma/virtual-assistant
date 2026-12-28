package app.heem.client

import android.app.Application
import app.heem.client.alarm.PhoneAlarms
import app.heem.client.voice.VoiceNotifications
import app.heem.client.voice.VoiceService
import java.io.File
import uniffi.heem_client_lib.AlarmAct
import uniffi.heem_client_lib.PhoneListener
import uniffi.heem_client_lib.phoneListen

// Registers the listeners and their notification channels at app start. An
// alarm may start the app before the phone was unlocked the first time: then
// nothing of the app's own storage can be read yet.
class HeemApplication : Application() {
  override fun onCreate() {
    super.onCreate()
    // RestartActivity's own process starts nothing of the app.
    if (getProcessName() != packageName) return
    // Part of a pending reset or sign out (reset/mod.rs). This runs before
    // Rust's set-up, which does the rest and removes the marker.
    if (File(dataDir, "pending_reset.json").exists()) {
      VoiceNotifications.clearForReset(this)
      PhoneAlarms.clear(this)
    }
    VoiceNotifications.install(this)
    PhoneAlarms.install(this)
    phoneListen(listener(), PhoneAlarms.waitingActs(this))
  }

  // Called on threads of the relay and the timers: only hand over.
  private fun listener() = object : PhoneListener {
    override fun listeningChanged() = VoiceService.surroundingsChanged()

    override fun alarmsChanged(alarms: uniffi.heem_client_lib.PhoneAlarms) =
      PhoneAlarms.alarmsChanged(this@HeemApplication, alarms)

    // Waits until it is on the disk.
    override fun signInEnded() = PhoneAlarms.signInEnded(this@HeemApplication)

    override fun signedIn() = PhoneAlarms.signedIn(this@HeemApplication)

    override fun alarmActsSettled(acts: List<AlarmAct>) =
      PhoneAlarms.onMain { PhoneAlarms.settled(this@HeemApplication, acts) }
  }
}
