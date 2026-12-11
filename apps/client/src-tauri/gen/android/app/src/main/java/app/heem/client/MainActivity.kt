package app.heem.client

import android.os.Bundle
import android.view.View
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.webkit.ScriptHandler
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature

// The app draws behind the status bar and the navigation bar (edge to edge).
// Two things keep it usable:
// - The keyboard: the content view is padded by the keyboard height, so the web
//   view shrinks and the focused field stays visible.
// - The bars: the web page gets the bar sizes as CSS variables
//   (--android-inset-top/right/bottom/left, in CSS px). The page pads its own
//   content with them, so the background still runs behind the bars. Padding
//   the root here would show a solid bar. While the keyboard is open the
//   bottom inset is 0.
class MainActivity : TauriActivity() {
  private var webView: WebView? = null
  private var scriptHandler: ScriptHandler? = null
  private var insetsScript: String? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)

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
  }

  override fun onWebViewCreate(webView: WebView) {
    this.webView = webView
    applyInsets()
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
