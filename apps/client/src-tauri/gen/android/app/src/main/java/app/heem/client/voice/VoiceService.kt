package app.heem.client.voice

import android.Manifest
import android.app.KeyguardManager
import android.app.Notification
import android.app.NotificationManager
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioRecord
import android.media.AudioRecordingConfiguration
import android.media.AudioTrack
import android.media.MediaRecorder
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.os.Process
import android.os.SystemClock
import android.util.Log
import androidx.core.app.ActivityCompat
import androidx.core.app.NotificationCompat
import app.heem.client.MainActivity
import app.heem.client.alarm.AlarmService
import app.heem.client.alarm.PhoneAlarms
import app.heem.client.alarm.SendJob
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.Semaphore
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import uniffi.heem_bridge.voiceEnrolmentFailed
import uniffi.heem_bridge.voiceMicrophoneFrame
import uniffi.heem_bridge.voicePlaybackReport
import uniffi.heem_bridge.voiceSpeechReset
import uniffi.heem_bridge.voiceSpeechWritten
import uniffi.heem_client_lib.PhoneListeningRule
import uniffi.heem_client_lib.RelayStart
import uniffi.heem_client_lib.phoneListeningRule
import uniffi.heem_client_lib.startRelayWithoutScreens
import uniffi.heem_client_lib.voiceServiceRuns

// Keeps the microphone open while the screen is off and streams it to the
// server through the Rust relay, and plays the speech frames the server sends
// back. The Rust side (UniFFI) does the echo removal and the talking to the
// server; this class only moves audio. VoiceNotifications owns the one relay
// listener and hands speech and state to this service while it runs.
//
// Audio is 16 kHz mono 16-bit little-endian in frames of 20 ms (640 bytes).
class VoiceService : Service() {
  // What the relay hands over, in the order it arrived.
  private sealed interface Event {
    class Pcm(val bytes: ByteArray) : Event
    class State(val name: String) : Event
    object SessionEnd : Event
  }

  // How far a write got, and whether the track was found dead.
  private class Fed(val offset: Int, val dead: Boolean)

  // The track the microphone thread reads the head of: the generation says
  // which run of the track the head counts, so Rust never mixes two runs.
  private class TrackState(val track: AudioTrack, val generation: Long, val headBase: Long)

  private val mainHandler = Handler(Looper.getMainLooper())
  private val events = LinkedBlockingQueue<Event>()
  // Raised on every state other than `speaking`: a write in progress gives up.
  private val stopGeneration = AtomicInteger()
  @Volatile private var running = false
  @Volatile private var destroyed = false
  // Stopped on purpose for the end of an enrolment run: this instance's end or
  // failure is not the failure of any run, and is not reported. Written and
  // read on the main thread only.
  private var retired = false
  // The enrolment run (capture generation) this service serves, 0 for none.
  // Written on the main thread only.
  @Volatile private var servedRun = 0uL
  @Volatile private var trackState: TrackState? = null
  // The capture generation the current `AudioRecord` was made for. Written
  // on the microphone thread (and before it starts); read on the main thread
  // when the service ends. Every frame of that recorder carries it.
  @Volatile private var captureStamp = 0uL
  // Only touched on the main thread.
  private var wakeLock: PowerManager.WakeLock? = null
  private var microphoneThread: Thread? = null
  private var playbackThread: Thread? = null
  private var showingNoConnection = false
  private var microphone = Microphone.WORKS
  // In the foreground as a microphone service, open or not.
  private var holdsMicrophone = false
  private var stopping = false

  // Main thread only: the recorder fails for a while; Android gives it silence,
  // as it does during a call.
  private var recorderFails = false
  private var silenced = false

  // Microphone thread only.
  private var health = RecorderHealth()
  // Ends the pause before the recorder is tried again.
  private val tryRecorderNow = Semaphore(0)

  // FAILS: the recorder hears nothing for now. REFUSED: Android or the
  // person does not allow it; the service holds only the connection. OFF: the
  // person's switches say that it does not listen now (decision 2351).
  private enum class Microphone { WORKS, FAILS, REFUSED, OFF }

  // One time that the microphone is open. Its thread ends when it is over, and
  // the next one waits for that, so there are never two recorders.
  private class Capture {
    @Volatile var over = false
    var thread: Thread? = null
  }

  // Main thread only.
  private var capture: Capture? = null

  // The screen went off or on, or the phone was unlocked.
  private val lockWatch = object : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) = followSurroundings()
  }

  // The three below are called on the relay's read task: only queue, never block.
  fun speechFrame(pcm: ByteArray) {
    if (destroyed || !running) return
    events.offer(Event.Pcm(pcm))
  }

  fun speechState(state: String) {
    if (destroyed || !running) return
    if (state != STATE_SPEAKING) dropQueuedSpeech()
    events.offer(Event.State(state))
  }

  // The session is over: flush what is queued and playing, report nothing.
  fun sessionEnded() {
    if (destroyed || !running) return
    dropQueuedSpeech()
    events.offer(Event.SessionEnd)
  }

  // Speech that is queued is dropped; the order is load-bearing (see play).
  private fun dropQueuedSpeech() {
    events.removeIf { it is Event.Pcm }
    stopGeneration.incrementAndGet()
  }

  override fun onCreate() {
    super.onCreate()
    active = this
    // Its start was followed by a stop before it was created.
    if (retireOnCreate) {
      retireOnCreate = false
      retired = true
    }
    val moments = IntentFilter(Intent.ACTION_SCREEN_OFF).apply {
      addAction(Intent.ACTION_SCREEN_ON)
      addAction(Intent.ACTION_USER_PRESENT)
    }
    registerReceiver(lockWatch, moments, RECEIVER_NOT_EXPORTED)
  }

  // Any thread. Whether the phone may listen where it is now. A screen that is
  // off counts as locked: Android locks it only a moment later. Asked for each
  // frame too, right before it goes out: the news of a lock comes later.
  private fun mayListen(): Boolean {
    if (servedRun != 0uL) return true
    val rule = rule ?: return false
    val locked = !powerManager.isInteractive || keyguardManager.isKeyguardLocked
    return when {
      locked -> rule.locked
      MainActivity.seenScreens > 0 -> rule.appOpen
      else -> rule.appClosed
    }
  }

  private val powerManager by lazy { getSystemService(PowerManager::class.java) }
  private val keyguardManager by lazy { getSystemService(KeyguardManager::class.java) }

  // When the person lets the phone listen, as of the last change.
  @Volatile private var rule: PhoneListeningRule? = null

  // Main thread. Opens or closes the microphone by the person's switches, and
  // by a call. A run of the enrolment recorder has it in any case. The right to
  // the microphone is given up only when it is not needed in the background:
  // Android gives it back only while the app is on the screen.
  private fun followSurroundings() {
    if (destroyed || !running) return
    val now = phoneListeningRule()
    rule = now
    if (mayListen()) {
      if (microphone == Microphone.OFF) {
        if (holdsMicrophone) microphone = Microphone.WORKS else askMicrophoneAgain()
      }
      if (microphone != Microphone.REFUSED && playbackThread != null) startMicrophone()
    } else {
      stopMicrophone()
      microphone = Microphone.OFF
      if (holdsMicrophone && !now.inBackground && MainActivity.seenScreens == 0) {
        enterWithoutMicrophone(Microphone.OFF)
      }
    }
    updateOngoing()
  }

  // Main thread. This service could not start: tell the run it serves, once.
  // A retired service serves none.
  private fun reportFailure(reason: String) {
    val run = servedRun
    if (retired || run == 0uL) return
    servedRun = 0uL
    voiceEnrolmentFailed(run, reason)
  }

  // Microphone thread. The recorder made for capture generation
  // `captureStamp` failed: that run, and no other, is told. The check that
  // this service still serves runs is made on the main thread, where it is
  // retired; Rust ignores a generation that is no longer the current run.
  private fun reportRecorderFailure(reason: String) {
    val generation = captureStamp
    // Tried again after a failure: no recorder was made since, so a run that
    // started meanwhile has none either.
    val triedAgain = health.failures > 0
    mainHandler.post {
      if (retired) return@post
      if (triedAgain) reportFailure(reason)
      if (generation == servedRun) servedRun = 0uL
      voiceEnrolmentFailed(generation, reason)
    }
  }

  // Main thread. The service ended while serving a run. When its recorder
  // was made for that run, the run lost its microphone and is told. When the
  // run started after its last recorder was made, the run never relied on
  // that recorder: a new service captures for it.
  private fun endedWhileServing() {
    val run = servedRun
    if (retired || run == 0uL) return
    servedRun = 0uL
    if (captureStamp == run) {
      voiceEnrolmentFailed(run, "microphone_not_found")
    } else {
      VoiceNotifications.captureAgain(application, run)
    }
  }

  // Sticky while it listens: when the process dies, Android makes this service
  // again in a new one, without an intent and without the screens. The relay
  // is then started here, and screens that open later use that same one. A
  // service for an enrolment run only has nothing to come back for.
  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    // Made again by Android, or started when the phone was unlocked first.
    val withoutScreens = intent == null || intent.getBooleanExtra(WITHOUT_SCREENS, false)
    if (withoutScreens) forListening = true
    if (intent != null) {
      // The start asked for has arrived, also at a service that already runs.
      startPending = false
      if (pendingRun != 0uL) {
        servedRun = pendingRun
        pendingRun = 0uL
      }
    }
    if (running) {
      // The app was opened: a microphone that was refused is asked for again.
      if (microphone == Microphone.OFF) followSurroundings() else askMicrophoneAgain()
      return stickiness()
    }
    if (retired) {
      stopSelf()
      return START_NOT_STICKY
    }
    if (!enterWithMicrophone()) {
      reportFailure(if (microphoneAllowed()) "microphone_not_found" else "microphone_not_allowed")
      // The connection needs no microphone: notifications and reminders go on.
      if (!forListening || !enterWithoutMicrophone(Microphone.REFUSED)) {
        workerFailed()
        return START_NOT_STICKY
      }
    }
    VoiceNotifications.clearStopped(this)
    // A service started for a run makes its first recorder for that run.
    captureStamp = servedRun
    VoiceNotifications.serviceStarted()
    running = true
    voiceServiceRuns(true)
    // Start-up counts as no connection: the clock starts now.
    applyConnection()
    // Without the screens the microphone opens only once there is a relay, and
    // with it the store that has the person's switches.
    if (withoutScreens) startRelay() else startWorkers()
    return stickiness()
  }

  private fun microphoneAllowed() =
    ActivityCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO) ==
      PackageManager.PERMISSION_GRANTED

  // Main thread, the four below. To the foreground as a microphone service,
  // which Android allows only with the permission, and may refuse to a service
  // that starts without the screens.
  private fun enterWithMicrophone(): Boolean {
    if (!microphoneAllowed()) {
      Log.w(TAG, "no microphone permission")
      return false
    }
    val before = microphone
    microphone = Microphone.WORKS
    recorderFails = false
    silenced = false
    if (enterForeground(ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)) {
      holdsMicrophone = true
      return true
    }
    microphone = before
    return false
  }

  private fun enterWithoutMicrophone(because: Microphone): Boolean {
    microphone = because
    holdsMicrophone = false
    // Android 13 does not know the type, and needs none.
    val type = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
      ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE
    } else {
      0
    }
    return enterForeground(type)
  }

  private fun enterForeground(type: Int): Boolean =
    try {
      startForeground(ONGOING_ID, ongoingNotification(), type)
      Log.i(TAG, "in the foreground, microphone: $microphone")
      true
    } catch (error: RuntimeException) {
      Log.e(TAG, "could not start in the foreground, type $type", error)
      false
    }

  // The app was opened, or an enrolment run needs the microphone: one that
  // was refused is asked for again, and one that fails is tried at once.
  private fun askMicrophoneAgain() {
    tryRecorderNow.release()
    if (microphone != Microphone.REFUSED && microphone != Microphone.OFF) return
    if (!enterWithMicrophone()) {
      // Switched off before, and refused now: opening the app asks again.
      microphone = Microphone.REFUSED
      reportFailure(if (microphoneAllowed()) "microphone_not_found" else "microphone_not_allowed")
      return
    }
    captureStamp = servedRun
    // Before the workers start, they open the microphone themselves.
    if (playbackThread != null) followSurroundings()
  }

  // Main thread. Does nothing while it is open.
  private fun startMicrophone() {
    if (capture != null) return
    val before = microphoneThread
    val now = Capture()
    val thread = Thread({
      guarded {
        before?.join()
        listen(now)
      }
    }, "heem-microphone")
    now.thread = thread
    capture = now
    microphoneThread = thread
    thread.start()
    Log.i(TAG, "the microphone opens")
  }

  // Main thread.
  private fun stopMicrophone() {
    val open = capture ?: return
    capture = null
    open.over = true
    // Out of the pause before the recorder is tried again.
    tryRecorderNow.release()
    Log.i(TAG, "the microphone closes")
  }

  private fun startWorkers() {
    try {
      // Also without a microphone: the relay's pings and the wait before it
      // connects again run on a clock that stands still while the phone sleeps,
      // so a lost connection would stay lost for as long.
      wakeLock = getSystemService(PowerManager::class.java)
        .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "heem:voice")
        .apply { acquire() }
      playbackThread = Thread({ guarded { play() } }, "heem-playback").also { it.start() }
      // Also a microphone that was refused: it is off when the switches say so.
      followSurroundings()
    } catch (error: Exception) {
      Log.e(TAG, "could not start listening", error)
      workerFailed()
    }
  }

  private fun stickiness() = if (forListening) START_STICKY else START_NOT_STICKY

  // Android made this service again without the screens. Opening the device's
  // store may take a while, so not on the main thread. A phone that is not
  // signed in has nothing to listen for; one whose relay cannot start says that
  // it stopped.
  private fun startRelay() {
    Log.i(TAG, "started again by Android: starting the relay without the screens")
    val dataFolder = dataDir.absolutePath
    Thread({
      val started = try {
        startRelayWithoutScreens(dataFolder)
      } catch (error: Exception) {
        Log.e(TAG, "could not start the relay", error)
        RelayStart.FAILED
      }
      mainHandler.post {
        if (destroyed) return@post
        Log.i(TAG, "the relay without the screens: $started")
        when {
          // Screens that opened meanwhile have started a relay of their own.
          started == RelayStart.RUNS || MainActivity.openScreens > 0 -> startWorkers()
          started == RelayStart.NOT_SIGNED_IN -> {
            // Something of the last sign-in may be left.
            PhoneAlarms.signedOut(applicationContext)
            stopSelf()
          }
          else -> workerFailed()
        }
      }
    }, "heem-relay-start").start()
  }

  // Main thread. Neither screens nor a service: nothing is left to run for, and
  // the relay goes with the process. Android does not make a stopped service
  // again. A little later, so that Android knows of the stop, and only when
  // nothing was opened since.
  private fun endProcessWithoutScreens() = endProcessIfIdle(END_PROCESS_AFTER_MILLIS)

  override fun onDestroy() {
    destroyed = true
    running = false
    capture?.over = true
    unregisterReceiver(lockWatch)
    // A newer instance may already be the active one.
    if (active === this) {
      active = null
      voiceServiceRuns(false)
      VoiceNotifications.serviceStopped()
      endProcessWithoutScreens()
    }
    // Bound to the run this service served, never to a newer one. One
    // retired for the end of a run is not a failure of the next run.
    endedWhileServing()
    microphoneThread?.interrupt()
    playbackThread?.interrupt()
    mainHandler.removeCallbacks(noConnectionCheck)
    releaseWakeLock()
    super.onDestroy()
  }

  override fun onBind(intent: Intent?): IBinder? = null

  // Main thread only: the one place the wake lock is released.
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

  // Callable from any thread; the teardown runs on the main thread, and its
  // `onDestroy` tells a run this service serves. While no screen is seen nobody
  // would know that it stopped, and Android does not make it again: an
  // ordinary notification says so, which outlives the process.
  private fun workerFailed() {
    running = false
    mainHandler.post {
      if (destroyed || stopping) return@post
      stopping = true
      if (forListening && !retired && MainActivity.seenScreens == 0) {
        VoiceNotifications.showStopped(this)
      }
      releaseWakeLock()
      stopSelf()
    }
  }

  // Called on the relay's read task: only hand over to the main thread.
  fun connectionChanged() {
    if (destroyed || !running) return
    mainHandler.post { applyConnection() }
  }

  // Main thread only. With no connection for NO_CONNECTION_MILLIS the ongoing
  // notification says so; a ready connection puts `Listening` back. The same
  // notification id is posted again, silently.
  private fun applyConnection() {
    if (destroyed || !running) return
    mainHandler.removeCallbacks(noConnectionCheck)
    if (connected) {
      if (showingNoConnection) showOngoing(false)
    } else if (!showingNoConnection) {
      mainHandler.postDelayed(noConnectionCheck, NO_CONNECTION_MILLIS)
    }
  }

  private val noConnectionCheck = Runnable {
    if (!destroyed && running && !connected && !showingNoConnection) showOngoing(true)
  }

  private fun showOngoing(noConnection: Boolean) {
    showingNoConnection = noConnection
    updateOngoing()
  }

  // Microphone thread: whether the recorder works, for the notification.
  private fun recorderWorks(works: Boolean) {
    mainHandler.post {
      recorderFails = !works
      applyMicrophone()
    }
  }

  // Any thread: whether Android gives the recorder silence.
  private fun recorderSilenced(now: Boolean) {
    mainHandler.post {
      silenced = now
      applyMicrophone()
    }
  }

  // Main thread.
  private fun applyMicrophone() {
    val now = if (recorderFails || silenced) Microphone.FAILS else Microphone.WORKS
    if (destroyed || !running || microphone == now) return
    // Late news of a recorder that is gone.
    if (microphone == Microphone.REFUSED || microphone == Microphone.OFF) return
    microphone = now
    updateOngoing()
  }

  private fun updateOngoing() {
    Log.i(TAG, "ongoing notification: ${ongoingTitle()}")
    getSystemService(NotificationManager::class.java)
      .notify(ONGOING_ID, ongoingNotification())
  }

  // What a person can act on comes first.
  private fun ongoingTitle() = when {
    microphone == Microphone.REFUSED -> VoiceNotifications.TITLE_STOPPED
    showingNoConnection -> TITLE_NO_CONNECTION
    microphone == Microphone.FAILS -> TITLE_NO_MICROPHONE
    microphone == Microphone.OFF -> TITLE_NOT_LISTENING
    else -> TITLE_LISTENING
  }

  private fun ongoingNotification(): Notification =
    NotificationCompat.Builder(this, VoiceNotifications.CHANNEL_VOICE)
      .setSmallIcon(android.R.drawable.ic_btn_speak_now)
      .setContentTitle(ongoingTitle())
      .setOnlyAlertOnce(true)
      .setSilent(true)
      .setOngoing(true)
      .setCategory(NotificationCompat.CATEGORY_SERVICE)
      .apply {
        if (microphone == Microphone.REFUSED || microphone == Microphone.OFF) {
          setContentIntent(VoiceNotifications.openApp(this@VoiceService))
        }
      }
      .build()

  // The playback head, in samples since the track was last flushed.
  private fun relativeHead(state: TrackState): Long {
    val raw = state.track.playbackHeadPosition.toLong() and HEAD_MASK
    return (raw - state.headBase) and HEAD_MASK
  }

  // Reads the microphone in exact 640-byte frames. A microphone that delivers
  // only zeros for a while (the emulator's does after a reply plays) is
  // released and opened again; the wait doubles while it stays silent, so a
  // muted microphone does not loop, and starts over once sound returns.
  // This only runs on the Android emulator: it works around the emulator's
  // audio HAL delivering only zeros after playback. Real devices never
  // reopen the capture for that.
  // Every enrolment run start and end makes a new recorder too: the old one
  // and its buffer are released, so no sound from before the boundary is
  // stamped with the new generation. Listening has a short gap there.
  private fun listen(capture: Capture) {
    var silenceMillis = SILENCE_MILLIS
    health = RecorderHealth()
    while (running && !capture.over) {
      val ended = try {
        listenOnce(capture, silenceMillis)
      } catch (error: RuntimeException) {
        Log.e(TAG, "the recorder failed", error)
        reportRecorderFailure("microphone_not_found")
        RecorderEnd.FAILED
      }
      if (!running || capture.over) return
      when (ended) {
        // Another app or a call may hold the microphone for a while: try
        // again, with a pause that grows. A service for an enrolment run only
        // has told the run, and ends.
        RecorderEnd.FAILED -> {
          if (!forListening) {
            workerFailed()
            return
          }
          health.failed()
          if (health.worthTelling()) recorderWorks(false)
          val pause = health.pauseMillis()
          Log.w(TAG, "the microphone does not work, trying again in $pause ms")
          tryRecorderNow.drainPermits()
          if (capture.over) return
          tryRecorderNow.tryAcquire(pause, TimeUnit.MILLISECONDS)
          continue
        }
        RecorderEnd.NEW_GENERATION -> continue
        RecorderEnd.SILENT_AFTER_SOUND -> silenceMillis = SILENCE_MILLIS
        RecorderEnd.SILENT -> silenceMillis = minOf(silenceMillis * 2, SILENCE_MAX_MILLIS)
      }
      Log.w(TAG, "microphone gave only zeros, opening it again (next wait ${silenceMillis} ms)")
    }
  }

  // Android often gives silence instead of an error while a call or another app
  // has the microphone. It only tells of this recorder.
  private val silenceWatch = object : AudioManager.AudioRecordingCallback() {
    override fun onRecordingConfigChanged(configs: List<AudioRecordingConfiguration>) {
      if (configs.isNotEmpty()) recorderSilenced(configs.any { it.isClientSilenced })
    }
  }

  // Why one recorder ended.
  private enum class RecorderEnd { NEW_GENERATION, SILENT_AFTER_SOUND, SILENT, FAILED }

  // One recorder, made for capture generation `captureStamp`, until the
  // service stops, the capture generation changes or it was silent for the
  // given time.
  private fun listenOnce(capture: Capture, silenceMillis: Long): RecorderEnd {
    var heardSound = false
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
      reportRecorderFailure("microphone_not_allowed")
      return RecorderEnd.FAILED
    }
    try {
      if (record.state != AudioRecord.STATE_INITIALIZED) {
        Log.e(TAG, "microphone not available")
        reportRecorderFailure("microphone_not_found")
        return RecorderEnd.FAILED
      }
      record.registerAudioRecordingCallback(mainExecutor, silenceWatch)
      record.startRecording()
      // It does not throw when Android refuses, such as during a call.
      if (record.recordingState != AudioRecord.RECORDSTATE_RECORDING) {
        Log.e(TAG, "the microphone did not start")
        reportRecorderFailure("microphone_not_found")
        return RecorderEnd.FAILED
      }
      record.activeRecordingConfiguration?.let { recorderSilenced(it.isClientSilenced) }
      health.opened()
      val startedAt = SystemClock.elapsedRealtime()
      val frame = ByteArray(FRAME_BYTES)
      var lastSound = startedAt
      while (running && !capture.over) {
        var filled = 0
        while (filled < FRAME_BYTES && running && !capture.over) {
          val read = record.read(frame, filled, FRAME_BYTES - filled)
          if (health.readFailed(read)) {
            Log.e(TAG, "microphone read failed: $read")
            reportRecorderFailure("microphone_not_found")
            return RecorderEnd.FAILED
          }
          if (read == 0) Thread.sleep(RecorderHealth.EMPTY_READ_PAUSE_MILLIS)
          filled += read
        }
        if (filled == FRAME_BYTES) {
          val now = SystemClock.elapsedRealtime()
          if (health.worksAgainAfter(now - startedAt)) {
            Log.i(TAG, "the microphone works again")
            recorderWorks(true)
          }
          if (frame.any { it != 0.toByte() }) {
            heardSound = true
            lastSound = now
          } else if (ON_EMULATOR && now - lastSound >= silenceMillis) {
            return if (heardSound) RecorderEnd.SILENT_AFTER_SOUND else RecorderEnd.SILENT
          }
          // One snapshot, so the generation and the head are of the same run.
          // No track yet: generation 0 is never current, the frame is only sent.
          val state = trackState
          val generation = state?.generation ?: 0L
          val head = if (state == null) 0L else relativeHead(state)
          // The phone was locked, or the app left, since the frame before.
          if (!mayListen()) continue
          // Stamped with the generation this recorder was made for; Rust
          // drops it when that is not the current one, and hands back the
          // current one.
          val current = voiceMicrophoneFrame(
            frame.copyOf(),
            generation.toULong(),
            head.toULong(),
            captureStamp,
          )
          if (current != captureStamp) {
            // A run started or ended: this recorder and its buffer go, and
            // the next one, made after the change, carries the new number.
            captureStamp = current
            return RecorderEnd.NEW_GENERATION
          }
        }
      }
    } finally {
      try {
        record.unregisterAudioRecordingCallback(silenceWatch)
      } catch (_: IllegalArgumentException) {
        // It failed before the watch was registered.
      }
      if (record.recordingState == AudioRecord.RECORDSTATE_RECORDING) record.stop()
      record.release()
    }
    // The service stopped; the caller returns.
    return RecorderEnd.SILENT
  }

  private fun buildTrack(): AudioTrack {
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
          .setSampleRate(SPEECH_SAMPLE_RATE)
          .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
          .build()
      )
      .setBufferSizeInBytes(SPEECH_FRAME_BYTES * 16)
      .setTransferMode(AudioTrack.MODE_STREAM)
      .build()
    // Start on one frame: a short answer must not wait for a full buffer.
    built.setStartThresholdInFrames(SPEECH_FRAME_SAMPLES)
    return built
  }

  // Plays the speech the relay queued and tells the server how far it got.
  private fun play() {
    val player = Playback(buildTrack())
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
          Event.SessionEnd -> player.sessionEnd()
          null -> {}
        }
        player.tick()
      }
    } finally {
      player.release()
    }
  }

  // Whether the person set the phone to silent, vibrate or do not disturb.
  // Reading either needs no permission.
  private fun phoneIsQuiet(): Boolean {
    val ringer = getSystemService(AudioManager::class.java).ringerMode
    val filter = getSystemService(NotificationManager::class.java).currentInterruptionFilter
    return ringer != AudioManager.RINGER_MODE_NORMAL ||
      (filter != NotificationManager.INTERRUPTION_FILTER_ALL &&
        filter != NotificationManager.INTERRUPTION_FILTER_UNKNOWN)
  }

  // What is playing now, counted from the start of the current answer.
  private inner class Playback(private var audio: AudioTrack) {
    private var speaking = false
    private var previousState = STATE_IDLE
    // Samples of the answer played before the current run of the track.
    private var answerBase = 0L
    private var answerLive = false
    // Samples the track accepted since its last flush.
    private var written = 0L
    private var writing = false
    // Set when the track could not be brought back; speech is dropped until
    // the next state change.
    private var broken = false
    // This speech is not played: the phone is on silent or do not disturb.
    // Holds until the next state change.
    private var refusing = false
    // An answer began and its one stopped report has not gone out yet.
    private var stopReportOwed = false
    private var lastReport = 0L
    // Where the head stood when speech was written after silence, until it is
    // first heard; -1 otherwise. That report does not wait its turn: the
    // figure's mouth starts with it.
    private var startHead = -1L
    private var generation = 0L
    // The PCM the track accepted in this run, from sample `unplayedFrom` of the
    // run on (trimmed by the playback head), so a dead track's unplayed part
    // can be written to its replacement.
    private var unplayed = ByteArray(0)
    private var unplayedFrom = 0L

    init {
      startNewRun()
    }

    // A new run of the track: head counted again from here, and Rust told so.
    private fun startNewRun() {
      unplayed = ByteArray(0)
      unplayedFrom = 0
      startHead = -1
      generation += 1
      voiceSpeechReset(generation.toULong())
      trackState = TrackState(audio, generation, audio.playbackHeadPosition.toLong() and HEAD_MASK)
    }

    private fun head() = trackState?.let { relativeHead(it) } ?: 0L

    // A dead track reads a head that is too low: what was trimmed as played
    // before it died still counts.
    private fun position() = answerBase + maxOf(minOf(head(), written), unplayedFrom)

    // Drops the PCM the head has passed, now and then.
    private fun trimUnplayed() {
      val drop = minOf(head(), written) - unplayedFrom
      if (drop < TRIM_SAMPLES) return
      unplayed = unplayed.copyOfRange(minOf(drop * 2, unplayed.size.toLong()).toInt(), unplayed.size)
      unplayedFrom += drop
    }

    fun release() {
      trackState = null
      audio.stop()
      audio.release()
    }

    fun state(name: String) {
      broken = false
      if (name == STATE_SPEAKING) {
        if (previousState != STATE_IDLE) {
          startSpeaking()
        } else if (!speaking) {
          // A spoken notification starts at its first frame: only then does
          // the server take a report for it. A stop before that is
          // acknowledged with nothing played.
          answerBase = 0
          stopReportOwed = true
        }
      } else {
        refusing = false
        previousState = name
        stop()
      }
    }

    // `speaking` after `listening` goes on with the same answer, from the start
    // of the frame the server resumes at; after any other state it is a new one.
    private fun startSpeaking() {
      if (speaking) return
      if (previousState == STATE_LISTENING && answerLive) {
        answerBase = answerBase / SPEECH_FRAME_SAMPLES * SPEECH_FRAME_SAMPLES
      } else {
        answerBase = 0
      }
      answerLive = true
      stopReportOwed = true
      speaking = true
      audio.play()
    }

    // Speech straight from `idle`, with nobody asking anything, is a spoken
    // notification. A phone on silent or do not disturb stays quiet: it says
    // that it stopped with nothing played, and the server lets the
    // notification alert as a normal one, which Android keeps quiet too.
    private fun refuseWhileQuiet(): Boolean {
      if (speaking || previousState != STATE_IDLE || !phoneIsQuiet()) return false
      refusing = true
      stopReportOwed = false
      reportPlayed(0, 0, true)
      return true
    }

    // Any state other than `speaking`: cut the track and, while an answer is
    // open, acknowledge the stop once with where it really stopped (zero
    // included). This is the only report with `stopped` set; a track that ran
    // dry on its own is reported as progress in `tick`.
    private fun stop() {
      if (!speaking && written == 0L && !stopReportOwed) return
      val finalPosition = position()
      if (stopReportOwed) {
        reportPlayed(finalPosition, 0, true)
        stopReportOwed = false
      }
      cut(finalPosition)
    }

    // Halts the track locally and counts on from `finalPosition`, with no
    // report: the server's stop acknowledgement is still owed if it was.
    private fun cut(finalPosition: Long) {
      audio.pause()
      audio.flush()
      startNewRun()
      answerBase = finalPosition
      written = 0
      speaking = false
    }

    // The session ended: flush the track and forget the answer; no report, the
    // connection it would go to is gone.
    fun sessionEnd() {
      audio.pause()
      audio.flush()
      startNewRun()
      answerBase = 0
      answerLive = false
      written = 0
      speaking = false
      stopReportOwed = false
      previousState = STATE_IDLE
      broken = false
      refusing = false
    }

    // The track died: a new one takes over, counting on from where the answer
    // had got, and the PCM the dead track had accepted but not played is
    // written to it first. Two tries; false when neither worked.
    private fun recreateTrack(stopGen: Int): Boolean {
      repeat(RECREATE_TRIES) {
        val played = position()
        val replay = unplayed.copyOfRange(
          minOf((played - answerBase - unplayedFrom) * 2, unplayed.size.toLong()).toInt(),
          unplayed.size,
        )
        try {
          val replacement = buildTrack()
          if (replacement.state != AudioTrack.STATE_INITIALIZED) {
            replacement.release()
          } else {
            try {
              audio.release()
            } catch (error: RuntimeException) {
              Log.w(TAG, "could not release the failed track", error)
            }
            audio = replacement
            answerBase = played
            written = 0
            startNewRun()
            if (speaking) audio.play()
            if (!feed(replay, 0, stopGen).dead) return true
            // Died again while replaying: nothing of it counts, try once more.
            startNewRun()
            written = 0
            unplayed = replay
          }
        } catch (error: RuntimeException) {
          Log.e(TAG, "could not recreate the track", error)
        }
      }
      return false
    }

    // Writes `pcm` from `from` on, as far as the track takes it. Stops early
    // without `dead` when the answer was stopped meanwhile.
    private fun feed(pcm: ByteArray, from: Int, stopGen: Int): Fed {
      var offset = from
      while (offset < pcm.size) {
        if (!running || stopGen != stopGeneration.get()) return Fed(offset, false)
        val accepted = audio.write(pcm, offset, pcm.size - offset, AudioTrack.WRITE_NON_BLOCKING)
        if (accepted < 0) {
          Log.e(TAG, "speech write failed: $accepted")
          return Fed(offset, true)
        }
        if (accepted > 0) {
          val chunk = pcm.copyOfRange(offset, offset + accepted)
          // Register the bytes at once, on the run they were written to.
          voiceSpeechWritten(chunk, this.generation.toULong())
          unplayed += chunk
          val headNow = head()
          if (headNow >= written) startHead = headNow
          written += accepted / 2
          offset += accepted
        } else {
          Thread.sleep(WRITE_RETRY_MILLIS)
        }
        tick()
      }
      return Fed(offset, false)
    }

    fun speech(pcm: ByteArray, generation: Int) {
      if (broken || refusing || refuseWhileQuiet()) return
      if (!speaking) startSpeaking()
      var offset = 0
      var recoveries = 0
      writing = true
      try {
        while (offset < pcm.size) {
          val fed = feed(pcm, offset, generation)
          offset = fed.offset
          if (!fed.dead) return
          if (recoveries++ < MAX_RECOVERIES && recreateTrack(generation)) continue
          // Not a server stop: no report, the acknowledgement stays owed.
          broken = true
          cut(position())
          return
        }
      } finally {
        writing = false
      }
    }

    // Progress about every 100 ms while playing, and at once when speech after
    // silence is first heard. When the track has played
    // everything it was given, the full position goes on being sent at the same
    // pace until the server leaves `speaking` (`stop`/`cut` zero `written`), so
    // a report the bridge dropped is made up. Progress is a maximum on the
    // server, so repeating it is harmless. Never a stop: that is only the
    // acknowledgement in `stop`.
    fun tick() {
      trimUnplayed()
      if (written == 0L || broken) return
      val now = System.nanoTime() / 1_000_000
      val head = head()
      val firstHeard = startHead >= 0 && head > startHead
      if (!firstHeard && now - lastReport < REPORT_MILLIS) return
      if (firstHeard) startHead = -1
      if (head >= written && !writing && events.isEmpty()) {
        reportPlayed(answerBase + written, 0, false)
      } else {
        val played = minOf(head, written)
        val delayMillis = (written - played) * 1000 / SPEECH_SAMPLE_RATE
        reportPlayed(answerBase + played, delayMillis, false)
      }
      lastReport = now
    }

    private fun reportPlayed(samples: Long, delayMillis: Long, stopped: Boolean) {
      voicePlaybackReport(samples.toULong(), delayMillis.toUInt(), stopped)
    }
  }

  companion object {
    private const val TAG = "HeemVoice"
    private const val STATE_IDLE = "idle"
    private const val STATE_LISTENING = "listening"
    private const val STATE_SPEAKING = "speaking"
    private const val ONGOING_ID = 1
    // The microphone, and the assistant's speech: crates/protocol/src/audio.rs.
    private const val SAMPLE_RATE = 16_000
    private const val FRAME_BYTES = 640
    private const val SPEECH_SAMPLE_RATE = 24_000
    private const val SPEECH_FRAME_BYTES = 960
    private const val SPEECH_FRAME_SAMPLES = 480
    private const val SILENCE_MILLIS = 3_000L

    // The standard emulator checks; only there is the all-zero watchdog on.
    private val ON_EMULATOR: Boolean =
      Build.HARDWARE == "ranchu" ||
        Build.HARDWARE == "goldfish" ||
        Build.FINGERPRINT.startsWith("generic") ||
        Build.FINGERPRINT.contains("emulator")
    private const val SILENCE_MAX_MILLIS = 30_000L
    private const val REPORT_MILLIS = 100L
    private const val POLL_MILLIS = 20L
    private const val WRITE_RETRY_MILLIS = 5L
    private const val HEAD_MASK = 0xFFFFFFFFL
    private const val TRIM_SAMPLES = 1_600L
    private const val RECREATE_TRIES = 2
    private const val MAX_RECOVERIES = 3

    private const val NO_CONNECTION_MILLIS = 10_000L
    private const val END_PROCESS_AFTER_MILLIS = 1_000L
    private const val TITLE_LISTENING = "Listening"
    private const val TITLE_NOT_LISTENING = "Connected, not listening"
    private const val TITLE_NO_CONNECTION = "No connection to the server. Trying again…"
    private const val TITLE_NO_MICROPHONE = "The microphone is not available. Trying again…"

    // The running service, for the application's relay listener.
    @Volatile var active: VoiceService? = null
      private set

    // Whether a connection to the server is ready. Kept here because the
    // listener is told once when it is registered, before the service runs.
    @Volatile private var connected = false

    fun connectionChanged(connected: Boolean) {
      this.connected = connected
      active?.connectionChanged()
    }

    // Any thread. The app came to the screen or left it, a switch or the
    // recorded voice changed, or a call began or ended.
    fun surroundingsChanged() {
      companionHandler.post { active?.followSurroundings() }
    }

    // Main thread. The run of the enrolment recorder is over: the switches
    // decide about the microphone again.
    fun runEnded() {
      active?.servedRun = 0uL
      surroundingsChanged()
    }

    // Any thread. A process that was only there for a service that ended goes,
    // and the relay with it, unless something of the app was opened since.
    fun endProcessIfIdle(afterMillis: Long) {
      if (MainActivity.openScreens > 0) return
      companionHandler.postDelayed({
        if (MainActivity.openScreens == 0 && active == null && !startPending &&
          !AlarmService.rings && !SendJob.runs
        ) {
          Log.i(TAG, "no screens and no voice service: ending the process")
          Process.killProcess(Process.myPid())
        }
      }, afterMillis)
    }

    private val companionHandler = Handler(Looper.getMainLooper())

    // Main thread only, the four below, but `forListening` is also read by the
    // microphone thread. A start was asked for and has not
    // reached the service yet (`onStartCommand` clears it).
    private var startPending = false
    // That pending start was stopped again: the service retires when created.
    private var retireOnCreate = false
    // Listening started the service: the end of an enrolment run never
    // stops it.
    @Volatile private var forListening = false
    // The run the pending start will serve, 0 for none.
    private var pendingRun = 0uL

    // Main thread. `run` is the enrolment run the service is started for, 0
    // when listening starts it.
    fun start(context: Context, run: ULong = 0uL) {
      if (run == 0uL) forListening = true else pendingRun = run
      startPending = true
      retireOnCreate = false
      try {
        context.startForegroundService(Intent(context, VoiceService::class.java))
      } catch (error: RuntimeException) {
        startPending = false
        pendingRun = 0uL
        throw error
      }
    }

    // Main thread. After a restart of the phone or an update of the app: hold
    // the connection, without the screens. The microphone has to wait until
    // the app is opened, by Android's rules. A phone that is not signed in
    // stops the service again.
    fun startWithoutScreens(context: Context) {
      if (active != null || startPending || MainActivity.openScreens > 0) return
      val intent = Intent(context, VoiceService::class.java).putExtra(WITHOUT_SCREENS, true)
      startPending = true
      retireOnCreate = false
      try {
        context.startForegroundService(intent)
      } catch (error: RuntimeException) {
        startPending = false
        Log.w(TAG, "could not connect without the screens", error)
      }
    }

    private const val WITHOUT_SCREENS = "app.heem.client.without_screens"

    // Main thread. A service that runs, or is starting, and is not being
    // stopped serves run `run` from now on. False when there is none.
    fun serve(run: ULong): Boolean {
      val service = active
      if (service != null && !service.retired && !service.destroyed && service.running) {
        service.servedRun = run
        service.askMicrophoneAgain()
        return true
      }
      if (startPending && !retireOnCreate) {
        pendingRun = run
        return true
      }
      return false
    }

    // Main thread. There is nothing left to listen for, and no screens: the
    // service stops and the process ends with it.
    fun stopForGood(context: Context) {
      Log.i(TAG, "the server does not know this phone: stopping")
      context.stopService(Intent(context, VoiceService::class.java))
    }

    // Main thread. An enrolment run that started the service ended: stop it,
    // unless listening wants it now. The instance is retired first, so its end
    // is not reported as the failure of a run that starts right after.
    fun stopForEnrolment(context: Context) {
      if (forListening) return
      active?.retired = true
      if (startPending) retireOnCreate = true
      context.stopService(Intent(context, VoiceService::class.java))
    }
  }
}
