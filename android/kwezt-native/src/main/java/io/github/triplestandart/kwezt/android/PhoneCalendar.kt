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
 * shown next to Kwezt tasks. Strictly read-only: Kwezt never writes to the phone calendar.
 * Off until the person switches it on in the app (and grants the calendar permission).
 *
 * Settings live in calendar.json in the app's files folder (this phone only, never synced):
 * {"enabled": true, "hidden": [3, 7]}  (hidden = calendar ids the person switched off)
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
        val out = mutableListOf<Event>()
        try {
            context.contentResolver.query(
                builder.build(), projection, "${CalendarContract.Instances.VISIBLE} = 1", null,
                "${CalendarContract.Instances.BEGIN} ASC",
            )?.use { c ->
                while (c.moveToNext()) {
                    if (c.getLong(7) in hide) continue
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
