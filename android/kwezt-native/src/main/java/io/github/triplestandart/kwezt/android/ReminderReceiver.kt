package io.github.triplestandart.kwezt.android

import android.app.Notification
import android.app.NotificationManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build

/**
 * Shows a reminder when its alarm fires, and re-arms all alarms after a reboot or an app
 * update (Android forgets alarms then). Runs in the small ":capture" process, never Godot.
 */
class ReminderReceiver : BroadcastReceiver() {

    override fun onReceive(context: Context, intent: Intent) {
        when (intent.action) {
            KweztSchedule.ACTION_FIRE -> show(context, intent)
            Intent.ACTION_BOOT_COMPLETED, Intent.ACTION_MY_PACKAGE_REPLACED,
            "android.app.action.SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED" -> {
                KweztSchedule.reschedule(context)
                KweztWidgets.refreshAll(context)
                PhoneCalendar.watch(context)
            }
        }
    }

    private fun show(context: Context, intent: Intent) {
        KweztSchedule.ensureChannel(context)
        val title = intent.getStringExtra(KweztSchedule.EXTRA_TITLE) ?: return
        val body = intent.getStringExtra(KweztSchedule.EXTRA_BODY) ?: ""
        val key = intent.getStringExtra(KweztSchedule.EXTRA_KEY) ?: title
        @Suppress("DEPRECATION")
        val builder = if (Build.VERSION.SDK_INT >= 26) Notification.Builder(context, KweztSchedule.CHANNEL) else Notification.Builder(context)
        val n = builder
            .setSmallIcon(R.drawable.kwezt_tile)
            .setContentTitle(title)
            .setContentText(body)
            .setAutoCancel(true)
            .setCategory(Notification.CATEGORY_REMINDER)
            .setContentIntent(KweztSchedule.openAppIntent(context, 2))
            .build()
        val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        try {
            nm.notify(key.hashCode(), n)
        } catch (e: SecurityException) {
            // Notifications are switched off for Kwezt; nothing else to do.
        }
    }
}
