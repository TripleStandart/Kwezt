package io.github.triplestandart.kwezt.android

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.widget.RemoteViews
import java.util.Calendar

/** "Kwezt month": this month as a grid; days with open tasks get a dot (phone-calendar events a dot in their colour), today is circled. */
class MonthWidgetProvider : KweztWidgetProvider() {
    override fun build(context: Context, id: Int, style: WidgetStyle): RemoteViews {
        val views = RemoteViews(context.packageName, R.layout.kwezt_widget_image)
        val (wDp, hDp) = WidgetStyle.sizeDp(context, id, 250, 250)
        views.setImageViewBitmap(R.id.kwezt_image, draw(context, wDp, hDp, style))
        KweztSchedule.openAppIntent(context, 20 + id % 1000)?.let { views.setOnClickPendingIntent(R.id.kwezt_root, it) }
        return views
    }

    private fun draw(context: Context, wDp: Int, hDp: Int, style: WidgetStyle): Bitmap {
        val s = WidgetStyle.scale(context)
        val w = (wDp * s).toInt().coerceIn(100, 1600)
        val h = (hDp * s).toInt().coerceIn(100, 1600)
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val c = Canvas(bmp)
        style.drawCard(c, w.toFloat(), h.toFloat(), s)

        val today = KweztWidgets.kweztToday()
        val month = KweztWidgets.schedule(context)?.optJSONObject("month")
        val open = month?.optJSONObject("open")
        val cal = Calendar.getInstance().apply {
            add(Calendar.HOUR_OF_DAY, -4)
            set(Calendar.DAY_OF_MONTH, 1)
        }
        val year = cal.get(Calendar.YEAR)
        val mon = cal.get(Calendar.MONTH)
        val daysIn = cal.getActualMaximum(Calendar.DAY_OF_MONTH)
        val firstCol = (cal.get(Calendar.DAY_OF_WEEK) + 5) % 7 // Monday = 0

        // Phone-calendar events this month (read-only), as day -> first event colour.
        val evDays = HashMap<String, Int>()
        if (PhoneCalendar.active(context)) {
            val from = (cal.clone() as Calendar).apply { set(Calendar.HOUR_OF_DAY, 0); set(Calendar.MINUTE, 0); add(Calendar.DAY_OF_MONTH, -1) }
            val to = (from.clone() as Calendar).apply { add(Calendar.DAY_OF_MONTH, daysIn + 2) }
            for (e in PhoneCalendar.events(context, from.timeInMillis, to.timeInMillis)) {
                for (d in PhoneCalendar.days(e)) evDays.putIfAbsent(d, e.color or 0xFF000000.toInt())
            }
        }

        val pad = 12 * s
        val titleH = 26 * s
        val title = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = style.accent; textSize = 15 * s; typeface = Typeface.DEFAULT_BOLD }
        c.drawText(KweztWidgets.niceDay(String.format("%04d-%02d-01", year, mon + 1), "MMMM yyyy"), pad, pad + 15 * s, title)

        val rows = (firstCol + daysIn + 6) / 7
        val cellW = (w - 2 * pad) / 7f
        val headH = 16 * s
        // A tall widget gets today's list under the grid (a small overview); a square one is all grid.
        val gridMax = (w - 2 * pad) * 0.9f + titleH + headH
        val listH = if (h - pad * 2 > gridMax + 60 * s) (h - pad * 2 - gridMax) else 0f
        val cellH = (h - pad * 2 - titleH - headH - listH) / rows
        val head = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = style.muted; textSize = 10 * s; textAlign = Paint.Align.CENTER }
        val names = arrayOf("M", "T", "W", "T", "F", "S", "S")
        for (i in 0..6) c.drawText(names[i], pad + cellW * (i + 0.5f), pad + titleH + 11 * s, head)

        val num = Paint(Paint.ANTI_ALIAS_FLAG).apply { textSize = (minOf(cellH, cellW) * 0.42f).coerceAtMost(16 * s); textAlign = Paint.Align.CENTER }
        val dot = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = style.accent }
        val ring = Paint(Paint.ANTI_ALIAS_FLAG).apply { this.style = Paint.Style.STROKE; strokeWidth = 1.5f * s; color = style.accent }
        for (d in 1..daysIn) {
            val idx = firstCol + d - 1
            val cx = pad + cellW * (idx % 7 + 0.5f)
            val top = pad + titleH + headH + cellH * (idx / 7)
            val cy = top + cellH * 0.45f
            val key = String.format("%04d-%02d-%02d", year, mon + 1, d)
            val isToday = key == today
            num.color = if (key < today) style.muted else style.text
            num.typeface = if (isToday) Typeface.DEFAULT_BOLD else Typeface.DEFAULT
            c.drawText(d.toString(), cx, cy + num.textSize * 0.35f, num)
            if (isToday) c.drawCircle(cx, cy, minOf(cellW, cellH) * 0.38f, ring)
            // Kwezt tasks: accent dot. Phone calendar: a dot in the calendar colour beside it.
            val hasTask = (open?.optInt(key, 0) ?: 0) > 0 && key >= today
            val evColor = evDays[key]
            val dy = top + cellH * 0.85f
            when {
                hasTask && evColor != null -> {
                    c.drawCircle(cx - 3.5f * s, dy, 2.2f * s, dot)
                    c.drawCircle(cx + 3.5f * s, dy, 2.2f * s, Paint(Paint.ANTI_ALIAS_FLAG).apply { color = evColor })
                }
                hasTask -> c.drawCircle(cx, dy, 2.2f * s, dot)
                evColor != null -> c.drawCircle(cx, dy, 2.2f * s, Paint(Paint.ANTI_ALIAS_FLAG).apply { color = evColor })
            }
        }
        if (listH > 0) drawTodayList(context, c, style, s, pad, h - pad - listH + 8 * s, w - 2 * pad, listH - 8 * s, today)
        return bmp
    }

    /** Today's open tasks and calendar events, by time, under the grid of a tall month widget. */
    private fun drawTodayList(context: Context, c: Canvas, style: WidgetStyle, s: Float, x: Float, y: Float, width: Float, height: Float, today: String) {
        val items = mutableListOf<Triple<String, String, Int?>>() // sort key, text, event colour
        KweztWidgets.schedule(context)?.optJSONArray("days")?.let { days ->
            for (i in 0 until days.length()) {
                val d = days.getJSONObject(i)
                if (d.optString("day") != today) continue
                val entries = d.optJSONArray("entries") ?: continue
                for (j in 0 until entries.length()) {
                    val e = entries.getJSONObject(j)
                    if (e.optBoolean("done")) continue
                    val t = if (e.isNull("time")) "" else e.optString("time")
                    items.add(Triple(if (t.isEmpty()) "0" else "1$t", (if (t.isEmpty()) "" else "$t  ") + e.optString("title"), null))
                }
            }
        }
        for (e in KweztWidgets.eventsByDay(context, 1)[today].orEmpty()) {
            val t = PhoneCalendar.timeText(e)
            items.add(Triple(if (t.isEmpty()) "" else "1$t", (if (t.isEmpty()) "" else "$t  ") + e.title, e.color or 0xFF000000.toInt()))
        }
        items.sortBy { it.first }
        val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = style.muted; strokeWidth = 1f * s }
        c.drawLine(x, y, x + width, y, line)
        val head = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = style.accent; textSize = 12 * s; typeface = Typeface.DEFAULT_BOLD }
        c.drawText("Today", x, y + 18 * s, head)
        val text = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = style.text; textSize = 13 * s }
        val rowH = 19 * s
        val fits = ((height - 26 * s) / rowH).toInt().coerceAtLeast(0)
        if (items.isEmpty()) {
            text.color = style.muted
            c.drawText("Nothing left today ✓", x, y + 26 * s + 13 * s, text)
            return
        }
        for ((i, it) in items.take(fits).withIndex()) {
            val ty = y + 26 * s + rowH * i + 13 * s
            var tx = x
            if (it.third != null) {
                c.drawCircle(x + 4 * s, ty - 4.5f * s, 3.5f * s, Paint(Paint.ANTI_ALIAS_FLAG).apply { color = it.third!! })
                tx += 13 * s
            }
            val shown = android.text.TextUtils.ellipsize(it.second, android.text.TextPaint(text), width - (tx - x), android.text.TextUtils.TruncateAt.END)
            c.drawText(shown.toString(), tx, ty, text)
        }
    }
}
