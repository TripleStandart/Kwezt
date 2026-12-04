package io.github.triplestandart.kwezt.android

import android.content.Context
import org.json.JSONObject
import java.io.File

/**
 * The app's current look (More > App look), for native screens such as quick capture, so they
 * match the Godot app. The Godot app writes it with the reusable WidgetBridge addon to
 * filesDir/widgets/app_look.json whenever the look changes. Colours are ARGB ints. Reading is
 * one small file, so quick capture stays well under its 300 ms budget.
 */
data class AppLook(
    val background: Int = 0xFF16141F.toInt(),
    val surface: Int = 0xFF221F2E.toInt(),
    val field: Int = 0xFF1B1926.toInt(),
    val line: Int = 0xFF3A3550.toInt(),
    val accent: Int = 0xFFF2B84B.toInt(),
    val text: Int = 0xFFECE8F5.toInt(),
    val muted: Int = 0xFF9A94AD.toInt(),
    val radiusDp: Float = 12f,
    val fontScale: Float = 1f,
) {
    companion object {
        fun load(context: Context): AppLook {
            val d = AppLook()
            return try {
                val o = JSONObject(File(context.filesDir, "widgets/app_look.json").readText())
                fun c(k: String, def: Int) = o.optLong(k, def.toLong() and 0xFFFFFFFFL).toInt()
                AppLook(
                    background = c("background", d.background),
                    surface = c("surface", d.surface),
                    field = c("field", d.field),
                    line = c("line", d.line),
                    accent = c("accent", d.accent),
                    text = c("text", d.text),
                    muted = c("muted", d.muted),
                    radiusDp = o.optDouble("corner_radius", 12.0).toFloat().coerceIn(0f, 40f),
                    fontScale = (o.optDouble("font_size", 20.0) / 20.0).toFloat().coerceIn(0.7f, 1.5f),
                )
            } catch (e: Exception) {
                d
            }
        }
    }
}
