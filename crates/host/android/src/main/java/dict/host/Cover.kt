package dict.host

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.graphics.Canvas
import android.graphics.PointF
import android.graphics.drawable.Drawable
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.text.InputType
import android.util.TypedValue
import android.view.Gravity
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.webkit.WebView
import android.widget.EditText
import android.widget.FrameLayout
import androidx.core.view.ViewCompat
import androidx.core.widget.doAfterTextChanged
import org.json.JSONObject
import java.util.concurrent.Future
import java.util.concurrent.TimeUnit
import kotlin.math.ceil
import kotlin.math.hypot

internal val main = Handler(Looper.getMainLooper())

/** No window has been there yet, and the browser has not been started. */
internal var cold = true
    private set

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
    /** Where somebody types who does not wait for the page, and whether they have sent it off with the key for that. */
    private var field: EditText? = null
    private var sent = false
    /** The last word that somebody has chosen without waiting for the page. */
    private var chosen: Choice? = null
    /** What the page has been told about it. */
    private var given: String? = null
    /** What it does not have to be told: with the setting for that the app opens ready for typing, and so does its page. */
    var begun: String? = null
        private set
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
        if (seen?.keyboard == true && begun == null) post(::begin)
        // A page that is there already takes part from the second frame on, see Spare.kt.
        if (id == null && frames == 1) main.postAtFrontOfQueue { pages[activity]?.view?.setWillNotDraw(false) }
    }

    /** Nobody has to tap the field. The system gives a keyboard only to the window in front. */
    private fun begin() {
        val place = seen?.takeIf { it.keyboard && hasWindowFocus() }?.field ?: return
        if (begun != null || gone || tap != null || chosen != null || field != null) return
        type(place)
        begun = now()
    }
    override fun onWindowFocusChanged(focused: Boolean) {
        super.onWindowFocusChanged(focused)
        // Only after this the keyboard hears of the window.
        if (focused) post(::begin)
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        if (gone) return false
        val from = finger
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                finger = PointF(e.x, e.y)
                press(seen?.choiceAt(e.x, e.y))
            }
            MotionEvent.ACTION_MOVE -> if (from != null && hypot(e.x - from.x, e.y - from.y) > slop) {
                finger = null
                press(chosen)
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                if (from != null && e.actionMasked == MotionEvent.ACTION_UP) {
                    // For these nobody has to wait for the page.
                    val place = seen?.field?.takeIf { it.area.contains(from.x, from.y) }
                    val choice = seen?.choiceAt(from.x, from.y)
                    if (seen?.closes(from.x, from.y) == true) activity.finish()
                    else if (place != null) {
                        choose(null)
                        type(place)
                        warmUp()
                    }
                    // Otherwise the page is not at its first screen any more.
                    else if (given == null && (choice != null || chosen == null || !hasLeft(activity))) {
                        stopTyping()
                        choose(choice)
                        tap = if (choice == null) from else null
                    }
                }
                finger = null
                press(chosen)
                page?.let(::leave)
            }
        }
        return true
    }

    /** The row of a word looks as it does in the page, until there is something else to be seen. */
    private fun press(choice: Choice?) {
        if (seen?.pressed == choice) return
        seen?.pressed = choice
        invalidate()
    }
    private fun choose(choice: Choice?) {
        if (chosen == choice) return
        chosen = choice
        choose(activity, choice)
    }

    private val keyboard get() = activity.getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager

    /** The keyboard comes at once, and the letters stand where the page will have them. */
    @SuppressLint("RtlHardcoded")
    private fun type(at: Field) {
        val edit = EditText(activity)
        // The keyboard hears the same from the browser.
        edit.inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_WEB_EDIT_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        edit.imeOptions = EditorInfo.IME_ACTION_SEARCH or EditorInfo.IME_FLAG_NO_FULLSCREEN
        if (Build.VERSION.SDK_INT >= 26) edit.importantForAutofill = IMPORTANT_FOR_AUTOFILL_NO
        edit.background = null
        edit.typeface = at.pen.typeface
        edit.paintFlags = at.pen.flags
        edit.setTextSize(TypedValue.COMPLEX_UNIT_PX, at.pen.textSize)
        edit.setTextColor(at.pen.color)
        if (Build.VERSION.SDK_INT >= 29) edit.textCursorDrawable?.mutate()?.setTint(at.pen.color)
        edit.includeFontPadding = false
        edit.gravity = Gravity.TOP or if (at.rtl) Gravity.RIGHT else Gravity.LEFT
        // It has whole pixels inside, so what is left of them moves it as a whole.
        val rise = edit.paint.fontMetricsInt.ascent
        val (left, down) = listOf(at.left, at.line - at.area.top + rise).map { ceil(it).toInt() }
        edit.setPadding(left, down, at.right.toInt(), 0)
        edit.x = at.area.left + at.left - left
        edit.y = at.line + rise - down
        edit.doAfterTextChanged {
            typed()
            guess(edit.text.toString())
        }
        edit.setOnEditorActionListener { _, _, _ ->
            sent = true
            expect(edit.text.trim().toString())
            keyboard.hideSoftInputFromWindow(windowToken, 0)
        }
        field = edit
        val place = FrameLayout.LayoutParams(at.area.width().toInt(), at.area.height().toInt(), Gravity.TOP or Gravity.LEFT)
        (parent as ViewGroup).addView(edit, place)
        edit.requestFocus()
        keyboard.showSoftInput(edit, 0)
        typed()
    }

    private fun typed() {
        seen?.typed = field?.text
        invalidate()
    }

    private fun stopTyping() {
        val edit = field ?: return
        field = null
        keyboard.hideSoftInputFromWindow(windowToken, 0)
        (parent as ViewGroup).removeView(edit)
        typed()
    }

    /**
     * Whoever has begun to type goes on in the page. True when it did not know all of that yet: once it has drawn itself
     * with it, it says so again. The letters come here until then, or nobody would see them.
     */
    fun give(page: WebView): Boolean {
        val now = now() ?: return false
        if (now == (given ?: begun)) return false.also { page.requestFocus() }
        given = now
        page.evaluateJavascript("window.typed && typed($now)", null)
        return true
    }

    private fun now() = field?.run { "${JSONObject.quote(text.toString())}, $selectionStart, $selectionEnd, $sent" }

    /** The page is behind it, ready to be seen. */
    fun leave(page: WebView) {
        this.page = page
        // Another moment does no harm, a touch that ends nowhere does.
        if (finger != null || gone) return
        gone = true
        page.setWillNotDraw(false)
        // Unless it has never heard of that.
        if (give(page)) page.requestFocus()
        val all = listOfNotNull(field, this)
        val remove = Runnable { all.forEach { (it.parent as? ViewGroup)?.removeView(it) } }
        // The system makes a layer of it on its own. With withLayer the main thread would wait for that.
        if (sketch?.still == false) all.forEach { it.animate().alpha(0f).setDuration(FADE).withEndAction(remove) } else remove.run()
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

internal fun coverOf(activity: Activity) = (activity.window.decorView as ViewGroup).run { (0 until childCount).firstNotNullOfOrNull { getChildAt(it) as? Cover } }

/** The page is as it should be, but what it has drawn is still on its way through the browser. */
internal fun uncover(activity: Activity, page: WebView) {
    val cover = coverOf(activity) ?: return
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
        if (!activity.isDestroyed && pages[activity]?.view === page) {
            arrived(activity)
            uncover(activity, page)
        }
    }, PATIENCE)
}
