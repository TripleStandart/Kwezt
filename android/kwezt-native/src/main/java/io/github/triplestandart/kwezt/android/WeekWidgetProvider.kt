package io.github.triplestandart.kwezt.android

import android.content.Context
import android.widget.RemoteViews

/** "Kwezt week": the next seven days, one line each. */
class WeekWidgetProvider : KweztWidgetProvider() {
    override fun build(context: Context, id: Int, style: WidgetStyle): RemoteViews {
        val today = KweztWidgets.kweztToday()
        val rows = mutableListOf<KweztWidgets.Row>()
        val days = KweztWidgets.schedule(context)?.optJSONArray("days")
        if (days == null) {
            rows.add(KweztWidgets.Row("Open Kwezt once to show your week here.", style.muted))
        } else {
            for (i in 0 until days.length()) {
                val d = days.getJSONObject(i)
                val day = d.optString("day")
                if (day < today) continue
                val entries = d.optJSONArray("entries")
                val open = mutableListOf<String>()
                if (entries != null) {
                    for (j in 0 until entries.length()) {
                        val e = entries.getJSONObject(j)
                        if (!e.optBoolean("done")) open.add(e.optString("title"))
                    }
                }
                val name = if (day == today) "Today" else KweztWidgets.niceDay(day, "EEE d")
                val text = when {
                    open.isEmpty() -> "$name  –"
                    open.size <= 2 -> "$name  ${open.joinToString(", ")}"
                    else -> "$name  ${open.take(2).joinToString(", ")} +${open.size - 2}"
                }
                rows.add(KweztWidgets.Row(text, if (day == today) style.text else if (open.isEmpty()) style.muted else style.text))
            }
        }
        return KweztWidgets.listViews(context, id, "This week", rows, style)
    }
}
