package dict.host

import android.app.Activity
import android.content.Context
import android.content.res.Configuration
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import android.os.Build
import android.text.TextPaint
import androidx.core.graphics.PathParser
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.Calendar
import java.util.concurrent.FutureTask
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.round

/** The word that a popup is opened for, and the end of the screen that it stands at, see `side`. */
internal class Ask(val word: String, val top: Boolean?)

private typealias Part = (Canvas) -> Unit

/** A word on the screen that a tap opens: that of a tab, which has a number, or a recent one, which has none. */
internal class Choice(val area: RectF, val word: String, val tab: Int)

/** The place for a word to look up, and how its letters stand there: where in it they begin, on which line, and from which side. */
internal class Field(val area: RectF, val left: Float, val right: Float, val line: Float, val pen: TextPaint, val rtl: Boolean)

/** Which numbers can be read here. The same is in cover.ts. */
private const val FORMAT = 7

/**
 * The first screen as the page has described it for the time before there is a browser. What the
 * numbers mean is in cover.ts. Whatever is not as it was then, there is no sketch: an empty screen
 * is better than one that changes a moment later. With `ask` it is the popup, as far as it is known.
 */
internal class Sketch private constructor(private val file: JSONObject, private val ask: Ask?, group: String?) {
    private val scale = file.getDouble("scale").toFloat()
    private val step = file.getDouble("step").toFloat()
    /** On electronic ink nothing fades. */
    val still = file.getBoolean("still")
    /** Whether the app opens ready for typing. Then this is how it looks above the keyboard, with the ring. */
    val keyboard = file.optBoolean("keyboard")
    /** The letters of the page for each weight, told by the width of its texts: the system may have been given others, which not every browser follows. */
    private val faces = texts().groupBy { it.getInt(5) }.mapValues { (weight, all) ->
        val some = all.sortedByDescending { it.getDouble(7) }.take(3)
        candidates(weight).first { face -> some.all { abs(widthOf(it.getString(3), paint(it, face)) / scale - it.getDouble(7)) < max(0.2, it.getDouble(7) * 0.003) } }
    }
    /** The name of the group in use, when the app is being opened in another one: only the page knows the name of that. */
    private val wrong = file.optString("name").takeIf { group != null && group != file.optString("group") }
    private val usual: Look
    /** Where one may type without waiting for the page. */
    val field = file.optJSONArray("field")?.let(::fieldOf)
    /** What is typed there, and null while nobody does. */
    var typed: CharSequence? = if (keyboard) "" else null
    private val choices: List<Choice>
    private val soft by lazy { paint(file.getString("soft"))!! }
    /** The one with a finger on it, or the last. */
    var pressed: Choice? = null
    /** For a word that no dictionary has. That is rare, and mostly known by the time this is made. */
    private val missing by lazy { look(file.getJSONObject("missing")) }
    /** Where the lower edge is, in pixels of the screen. */
    private var low = 0f

    /** What is there, and what of it is measured from the lower edge. */
    private class Look(val parts: List<Part>, val feet: List<Part>)

    init {
        if (ask == null) {
            val now = Calendar.getInstance().run { get(Calendar.YEAR) * 10000 + get(Calendar.MONTH) * 100 + 100 + get(Calendar.DAY_OF_MONTH) }
            val today = file.getJSONArray("days").arrays().last { it.getInt(0) <= now }
            // The list stands lower on days when there is something above it.
            val down = today.getDouble(1).toFloat()
            usual = Look(parts(file.getJSONArray("list"), down) + parts(today.getJSONArray(2)) + parts(file.getJSONArray("bars")), emptyList())
            choices = file.getJSONArray("choices").arrays().map { choice(it, if (it.getInt(5) == 0) down else 0f) }
        } else {
            choices = emptyList()
            val words = file.getJSONArray("kept")
            val kept = (0 until words.length()).any { words.getString(it) == ask.word }
            usual = look(file, file.getJSONArray("stars").getJSONObject(if (kept) 1 else 0))
            if (isMissing(ask.word)) missing
        }
    }

    /** The bars of a popup, and the strip that it is held by. */
    private fun look(vararg bars: JSONObject): Look {
        val grip = ask!!.top?.let { part(file.getJSONArray("grip").getJSONArray(if (it) 1 else 0)) }
        return Look(bars.flatMap { parts(it.getJSONArray("head")) } + listOfNotNull(grip), bars.flatMap { parts(it.getJSONArray("foot")) })
    }

    fun draw(canvas: Canvas) {
        val look = if (ask != null && isMissing(ask.word)) missing else usual
        pressed?.takeIf { it.tab == 0 }?.let { canvas.drawRect(it.area, soft) }
        look.parts.forEach { it(canvas) }
        canvas.save()
        canvas.translate(0f, low)
        look.feet.forEach { it(canvas) }
        canvas.restore()
        if (typed != null && !keyboard) ring(canvas)
    }

    /** Whether this is a place on the cross that closes a popup. */
    fun closes(x: Float, y: Float): Boolean {
        val cross = file.optJSONArray("close") ?: return false
        fun at(i: Int) = cross.getDouble(i).toFloat() * scale
        return x >= at(0) && x < at(0) + at(2) && y >= at(1) && y < at(1) + at(3)
    }

    /** The bar at the bottom covers a part of the list. Tabs may stand on it. */
    fun choiceAt(x: Float, y: Float) = choices.find { it.area.contains(x, y) && (it.tab != 0 || y < file.getDouble("low") * scale) }

    /** Whether it was made for such a window. The page knows its own size in whole pixels, which are larger. */
    fun fits(width: Int, height: Int, edges: Edges?): Boolean {
        val known = file.getDouble("height").toFloat() * scale
        low = when {
            abs(height - known) < scale -> known
            !file.optBoolean("free") -> return false
            step == 1f -> round(height / scale) * scale
            else -> height.toFloat()
        }
        return abs(width - file.getInt("width") * scale) < scale && edges?.top == file.getInt("top") && edges.bottom == file.getInt("bottom")
    }

    /** The browser puts boxes and lines of text on whole pixels, and so does this, or they would jump. */
    private fun snap(v: Float) = floor(v / step + 0.501f) * step * scale

    private val ring by lazy { part(file.getJSONArray("ring")) }
    private fun fieldOf(f: JSONArray): Field? {
        fun at(i: Int) = f.getDouble(i).toFloat() * scale
        val hint = texts().find { it.getString(0) == "hint" } ?: return null
        val pen = paint(hint, faces[hint.getInt(5)]).apply { color = Color.parseColor(f.getString(6)) }
        return Field(RectF(at(0), at(1), at(0) + at(2), at(1) + at(3)), at(4), at(5), snap(hint.getDouble(2).toFloat()), pen, f.getInt(7) == 1)
    }

    private fun choice(s: JSONArray, down: Float): Choice {
        fun at(i: Int) = s.getDouble(i).toFloat()
        return Choice(RectF(snap(at(0)), snap(at(1) + down), snap(at(0) + at(2)), snap(at(1) + down + at(3))), s.getString(4), s.getInt(5))
    }

    private fun parts(shapes: JSONArray, down: Float = 0f) = shapes.arrays().map { part(it, down) }

    private fun part(s: JSONArray, down: Float = 0f): Part {
        fun at(i: Int) = s.getDouble(i).toFloat()
        val x = snap(at(1))
        val y = snap(at(2) + down)
        val kind = s.getString(0)
        if (kind == "text") return if (s.getString(3) == wrong) ({}) else text(s, y)
        if (kind == "hint") return text(s, y).let { hint -> { c -> if (typed.isNullOrEmpty()) hint(c) } }
        if (kind == "word") return word(s, y)
        val right = snap(at(1) + at(3))
        if (kind == "icon") return icon(s, x, y, right - x)
        val area = RectF(x, y, right, snap(at(2) + down + at(4)))
        if (kind == "box") return box(s, area)
        if (kind == "end") {
            val round = at(5) * scale
            val whole = RectF(area).apply { if (s.getInt(7) == 1) this.right += round else left -= round }
            val fill = paint(s.getString(6)) ?: return {}
            return { c ->
                c.save()
                c.clipRect(area)
                c.drawRoundRect(whole, round, round, fill)
                c.restore()
            }
        }
        if (kind == "pale") {
            val inside = parts(s.getJSONArray(6), down)
            val alpha = round(at(5) * 255).toInt()
            return { c ->
                c.saveLayerAlpha(area, alpha)
                inside.forEach { it(c) }
                c.restore()
            }
        }
        val paint = Paint().apply { shader = LinearGradient(0f, y + at(5) * scale, 0f, y + at(7) * scale, Color.parseColor(s.getString(6)), Color.parseColor(s.getString(8)), Shader.TileMode.CLAMP) }
        return { it.drawRect(area, paint) }
    }

    private fun text(s: JSONArray, y: Float): Part {
        val x = s.getDouble(1).toFloat() * scale
        val paint = paint(s, faces[s.getInt(5)])
        val room = s.getDouble(8).toFloat() * scale
        if (room < 0) return cut(s.getString(3), x, y, paint, x, x - room)
        val text = if (room > 0) ended(s.getString(3), paint, room) else s.getString(3)
        return { it.drawText(text, x, y, paint) }
    }

    private fun word(s: JSONArray, y: Float): Part {
        val word = ask!!.word
        val x = s.getDouble(1).toFloat() * scale
        val paint = paint(s, faces[s.getInt(5)])
        val room = s.getDouble(8).toFloat() * scale
        return if (room > 0) cut(word, x, y, paint, x, x + room) else cut(word, x - widthOf(word, paint), y, paint, x + room, x)
    }

    private fun cut(text: String, x: Float, y: Float, paint: Paint, left: Float, right: Float): Part = {
        it.save()
        it.clipRect(left, 0f, right, it.height.toFloat())
        it.drawText(text, x, y, paint)
        it.restore()
    }

    private fun icon(s: JSONArray, x: Float, y: Float, size: Float): Part {
        val path = PathParser.createPathFromPathData(s.getString(4))
        val mirrored = s.getInt(6) == 1
        // All of them are drawn on 24 by 24.
        path.transform(Matrix().apply {
            setScale((if (mirrored) -size else size) / 24, size / 24)
            postTranslate(if (mirrored) x + size else x, y)
        })
        val paint = paint(s.getString(5)) ?: return {}
        return { it.drawPath(path, paint) }
    }

    private fun box(s: JSONArray, area: RectF): Part {
        val round = s.getDouble(5).toFloat() * scale
        val fill = paint(s.getString(6))
        val thick = s.getDouble(8).toFloat() * scale
        val line = paint(s.getString(7))?.apply {
            style = Paint.Style.STROKE
            strokeWidth = thick
        }
        val inner = RectF(area).apply { inset(thick / 2, thick / 2) }
        return {
            fill?.let { p -> it.drawRoundRect(area, round, round, p) }
            line?.let { p -> it.drawRoundRect(inner, round - thick / 2, round - thick / 2, p) }
        }
    }

    /** Null for no colour. */
    private fun paint(color: String) = if (color.isEmpty()) null else Paint(Paint.ANTI_ALIAS_FLAG).apply { this.color = Color.parseColor(color) }

    private fun paint(text: JSONArray, face: Typeface?) = TextPaint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG or Paint.LINEAR_TEXT_FLAG).apply {
        textSize = text.getDouble(4).toFloat() * scale
        typeface = face
        color = Color.parseColor(text.getString(6))
    }

    /** measureText would round it up. */
    private fun widthOf(text: String, paint: Paint) = widths(text, paint).sum()
    private fun widths(text: String, paint: Paint) = FloatArray(text.length).also { paint.getTextWidths(text, it) }

    /** With an ellipsis at its end. TextUtils rounds too, and may leave out a letter more than the browser does. */
    private fun ended(text: String, paint: Paint, room: Float): String {
        var left = room - widthOf("\u2026", paint)
        return text.take(widths(text, paint).takeWhile { left -= it; left >= 0 }.size) + "\u2026"
    }

    private fun texts() = listOf("list", "bars", "head", "foot").mapNotNull(file::optJSONArray).flatMap(::texts)
    private fun texts(shapes: JSONArray): List<JSONArray> = shapes.arrays().flatMap {
        when (it.getString(0)) {
            "text", "word", "hint" -> listOf(it)
            "pale" -> texts(it.getJSONArray(6))
            else -> emptyList()
        }
    }

    /** What the browser may have taken for this weight, the most likely first. */
    private fun candidates(weight: Int) = sequence {
        // Where there is nothing between 500 and 700, it takes the heavier one for 600, and Android the lighter one.
        val like = if (weight == 600 && Build.VERSION.SDK_INT < 31) 700 else weight
        for (family in listOf(Typeface.create("sans-serif", Typeface.NORMAL), Typeface.DEFAULT)) {
            if (Build.VERSION.SDK_INT >= 28) for (w in listOf(like, 700, 500)) yield(Typeface.create(family, w, false))
            else yield(if (weight < 500) family else if (weight == 500) Typeface.create("sans-serif-medium", Typeface.NORMAL) else Typeface.create(family, Typeface.BOLD))
        }
    }

    companion object {
        private fun file(context: Context, word: Boolean): File {
            val mode = context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
            // The names are known to src-tauri/src/lib.rs too.
            return File(context.cacheDir, "cover-" + (if (word) "word-" else "") + if (mode == Configuration.UI_MODE_NIGHT_YES) "night" else "day")
        }

        /** Takes a few milliseconds, which the main thread does not have. */
        fun of(activity: Activity, paper: Int, ask: Ask?): FutureTask<Sketch?> {
            val group = groupOf(activity.intent)
            return FutureTask { read(activity, paper, ask, group) }.also { work(it::run) }
        }

        private fun read(activity: Activity, paper: Int, ask: Ask?, group: String?): Sketch? {
            val file = JSONObject(file(activity, ask != null).readText())
            // After an update it is that of the version before. Most of it is still the same, and the rest melts into the page.
            val same = file.optInt("format") == FORMAT && looksOf(file.getString("mark")) == looksOf(mark(activity))
            return if (same && Color.parseColor(file.getString("paper")) == paper) Sketch(file, ask, group) else null
        }
    }
}

private fun JSONArray.arrays() = List(length()) { getJSONArray(it) }

/** Without the version of the app. */
private fun looksOf(mark: String) = mark.substringAfter(' ')

/** Whatever changes the look of the page behind its back: another version of it, and what the system does to its texts. */
internal fun mark(context: Context): String {
    val now = context.resources.configuration
    @Suppress("DEPRECATION")
    val languages = if (Build.VERSION.SDK_INT >= 24) now.locales.toLanguageTags() else now.locale.toLanguageTag()
    val bold = if (Build.VERSION.SDK_INT >= 31) now.fontWeightAdjustment else 0
    return listOf(context.applicationInfo.sourceDir, now.densityDpi, now.fontScale, bold, languages).joinToString(" ")
}
