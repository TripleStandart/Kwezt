package io.github.triplestandart.kwezt.android

import android.appwidget.AppWidgetManager
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import org.json.JSONObject
import java.io.File

/**
 * The look of every Kwezt widget, set in the app (More > Widget look): colours, corner
 * rounding and border width (dp, 0 = none; older files only have "border": true/false).
 * Saved as widget_style.json. Colours are ARGB ints.
 *
 * RemoteViews cannot change a corner radius at run time on older Android versions, so the
 * background is drawn into a bitmap at the widget's real size and shown in an ImageView.
 */
data class WidgetStyle(
    val background: Int = 0xF0221F2E.toInt(),
    val text: Int = 0xFFECE8F5.toInt(),
    val muted: Int = 0xFF9A94AD.toInt(),
    val accent: Int = 0xFFF2B84B.toInt(),
    val urgent: Int = 0xFFFF7A7A.toInt(),
    val radiusDp: Float = 20f,
    val borderDp: Float = 1f,
) {
    companion object {
        const val FILE = "widget_style.json"

        fun load(context: Context): WidgetStyle {
            val f = File(context.filesDir, FILE)
            if (!f.exists()) return WidgetStyle()
            return try {
                val o = JSONObject(f.readText())
                val d = WidgetStyle()
                WidgetStyle(
                    background = o.optLong("background", d.background.toLong() and 0xFFFFFFFFL).toInt(),
                    text = o.optLong("text", d.text.toLong() and 0xFFFFFFFFL).toInt(),
                    muted = o.optLong("muted", d.muted.toLong() and 0xFFFFFFFFL).toInt(),
                    accent = o.optLong("accent", d.accent.toLong() and 0xFFFFFFFFL).toInt(),
                    urgent = o.optLong("urgent", d.urgent.toLong() and 0xFFFFFFFFL).toInt(),
                    radiusDp = o.optDouble("radius", d.radiusDp.toDouble()).toFloat().coerceIn(0f, 48f),
                    borderDp = if (o.has("border_width")) {
                        o.optDouble("border_width", 1.0).toFloat().coerceIn(0f, 8f)
                    } else if (o.optBoolean("border", true)) 1f else 0f,
                )
            } catch (e: Exception) {
                WidgetStyle()
            }
        }

        fun save(context: Context, json: String) {
            JSONObject(json) // refuse anything that is not JSON
            File(context.filesDir, FILE).writeText(json)
        }

        /** The widget's current size in dp (portrait width, landscape height are good enough). */
        fun sizeDp(context: Context, id: Int, defaultW: Int, defaultH: Int): Pair<Int, Int> {
            val o = AppWidgetManager.getInstance(context).getAppWidgetOptions(id)
            val w = o.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 0).takeIf { it > 0 } ?: defaultW
            val h = o.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT, 0).takeIf { it > 0 } ?: defaultH
            return Pair(w, h)
        }

        /** Pixels per dp, capped so bitmaps stay well under the RemoteViews size limit. */
        fun scale(context: Context): Float = context.resources.displayMetrics.density.coerceAtMost(2.5f)
    }

    /** A rounded background of [wDp] x [hDp]. */
    fun backgroundBitmap(context: Context, wDp: Int, hDp: Int): Bitmap {
        val s = scale(context)
        val w = (wDp * s).toInt().coerceIn(8, 1600)
        val h = (hDp * s).toInt().coerceIn(8, 1600)
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val c = Canvas(bmp)
        drawCard(c, w.toFloat(), h.toFloat(), s)
        return bmp
    }

    fun drawCard(c: Canvas, w: Float, h: Float, s: Float) {
        val r = (radiusDp * s).coerceAtMost(minOf(w, h) / 2f)
        val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = background }
        val bw = borderDp * s
        val half = maxOf(bw, s) / 2f
        c.drawRoundRect(RectF(half, half, w - half, h - half), r, r, fill)
        if (borderDp > 0f) {
            val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                style = Paint.Style.STROKE
                strokeWidth = bw
                color = (accent and 0x00FFFFFF) or (0x55 shl 24)
            }
            c.drawRoundRect(RectF(half, half, w - half, h - half), r, r, stroke)
        }
    }
}
