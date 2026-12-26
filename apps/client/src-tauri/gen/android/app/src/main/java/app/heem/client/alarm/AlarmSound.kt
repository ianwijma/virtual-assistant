package app.heem.client.alarm

import android.content.Context
import android.media.AudioAttributes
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
class AlarmSound(private val context: Context) {
  private val mainHandler = Handler(Looper.getMainLooper())
  private val audio = context.getSystemService(AudioManager::class.java)
  private val attributes = AudioAttributes.Builder()
    .setUsage(AudioAttributes.USAGE_ALARM)
    .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
    .build()
  // What plays, such as music, pauses for it.
  private val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT)
    .setAudioAttributes(attributes)
    .build()
  private var player: MediaPlayer? = null
  private val again = Runnable { playOnce() }

  fun start() {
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
      return
    }
    player = made
    playOnce()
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
    audio.abandonAudioFocusRequest(focus)
  }

  private companion object {
    // With the sound of 750 ms it starts every 1.5 seconds, as on the desktop.
    const val PAUSE_MILLIS = 750L
    const val IN_CALL_VOLUME = 0.125f
  }
}
