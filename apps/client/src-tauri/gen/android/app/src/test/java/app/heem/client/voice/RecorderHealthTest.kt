package app.heem.client.voice

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class RecorderHealthTest {
  @Test
  fun anErrorOrManyEmptyReadsInARowAreAFailure() {
    val health = RecorderHealth()
    health.opened()
    assertFalse(health.readFailed(640))
    assertTrue(health.readFailed(-6))

    health.opened()
    repeat(RecorderHealth.EMPTY_READS_MAX - 1) { assertFalse(health.readFailed(0)) }
    // Sound in between starts the count again.
    assertFalse(health.readFailed(320))
    repeat(RecorderHealth.EMPTY_READS_MAX - 1) { assertFalse(health.readFailed(0)) }
    assertTrue(health.readFailed(0))
  }

  @Test
  fun aRecorderThatDiesAfterAMomentKeepsThePauseGrowing() {
    val health = RecorderHealth()
    val pauses = List(7) {
      health.failed()
      assertFalse(health.worksAgainAfter(20))
      health.pauseMillis()
    }
    assertEquals(listOf(1_000L, 2_000L, 4_000L, 8_000L, 16_000L, 30_000L, 30_000L), pauses)
    assertTrue(health.worthTelling())
    assertTrue(health.worksAgainAfter(RecorderHealth.WORKS_AFTER_MILLIS))
    assertFalse(health.worthTelling())
  }
}
