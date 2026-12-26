package dict.host

import android.app.Activity
import android.app.Application
import android.content.Context
import android.content.Intent
import android.graphics.HardwareRenderer
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.RenderNode
import android.hardware.HardwareBuffer
import android.media.ImageReader
import android.net.Uri
import android.os.Build
import android.os.Process
import android.util.Log
import android.webkit.WebSettings
import androidx.annotation.RequiresApi
import androidx.core.graphics.PathParser
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewStartUpConfig
import app.tauri.plugin.PluginManager
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.atomic.AtomicBoolean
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
    /** Another app has sent this text, and a window for it is on its way. */
    @JvmStatic external fun expect(text: String)
    /** Whether it is known that no dictionary has this word, which was expected. */
    @JvmStatic external fun missing(text: String): Boolean
    /** What a page is given together with its start, for one that is there already. Null when that has failed. */
    @JvmStatic external fun first(start: String): String?
    /** Reads what the first search would otherwise wait for. */
    @JvmStatic external fun warm()
    /** The first frame of a window is on the screen, so its page may be made. `first` is the window that the process began with. */
    @JvmStatic external fun drawn(window: Int, first: Boolean)
}

private val started = AtomicBoolean()
private val warm = AtomicBoolean()

/** As many as are busy at a time: with the library, the browser, the tools for drawing, the looks of Android 12 and a sketch. */
private const val HANDS = 5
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
    if (started.getAndSet(true)) return
    val app = context.applicationContext ?: context
    Direct.context = app
    work {
        System.loadLibrary(library)
        work(Native::windows)
        Native.begin(Direct::class.java, app.applicationInfo.dataDir, app.cacheDir.path)
        synchronized(jobs) { early.also { early = null } }?.forEach(::work)
    }
    // The first window asks for them at once.
    work { settings(app) }
    if (Build.VERSION.SDK_INT >= 29) work(::sharpen)
}

/**
 * The first frame waits until the system has the tools to draw it: a context of the graphics chip and a program for
 * every kind of shape. They belong to the process and not to a window, so a picture that nobody sees brings them
 * while the window is only being made. The kinds are those of Sketch.kt.
 */
@RequiresApi(29)
private fun sharpen() {
    val size = 256
    val paper = ImageReader.newInstance(size, size, PixelFormat.RGBA_8888, 1, HardwareBuffer.USAGE_GPU_COLOR_OUTPUT or HardwareBuffer.USAGE_GPU_SAMPLED_IMAGE)
    val pen = HardwareRenderer()
    try {
        pen.setSurface(paper.surface)
        val picture = RenderNode("dict").apply { setPosition(0, 0, size, size) }
        picture.beginRecording().run {
            val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG or Paint.LINEAR_TEXT_FLAG).apply { textSize = 40f }
            drawRoundRect(8f, 8f, 200f, 64f, 20f, 20f, paint)
            drawText("dict", 8f, 120f, paint)
            // Not convex, as icons are.
            drawPath(PathParser.createPathFromPathData("M8 140h60l-30 30 30 30h-60z"), paint)
            paint.style = Paint.Style.STROKE
            drawRoundRect(100f, 140f, 200f, 200f, 20f, 20f, paint)
        }
        picture.endRecording()
        pen.setContentRoot(picture)
        pen.createRenderRequest().setWaitForPresent(true).syncAndDraw()
    } finally {
        pen.destroy()
        paper.close()
    }
}

/** To be called from onCreate of the application: the system lets nobody load the browser before. */
@androidx.annotation.OptIn(WebViewCompat.ExperimentalAsyncStartUp::class)
fun beginBrowser(app: Application) {
    beginLooks(app)
    // Its code only. What it does on the main thread waits until there is something on the screen.
    val config = WebViewStartUpConfig.Builder { work(it::run) }.setShouldRunUiThreadStartUpTasks(false).build()
    WebViewCompat.startUpWebView(app, config) {}
}

/** Finds the word that a window is opened for while the window is only being made. */
fun expect(activity: Activity) {
    val text = textOf(activity.intent) ?: return
    warm.set(true)
    workWithRust { Native.expect(text) }
}

/** Whether it is known by now that no dictionary has the word of a window. */
internal fun isMissing(word: String) = synchronized(jobs) { early == null } && Native.missing(word)

/** The first frame of a window has reached the screen. To be called on the main thread. */
internal fun drawn(activity: Activity, window: Int, first: Boolean) {
    Native.drawn(window, first)
    if (!first) return
    // Rust asks for it next. Hundreds of small classes, and the first frame had better things to do.
    work {
        PluginManager.activity
        HostPlugin::class.java.declaredMethods
    }
    // Starts the browser, which takes long, while Rust prepares the window. That is the way of WebViewCompat too.
    runCatching { WebSettings.getDefaultUserAgent(activity.applicationContext) }
}

/** The first page is on the screen, and nobody waits for anything. */
internal fun settle() {
    if (warm.getAndSet(true)) return
    workWithRust {
        // Not as important as what the reader does now.
        Process.setThreadPriority(Process.THREAD_PRIORITY_DEFAULT + 4 * Process.THREAD_PRIORITY_LESS_FAVORABLE)
        try {
            Native.warm()
        } finally {
            Process.setThreadPriority(Process.THREAD_PRIORITY_DEFAULT)
        }
    }
}

/** For the app itself, from the popup. */
internal const val WORD = "word"
private const val TAKEN = "taken"

/** The text that another app has sent, until the page has taken it. */
internal fun textOf(intent: Intent?): String? {
    // After a rotation or from the recents list the old intent comes again.
    if (intent == null || intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0 || intent.getBooleanExtra(TAKEN, false)) return null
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
