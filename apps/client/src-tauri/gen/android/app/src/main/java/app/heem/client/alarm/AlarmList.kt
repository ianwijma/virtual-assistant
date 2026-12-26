package app.heem.client.alarm

import java.net.URLDecoder
import java.net.URLEncoder

// One occurrence of an alarm or a timer: the timer, and when it was due.
// `ringsAt` is later than `dueAt` after a snooze. A ring the server sent, for an
// alarm of another device, has the notification it came with.
data class Ring(
  val timerId: String,
  val dueAt: Long,
  val ringsAt: Long,
  val label: String,
  val isAlarm: Boolean,
  val notificationId: String = "",
) {
  fun sameOccurrence(other: Ring) = timerId == other.timerId && dueAt == other.dueAt
}

// What the person did with a ring of this phone's own, until Rust took it in.
data class Act(val timerId: String, val dueAt: Long, val snoozed: Boolean, val actedAt: Long) {
  fun isAbout(ring: Ring) = timerId == ring.timerId && dueAt == ring.dueAt
}

// What rings on this phone and what waits to. Rust has the real timers; this is
// the part that must work without it: when the process was not running, and
// after a restart of the phone that nobody has unlocked yet.
class AlarmList(
  ringing: List<Ring> = emptyList(),
  waiting: List<Ring> = emptyList(),
  acts: List<Act> = emptyList(),
) {
  var ringing = ringing
    private set
  var waiting = waiting
    private set
  var acts = acts
    private set

  // Rust told all of the phone's own. An act it has not taken in yet still
  // holds, and so does the snooze it made. Rings the server sent stay.
  fun fromRust(ownRinging: List<Ring>, ownWaiting: List<Ring>) {
    val acted = { ring: Ring -> acts.any { it.isAbout(ring) && it.actedAt >= ring.ringsAt } }
    val snoozedHere = waiting.filter { ring -> acts.any { it.isAbout(ring) && it.snoozed } }
    val fromServer = ringing.filter { it.notificationId != "" }
    ringing = ownRinging.filterNot(acted) +
      fromServer.filter { ring -> ownRinging.none(ring::sameOccurrence) }
    waiting = snoozedHere +
      ownWaiting.filter { ring -> !acted(ring) && snoozedHere.none(ring::sameOccurrence) }
  }

  fun settled(done: List<Act>) {
    acts = acts - done.toSet()
  }

  // What waited until now rings.
  fun ringDue(now: Long) {
    val due = waiting.filter { it.ringsAt <= now }
    if (due.isEmpty()) return
    waiting = waiting - due.toSet()
    ringing = ringing + due
      .filter { ring -> ringing.none(ring::sameOccurrence) }
      .map { it.copy(ringsAt = now) }
  }

  // The server sent a ring. False when this phone knows that occurrence itself.
  fun ringFromServer(ring: Ring): Boolean {
    if ((ringing + waiting).any(ring::sameOccurrence) || acts.any { it.isAbout(ring) }) return false
    ringing = ringing + ring
    return true
  }

  // Settled or snoozed on another device.
  fun serverRingGone(notificationId: String): Boolean {
    val before = ringing.size
    ringing = ringing.filter { notificationId == "" || it.notificationId != notificationId }
    return ringing.size != before
  }

  // The person stopped or snoozed everything that rings: it makes one sound
  // and has one screen. Returns what it was.
  fun act(now: Long, snoozed: Boolean): List<Ring> {
    val over = ringing
    ringing = emptyList()
    val own = over.filter { it.notificationId == "" }
    acts = acts + own.map { Act(it.timerId, it.dueAt, snoozed, now) }
    if (snoozed) waiting = waiting + own.map { it.copy(ringsAt = now + SNOOZE_MILLIS) }
    return over
  }

  // When the next one rings, or null.
  fun nextAt(): Long? = waiting.minOfOrNull { it.ringsAt }

  // Whether anything still makes a sound: for a while only, when nobody stops
  // it. The rest stays, without a sound.
  fun sounds(now: Long) = ringing.any { now - it.ringsAt < SOUND_AT_MOST_MILLIS }

  // One line for each, its fields URL-encoded.
  fun write(): String = (
    ringing.map { line("ringing", it) } +
      waiting.map { line("waiting", it) } +
      acts.map { line("act", it.timerId, it.dueAt, it.snoozed, it.actedAt) }
    ).joinToString("\n")

  private fun line(name: String, ring: Ring) = line(
    name, ring.timerId, ring.dueAt, ring.ringsAt, ring.label, ring.isAlarm, ring.notificationId,
  )

  private fun line(vararg fields: Any) =
    fields.joinToString(" ") { URLEncoder.encode(it.toString(), "UTF-8") }

  companion object {
    // As in the core (`SNOOZE_MS`) and on the desktop (`SOUND_AT_MOST`).
    const val SNOOZE_MILLIS = 10 * 60_000L
    const val SOUND_AT_MOST_MILLIS = 5 * 60_000L

    // A line that cannot be read is left out.
    fun read(text: String): AlarmList {
      val lines = text.split('\n')
        .filter { it.isNotEmpty() }
        .map { line -> line.split(' ').map { URLDecoder.decode(it, "UTF-8") } }
      fun rings(name: String) = lines
        .filter { it[0] == name && it.size == 7 }
        .map { Ring(it[1], it[2].toLong(), it[3].toLong(), it[4], it[5].toBoolean(), it[6]) }
      return AlarmList(
        rings("ringing"),
        rings("waiting"),
        lines.filter { it[0] == "act" && it.size == 5 }
          .map { Act(it[1], it[2].toLong(), it[3].toBoolean(), it[4].toLong()) },
      )
    }
  }
}
