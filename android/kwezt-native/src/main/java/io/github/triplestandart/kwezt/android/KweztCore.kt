package io.github.triplestandart.kwezt.android

import android.content.Context
import android.net.wifi.WifiManager
import android.os.Build
import android.provider.Settings
import org.json.JSONObject
import java.io.File

/**
 * The Rust core inside the app, without Godot: the same libkwezt_gdext.so the journal uses as a
 * GDExtension also answers one JNI call (gdext/src/android_jni.rs): command name + JSON in, JSON
 * out (see core/src/app_api.rs). Loaded by the journal process and the sync job, never by quick
 * capture, so capture stays fast. Uses the same data folder as the journal (filesDir).
 */
object KweztCore {
    @Volatile private var ready = false

    init {
        System.loadLibrary("kwezt_gdext")
    }

    @JvmStatic
    external fun call(cmd: String, arg: String): String

    /** Opens this device's data once per process. Returns the status JSON. */
    @Synchronized
    fun ensureInit(context: Context): String {
        if (ready) return call("status", "{}")
        val files = context.applicationContext.filesDir
        val arg = JSONObject().apply {
            // Same folder the journal opens (OS.get_user_data_dir() is filesDir on Android).
            put("data_dir", files.absolutePath)
            put("inbox", File(files, KweztStore.INBOX).absolutePath)
            put("device_name", deviceName(context))
        }
        val out = call("init", arg.toString())
        ready = JSONObject(out).optBoolean("ok")
        return out
    }

    fun deviceName(context: Context): String {
        val named = if (Build.VERSION.SDK_INT >= 25) Settings.Global.getString(context.contentResolver, Settings.Global.DEVICE_NAME) else null
        return named?.takeIf { it.isNotBlank() } ?: "${Build.MANUFACTURER} ${Build.MODEL}"
    }

    /**
     * Android drops incoming multicast (and so device discovery) unless an app holds this lock.
     * Held only while syncing or while the journal is open.
     */
    fun multicastLock(context: Context): WifiManager.MulticastLock? = try {
        val wifi = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
        wifi.createMulticastLock("kwezt-sync").apply { setReferenceCounted(false); acquire() }
    } catch (e: Exception) {
        null
    }
}
