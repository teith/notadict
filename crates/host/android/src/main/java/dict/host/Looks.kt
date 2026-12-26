package dict.host

import android.content.Context
import android.graphics.Paint
import android.graphics.Typeface
import android.graphics.text.TextRunShaper
import android.os.Build
import app.tauri.plugin.JSObject
import java.io.File
import java.util.concurrent.FutureTask

/** What Android 12 and newer tell about the colours and the font of the system. */
internal class Looks(context: Context) {
    val colors = dynamicColors(context)
    val font = systemFontInfo(context)
}

@Volatile private var early: FutureTask<Looks>? = null

/** Takes a few milliseconds where there is something to tell, so the first window should not wait for it. */
internal fun beginLooks(context: Context) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return
    early = FutureTask { Looks(context) }.also { work(it::run) }
    main.postDelayed({ early = null }, SOON)
}

/** They may change while the app is there, so what was made in advance is good for one time, and not for long. */
internal fun looks(context: Context): Looks = early?.also { early = null }?.let { runCatching { it.get() }.getOrNull() } ?: Looks(context)

/** Reads Android 12+ Material You (Monet) dynamic palette directly from system resources. */
private fun dynamicColors(context: Context): JSObject {
    val out = JSObject()
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) {
        return out.put("supported", false)
    }
    fun hex(resId: Int): String = String.format("#%06X", 0xFFFFFF and context.getColor(resId))
    out.put("supported", true)
    runCatching {
        out.put("seed", hex(android.R.color.system_accent1_500))
    }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
        runCatching {
            out.put("light", JSObject().apply {
                put("primary", hex(android.R.color.system_primary_light))
                put("onPrimary", hex(android.R.color.system_on_primary_light))
                put("primaryContainer", hex(android.R.color.system_primary_container_light))
                put("onPrimaryContainer", hex(android.R.color.system_on_primary_container_light))
                put("secondary", hex(android.R.color.system_secondary_light))
                put("onSecondary", hex(android.R.color.system_on_secondary_light))
                put("secondaryContainer", hex(android.R.color.system_secondary_container_light))
                put("onSecondaryContainer", hex(android.R.color.system_on_secondary_container_light))
                put("tertiary", hex(android.R.color.system_tertiary_light))
                put("onTertiary", hex(android.R.color.system_on_tertiary_light))
                put("tertiaryContainer", hex(android.R.color.system_tertiary_container_light))
                put("onTertiaryContainer", hex(android.R.color.system_on_tertiary_container_light))
                put("background", hex(android.R.color.system_background_light))
                put("onBackground", hex(android.R.color.system_on_background_light))
                put("surface", hex(android.R.color.system_surface_light))
                put("onSurface", hex(android.R.color.system_on_surface_light))
                put("surfaceVariant", hex(android.R.color.system_surface_variant_light))
                put("onSurfaceVariant", hex(android.R.color.system_on_surface_variant_light))
                put("surfaceDim", hex(android.R.color.system_surface_dim_light))
                put("surfaceBright", hex(android.R.color.system_surface_bright_light))
                put("surfaceContainerLowest", hex(android.R.color.system_surface_container_lowest_light))
                put("surfaceContainerLow", hex(android.R.color.system_surface_container_low_light))
                put("surfaceContainer", hex(android.R.color.system_surface_container_light))
                put("surfaceContainerHigh", hex(android.R.color.system_surface_container_high_light))
                put("surfaceContainerHighest", hex(android.R.color.system_surface_container_highest_light))
                put("outline", hex(android.R.color.system_outline_light))
                put("outlineVariant", hex(android.R.color.system_outline_variant_light))
                put("error", hex(android.R.color.system_error_light))
                put("onError", hex(android.R.color.system_on_error_light))
                put("errorContainer", hex(android.R.color.system_error_container_light))
                put("onErrorContainer", hex(android.R.color.system_on_error_container_light))
            })
            out.put("dark", JSObject().apply {
                put("primary", hex(android.R.color.system_primary_dark))
                put("onPrimary", hex(android.R.color.system_on_primary_dark))
                put("primaryContainer", hex(android.R.color.system_primary_container_dark))
                put("onPrimaryContainer", hex(android.R.color.system_on_primary_container_dark))
                put("secondary", hex(android.R.color.system_secondary_dark))
                put("onSecondary", hex(android.R.color.system_on_secondary_dark))
                put("secondaryContainer", hex(android.R.color.system_secondary_container_dark))
                put("onSecondaryContainer", hex(android.R.color.system_on_secondary_container_dark))
                put("tertiary", hex(android.R.color.system_tertiary_dark))
                put("onTertiary", hex(android.R.color.system_on_tertiary_dark))
                put("tertiaryContainer", hex(android.R.color.system_tertiary_container_dark))
                put("onTertiaryContainer", hex(android.R.color.system_on_tertiary_container_dark))
                put("background", hex(android.R.color.system_background_dark))
                put("onBackground", hex(android.R.color.system_on_background_dark))
                put("surface", hex(android.R.color.system_surface_dark))
                put("onSurface", hex(android.R.color.system_on_surface_dark))
                put("surfaceVariant", hex(android.R.color.system_surface_variant_dark))
                put("onSurfaceVariant", hex(android.R.color.system_on_surface_variant_dark))
                put("surfaceDim", hex(android.R.color.system_surface_dim_dark))
                put("surfaceBright", hex(android.R.color.system_surface_bright_dark))
                put("surfaceContainerLowest", hex(android.R.color.system_surface_container_lowest_dark))
                put("surfaceContainerLow", hex(android.R.color.system_surface_container_low_dark))
                put("surfaceContainer", hex(android.R.color.system_surface_container_dark))
                put("surfaceContainerHigh", hex(android.R.color.system_surface_container_high_dark))
                put("surfaceContainerHighest", hex(android.R.color.system_surface_container_highest_dark))
                put("outline", hex(android.R.color.system_outline_dark))
                put("outlineVariant", hex(android.R.color.system_outline_variant_dark))
                put("error", hex(android.R.color.system_error_dark))
                put("onError", hex(android.R.color.system_on_error_dark))
                put("errorContainer", hex(android.R.color.system_error_container_dark))
                put("onErrorContainer", hex(android.R.color.system_on_error_container_dark))
            })
        }
    }
    return out
}

/** `axes`: a variable font, whose one file draws many weights. */
internal class SystemFont(val file: File, val mime: String, val axes: Boolean)

/**
 * Resolves the exact TTF/OTF file rendered by Android's native Typeface.DEFAULT
 * (including OEM / user-selected system fonts on MagicOS, OneUI, HyperOS, etc.).
 */
internal fun systemFont(context: Context, key: String): SystemFont? {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return null
    val isCyr = key.startsWith("cyr")
    val weight = key.removePrefix("cyr").toIntOrNull()?.coerceIn(100, 900) ?: 400
    val sample = if (isCyr) "\u0410" else "A"
    return runCatching {
        val paint = Paint().apply {
            textSize = 32f
            typeface = Typeface.create(Typeface.DEFAULT, weight, false)
        }
        val glyphs = TextRunShaper.shapeTextRun(sample, 0, sample.length, 0, sample.length, 0f, 0f, false, paint)
        if (glyphs.glyphCount() == 0) return@runCatching null
        val font = glyphs.getFont(0)
        if (font.ttcIndex > 0) return@runCatching null
        val direct = font.file
        if (direct != null && direct.name.endsWith(".ttc", ignoreCase = true)) return@runCatching null
        val axes = font.axes?.isNotEmpty() == true
        val mime = if (direct?.name?.endsWith(".otf", ignoreCase = true) == true) "font/otf" else "font/ttf"
        if (direct != null && direct.isFile && direct.canRead() && direct.length() in 1_024L..(30L * 1024 * 1024)) {
            return@runCatching SystemFont(direct, mime, axes)
        }
        val buf = font.buffer.duplicate().apply { rewind() }
        val size = buf.remaining()
        if (size !in 1_024..(30 * 1024 * 1024)) return@runCatching null
        val cached = File(context.cacheDir, "sysfont-$key.${if (mime == "font/otf") "otf" else "ttf"}")
        if (!cached.exists() || cached.length() != size.toLong()) {
            val bytes = ByteArray(size)
            buf.get(bytes)
            cached.writeBytes(bytes)
        }
        SystemFont(cached, mime, axes)
    }.getOrNull()
}

/** Whether it is one file. Copies in the cache have names of their own, so they are told by the length. */
private fun one(context: Context, a: SystemFont?, b: SystemFont?) =
    a != null && b != null && (a.file.path == b.file.path || a.file.parentFile == context.cacheDir && b.file.parentFile == context.cacheDir && a.file.length() == b.file.length())

private fun systemFontInfo(context: Context): JSObject {
    val out = JSObject()
    val f400 = systemFont(context, "400") ?: return out.put("available", false)
    // The browser has this one itself, and need not load two megabytes at every start.
    if (f400.file.parent == "/system/fonts" && f400.file.name.startsWith("Roboto")) return out.put("available", false)
    val f700 = systemFont(context, "700")
    val fCyr400 = systemFont(context, "cyr400")
    val fCyr700 = systemFont(context, "cyr700")
    out.put("available", true)
    out.put("id", listOfNotNull(f400, f700, fCyr400, fCyr700).joinToString("") { "${it.file.path}${it.file.length()}${it.file.lastModified()}" }.hashCode().toUInt().toString(16))
    out.put("variable", one(context, f400, f700) && f700!!.axes)
    out.put("single", one(context, f400, f700) && !f700!!.axes)
    out.put("cyrFallback", fCyr400 != null && !one(context, f400, fCyr400))
    out.put("cyrVariable", one(context, fCyr400, fCyr700) && fCyr700!!.axes)
    out.put("cyrSingle", one(context, fCyr400, fCyr700) && !fCyr700!!.axes)
    return out
}
