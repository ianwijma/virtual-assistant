package app.heem.client.voice

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.AudioTrack
import android.media.MediaRecorder
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.util.Log
import androidx.core.app.ActivityCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import uniffi.heem_bridge.VoiceListener
import uniffi.heem_bridge.voiceListen
import uniffi.heem_bridge.voiceMicrophoneFrame
import uniffi.heem_bridge.voicePlaybackReport
import uniffi.heem_bridge.voiceSpeechReset
import uniffi.heem_bridge.voiceSpeechWritten
import uniffi.heem_bridge.voiceUnlisten

// Keeps the microphone open while the screen is off and streams it to the
// server through the Rust relay, plays the speech frames the server sends back,
// and shows the notifications it delivers. The Rust side (UniFFI) does the
// echo removal and the talking to the server; this class only moves audio.
//
// Audio is 16 kHz mono 16-bit little-endian in frames of 20 ms (640 bytes).
class VoiceService : Service() {
  // What the relay hands over, in the order it arrived: speech and state changes.
  private sealed interface Event {
    class Pcm(val bytes: ByteArray) : Event
    class State(val name: String) : Event
  }

  private val mainHandler = Handler(Looper.getMainLooper())
  private val events = LinkedBlockingQueue<Event>()
  // Raised on every state other than `speaking`: a write in progress gives up.
  private val stopGeneration = AtomicInteger()
  @Volatile private var running = false
  @Volatile private var destroyed = false
  @Volatile private var track: AudioTrack? = null
  // The track's raw head position at its last flush; the head the Rust side
  // gets counts from there.
  @Volatile private var headBase = 0L
  private var wakeLock: PowerManager.WakeLock? = null
  private var microphoneThread: Thread? = null
  private var playbackThread: Thread? = null

  // Called on the relay's read task: only queue or post, never block.
  private val listener = object : VoiceListener {
    override fun playSpeechFrame(pcm: ByteArray) {
      if (destroyed) return
      events.offer(Event.Pcm(pcm))
    }

    override fun speechStateChanged(state: String) {
      if (destroyed) return
      if (state != STATE_SPEAKING) {
        // Speech that is queued is dropped; the order is load-bearing (see play).
        events.removeIf { it is Event.Pcm }
        stopGeneration.incrementAndGet()
      }
      events.offer(Event.State(state))
    }

    override fun showNotification(
      notificationId: String,
      title: String,
      body: String,
      arrival: String,
    ) {
      if (destroyed) return
      mainHandler.post { if (!destroyed) notify(notificationId, title, body, arrival) }
    }
  }

  override fun onCreate() {
    super.onCreate()
    // Tauri has loaded the library already; UniFFI (JNA) needs it by name.
    System.loadLibrary("heem_client_lib")
    val manager = getSystemService(NotificationManager::class.java)
    manager.createNotificationChannel(
      NotificationChannel(CHANNEL_VOICE, "Voice", NotificationManager.IMPORTANCE_LOW)
    )
    manager.createNotificationChannel(
      NotificationChannel(
        CHANNEL_NOTIFICATIONS_SILENT,
        "Notifications (silent)",
        NotificationManager.IMPORTANCE_LOW,
      )
    )
    manager.createNotificationChannel(
      NotificationChannel(
        CHANNEL_NOTIFICATIONS,
        "Notifications",
        NotificationManager.IMPORTANCE_DEFAULT,
      )
    )
  }

  // Not sticky: the relay only exists while the app's own process runs, and
  // that process starts this service. A restarted bare process would have
  // nothing to relay to.
  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    if (running) return START_NOT_STICKY
    // A microphone service may only start with the permission, so check first.
    if (ActivityCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO) !=
      PackageManager.PERMISSION_GRANTED
    ) {
      Log.w(TAG, "no microphone permission, not listening")
      stopSelf()
      return START_NOT_STICKY
    }
    try {
      startForeground(
        ONGOING_ID,
        ongoingNotification(),
        ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE,
      )
    } catch (error: RuntimeException) {
      Log.e(TAG, "could not start in the foreground", error)
      stopSelf()
      return START_NOT_STICKY
    }
    running = true
    try {
      wakeLock = getSystemService(PowerManager::class.java)
        .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "heem:voice")
        .apply { acquire() }
      voiceListen(listener)
      microphoneThread = Thread({ guarded { listen() } }, "heem-microphone").also { it.start() }
      playbackThread = Thread({ guarded { play() } }, "heem-playback").also { it.start() }
    } catch (error: Exception) {
      Log.e(TAG, "could not start listening", error)
      workerFailed()
    }
    return START_NOT_STICKY
  }

  override fun onDestroy() {
    destroyed = true
    running = false
    voiceUnlisten()
    microphoneThread?.interrupt()
    playbackThread?.interrupt()
    releaseWakeLock()
    super.onDestroy()
  }

  override fun onBind(intent: Intent?): IBinder? = null

  private fun releaseWakeLock() {
    wakeLock?.let { if (it.isHeld) it.release() }
    wakeLock = null
  }

  // A worker that fails ends the service, so it does not sit there deaf.
  private fun guarded(body: () -> Unit) {
    try {
      body()
    } catch (_: InterruptedException) {
      // The service is stopping.
    } catch (error: Throwable) {
      Log.e(TAG, "voice worker failed", error)
      workerFailed()
    }
  }

  private fun workerFailed() {
    if (!running) return
    running = false
    releaseWakeLock()
    mainHandler.post { stopSelf() }
  }

  private fun ongoingNotification(): Notification =
    NotificationCompat.Builder(this, CHANNEL_VOICE)
      .setSmallIcon(android.R.drawable.ic_btn_speak_now)
      .setContentTitle("Listening")
      .setOngoing(true)
      .setCategory(NotificationCompat.CATEGORY_SERVICE)
      .build()

  // Silent notifications arrive quietly; one with a sound or spoken aloud arrives
  // audibly. Who speaks a spoken one is open question 85: the phone only shows it.
  private fun notify(notificationId: String, title: String, body: String, arrival: String) {
    if (ActivityCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) !=
      PackageManager.PERMISSION_GRANTED
    ) {
      return
    }
    val channel = if (arrival == ARRIVAL_SILENT) CHANNEL_NOTIFICATIONS_SILENT else CHANNEL_NOTIFICATIONS
    val notification = NotificationCompat.Builder(this, channel)
      .setSmallIcon(android.R.drawable.ic_dialog_info)
      .setContentTitle(title)
      .setContentText(body)
      .setStyle(NotificationCompat.BigTextStyle().bigText(body))
      .setAutoCancel(true)
      .build()
    NotificationManagerCompat.from(this).notify(notificationId.hashCode(), notification)
  }

  // The playback head, in samples since the track was last flushed.
  private fun relativeHead(): Long {
    val current = track ?: return 0L
    val raw = current.playbackHeadPosition.toLong() and HEAD_MASK
    return (raw - headBase) and HEAD_MASK
  }

  // Reads the microphone in exact 640-byte frames.
  private fun listen() {
    val minimum = AudioRecord.getMinBufferSize(
      SAMPLE_RATE,
      AudioFormat.CHANNEL_IN_MONO,
      AudioFormat.ENCODING_PCM_16BIT,
    )
    val record = try {
      AudioRecord(
        MediaRecorder.AudioSource.VOICE_RECOGNITION,
        SAMPLE_RATE,
        AudioFormat.CHANNEL_IN_MONO,
        AudioFormat.ENCODING_PCM_16BIT,
        maxOf(minimum, FRAME_BYTES * 8),
      )
    } catch (error: SecurityException) {
      Log.e(TAG, "microphone not allowed", error)
      workerFailed()
      return
    }
    try {
      if (record.state != AudioRecord.STATE_INITIALIZED) {
        Log.e(TAG, "microphone not available")
        workerFailed()
        return
      }
      record.startRecording()
      val frame = ByteArray(FRAME_BYTES)
      while (running) {
        var filled = 0
        while (filled < FRAME_BYTES && running) {
          val read = record.read(frame, filled, FRAME_BYTES - filled)
          if (read < 0) {
            Log.e(TAG, "microphone read failed: $read")
            workerFailed()
            return
          }
          filled += read
        }
        if (filled == FRAME_BYTES) voiceMicrophoneFrame(frame.copyOf(), relativeHead().toULong())
      }
    } finally {
      if (record.recordingState == AudioRecord.RECORDSTATE_RECORDING) record.stop()
      record.release()
    }
  }

  // Plays the speech the relay queued and tells the server how far it got.
  private fun play() {
    val built = AudioTrack.Builder()
      .setAudioAttributes(
        AudioAttributes.Builder()
          .setUsage(AudioAttributes.USAGE_ASSISTANT)
          .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
          .build()
      )
      .setAudioFormat(
        AudioFormat.Builder()
          .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
          .setSampleRate(SAMPLE_RATE)
          .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
          .build()
      )
      .setBufferSizeInBytes(FRAME_BYTES * 16)
      .setTransferMode(AudioTrack.MODE_STREAM)
      .build()
    track = built
    val player = Playback(built)
    try {
      while (running) {
        // Read the generation before taking an event: a state change that
        // removes the queued speech raises it, so a frame taken just before
        // the removal is dropped on write.
        val generation = stopGeneration.get()
        val event = events.poll(POLL_MILLIS, TimeUnit.MILLISECONDS)
        when (event) {
          is Event.Pcm -> player.speech(event.bytes, generation)
          is Event.State -> player.state(event.name)
          null -> {}
        }
        player.tick()
      }
    } finally {
      track = null
      built.stop()
      built.release()
    }
  }

  // What is playing now, counted from the start of the current answer.
  private inner class Playback(private val audio: AudioTrack) {
    private var speaking = false
    private var previousState = STATE_IDLE
    // Samples of the answer played before the current run of the track.
    private var answerBase = 0L
    private var answerLive = false
    // Samples the track accepted since its last flush.
    private var written = 0L
    private var drainedReported = false
    private var writing = false
    // Set when a write failed; speech is dropped until the next state change.
    private var broken = false
    private var lastReport = 0L

    private fun position() = answerBase + minOf(relativeHead(), written)

    fun state(name: String) {
      broken = false
      if (name == STATE_SPEAKING) {
        startSpeaking()
      } else {
        previousState = name
        stop()
      }
    }

    // `speaking` after `listening` goes on with the same answer; after any
    // other state it is a new one.
    private fun startSpeaking() {
      if (speaking) return
      if (!(previousState == STATE_LISTENING && answerLive)) {
        answerBase = 0
        answerLive = false
      }
      speaking = true
      audio.play()
    }

    // Any state other than `speaking`: drop what is held, cut the track and
    // tell the server where the answer really stopped, once.
    private fun stop() {
      if (!speaking && written == 0L) return
      val finalPosition = position()
      audio.pause()
      audio.flush()
      headBase = audio.playbackHeadPosition.toLong() and HEAD_MASK
      if (answerLive && !drainedReported) reportPlayed(finalPosition, 0, true)
      answerBase = finalPosition
      written = 0
      speaking = false
      drainedReported = false
      voiceSpeechReset()
    }

    fun speech(pcm: ByteArray, generation: Int) {
      if (broken) return
      if (!speaking) startSpeaking()
      var offset = 0
      writing = true
      try {
        while (offset < pcm.size) {
          if (!running || generation != stopGeneration.get()) return
          val accepted = audio.write(pcm, offset, pcm.size - offset, AudioTrack.WRITE_NON_BLOCKING)
          if (accepted < 0) {
            Log.e(TAG, "speech write failed: $accepted")
            broken = true
            stop()
            return
          }
          if (accepted > 0) {
            voiceSpeechWritten(pcm.copyOfRange(offset, offset + accepted))
            written += accepted / 2
            offset += accepted
            answerLive = true
            drainedReported = false
          } else {
            Thread.sleep(WRITE_RETRY_MILLIS)
          }
          tick()
        }
      } finally {
        writing = false
      }
    }

    // Reports about every 100 ms while playing, and once when the track has
    // played everything it was given.
    fun tick() {
      if (written == 0L || drainedReported || broken) return
      val head = relativeHead()
      val now = System.nanoTime() / 1_000_000
      if (head >= written && !writing && events.isEmpty()) {
        reportPlayed(answerBase + written, 0, true)
        drainedReported = true
      } else if (now - lastReport >= REPORT_MILLIS) {
        val played = minOf(head, written)
        val delayMillis = (written - played) * 1000 / SAMPLE_RATE
        reportPlayed(answerBase + played, delayMillis, false)
        lastReport = now
      }
    }

    private fun reportPlayed(samples: Long, delayMillis: Long, stopped: Boolean) {
      voicePlaybackReport(samples.toULong(), delayMillis.toUInt(), stopped)
    }
  }

  companion object {
    private const val TAG = "HeemVoice"
    private const val CHANNEL_VOICE = "voice"
    private const val CHANNEL_NOTIFICATIONS = "notifications"
    private const val CHANNEL_NOTIFICATIONS_SILENT = "notifications_silent"
    private const val ARRIVAL_SILENT = "silent"
    private const val STATE_IDLE = "idle"
    private const val STATE_LISTENING = "listening"
    private const val STATE_SPEAKING = "speaking"
    private const val ONGOING_ID = 1
    private const val SAMPLE_RATE = 16_000
    private const val FRAME_BYTES = 640
    private const val REPORT_MILLIS = 100L
    private const val POLL_MILLIS = 20L
    private const val WRITE_RETRY_MILLIS = 5L
    private const val HEAD_MASK = 0xFFFFFFFFL

    fun start(context: Context) {
      context.startForegroundService(Intent(context, VoiceService::class.java))
    }
  }
}
