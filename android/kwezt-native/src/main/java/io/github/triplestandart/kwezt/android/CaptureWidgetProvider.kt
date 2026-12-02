package io.github.triplestandart.kwezt.android

import android.content.Context
import android.widget.RemoteViews

/**
 * Home-screen widget "Kwezt quick capture": a bar that opens [CaptureActivity] when tapped.
 * The bar is a fixed 48 dp high and centred in its cell, whatever the launcher's cell size.
 * Nothing runs at tap time (Android launches the activity straight from the widget),
 * so CaptureActivity measures from process start or screen open instead of the tap.
 */
class CaptureWidgetProvider : KweztWidgetProvider() {
    override fun build(context: Context, id: Int, style: WidgetStyle): RemoteViews {
        val views = RemoteViews(context.packageName, R.layout.kwezt_widget_capture)
        val (w, _) = WidgetStyle.sizeDp(context, id, 250, 48)
        // A pill: rounding is capped at half the bar height by drawCard.
        views.setImageViewBitmap(R.id.kwezt_bg, style.backgroundBitmap(context, w, 48))
        views.setTextColor(R.id.kwezt_capture_hint, style.text)
        views.setTextColor(R.id.kwezt_capture_plus, style.accent)
        views.setOnClickPendingIntent(R.id.kwezt_widget_root, KweztWidgets.openCapture(context, "widget", 1))
        return views
    }
}
