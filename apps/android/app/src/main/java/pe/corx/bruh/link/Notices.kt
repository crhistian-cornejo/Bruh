// Notices of this phone, made by the app itself when Android lets it look. There is no server that wakes it.
package pe.corx.bruh.link

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.*
import pe.corx.bruh.MainActivity
import pe.corx.bruh.R

class Notices(private val context: Context) {
    enum class Level(val key: String, val label: Int) {
        ALL("all", R.string.notices_all),
        ASKS("asks", R.string.notices_asks),
        NONE("none", R.string.notices_none);

        companion object {
            fun fromKey(key: String?): Level? = entries.find { it.key == key }
        }
    }

    private val kept = context.getSharedPreferences("notices", Context.MODE_PRIVATE)
    private val manager = context.getSystemService(NotificationManager::class.java)

    var level by mutableStateOf(initialLevel())
        private set

    /** Only notify when nobody is actively using the computer (protocol level >= 2). */
    var onlyAway by mutableStateOf(kept.getBoolean("onlyAway", false))
        private set

    val on: Boolean get() = level != Level.NONE && allowed()

    private fun initialLevel(): Level {
        val saved = Level.fromKey(kept.getString("level", null))
        val raw = saved ?: if (kept.getBoolean("on", false)) Level.ALL else Level.NONE
        return if (raw != Level.NONE && !allowed()) Level.NONE else raw
    }

    fun allowed() = context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED ||
        android.os.Build.VERSION.SDK_INT < 33

    fun choose(wanted: Level) {
        level = if (wanted != Level.NONE && allowed() && manager.areNotificationsEnabled()) wanted else Level.NONE
        kept.edit().putString("level", level.key).putBoolean("on", level != Level.NONE).apply()
        schedule()
    }

    fun turn(wanted: Boolean) = choose(if (wanted) Level.ALL else Level.NONE)

    fun toggleOnlyAway(wanted: Boolean) {
        onlyAway = wanted
        kept.edit().putBoolean("onlyAway", wanted).apply()
    }

    fun test(): Boolean {
        if (!allowed() || !manager.areNotificationsEnabled()) return false
        post("prueba", "Bruh", context.getString(R.string.notice_test_body))
        return true
    }

    fun schedule() {
        val jobs = context.getSystemService(JobScheduler::class.java)
        if (!on) return jobs.cancel(1)
        if (jobs.getPendingJob(1) != null) return
        jobs.schedule(JobInfo.Builder(1, ComponentName(context, Glance::class.java))
            .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY).setPeriodic(15 * 60_000L).build())
    }

    /** Remembers what it saw, and tells what is new since then when nobody is looking. */
    fun hear(room: Room, away: Boolean) {
        val asked = kept.getStringSet("asked", null)
        val ready = kept.getStringSet("ready", null)
        val now = room.talks.filter { it.status == Status.READY }
        kept.edit().putStringSet("asked", room.approvals.map { it.id }.toSet()).putStringSet("ready", now.map { it.id }.toSet()).apply()
        if (!on || !away || asked == null || ready == null) return
        if (onlyAway && room.level >= 2 && !room.away) return
        val titles = room.talks.associate { it.id to it.title } + room.agents.associate { it.id to it.name }
        room.approvals.filter { it.id !in asked }.forEach { post(it.id, context.getString(R.string.notice_needs), titles[it.talk] ?: it.title) }
        if (level == Level.ALL) {
            now.filter { it.id !in ready }.forEach { post(it.id, context.getString(R.string.notice_ready), it.title) }
        }
    }

    private fun post(id: String, title: String, text: String) {
        manager.createNotificationChannel(NotificationChannel("bruh", "Bruh", NotificationManager.IMPORTANCE_DEFAULT))
        val open = PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        manager.notify(id.hashCode(), Notification.Builder(context, "bruh").setSmallIcon(R.drawable.ic_notice)
            .setContentTitle(title).setContentText(text).setContentIntent(open).setAutoCancel(true)
            // What a task is called stays off the lock screen.
            .setVisibility(Notification.VISIBILITY_PRIVATE).build())
    }

    fun clear() = manager.cancelAll()
}

/** One look, when the system wakes the app. */
class Glance : JobService() {
    private var looking: Job? = null
    override fun onStartJob(params: JobParameters): Boolean {
        looking = CoroutineScope(Dispatchers.Main).launch {
            val pairing = Vault(applicationContext).read()
            if (pairing != null) runCatching { Notices(applicationContext).hear(Wire.room(pairing), away = true) }
            jobFinished(params, false)
        }
        return true
    }
    override fun onStopJob(params: JobParameters): Boolean { looking?.cancel(); return false }
}
