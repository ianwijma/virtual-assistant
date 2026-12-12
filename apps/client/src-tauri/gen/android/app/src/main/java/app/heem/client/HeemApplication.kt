package app.heem.client

import android.app.Application
import app.heem.client.voice.VoiceNotifications

// Registers the voice listener and its notification channels at app start.
class HeemApplication : Application() {
  override fun onCreate() {
    super.onCreate()
    VoiceNotifications.install(this)
  }
}
