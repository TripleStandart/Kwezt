package io.github.triplestandart.kwezt.android

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.widget.RemoteViews
import java.util.Calendar

/** "Kwezt month": this month as a grid; days with open tasks get a dot, today is circled. */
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

        val pad = 12 * s
        val titleH = 26 * s
        val title = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = style.accent; textSize = 15 * s; typeface = Typeface.DEFAULT_BOLD }
        c.drawText(KweztWidgets.niceDay(String.format("%04d-%02d-01", year, mon + 1), "MMMM yyyy"), pad, pad + 15 * s, title)

        val rows = (firstCol + daysIn + 6) / 7
        val cellW = (w - 2 * pad) / 7f
        val headH = 16 * s
        val cellH = (h - pad * 2 - titleH - headH) / rows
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
            if ((open?.optInt(key, 0) ?: 0) > 0 && key >= today) c.drawCircle(cx, top + cellH * 0.85f, 2.2f * s, dot)
        }
        return bmp
    }
}
