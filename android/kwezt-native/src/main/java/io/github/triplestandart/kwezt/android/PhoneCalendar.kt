package io.github.triplestandart.kwezt.android

import android.Manifest
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.ContentUris
import android.content.Context
import android.content.pm.PackageManager
import android.provider.CalendarContract
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * Reads the phone's own calendars (Google, Samsung, Proton via DAVx5, ...) so their events can be
 * shown next to Kwezt tasks. Off until the person switches it on in the app (and grants the
 * calendar permission).
 *
 * Separately, and also off by default, Kwezt can put its own dated tasks into the phone calendar
 * ("write"): it keeps one local calendar called "Kwezt tasks" that only Kwezt changes, so the
 * person's own calendars are never touched. See [mirror].
 *
 * Settings live in calendar.json in the app's files folder (this phone only, never synced):
 * {"enabled": true, "hidden": [3, 7], "write": false}  (hidden = calendar ids switched off)
 */
object PhoneCalendar {
    const val FILE = "calendar.json"
    private const val JOB_ID = 4720

    data class Event(
        val title: String, val begin: Long, val end: Long, val allDay: Boolean,
        val color: Int, val calendar: String, val location: String,
    )

    fun hasPermission(context: Context): Boolean =
        context.checkSelfPermission(Manifest.permission.READ_CALENDAR) == PackageManager.PERMISSION_GRANTED

    fun hasWritePermission(context: Context): Boolean =
        hasPermission(context) && context.checkSelfPermission(Manifest.permission.WRITE_CALENDAR) == PackageManager.PERMISSION_GRANTED

    fun writeEnabled(context: Context): Boolean = settings(context).optBoolean("write", false)

    fun settings(context: Context): JSONObject = try {
        val f = File(context.filesDir, FILE)
        if (f.exists()) JSONObject(f.readText()) else JSONObject()
    } catch (e: Exception) {
        JSONObject()
    }

    fun saveSettings(context: Context, s: JSONObject) {
        File(context.filesDir, FILE).writeText(s.toString())
    }

    fun enabled(context: Context): Boolean = settings(context).optBoolean("enabled", false)

    /** True when events should be read: switched on and the permission granted. */
    fun active(context: Context): Boolean = enabled(context) && hasPermission(context)

    private fun hidden(context: Context): Set<Long> {
        val arr = settings(context).optJSONArray("hidden") ?: return emptySet()
        return (0 until arr.length()).map { arr.optLong(it) }.toSet()
    }

    /** Every calendar on the phone: [{"id":3,"name":"Work","account":"me@example.org","color":-16711936,"shown":true}]. */
    fun calendars(context: Context): JSONArray {
        val out = JSONArray()
        if (!hasPermission(context)) return out
        val hide = hidden(context)
        val projection = arrayOf(
            CalendarContract.Calendars._ID, CalendarContract.Calendars.CALENDAR_DISPLAY_NAME,
            CalendarContract.Calendars.ACCOUNT_NAME, CalendarContract.Calendars.CALENDAR_COLOR,
        )
        try {
            context.contentResolver.query(CalendarContract.Calendars.CONTENT_URI, projection, null, null, null)?.use { c ->
                while (c.moveToNext()) {
                    val id = c.getLong(0)
                    if (c.getString(2) == OWN_ACCOUNT) continue // our own "Kwezt tasks" calendar
                    out.put(JSONObject().apply {
                        put("id", id)
                        put("name", c.getString(1) ?: "Calendar")
                        put("account", c.getString(2) ?: "")
                        put("color", c.getInt(3))
                        put("shown", id !in hide)
                    })
                }
            }
        } catch (e: Exception) {
            // A broken calendar provider must never crash Kwezt.
        }
        return out
    }

    /** Events (each occurrence of a repeating event separately) overlapping [fromMs, toMs). */
    fun events(context: Context, fromMs: Long, toMs: Long): List<Event> {
        if (!active(context)) return emptyList()
        val hide = hidden(context)
        val builder = CalendarContract.Instances.CONTENT_URI.buildUpon()
        ContentUris.appendId(builder, fromMs)
        ContentUris.appendId(builder, toMs)
        val projection = arrayOf(
            CalendarContract.Instances.TITLE, CalendarContract.Instances.BEGIN, CalendarContract.Instances.END,
            CalendarContract.Instances.ALL_DAY, CalendarContract.Instances.DISPLAY_COLOR,
            CalendarContract.Instances.CALENDAR_DISPLAY_NAME, CalendarContract.Instances.EVENT_LOCATION,
            CalendarContract.Instances.CALENDAR_ID,
        )
        val own = ownCalendarId(context)
        val out = mutableListOf<Event>()
        try {
            context.contentResolver.query(
                builder.build(), projection, "${CalendarContract.Instances.VISIBLE} = 1", null,
                "${CalendarContract.Instances.BEGIN} ASC",
            )?.use { c ->
                while (c.moveToNext()) {
                    if (c.getLong(7) in hide || c.getLong(7) == own) continue
                    out.add(
                        Event(
                            title = c.getString(0)?.takeIf { it.isNotBlank() } ?: "(no title)",
                            begin = c.getLong(1), end = c.getLong(2), allDay = c.getInt(3) == 1,
                            color = c.getInt(4), calendar = c.getString(5) ?: "", location = c.getString(6) ?: "",
                        )
                    )
                }
            }
        } catch (e: Exception) {
            return emptyList()
        }
        return out
    }

    /**
     * All-day events are stored in UTC midnights. Returns the local "yyyy-MM-dd" days an event
     * covers, so widgets and the app put it on the right day in every time zone.
     */
    fun days(e: Event): List<String> {
        val fmt = java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.US)
        if (e.allDay) fmt.timeZone = java.util.TimeZone.getTimeZone("UTC")
        val out = mutableListOf<String>()
        val cal = java.util.Calendar.getInstance(fmt.timeZone).apply { timeInMillis = e.begin }
        val lastMs = maxOf(e.begin, e.end - 1)
        var guard = 0
        while (cal.timeInMillis <= lastMs && guard < 62) {
            out.add(fmt.format(cal.time))
            cal.add(java.util.Calendar.DAY_OF_MONTH, 1)
            cal.set(java.util.Calendar.HOUR_OF_DAY, 0); cal.set(java.util.Calendar.MINUTE, 0)
            cal.set(java.util.Calendar.SECOND, 0); cal.set(java.util.Calendar.MILLISECOND, 0)
            guard++
        }
        return out
    }

    fun timeText(e: Event): String {
        if (e.allDay) return ""
        val f = java.text.SimpleDateFormat("HH:mm", java.util.Locale.US)
        return f.format(java.util.Date(e.begin))
    }

    fun toJson(list: List<Event>): String {
        val arr = JSONArray()
        for (e in list) {
            arr.put(JSONObject().apply {
                put("title", e.title); put("begin_ms", e.begin); put("end_ms", e.end); put("all_day", e.allDay)
                put("color", e.color); put("calendar", e.calendar); put("location", e.location)
                put("days", JSONArray(days(e))); put("time", timeText(e))
                if (!e.allDay) put("end_time", java.text.SimpleDateFormat("HH:mm", java.util.Locale.US).format(java.util.Date(e.end)))
            })
        }
        return arr.toString()
    }

    // ------------------------------------------------------------ Kwezt tasks in the phone calendar

    const val OWN_ACCOUNT = "Kwezt"

    private fun asSyncAdapter(uri: android.net.Uri): android.net.Uri = uri.buildUpon()
        .appendQueryParameter(CalendarContract.CALLER_IS_SYNCADAPTER, "true")
        .appendQueryParameter(CalendarContract.Calendars.ACCOUNT_NAME, OWN_ACCOUNT)
        .appendQueryParameter(CalendarContract.Calendars.ACCOUNT_TYPE, CalendarContract.ACCOUNT_TYPE_LOCAL)
        .build()

    /** The id of the "Kwezt tasks" calendar, or -1 when there is none. */
    fun ownCalendarId(context: Context): Long {
        if (!hasPermission(context)) return -1
        return try {
            context.contentResolver.query(
                CalendarContract.Calendars.CONTENT_URI, arrayOf(CalendarContract.Calendars._ID),
                "${CalendarContract.Calendars.ACCOUNT_NAME} = ? AND ${CalendarContract.Calendars.ACCOUNT_TYPE} = ?",
                arrayOf(OWN_ACCOUNT, CalendarContract.ACCOUNT_TYPE_LOCAL), null,
            )?.use { c -> if (c.moveToFirst()) c.getLong(0) else -1L } ?: -1L
        } catch (e: Exception) {
            -1L
        }
    }

    private fun createOwnCalendar(context: Context): Long {
        val v = android.content.ContentValues().apply {
            put(CalendarContract.Calendars.ACCOUNT_NAME, OWN_ACCOUNT)
            put(CalendarContract.Calendars.ACCOUNT_TYPE, CalendarContract.ACCOUNT_TYPE_LOCAL)
            put(CalendarContract.Calendars.NAME, "kwezt_tasks")
            put(CalendarContract.Calendars.CALENDAR_DISPLAY_NAME, "Kwezt tasks")
            put(CalendarContract.Calendars.CALENDAR_COLOR, 0xFFF2B84B.toInt())
            put(CalendarContract.Calendars.CALENDAR_ACCESS_LEVEL, CalendarContract.Calendars.CAL_ACCESS_OWNER)
            put(CalendarContract.Calendars.OWNER_ACCOUNT, OWN_ACCOUNT)
            put(CalendarContract.Calendars.VISIBLE, 1)
            put(CalendarContract.Calendars.SYNC_EVENTS, 1)
            put(CalendarContract.Calendars.CALENDAR_TIME_ZONE, java.util.TimeZone.getDefault().id)
        }
        val uri = context.contentResolver.insert(asSyncAdapter(CalendarContract.Calendars.CONTENT_URI), v) ?: return -1
        return ContentUris.parseId(uri)
    }

    /** Removes the "Kwezt tasks" calendar and all its events (when the person switches it off). */
    fun removeOwnCalendar(context: Context) {
        if (!hasWritePermission(context)) return
        val id = ownCalendarId(context)
        if (id < 0) return
        try {
            context.contentResolver.delete(asSyncAdapter(ContentUris.withAppendedId(CalendarContract.Calendars.CONTENT_URI, id)), null, null)
        } catch (e: Exception) { }
    }

    /**
     * Makes the "Kwezt tasks" calendar match the dated tasks in schedule.json ("calendar_items":
     * the last week and the next 8 weeks). Only changed events are written, so the phone's
     * calendar app does not churn. One-way: edits made in the calendar app are not read back.
     * Returns how many events changed, or -1 when it is switched off or not allowed.
     */
    fun mirror(context: Context): Int {
        if (!writeEnabled(context) || !hasWritePermission(context)) return -1
        val items = KweztSchedule.read(context)?.optJSONArray("calendar_items") ?: return -1
        return try {
            var cal = ownCalendarId(context)
            if (cal < 0) cal = createOwnCalendar(context)
            if (cal < 0) return -1
            val cr = context.contentResolver
            val eventsUri = asSyncAdapter(CalendarContract.Events.CONTENT_URI)
            // What is there now: key -> (event id, hash).
            val have = HashMap<String, Pair<Long, String>>()
            cr.query(
                CalendarContract.Events.CONTENT_URI,
                arrayOf(CalendarContract.Events._ID, CalendarContract.Events.SYNC_DATA1, CalendarContract.Events.SYNC_DATA2, CalendarContract.Events.DTSTART),
                "${CalendarContract.Events.CALENDAR_ID} = ? AND ${CalendarContract.Events.DELETED} = 0", arrayOf(cal.toString()), null,
            )?.use { c ->
                while (c.moveToNext()) have[c.getString(1) ?: "id:${c.getLong(0)}"] = Pair(c.getLong(0), (c.getString(2) ?: "") + "|" + c.getLong(3))
            }
            val day = java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.US)
            val utcDay = java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.US).apply { timeZone = java.util.TimeZone.getTimeZone("UTC") }
            val dayTime = java.text.SimpleDateFormat("yyyy-MM-dd HH:mm", java.util.Locale.US)
            var windowStart = Long.MAX_VALUE
            var changed = 0
            val seen = HashSet<String>()
            for (i in 0 until items.length()) {
                val it = items.getJSONObject(i)
                val key = it.optString("key")
                if (key.isEmpty() || !seen.add(key)) continue
                val time = if (it.isNull("time")) "" else it.optString("time")
                val allDay = time.isEmpty()
                val start = if (allDay) utcDay.parse(it.optString("day"))!!.time else dayTime.parse("${it.optString("day")} $time")!!.time
                windowStart = minOf(windowStart, day.parse(it.optString("day"))!!.time)
                val end = if (allDay) start + 86_400_000L else start + it.optInt("minutes", 30) * 60_000L
                val title = (if (it.optBoolean("done")) "✓ " else "") + it.optString("title")
                val hash = "$title|$allDay|$end".hashCode().toString()
                val old = have.remove(key)
                if (old != null && old.second == "$hash|$start") continue
                val v = android.content.ContentValues().apply {
                    put(CalendarContract.Events.CALENDAR_ID, cal)
                    put(CalendarContract.Events.TITLE, title)
                    put(CalendarContract.Events.DESCRIPTION, "From Kwezt. Change it in Kwezt; edits here are replaced.")
                    put(CalendarContract.Events.DTSTART, start)
                    put(CalendarContract.Events.DTEND, end)
                    put(CalendarContract.Events.ALL_DAY, if (allDay) 1 else 0)
                    put(CalendarContract.Events.EVENT_TIMEZONE, if (allDay) "UTC" else java.util.TimeZone.getDefault().id)
                    put(CalendarContract.Events.HAS_ALARM, 0) // Kwezt sends its own reminders
                    put(CalendarContract.Events.SYNC_DATA1, key)
                    put(CalendarContract.Events.SYNC_DATA2, hash)
                }
                if (old == null) cr.insert(eventsUri, v) else cr.update(ContentUris.withAppendedId(eventsUri, old.first), v, null, null)
                changed++
            }
            // Tasks that were deleted, moved out of the window's past or no longer dated.
            for ((_, old) in have) {
                val start = old.second.substringAfterLast('|').toLongOrNull() ?: 0L
                if (items.length() > 0 && start < windowStart) continue // older history stays
                cr.delete(ContentUris.withAppendedId(eventsUri, old.first), null, null)
                changed++
            }
            changed
        } catch (e: Exception) {
            -1
        }
    }

    /** Redraw widgets whenever the phone calendar changes (new event, synced edit). */
    fun watch(context: Context) {
        val js = context.getSystemService(JobScheduler::class.java) ?: return
        if (!active(context)) {
            js.cancel(JOB_ID)
            return
        }
        val job = JobInfo.Builder(JOB_ID, ComponentName(context, CalendarWatchJob::class.java))
            .addTriggerContentUri(JobInfo.TriggerContentUri(CalendarContract.CONTENT_URI, JobInfo.TriggerContentUri.FLAG_NOTIFY_FOR_DESCENDANTS))
            .setTriggerContentUpdateDelay(5_000)
            .setTriggerContentMaxDelay(60_000)
            .build()
        try {
            js.schedule(job)
        } catch (e: Exception) {
            // Some phones limit jobs; the widgets still refresh every 30 minutes.
        }
    }
}

/** Runs shortly after the phone calendar changed: redraws widgets and watches again. */
class CalendarWatchJob : JobService() {
    override fun onStartJob(params: JobParameters?): Boolean {
        KweztWidgets.refreshAll(this)
        PhoneCalendar.watch(this) // content-trigger jobs fire once; schedule the next one
        return false
    }

    override fun onStopJob(params: JobParameters?): Boolean = false
}
