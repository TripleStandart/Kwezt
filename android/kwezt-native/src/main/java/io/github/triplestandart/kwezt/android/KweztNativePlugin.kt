package io.github.triplestandart.kwezt.android

import android.app.Activity
import android.os.Build
import android.os.Process
import android.os.SystemClock
import android.view.View
import org.godotengine.godot.Godot
import org.godotengine.godot.plugin.GodotPlugin
import org.godotengine.godot.plugin.UsedByGodot
import org.json.JSONObject
import javax.microedition.khronos.egl.EGLConfig
import javax.microedition.khronos.opengles.GL10

/**
 * Godot side of the bridge, available in GDScript as Engine.get_singleton("KweztNative").
 * Records when each start-up stage happened so the journal can show where time goes.
 * All times are SystemClock.elapsedRealtime() milliseconds.
 */
class KweztNativePlugin(godot: Godot) : GodotPlugin(godot) {

    private val pluginCreatedAt = SystemClock.elapsedRealtime()
    private var activityCreatedAt = -1L
    private var setupCompletedAt = -1L
    private var mainLoopStartedAt = -1L
    private var firstGlFrameAt = -1L
    private var journalMarked = false

    override fun getPluginName() = "KweztNative"

    override fun onMainCreate(activity: Activity?): View? {
        activityCreatedAt = SystemClock.elapsedRealtime()
        return super.onMainCreate(activity)
    }

    // ---------------------------------------------------------------- sync with other devices

    private var multicast: android.net.wifi.WifiManager.MulticastLock? = null
    private val asyncResults = java.util.concurrent.ConcurrentHashMap<String, String>()

    /** While the journal is open: listen and announce on Wi-Fi so other devices push at once. */
    override fun onMainResume() {
        super.onMainResume()
        val c = ctx ?: return
        Thread {
            try {
                KweztCore.ensureInit(c)
                if (multicast == null) multicast = KweztCore.multicastLock(c)
                KweztCore.call("service_start", "{}")
                KweztSyncJob.schedulePeriodic(c)
            } catch (e: Throwable) {
                asyncResults["service_start"] = JSONObject().put("ok", false).put("error", e.toString()).toString()
            }
        }.start()
    }

    /** Leaving the journal: stop listening (the periodic job keeps devices in step). */
    override fun onMainPause() {
        super.onMainPause()
        Thread {
            try {
                KweztCore.call("service_stop", "{}")
            } catch (e: Throwable) {
            }
            multicast?.release()
            multicast = null
        }.start()
    }

    /** Quick core commands (status, pair_start, pair_cancel, profile_name). Returns JSON. */
    @UsedByGodot
    fun core(cmd: String, arg: String): String {
        val c = ctx ?: return """{"ok":false,"error":"no context"}"""
        return try {
            KweztCore.ensureInit(c)
            KweztCore.call(cmd, arg)
        } catch (e: Throwable) {
            JSONObject().put("ok", false).put("error", e.toString()).toString()
        }
    }

    /** Slow core commands (join, sync_once) on a background thread; poll with coreResult(cmd). */
    @UsedByGodot
    fun coreAsync(cmd: String, arg: String) {
        asyncResults[cmd] = """{"ok":true,"running":true}"""
        Thread { asyncResults[cmd] = core(cmd, arg) }.start()
    }

    @UsedByGodot
    fun coreResult(cmd: String): String = asyncResults[cmd] ?: ""

    override fun onGodotSetupCompleted() {
        setupCompletedAt = SystemClock.elapsedRealtime()
    }

    override fun onGodotMainLoopStarted() {
        mainLoopStartedAt = SystemClock.elapsedRealtime()
    }

    override fun onGLDrawFrame(gl: GL10?) {
        if (firstGlFrameAt < 0) firstGlFrameAt = SystemClock.elapsedRealtime()
    }

    private val ctx get() = activity ?: context

    /** Called by the journal once its first frame is on screen. Returns timings as JSON. */
    @UsedByGodot
    fun markJournalReady(): String {
        val now = SystemClock.elapsedRealtime()
        val processStart = Process.getStartElapsedRealtime()
        val created = if (activityCreatedAt > 0) activityCreatedAt else pluginCreatedAt
        // If the process was already running (e.g. warm start), process start is meaningless.
        val cold = created - processStart < 5000
        val origin = if (cold) processStart else created
        val o = JSONObject().apply {
            put("total_ms", now - origin)
            put("cold", cold)
            put("process_to_activity_ms", created - processStart)
            if (setupCompletedAt > 0) put("process_to_setup_ms", setupCompletedAt - origin)
            if (mainLoopStartedAt > 0) put("process_to_main_loop_ms", mainLoopStartedAt - origin)
            if (firstGlFrameAt > 0) put("process_to_first_gl_frame_ms", firstGlFrameAt - origin)
            if (cold && Build.VERSION.SDK_INT >= 33) {
                val requested = Process.getStartRequestedElapsedRealtime()
                if (requested > 0) {
                    put("tap_to_process_ms", processStart - requested)
                    put("tap_to_journal_ms", now - requested)
                }
            }
            put("android_sdk", Build.VERSION.SDK_INT)
            put("device", "${Build.MANUFACTURER} ${Build.MODEL}")
            put("at_ms", System.currentTimeMillis())
        }
        if (!journalMarked) {
            journalMarked = true
            ctx?.let { KweztStore.append(it, KweztStore.STARTUP_LOG, o) }
        }
        return o.toString()
    }

    @UsedByGodot
    fun readStartupLog(): String = ctx?.let { KweztStore.read(it, KweztStore.STARTUP_LOG) } ?: ""

    @UsedByGodot
    fun readInbox(): String = ctx?.let { KweztStore.read(it, KweztStore.INBOX) } ?: ""

    @UsedByGodot
    fun readCaptureTimings(): String = ctx?.let { KweztStore.read(it, KweztStore.CAPTURE_TIMINGS) } ?: ""

    /**
     * Saves the schedule the journal computed (agenda + reminders), arms the reminder alarms
     * and refreshes the agenda widget. Asks once for notification permission (Android 13+).
     */
    @UsedByGodot
    fun updateSchedule(json: String) {
        val c = ctx ?: return
        KweztSchedule.ensureChannel(c)
        KweztSchedule.update(c, json)
        val a = activity
        if (a != null && Build.VERSION.SDK_INT >= 33 && !permissionAsked &&
            a.checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) != android.content.pm.PackageManager.PERMISSION_GRANTED
        ) {
            val hasReminders = (org.json.JSONObject(json).optJSONArray("reminders")?.length() ?: 0) > 0
            if (hasReminders) {
                permissionAsked = true
                a.runOnUiThread { a.requestPermissions(arrayOf(android.Manifest.permission.POST_NOTIFICATIONS), 4711) }
            }
        }
    }

    private var permissionAsked = false

    @UsedByGodot
    fun clearInbox() {
        ctx?.let {
            KweztStore.clear(it, KweztStore.INBOX)
            KweztWidgets.refreshAll(it)
        }
    }

    /** The widget look as JSON (colours as ARGB ints, radius in dp), or "" for the defaults. */
    @UsedByGodot
    fun readWidgetStyle(): String = ctx?.let { KweztStore.read(it, WidgetStyle.FILE) } ?: ""

    /** Saves a new widget look and redraws every widget. */
    @UsedByGodot
    fun setWidgetStyle(json: String) {
        val c = ctx ?: return
        try {
            WidgetStyle.save(c, json)
        } catch (e: Exception) {
            return
        }
        KweztWidgets.refreshAll(c)
    }
}
