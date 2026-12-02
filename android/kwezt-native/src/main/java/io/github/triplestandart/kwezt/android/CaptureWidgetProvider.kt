package io.github.triplestandart.kwezt.android

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.Context
import android.content.Intent
import android.widget.RemoteViews

/**
 * Home-screen widget "Kwezt quick capture": a bar that opens [CaptureActivity] when tapped.
 * Nothing runs at tap time (Android launches the activity straight from the widget),
 * so CaptureActivity measures from process start or screen open instead of the tap.
 */
class CaptureWidgetProvider : AppWidgetProvider() {

    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        val intent = Intent(context, CaptureActivity::class.java).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            putExtra(CaptureActivity.EXTRA_SOURCE, "widget")
        }
        val pending = PendingIntent.getActivity(
            context, 1, intent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        for (id in ids) {
            val views = RemoteViews(context.packageName, R.layout.kwezt_widget_capture)
            views.setOnClickPendingIntent(R.id.kwezt_widget_root, pending)
            manager.updateAppWidget(id, views)
        }
    }
}
