package dict.host

import android.Manifest
import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.PowerManager
import android.os.SystemClock
import android.util.Log
import org.json.JSONObject

// Reading whole dictionaries takes minutes, and few people look at the screen for so long. Android stops an app soon
// after it has gone out of sight, and sleeps itself when the screen is off. So as long as there is such work, a service
// with a notification keeps both awake while the window is away. The work itself is done by the page as always, which
// asks before every step whether it may go on, see away.ts.
//
// Everything here happens on the main thread.

/** What the page is busy with, as it tells it. */
private var job: JSONObject? = null
/** The page has said by now whether it is busy. */
private var told = false
/** The window is out of sight. */
private var isAway = false
/** What was begun may go on out of sight. Not so when the reader has stopped it, or the system does not let us. */
private var goesOn = false
private var service: Away? = null

private const val STOP = "stop"
private const val CHANNEL = "work"
private const val NUMBER = 1
/** The system lets such work go on for six hours a day, unless somebody opens the app meanwhile. */
private const val LONGEST = 6 * 60 * 60 * 1000L
/** One kind of work may follow another, and out of sight the service could not begin again. */
private const val BETWEEN = 10_000L
/** Under this name is kept what the app was busy with, until all of it is done. */
private const val UNFINISHED = "unfinished"
/** After a start the page leaves the phone to the reader for some ten seconds, longer on slow ones, before it goes on with that. */
private const val COMING = 60_000L
/** The system drops what is told more often. */
private const val OFTEN = 1000L

private val end = Runnable { if (job == null) service?.stopSelf() }
/** The page has not gone on with what was kept. */
private val giveUp = Runnable {
    if (!told) {
        job = null
        end.run()
    }
}

/** The page has told what it is busy with, or that it is done. Answers whether it may go on while nobody looks. */
internal fun busy(activity: Activity, work: JSONObject?): Boolean {
    // A popup is closed after its word.
    if (activity is Popup) return false
    if (work == null) {
        over()
        told = true
        settings(activity).edit().remove(UNFINISHED).apply()
        return false
    }
    told = true
    main.removeCallbacks(end)
    if (job == null) settings(activity).edit().putString(UNFINISHED, work.toString()).apply()
    job = work
    service?.show()
    return !isAway || goesOn
}

/** The page has done all, or is gone. */
internal fun over() {
    job = null
    told = false
    main.removeCallbacks(end)
    main.postDelayed(end, BETWEEN)
}

/** To be called when the window of the app goes out of sight. */
fun away(activity: Activity) {
    isAway = true
    val kept = settings(activity)
    if (told) job?.let { kept.edit().putString(UNFINISHED, it.toString()).apply() }
    else {
        // Whoever leaves soon after a start leaves before the page has come to it.
        job = kept.getString(UNFINISHED, null)?.let(::JSONObject)
        main.postDelayed(giveUp, COMING)
    }
    // An app that has just been seen may still begin a service. Asked for with startForegroundService, one that is not
    // needed any more a moment later would end the app.
    goesOn = job != null && runCatching { activity.startService(Intent(activity, Away::class.java)) }.isSuccess
}

/** To be called when it is seen again. */
fun back() {
    isAway = false
    main.removeCallbacks(giveUp)
    if (!told) job = null
    service?.stopSelf()
    // It may end only after the next one was asked for.
    service = null
}

/** The work goes on without this too, only nobody sees how far it is. So the reader is asked once. */
internal fun askToTell(activity: Activity) {
    if (Build.VERSION.SDK_INT < 33 || activity is Popup || settings(activity).getBoolean("askedToTell", false)) return
    if (activity.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED) return
    settings(activity).edit().putBoolean("askedToTell", true).apply()
    activity.requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 0)
}

class Away : Service() {
    private var awake: PowerManager.WakeLock? = null
    private var shown: String? = null
    private var shownAt = 0L

    override fun onBind(intent: Intent?) = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // Somebody may be back already.
        if (intent?.action == STOP || !isAway || job == null) {
            goesOn = false
            stopSelf()
            return START_NOT_STICKY
        }
        try {
            if (Build.VERSION.SDK_INT >= 29) startForeground(NUMBER, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
            else startForeground(NUMBER, notification())
            service = this
            if (awake == null) awake = (getSystemService(Context.POWER_SERVICE) as PowerManager).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "notadict:work").apply { acquire(LONGEST) }
        } catch (e: Exception) {
            // The time for today is over, or the reader has forbidden it in the settings of the system.
            Log.w("dict", "no work out of sight", e)
            goesOn = false
            stopSelf()
        }
        return START_NOT_STICKY
    }

    /** Six hours are over. */
    override fun onTimeout(startId: Int, type: Int) {
        goesOn = false
        stopSelf()
    }

    override fun onDestroy() {
        if (service === this) {
            service = null
            goesOn = false
        }
        awake?.run { if (isHeld) release() }
        super.onDestroy()
    }

    /** Tells how far it is. */
    fun show() {
        val now = SystemClock.uptimeMillis()
        val text = job.toString()
        if (text == shown || now - shownAt < OFTEN) return
        shown = text
        shownAt = now
        (getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager).notify(NUMBER, notification())
    }

    private fun notification(): Notification {
        val work = job!!
        val builder = if (Build.VERSION.SDK_INT >= 26) {
            val channel = NotificationChannel(CHANNEL, work.optString("group"), NotificationManager.IMPORTANCE_LOW)
            channel.setShowBadge(false)
            (getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager).createNotificationChannel(channel)
            Notification.Builder(this, CHANNEL)
        } else {
            @Suppress("DEPRECATION")
            Notification.Builder(this).setPriority(Notification.PRIORITY_LOW)
        }
        val fixed = if (Build.VERSION.SDK_INT >= 23) PendingIntent.FLAG_IMMUTABLE else 0
        val open = PendingIntent.getActivity(this, 0, packageManager.getLaunchIntentForPackage(packageName), fixed)
        val stop = PendingIntent.getService(this, 0, Intent(this, Away::class.java).setAction(STOP), fixed)
        // Of a single dictionary that is indexed nobody knows how far it is.
        val part = if (work.isNull("part")) null else (work.optDouble("part") * 100).toInt()
        @Suppress("DEPRECATION")
        return builder.setSmallIcon(R.drawable.dict_work)
            .setContentTitle(work.optString("title"))
            .setContentText(if (part == null) work.optString("text") else "$part%  ${work.optString("text")}")
            .setProgress(100, part ?: 0, part == null)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setContentIntent(open)
            .addAction(Notification.Action.Builder(0, work.optString("stop"), stop).build())
            .build()
    }
}
