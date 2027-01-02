package dict.host

import android.animation.TimeInterpolator
import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.res.Configuration
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ColorFilter
import android.graphics.Outline
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.Point
import android.graphics.RectF
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.Drawable
import android.os.Build
import android.view.Gravity
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewOutlineProvider
import android.view.Window
import android.view.WindowInsets
import android.view.WindowManager
import android.view.animation.DecelerateInterpolator
import android.view.inputmethod.InputMethodManager
import android.webkit.WebView
import android.widget.FrameLayout
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.annotation.RequiresApi
import androidx.core.graphics.ColorUtils
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsAnimationCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.doOnLayout
import app.tauri.plugin.JSObject
import java.lang.ref.WeakReference
import java.util.WeakHashMap
import java.util.concurrent.ConcurrentHashMap
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.roundToInt

internal fun settings(context: Context) = context.getSharedPreferences("host", Context.MODE_PRIVATE)

/** A page, and the name of the window that Tauri has made for it. */
internal class Page(val view: WebView, val name: String) {
    /** It has only been asked for: there is nothing to draw, and nobody to tell anything. */
    var empty = false
    /** Sends the browser for it. */
    var ask: Runnable? = null

    fun tell(script: String) {
        if (!empty) view.evaluateJavascript(script, null)
    }
}

/** The page in each window. */
internal val pages = WeakHashMap<Activity, Page>()

/** What pages that are being made will be told, by their names. */
internal val starts = ConcurrentHashMap<String, String>()
/** Windows whose pages have not drawn themselves yet, by the names of the pages. */
internal val coming = mutableMapOf<String, WeakReference<Activity>>()

/** How much of the page the bars of the system cover, in pixels; `buttons` when those at the bottom can be pressed. */
internal class Edges(val top: Int, val bottom: Int, val buttons: Boolean)
internal val edges = WeakHashMap<Activity, Edges>()

/** What is being read in the app, and in which tab: a page that is lost cannot be asked any more. */
internal val reading = WeakHashMap<Activity, Pair<String, Int>>()

/** Whether the volume keys turn pages. */
internal var volumeKeys = false

/** Keys that turn pages: volume keys when the user wants that, and the page keys of e-readers. */
fun turnPage(activity: Activity, event: KeyEvent): Boolean {
    val by = when (event.keyCode) {
        KeyEvent.KEYCODE_VOLUME_DOWN -> if (volumeKeys) 1 else return false
        KeyEvent.KEYCODE_VOLUME_UP -> if (volumeKeys) -1 else return false
        KeyEvent.KEYCODE_PAGE_DOWN -> 1
        KeyEvent.KEYCODE_PAGE_UP -> -1
        else -> return false
    }
    val page = pages[activity] ?: return false
    if (event.action == KeyEvent.ACTION_DOWN) page.tell("window.flipPage && flipPage($by)")
    // The release is taken too, or the system would beep.
    return true
}

/** The colour of the page as it was last time. */
private fun paper(activity: Activity): Int {
    val key = paperKey(activity)
    return settings(activity).getInt(key, Color.parseColor(if (key == "paperNight") "#0a0f0e" else "#f6faf8"))
}

/**
 * Before there is a page: the theme of the app may differ from that of the system, and resources
 * know only the latter. True when it is dark. `id` is that of WryActivity, asked for later; null
 * when the page is not to be made.
 */
fun cover(activity: Activity, id: (() -> Int)?): Boolean {
    val paper = paper(activity)
    activity.window.setBackgroundDrawable(ColorDrawable(paper))
    val text = textOf(activity.intent)
    // A long text is laid out word by word, see `take` in App.svelte, and what becomes of line ends only the page knows.
    val ask = text?.takeIf { activity is Popup && it.length <= 80 && it.count(Char::isWhitespace) < 8 && it.none(Char::isISOControl) }?.let { Ask(it, side(activity)) }
    // The app itself, opened for a word, has other things to show.
    coverWith(activity, paper, if (ask != null || (text == null && activity !is Popup)) Sketch.of(activity, paper, ask) else null, id)
    return ColorUtils.calculateLuminance(paper) < 0.4
}

/**
 * To be called from onNewIntent: another app has sent a word to a window that is there already. A popup that
 * was left with the home button comes back for it, and nobody should see its old word again.
 */
fun renew(activity: Activity) {
    expect(activity)
    val page = pages[activity] ?: return
    if (activity is Popup) {
        if (page.name !in coming) {
            cover(activity, null)
            coming[page.name] = WeakReference(activity)
            uncoverLater(activity, page.view)
        }
        // As in onCreate, after `cover`: its background would be seen in the corners.
        shape(activity)
    }
    tellWord(activity)
}

/**
 * Somebody has not waited for the page and chosen a word on the picture of it, or with null something else. The
 * page opens with that word then, as if it had been there.
 */
internal fun choose(activity: Activity, choice: Choice?) {
    val group = groupOf(activity.intent)
    activity.intent = (if (choice != null) opened(choice.word, choice.tab) else Intent(Intent.ACTION_MAIN)).putExtra(GROUP, group)
    expect(activity)
    // The browser may have to come yet, or be on its way to the page.
    val name = pages[activity]?.name ?: return
    val told = starts[name]
    if (told != null && starts.replace(name, told, startOf(activity).withLooks(activity.applicationContext).toString())) return
    activity.intent.removeExtra(TAKEN)
    tellWord(activity)
}
/** For the app to open this word in this tab. */
internal fun opened(word: String, tab: Int) = Intent(Intent.ACTION_MAIN).putExtra(WORD, word).putExtra(TAB, tab)
/** Whether the page has taken that word and left its first screen. */
internal fun hasLeft(activity: Activity) = textOf(activity.intent) == null && pages[activity]?.let { starts.containsKey(it.name) } == false

/** The page has drawn itself. */
internal fun uncover(name: String) {
    val activity = coming[name]?.get() ?: return
    // They may have come before the page could hear of them.
    tellEdges(activity)
    if (typing[activity] == true) tellKeyboard(activity, true)
    if (textOf(activity.intent) != null) {
        tellWord(activity)
        // Then the page draws itself once more.
        if (activity is Popup || activity.intent.hasExtra(TAB)) return
    } else if (groupOf(activity.intent) != null) tellWord(activity)
    val page = pages[activity]?.view
    if (page != null && coverOf(activity)?.give(page) == true) return
    coming.remove(name)
    page?.let { uncover(activity, it) }
}

/** The page asks for a word whenever its window comes to the front, and sees no difference here. */
private fun tellWord(activity: Activity) {
    pages[activity]?.tell("dispatchEvent(new Event('focus'))")
}

/** The system has other colours now, or another font. An old WebView keeps that to itself, and the page asks for it together with a word. */
fun changed(activity: Activity) = tellWord(activity)

private fun tellEdges(activity: Activity) {
    val now = edges[activity] ?: return
    pages[activity]?.tell("window.setEdges && setEdges(${now.top}, ${now.bottom}, ${now.buttons})")
}

/** The page cannot know it from its height: a small window grows when the keyboard comes, see `shape`. */
private fun tellKeyboard(activity: Activity, up: Boolean) {
    pages[activity]?.tell("window.setKeyboard && setKeyboard($up)")
}

/**
 * Brings the keyboard for the field that has the focus in the page. The browser does that by itself only
 * after a touch. It hears of the field a little later than the page, and until then, or while the window is
 * not in front, the system would refuse. When the reader has gone elsewhere meanwhile, nothing comes.
 */
internal fun bringKeyboard(activity: Activity, tries: Int = 40) {
    val page = pages[activity]?.view ?: return
    // It has come before the page, which gets it with the letters. Or the reader has left the field since then.
    if (coverOf(activity)?.begun != null) return
    page.requestFocus()
    // Before Android 8 the browser does not tell whether there is a field.
    val ready = if (Build.VERSION.SDK_INT >= 26) page.onCheckIsTextEditor() else tries <= 34
    val keyboard = activity.getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager
    if (ready && page.hasWindowFocus() && keyboard.showSoftInput(page, InputMethodManager.SHOW_IMPLICIT)) return
    if (tries > 0) main.postDelayed({ if (!activity.isDestroyed) bringKeyboard(activity, tries - 1) }, 50)
}

/**
 * How far up the keyboard reaches in a window on the whole screen, which has to be ADJUST_RESIZE for this.
 * Before Android 11 the library guesses it from the visible part of the window too, and the system
 * brings that up to date only after it has told the insets: a keyboard that had just gone would stay
 * counted, and the page would keep the height it had above it.
 */
@Suppress("DEPRECATION")
private fun bottomOf(insets: WindowInsetsCompat, keyboard: Int) =
    if (Build.VERSION.SDK_INT >= 30) keyboard else insets.systemWindowInsetBottom

/** What the page is told about its window, see `Start` in backend.ts. */
internal fun startOf(activity: Activity): JSObject {
    val start = JSObject().put("popup", activity is Popup)
    val side = side(activity)
    side?.let { start.put("side", if (it) "top" else "bottom") }
    // There are no bars of the system in a small window.
    val covered = edges[activity] ?: side?.let { Edges(0, 0, false) }
    covered?.let { start.put("edges", JSObject().put("top", it.top).put("bottom", it.bottom).put("buttons", it.buttons)) }
    // Old WebViews do not tell the page about the theme of the system.
    val mode = activity.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
    start.put("night", mode == Configuration.UI_MODE_NIGHT_YES)
    start.put("mark", mark(activity))
    start.put("follows", Build.VERSION.SDK_INT >= 30)
    if (activity !is Popup) groupOf(activity.intent)?.let { start.put("group", it) }
    takeText(activity.intent)?.let {
        start.put("query", it)
        if (activity.intent.hasExtra(TAB)) start.put("tab", activity.intent.getIntExtra(TAB, 0))
    }
    return start
}

/** The rest of it, for which any thread will do. */
internal fun JSObject.withLooks(context: Context) = apply {
    val looks = looks(context)
    put("dynamicColors", looks.colors)
    put("systemFont", looks.font)
}

private fun barsOf(insets: WindowInsetsCompat) = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())

/** How far the bars reach into a window that takes the whole screen. */
internal fun edgesOf(insets: WindowInsetsCompat?) = insets?.let {
    val b = barsOf(it)
    // The thin line for gestures lets touches through, buttons do not.
    Edges(b.top, b.bottom, b.bottom > 0 && it.getInsets(WindowInsetsCompat.Type.tappableElement()).bottom > 0)
}

/** Keeps the page out of the way of the bars of the system, and tells it how high they are. */
private fun place(activity: Activity, content: View, insets: WindowInsetsCompat) {
    val b = barsOf(insets)
    val keyboard = insets.getInsets(WindowInsetsCompat.Type.ime()).bottom
    if (side(activity) == null) {
        // What the page leaves for the bar at the bottom stays behind the keyboard.
        val covered = maxOf(0, bottomOf(insets, keyboard) - b.bottom)
        if (followers[activity]?.hold(covered, insets) == true) return
        content.setPadding(b.left, 0, b.right, covered)
        typing[activity] = covered > 0
        tellKeyboard(activity, covered > 0)
        edges[activity] = edgesOf(insets)!!
    } else {
        content.setPadding(b.left, b.top, b.right, maxOf(b.bottom, keyboard))
        edges[activity] = Edges(0, 0, false)
    }
}

/** Windows with a field at the bottom of the page that goes up together with the keyboard. */
private val followers = WeakHashMap<Activity, Follower>()

internal fun follow(activity: Activity, on: Boolean) {
    if (on == (activity in followers)) return
    val content = activity.findViewById<View>(android.R.id.content)
    val follower = if (on) Follower(activity, content) else null
    if (follower != null) followers[activity] = follower else followers.remove(activity)
    // Older ones do not tell how the keyboard moves.
    if (Build.VERSION.SDK_INT >= 30) ViewCompat.setWindowInsetsAnimationCallback(content, follower)
}

/**
 * The page would get its new height at once, and the field would stand in the middle of the screen before the
 * keyboard is there. So the page keeps its height until then, and moves the field itself, as the keyboard moves.
 */
private class Follower(private val activity: Activity, private val content: View) : WindowInsetsAnimationCompat.Callback(DISPATCH_MODE_STOP) {
    private var moving = false
    /** What the page has not been given yet, and how much of it the keyboard will cover. */
    private var held: WindowInsetsCompat? = null
    private var covered = 0
    private var releasing = false
    private val end = Runnable(::release)

    /** Whether the page has to wait for its new height. */
    fun hold(covered: Int, insets: WindowInsetsCompat): Boolean {
        val first = held == null
        held = null
        if (releasing) return false
        if (covered == 0 || typing[activity] == true || (Build.VERSION.SDK_INT >= 30 && !moving)) {
            main.removeCallbacks(end)
            // It has gone again on its way, or so soon after it that the page has not seen its new height.
            if (covered == 0 && (!first || typing[activity] == true)) pages[activity]?.tell("window.lift && lift(0)")
            return false
        }
        held = insets
        this.covered = covered
        if (first && Build.VERSION.SDK_INT < 30) {
            main.postDelayed(end, USUAL + 40)
            lift(USUAL, DecelerateInterpolator())
        }
        return true
    }

    private fun release() {
        main.removeCallbacks(end)
        moving = false
        val insets = held ?: return
        releasing = true
        place(activity, content, insets)
        releasing = false
    }

    private fun lift(time: Long, pace: TimeInterpolator?) {
        val way = (0..STEPS).map { it.toFloat() / STEPS }.map { pace?.getInterpolation(it) ?: it }
        val page = pages[activity]?.takeUnless { it.empty }?.view ?: return release()
        // The keyboard may have come for another field.
        page.evaluateJavascript("window.lift ? lift($covered, $time, $way) : false") { if (it != "true") release() }
    }

    private fun ofKeyboard(animation: WindowInsetsAnimationCompat) = animation.typeMask and WindowInsetsCompat.Type.ime() != 0

    override fun onPrepare(animation: WindowInsetsAnimationCompat) {
        if (ofKeyboard(animation)) moving = true
    }
    override fun onStart(animation: WindowInsetsAnimationCompat, bounds: WindowInsetsAnimationCompat.BoundsCompat): WindowInsetsAnimationCompat.BoundsCompat {
        if (held != null && ofKeyboard(animation)) lift(animation.durationMillis, animation.interpolator)
        return bounds
    }
    override fun onProgress(insets: WindowInsetsCompat, running: List<WindowInsetsAnimationCompat>) = insets
    override fun onEnd(animation: WindowInsetsAnimationCompat) {
        if (ofKeyboard(animation)) release()
    }
}
/** As long as the page takes when it goes ahead of the keyboard, see `guess` in App.svelte. */
private const val USUAL = 220L
private const val STEPS = 12

/**
 * Lets the page go behind the bars of the system. enableEdgeToEdge does the same, but it also sets the colours of
 * the bars, and Android tells its own process about every one while the main thread waits. Ours are in the theme, and
 * so is it that they get no shade.
 */
@RequiresApi(29)
fun edges(activity: Activity, dark: Boolean) {
    val window = activity.window
    WindowCompat.setDecorFitsSystemWindows(window, false)
    WindowCompat.getInsetsController(window, window.decorView).apply {
        isAppearanceLightStatusBars = !dark
        isAppearanceLightNavigationBars = !dark
    }
    window.attributes.layoutInDisplayCutoutMode = if (Build.VERSION.SDK_INT >= 30) {
        WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
    } else {
        WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
    }
}

/** What every window with the interface needs. `name` is the one that Tauri gave to it. */
fun prepare(activity: Activity, webView: WebView, name: String) {
    join(activity, webView, name)
    starts[name] = startOf(activity).withLooks(activity.applicationContext).toString()
    pages.getValue(activity).empty = true
    webView.setWillNotDraw(true)
}

/**
 * The page of a window has begun to come. For its first frame the browser sets up the graphics, and the main thread
 * waits for that. It may do so now, while the page reads itself, but not before it has asked for the page.
 */
fun arrived(activity: Activity) {
    val page = pages[activity] ?: return
    if (!page.empty) return
    page.empty = false
    page.view.setWillNotDraw(false)
}

/**
 * wry sends a new page its address through the queue of the page, which goes on when that is in a window, behind all
 * that has gathered there. So the address waits here until the page can do with it. True when it is one.
 */
fun keep(page: WebView, ask: Runnable): Boolean {
    val own = pages.values.find { it.view === page && it.empty && it.ask == null } ?: return false
    own.ask = ask
    return true
}

/** Where the page of a window stands. */
class Room(private val activity: Activity) : FrameLayout(activity) {
    /** Everything that a page needs before it gets its address is there. */
    fun take(page: View) {
        // The page knows its size from the beginning.
        if (width > 0 && height > 0) {
            page.measure(MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(height, MeasureSpec.EXACTLY))
            page.layout(0, 0, width, height)
        }
        // The rest can be done while the browser is on its way.
        pages[activity]?.ask?.run()
        addView(page, 0, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
        // They may have been handed out before the page was ready.
        ViewCompat.requestApplyInsets(this)
    }
}

/** Brings a window and its page together. */
internal fun join(activity: Activity, webView: WebView, name: String) {
    // Sounds start after a tap in an article frame, which the page itself
    // does not count as its own user gesture.
    webView.settings.mediaPlaybackRequiresUserGesture = false
    // The app may use the internet, its pages may not: pictures are loaded in Pictures.kt.
    // Whatever a script of a dictionary finds to get around the policy of its page, it stays here.
    val debug = activity.applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0
    webView.settings.blockNetworkLoads = !debug
    // The page scrolls inside of itself. These would never be seen, but fade out a second after every
    // start, and the whole page is drawn again for each step of that.
    webView.isVerticalScrollBarEnabled = false
    webView.isHorizontalScrollBarEnabled = false
    // Android darkens the whole page after a key on a real keyboard.
    if (Build.VERSION.SDK_INT >= 26) webView.defaultFocusHighlightEnabled = false

    // Until the page is drawn there would be a white flash.
    webView.setBackgroundColor(paper(activity))

    // The page is drawn under the system bars and leaves room for them itself. Older
    // WebViews do not tell it about them, so it is told from here.
    val content = activity.findViewById<View>(android.R.id.content)
    ViewCompat.setOnApplyWindowInsetsListener(content) { v, insets ->
        place(activity, v, insets)
        tellEdges(activity)
        WindowInsetsCompat.CONSUMED
    }
    // The window is there already, and the page should not have to move in it.
    val insets = ViewCompat.getRootWindowInsets(activity.window.decorView)
    if (insets != null) place(activity, content, insets)
    // The system may have left room for the keyboard already, so only the whole window hears of it.
    if (activity is Popup) ViewCompat.setOnApplyWindowInsetsListener(activity.window.decorView) { v, insets ->
        val keyboard = insets.getInsets(WindowInsetsCompat.Type.ime()).bottom > insets.getInsets(WindowInsetsCompat.Type.navigationBars()).bottom
        if (keyboard != (typing[activity] ?: false)) {
            typing[activity] = keyboard
            // A small window: on the whole screen the listener above tells it.
            if (side(activity) != null) tellKeyboard(activity, keyboard)
            v.post { shape(activity) }
        }
        ViewCompat.onApplyWindowInsets(v, insets)
    }
    pages[activity] = Page(webView, name)
    coming[name] = WeakReference(activity)
    uncoverLater(activity, webView)
    touches(activity, webView)
    takeBack(activity)
}

/**
 * The back button asks the page, which knows its own history better than the
 * WebView: that one skips pages opened without a touch. Tauri has a handler of
 * its own, for a single window; nobody tells it about the history, so it is off.
 */
private fun takeBack(activity: Activity) {
    fun leave() {
        if (activity is Popup) activity.finish() else activity.moveTaskToBack(true)
    }
    (activity as ComponentActivity).onBackPressedDispatcher.addCallback(activity, object : OnBackPressedCallback(true) {
        // Between two pages there is none, see `lost` in Spare.kt.
        override fun handleOnBackPressed() = pages[activity]?.view?.evaluateJavascript("window.goBack ? goBack() : false") { if (it != "true") leave() } ?: leave()
    })
}

/**
 * Two fingers may rest on different articles, and then no article sees both.
 * ScaleGestureDetector would only notice fingers that are 27 mm apart.
 */
@SuppressLint("ClickableViewAccessibility")
private fun touches(activity: Activity, webView: WebView) {
    val drag = Drag(activity, webView)
    val slop = ViewConfiguration.get(webView.context).scaledTouchSlop
    var start = 0f
    var taken = false
    var downX = 0f
    var downY = 0f
    webView.setOnTouchListener { view, e ->
        if (drag.take(e)) return@setOnTouchListener true
        val span = if (e.pointerCount == 2) hypot(e.getX(0) - e.getX(1), e.getY(0) - e.getY(1)) else 0f
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                taken = false
                start = 0f
                downX = e.x
                downY = e.y
            }
            MotionEvent.ACTION_POINTER_DOWN -> if (!taken) start = span
            MotionEvent.ACTION_MOVE -> if (span > 0 && start > 0) {
                if (!taken && abs(span - start) > slop) {
                    taken = true
                    start = span
                    // The page must not scroll meanwhile.
                    cancel(view, e)
                    // Between the fingers is the article that they mean.
                    val y = (e.getY(0) + e.getY(1)) / 2 / view.resources.displayMetrics.density
                    webView.evaluateJavascript("window.pinch && pinch(0, $y)", null)
                }
                if (taken) webView.evaluateJavascript("window.pinch && pinch(${span / start})", null)
            }
            // A finger lifted and put down again would make the size jump.
            MotionEvent.ACTION_POINTER_UP -> start = 0f
            // While the browser selects text for a finger that is held, the page does not learn that it is lifted.
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> if (e.eventTime - e.downTime > 300) {
                val far = hypot(e.x - downX, e.y - downY) / view.resources.displayMetrics.density
                webView.evaluateJavascript("window.lifted && lifted($far)", null)
            }
        }
        taken
    }
}

/** Set on the intent of a popup that the user has moved to the other side. */
private const val SIDE = "side"

/** A reader that asks for more of the screen than this from the bottom does not mean the room beside the word. */
private const val MOST = 0.7

/** Windows with the keyboard in them. Popups take all the room above it then. */
private val typing = WeakHashMap<Activity, Boolean>()

/** Whether the user or the reader wants words from other apps on the whole screen. */
private fun isFull(activity: Activity): Boolean {
    val intent = activity.intent
    // Readers in full screen say so along with the place, meaning only the bar with the clock.
    val placed = intent.hasExtra("EXTRA_GRAVITY") || intent.hasExtra("EXTRA_HEIGHT")
    return settings(activity).getBoolean("popupFull", false) || (!placed && intent.getBooleanExtra("EXTRA_FULLSCREEN", false))
}

/**
 * The side of the screen that a reader asked for, or null when it did not.
 * The menu of selected text and "Share" tell nothing but the text. Librera asks
 * for three quarters of the screen from the bottom wherever the word is, and
 * names no margins. Moon+ Reader does name them, and its height is the room
 * between the word and the edge, which may be nearly the whole screen (so says
 * the Ciyue dictionary; Moon+ Reader itself is closed).
 */
private fun asked(activity: Activity): Boolean? {
    val intent = activity.intent
    val height = intent.getIntExtra("EXTRA_HEIGHT", 0)
    val margins = intent.hasExtra("EXTRA_MARGIN_TOP") || intent.hasExtra("EXTRA_MARGIN_BOTTOM")
    return when (intent.getIntExtra("EXTRA_GRAVITY", 0) and Gravity.VERTICAL_GRAVITY_MASK) {
        Gravity.TOP -> true
        Gravity.BOTTOM -> if (!margins && height > screen(activity).height * MOST) null else false
        // ColorDict itself stands at the bottom when only the height is told.
        0 -> if (height > 0) false else null
        else -> null
    }
}

/** What a popup leaves free beside it. */
private fun margin(activity: Activity) = (8 * activity.resources.displayMetrics.density).toInt()

/** The usual height of a popup: a bit less than half of the screen, whichever side it stands at. */
private fun half(activity: Activity) = screen(activity).run { height / 2 - maxOf(top, bottom) } - margin(activity)

/** The height that the user has pulled the popup to, as a part of the screen. Missing for the usual one. */
private const val HEIGHT = "popupHeight"

/** The height of every popup, wherever the word is. */
private fun chosen(activity: Activity): Int {
    val part = settings(activity).getFloat(HEIGHT, 0f)
    return if (part > 0) (screen(activity).height * part).roundToInt() else half(activity)
}

/** All that a popup may take between the bars. */
private fun room(activity: Activity) = screen(activity).run { height - top - bottom } - 2 * margin(activity)

/** The page counts in larger pixels, and the first screen is drawn from the lower edge up, see Sketch.kt. */
private fun fit(activity: Activity, height: Int): Int {
    val dp = activity.resources.displayMetrics.density
    return floor(floor(height.coerceAtLeast((220 * dp).toInt()).coerceAtMost(room(activity)) / dp) * dp).toInt()
}

/** How far from its edge of the screen a popup stands, `edge` being what the reader wants. */
private fun away(activity: Activity, top: Boolean, edge: Int) =
    if (edge > 0) edge.coerceAtLeast(bar(activity, top)) else bar(activity, top) + margin(activity)

private fun bar(activity: Activity, top: Boolean) = screen(activity).let { if (top) it.top else it.bottom }

private fun edge(activity: Activity, top: Boolean) = activity.intent.getIntExtra(if (top) "EXTRA_MARGIN_TOP" else "EXTRA_MARGIN_BOTTOM", 0)

/**
 * The side that a reader asked for, or the other one when the word would be covered there. Only a reader that
 * names margins tells where the word is: its height ends at the word. Less than half of the screen on one side
 * of the word means more than half on the other, and with half of it on this side the other has no more. The height of the others may be just a size they like, and the
 * side is then the right one.
 */
private fun clear(activity: Activity): Boolean? {
    val top = asked(activity) ?: return null
    val intent = activity.intent
    val height = intent.getIntExtra("EXTRA_HEIGHT", 0)
    if (height <= 0 || !(intent.hasExtra("EXTRA_MARGIN_TOP") || intent.hasExtra("EXTRA_MARGIN_BOTTOM"))) return top
    val edge = edge(activity, top)
    return if (height + edge - away(activity, top, edge) < minOf(half(activity), chosen(activity))) !top else top
}

private fun moved(activity: Activity) = activity.intent.run { if (hasExtra(SIDE)) getBooleanExtra(SIDE, false) else null }

/** Whether a popup stands at the top; null when it takes the whole screen. */
internal fun side(activity: Activity): Boolean? = when {
    activity !is Popup || isFull(activity) -> null
    else -> moved(activity) ?: clear(activity) ?: settings(activity).getBoolean("popupTop", false)
}

/** The screen with its bars: at the top with the clock, at the bottom with the buttons. */
private class Screen(val width: Int, val height: Int, val top: Int, val bottom: Int)

/** As they were when the activities had these configurations: the system has to be asked for most of it. */
private val screens = WeakHashMap<Activity, Pair<Configuration, Screen>>()

private fun screen(activity: Activity): Screen {
    val now = activity.resources.configuration
    screens[activity]?.let { (then, screen) -> if (then == now) return screen }
    return measure(activity).also { screens[activity] = Configuration(now) to it }
}

@Suppress("DEPRECATION")
private fun measure(activity: Activity): Screen {
    if (Build.VERSION.SDK_INT >= 30) {
        val manager = activity.windowManager
        val whole = manager.maximumWindowMetrics
        // Not those of the window: a small one has no bars over it.
        val bars = whole.windowInsets.getInsetsIgnoringVisibility(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
        val bounds = (if (activity.isInMultiWindowMode) manager.currentWindowMetrics else whole).bounds
        return Screen(bounds.width(), bounds.height(), bars.top, bars.bottom)
    }
    val res = activity.resources
    fun bar(name: String) = res.getIdentifier(name, "dimen", "android").let { if (it > 0) res.getDimensionPixelSize(it) else 0 }
    val size = Point()
    activity.windowManager.defaultDisplay.apply {
        if (Build.VERSION.SDK_INT >= 24 && activity.isInMultiWindowMode) getSize(size) else getRealSize(size)
    }
    // The buttons may be keys on the case.
    val buttons = !ViewConfiguration.get(activity).hasPermanentMenuKey()
    return Screen(size.x, size.y, bar("status_bar_height"), if (buttons) bar("navigation_bar_height") else 0)
}

/**
 * Size and place of the popup. It must not cover the word it is about, and it
 * has the same size each time. So it takes no more than half of the screen,
 * unless the user has pulled it higher by a corner: a word in the other half
 * stays visible. Readers with the ColorDict interface
 * say where the word is, and the popup goes to the side with more room. For the
 * others one touch moves it from one half to the other.
 */
fun shape(activity: Activity) {
    val window = activity.window
    val intent = activity.intent
    val top = side(activity)
    // On the whole screen the page leaves room for the system bars itself, as in the app.
    WindowCompat.setDecorFitsSystemWindows(window, top != null)
    @Suppress("DEPRECATION")
    window.setSoftInputMode(if (top == null) WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE else WindowManager.LayoutParams.SOFT_INPUT_ADJUST_UNSPECIFIED)
    if (top == null) {
        // The page has a shade of its own under the buttons.
        if (Build.VERSION.SDK_INT >= 29) window.isNavigationBarContrastEnforced = false
        window.clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND)
        return
    }
    val screen = screen(activity)
    val dp = activity.resources.displayMetrics.density
    val margin = margin(activity)
    val reader = asked(activity)
    // The margin is about the side that the reader chose, the width about both.
    val away = away(activity, top, if (moved(activity) == null && reader == top) edge(activity, top) else 0)
    val whole = fit(activity, if (typing[activity] == true) room(activity) else chosen(activity))
    val width = intent.getIntExtra("EXTRA_WIDTH", 0).takeIf { reader != null && it > 0 } ?: minOf(screen.width - 2 * margin, (560 * dp).toInt())
    val across = (intent.getIntExtra("EXTRA_GRAVITY", 0) and Gravity.HORIZONTAL_GRAVITY_MASK).takeIf { reader != null && it != 0 } ?: Gravity.CENTER_HORIZONTAL
    window.setLayout(minOf(width, screen.width), whole)
    window.attributes = window.attributes.apply {
        gravity = across or if (top) Gravity.TOP else Gravity.BOTTOM
        x = when (across) {
            Gravity.LEFT -> intent.getIntExtra("EXTRA_MARGIN_LEFT", 0)
            Gravity.RIGHT -> intent.getIntExtra("EXTRA_MARGIN_RIGHT", 0)
            else -> 0
        }
        y = away
        // The text stays readable.
        dimAmount = 0.2f
    }
    window.addFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND)
    // A window has corners of its own only while its background can be seen through, so the colour comes after that.
    window.setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
    window.decorView.setBackgroundColor(paper(activity))
    // Before it has a size, every touch is outside of it.
    window.decorView.doOnLayout { activity.setFinishOnTouchOutside(true) }
    window.decorView.outlineProvider = object : ViewOutlineProvider() {
        override fun getOutline(view: View, outline: Outline) = outline.setRoundRect(0, 0, view.width, view.height, 24 * dp)
    }
    window.decorView.clipToOutline = true
    corners.getOrPut(activity) { Corners(window.decorView) }.show(!top, ColorUtils.calculateLuminance(paper(activity)) < 0.4)
}

private val corners = WeakHashMap<Activity, Corners>()

/** Marks the corners by which a popup is pulled higher or lower: those towards the middle of the screen. */
private class Corners(view: View) : Drawable() {
    private val dp = view.resources.displayMetrics.density
    private var upper = false
    private val pen = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeWidth = 2.5f * dp
    }

    init {
        // Above the first screen and the page. A foreground of the window would make it ask its background again
        // whether it can be seen through, and there would be black behind the round corners.
        view.overlay.add(this)
        view.addOnLayoutChangeListener { _, left, top, right, bottom, _, _, _, _ -> setBounds(0, 0, right - left, bottom - top) }
        setBounds(0, 0, view.width, view.height)
    }

    fun show(upper: Boolean, dark: Boolean) {
        this.upper = upper
        pen.color = if (dark) 0x80ffffff.toInt() else 0x66000000
        invalidateSelf()
    }

    override fun draw(canvas: Canvas) {
        // They follow the round corners of the window.
        val gap = 6 * dp
        val size = 2 * (24 * dp - gap)
        val top = if (upper) gap else bounds.height() - gap - size
        val right = bounds.width() - gap - size
        canvas.drawArc(RectF(gap, top, gap + size, top + size), if (upper) 200f else 110f, 50f, false, pen)
        canvas.drawArc(RectF(right, top, right + size, top + size), if (upper) 290f else 20f, 50f, false, pen)
    }

    override fun setAlpha(alpha: Int) = Unit
    override fun setColorFilter(filter: ColorFilter?) = Unit
    @Deprecated("Deprecated in Java")
    override fun getOpacity() = PixelFormat.TRANSLUCENT
}

/** Moves the popup to the top or to the bottom, from wherever a finger has left it. */
internal fun dock(activity: Activity, top: Boolean, smooth: Boolean) {
    val before = side(activity) ?: return
    val window = activity.window
    val from = window.attributes.y
    // Where nobody tells the place, the next word will most likely want the same one.
    if (asked(activity) == null) settings(activity).edit().putBoolean("popupTop", top).apply()
    if (before != top) activity.intent.putExtra(SIDE, top)
    shape(activity)
    if (!smooth) return
    val to = window.attributes.y
    val start = if (before == top) from else screen(activity).height - window.attributes.height - from
    ValueAnimator.ofInt(start, to).apply {
        duration = 180
        interpolator = DecelerateInterpolator()
        addUpdateListener { if (!activity.isFinishing) place(window, it.animatedValue as Int) }
        start()
    }
}

private fun place(window: Window, y: Int) {
    window.attributes = window.attributes.apply { this.y = y }
}

/** Keeps the height that a finger has pulled the popup to, for all that come after it. */
private fun pulled(activity: Activity, top: Boolean) {
    val height = activity.window.attributes.height
    // The usual height is found again without a button for it.
    val usual = abs(height - fit(activity, half(activity))) < margin(activity)
    // `fit` rounds down, and one more keeps it from taking a step off each time.
    settings(activity).edit().apply { if (usual) remove(HEIGHT) else putFloat(HEIGHT, (height + 1f) / screen(activity).height) }.apply()
    // This one stays at its side, even if one of this height would have been opened at the other.
    if (side(activity) != top) activity.intent.putExtra(SIDE, top)
    shape(activity)
}

/** Follows a finger that holds the popup by the strip at its top, or pulls it by a corner. */
private class Drag(private val activity: Activity, private val webView: WebView) {
    private val dp = activity.resources.displayMetrics.density
    private val slop = ViewConfiguration.get(activity).scaledTouchSlop
    private var armed = false
    private var moving = false
    /** It is held by a corner, and not by the strip. */
    private var pulls = false
    private var across = 0f
    private var finger = 0f
    private var from = 0

    private fun atCorner(e: MotionEvent, top: Boolean) =
        (e.x < CORNER_WIDTH * dp || e.x > webView.width - CORNER_WIDTH * dp) &&
            (if (top) e.y > webView.height - CORNER_HEIGHT * dp else e.y < CORNER_HEIGHT * dp)

    /** True when the page should not see the touch. */
    fun take(e: MotionEvent): Boolean {
        val top = side(activity) ?: return false
        val by = e.rawY - finger
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                pulls = atCorner(e, top)
                armed = (pulls || e.y < GRIP * dp) && typing[activity] != true
                moving = false
                across = e.rawX
                finger = e.rawY
                from = activity.window.attributes.run { if (pulls) height else y }
            }
            MotionEvent.ACTION_MOVE -> if (armed) {
                // There are buttons in the corners, and bars that are swiped sideways.
                if (pulls && !moving && abs(e.rawX - across) > maxOf(slop.toFloat(), abs(by))) armed = false
                if (armed && !moving && abs(by) > slop) {
                    moving = true
                    cancel(webView, e)
                }
                if (moving && pulls) {
                    val height = fit(activity, from + (if (top) by else -by).toInt())
                    val window = activity.window
                    if (height != window.attributes.height) window.setLayout(window.attributes.width, height)
                } else if (moving) {
                    val room = screen(activity).height - activity.window.attributes.height
                    place(activity.window, (from + (if (top) by else -by).toInt()).coerceIn(0, maxOf(0, room)))
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> if (moving) {
                armed = false
                moving = false
                if (pulls) {
                    pulled(activity, top)
                    return true
                }
                // A short pull is enough.
                val far = e.actionMasked == MotionEvent.ACTION_UP && (if (top) by else -by) > 48 * dp
                webView.evaluateJavascript("window.dockPopup && dockPopup(${top != far})", null)
                return true
            }
        }
        return moving
    }

    companion object {
        /** Height of Grip.svelte. */
        const val GRIP = 26
        /** Low enough to leave most of the buttons, and of an article without them, alone. */
        const val CORNER_WIDTH = 48
        const val CORNER_HEIGHT = 32
    }
}

/** The page forgets the touch that began in it. */
private fun cancel(view: View, e: MotionEvent) {
    val cancel = MotionEvent.obtain(e).apply { action = MotionEvent.ACTION_CANCEL }
    view.onTouchEvent(cancel)
    cancel.recycle()
}

/** The colour of the page, known before the page is. Kept apart for the light and the dark system. */
internal fun paperKey(context: Context): String {
    val mode = context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
    return if (mode == Configuration.UI_MODE_NIGHT_YES) "paperNight" else "paperDay"
}
