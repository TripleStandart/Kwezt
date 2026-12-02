package io.github.triplestandart.kwezt.android

import android.content.Context
import android.widget.RemoteViews

/**
 * "Kwezt today": today's open tasks and phone-calendar events in time order (all-day first),
 * then the next days. Calendar events have a dot in their calendar's colour.
 */
class AgendaWidgetProvider : KweztWidgetProvider() {
    private data class Item(val day: String, val time: String, val row: (Boolean) -> KweztWidgets.Row)

    override fun build(context: Context, id: Int, style: WidgetStyle): RemoteViews {
        val today = KweztWidgets.kweztToday()
        val schedule = KweztWidgets.schedule(context)
        val events = KweztWidgets.eventsByDay(context, 7)
        val items = mutableListOf<Item>()
        val days = schedule?.optJSONArray("days")
        val dayNames = sortedSetOf<String>()
        if (days != null) {
            for (i in 0 until days.length()) {
                val d = days.getJSONObject(i)
                val day = d.optString("day")
                if (day < today) continue
                dayNames.add(day)
                val entries = d.optJSONArray("entries") ?: continue
                for (j in 0 until entries.length()) {
                    val e = entries.getJSONObject(j)
                    if (e.optBoolean("done")) continue
                    val time = if (e.isNull("time")) "" else e.optString("time")
                    val title = e.optString("title")
                    items.add(Item(day, time) { isToday ->
                        val prefix = if (isToday) "" else KweztWidgets.niceDay(day, "EEE") + "  "
                        val t = if (time.isEmpty()) "" else "$time  "
                        KweztWidgets.Row(prefix + t + title, if (isToday) style.text else style.muted)
                    })
                }
            }
        }
        for ((day, list) in events) {
            if (day < today || (dayNames.isNotEmpty() && day > dayNames.last())) continue
            for (e in list) {
                items.add(Item(day, PhoneCalendar.timeText(e)) { isToday ->
                    val prefix = if (isToday) "" else KweztWidgets.niceDay(day, "EEE") + "  "
                    KweztWidgets.eventRow(e, prefix, if (isToday) style.text else style.muted)
                })
            }
        }
        items.sortWith(compareBy({ it.day }, { KweztWidgets.timeKey(it.time) }))
        val rows = items.map { it.row(it.day == today) }.toMutableList()
        val todayCount = items.count { it.day == today }
        when {
            schedule == null && events.isEmpty() -> rows.add(KweztWidgets.Row("Open Kwezt once to show your tasks here.", style.muted))
            todayCount == 0 -> rows.add(0, KweztWidgets.Row("Nothing left today ✓", style.accent))
        }
        return KweztWidgets.listViews(context, id, "Today · " + KweztWidgets.niceDay(today), rows, style)
    }
}
