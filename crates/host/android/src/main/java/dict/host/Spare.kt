package dict.host

import android.app.Activity
import android.app.ActivityManager
import android.content.ComponentCallbacks2
import android.content.Context
import android.os.Bundle
import android.os.SystemClock
import android.view.View.MeasureSpec
import android.view.ViewGroup
import android.webkit.WebView
import androidx.activity.ComponentActivity
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.LifecycleOwner
import java.util.concurrent.Future
import java.util.concurrent.FutureTask

// A popup spends most of its time on making a page, and the page on reading itself. So the page of
// a closed popup is not thrown away: it loads itself anew, without a word yet, puts everything in
// its place for one, and the next popup begins with it.
//
// Both Android and Rust know a page by the window that it was made for, and nothing changes that.
// So that window, closed as it is, stays in memory together with its page, and sends whatever the
// page asks of it to the window where the page is now. For Rust the latter has no page at all.

/** The activity that shows words over other apps. */
interface Popup {
    /** The window that has the page of this one now. */
    var heir: Activity?
    /** Rust lets go of this window and of its page, which it was told to keep. */
    fun forget(name: String)
}

/** How Rust knows every window that has got the page of another one, see src-tauri/src/android.rs. */
private const val GUEST = Int.MAX_VALUE
/** Where WryActivity looks for that number. */
private const val NUMBER = "__wryActivityId"

/** How long a page may finish what it was doing when its window was closed. Tauri says goodbye to it meanwhile. */
private const val REST = 500L

/** The page for the next popup. One is enough, for there are hardly ever two popups at a time. */
private var spare: Spare? = null

/** Pages that wait for their words, by their names; some of them have a window already. */
private val waiting = mutableMapOf<String, Spare>()

/** Whatever in the system changes a page that is there already. */
private fun looks(activity: Activity) = "${mark(activity)} ${paperKey(activity)}"

class Spare internal constructor(internal val page: WebView, private val name: String, closed: Activity) {
    internal val looks = looks(closed)
    private val owner = page.context as Popup
    private val start = startOf(closed).put("waits", true).apply { remove("query") }
    /** What the page is told while it has to wait for its word: most likely the next window is like the last one. */
    private val nothing by lazy { start.withLooks(page.context.applicationContext).toString() }
    /** The page has read itself. */
    private var ready = false
    /** What it will be told about its word. */
    private var word: Future<String>? = null

    private val load = Runnable {
        waiting[name] = this
        starts[name] = nothing
        page.reload()
    }

    init {
        (page.parent as? ViewGroup)?.removeView(page)
        main.postDelayed(load, REST)
    }

    /**
     * Asks for the word of a new window: the page draws it while that window is only being made. To be
     * called before onCreate of WryActivity, but after `cover`, which has to see the word too.
     */
    fun ask(activity: Activity) {
        owner.heir = activity
        main.removeCallbacks(load)
        // As WryActivity does with a page of its own.
        page.onResume()
        val start = startOf(activity)
        val context = activity.applicationContext
        if (name !in waiting) {
            // There was no time to load it without a word.
            starts[name] = start.withLooks(context).toString()
            page.reload()
        } else if (starts[name] == nothing && starts.replace(name, nothing, start.withLooks(context).toString())) {
            // It has asked for nothing yet and will get the word in the usual way.
            waiting.remove(name)
        } else {
            val answer = FutureTask {
                val told = start.withLooks(context).toString()
                runCatching { Native.first(told) }.getOrNull() ?: "{\"start\":$told}"
            }
            word = answer
            work {
                answer.run()
                // Nothing else gets to the main thread before the first frame of the window.
                main.postAtFrontOfQueue(::tell)
            }
        }
    }

    /** Puts the page into its new window, whose size has to be known. */
    fun moveIn(activity: ComponentActivity) {
        val size = activity.window.attributes
        // Another size a moment later would be more work for the page.
        if (size.width > 0 && size.height > 0) {
            page.measure(MeasureSpec.makeMeasureSpec(size.width, MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(size.height, MeasureSpec.EXACTLY))
            page.layout(0, 0, size.width, size.height)
        }
        tell()
        activity.lifecycle.addObserver(LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) page.onResume()
            if (event == Lifecycle.Event.ON_PAUSE) page.onPause()
        })
        join(activity, page, name)
        // The browser would hold up the first frame, and the window is not seen before that is drawn, see Cover.kt.
        page.setWillNotDraw(true)
        activity.setContentView(page)
        tell()
    }

    internal fun told() {
        ready = true
        tell()
    }

    private fun tell() {
        val answer = word?.takeIf { ready && it.isDone } ?: return
        word = null
        waiting.remove(name)
        page.evaluateJavascript("arrive(${answer.get()})", null)
    }

    internal fun drop() {
        main.removeCallbacks(load)
        waiting.remove(name)
        starts.remove(name)
        drop(page, name)
    }
}

private fun drop(page: WebView, name: String) {
    (page.context as Popup).run {
        heir = null
        forget(name)
    }
    destroy(page)
}

private fun destroy(page: WebView) {
    main.postDelayed({
        (page.parent as? ViewGroup)?.removeView(page)
        page.destroy()
    }, REST)
}

/** The page is ready. False when it was not waiting for a word: then it has drawn itself. */
internal fun told(name: String): Boolean {
    val page = waiting[name] ?: return false
    page.told()
    return true
}

/**
 * To be called before onCreate of WryActivity. The page that is there for a new popup, if there
 * is one: ask and moveIn have to follow, and WryActivity must not ask for another one.
 */
fun adopt(activity: Activity, state: Bundle?): Spare? {
    // The system makes a window again with the number that it had.
    activity.intent.removeExtra(NUMBER)
    if (state?.getInt(NUMBER) == GUEST) state.remove(NUMBER)
    val found = spare
    if (state != null || found == null) return null
    spare = null
    if (found.looks != looks(activity)) {
        found.drop()
        return null
    }
    activity.intent.putExtra(NUMBER, GUEST)
    return found
}

/**
 * To be called before onDestroy of WryActivity. Nobody else frees a closed page, and a reader may
 * open hundreds of them. True when the page stays and this is the window that it was made for:
 * Rust has to believe then that the window is about to come back.
 */
fun leave(activity: Activity): Boolean {
    val page = pages.remove(activity) ?: return false
    val own = page.view.context === activity
    // A page that has never drawn itself may not do so the next time either.
    val drawn = coming.remove(page.name) == null
    if (activity is Popup && activity.isFinishing && drawn && spare == null && !scarce(activity)) {
        (page.view.context as Popup).heir = null
        spare = Spare(page.view, page.name, activity)
        return own
    }
    // Whatever it was busy with ends with it.
    if (activity !is Popup) over()
    waiting.remove(page.name)
    if (own) destroy(page.view) else drop(page.view, page.name)
    return false
}

/** The system has hardly any memory left and begins to close apps. */
private fun scarce(context: Context) =
    ActivityManager.MemoryInfo().also((context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager)::getMemoryInfo).lowMemory

/**
 * To be called from onTrimMemory of the application. A phone with little memory needs the page for the next popup most,
 * and it is there that Android asks for memory all the time: with only a few apps in it, even the one that was used last
 * hears that it is next to go. So the page stays until there is really none left.
 */
fun trim(context: Context, level: Int) {
    if (level != ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL && (level < ComponentCallbacks2.TRIM_MEMORY_MODERATE || !scarce(context))) return
    spare?.drop()
    spare = null
}

// When memory is short, the system takes the process that draws pages away from an app that nobody looks at. A browser
// that is told nothing else ends the app then, and the next start is a cold one, or, worse, the app is gone just when
// somebody comes back to it. So a window that has lost its page gets another one when it is looked at again.

/** A window that gets another page while it is there. */
interface Lasting {
    /** Has Rust make another page. */
    fun again()
}

/** When a window has lost its page before somebody's eyes. */
private var lostAt = -60_000L

/** The process that draws pages has died. The browser asks about every page and ends the app after the first false. */
fun lost(page: WebView): Boolean {
    spare?.takeIf { it.page === page }?.let {
        spare = null
        it.drop()
        return true
    }
    // Otherwise its window is closed, and it is about to go itself.
    val activity = pages.entries.find { it.value.view === page }?.key ?: return true
    val seen = (activity as ComponentActivity).lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)
    if (seen) {
        val since = SystemClock.uptimeMillis() - lostAt
        // Two windows may be seen and lose their pages together. But when the next page goes the same way, it is not the system.
        if (since >= 60_000) lostAt += since else if (since > 500) return false
    }
    if (activity !is Popup) over()
    val name = pages.remove(activity)!!.name
    starts.remove(name)
    // A popup has nothing but its word, and in the app that may not have been shown yet.
    if (coming.remove(name) != null || activity is Popup) activity.intent.removeExtra(TAKEN)
    (page.parent as? ViewGroup)?.removeView(page)
    if (page.context === activity) destroy(page) else drop(page, name)
    if (seen) again(activity) else activity.lifecycle.addObserver(object : LifecycleEventObserver {
        override fun onStateChanged(source: LifecycleOwner, event: Lifecycle.Event) {
            if (event != Lifecycle.Event.ON_START) return
            source.lifecycle.removeObserver(this)
            again(activity)
        }
    })
    return true
}

/** The next page of the app goes on with the article, unless another word has come. */
private fun goOn(activity: Activity) {
    if (textOf(activity.intent) == null && groupOf(activity.intent) == null) reading[activity]?.let { (word, tab) -> activity.intent = opened(word, tab) }
}

private fun again(activity: Activity) {
    if (activity.isFinishing) return
    if (activity is Lasting) {
        goOn(activity)
        expect(activity)
    }
    // A popup may have had the page of another one.
    if (activity !is Lasting) activity.recreate()
    else if (coverOf(activity) != null) activity.again()
    else {
        cover(activity, null)
        // The page comes after the first frame of it.
        activity.window.decorView.postOnAnimation { main.post {
            if (activity.isDestroyed) return@post
            // Whoever has come back with the icon of the app has brought an intent without a word meanwhile.
            goOn(activity)
            activity.again()
        } }
    }
}
