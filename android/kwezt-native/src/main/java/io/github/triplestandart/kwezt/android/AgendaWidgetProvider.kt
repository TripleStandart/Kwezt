package io.github.triplestandart.kwezt.android

import android.content.Context
import android.widget.RemoteViews

/** "Kwezt today": today's open tasks (timed ones first), then the next days. */
class AgendaWidgetProvider : KweztWidgetProvider() {
    override fun build(context: Context, id: Int, style: WidgetStyle): RemoteViews {
        val today = KweztWidgets.kweztToday()
        val rows = mutableListOf<KweztWidgets.Row>()
        val schedule = KweztWidgets.schedule(context)
        var todayOpen = 0
        val days = schedule?.optJSONArray("days")
        if (days != null) {
            for (i in 0 until days.length()) {
                val d = days.getJSONObject(i)
                val day = d.optString("day")
                if (day < today) continue
                val entries = d.optJSONArray("entries") ?: continue
                for (j in 0 until entries.length()) {
                    val e = entries.getJSONObject(j)
                    if (e.optBoolean("done")) continue
                    val time = if (e.isNull("time")) "" else e.optString("time") + "  "
                    if (day == today) {
                        todayOpen++
                        rows.add(KweztWidgets.Row(time + e.optString("title"), style.text))
                    } else {
                        rows.add(KweztWidgets.Row(KweztWidgets.niceDay(day, "EEE") + "  " + time + e.optString("title"), style.muted))
                    }
                }
            }
        }
        when {
            schedule == null -> rows.add(KweztWidgets.Row("Open Kwezt once to show your tasks here.", style.muted))
            todayOpen == 0 -> rows.add(0, KweztWidgets.Row("Nothing left today ✓", style.accent))
        }
        return KweztWidgets.listViews(context, id, "Today · " + KweztWidgets.niceDay(today), rows, style)
    }
}
