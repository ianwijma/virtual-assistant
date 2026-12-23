package app.heem.client.voice

import android.content.Context
import android.os.VibrationAttributes
import android.os.VibrationEffect
import android.os.VibratorManager
import android.util.Log

// The moments the phone may vibrate for.
enum class VibrationMoment(val logName: String) {
  // A notification that is not silent arrived.
  NOTIFICATION("notification"),

  // An assistant starts to listen (idle to listening).
  LISTENING("listening"),
}

// Vibration of the phone. The notification channels have vibration off, so
// this is the only place anything vibrates, and only when the setting allows.
object Vibration {
  private const val TAG = "HeemVibration"

  // `value` is the `vibration` setting: `on`, `off_in_conversation`, `off`.
  // Anything else, or none, is off. A notification may arrive during a
  // conversation (`inConversation`); the listening moment is always in one.
  fun shouldVibrate(value: String?, moment: VibrationMoment, inConversation: Boolean): Boolean =
    when (value) {
      "on" -> true
      "off_in_conversation" -> moment == VibrationMoment.NOTIFICATION && !inConversation
      else -> false
    }

  // One short predefined effect. A notification needs USAGE_NOTIFICATION to
  // vibrate from the background; a moment of a conversation is a touch.
  fun vibrate(context: Context, moment: VibrationMoment) {
    Log.i(TAG, "vibrate ${moment.logName}")
    val vibrator = context.getSystemService(VibratorManager::class.java)?.defaultVibrator ?: return
    val usage =
      if (moment == VibrationMoment.NOTIFICATION) VibrationAttributes.USAGE_NOTIFICATION
      else VibrationAttributes.USAGE_TOUCH
    vibrator.vibrate(
      VibrationEffect.createPredefined(VibrationEffect.EFFECT_CLICK),
      VibrationAttributes.Builder().setUsage(usage).build(),
    )
  }
}
