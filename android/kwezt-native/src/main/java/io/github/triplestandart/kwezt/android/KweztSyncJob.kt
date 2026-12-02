package io.github.triplestandart.kwezt.android

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import org.json.JSONObject

/**
 * Background sync with this person's other devices on the same Wi-Fi, without keeping anything
 * running: Android wakes this job about every 15 minutes on an unmetered network (Wi-Fi), and
 * right after a quick capture. Each run looks for devices for a few seconds, syncs, and stops.
 */
class KweztSyncJob : JobService() {
    @Volatile private var worker: Thread? = null

    override fun onStartJob(params: JobParameters): Boolean {
        worker = Thread {
            val lock = KweztCore.multicastLock(this)
            try {
                KweztCore.ensureInit(this)
                val out = JSONObject(KweztCore.call("sync_once", JSONObject().put("wait_ms", 4000).toString()))
                val results = out.optJSONArray("results")
                var received = 0
                for (i in 0 until (results?.length() ?: 0)) received += results!!.getJSONObject(i).optInt("received")
                // New tasks or changes from another device: refresh widgets and reminders.
                if (received > 0) refreshSchedule(this)
            } catch (e: Throwable) {
                // Nothing to do: the next run tries again.
            } finally {
                lock?.release()
                jobFinished(params, false)
            }
        }.apply { start() }
        return true
    }

    override fun onStopJob(params: JobParameters): Boolean = true

    companion object {
        /** Rewrites schedule.json from the core, re-arms reminders and redraws the widgets. */
        fun refreshSchedule(context: Context) {
            val json = KweztCore.call("schedule", JSONObject().put("days", 7).toString())
            if (JSONObject(json).optBoolean("ok")) KweztSchedule.update(context, json)
        }

        private const val PERIODIC_ID = 4701
        private const val NOW_ID = 4702

        private fun component(context: Context) = ComponentName(context, KweztSyncJob::class.java)

        /** Every ~15 minutes on Wi-Fi, kept across reboots. Safe to call often. */
        fun schedulePeriodic(context: Context) {
            val js = context.getSystemService(JobScheduler::class.java) ?: return
            if (js.getPendingJob(PERIODIC_ID) != null) return
            js.schedule(
                JobInfo.Builder(PERIODIC_ID, component(context))
                    .setRequiredNetworkType(JobInfo.NETWORK_TYPE_UNMETERED)
                    .setPeriodic(15 * 60 * 1000L)
                    .setPersisted(true)
                    .build()
            )
        }

        /** As soon as possible on Wi-Fi, e.g. after a quick capture. */
        fun syncSoon(context: Context) {
            val js = context.getSystemService(JobScheduler::class.java) ?: return
            js.schedule(
                JobInfo.Builder(NOW_ID, component(context))
                    .setRequiredNetworkType(JobInfo.NETWORK_TYPE_UNMETERED)
                    .setOverrideDeadline(60 * 1000L)
                    .build()
            )
        }
    }
}
