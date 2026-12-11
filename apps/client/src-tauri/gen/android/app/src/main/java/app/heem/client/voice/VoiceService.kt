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
import uniffi.heem_bridge.VoiceListener
import uniffi.heem_bridge.voiceListen
import uniffi.heem_bridge.voiceMicrophoneFrame
import uniffi.heem_bridge.voicePlaybackReport
import uniffi.heem_bridge.voiceSpeechFramePlayed

// Keeps the microphone open while the screen is off and streams it to the
// server through the Rust relay, plays the speech frames the server sends back,
// and shows the notifications it delivers. The Rust side (UniFFI) does the
// echo removal and the talking to the server; this class only moves audio.
//
// Audio is 16 kHz mono 16-bit little-endian in frames of 20 ms (640 bytes).
class VoiceService : Service() {
  private val mainHandler = Handler(Looper.getMainLooper())
  private val speech = LinkedBlockingQueue<ByteArray>(MAX_QUEUED_FRAMES)
  @Volatile private var running = false
  private var wakeLock: PowerManager.WakeLock? = null
  private var microphoneThread: Thread? = null
  private var playbackThread: Thread? = null

  // Called on the relay's read task: only queue or post, never block.
  private val listener = object : VoiceListener {
    override fun playSpeechFrame(pcm: ByteArray) {
      speech.offer(pcm)
    }

    override fun showNotification(
      notificationId: String,
      title: String,
      body: String,
      arrival: String,
    ) {
      mainHandler.post { notify(notificationId, title, body) }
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
        CHANNEL_NOTIFICATIONS,
        "Notifications",
        NotificationManager.IMPORTANCE_DEFAULT,
      )
    )
  }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    startForeground(
      ONGOING_ID,
      ongoingNotification(),
      ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE,
    )
    if (running) return START_STICKY
    if (ActivityCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO) !=
      PackageManager.PERMISSION_GRANTED
    ) {
      Log.w(TAG, "no microphone permission, not listening")
      stopSelf()
      return START_NOT_STICKY
    }
    running = true
    wakeLock = getSystemService(PowerManager::class.java)
      .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "heem:voice")
      .apply { acquire() }
    voiceListen(listener)
    microphoneThread = Thread({ listen() }, "heem-microphone").also { it.start() }
    playbackThread = Thread({ play() }, "heem-playback").also { it.start() }
    return START_STICKY
  }

  override fun onDestroy() {
    running = false
    microphoneThread?.interrupt()
    playbackThread?.interrupt()
    wakeLock?.let { if (it.isHeld) it.release() }
    super.onDestroy()
  }

  override fun onBind(intent: Intent?): IBinder? = null

  private fun ongoingNotification(): Notification =
    NotificationCompat.Builder(this, CHANNEL_VOICE)
      .setSmallIcon(android.R.drawable.ic_btn_speak_now)
      .setContentTitle("Listening")
      .setOngoing(true)
      .setCategory(NotificationCompat.CATEGORY_SERVICE)
      .build()

  private fun notify(notificationId: String, title: String, body: String) {
    if (ActivityCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) !=
      PackageManager.PERMISSION_GRANTED
    ) {
      return
    }
    val notification = NotificationCompat.Builder(this, CHANNEL_NOTIFICATIONS)
      .setSmallIcon(android.R.drawable.ic_dialog_info)
      .setContentTitle(title)
      .setContentText(body)
      .setStyle(NotificationCompat.BigTextStyle().bigText(body))
      .setAutoCancel(true)
      .build()
    NotificationManagerCompat.from(this).notify(notificationId.hashCode(), notification)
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
      return
    }
    if (record.state != AudioRecord.STATE_INITIALIZED) {
      Log.e(TAG, "microphone not available")
      record.release()
      return
    }
    record.startRecording()
    val frame = ByteArray(FRAME_BYTES)
    try {
      while (running) {
        var filled = 0
        while (filled < FRAME_BYTES && running) {
          val read = record.read(frame, filled, FRAME_BYTES - filled)
          if (read < 0) {
            Log.e(TAG, "microphone read failed: $read")
            return
          }
          filled += read
        }
        if (filled == FRAME_BYTES) voiceMicrophoneFrame(frame.copyOf())
      }
    } finally {
      record.stop()
      record.release()
    }
  }

  // Plays the queued speech frames and tells the server how far it got.
  private fun play() {
    val track = AudioTrack.Builder()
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
    track.play()
    var written = 0L
    var lastReport = 0L
    var playing = false
    try {
      while (running) {
        val frame = speech.poll(REPORT_MILLIS, TimeUnit.MILLISECONDS)
        val now = System.nanoTime() / 1_000_000
        if (frame != null) {
          track.write(frame, 0, frame.size)
          voiceSpeechFramePlayed(frame)
          written += frame.size / 2
          playing = true
        }
        val queueEmpty = speech.isEmpty()
        if (playing && (queueEmpty || now - lastReport >= REPORT_MILLIS)) {
          val played = track.playbackHeadPosition.toLong() and 0xFFFFFFFFL
          val delayMillis = maxOf(0L, written - played) * 1000 / SAMPLE_RATE
          voicePlaybackReport(played.toULong(), delayMillis.toUInt(), queueEmpty)
          lastReport = now
          if (queueEmpty) playing = false
        }
      }
    } catch (_: InterruptedException) {
      // The service is stopping.
    } finally {
      track.stop()
      track.release()
    }
  }

  companion object {
    private const val TAG = "HeemVoice"
    private const val CHANNEL_VOICE = "voice"
    private const val CHANNEL_NOTIFICATIONS = "notifications"
    private const val ONGOING_ID = 1
    private const val SAMPLE_RATE = 16_000
    private const val FRAME_BYTES = 640
    private const val MAX_QUEUED_FRAMES = 1_500
    private const val REPORT_MILLIS = 100L

    fun start(context: Context) {
      context.startForegroundService(Intent(context, VoiceService::class.java))
    }
  }
}
