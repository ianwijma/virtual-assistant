package app.heem.client.alarm

import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.util.Log
import app.heem.client.voice.VoiceService

// Runs for as long as something rings with a sound. `PhoneAlarms` starts it,
// starts it again for each change, and stops it.
class AlarmService : Service() {
  private val mainHandler = Handler(Looper.getMainLooper())
  private var sound: AlarmSound? = null
  private var wakeLock: PowerManager.WakeLock? = null

  // Android did not let it ring: the notification has to.
  private var refused = false

  // The sound of a ring ends after a while: look again then.
  private val lookAgain = Runnable { PhoneAlarms.refresh(this) }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    // Android 13 does not know the type, and needs none.
    val type = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
      ServiceInfo.FOREGROUND_SERVICE_TYPE_SYSTEM_EXEMPTED
    } else {
      0
    }
    try {
      startForeground(PhoneAlarms.NOTIFICATION_ID, PhoneAlarms.notification(this), type)
    } catch (error: RuntimeException) {
      Log.e("HeemAlarms", "could not ring in the foreground", error)
      refused = true
      stopSelf()
      return START_NOT_STICKY
    }
    if (!PhoneAlarms.sounds(this)) {
      stopSelf()
      return START_NOT_STICKY
    }
    if (sound == null) {
      wakeLock = getSystemService(PowerManager::class.java)
        .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "heem:alarm")
        .apply { acquire(AlarmList.SOUND_AT_MOST_MILLIS * 2) }
      val made = AlarmSound(this, PhoneAlarms.passesBlockedAlarms(this))
      if (!made.start()) {
        made.stop()
        refused = true
        stopSelf()
        return START_NOT_STICKY
      }
      sound = made
    }
    mainHandler.removeCallbacks(lookAgain)
    mainHandler.postDelayed(lookAgain, LOOK_AGAIN_MILLIS)
    // Only now does it count as rung, also what joined a sound that plays.
    PhoneAlarms.heard(this)
    // Made again when the process dies while it rings.
    return START_STICKY
  }

  override fun onCreate() {
    super.onCreate()
    rings = true
  }

  override fun onDestroy() {
    rings = false
    mainHandler.removeCallbacks(lookAgain)
    sound?.stop()
    wakeLock?.let { if (it.isHeld) it.release() }
    stopForeground(STOP_FOREGROUND_REMOVE)
    // After this service's own notification is gone.
    if (refused) PhoneAlarms.ringByNotification(this)
    // The process ran for this ring only: the relay goes with it.
    VoiceService.endProcessIfIdle(PROCESS_STAYS_MILLIS)
    super.onDestroy()
  }

  override fun onBind(intent: Intent?): IBinder? = null

  companion object {
    // Whether this service runs. Main thread only.
    var rings = false
      private set

    private const val LOOK_AGAIN_MILLIS = 5_000L

    // Enough for the stop to reach the server.
    private const val PROCESS_STAYS_MILLIS = 20_000L
  }
}
