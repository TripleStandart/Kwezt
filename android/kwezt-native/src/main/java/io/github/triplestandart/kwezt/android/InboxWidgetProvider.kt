package io.github.triplestandart.kwezt.android

import android.content.Context
import android.widget.RemoteViews

/** "Kwezt inbox": quick captures waiting to become tasks. Tap to capture another. */
class InboxWidgetProvider : KweztWidgetProvider() {
    override fun build(context: Context, id: Int, style: WidgetStyle): RemoteViews {
        val texts = KweztWidgets.inboxTexts(context)
        val rows = mutableListOf<KweztWidgets.Row>()
        if (texts.isEmpty()) {
            rows.add(KweztWidgets.Row("Empty. Tap to capture a task.", style.muted))
        } else {
            for (t in texts.asReversed()) rows.add(KweztWidgets.Row("• $t", style.text))
            rows.add(KweztWidgets.Row("Open Kwezt to turn these into tasks.", style.muted))
        }
        val title = if (texts.isEmpty()) "Inbox" else "Inbox · ${texts.size}"
        val views = KweztWidgets.listViews(context, id, title, rows, style)
        views.setOnClickPendingIntent(R.id.kwezt_root, KweztWidgets.openCapture(context, "inbox_widget", 7))
        return views
    }
}
