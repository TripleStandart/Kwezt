package io.github.triplestandart.kwezt.android

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.view.View
import android.widget.RemoteViews
import org.json.JSONObject
import java.io.File
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Locale

/** Shared helpers for all Kwezt home-screen widgets. */
object KweztWidgets {
    val ROWS = intArrayOf(
        R.id.kwezt_row1, R.id.kwezt_row2, R.id.kwezt_row3, R.id.kwezt_row4,
        R.id.kwezt_row5, R.id.kwezt_row6, R.id.kwezt_row7
    )

    private val providers = listOf(
        CaptureWidgetProvider::class.java, AgendaWidgetProvider::class.java, UpNextWidgetProvider::class.java,
        WeekWidgetProvider::class.java, MonthWidgetProvider::class.java, InboxWidgetProvider::class.java,
    )

    /** Redraws every Kwezt widget on the home screen (new schedule, new look, new capture). */
    fun refreshAll(context: Context) {
        val manager = AppWidgetManager.getInstance(context)
        for (p in providers) {
            val ids = manager.getAppWidgetIds(ComponentName(context, p))
            if (ids.isEmpty()) continue
            val intent = Intent(context, p).apply {
                action = AppWidgetManager.ACTION_APPWIDGET_UPDATE
                putExtra(AppWidgetManager.EXTRA_APPWIDGET_IDS, ids)
            }
            context.sendBroadcast(intent)
        }
    }

    fun kweztToday(): String {
        val c = Calendar.getInstance()
        c.add(Calendar.HOUR_OF_DAY, -4)
        return SimpleDateFormat("yyyy-MM-dd", Locale.US).format(c.time)
    }

    fun niceDay(day: String, pattern: String = "EEE d MMM"): String = try {
        val d = SimpleDateFormat("yyyy-MM-dd", Locale.US).parse(day)
        SimpleDateFormat(pattern, Locale.getDefault()).format(d!!)
    } catch (e: Exception) { day }

    fun openCapture(context: Context, source: String, requestCode: Int): PendingIntent {
        val intent = Intent(context, CaptureActivity::class.java).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            putExtra(CaptureActivity.EXTRA_SOURCE, source)
        }
        return PendingIntent.getActivity(context, requestCode, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }

    data class Row(val text: String, val color: Int)

    /** Fills the shared list layout: background, title, up to seven rows. */
    fun listViews(context: Context, id: Int, title: String, rows: List<Row>, style: WidgetStyle): RemoteViews {
        val views = RemoteViews(context.packageName, R.layout.kwezt_widget_list)
        val (w, h) = WidgetStyle.sizeDp(context, id, 250, 180)
        views.setImageViewBitmap(R.id.kwezt_bg, style.backgroundBitmap(context, w, h))
        views.setTextViewText(R.id.kwezt_title, title)
        views.setTextColor(R.id.kwezt_title, style.accent)
        // Roughly 22 dp per row after the title; show only what fits.
        val fits = ((h - 48) / 22).coerceIn(1, ROWS.size)
        for ((i, row) in ROWS.withIndex()) {
            if (i < rows.size && i < fits) {
                views.setTextViewText(row, rows[i].text)
                views.setTextColor(row, rows[i].color)
                views.setViewVisibility(row, View.VISIBLE)
            } else {
                views.setViewVisibility(row, View.GONE)
            }
        }
        KweztSchedule.openAppIntent(context, 10 + id % 1000)?.let { views.setOnClickPendingIntent(R.id.kwezt_root, it) }
        return views
    }

    fun schedule(context: Context): JSONObject? = KweztSchedule.read(context)

    fun inboxTexts(context: Context): List<String> {
        val f = File(context.filesDir, KweztStore.INBOX)
        if (!f.exists()) return emptyList()
        return f.readLines().mapNotNull { line ->
            try { JSONObject(line).optString("text").takeIf { it.isNotBlank() } } catch (e: Exception) { null }
        }
    }
}

/** Base class: redraw on update and whenever the user resizes the widget. */
abstract class KweztWidgetProvider : AppWidgetProvider() {
    abstract fun build(context: Context, id: Int, style: WidgetStyle): RemoteViews

    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        val style = WidgetStyle.load(context)
        for (id in ids) manager.updateAppWidget(id, build(context, id, style))
    }

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, newOptions: Bundle?) {
        manager.updateAppWidget(id, build(context, id, WidgetStyle.load(context)))
    }
}
