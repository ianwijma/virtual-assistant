package app.heem.client.voice

// Whether the assistant is in a conversation, as far as the phone takes part in
// it: only while the voice service runs. State changes come on the relay's
// task, start and stop on the main thread, so all go through one lock. A state
// change that arrives after `stop` is ignored, and every `start` begins from
// idle.
class ConversationTracker {
  private val lock = Any()
  private var running = false
  private var state = IDLE

  fun start() = synchronized(lock) {
    running = true
    state = IDLE
  }

  fun stop() = synchronized(lock) {
    running = false
    state = IDLE
  }

  // The conversation is over (the session ended, or the connection was lost).
  fun reset() = synchronized(lock) { state = IDLE }

  fun inConversation(): Boolean = synchronized(lock) { running && state != IDLE }

  // The server told a new state. True when it is the moment an assistant starts
  // to listen: idle to listening, while the service runs.
  fun changed(newState: String): Boolean = synchronized(lock) {
    if (!running) return false
    val before = state
    state = newState
    before == IDLE && newState == LISTENING
  }

  companion object {
    const val IDLE = "idle"
    const val LISTENING = "listening"
  }
}
