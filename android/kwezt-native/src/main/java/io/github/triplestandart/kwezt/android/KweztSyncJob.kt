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
                // Automatic sync switched off (e.g. the job after a quick capture): do nothing.
                if (JSONObject(KweztCore.call("get_auto_sync", "{}")).optInt("minutes", 15) <= 0) return@Thread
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

        /**
         * On Wi-Fi at the interval chosen under More -> Your devices (auto_sync_minutes in the
         * core's config.json; Android runs periodic jobs at most every 15 minutes), kept across
         * reboots. Off cancels it. Safe to call often: an unchanged schedule is left alone.
         * Needs KweztCore.ensureInit first.
         */
        fun schedulePeriodic(context: Context) {
            val js = context.getSystemService(JobScheduler::class.java) ?: return
            val minutes = try {
                JSONObject(KweztCore.call("get_auto_sync", "{}")).optInt("minutes", 15)
            } catch (e: Throwable) {
                15
            }
            if (minutes <= 0) {
                js.cancel(PERIODIC_ID)
                return
            }
            val period = maxOf(15, minutes) * 60 * 1000L
            val pending = js.getPendingJob(PERIODIC_ID)
            if (pending != null && pending.intervalMillis == period) return
            js.schedule(
                JobInfo.Builder(PERIODIC_ID, component(context))
                    .setRequiredNetworkType(JobInfo.NETWORK_TYPE_UNMETERED)
                    .setPeriodic(period)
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
