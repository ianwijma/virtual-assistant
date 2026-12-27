package app.heem.client.alarm

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AlarmListTest {
  private val day = 86_400_000L
  private val work = Ring("a", 1_000, 1_000, "Work & gym\nearly", true)
  private val eggs = Ring("b", 5, 5, "Eggs", false, "n1")

  @Test
  fun aRingStaysArmedUntilItIsHeard() {
    val list = AlarmList(waiting = listOf(work))
    list.ringDue(999)
    assertTrue(list.ringing.isEmpty())
    list.ringDue(1_500)
    assertEquals(listOf(work.copy(ringsAt = 1_500)), list.ringing)
    // Not heard: tried again soon, also after a while and after a restart.
    assertEquals(1_600 + AlarmList.TRY_AGAIN_MILLIS, list.nextAt(1_600))
    assertTrue(AlarmList.read(list.write()).sounds(1_000 + day))
    // Rust still has it as waiting: it goes on here.
    list.fromRust(emptyList(), listOf(work), false)
    assertEquals(1, list.ringing.size)
    assertTrue(list.waiting.isEmpty())

    list.heard(1_700)
    assertNull(list.nextAt(1_700))
    assertEquals(1_700, list.ringing.single().soundedAt)
  }

  @Test
  fun aDailyAlarmRingsEveryDayWithoutRust() {
    val days = (0L..2L).map { work.copy(dueAt = 1_000 + it * day, ringsAt = 1_000 + it * day) }
    var list = AlarmList(waiting = days)
    for (now in days.map { it.ringsAt }) {
      list = AlarmList.read(list.write())
      assertEquals(now, list.nextAt(0))
      list.ringDue(now)
      list.heard(now)
      assertEquals(now, list.ringing.single().dueAt)
      list.act(now + 1, snoozed = false)
    }
    assertNull(list.nextAt(0))
    assertEquals(3, list.acts.size)
  }

  @Test
  fun aSnoozeHoldsUntilRustTookItIn() {
    val list = AlarmList(ringing = listOf(work.copy(soundedAt = 1_100)))
    list.act(2_000, snoozed = true)
    val back = work.copy(ringsAt = 2_000 + AlarmList.SNOOZE_MILLIS)
    assertEquals(listOf(back), list.waiting)
    // Told before Rust took the snooze in: it does not ring again.
    list.fromRust(listOf(work.copy(ringsAt = 1_600)), emptyList(), false)
    assertTrue(list.ringing.isEmpty())
    assertEquals(listOf(back), list.waiting)

    list.settled(list.acts)
    list.fromRust(emptyList(), listOf(back), false)
    assertEquals(listOf(back), list.waiting)
    list.ringDue(back.ringsAt)
    assertEquals(0L, list.ringing.single().soundedAt)
  }

  @Test
  fun aStopOrASnoozeElsewhereEndsItHere() {
    val stopped = AlarmList(ringing = listOf(work.copy(soundedAt = 1_100)))
    stopped.fromRust(emptyList(), emptyList(), false)
    assertTrue(stopped.ringing.isEmpty())

    // Snoozed in the app: Rust has it for a later moment.
    val snoozed = AlarmList(ringing = listOf(work.copy(soundedAt = 1_100)))
    snoozed.fromRust(emptyList(), listOf(work.copy(ringsAt = 9_000)), false)
    assertTrue(snoozed.ringing.isEmpty())
    assertEquals(9_000L, snoozed.nextAt(2_000))
  }

  @Test
  fun aRingOfTheServerIsArmedAndItsActsAreKeptUntilTheServerHasThem() {
    var list = AlarmList()
    list.ringFromServer(eggs, 1_000)
    list.ringFromServer(eggs, 1_001)
    assertEquals(1_000L, list.nextAt(1_000))
    list.fromRust(emptyList(), emptyList(), false)
    list.ringDue(1_000)
    list.heard(1_000)
    list.act(2_000, snoozed = true)

    // The process dies: both the act and the snooze are there.
    list = AlarmList.read(list.write())
    assertEquals(listOf(Act("b", 5, true, 2_000, "n1")), list.acts)
    val back = 2_000 + AlarmList.SNOOZE_MILLIS
    assertEquals(back, list.nextAt(2_000))
    // The server has it. The snooze stays armed here.
    list.serverRingGone("n1", snoozed = true)
    assertTrue(list.acts.isEmpty())
    assertEquals(back, list.nextAt(2_000))
    // The server sends it again when it returns: it is one ring.
    list.ringDue(back)
    list.ringFromServer(eggs, back)
    assertEquals(1, list.ringing.size)
    assertTrue(list.waiting.isEmpty())

    // Settled elsewhere: nothing is left.
    list.serverRingGone("n1", snoozed = false)
    assertTrue(list.ringing.isEmpty())
  }

  @Test
  fun oneThatWasStoppedHereIsNotRungAgainByTheServer() {
    val list = AlarmList(ringing = listOf(work.copy(soundedAt = 1_100)))
    list.act(2_000, snoozed = false)
    list.settled(list.acts)
    list.ringFromServer(work.copy(notificationId = "n2"), 3_000)
    assertNull(list.nextAt(3_000))
    assertEquals(listOf(Act("a", 1_000, false, 3_000, "n2")), list.acts)
  }

  @Test
  fun theSoundEndsAfterAWhileAndTheRingStays() {
    val list = AlarmList(ringing = listOf(work.copy(soundedAt = 2_000)))
    assertTrue(list.sounds(2_000 + AlarmList.SOUND_AT_MOST_MILLIS - 1))
    assertFalse(list.sounds(2_000 + AlarmList.SOUND_AT_MOST_MILLIS))
    assertEquals(1, list.ringing.size)
  }

  @Test
  fun whatIsWrittenIsReadBack() {
    val list = AlarmList(
      listOf(work.copy(soundedAt = 3)),
      listOf(eggs),
      listOf(Act("a", 1_000, false, 7), Act("b", 5, true, 8, "n1")),
      listOf(Stopped("c", 1, 2)),
      through = true,
    )
    val read = AlarmList.read(list.write())
    assertEquals(list.ringing, read.ringing)
    assertEquals(list.waiting, read.waiting)
    assertEquals(list.acts, read.acts)
    assertEquals(list.stopped, read.stopped)
    assertTrue(read.through)
    assertFalse(AlarmList.read("").through)
  }
}
