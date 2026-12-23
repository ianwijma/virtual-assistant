package app.heem.client.voice

import org.junit.Assert.assertEquals
import org.junit.Test

class VibrationTest {
  private fun decide(value: String?, moment: VibrationMoment, inConversation: Boolean) =
    Vibration.shouldVibrate(value, moment, inConversation)

  @Test
  fun onVibratesForEveryMoment() {
    assertEquals(true, decide("on", VibrationMoment.NOTIFICATION, false))
    assertEquals(true, decide("on", VibrationMoment.NOTIFICATION, true))
    assertEquals(true, decide("on", VibrationMoment.LISTENING, true))
  }

  @Test
  fun offInAConversationVibratesOnlyForANotificationOutsideOne() {
    assertEquals(true, decide("off_in_conversation", VibrationMoment.NOTIFICATION, false))
    assertEquals(false, decide("off_in_conversation", VibrationMoment.NOTIFICATION, true))
    assertEquals(false, decide("off_in_conversation", VibrationMoment.LISTENING, true))
  }

  @Test
  fun offOrNoneNeverVibrates() {
    for (value in listOf("off", null, "")) {
      for (moment in VibrationMoment.values()) {
        for (inConversation in listOf(false, true)) {
          assertEquals(false, decide(value, moment, inConversation))
        }
      }
    }
  }
}
