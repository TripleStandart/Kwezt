package io.github.triplestandart.kwezt.android

import android.content.Context
import org.json.JSONObject
import java.io.File
import java.util.UUID

/**
 * Tiny file store shared by the quick-capture process and the Godot journal.
 * Each file is JSON Lines (one JSON object per line) in the app's private files dir,
 * which is also Godot's user:// folder. Appending a line is safe across processes
 * for the small writes used here.
 */
object KweztStore {
    const val INBOX = "inbox.jsonl"
    const val CAPTURE_TIMINGS = "capture_timings.jsonl"
    const val STARTUP_LOG = "startup_log.jsonl"

    private fun file(context: Context, name: String) = File(context.filesDir, name)

    fun append(context: Context, name: String, obj: JSONObject) {
        synchronized(this) {
            file(context, name).appendText(obj.toString() + "\n")
        }
    }

    fun read(context: Context, name: String): String {
        val f = file(context, name)
        return if (f.exists()) f.readText() else ""
    }

    fun clear(context: Context, name: String) {
        file(context, name).delete()
    }

    fun addInboxItem(context: Context, text: String, source: String) {
        append(context, INBOX, JSONObject().apply {
            put("id", UUID.randomUUID().toString())
            put("text", text)
            put("source", source)
            put("created_ms", System.currentTimeMillis())
        })
    }
}
