package app.heem.client.voice

// Whether the microphone's recorder works, over the recorders that follow each
// other. Free of Android, so a test can ask it. Microphone thread only.
class RecorderHealth {
  // How many recorders in a row failed.
  var failures = 0
    private set
  private var emptyReads = 0

  // A new recorder starts.
  fun opened() {
    emptyReads = 0
  }

  // Whether a read that gave `count` bytes means that the recorder failed: an
  // error, or nothing many times in a row. A recorder that Android did not
  // really start, such as during a call, gives nothing without an error.
  fun readFailed(count: Int): Boolean {
    if (count > 0) emptyReads = 0 else emptyReads += 1
    return count < 0 || emptyReads >= EMPTY_READS_MAX
  }

  fun failed() {
    failures += 1
  }

  // This recorder has given sound for `millis`. True when it counts as working
  // again after failures: one that dies after a moment does not.
  fun worksAgainAfter(millis: Long): Boolean {
    if (failures == 0 || millis < WORKS_AFTER_MILLIS) return false
    failures = 0
    return true
  }

  // A short failure is not worth telling: the third comes about three seconds
  // after the first.
  fun worthTelling() = failures >= 3

  // How long to wait before the next recorder: 1 second, doubling to 30.
  fun pauseMillis() = minOf(1_000L shl (failures - 1).coerceIn(0, 10), PAUSE_MAX_MILLIS)

  companion object {
    const val EMPTY_READS_MAX = 50
    const val EMPTY_READ_PAUSE_MILLIS = 10L
    const val WORKS_AFTER_MILLIS = 5_000L
    private const val PAUSE_MAX_MILLIS = 30_000L
  }
}
