package app.heem.client.alarm

import java.net.URLDecoder
import java.net.URLEncoder

// One occurrence of an alarm or a timer: the timer, and when it was due.
// `ringsAt` is later than `dueAt` after a snooze. A ring the server sent, for an
// alarm of another device, has the notification it came with. `soundedAt` is
// since when it is really heard, 0 while it is not.
data class Ring(
  val timerId: String,
  val dueAt: Long,
  val ringsAt: Long,
  val label: String,
  val isAlarm: Boolean,
  val notificationId: String = "",
  val soundedAt: Long = 0,
) {
  val isOwn get() = notificationId == ""

  fun sameOccurrence(other: Ring) = timerId == other.timerId && dueAt == other.dueAt
}

// What the person did with a ring. One of this phone's own is kept until Rust
// took it in, one of the server until the server settled or snoozed it.
data class Act(
  val timerId: String,
  val dueAt: Long,
  val snoozed: Boolean,
  val actedAt: Long,
  val notificationId: String = "",
) {
  val isOwn get() = notificationId == ""

  fun isAbout(ring: Ring) = timerId == ring.timerId && dueAt == ring.dueAt
}

// An occurrence that was stopped here: it does not ring again when the server
// sends it later.
data class Stopped(val timerId: String, val dueAt: Long, val stoppedAt: Long)

// What rings on this phone and what waits to. Rust has the real timers; this is
// the part that must work without it: when the process was not running, and
// after a restart of the phone that nobody has unlocked yet.
//
// Nothing leaves this list because it should have rung. It goes when it was
// heard and somebody stopped it, or when Rust or the server says that it is over.
class AlarmList(
  ringing: List<Ring> = emptyList(),
  waiting: List<Ring> = emptyList(),
  acts: List<Act> = emptyList(),
  stopped: List<Stopped> = emptyList(),
  through: Boolean = false,
) {
  var ringing = ringing
    private set
  var waiting = waiting
    private set
  var acts = acts
    private set
  var stopped = stopped
    private set

  // Whether they also ring while Do Not Disturb blocks alarms.
  var through = through
    private set

  // Rust told all of the phone's own. An act it has not taken in yet still
  // holds, and so does the snooze it made. What came from the server stays.
  fun fromRust(ownRinging: List<Ring>, ownWaiting: List<Ring>, through: Boolean) {
    this.through = through
    val ownActs = acts.filter { it.isOwn }
    val acted = { ring: Ring -> ownActs.any { it.isAbout(ring) && it.actedAt >= ring.ringsAt } }
    // Rust counts a ring only once it is heard, so one that rings here may
    // still wait there. Snoozed in the app, it waits for a later moment.
    ringing = ringing.filter { ring ->
      !ring.isOwn || ownRinging.any(ring::sameOccurrence) ||
        ownWaiting.any { it.sameOccurrence(ring) && it.ringsAt <= ring.ringsAt }
    }
    val kept = waiting.filter { ring ->
      !ring.isOwn || ownActs.any { it.isAbout(ring) && it.snoozed }
    }
    // One that Rust has as ringing and that is not heard here rings again.
    waiting = kept + (ownRinging + ownWaiting).filter { ring ->
      !acted(ring) && kept.none(ring::sameOccurrence) && ringing.none(ring::sameOccurrence)
    }
  }

  fun settled(done: List<Act>) {
    acts = acts - done.toSet()
  }

  // What waited until now rings. It is not heard yet.
  fun ringDue(now: Long) {
    val due = waiting.filter { it.ringsAt <= now }
    waiting = waiting - due.toSet()
    ringing = ringing + due
      .filter { ring -> ringing.none(ring::sameOccurrence) }
      .map { it.copy(ringsAt = now, soundedAt = 0) }
  }

  // The sound plays: everything that rings is heard.
  fun heard(now: Long) {
    ringing = ringing.map { if (it.soundedAt == 0L) it.copy(soundedAt = now) else it }
  }

  // The server sent a ring. This phone may know that occurrence: then it rings,
  // waits or was stopped here already, and the server is told of the stop.
  fun ringFromServer(ring: Ring, now: Long) {
    if (acts.any { it.notificationId == ring.notificationId }) return
    if ((ringing + waiting).any(ring::sameOccurrence)) return
    if (acts.any { it.isOwn && it.isAbout(ring) }) return
    val over = stopped.any { it.timerId == ring.timerId && it.dueAt == ring.dueAt }
    if (over) {
      acts = acts + Act(ring.timerId, ring.dueAt, false, now, ring.notificationId)
    } else {
      waiting = waiting + ring.copy(ringsAt = now, soundedAt = 0)
    }
  }

  // Settled, or snoozed, here or on another device. A snooze made here is
  // armed here too, and stays; the server sends the others again.
  fun serverRingGone(notificationId: String, snoozed: Boolean) {
    if (notificationId == "") return
    ringing = ringing.filter { it.notificationId != notificationId }
    acts = acts.filter { it.notificationId != notificationId }
    if (!snoozed) waiting = waiting.filter { it.notificationId != notificationId }
  }

  // The person stopped or snoozed everything that rings: it makes one sound
  // and has one screen.
  fun act(now: Long, snoozed: Boolean) {
    val over = ringing
    ringing = emptyList()
    val made = over.map { Act(it.timerId, it.dueAt, snoozed, now, it.notificationId) }
    // A new act on a ring of the server takes the place of the one before.
    acts = acts.filter { old ->
      old.isOwn || made.none { it.notificationId == old.notificationId }
    } + made
    if (snoozed) {
      waiting = waiting + over.map { it.copy(ringsAt = now + SNOOZE_MILLIS, soundedAt = 0) }
    } else {
      stopped = stopped.filter { now - it.stoppedAt < STOPPED_KEPT_MILLIS } +
        over.map { Stopped(it.timerId, it.dueAt, now) }
    }
  }

  // When the system must wake the app next, or null. One that rings and is not
  // heard yet is tried again soon.
  fun nextAt(now: Long): Long? {
    val again = if (ringing.any { it.soundedAt == 0L }) now + TRY_AGAIN_MILLIS else null
    return listOfNotNull(again, waiting.minOfOrNull { it.ringsAt }).minOrNull()
  }

  // Whether anything still makes a sound, or has to: for a while only, when
  // nobody stops it. The rest stays, without a sound.
  fun sounds(now: Long) =
    ringing.any { it.soundedAt == 0L || now - it.soundedAt < SOUND_AT_MOST_MILLIS }

  // One line for each, its fields URL-encoded.
  fun write(): String = (
    ringing.map { line("ringing", it) } +
      waiting.map { line("waiting", it) } +
      acts.map {
        line("act", it.timerId, it.dueAt, it.snoozed, it.actedAt, it.notificationId)
      } +
      stopped.map { line("stopped", it.timerId, it.dueAt, it.stoppedAt) } +
      line("through", through)
    ).joinToString("\n")

  private fun line(name: String, ring: Ring) = line(
    name, ring.timerId, ring.dueAt, ring.ringsAt, ring.label, ring.isAlarm,
    ring.notificationId, ring.soundedAt,
  )

  private fun line(vararg fields: Any) =
    fields.joinToString(" ") { URLEncoder.encode(it.toString(), "UTF-8") }

  companion object {
    // As in the core (`SNOOZE_MS`) and on the desktop (`SOUND_AT_MOST`).
    const val SNOOZE_MILLIS = 10 * 60_000L
    const val SOUND_AT_MOST_MILLIS = 5 * 60_000L
    const val TRY_AGAIN_MILLIS = 10_000L

    // The server keeps a finished timer for a week.
    private const val STOPPED_KEPT_MILLIS = 8 * 86_400_000L

    // A line that cannot be read is left out.
    fun read(text: String): AlarmList {
      val lines = text.split('\n')
        .filter { it.isNotEmpty() }
        .map { line -> line.split(' ').map { URLDecoder.decode(it, "UTF-8") } }
      fun named(name: String, size: Int) = lines.filter { it[0] == name && it.size == size }
      fun rings(name: String) = named(name, 8).map {
        Ring(
          it[1], it[2].toLong(), it[3].toLong(), it[4], it[5].toBoolean(), it[6], it[7].toLong(),
        )
      }
      return AlarmList(
        rings("ringing"),
        rings("waiting"),
        named("act", 6).map {
          Act(it[1], it[2].toLong(), it[3].toBoolean(), it[4].toLong(), it[5])
        },
        named("stopped", 4).map { Stopped(it[1], it[2].toLong(), it[3].toLong()) },
        named("through", 2).any { it[1].toBoolean() },
      )
    }
  }
}
