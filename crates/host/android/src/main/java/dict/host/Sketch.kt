package dict.host

import android.app.Activity
import android.content.Context
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.BlurMaskFilter
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import android.os.Build
import android.text.TextPaint
import android.text.TextUtils
import androidx.core.graphics.PathParser
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.Calendar
import java.util.concurrent.FutureTask
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.round

/** The word that a popup is opened for, and the end of the screen that it stands at, see `side`. */
internal class Ask(val word: String, val top: Boolean?)

private typealias Part = (Canvas) -> Unit

/**
 * The first screen as the page has described it for the time before there is a browser. What the
 * numbers mean is in cover.ts. Whatever is not as it was then, there is no sketch: an empty screen
 * is better than one that changes a moment later. With `ask` it is the popup, as far as it is known.
 */
internal class Sketch private constructor(private val file: JSONObject, private val ask: Ask?) {
    private val scale = file.getDouble("scale").toFloat()
    private val step = file.getDouble("step").toFloat()
    /** On electronic ink nothing fades. */
    val still = file.getBoolean("still")
    /** The letters of the page for each weight, told by the width of its texts: the system may have been given others, which not every browser follows. */
    private val faces = texts().groupBy { it.getInt(5) }.mapValues { (weight, all) ->
        val some = all.sortedByDescending { it.getDouble(7) }.take(3)
        candidates(weight).first { face -> some.all { abs(widthOf(it.getString(3), paint(it, face)) / scale - it.getDouble(7)) < max(0.2, it.getDouble(7) * 0.003) } }
    }
    private val usual: Look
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
            usual = Look(parts(file.getJSONArray("list"), today.getDouble(1).toFloat()) + parts(today.getJSONArray(2)) + parts(file.getJSONArray("bars")), emptyList())
        } else {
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
        look.parts.forEach { it(canvas) }
        canvas.save()
        canvas.translate(0f, low)
        look.feet.forEach { it(canvas) }
        canvas.restore()
    }

    /** Whether this is a place on the cross that closes a popup. */
    fun closes(x: Float, y: Float): Boolean {
        val cross = file.optJSONArray("close") ?: return false
        fun at(i: Int) = cross.getDouble(i).toFloat() * scale
        return x >= at(0) && x < at(0) + at(2) && y >= at(1) && y < at(1) + at(3)
    }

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

    private fun parts(shapes: JSONArray, down: Float = 0f) = shapes.arrays().map { part(it, down) }

    private fun part(s: JSONArray, down: Float = 0f): Part {
        fun at(i: Int) = s.getDouble(i).toFloat()
        val x = snap(at(1))
        val y = snap(at(2) + down)
        val kind = s.getString(0)
        if (kind == "text") return text(s, y)
        if (kind == "word") return word(s, y)
        val right = snap(at(1) + at(3))
        if (kind == "icon") return icon(s, x, y, right - x)
        val area = RectF(x, y, right, snap(at(2) + down + at(4)))
        if (kind == "box") return box(s, area)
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
        val text = if (room > 0) TextUtils.ellipsize(s.getString(3), paint, room, TextUtils.TruncateAt.END).toString() else s.getString(3)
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
        // All of them are drawn on 24 by 24.
        val part = size / 24
        val path = PathParser.createPathFromPathData(s.getString(4))
        val fill = paint(s.getString(7))
        val line = paint(s.getString(5))?.apply {
            style = Paint.Style.STROKE
            strokeWidth = s.getDouble(6).toFloat()
            strokeCap = Paint.Cap.ROUND
            strokeJoin = Paint.Join.ROUND
        }
        val mirrored = s.getInt(8) == 1
        return {
            it.save()
            it.translate(if (mirrored) x + size else x, y)
            it.scale(if (mirrored) -part else part, part)
            fill?.let { p -> it.drawPath(path, p) }
            line?.let { p -> it.drawPath(path, p) }
            it.restore()
        }
    }

    private fun box(s: JSONArray, area: RectF): Part {
        val round = s.getDouble(5).toFloat() * scale
        val fill = paint(s.getString(6))
        val thick = s.getDouble(8).toFloat() * scale
        val line = paint(s.getString(7))?.apply {
            style = Paint.Style.STROKE
            strokeWidth = thick
        }
        val shade = paint(s.getString(9))?.let { shade(it, area, round, s.getJSONArray(10)) }
        val inner = RectF(area).apply { inset(thick / 2, thick / 2) }
        return {
            shade?.invoke(it)
            fill?.let { p -> it.drawRoundRect(area, round, round, p) }
            line?.let { p -> it.drawRoundRect(inner, round - thick / 2, round - thick / 2, p) }
        }
    }

    /** The shadow of a box. The hardware cannot blur, so it is drawn in advance. */
    private fun shade(paint: Paint, box: RectF, round: Float, shadow: JSONArray): Part {
        val (dx, dy, blur, spread) = List(4) { shadow.getDouble(it).toFloat() * scale }
        // Half of the blur of a page is what others call sigma, and Android makes that from a radius in its own way.
        val radius = (blur / 2 - 0.5f) / 0.57735f
        val edge = ceil(blur * 1.5f) + 1
        val area = RectF(box).apply { inset(-spread, -spread); offset(dx, dy) }
        val image = Bitmap.createBitmap(ceil(area.width() + 2 * edge).toInt(), ceil(area.height() + 2 * edge).toInt(), Bitmap.Config.ALPHA_8)
        val black = Paint(Paint.ANTI_ALIAS_FLAG)
        if (radius > 0) black.maskFilter = BlurMaskFilter(radius, BlurMaskFilter.Blur.NORMAL)
        val left = floor(area.left - edge)
        val top = floor(area.top - edge)
        Canvas(image).drawRoundRect(RectF(area).apply { offset(-left, -top) }, round + spread, round + spread, black)
        return { it.drawBitmap(image, left, top, paint) }
    }

    /** Null for no colour. */
    private fun paint(color: String) = if (color.isEmpty()) null else Paint(Paint.ANTI_ALIAS_FLAG).apply { this.color = Color.parseColor(color) }

    private fun paint(text: JSONArray, face: Typeface?) = TextPaint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG or Paint.LINEAR_TEXT_FLAG).apply {
        textSize = text.getDouble(4).toFloat() * scale
        typeface = face
        color = Color.parseColor(text.getString(6))
    }

    /** measureText would round it up. */
    private fun widthOf(text: String, paint: Paint): Float {
        val letters = FloatArray(text.length)
        paint.getTextWidths(text, letters)
        return letters.sum()
    }

    private fun texts() = listOf("list", "bars", "head", "foot").mapNotNull(file::optJSONArray).flatMap(::texts)
    private fun texts(shapes: JSONArray): List<JSONArray> = shapes.arrays().flatMap {
        when (it.getString(0)) {
            "text", "word" -> listOf(it)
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
        fun of(activity: Activity, paper: Int, ask: Ask?) = FutureTask {
            val file = JSONObject(file(activity, ask != null).readText())
            if (file.getString("mark") == mark(activity) && Color.parseColor(file.getString("paper")) == paper) Sketch(file, ask) else null
        }.also { work(it::run) }
    }
}

private fun JSONArray.arrays() = List(length()) { getJSONArray(it) }

/** Whatever changes the look of the page behind its back: another version of it, and what the system does to its texts. */
internal fun mark(context: Context): String {
    val now = context.resources.configuration
    @Suppress("DEPRECATION")
    val languages = if (Build.VERSION.SDK_INT >= 24) now.locales.toLanguageTags() else now.locale.toLanguageTag()
    val bold = if (Build.VERSION.SDK_INT >= 31) now.fontWeightAdjustment else 0
    return listOf(context.applicationInfo.sourceDir, now.densityDpi, now.fontScale, bold, languages).joinToString(" ")
}
