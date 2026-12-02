package io.github.triplestandart.kwezt.android

import android.content.Context
import android.widget.RemoteViews
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Locale

/** "Kwezt week": the next seven days, one line each, tasks and phone-calendar events. */
class WeekWidgetProvider : KweztWidgetProvider() {
    override fun build(context: Context, id: Int, style: WidgetStyle): RemoteViews {
        val today = KweztWidgets.kweztToday()
        val rows = mutableListOf<KweztWidgets.Row>()
        val schedule = KweztWidgets.schedule(context)
        val events = KweztWidgets.eventsByDay(context, 7)
        val tasks = HashMap<String, MutableList<Pair<String, String>>>() // day -> (time, title)
        schedule?.optJSONArray("days")?.let { days ->
            for (i in 0 until days.length()) {
                val d = days.getJSONObject(i)
                val entries = d.optJSONArray("entries") ?: continue
                for (j in 0 until entries.length()) {
                    val e = entries.getJSONObject(j)
                    if (e.optBoolean("done")) continue
                    tasks.getOrPut(d.optString("day")) { mutableListOf() }
                        .add((if (e.isNull("time")) "" else e.optString("time")) to e.optString("title"))
                }
            }
        }
        if (schedule == null && events.isEmpty()) {
            rows.add(KweztWidgets.Row("Open Kwezt once to show your week here.", style.muted))
        } else {
            val fmt = SimpleDateFormat("yyyy-MM-dd", Locale.US)
            val cal = Calendar.getInstance().apply { time = fmt.parse(today)!! }
            for (n in 0 until 7) {
                val day = fmt.format(cal.time)
                cal.add(Calendar.DAY_OF_MONTH, 1)
                val list = (tasks[day].orEmpty() + events[day].orEmpty().map { PhoneCalendar.timeText(it) to it.title })
                    .sortedBy { KweztWidgets.timeKey(it.first) }
                    .map { it.second }
                val name = if (day == today) "Today" else KweztWidgets.niceDay(day, "EEE d")
                val evCount = events[day]?.size ?: 0
                val text = when {
                    list.isEmpty() -> "$name  –"
                    list.size <= 2 -> "$name  ${list.joinToString(", ")}"
                    else -> "$name  ${list.take(2).joinToString(", ")} +${list.size - 2}"
                }
                val sb = android.text.SpannableStringBuilder(text)
                if (evCount > 0) {
                    // A small dot in the first event's colour shows the day has calendar events.
                    sb.append("  ●")
                    val c = events[day]!!.first().color or 0xFF000000.toInt()
                    sb.setSpan(android.text.style.ForegroundColorSpan(c), sb.length - 1, sb.length, android.text.Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                }
                rows.add(KweztWidgets.Row(sb, if (list.isEmpty()) style.muted else style.text))
            }
        }
        return KweztWidgets.listViews(context, id, "This week", rows, style)
    }
}
