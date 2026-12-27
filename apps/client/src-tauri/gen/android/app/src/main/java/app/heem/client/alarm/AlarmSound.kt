package app.heem.client.alarm

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioDeviceInfo
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaPlayer
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.util.Log
import app.heem.client.R
import java.io.IOException

// The alarm sound, repeated. On Android's alarm volume, so silent and vibrate
// do not mute it, and Do Not Disturb treats it as an alarm. With headphones
// Android plays it on the phone's speaker too. Main thread only.
//
// `through`: Do Not Disturb blocks alarms, and the person wants it to ring all
// the same (decision 2353). Android then mutes every alarm sound, also of an app
// that may pass. It never mutes an accessibility sound, which follows the media
// volume and the headphones: so the volume is raised for as long as it rings,
// and it plays on the phone's speaker.
class AlarmSound(private val context: Context, private val through: Boolean) {
  private val mainHandler = Handler(Looper.getMainLooper())
  private val audio = context.getSystemService(AudioManager::class.java)
  private val attributes = AudioAttributes.Builder()
    .setUsage(
      if (through) AudioAttributes.USAGE_ASSISTANCE_ACCESSIBILITY else AudioAttributes.USAGE_ALARM
    )
    .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
    .build()
  // What plays, such as music, pauses for it.
  private val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT)
    .setAudioAttributes(attributes)
    .build()
  private var player: MediaPlayer? = null
  private val again = Runnable { playOnce() }

  // Returns whether it plays.
  fun start(): Boolean {
    audio.requestAudioFocus(focus)
    val made = MediaPlayer()
    try {
      made.setAudioAttributes(attributes)
      made.setDataSource(
        context,
        Uri.parse("android.resource://${context.packageName}/${R.raw.alarm}"),
      )
      made.setOnCompletionListener { mainHandler.postDelayed(again, PAUSE_MILLIS) }
      made.prepare()
    } catch (error: IOException) {
      Log.e("HeemAlarms", "the alarm sound cannot be played", error)
      made.release()
      return false
    }
    player = made
    if (through) {
      made.setPreferredDevice(
        audio.getDevices(AudioManager.GET_DEVICES_OUTPUTS)
          .firstOrNull { it.type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER }
      )
      raiseVolume()
    }
    playOnce()
    return made.isPlaying
  }

  private fun raiseVolume() {
    val before = audio.getStreamVolume(AudioManager.STREAM_MUSIC)
    val loud = (audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC) * LOUD).toInt()
    if (before >= loud) return
    // Written first: the process may be killed while it rings.
    PhoneAlarms.keepVolumeBefore(context, before)
    try {
      audio.setStreamVolume(AudioManager.STREAM_MUSIC, loud, 0)
    } catch (error: SecurityException) {
      Log.w("HeemAlarms", "the volume stays as it is", error)
    }
  }

  private fun playOnce() {
    val player = player ?: return
    // Soft during a call: it is at the person's ear.
    val inCall = audio.mode == AudioManager.MODE_IN_CALL ||
      audio.mode == AudioManager.MODE_IN_COMMUNICATION
    val volume = if (inCall) IN_CALL_VOLUME else 1f
    player.setVolume(volume, volume)
    player.start()
  }

  fun stop() {
    mainHandler.removeCallbacks(again)
    player?.release()
    player = null
    putVolumeBack(context)
    audio.abandonAudioFocusRequest(focus)
  }

  companion object {
    // With the sound of 750 ms it starts every 1.5 seconds, as on the desktop.
    private const val PAUSE_MILLIS = 750L
    private const val IN_CALL_VOLUME = 0.125f

    // Where Android's own alarm volume starts: 6 of 7.
    private const val LOUD = 6f / 7f

    // The media volume as it was before a ring raised it, also one of an
    // earlier process.
    fun putVolumeBack(context: Context) {
      val before = PhoneAlarms.volumeBefore(context)
      if (before < 0) return
      try {
        context.getSystemService(AudioManager::class.java)
          .setStreamVolume(AudioManager.STREAM_MUSIC, before, 0)
        PhoneAlarms.keepVolumeBefore(context, -1)
      } catch (error: SecurityException) {
        Log.w("HeemAlarms", "the volume is not put back yet", error)
      }
    }
  }
}
