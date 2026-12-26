package dict.host

import android.app.Activity
import android.app.ActivityManager
import android.content.ComponentCallbacks2
import android.content.Context
import android.os.Bundle
import android.view.ViewGroup
import android.webkit.WebView
import androidx.activity.ComponentActivity
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver

// A popup spends most of its time on making a page, and the page on reading itself. So the page of
// a closed popup is not thrown away: it loads itself anew, without a word yet, and the next popup
// begins with it.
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

/** What a page is told that has to wait for its word, see main.ts. */
private const val NOTHING = "null"

/** How long a page may finish what it was doing when its window was closed. Tauri says goodbye to it meanwhile. */
private const val REST = 500L

/** The page for the next popup. One is enough, for there are hardly ever two popups at a time. */
private var spare: Spare? = null

/** Pages that wait for their words, by their names; some of them have a window already. */
private val waiting = mutableMapOf<String, Spare>()

/** Whatever in the system changes a page that is there already. */
private fun looks(activity: Activity) = "${mark(activity)} ${paperKey(activity)}"

class Spare internal constructor(internal val page: WebView, private val name: String, internal val looks: String) {
    private val owner = page.context as Popup
    /** The page has read itself. */
    private var ready = false
    private var word: String? = null

    private val load = Runnable {
        waiting[name] = this
        starts[name] = NOTHING
        page.reload()
    }

    init {
        (page.parent as? ViewGroup)?.removeView(page)
        main.postDelayed(load, REST)
    }

    /** Puts the page into its new window. */
    fun moveIn(activity: ComponentActivity) {
        owner.heir = activity
        // As WryActivity does with a page of its own.
        page.onResume()
        activity.lifecycle.addObserver(LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) page.onResume()
            if (event == Lifecycle.Event.ON_PAUSE) page.onPause()
        })
        join(activity, page, name)
        activity.setContentView(page)
        main.removeCallbacks(load)
        val start = startOf(activity).toString()
        if (name !in waiting) {
            // There was no time to load it without a word.
            starts[name] = start
            page.reload()
        } else if (starts.replace(name, NOTHING, start)) {
            // It has asked for nothing yet and will get the word in the usual way.
            waiting.remove(name)
        } else {
            work {
                val first = Native.first(start) ?: "{\"start\":$start}"
                main.postAtFrontOfQueue {
                    word = first
                    tell()
                }
            }
        }
    }

    internal fun told() {
        ready = true
        tell()
    }

    private fun tell() {
        val word = word
        if (!ready || word == null) return
        waiting.remove(name)
        page.evaluateJavascript("arrive($word)", null)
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
 * is one: moveIn has to follow, and WryActivity must not ask for another one.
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
    val memory = activity.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
    if (activity.isFinishing && drawn && spare == null && !memory.isLowRamDevice) {
        (page.view.context as Popup).heir = null
        spare = Spare(page.view, page.name, looks(activity))
        return own
    }
    waiting.remove(page.name)
    if (own) destroy(page.view) else drop(page.view, page.name)
    return false
}

/** To be called from onTrimMemory of the application. */
fun trim(level: Int) {
    if (level < ComponentCallbacks2.TRIM_MEMORY_MODERATE && level != ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL) return
    spare?.drop()
    spare = null
}

/** The process that draws pages has died. True when that was needed for nothing but the next popup. */
fun lost(page: WebView): Boolean {
    val found = spare?.takeIf { it.page === page } ?: return false
    spare = null
    found.drop()
    return true
}
