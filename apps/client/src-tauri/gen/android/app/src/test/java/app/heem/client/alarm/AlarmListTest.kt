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
  private val heardWork = work.copy(soundedAt = 1_100)

  // Rust knows the timer `a`, and has these.
  private fun rust(
    ringing: List<Ring> = emptyList(),
    waiting: List<Ring> = emptyList(),
    ended: List<Ended> = emptyList(),
  ) = OwnRings(ringing, waiting, setOf("a"), ended)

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
    list.fromRust(rust(waiting = listOf(work)), 1_600)
    assertEquals(1, list.ringing.size)
    assertTrue(list.waiting.isEmpty())

    list.heard(1_700)
    assertNull(list.nextAt(1_700))
    assertEquals(1_700, list.ringing.single().soundedAt)
  }

  @Test
  fun theServersRingNeverSilencesOneThatWasNotHeard() {
    // Android is late with the alarm of 1 000. The server rang it, so Rust has
    // moved on: it is still armed here, whichever comes first.
    val told = AlarmList(waiting = listOf(work))
    told.fromRust(rust(), 11_000)
    assertEquals(1_000L, told.nextAt(11_000))
    told.ringFromServer(work.copy(notificationId = "n2"), 11_100)
    assertEquals(11_100, told.ringing.single().ringsAt)
    assertTrue(told.waiting.isEmpty())

    val sent = AlarmList(waiting = listOf(work))
    sent.ringFromServer(work.copy(notificationId = "n2"), 11_100)
    assertEquals(1, sent.ringing.size)
    sent.fromRust(rust(), 11_200)
    sent.heard(11_300)
    sent.fromRust(rust(), 11_400)
    assertEquals(11_300, sent.ringing.single().soundedAt)

    // Somebody ends it: a stop of it, an edit, or the timer is gone.
    for (over in listOf(
      rust(ended = listOf(Ended("a", 1_000, null))),
      rust(ended = listOf(Ended("a", null, 9_000))),
      OwnRings(),
    )) {
      val list = AlarmList.read(sent.write())
      list.fromRust(over, 12_000)
      assertTrue(list.ringing.isEmpty())
    }
    // An edit that gave it this very moment does not, nor does another timer.
    sent.fromRust(rust(ended = listOf(Ended("a", null, 1_000), Ended("x", null, null))), 12_000)
    assertEquals(1, sent.ringing.size)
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
    val list = AlarmList(ringing = listOf(heardWork))
    list.act(2_000, snoozed = true)
    val back = work.copy(ringsAt = 2_000 + AlarmList.SNOOZE_MILLIS, snoozedAt = 2_000)
    assertEquals(listOf(back), list.waiting)
    // Told before Rust took the snooze in: it does not ring again.
    list.fromRust(rust(ringing = listOf(work.copy(ringsAt = 1_600))), 2_100)
    assertTrue(list.ringing.isEmpty())
    assertEquals(listOf(back), list.waiting)

    list.settled(list.acts)
    list.fromRust(rust(waiting = listOf(back)), 2_200)
    assertEquals(listOf(back), list.waiting)
    list.ringDue(back.ringsAt)
    assertEquals(0L, list.ringing.single().soundedAt)
  }

  @Test
  fun aSnoozeDoesNotOutliveItsAlarm() {
    // Snoozed before the first unlock, so Rust has not taken it in. Meanwhile
    // the alarm was removed or switched off, changed, or stopped after that.
    for (over in listOf(
      OwnRings(),
      rust(ended = listOf(Ended("a", null, 9_000))),
      rust(ended = listOf(Ended("a", 1_000, null, 2_500))),
    )) {
      val list = AlarmList(ringing = listOf(heardWork))
      list.act(2_000, snoozed = true)
      list.fromRust(over, 3_000)
      assertNull(list.nextAt(3_000))
    }
  }

  @Test
  fun aStopFromBeforeTheSnoozeLeavesTheSnooze() {
    // Pressed on another phone at 1 500, and told only now.
    val old = rust(ended = listOf(Ended("a", 1_000, null, 1_500)))
    val list = AlarmList(ringing = listOf(heardWork))
    list.act(2_000, snoozed = true)
    val back = 2_000 + AlarmList.SNOOZE_MILLIS
    list.fromRust(old, 3_000)
    assertEquals(back, list.nextAt(3_000))
    list.ringDue(back)
    list.fromRust(old, back + 1)
    assertEquals(1, list.ringing.size)
    // One that was only late is over: it was stopped before it rang here.
    val late = AlarmList(ringing = listOf(heardWork.copy(ringsAt = day)))
    late.fromRust(old, day + 1)
    assertTrue(late.ringing.isEmpty())
  }

  @Test
  fun aStopOrASnoozeElsewhereEndsItHere() {
    // Rust had it as ringing, and has it no more: stopped in the app.
    val stopped = AlarmList(ringing = listOf(heardWork))
    stopped.fromRust(rust(ringing = listOf(work)), 1_200)
    assertTrue(stopped.ringing.single().rustHasIt)
    stopped.fromRust(rust(), 1_300)
    assertTrue(stopped.ringing.isEmpty())

    // Snoozed in the app: Rust has it for a later moment.
    val snoozed = AlarmList(ringing = listOf(heardWork))
    snoozed.fromRust(rust(waiting = listOf(work.copy(ringsAt = 9_000))), 1_300)
    assertTrue(snoozed.ringing.isEmpty())
    assertEquals(9_000L, snoozed.nextAt(2_000))

    // One that is not due yet and gone from Rust was moved or removed.
    val moved = AlarmList(waiting = listOf(work))
    moved.fromRust(rust(), 900)
    assertNull(moved.nextAt(900))
  }

  @Test
  fun aRingOfTheServerRingsAtOnceAndItsActsAreKeptUntilTheServerHasThem() {
    var list = AlarmList()
    list.ringFromServer(eggs, 1_000)
    list.ringFromServer(eggs, 1_001)
    assertEquals(1_000L, list.ringing.single().ringsAt)
    // Not heard yet: the system's alarm is behind it.
    assertEquals(1_001 + AlarmList.TRY_AGAIN_MILLIS, list.nextAt(1_001))
    list.fromRust(rust(), 1_002)
    list.heard(1_003)
    list.act(2_000, snoozed = true)

    // The process dies: both the act and the snooze are there.
    list = AlarmList.read(list.write())
    assertEquals(listOf(Act("b", 5, true, 2_000, "n1")), list.acts)
    val back = 2_000 + AlarmList.SNOOZE_MILLIS
    assertEquals(back, list.nextAt(2_000))
    // Sent again meanwhile: the snooze holds.
    list.ringFromServer(eggs.copy(notificationId = "n9"), 2_500)
    assertTrue(list.ringing.isEmpty())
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
    val list = AlarmList(ringing = listOf(heardWork))
    list.act(2_000, snoozed = false)
    list.settled(list.acts)
    list.ringFromServer(work.copy(notificationId = "n2"), 3_000)
    assertNull(list.nextAt(3_000))
    // Told of when it was: a snooze made elsewhere since then stays.
    assertEquals(listOf(Act("a", 1_000, false, 2_000, "n2")), list.acts)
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
      listOf(work.copy(soundedAt = 3, rustHasIt = true, snoozedAt = 4)),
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
