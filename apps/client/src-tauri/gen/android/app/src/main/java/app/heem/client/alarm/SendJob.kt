package app.heem.client.alarm

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.util.Log
import app.heem.client.voice.VoiceService
import uniffi.heem_client_lib.RelayStart
import uniffi.heem_client_lib.phoneHasUnsent
import uniffi.heem_client_lib.startRelayWithoutScreens

// Brings a ring, a stop or a snooze to the server when no voice service holds a
// connection, such as on a phone whose microphone is not allowed. Android runs
// it once there is a network, also after a restart of the phone, and again and
// again, with a growing pause, for as long as something is unsent.
class SendJob : JobService() {
  @Volatile private var stopped = false

  override fun onStartJob(params: JobParameters): Boolean {
    runs = true
    val dataFolder = applicationContext.dataDir.absolutePath
    Thread({
      val again = try {
        !send(dataFolder)
      } catch (error: RuntimeException) {
        Log.e(TAG, "could not send", error)
        true
      }
      Log.i(TAG, if (again) "something is still unsent" else "everything is sent")
      PhoneAlarms.onMain {
        runs = false
        if (!stopped) jobFinished(params, again)
        VoiceService.endProcessIfIdle(END_PROCESS_AFTER_MILLIS)
      }
    }, "heem-send").start()
    return true
  }

  // Whether nothing is left to send. A phone that is not signed in has nothing.
  private fun send(dataFolder: String): Boolean {
    when (startRelayWithoutScreens(dataFolder)) {
      RelayStart.NOT_SIGNED_IN -> return true
      RelayStart.FAILED -> return false
      RelayStart.RUNS -> {}
    }
    // The timers take an act in within a second, and the relay sends it.
    repeat(SEND_AT_MOST_SECONDS) {
      Thread.sleep(1_000)
      if (stopped) return false
      if (!phoneHasUnsent()) return true
    }
    return false
  }

  // The network went, or Android wants the time back: again later.
  override fun onStopJob(params: JobParameters): Boolean {
    stopped = true
    return true
  }

  companion object {
    private const val TAG = "HeemAlarms"
    private const val JOB_ID = 1
    private const val WAIT_MILLIS = 15_000L
    private const val SEND_AT_MOST_SECONDS = 60
    private const val END_PROCESS_AFTER_MILLIS = 1_000L

    // Whether it runs: the process stays. Main thread only.
    var runs = false
      private set

    // After a while, so a connection that is there has sent it by then. It is
    // asked for while something rings: whatever goes wrong here, the ring goes
    // on.
    fun schedule(context: Context) {
      try {
        val job = JobInfo.Builder(JOB_ID, ComponentName(context, SendJob::class.java))
          .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
          .setMinimumLatency(WAIT_MILLIS)
          .setPersisted(true)
          .build()
        context.getSystemService(JobScheduler::class.java).schedule(job)
      } catch (error: RuntimeException) {
        Log.e(TAG, "what is unsent waits until the app is opened", error)
      }
    }
  }
}
