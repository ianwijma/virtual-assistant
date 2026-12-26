package app.heem.client.alarm

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AlarmListTest {
  private val work = Ring("a", 1_000, 1_000, "Work & gym\nearly", true)
  private val snoozed = work.copy(ringsAt = 2_000 + AlarmList.SNOOZE_MILLIS)

  @Test
  fun itRingsWithoutRustAndASnoozeHoldsUntilRustTookItIn() {
    val list = AlarmList(waiting = listOf(work))
    list.ringDue(999)
    assertTrue(list.ringing.isEmpty())
    list.ringDue(1_500)
    assertEquals(listOf(work.copy(ringsAt = 1_500)), list.ringing)
    assertNull(list.nextAt())

    list.act(2_000, snoozed = true)
    assertEquals(snoozed.ringsAt, list.nextAt())
    // Told before Rust took the snooze in: it does not ring again.
    list.fromRust(listOf(work.copy(ringsAt = 1_600)), emptyList())
    assertTrue(list.ringing.isEmpty())
    assertEquals(listOf(snoozed), list.waiting)

    list.settled(list.acts)
    list.fromRust(emptyList(), listOf(snoozed))
    assertEquals(listOf(snoozed), list.waiting)
    // The snooze returns, also with the act still known.
    list.ringDue(snoozed.ringsAt)
    assertEquals(1, list.ringing.size)
  }

  @Test
  fun aStopElsewhereEndsItAndAServerRingStays() {
    val list = AlarmList(ringing = listOf(work))
    val eggs = Ring("b", 5, 1_200, "Eggs", false, "n1")
    assertTrue(list.ringFromServer(eggs))
    assertFalse(list.ringFromServer(eggs))
    // This phone rings that one itself.
    assertFalse(list.ringFromServer(work.copy(notificationId = "n2")))

    list.fromRust(emptyList(), emptyList())
    assertEquals(listOf(eggs), list.ringing)
    assertTrue(list.serverRingGone("n1"))
    assertFalse(list.serverRingGone("n1"))
    assertTrue(list.ringing.isEmpty())
  }

  @Test
  fun theSoundEndsAfterAWhileAndTheRingStays() {
    val list = AlarmList(ringing = listOf(work))
    assertTrue(list.sounds(1_000 + AlarmList.SOUND_AT_MOST_MILLIS - 1))
    assertFalse(list.sounds(1_000 + AlarmList.SOUND_AT_MOST_MILLIS))
    assertEquals(1, list.ringing.size)
  }

  @Test
  fun whatIsWrittenIsReadBack() {
    val list = AlarmList(listOf(work), listOf(snoozed), listOf(Act("a", 1_000, false, 7)))
    val read = AlarmList.read(list.write())
    assertEquals(list.ringing, read.ringing)
    assertEquals(list.waiting, read.waiting)
    assertEquals(list.acts, read.acts)
    assertTrue(AlarmList.read("").ringing.isEmpty())
  }
}
