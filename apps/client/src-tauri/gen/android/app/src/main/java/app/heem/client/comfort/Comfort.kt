package app.heem.client.comfort

import android.app.Activity
import android.content.Context
import android.media.AudioManager
import android.webkit.JavascriptInterface

// The tablet's comfort settings, applied to the device. No permission is
// needed: the window brightness is the app's own, and the music volume can be
// set without the do-not-disturb access.
//
// The web page calls `window.HeemComfort?.setBrightnessPercent(n)` and
// `window.HeemComfort?.setVolumePercent(n)`, with n from 0 to 100.
class ComfortChannel(private val activity: Activity) {
  // Sets the brightness of this app's window. 0 is the dimmest the window
  // allows, not off; the system's own brightness is left alone.
  @JavascriptInterface
  fun setBrightnessPercent(percent: Int) {
    val fraction = percent.coerceIn(0, 100) / 100f
    activity.runOnUiThread {
      val attributes = activity.window.attributes
      attributes.screenBrightness = fraction
      activity.window.attributes = attributes
    }
  }

  // Sets the music stream volume (the stream the assistant's replies play on),
  // scaled to the device's own maximum.
  @JavascriptInterface
  fun setVolumePercent(percent: Int) {
    val audio = activity.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    val maximum = audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC)
    val level = Math.round(percent.coerceIn(0, 100) * maximum / 100f)
    audio.setStreamVolume(AudioManager.STREAM_MUSIC, level, 0)
  }
}
