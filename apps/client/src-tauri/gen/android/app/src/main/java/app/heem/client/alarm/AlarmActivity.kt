package app.heem.client.alarm

import android.animation.ValueAnimator
import android.app.Activity
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.content.res.ColorStateList
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.TextUtils
import android.text.format.DateFormat
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowInsets
import android.view.WindowManager
import android.view.animation.AccelerateDecelerateInterpolator
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import java.util.Date

// The screen of a ringing alarm or timer, over the lock screen (decision 2354):
// the time in a ring that pulses, its name, and Snooze and Stop. Drawn without
// the web view, so it is there at once and also before the first unlock.
class AlarmActivity : Activity() {
  private val mainHandler = Handler(Looper.getMainLooper())
  private lateinit var ring: PulsingRing
  private lateinit var name: TextView
  private val changed: () -> Unit = { show() }
  private val everySecond = object : Runnable {
    override fun run() {
      show()
      mainHandler.postDelayed(this, 1_000)
    }
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    setShowWhenLocked(true)
    setTurnScreenOn(true)
    window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    setContentView(content())
  }

  override fun onStart() {
    super.onStart()
    PhoneAlarms.onChanged = changed
    everySecond.run()
  }

  override fun onStop() {
    if (PhoneAlarms.onChanged === changed) PhoneAlarms.onChanged = null
    mainHandler.removeCallbacks(everySecond)
    super.onStop()
  }

  // Stopped here or on another device, or silent by itself: the screen goes.
  private fun show() {
    if (isFinishing) return
    val rings = PhoneAlarms.ringing(this)
    if (rings.isEmpty() || !PhoneAlarms.sounds(this)) {
      finishAndRemoveTask()
      return
    }
    ring.time = DateFormat.getTimeFormat(this).format(Date())
    ring.kind = PhoneAlarms.kind(rings)
    name.text = PhoneAlarms.namesToShow(this, rings)
  }

  private fun content(): View {
    val side = dp(20)
    val column = LinearLayout(this).apply {
      orientation = LinearLayout.VERTICAL
      gravity = Gravity.CENTER_HORIZONTAL
      setBackgroundColor(BACKGROUND)
    }
    column.setOnApplyWindowInsetsListener { view, insets ->
      val bars = insets.getInsets(
        WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout()
      )
      view.setPadding(bars.left + side, bars.top + side, bars.right + side, bars.bottom + side)
      insets
    }
    ring = PulsingRing(this)
    column.addView(ring, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
    name = TextView(this).apply {
      textSize = 26f
      setTextColor(TEXT)
      typeface = Typeface.create(Typeface.DEFAULT, 600, false)
      gravity = Gravity.CENTER
      maxLines = 2
      ellipsize = TextUtils.TruncateAt.END
    }
    column.addView(
      name,
      LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(56) },
    )
    val buttons = LinearLayout(this)
    val each = LinearLayout.LayoutParams(0, dp(64), 1f)
    buttons.addView(button("Snooze", CONTROL, TEXT, snoozed = true), each)
    buttons.addView(View(this), LinearLayout.LayoutParams(dp(12), 1))
    buttons.addView(
      button("Stop", ACCENT, ON_ACCENT, snoozed = false),
      LinearLayout.LayoutParams(each),
    )
    // Not wider than a phone, on a tablet.
    val width = minOf(dp(480), resources.displayMetrics.widthPixels - 2 * side)
    column.addView(buttons, LinearLayout.LayoutParams(width, WRAP_CONTENT))
    return column
  }

  private fun button(words: String, fill: Int, colour: Int, snoozed: Boolean) =
    Button(this, null, 0, 0).apply {
      text = words
      textSize = 19f
      isAllCaps = false
      gravity = Gravity.CENTER
      typeface = Typeface.create(Typeface.DEFAULT, 600, false)
      setTextColor(colour)
      val shape = GradientDrawable().apply {
        cornerRadius = dp(16).toFloat()
        setColor(fill)
      }
      background = RippleDrawable(ColorStateList.valueOf(PRESSED), shape, null)
      setOnClickListener { PhoneAlarms.act(this@AlarmActivity, snoozed) }
    }

  private fun dp(size: Int) = (size * resources.displayMetrics.density).toInt()

  // The time in a ring. Its glow grows and fades once in two seconds, and
  // stands still when the person switched animations off in Android.
  private class PulsingRing(context: Context) : View(context) {
    var time = ""
      set(value) {
        if (field == value) return
        field = value
        describe()
      }
    var kind = ""
      set(value) {
        if (field == value) return
        field = value
        describe()
      }

    private val density = resources.displayMetrics.density
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val pulse = ValueAnimator.ofFloat(0f, 1f).apply {
      duration = 1_000
      repeatCount = ValueAnimator.INFINITE
      repeatMode = ValueAnimator.REVERSE
      interpolator = AccelerateDecelerateInterpolator()
      addUpdateListener { invalidate() }
    }

    override fun onAttachedToWindow() {
      super.onAttachedToWindow()
      if (ValueAnimator.areAnimatorsEnabled()) pulse.start()
    }

    override fun onDetachedFromWindow() {
      pulse.cancel()
      super.onDetachedFromWindow()
    }

    private fun describe() {
      contentDescription = "$kind, $time"
      invalidate()
    }

    override fun onDraw(canvas: Canvas) {
      val x = width / 2f
      val y = height / 2f
      val radius = minOf(125 * density, minOf(width, height) / 2f - GLOW_MOST * density)
      if (radius <= 0) return
      val grown = if (pulse.isStarted) pulse.animatedValue as Float else 0.5f
      paint.style = Paint.Style.FILL
      paint.color = ACCENT
      paint.alpha = 18
      canvas.drawCircle(x, y, radius + (24 + 24 * grown) * density, paint)
      paint.alpha = 34
      canvas.drawCircle(x, y, radius + (10 + 12 * grown) * density, paint)
      paint.color = BACKGROUND
      canvas.drawCircle(x, y, radius, paint)
      paint.style = Paint.Style.STROKE
      paint.strokeWidth = 3 * density
      paint.color = ACCENT
      canvas.drawCircle(x, y, radius, paint)

      paint.style = Paint.Style.FILL
      paint.textAlign = Paint.Align.CENTER
      paint.typeface = Typeface.create(Typeface.DEFAULT, 700, false)
      paint.color = TEXT
      paint.textSize = radius * 0.56f
      // A clock with "PM" is longer.
      val room = radius * 1.6f
      val length = paint.measureText(time)
      if (length > room) paint.textSize *= room / length
      canvas.drawText(time, x, y + paint.textSize * 0.25f, paint)
      paint.typeface = Typeface.DEFAULT
      paint.color = TEXT_2
      paint.textSize = radius * 0.15f
      canvas.drawText(kind, x, y + radius * 0.46f, paint)
    }
  }

  private companion object {
    // The dark colours of the app (packages/tokens), with its own accent.
    val BACKGROUND = Color.parseColor("#0E1014")
    val TEXT = Color.parseColor("#F2F5F8")
    val TEXT_2 = Color.parseColor("#B7BEC8")
    val ACCENT = Color.parseColor("#4DB4FF")
    val ON_ACCENT = Color.parseColor("#0E1014")
    val CONTROL = Color.parseColor("#24282F")
    val PRESSED = Color.parseColor("#33FFFFFF")
    const val GLOW_MOST = 50
  }
}
