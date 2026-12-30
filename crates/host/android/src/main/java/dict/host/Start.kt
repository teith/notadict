package dict.host

import android.Manifest
import android.app.Activity
import android.app.Application
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.HardwareRenderer
import android.net.Uri
import android.os.Build
import android.os.Process
import android.os.SystemClock
import android.provider.Settings
import android.system.Os
import android.util.Log
import android.view.InputDevice
import android.view.ViewConfiguration
import android.webkit.WebSettings
import androidx.profileinstaller.ProfileInstaller
import androidx.webkit.Profile
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewStartUpConfig
import androidx.webkit.internal.WebViewGlueCommunicator
import org.chromium.support_lib_boundary.util.BoundaryInterfaceReflectionUtil
import java.io.FileDescriptor
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference
import kotlin.concurrent.thread

// A start goes like this. The main thread makes the window and draws a frame without a page, see
// Cover.kt, while other threads load the library, open the dictionaries, read the code of the
// browser and find the word that the window was opened for. After that frame comes the browser,
// which needs the main thread for long, and then the page, for which everything is ready.

/** Rust as it is before the plugin is there, see src-tauri/src/android.rs. */
internal object Native {
    /** Begins the thread that makes windows, which waits for one. */
    @JvmStatic external fun windows()
    /** Opens what is known about the dictionaries. The class is Direct. */
    @JvmStatic external fun begin(direct: Class<*>, data: String, cache: String)
    /** Makes the threads that look for a word in many dictionaries. */
    @JvmStatic external fun gather()
    /** Another app has sent this text, and a window for it is on its way. */
    @JvmStatic external fun expect(text: String)
    /** Somebody has typed so much of a word. */
    @JvmStatic external fun guess(letters: String)
    /** Whether it is known that no dictionary has this word, which was expected. */
    @JvmStatic external fun missing(text: String): Boolean
    /** What a page is given together with its start, for one that is there already. Null when that has failed. */
    @JvmStatic external fun first(start: String): String?
    /** Reads what the first search would otherwise wait for. */
    @JvmStatic external fun warm()
    /** Opens all dictionaries for a new version of the app. */
    @JvmStatic external fun renew()
    /** Gets ready for the next words. */
    @JvmStatic external fun tidy()
    /** The first frame of a window is on the screen, so its page may be made. `first` is the window that the process began with. */
    @JvmStatic external fun drawn(window: Int, first: Boolean)
    /** From now on the main thread does what Rust asks it for. */
    @JvmStatic external fun answer()
}

private val started = AtomicBoolean()
/** When that was. */
private var since = 0L
/** A window comes within this time, in milliseconds, or else the process has been started for something else. */
internal const val SOON = 10_000L
private val warm = AtomicBoolean()
private val settled = AtomicBoolean()

/** As many as are busy at a time: with the library, the disk, the browser, the looks of Android 12, a sketch, the table of files and questions. */
private const val HANDS = 7
private val hands = AtomicBoolean()
private val jobs = LinkedBlockingQueue<() -> Unit>()
/** Those that need Rust, until it is there. */
private var early: MutableList<() -> Unit>? = mutableListOf()

/**
 * Does something in advance. It would be done without this too, only later, so a failure does no harm.
 *
 * It never makes a thread but once. When a window opens, the system moves its process to those that
 * are seen, and whoever wants a thread meanwhile stands still for 20 ms: that would be the main one.
 */
internal fun work(todo: () -> Unit) {
    jobs.put(todo)
    if (!hands.getAndSet(true)) hand(HANDS - 1)
}

/** The same for what cannot be done without Rust. */
private fun workWithRust(todo: () -> Unit) {
    val ready = synchronized(jobs) { early?.add(todo) == null }
    if (ready) work(todo)
}

/** Every one makes the next one, so that the first job begins at once. */
private fun hand(more: Int) {
    thread(isDaemon = true, name = "dict") {
        if (more > 0) hand(more - 1)
        while (true) {
            try {
                jobs.take()()
            } catch (e: Throwable) {
                Log.w("dict", "not ready in advance", e)
            }
        }
    }
}

/**
 * To be called from attachBaseContext of the application, for there is nothing earlier, and from
 * its activities: the system does not create the application when it restores a backup.
 */
fun begin(context: Context, library: String) {
    if (started.getAndSet(true)) {
        // The first window comes late, and other apps may have needed the memory meanwhile.
        if (cold && SystemClock.uptimeMillis() - since > SOON) work { readAhead(Direct.context) }
        return
    }
    since = SystemClock.uptimeMillis()
    val app = context.applicationContext ?: context
    Direct.context = app
    // The table of open files grows at the 64th, the 128th, the 256th, and whoever opens that one, the main thread
    // too, stands still for 20 ms: Linux waits until nobody can be looking into the old table. So a thread that
    // nobody waits for makes it large enough at once. Others go on meanwhile, as long as the old one has room.
    work { Os.close(Os.dup2(FileDescriptor.`in`, 1023)) }
    work { askAhead(app) }
    work {
        System.loadLibrary(library)
        work(Native::windows)
        Native.begin(Direct::class.java, app.applicationInfo.dataDir, app.cacheDir.path)
        synchronized(jobs) { early.also { early = null } }?.forEach(::work)
        work(Native::gather)
    }
    // With the first of these comes the thread that draws. The system would make it in front of the first
    // window, and the main thread would stand still for that, see `work`. This one is for nothing else.
    if (Build.VERSION.SDK_INT >= 29) work { HardwareRenderer() }
    // The first window asks for them at once.
    work { settings(app) }
    work { readAhead(app) }
}

/**
 * To make the first window, the main thread asks the system this and that and waits for every answer, on a slow phone
 * for some milliseconds each. The answers stay in the process, so another thread asks before it.
 */
private fun askAhead(app: Context) {
    val questions = listOf<() -> Any?>(
        // Every view needs this, and this needs the manager of windows, which a window needs before all else.
        { ViewConfiguration.get(app) },
        // For a window itself.
        { Settings.Global.getString(app.contentResolver, "render_shadows_in_compositor") },
        { Settings.Global.getString(app.contentResolver, "force_resizable_activities") },
        { app.packageManager.hasSystemFeature("android.software.picture_in_picture") },
        // For its views.
        { app.getSystemService(Context.ACCESSIBILITY_SERVICE) },
        { app.getSystemService(Context.INPUT_METHOD_SERVICE) },
        // For the browser.
        { app.getSystemService(Context.CONNECTIVITY_SERVICE) },
        { app.getSystemService(Context.BATTERY_SERVICE) },
        // And for a page, for which it wants to know among other things whether one of the input devices is a mouse.
        { app.checkPermission(Manifest.permission.INTERNET, Process.myPid(), Process.myUid()) },
        { app.packageManager.hasSystemFeature(PackageManager.FEATURE_TOUCHSCREEN) },
        { Settings.System.getString(app.contentResolver, Settings.System.TEXT_SHOW_PASSWORD) },
        { InputDevice.getDeviceIds().forEach(InputDevice::getDevice) },
    )
    // Not every version asks all of them, or lets an app do it.
    for (ask in questions) runCatching(ask)
}

/** To be called from onCreate of the application: the system lets nobody load the browser before. */
fun beginBrowser(app: Application) {
    beginLooks(app)
    // Its code only. What it does on the main thread waits until there is something on the screen.
    startUpWebView(app, false) {}
}

/** Finds the word that a window is opened for while the window is only being made. */
fun expect(activity: Activity) {
    expect(textOf(activity.intent) ?: return)
}
internal fun expect(text: String) {
    warm.set(true)
    workWithRust { Native.expect(text) }
}

/** The same for a word that is being typed. Only its last letters count. */
internal fun guess(letters: String) {
    warm.set(true)
    if (typed.getAndSet(letters) == null) workWithRust { typed.getAndSet(null)?.let(Native::guess) }
}
private val typed = AtomicReference<String?>()

/** Whether it is known by now that no dictionary has the word of a window. */
internal fun isMissing(word: String) = synchronized(jobs) { early == null } && Native.missing(word)

/** The first frame of a window has reached the screen. To be called on the main thread. */
internal fun drawn(activity: Activity, window: Int, first: Boolean) {
    Native.drawn(window, first)
    if (!first) return
    val context = activity.applicationContext
    // Settings of the browser, which waits until each has been read.
    work { for (name in listOf("WebViewChromiumPrefs", "WebViewProfilePrefsDefault")) context.getSharedPreferences(name, Context.MODE_PRIVATE) }
    // It takes long to start, so it begins while Rust prepares the window.
    if (activity !is Popup && startInPieces(context)) return
    // That is the way of WebViewCompat too.
    runCatching { WebSettings.getDefaultUserAgent(context) }
    runCatching(::beginPages)
}

/** The browser is starting in pieces. */
private var starting = false
/** Rust has asked for the main thread meanwhile. */
private var wanted = false
/** The page waits for that no longer than this, in milliseconds. */
private const val ENOUGH = 2000L

/**
 * When a newer browser is asked for by another thread, it gives the main thread back again and again while it starts,
 * and whoever has begun to type on the first screen sees the letters at once. But the first page would need all that
 * is left of the start in one go, so it comes after that. In a popup there is nothing to type into, only an article to
 * wait for. False when the browser starts in one piece.
 */
private fun startInPieces(context: Context): Boolean {
    if (!canBrowser("ASYNC_WEBVIEW_STARTUP")) return false
    starting = true
    val end = Runnable {
        if (!starting) return@Runnable
        starting = false
        runCatching(::beginPages)
        if (wanted) Native.answer()
    }
    startUpWebView(context, true, end::run)
    // Whatever is left then, the page starts itself.
    main.postDelayed(end, ENOUGH)
    return true
}

/** Rust is about to make the first window, for which it needs the main thread. */
internal fun answerRust() {
    if (starting) wanted = true else Native.answer()
}

/**
 * Pages live in a process of their own. The browser begins it together with the address of the first page, which then
 * waits for it. Since version 139 or so it can be asked for at once. In older ones an empty page would do the same,
 * but making that takes the main thread as long as is won.
 */
private fun beginPages() {
    if (!canBrowser("WARM_UP_RENDERER_PROCESS")) return
    // This is Profile.warmUpRendererProcess of the library, which it has since a version that is not for Android 5 any more.
    val profile = WebViewGlueCommunicator.getFactory().profileStore.getOrCreateProfile(Profile.DEFAULT_PROFILE_NAME)
    val face = Class.forName("org.chromium.support_lib_boundary.ProfileBoundaryInterface", false, profile.javaClass.classLoader)
    profile.invoke(profile, face.getMethod("warmUpRendererProcess"), null)
}

private fun canBrowser(what: String) = runCatching { BoundaryInterfaceReflectionUtil.containsFeature(WebViewGlueCommunicator.getFactory().webViewFeatures, what) }.getOrDefault(false)

/** What needs the main thread only when `whole`. */
@androidx.annotation.OptIn(WebViewCompat.ExperimentalAsyncStartUp::class)
private fun startUpWebView(context: Context, whole: Boolean, done: () -> Unit) {
    val config = WebViewStartUpConfig.Builder { work(it::run) }.setShouldRunUiThreadStartUpTasks(whole).build()
    WebViewCompat.startUpWebView(context, config) { done() }
}

/** The first page is on the screen, and nobody waits for anything. */
internal fun settle() {
    warmUp()
    if (settled.getAndSet(true)) return
    // Sooner than somebody has typed a word.
    main.postDelayed({ behind(Native::tidy) }, 1000)
    // By then the browser has done what it had put off.
    main.postDelayed({
        work { writeDown(Direct.context) }
        // Android compiles what a start goes through, sooner or later.
        work { ProfileInstaller.writeProfile(Direct.context) }
    }, 3000)
}

/** Somebody is going to look for a word. */
internal fun warmUp() {
    if (!warm.getAndSet(true)) behind(Native::warm)
}

/** For what is not as important as what the reader does now. */
private fun behind(todo: () -> Unit) = workWithRust {
    Process.setThreadPriority(Process.THREAD_PRIORITY_DEFAULT + 4 * Process.THREAD_PRIORITY_LESS_FAVORABLE)
    try {
        todo()
    } finally {
        Process.setThreadPriority(Process.THREAD_PRIORITY_DEFAULT)
    }
}

/** Whoever has updated the app to open it at once does so within this time, in milliseconds. */
private const val AT_ONCE = 5_000L
/** The system waits a minute for the end of this. What is not done sooner goes on without that. */
private const val LONG = 30_000L

/**
 * There is a new version of the app. It opens every dictionary once, for it may read their names in another way, and
 * with hundreds of them that takes seconds. So it is done before somebody waits for it. When the app is open already,
 * its page does that as soon as nothing else is to be done.
 */
class Updated : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_MY_PACKAGE_REPLACED) return
        updateFile(context).delete()
        val broadcast = AtomicReference(goAsync())
        val end = { broadcast.getAndSet(null)?.finish() ?: Unit }
        main.postDelayed(end, LONG)
        main.postDelayed({
            if (cold) workWithRust {
                Native.renew()
                end()
            } else end()
        }, AT_ONCE)
    }
}

/** For the app itself, from the popup. */
internal const val WORD = "word"
/** The number of the tab with that word, or 0, when it was chosen on the first screen before there was a page. */
internal const val TAB = "tab"
internal const val TAKEN = "taken"

/** After a rotation or from the recents list the old intent comes again. */
internal fun isOld(intent: Intent) = intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0 || intent.getBooleanExtra(TAKEN, false)

/** The text that another app has sent, until the page has taken it. */
internal fun textOf(intent: Intent?): String? {
    if (intent == null || isOld(intent)) return null
    val text = when (intent.action) {
        Intent.ACTION_PROCESS_TEXT -> intent.getCharSequenceExtra(Intent.EXTRA_PROCESS_TEXT)
        Intent.ACTION_SEND -> intent.getCharSequenceExtra(Intent.EXTRA_TEXT)
        Intent.ACTION_MAIN -> intent.getStringExtra(WORD)
        Intent.ACTION_VIEW -> Uri.decode(intent.dataString?.substringAfter(':')?.substringBefore('?'))?.trim('/')
        else -> intent.getStringExtra("EXTRA_QUERY")
    }
    return text?.toString()?.trim()?.take(20_000)?.ifEmpty { null }
}

/** The page takes it once. */
internal fun takeText(intent: Intent?): String? = textOf(intent).also { intent?.putExtra(TAKEN, true) }
