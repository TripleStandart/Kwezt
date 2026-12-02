package io.github.triplestandart.kwezt.android

import android.content.Context
import android.widget.RemoteViews

/** "Kwezt up next": what to do now, most urgent first (overdue, today, important, soon). */
class UpNextWidgetProvider : KweztWidgetProvider() {
    override fun build(context: Context, id: Int, style: WidgetStyle): RemoteViews {
        val rows = mutableListOf<KweztWidgets.Row>()
        val today = KweztWidgets.kweztToday()
        val focus = KweztWidgets.schedule(context)?.optJSONArray("focus")
        if (focus == null) {
            rows.add(KweztWidgets.Row("Open Kwezt once to show your tasks here.", style.muted))
        } else {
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
                rows.add(KweztWidgets.Row("$label  ${f.optString("title")}", color))
            }
            if (rows.isEmpty()) rows.add(KweztWidgets.Row("All clear. Nothing urgent ✓", style.accent))
        }
        return KweztWidgets.listViews(context, id, "Up next", rows, style)
    }
}
