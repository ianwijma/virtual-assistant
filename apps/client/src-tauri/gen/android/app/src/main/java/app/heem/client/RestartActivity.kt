package app.heem.client

import android.app.Activity
import android.content.ComponentName
import android.content.Intent
import android.os.Bundle
import android.os.Process
import android.os.SystemClock
import java.io.File
import kotlin.concurrent.thread

// Restarts the app from a process of its own (`:restart`), so that the new
// MainActivity cannot land in the process that is ending: ends the main
// process, waits until it is gone, starts the app and ends itself.
class RestartActivity : Activity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    val mainPid = intent.getIntExtra(EXTRA_MAIN_PID, 0)
    if (mainPid <= 0 || mainPid == Process.myPid()) {
      finish()
      return
    }
    Process.killProcess(mainPid)
    thread {
      val deadline = SystemClock.elapsedRealtime() + MAX_WAIT_MILLIS
      // After the deadline go on anyway: Rust waits for the data folder too.
      while (File("/proc/$mainPid").exists() && SystemClock.elapsedRealtime() < deadline) {
        Thread.sleep(POLL_MILLIS)
      }
      runOnUiThread {
        val main = ComponentName(this, MainActivity::class.java)
        startActivity(Intent.makeRestartActivityTask(main))
        finish()
        Process.killProcess(Process.myPid())
      }
    }
  }

  companion object {
    const val EXTRA_MAIN_PID = "main_pid"
    private const val MAX_WAIT_MILLIS = 5_000L
    private const val POLL_MILLIS = 20L
  }
}
