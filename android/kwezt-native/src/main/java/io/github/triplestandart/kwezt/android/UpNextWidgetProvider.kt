package io.github.triplestandart.kwezt.android

import android.content.Context
import android.widget.RemoteViews

/**
 * "Kwezt up next": what to do now, most urgent first: overdue, then today's tasks and the
 * phone-calendar events still ahead today (by time), then important, then the next days.
 */
class UpNextWidgetProvider : KweztWidgetProvider() {
    private data class Item(val rank: Int, val key: String, val row: KweztWidgets.Row)

    override fun build(context: Context, id: Int, style: WidgetStyle): RemoteViews {
        val today = KweztWidgets.kweztToday()
        val focus = KweztWidgets.schedule(context)?.optJSONArray("focus")
        val items = mutableListOf<Item>()
        if (focus != null) {
            for (i in 0 until focus.length()) {
                val f = focus.getJSONObject(i)
                val urgency = f.optString("urgency")
                if (urgency == "later") continue
                val day = if (f.isNull("day")) "" else f.optString("day")
                val time = if (f.isNull("time")) "" else f.optString("time")
                val label = when (urgency) {
                    "overdue" -> "Overdue"
                    "today" -> if (time.isNotEmpty()) time else "Today"
                    "important" -> if (day.isEmpty()) "!" + f.optInt("priority", 1) else if (day > today) "Tomorrow" else "Today"
                    else -> KweztWidgets.niceDay(day, "EEE")
                }
                val color = when (urgency) {
                    "overdue" -> style.urgent
                    "today", "important" -> style.text
                    else -> style.muted
                }
                val rank = when (urgency) { "overdue" -> 0; "today" -> 1; "important" -> 2; else -> 3 }
                // Inside "today": timed things by time, untimed after them (focus order kept).
                val key = if (rank == 1) (if (time.isEmpty()) "99:99" else time) + String.format("%04d", i) else String.format("%04d", i)
                items.add(Item(rank, key, KweztWidgets.Row("$label  ${f.optString("title")}", color)))
            }
        }
        val now = System.currentTimeMillis()
        for (e in KweztWidgets.eventsByDay(context, 1)[today].orEmpty()) {
            if (e.end <= now) continue
            val time = PhoneCalendar.timeText(e)
            val key = (if (time.isEmpty()) "99:98" else time) + "e"
            items.add(Item(1, key, KweztWidgets.eventRow(e, "", style.text)))
        }
        items.sortWith(compareBy({ it.rank }, { it.key }))
        val rows = items.map { it.row }.toMutableList()
        if (focus == null && rows.isEmpty()) rows.add(KweztWidgets.Row("Open Kwezt once to show your tasks here.", style.muted))
        else if (rows.isEmpty()) rows.add(KweztWidgets.Row("All clear. Nothing urgent ✓", style.accent))
        return KweztWidgets.listViews(context, id, "Up next", rows, style)
    }
}
