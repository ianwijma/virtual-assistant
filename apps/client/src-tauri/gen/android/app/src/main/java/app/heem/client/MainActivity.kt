package app.heem.client

import android.Manifest
import android.app.ActivityManager
import android.app.NotificationManager
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.provider.Settings
import android.util.Log
import android.view.View
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.app.ActivityCompat
import app.heem.client.alarm.PhoneAlarms
import app.heem.client.comfort.ComfortChannel
import app.heem.client.kiosk.Kiosk
import app.heem.client.kiosk.KioskChannel
import app.heem.client.light.HeemLight
import app.heem.client.light.RoomLight
import app.heem.client.search.ServerSearch
import app.heem.client.voice.TappedNotification
import app.heem.client.voice.TappedNotificationChannel
import app.heem.client.voice.VoiceService
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.lifecycle.Lifecycle
import androidx.webkit.ScriptHandler
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import java.io.File
import uniffi.heem_client_lib.listensWithoutScreens
import uniffi.heem_client_lib.serverSearchStarted
import uniffi.heem_client_lib.wantedServerSearch

// Tells the page how large the system bars are, when it asks.
class BarsChannel(private val read: () -> String) {
  @JavascriptInterface
  fun sizes(): String = read()
}

// The app draws behind the status bar and the navigation bar (edge to edge).
// Two things keep it usable:
// - The keyboard: the content view is padded by the keyboard height, so the web
//   view shrinks and the focused field stays visible.
// - The bars: the web page gets the bar sizes as CSS variables
//   (--android-inset-top/right/bottom/left, in CSS px). The page pads its own
//   content with them, so the background still runs behind the bars. Padding
//   the root here would show a solid bar. While the keyboard is open the
//   bottom inset is 0. The page also asks for them itself when it starts: sizes
//   that come while it loads would go to the empty page before it.
class MainActivity : TauriActivity() {
  // Top, right, bottom and left in CSS px. Read by the page's own thread.
  @Volatile private var barSizes = ""

  private var webView: WebView? = null
  private var scriptHandler: ScriptHandler? = null
  private var insetsScript: String? = null
  private var permissionsAsked = false
  private var serverSearch: ServerSearch? = null
  // The search that waits for the answer to the permission question.
  private var searchWaits: UInt? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    openScreens += 1
    super.onCreate(savedInstanceState)
    // Before the page, which may only be the first-run screen. A tablet that
    // was locked when it restarted is held again.
    if (File(noBackupFilesDir, HOLD_AFTER_RESTART).delete()) Kiosk.holdAsOwner(this)

    val content = findViewById<View>(android.R.id.content)
    ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
      val bars = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
      )
      val keyboard = insets.getInsets(WindowInsetsCompat.Type.ime()).bottom
      view.setPadding(0, 0, 0, keyboard)

      val density = resources.displayMetrics.density
      fun css(pixels: Int) = pixels / density
      val bottom = if (keyboard > 0) 0 else bars.bottom
      barSizes = listOf(bars.top, bars.right, bottom, bars.left).joinToString(" ") { "${css(it)}" }
      insetsScript = """
        (function () {
          var root = document.documentElement;
          root.style.setProperty('--android-inset-top', '${css(bars.top)}px');
          root.style.setProperty('--android-inset-right', '${css(bars.right)}px');
          root.style.setProperty('--android-inset-bottom', '${css(bottom)}px');
          root.style.setProperty('--android-inset-left', '${css(bars.left)}px');
        })();
      """.trimIndent()
      applyInsets()
      insets
    }

    askPermissions()
  }

  // The app comes forward while it is open. A page that is still to load asks for
  // the touched notification itself.
  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    if (!TappedNotification.isWaiting) return
    webView?.evaluateJavascript(
      "window.dispatchEvent(new Event('${TappedNotification.PAGE_EVENT}'))",
      null,
    )
  }

  override fun onStart() {
    seenScreens += 1
    super.onStart()
    VoiceService.surroundingsChanged()
    PhoneAlarms.appOpened(this)
  }

  override fun onStop() {
    seenScreens -= 1
    super.onStop()
    VoiceService.surroundingsChanged()
  }

  // Opens Android's page where the person lets this app past Do Not Disturb,
  // unless they did. Rust calls it by name (app_settings.rs), so keep the name.
  fun openDoNotDisturbSettings() {
    val manager = getSystemService(NotificationManager::class.java)
    if (manager.isNotificationPolicyAccessGranted) return
    startActivity(Intent(Settings.ACTION_NOTIFICATION_POLICY_ACCESS_SETTINGS))
  }

  // The voice service needs the microphone; notifications need their own
  // permission, and from Android 17 so does reaching the server on the home
  // network. One request can be open at a time, so all are asked together.
  // `onResume` starts the service, also after this question.
  private fun askPermissions() {
    val wanted = mutableListOf(
      Manifest.permission.RECORD_AUDIO,
      Manifest.permission.POST_NOTIFICATIONS,
    )
    // The local network is asked only until the person answered once.
    if (Build.VERSION.SDK_INT >= LOCAL_NETWORK_SDK &&
      !localNetworkAnswered().exists()
    ) {
      wanted += Manifest.permission.ACCESS_LOCAL_NETWORK
    }
    val missing = wanted.filter { checkSelfPermission(it) != PackageManager.PERMISSION_GRANTED }
    if (missing.isNotEmpty()) {
      // Before the request, which may answer at once.
      permissionsAsked = true
      ActivityCompat.requestPermissions(this, missing.toTypedArray(), VOICE_PERMISSIONS)
    }
  }

  override fun onRequestPermissionsResult(
    requestCode: Int,
    permissions: Array<out String>,
    grantResults: IntArray,
  ) {
    super.onRequestPermissionsResult(requestCode, permissions, grantResults)
    if (requestCode != VOICE_PERMISSIONS) return
    permissionsAsked = false
    // A cancelled request has no results, so it is not an answer.
    if (Manifest.permission.ACCESS_LOCAL_NETWORK in permissions) {
      localNetworkAnswered().createNewFile()
    }
    searchWaits?.let {
      searchWaits = null
      beginServerSearch(it)
    }
  }

  // Outside the backup: a new phone has to be asked itself.
  private fun localNetworkAnswered() = File(noBackupFilesDir, LOCAL_NETWORK_ANSWERED)

  private fun mayReachLocalNetwork() =
    Build.VERSION.SDK_INT < LOCAL_NETWORK_SDK ||
      checkSelfPermission(Manifest.permission.ACCESS_LOCAL_NETWORK) ==
      PackageManager.PERMISSION_GRANTED

  // Makes the search for servers on the home network the one Rust wants: none,
  // or that one, begun after the answer while the permission question is open.
  // The search never asks by itself. Rust calls it by name
  // (discovery/android.rs), so keep the name.
  fun updateServerSearch() {
    val wanted = wantedServerSearch()
    if (wanted != null && (wanted == serverSearch?.number || wanted == searchWaits)) return
    endServerSearch()
    if (wanted == null) return
    if (!mayReachLocalNetwork() && permissionsAsked) {
      searchWaits = wanted
    } else {
      beginServerSearch(wanted)
    }
  }

  private fun beginServerSearch(number: UInt) {
    if (mayReachLocalNetwork()) {
      serverSearch = ServerSearch(this, number).also { it.start() }
    } else {
      serverSearchStarted(number, false)
    }
  }

  private fun endServerSearch() {
    searchWaits = null
    serverSearch?.stop()
    serverSearch = null
  }

  // Each time the app comes to the front: the microphone may have been allowed
  // in the system settings meanwhile. A service that runs only looks whether
  // its microphone can be had now.
  private fun startVoiceService() {
    if (restartAsked ||
      checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED
    ) {
      return
    }
    try {
      VoiceService.start(this)
    } catch (error: RuntimeException) {
      // The app went to the background just now; the next time tries again.
      Log.w("HeemVoice", "could not start the voice service", error)
    }
  }

  // Opens this app's page in the system settings, where the microphone can be
  // allowed. Rust calls it by name (app_settings.rs), so keep the name.
  fun openAppSettings() {
    startActivity(
      Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$packageName"))
    )
  }

  // Leaves kiosk mode. Rust calls it by name (kiosk_exit.rs), so keep the
  // name. Only Rust may ask: the page has no way to.
  fun leaveKiosk() {
    runOnUiThread { Kiosk.release(this) }
  }

  // Ends the process and starts the app again, which then wipes what a reset
  // or sign out asks for. Rust calls it by name (reset/mod.rs), so keep the
  // name. Only Rust may ask: the page has no way to.
  fun restartApp() {
    runOnUiThread {
      if (restartAsked) return@runOnUiThread
      restartAsked = true
      stopService(Intent(this, VoiceService::class.java))
      val manager = getSystemService(ActivityManager::class.java)
      val locked = manager.lockTaskModeState == ActivityManager.LOCK_TASK_MODE_LOCKED
      Kiosk.unpin(this)
      if (locked) File(noBackupFilesDir, HOLD_AFTER_RESTART).createNewFile()
      if (lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) {
        startRestartActivity()
      } else {
        // Android may silently block a start from the background, so wait a
        // moment for a resume. Without one, only end the process and leave the
        // task: many tasks share the store and the connection, so nothing else
        // really closes them. The next open is a fresh process, which wipes.
        restartWaitsForResume = true
        endProcessLater()
      }
    }
  }

  // Whatever becomes of the restart, this process and its store do not stay.
  private fun endProcessLater() {
    mainHandler.removeCallbacks(endProcess)
    mainHandler.postDelayed(endProcess, END_PROCESS_AFTER_MILLIS)
  }

  // RestartActivity ends this process; when Android does not start it, the
  // process ends by itself. This activity finishes too: one that is still on
  // the screen behind it would be started again by Android as soon as its
  // process is gone, next to the start that RestartActivity makes.
  private fun startRestartActivity() {
    endProcessLater()
    startActivity(
      Intent(this, RestartActivity::class.java)
        .putExtra(RestartActivity.EXTRA_MAIN_PID, Process.myPid())
    )
    finish()
  }

  // The screens close. Only a phone that is signed in goes on listening
  // (decision 2206). The service stops before Rust hears of the closing: Rust
  // then ends the process, and Android does not make the service again.
  override fun onDestroy() {
    // A start that has no answer yet gets one; Rust ignores it otherwise.
    (searchWaits ?: serverSearch?.number)?.let { serverSearchStarted(it, false) }
    endServerSearch()
    openScreens -= 1
    if (openScreens == 0 && !isChangingConfigurations && !listensWithoutScreens()) {
      stopService(Intent(this, VoiceService::class.java))
    }
    super.onDestroy()
  }

  companion object {
    private const val VOICE_PERMISSIONS = 1
    // Android 17, where the local network has a permission of its own.
    private const val LOCAL_NETWORK_SDK = 37
    private const val LOCAL_NETWORK_ANSWERED = "local_network_answered"
    private const val HOLD_AFTER_RESTART = "hold_kiosk_after_restart"
    private const val END_PROCESS_AFTER_MILLIS = 3_000L

    // For the whole process, also across activities. Main thread only.
    private val mainHandler = Handler(Looper.getMainLooper())
    private val endProcess = Runnable { Process.killProcess(Process.myPid()) }
    private var restartAsked = false
    private var restartWaitsForResume = false

    // How many of these activities exist: 0 when the screens are closed.
    var openScreens = 0
      private set

    // How many of them a person can see now. Also read by the microphone.
    @Volatile var seenScreens = 0
      private set
  }

  override fun onWebViewCreate(webView: WebView) {
    this.webView = webView
    webView.addJavascriptInterface(BarsChannel { barSizes }, "HeemBars")
    webView.addJavascriptInterface(KioskChannel(this), "HeemKiosk")
    webView.addJavascriptInterface(HeemLight(RoomLight(this)), "HeemLight")
    webView.addJavascriptInterface(ComfortChannel(this), "HeemComfort")
    webView.addJavascriptInterface(TappedNotificationChannel(), "HeemTapped")
    applyInsets()
  }

  // A hold that could not start earlier is tried again when the app is back.
  override fun onResume() {
    super.onResume()
    // A restart that waited for this.
    if (restartWaitsForResume) {
      restartWaitsForResume = false
      startRestartActivity()
      return
    }
    Kiosk.retryHold(this)
    startVoiceService()
  }

  override fun onWindowFocusChanged(hasFocus: Boolean) {
    super.onWindowFocusChanged(hasFocus)
    if (hasFocus) Kiosk.onFocusGained(this)
  }

  // Runs now, and at the start of every later page load.
  private fun applyInsets() {
    val view = webView ?: return
    val script = insetsScript ?: return
    view.evaluateJavascript(script, null)
    if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
      scriptHandler?.remove()
      scriptHandler = WebViewCompat.addDocumentStartJavaScript(view, script, setOf("*"))
    }
  }
}
