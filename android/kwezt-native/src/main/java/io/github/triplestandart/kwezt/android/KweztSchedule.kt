package io.github.triplestandart.kwezt.android

import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import org.json.JSONObject
import java.io.File

/**
 * Keeps reminders and the agenda widget working while the app is closed.
 *
 * The journal (Godot + Rust core) writes `schedule.json` every time it refreshes: the next
 * days of the calendar and the reminders of the next 14 days. This object turns the reminders
 * into alarms (one per reminder, replaced on every update) and refreshes the agenda widget.
 * After a reboot [ReminderReceiver] calls [reschedule] with the saved file.
 */
object KweztSchedule {
    const val FILE = "schedule.json"
    const val CHANNEL = "kwezt_reminders"
    const val ACTION_FIRE = "io.github.triplestandart.kwezt.REMINDER"
    const val EXTRA_TITLE = "title"
    const val EXTRA_BODY = "body"
    const val EXTRA_KEY = "key"
    private const val SCHEDULED = "scheduled_alarms.json"

    fun read(context: Context): JSONObject? {
        val f = File(context.filesDir, FILE)
        if (!f.exists()) return null
        return try { JSONObject(f.readText()) } catch (e: Exception) { null }
    }

    /** Saves a new schedule from the journal, re-arms the alarms and refreshes widgets. */
    fun update(context: Context, json: String) {
        val obj = try { JSONObject(json) } catch (e: Exception) { return }
        val tmp = File(context.filesDir, "$FILE.tmp")
        tmp.writeText(obj.toString())
        tmp.renameTo(File(context.filesDir, FILE))
        reschedule(context)
        KweztWidgets.refreshAll(context)
        // Phone calendar writes can take a moment; never on the caller's thread.
        if (PhoneCalendar.writeEnabled(context)) Thread { PhoneCalendar.mirror(context) }.start()
    }

    /** Can reminders arrive on time? {"notifications":bool,"exact":bool,"next":{title,fire_ms}|null} */
    fun status(context: Context): JSONObject {
        val am = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        val notifications = nm.areNotificationsEnabled() && (Build.VERSION.SDK_INT < 33 ||
            context.checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) == android.content.pm.PackageManager.PERMISSION_GRANTED)
        val exact = Build.VERSION.SDK_INT < 31 || am.canScheduleExactAlarms()
        val now = System.currentTimeMillis()
        var next: JSONObject? = null
        val list = read(context)?.optJSONArray("reminders")
        if (list != null) {
            for (i in 0 until list.length()) {
                val r = list.getJSONObject(i)
                val ms = localMs(r.optString("fire_local")) ?: r.optLong("fire_ms")
                if (ms > now && (next == null || ms < next.optLong("fire_ms"))) next = JSONObject(r.toString()).put("fire_ms", ms)
            }
        }
        return JSONObject().apply {
            put("notifications", notifications)
            put("exact", exact)
            put("next", next ?: JSONObject.NULL)
        }
    }

    /** A test reminder in [seconds] seconds, sent the same way as real ones. */
    fun test(context: Context, seconds: Int) {
        ensureChannel(context)
        val am = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val at = System.currentTimeMillis() + seconds.coerceIn(1, 3600) * 1000L
        val pi = pending(context, "kwezt-test", "Kwezt test reminder", "Reminders work. Real ones look like this.")
        if (Build.VERSION.SDK_INT < 31 || am.canScheduleExactAlarms()) am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)
        else am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)
    }

    /** Cancels the alarms set last time and sets one for every future reminder in the file. */
    fun reschedule(context: Context) {
        val am = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val old = File(context.filesDir, SCHEDULED)
        if (old.exists()) {
            try {
                val keys = org.json.JSONArray(old.readText())
                for (i in 0 until keys.length()) am.cancel(pending(context, keys.getString(i), "", ""))
            } catch (e: Exception) { /* a damaged list only means some alarms fire twice */ }
        }
        val schedule = read(context) ?: return
        val list = schedule.optJSONArray("reminders") ?: return
        val now = System.currentTimeMillis()
        val armed = org.json.JSONArray()
        val exact = Build.VERSION.SDK_INT < 31 || am.canScheduleExactAlarms()
        for (i in 0 until list.length()) {
            val r = list.getJSONObject(i)
            val at = localMs(r.optString("fire_local")) ?: r.optLong("fire_ms", 0)
            if (at <= now) continue
            val key = r.optString("key")
            val pi = pending(context, key, r.optString("title"), r.optString("body"))
            if (exact) {
                am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)
            } else {
                // Without the exact-alarm permission Android may delay this by a few minutes.
                am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)
            }
            armed.put(key)
        }
        old.writeText(armed.toString())
    }

    /** "yyyy-MM-dd HH:mm" in this phone's time zone -> epoch ms (null when missing or bad). */
    private fun localMs(text: String): Long? = try {
        if (text.isEmpty()) null else java.text.SimpleDateFormat("yyyy-MM-dd HH:mm", java.util.Locale.US).parse(text)?.time
    } catch (e: Exception) {
        null
    }

    private fun pending(context: Context, key: String, title: String, body: String): PendingIntent {
        val intent = Intent(context, ReminderReceiver::class.java).apply {
            action = ACTION_FIRE
            putExtra(EXTRA_KEY, key)
            putExtra(EXTRA_TITLE, title)
            putExtra(EXTRA_BODY, body)
        }
        return PendingIntent.getBroadcast(
            context, key.hashCode(), intent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
    }

    fun ensureChannel(context: Context) {
        if (Build.VERSION.SDK_INT < 26) return
        val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (nm.getNotificationChannel(CHANNEL) == null) {
            nm.createNotificationChannel(
                NotificationChannel(CHANNEL, context.getString(R.string.kwezt_reminder_channel), NotificationManager.IMPORTANCE_HIGH)
            )
        }
    }

    /** Opens the journal (the app's launcher activity). */
    fun openAppIntent(context: Context, requestCode: Int): PendingIntent? {
        val launch = context.packageManager.getLaunchIntentForPackage(context.packageName) ?: return null
        launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED)
        return PendingIntent.getActivity(context, requestCode, launch, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }
}
