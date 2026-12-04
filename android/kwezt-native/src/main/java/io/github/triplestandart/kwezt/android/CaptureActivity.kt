package io.github.triplestandart.kwezt.android

import android.app.Activity
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.text.InputType
import android.util.TypedValue
import android.view.Gravity
import android.view.KeyEvent
import android.view.ViewTreeObserver
import android.view.WindowInsets
import android.view.WindowManager
import android.view.inputmethod.EditorInfo
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import org.json.JSONObject

/**
 * Native quick-capture dialog: one text field with the keyboard already up.
 * Built in code with plain framework views (no XML inflation, no AppCompat) to keep
 * the start as short as possible. Measures tap -> ready-to-type and saves the timing.
 */
class CaptureActivity : Activity() {

    companion object {
        const val EXTRA_TAPPED_AT = "kwezt_tapped_at"
        const val EXTRA_SOURCE = "kwezt_source"
    }

    private lateinit var input: EditText
    private lateinit var timing: TextView
    private var startedAt = 0L
    private var windowReadyMs = -1L
    private var imeReadyMs = -1L
    private var timingSaved = false
    private var drawn = false
    private var measuredFrom = "tap"

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Tile taps carry the tap time. Widget and shortcut taps run no code of ours at the tap,
        // so use the moment Android was asked to start this process (cold start, Android 13+),
        // else the moment this screen was created.
        val now = SystemClock.elapsedRealtime()
        measuredFrom = "screen_open"
        startedAt = now
        if (intent.hasExtra(EXTRA_TAPPED_AT)) {
            startedAt = intent.getLongExtra(EXTRA_TAPPED_AT, now)
            measuredFrom = "tap"
        } else if (Build.VERSION.SDK_INT >= 33 && now - android.os.Process.getStartElapsedRealtime() < 3000) {
            val requested = android.os.Process.getStartRequestedElapsedRealtime()
            if (requested > 0) {
                startedAt = requested
                measuredFrom = "process_request"
            }
        }
        window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE)

        val dp = { v: Int -> TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v.toFloat(), resources.displayMetrics).toInt() }
        // Same colours, rounding and text size as the app (More > App look).
        val look = AppLook.load(this)
        val gold = look.accent
        val dark = look.background
        val fs = look.fontScale

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(18), dp(20), dp(14))
            background = GradientDrawable().apply { setColor(look.surface); cornerRadius = dp(look.radiusDp.toInt() + 4).toFloat() }
        }
        root.addView(TextView(this).apply {
            text = getString(R.string.kwezt_capture_label)
            setTextColor(gold)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 20f * fs)
            typeface = Typeface.DEFAULT_BOLD
        })
        input = EditText(this).apply {
            hint = getString(R.string.kwezt_capture_hint)
            setTextColor(look.text)
            setHintTextColor(look.muted)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 18f * fs)
            background = GradientDrawable().apply {
                setColor(look.field); setStroke(dp(1), look.line); cornerRadius = dp(look.radiusDp.toInt()).toFloat()
            }
            setPadding(dp(12), dp(10), dp(12), dp(10))
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
            imeOptions = EditorInfo.IME_ACTION_DONE
            isSingleLine = true
            setOnEditorActionListener { _, actionId, event ->
                if (actionId == EditorInfo.IME_ACTION_DONE ||
                    (event != null && event.keyCode == KeyEvent.KEYCODE_ENTER && event.action == KeyEvent.ACTION_DOWN)
                ) { save(); true } else false
            }
        }
        root.addView(input, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT))

        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        timing = TextView(this).apply {
            setTextColor(look.muted)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f * fs)
        }
        row.addView(timing, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        row.addView(Button(this).apply {
            text = getString(R.string.kwezt_capture_save)
            setTextColor(dark)
            background = GradientDrawable().apply { setColor(gold); cornerRadius = dp(look.radiusDp.toInt()).toFloat() }
            setOnClickListener { save() }
        })
        root.addView(row, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(8) })

        setContentView(root)
        input.requestFocus()

        // Stop the clock once the dialog has been drawn AND holds window focus (ready to type).
        root.viewTreeObserver.addOnDrawListener(object : ViewTreeObserver.OnDrawListener {
            override fun onDraw() {
                drawn = true
                if (hasWindowFocus()) markWindowReady()
                root.post { root.viewTreeObserver.removeOnDrawListener(this) }
            }
        })
        // Second number: when the keyboard is fully on screen (Android 11+ can tell us).
        if (Build.VERSION.SDK_INT >= 30) {
            root.setOnApplyWindowInsetsListener { v, insets ->
                if (imeReadyMs < 0 && insets.isVisible(WindowInsets.Type.ime())) {
                    imeReadyMs = SystemClock.elapsedRealtime() - startedAt
                    showTiming()
                }
                v.onApplyWindowInsets(insets)
            }
        }
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus && drawn) markWindowReady()
    }

    private fun markWindowReady() {
        if (windowReadyMs >= 0) return
        windowReadyMs = SystemClock.elapsedRealtime() - startedAt
        showTiming()
    }

    private fun showTiming() {
        val parts = mutableListOf<String>()
        if (windowReadyMs >= 0) parts.add("ready in $windowReadyMs ms")
        if (imeReadyMs >= 0) parts.add("keyboard $imeReadyMs ms")
        timing.text = parts.joinToString(" · ")
    }

    private fun saveTiming() {
        if (timingSaved || windowReadyMs < 0) return
        timingSaved = true
        KweztStore.append(this, KweztStore.CAPTURE_TIMINGS, JSONObject().apply {
            put("window_ms", windowReadyMs)
            if (imeReadyMs >= 0) put("ime_ms", imeReadyMs)
            put("source", intent.getStringExtra(EXTRA_SOURCE) ?: "other")
            put("measured_from", measuredFrom)
            put("android_sdk", Build.VERSION.SDK_INT)
            put("device", "${Build.MANUFACTURER} ${Build.MODEL}")
            put("at_ms", System.currentTimeMillis())
        })
    }

    private fun save() {
        val text = input.text.toString().trim()
        if (text.isNotEmpty()) {
            KweztStore.addInboxItem(this, text, intent.getStringExtra(EXTRA_SOURCE) ?: "other")
            KweztSyncJob.syncSoon(this)
            Toast.makeText(this, R.string.kwezt_capture_saved, Toast.LENGTH_SHORT).show()
            KweztWidgets.refreshAll(this)
        }
        finish()
    }

    override fun onPause() {
        super.onPause()
        // Record the timing even if the dialog is dismissed without saving.
        saveTiming()
        if (isFinishing.not()) finish()
    }
}
