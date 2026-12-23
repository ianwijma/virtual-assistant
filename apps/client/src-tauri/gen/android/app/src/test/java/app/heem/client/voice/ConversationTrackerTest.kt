package app.heem.client.voice

import org.junit.Assert.assertEquals
import org.junit.Test

class ConversationTrackerTest {
  @Test
  fun aStateAfterStopIsIgnored() {
    val tracker = ConversationTracker()
    tracker.start()
    tracker.stop()
    assertEquals(false, tracker.changed("listening"))
    assertEquals(false, tracker.inConversation())
  }

  @Test
  fun noConversationBeforeStart() {
    val tracker = ConversationTracker()
    assertEquals(false, tracker.changed("listening"))
    assertEquals(false, tracker.inConversation())
  }

  @Test
  fun firstListeningAfterARestartIsAnEdge() {
    val tracker = ConversationTracker()
    tracker.start()
    assertEquals(true, tracker.changed("listening"))
    assertEquals(true, tracker.inConversation())
    // Not an edge again in the same conversation.
    assertEquals(false, tracker.changed("speaking"))
    assertEquals(false, tracker.changed("listening"))
    tracker.stop()
    tracker.start()
    assertEquals(false, tracker.inConversation())
    assertEquals(true, tracker.changed("listening"))
  }

  @Test
  fun idleEndsTheConversation() {
    val tracker = ConversationTracker()
    tracker.start()
    tracker.changed("listening")
    tracker.changed("idle")
    assertEquals(false, tracker.inConversation())
    assertEquals(true, tracker.changed("listening"))
  }
}
