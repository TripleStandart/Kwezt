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
            val out = KweztCore.call(cmd, arg)
            // A new interval: re-plan the background job too.
            if (cmd == "set_auto_sync") KweztSyncJob.schedulePeriodic(c)
            out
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

    // ------------------------------------------------------------ phone calendar (read-only)

    /** {"enabled":bool,"permission":bool,"write":bool,"write_permission":bool,"calendars":[{id,name,account,color,shown}]} */
    @UsedByGodot
    fun calendarStatus(): String {
        val c = ctx ?: return "{}"
        return JSONObject().apply {
            put("enabled", PhoneCalendar.enabled(c))
            put("permission", PhoneCalendar.hasPermission(c))
            put("calendars", PhoneCalendar.calendars(c))
            put("write", PhoneCalendar.writeEnabled(c))
            put("write_permission", PhoneCalendar.hasWritePermission(c))
        }.toString()
    }

    /**
     * Switches "Put my tasks in the phone calendar" on or off. On: asks for calendar access when
     * needed and fills the "Kwezt tasks" calendar. Off: removes that calendar and its events.
     */
    @UsedByGodot
    fun setCalendarWrite(on: Boolean) {
        val c = ctx ?: return
        val s = PhoneCalendar.settings(c)
        s.put("write", on)
        PhoneCalendar.saveSettings(c, s)
        val a = activity
        if (on && !PhoneCalendar.hasWritePermission(c) && a != null) {
            a.runOnUiThread {
                a.requestPermissions(arrayOf(android.Manifest.permission.READ_CALENDAR, android.Manifest.permission.WRITE_CALENDAR), 4713)
            }
            return
        }
        Thread { if (on) PhoneCalendar.mirror(c) else PhoneCalendar.removeOwnCalendar(c) }.start()
    }

    // ------------------------------------------------------------ reminder health

    /** {"notifications":bool,"exact":bool,"next":{title,fire_ms,...}|null} */
    @UsedByGodot
    fun reminderStatus(): String = ctx?.let { KweztSchedule.status(it).toString() } ?: "{}"

    /**
     * Fixes what keeps reminders from arriving: asks for notification permission (or opens
     * Kwezt's notification settings when Android no longer shows the question), then the
     * "Alarms and reminders" setting when exact alarms are off.
     */
    @UsedByGodot
    fun fixReminders() {
        val c = ctx ?: return
        val a = activity ?: return
        val st = KweztSchedule.status(c)
        a.runOnUiThread {
            try {
                if (!st.optBoolean("notifications")) {
                    if (Build.VERSION.SDK_INT >= 33 && !notificationAskedInFix &&
                        a.checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) != android.content.pm.PackageManager.PERMISSION_GRANTED
                    ) {
                        notificationAskedInFix = true
                        a.requestPermissions(arrayOf(android.Manifest.permission.POST_NOTIFICATIONS), 4711)
                    } else {
                        a.startActivity(android.content.Intent(android.provider.Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                            .putExtra(android.provider.Settings.EXTRA_APP_PACKAGE, a.packageName))
                    }
                } else if (!st.optBoolean("exact") && Build.VERSION.SDK_INT >= 31) {
                    a.startActivity(android.content.Intent(android.provider.Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM,
                        android.net.Uri.parse("package:" + a.packageName)))
                }
            } catch (e: Exception) {
                // Some phones hide these screens; the More card explains where to look.
            }
        }
    }

    private var notificationAskedInFix = false

    /** Sends a test reminder in [seconds] seconds (also when Kwezt is closed by then). */
    @UsedByGodot
    fun testReminder(seconds: Int) {
        ctx?.let { KweztSchedule.test(it, seconds) }
    }

    /** Switches showing phone-calendar events on or off; asks for the permission when needed. */
    @UsedByGodot
    fun setCalendarEnabled(on: Boolean) {
        val c = ctx ?: return
        val s = PhoneCalendar.settings(c)
        s.put("enabled", on)
        PhoneCalendar.saveSettings(c, s)
        val a = activity
        if (on && !PhoneCalendar.hasPermission(c) && a != null) {
            a.runOnUiThread { a.requestPermissions(arrayOf(android.Manifest.permission.READ_CALENDAR), 4712) }
        }
        PhoneCalendar.watch(c)
        KweztWidgets.refreshAll(c)
    }

    /** Hides or shows one phone calendar (by its id as text) in Kwezt. */
    @UsedByGodot
    fun setCalendarShown(id: String, shown: Boolean) {
        val c = ctx ?: return
        val calId = id.toLongOrNull() ?: return
        val s = PhoneCalendar.settings(c)
        val old = s.optJSONArray("hidden") ?: org.json.JSONArray()
        val ids = (0 until old.length()).map { old.optLong(it) }.toMutableSet()
        if (shown) ids.remove(calId) else ids.add(calId)
        s.put("hidden", org.json.JSONArray(ids.toList()))
        PhoneCalendar.saveSettings(c, s)
        KweztWidgets.refreshAll(c)
    }

    /** Events from the start of [fromDay] ("yyyy-MM-dd", local) for [days] days, as a JSON array. */
    @UsedByGodot
    fun readCalendarEvents(fromDay: String, days: Int): String {
        val c = ctx ?: return "[]"
        val start = try {
            java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.US).parse(fromDay)!!.time
        } catch (e: Exception) {
            return "[]"
        }
        val end = start + days.coerceIn(1, 62) * 86_400_000L
        return PhoneCalendar.toJson(PhoneCalendar.events(c, start, end))
    }

    override fun onMainRequestPermissionsResult(requestCode: Int, permissions: Array<out String>?, grantResults: IntArray?) {
        super.onMainRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == 4713) {
            ctx?.let { c -> Thread { PhoneCalendar.mirror(c) }.start() }
        }
        if (requestCode == 4712) {
            ctx?.let {
                PhoneCalendar.watch(it)
                KweztWidgets.refreshAll(it)
            }
        }
    }
}
