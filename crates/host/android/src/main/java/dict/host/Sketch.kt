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

/**
 * The first screen as the page has described it for the time before there is a browser. What the
 * numbers mean is in cover.ts. Whatever is not as it was then, there is no sketch: an empty screen
 * is better than one that changes a moment later.
 */
internal class Sketch private constructor(private val file: JSONObject) {
    private val scale = file.getDouble("scale").toFloat()
    private val step = file.getDouble("step").toFloat()
    /** On electronic ink nothing fades. */
    val still = file.getBoolean("still")
    /** The letters of the page for each weight, told by the width of its texts: the system may have been given others, which not every browser follows. */
    private val faces = texts().groupBy { it.getInt(5) }.mapValues { (weight, all) ->
        val some = all.sortedByDescending { it.getDouble(7) }.take(3)
        candidates(weight).first { face -> some.all { abs(widthOf(it, face) / scale - it.getDouble(7)) < max(0.2, it.getDouble(7) * 0.003) } }
    }
    private val parts = mutableListOf<(Canvas) -> Unit>()

    init {
        val now = Calendar.getInstance().run { get(Calendar.YEAR) * 10000 + get(Calendar.MONTH) * 100 + 100 + get(Calendar.DAY_OF_MONTH) }
        val today = file.getJSONArray("days").arrays().last { it.getInt(0) <= now }
        // The list stands lower on days when there is something above it.
        add(file.getJSONArray("list"), today.getDouble(1).toFloat())
        add(today.getJSONArray(2), 0f)
        add(file.getJSONArray("bars"), 0f)
    }

    fun draw(canvas: Canvas) = parts.forEach { it(canvas) }

    /** Whether it was made for such a window. The page knows its own size in whole pixels, which are larger. */
    fun fits(width: Int, height: Int, edges: Edges?) =
        abs(width - file.getInt("width") * scale) < scale && abs(height - file.getInt("height") * scale) < scale &&
            edges?.top == file.getInt("top") && edges.bottom == file.getInt("bottom")

    /** The browser puts boxes and lines of text on whole pixels, and so does this, or they would jump. */
    private fun snap(v: Float) = floor(v / step + 0.501f) * step * scale

    private fun add(shapes: JSONArray, down: Float) {
        for (s in shapes.arrays()) {
            fun at(i: Int) = s.getDouble(i).toFloat()
            val x = snap(at(1))
            val y = snap(at(2) + down)
            when (s.getString(0)) {
                "text" -> addText(s, y)
                "icon" -> addIcon(s, x, y, snap(at(1) + at(3)) - x)
                "box" -> addBox(s, RectF(x, y, snap(at(1) + at(3)), snap(at(2) + down + at(4))))
                "fade" -> {
                    val paint = Paint().apply { shader = LinearGradient(0f, y + at(5) * scale, 0f, y + at(7) * scale, Color.parseColor(s.getString(6)), Color.parseColor(s.getString(8)), Shader.TileMode.CLAMP) }
                    val area = RectF(x, y, snap(at(1) + at(3)), snap(at(2) + down + at(4)))
                    parts += { it.drawRect(area, paint) }
                }
            }
        }
    }

    private fun addText(s: JSONArray, y: Float) {
        val x = s.getDouble(1).toFloat() * scale
        val paint = paint(s, faces[s.getInt(5)]).apply { color = Color.parseColor(s.getString(6)) }
        val room = s.getDouble(8).toFloat() * scale
        val text = if (room > 0) TextUtils.ellipsize(s.getString(3), paint, room, TextUtils.TruncateAt.END).toString() else s.getString(3)
        parts += {
            if (room < 0) {
                it.save()
                it.clipRect(x, 0f, x - room, it.height.toFloat())
            }
            it.drawText(text, x, y, paint)
            if (room < 0) it.restore()
        }
    }

    private fun addIcon(s: JSONArray, x: Float, y: Float, size: Float) {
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
        parts += {
            it.save()
            it.translate(if (mirrored) x + size else x, y)
            it.scale(if (mirrored) -part else part, part)
            fill?.let { p -> it.drawPath(path, p) }
            line?.let { p -> it.drawPath(path, p) }
            it.restore()
        }
    }

    private fun addBox(s: JSONArray, area: RectF) {
        val round = s.getDouble(5).toFloat() * scale
        val fill = paint(s.getString(6))
        val thick = s.getDouble(8).toFloat() * scale
        val line = paint(s.getString(7))?.apply {
            style = Paint.Style.STROKE
            strokeWidth = thick
        }
        paint(s.getString(9))?.let { addShade(it, area, round, s.getJSONArray(10)) }
        val inner = RectF(area).apply { inset(thick / 2, thick / 2) }
        parts += {
            fill?.let { p -> it.drawRoundRect(area, round, round, p) }
            line?.let { p -> it.drawRoundRect(inner, round - thick / 2, round - thick / 2, p) }
        }
    }

    /** The shadow of a box. The hardware cannot blur, so it is drawn in advance. */
    private fun addShade(paint: Paint, box: RectF, round: Float, shadow: JSONArray) {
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
        parts += { it.drawBitmap(image, left, top, paint) }
    }

    /** Null for no colour. */
    private fun paint(color: String) = if (color.isEmpty()) null else Paint(Paint.ANTI_ALIAS_FLAG).apply { this.color = Color.parseColor(color) }

    private fun paint(text: JSONArray, face: Typeface?) = TextPaint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG or Paint.LINEAR_TEXT_FLAG).apply {
        textSize = text.getDouble(4).toFloat() * scale
        typeface = face
    }

    /** measureText would round it up. */
    private fun widthOf(text: JSONArray, face: Typeface): Float {
        val letters = FloatArray(text.getString(3).length)
        paint(text, face).getTextWidths(text.getString(3), letters)
        return letters.sum()
    }

    private fun texts() = listOf("list", "bars").flatMap { file.getJSONArray(it).arrays() }.filter { it.getString(0) == "text" }

    /** What the browser may have taken for this weight, the most likely first. */
    private fun candidates(weight: Int) = sequence {
        for (family in listOf(Typeface.create("sans-serif", Typeface.NORMAL), Typeface.DEFAULT)) {
            if (Build.VERSION.SDK_INT >= 28) for (w in listOf(weight, 700, 500)) yield(Typeface.create(family, w, false))
            else yield(if (weight < 500) family else if (weight == 500) Typeface.create("sans-serif-medium", Typeface.NORMAL) else Typeface.create(family, Typeface.BOLD))
        }
    }

    companion object {
        private fun file(context: Context): File {
            val mode = context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
            // The names are known to src-tauri/src/lib.rs too.
            return File(context.cacheDir, if (mode == Configuration.UI_MODE_NIGHT_YES) "cover-night" else "cover-day")
        }

        /** Takes a few milliseconds, which the main thread does not have. */
        fun of(activity: Activity, paper: Int) = FutureTask {
            val file = JSONObject(file(activity).readText())
            if (file.getString("mark") == mark(activity) && Color.parseColor(file.getString("paper")) == paper) Sketch(file) else null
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
