package io.github.triplestandart.kwezt.android

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.widget.RemoteViews
import android.widget.Toast
import org.json.JSONArray
import java.io.File

/**
 * "Kwezt habits": today's habits with their streaks. Tap a habit that is due today to tick it
 * off right from the home screen: the tick is written to the ledger by the Rust core (the same
 * rules as in the app, Favor included), without opening Kwezt. Tap the title to open Kwezt.
 */
class HabitsWidgetProvider : KweztWidgetProvider() {

    override fun build(context: Context, id: Int, style: WidgetStyle): RemoteViews {
        val habits = KweztWidgets.schedule(context)?.optJSONArray("habits")
        val rows = mutableListOf<KweztWidgets.Row>()
        val ids = mutableListOf<String?>()
        var due = 0
        var done = 0
        if (habits != null) {
            // Due today first (open ones on top), then the others.
            val order = (0 until habits.length()).map { habits.getJSONObject(it) }
                .sortedBy { if (!it.optBoolean("due_today")) 2 else if (it.optBoolean("done_today")) 1 else 0 }
            for (h in order) {
                val isDue = h.optBoolean("due_today")
                val isDone = h.optBoolean("done_today")
                if (isDue) due++
                if (isDone) done++
                val time = if (h.isNull("time")) "" else h.optString("time") + "  "
                val streak = h.optInt("streak", 0)
                val perDay = h.optInt("per_day", 1)
                val reps = h.optInt("reps_today", 0)
                // Several times a day: show the count, e.g. "2/3"; each tap adds one.
                val mark = when { perDay > 1 && isDue -> "$reps/$perDay"; isDone -> "✓"; isDue -> "○"; else -> "·" }
                val tail = if (streak > 0) "   🔥$streak" else ""
                val color = when { isDone -> style.accent; isDue -> style.text; else -> style.muted }
                rows.add(KweztWidgets.Row("$mark  $time${h.optString("title")}$tail", color))
                ids.add(if (isDue && !isDone) h.optString("id") else null)
            }
        }
        if (habits == null) rows.add(KweztWidgets.Row("Open Kwezt once to show your habits here.", style.muted))
        else if (rows.isEmpty()) rows.add(KweztWidgets.Row("No habits yet. Add one under Habits in Kwezt.", style.muted))
        val title = if (due > 0) "Habits  $done/$due today" else "Habits"
        val views = KweztWidgets.listViews(context, id, title, rows, style)
        for ((i, row) in KweztWidgets.ROWS.withIndex()) {
            val hid = ids.getOrNull(i) ?: continue
            val tick = Intent(context, HabitsWidgetProvider::class.java).apply {
                action = ACTION_TICK
                putExtra(EXTRA_ID, hid)
            }
            val pi = PendingIntent.getBroadcast(context, (hid.hashCode() and 0xffff) + 4000, tick,
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
            views.setOnClickPendingIntent(row, pi)
        }
        return views
    }

    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != ACTION_TICK) {
            super.onReceive(context, intent)
            return
        }
        val id = intent.getStringExtra(EXTRA_ID) ?: return
        val pending = goAsync()
        val app = context.applicationContext
        Thread {
            try {
                KweztCore.ensureInit(app)
                val out = org.json.JSONObject(KweztCore.call("finish_task", org.json.JSONObject().put("id", id).toString()))
                if (out.optBoolean("ok")) {
                    val rep = out.optInt("rep", 1)
                    val perDay = out.optInt("per_day", 1)
                    if (!out.optBoolean("already")) markDone(app, id, rep, perDay)
                    KweztWidgets.refreshAll(app)
                    val favor = out.optInt("favor", 0)
                    val text = when {
                        out.optBoolean("already") -> "Already done today: ${out.optString("title")}"
                        perDay > 1 -> "✓ ${out.optString("title")} $rep/$perDay  +$favor Favor"
                        else -> "✓ ${out.optString("title")}  +$favor Favor"
                    }
                    android.os.Handler(android.os.Looper.getMainLooper()).post { Toast.makeText(app, text, Toast.LENGTH_SHORT).show() }
                }
            } catch (e: Throwable) {
                // Without the core (should not happen) the tap just opens nothing; the app still works.
            } finally {
                pending.finish()
            }
        }.start()
    }

    /** Shows the tick at once; the app recomputes everything the next time it opens. */
    private fun markDone(context: Context, id: String, rep: Int, perDay: Int) {
        val schedule = KweztSchedule.read(context) ?: return
        val habits = schedule.optJSONArray("habits") ?: JSONArray()
        for (i in 0 until habits.length()) {
            val h = habits.getJSONObject(i)
            if (h.optString("id") == id && !h.optBoolean("done_today")) {
                h.put("reps_today", rep)
                if (rep >= perDay) {
                    h.put("done_today", true)
                    h.put("streak", h.optInt("streak", 0) + 1)
                }
            }
        }
        val focus = schedule.optJSONArray("focus")
        if (focus != null && rep >= perDay) {
            val kept = JSONArray()
            for (i in 0 until focus.length()) if (focus.getJSONObject(i).optString("id") != id) kept.put(focus.getJSONObject(i))
            schedule.put("focus", kept)
        }
        val tmp = File(context.filesDir, KweztSchedule.FILE + ".tmp")
        tmp.writeText(schedule.toString())
        tmp.renameTo(File(context.filesDir, KweztSchedule.FILE))
    }

    companion object {
        const val ACTION_TICK = "io.github.triplestandart.kwezt.HABIT_TICK"
        const val EXTRA_ID = "habit_id"
    }
}
