package app.heem.client

import android.app.Application
import app.heem.client.voice.VoiceNotifications
import java.io.File

// Registers the voice listener and its notification channels at app start.
class HeemApplication : Application() {
  override fun onCreate() {
    super.onCreate()
    // RestartActivity's own process starts nothing of the app.
    if (getProcessName() != packageName) return
    // Part of a pending reset or sign out (reset/mod.rs). This runs before
    // Rust's set-up, which does the rest and removes the marker.
    if (File(dataDir, "pending_reset.json").exists()) VoiceNotifications.clearForReset(this)
    VoiceNotifications.install(this)
  }
}
