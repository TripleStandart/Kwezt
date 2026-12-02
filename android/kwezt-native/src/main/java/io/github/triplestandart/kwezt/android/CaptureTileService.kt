package io.github.triplestandart.kwezt.android

import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.Intent
import android.os.Build
import android.os.SystemClock
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService

/**
 * Quick Settings tile "Kwezt quest". Tapping it opens [CaptureActivity] straight away.
 * It lives in the ":capture" process, so the Godot engine is never started.
 */
class CaptureTileService : TileService() {

    override fun onStartListening() {
        super.onStartListening()
        qsTile?.apply {
            state = Tile.STATE_INACTIVE
            updateTile()
        }
    }

    override fun onClick() {
        super.onClick()
        // Clock starts at the tap. CaptureActivity stops it when the text field can take typing.
        val tappedAt = SystemClock.elapsedRealtime()
        if (isLocked) {
            unlockAndRun { open(tappedAt) }
        } else {
            open(tappedAt)
        }
    }

    @SuppressLint("StartActivityAndCollapseDeprecated")
    private fun open(tappedAt: Long) {
        val intent = Intent(this, CaptureActivity::class.java).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            putExtra(CaptureActivity.EXTRA_TAPPED_AT, tappedAt)
            putExtra(CaptureActivity.EXTRA_SOURCE, "tile")
        }
        if (Build.VERSION.SDK_INT >= 34) {
            // Android 14+ requires the PendingIntent form.
            val pending = PendingIntent.getActivity(
                this, 0, intent,
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
            )
            startActivityAndCollapse(pending)
        } else {
            @Suppress("DEPRECATION")
            startActivityAndCollapse(intent)
        }
    }
}
