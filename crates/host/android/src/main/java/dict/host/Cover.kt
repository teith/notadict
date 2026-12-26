package dict.host

import android.annotation.SuppressLint
import android.app.Activity
import android.graphics.Canvas
import android.graphics.PointF
import android.graphics.drawable.Drawable
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.webkit.WebView
import androidx.core.view.ViewCompat
import java.util.concurrent.Future
import java.util.concurrent.TimeUnit
import kotlin.math.hypot

internal val main = Handler(Looper.getMainLooper())

/** No window has been there yet, and the browser has not been started. */
private var cold = true

/** Whatever happens to a page, in the end one has to see what there is. */
private const val PATIENCE = 6000L

/** The sketch is nearly the same as the page. What is not melts into it. */
private const val FADE = 120L

/**
 * What a window shows until its page has drawn itself: the browser needs a second or more to
 * start on a slow phone. `id` is how Rust knows the window, which is not known at once; without
 * it there is a page already.
 */
@SuppressLint("ViewConstructor")
internal class Cover(private val activity: Activity, private val paper: Int, sketch: Future<Sketch?>?, private val id: (() -> Int)?) : View(activity) {
    /** It is ready long before the first frame, or else the frame does without. */
    private val sketch by lazy { runCatching { sketch?.get(100, TimeUnit.MILLISECONDS) }.getOrNull() }
    /** The same when it is on the screen. */
    private var seen: Sketch? = null
    private val before by lazy { previewOf(activity, paper) }
    private val slop = ViewConfiguration.get(activity).scaledTouchSlop
    private val first = cold
    private var frames = 0
    /** Where a finger is, and where the last tap was: the page will get it. */
    private var finger: PointF? = null
    private var tap: PointF? = null
    private var page: WebView? = null
    /** Touches are for the page now. */
    private var gone = false
    /** Who waits for the first frame has been told about it. */
    private var told = false
    private val tell = Runnable {
        if (!told && id != null) {
            told = true
            drawn(activity, id.invoke(), true)
        }
    }

    init {
        cold = false
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
        // Once the browser is there, a page takes no longer than a few frames.
        if (!first && id != null) main.post { drawn(activity, id.invoke(), false) }
    }

    // The system shows a window when the main thread has told it that the first frame is there, and the
    // main thread learns that from the one that draws. After that the browser may take it for itself.
    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        // These versions tell the system and those who asked for it in one go, one after another.
        if (first && id != null && isHardwareAccelerated && Build.VERSION.SDK_INT in 29..32) viewTreeObserver.registerFrameCommitCallback(tell)
    }

    override fun onDraw(canvas: Canvas) {
        canvas.drawColor(paper)
        val edges = edgesOf(ViewCompat.getRootWindowInsets(this))
        seen = sketch?.takeIf { it.fits(width, height, edges) }
        if (seen != null) seen?.draw(canvas)
        else before?.run {
            setBounds(0, edges?.top ?: 0, width, height - (edges?.bottom ?: 0))
            draw(canvas)
        }
        frames++
        if (first && !told) when {
            frames > 1 -> main.post(tell)
            // A frame that comes to nothing is never told of.
            isHardwareAccelerated && Build.VERSION.SDK_INT in 29..32 -> main.postDelayed(tell, 1500)
            // By the second frame it has been told.
            else -> postInvalidateOnAnimation()
        }
        // A page that is there already takes part from the second frame on, see Spare.kt.
        if (id == null && frames == 1) main.postAtFrontOfQueue { pages[activity]?.view?.setWillNotDraw(false) }
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        if (gone) return false
        val from = finger
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> finger = PointF(e.x, e.y)
            MotionEvent.ACTION_MOVE -> if (from != null && hypot(e.x - from.x, e.y - from.y) > slop) finger = null
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                if (from != null && e.actionMasked == MotionEvent.ACTION_UP) {
                    // For this nobody has to wait for the page.
                    if (seen?.closes(from.x, from.y) == true) activity.finish() else tap = from
                }
                finger = null
                page?.let(::leave)
            }
        }
        return true
    }

    /** The page is behind it, ready to be seen. */
    fun leave(page: WebView) {
        this.page = page
        // Another moment does no harm, a touch that ends nowhere does.
        if (finger != null || gone) return
        gone = true
        page.setWillNotDraw(false)
        val remove = Runnable { (parent as? ViewGroup)?.removeView(this) }
        // The system makes a layer of it on its own. With withLayer the main thread would wait for that.
        if (sketch?.still == false) animate().alpha(0f).setDuration(FADE).withEndAction(remove) else remove.run()
        val at = tap ?: return
        tap = null
        val now = SystemClock.uptimeMillis()
        for ((action, time) in listOf(MotionEvent.ACTION_DOWN to now, MotionEvent.ACTION_UP to now + 40)) {
            val e = MotionEvent.obtain(now, time, action, at.x, at.y, 0)
            e.source = InputDevice.SOURCE_TOUCHSCREEN
            page.dispatchTouchEvent(e)
            e.recycle()
        }
    }
}

/**
 * What the system has shown before there was a process of the app, if it has: without a sketch it stays, or it would go
 * and come back with the page. Null when the page has other colours than the system.
 */
@Suppress("DEPRECATION")
private fun previewOf(activity: Activity, paper: Int): Drawable? {
    if (Build.VERSION.SDK_INT < 26 || activity is Popup) return null
    val theme = activity.obtainStyledAttributes(intArrayOf(android.R.attr.windowBackground, android.R.attr.windowDisablePreview, android.R.attr.windowSplashscreenContent))
    val shown = !theme.getBoolean(1, false) && theme.getColor(0, 0) == paper
    return (if (shown) theme.getDrawable(2) else null).also { theme.recycle() }
}

/** Stands over whatever the window will have in it. */
internal fun coverWith(activity: Activity, paper: Int, sketch: Future<Sketch?>?, id: (() -> Int)?) {
    val cover = Cover(activity, paper, sketch, id)
    (activity.window.decorView as ViewGroup).addView(cover, ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
}

/** The page is as it should be, but what it has drawn is still on its way through the browser. */
internal fun uncover(activity: Activity, page: WebView) {
    val decor = activity.window.decorView as ViewGroup
    val cover = (0 until decor.childCount).firstNotNullOfOrNull { decor.getChildAt(it) as? Cover } ?: return
    val leave = {
        cover.leave(page)
        // For the log of the system and whoever measures the start.
        runCatching { activity.reportFullyDrawn() }
        settle()
    }
    if (Build.VERSION.SDK_INT < 23) page.postDelayed(leave, 60)
    else page.postVisualStateCallback(0, object : WebView.VisualStateCallback() {
        override fun onComplete(request: Long) = leave()
    })
}

/** For pages that never tell that they are ready: a very old browser cannot run the app at all. */
internal fun uncoverLater(activity: Activity, page: WebView) {
    page.postDelayed({
        if (!activity.isDestroyed) {
            arrived(activity)
            uncover(activity, page)
        }
    }, PATIENCE)
}
