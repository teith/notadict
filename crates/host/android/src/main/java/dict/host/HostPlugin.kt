package dict.host

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Typeface
import android.graphics.text.TextRunShaper
import android.net.Uri
import android.os.Build
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.speech.tts.TextToSpeech
import android.util.Base64
import android.webkit.MimeTypeMap
import androidx.activity.result.ActivityResult
import androidx.core.view.WindowCompat
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import java.util.Locale
import kotlin.concurrent.thread

private const val BOTH = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION

private const val WORD = "word"
private const val TAKEN = "taken"

@InvokeArg
class ListArgs { var quick = false }

@InvokeArg
class FullArgs { var full = false }

@InvokeArg
class DockArgs {
    var top = false
    var smooth = true
}

@InvokeArg
class WordArgs { lateinit var word: String }

@InvokeArg
class NamesArgs {
    var codes: List<String> = listOf()
    var lang: String = "en"
}

@InvokeArg
class UriArgs { lateinit var uri: String }

@InvokeArg
class UrlArgs { lateinit var url: String }

@InvokeArg
class SpeakArgs {
    lateinit var text: String
    var lang: String = "en-US"
}

@InvokeArg
class ThemeArgs {
    var dark = false
    lateinit var color: String
}

@InvokeArg
class SaveArgs {
    lateinit var name: String
    lateinit var text: String
}

@InvokeArg
class FontArgs {
    var key: String = "400"
}

@TauriPlugin
class HostPlugin(private val first: Activity) : Plugin(first) {
    private val context = first.applicationContext
    private val resolver = context.contentResolver
    private var speech: TextToSpeech? = null

    /** The window a command came from. */
    private fun window(invoke: Invoke): Activity = invoke.activity ?: first

    /** Matches the system bars to the theme chosen in the app. */
    @Command
    fun theme(invoke: Invoke) {
        val args = invoke.parseArgs(ThemeArgs::class.java)
        val activity = window(invoke)
        activity.runOnUiThread {
            val window = activity.window
            val bg = Color.parseColor(args.color)
            window.decorView.setBackgroundColor(bg)
            settings(context).edit().putInt(paperKey(activity), bg).apply()
            // Before Android 8 the buttons on it are always white.
            if (Build.VERSION.SDK_INT >= 26 && activity !is Popup) {
                @Suppress("DEPRECATION")
                window.navigationBarColor = Color.TRANSPARENT
                @Suppress("DEPRECATION")
                window.statusBarColor = Color.TRANSPARENT
            }
            // What the system shows before the app is there.
            if (Build.VERSION.SDK_INT >= 31 && activity !is Popup) runCatching {
                activity.splashScreen.setSplashScreenTheme(when {
                    bg == Color.BLACK -> R.style.dict_start_black
                    args.dark -> R.style.dict_start_dark
                    else -> R.style.dict_start_light
                })
            }
            if (Build.VERSION.SDK_INT >= 29) window.isNavigationBarContrastEnforced = false
            WindowCompat.getInsetsController(window, window.decorView).apply {
                isAppearanceLightStatusBars = !args.dark
                isAppearanceLightNavigationBars = !args.dark
            }
            invoke.resolve()
        }
    }

    /** Reads Android 12+ Material You (Monet) dynamic palette directly from system resources. */
    private fun dynamicColors(activity: Activity): JSObject {
        val out = JSObject()
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) {
            return out.put("supported", false)
        }
        fun hex(resId: Int): String = String.format("#%06X", 0xFFFFFF and activity.getColor(resId))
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

    private fun textOf(intent: Intent?): String? {
        // After a rotation or from the recents list the old intent comes again.
        if (intent == null || intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return null
        val text = when (intent.action) {
            Intent.ACTION_PROCESS_TEXT -> intent.getCharSequenceExtra(Intent.EXTRA_PROCESS_TEXT)
            Intent.ACTION_SEND -> intent.getCharSequenceExtra(Intent.EXTRA_TEXT)
            Intent.ACTION_MAIN -> intent.getStringExtra(WORD)
            Intent.ACTION_VIEW -> Uri.decode(intent.dataString?.substringAfter(':')?.substringBefore('?'))?.trim('/')
            else -> intent.getStringExtra("EXTRA_QUERY")
        }
        return text?.toString()?.trim()?.take(20_000)?.ifEmpty { null }
    }

    /** `axes`: a variable font, whose one file draws many weights. */
    private class SystemFont(val file: File, val mime: String, val axes: Boolean)

    /**
     * Resolves the exact TTF/OTF file rendered by Android's native Typeface.DEFAULT
     * (including OEM / user-selected system fonts on MagicOS, OneUI, HyperOS, etc.).
     */
    private fun resolveSystemFont(key: String): SystemFont? {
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
    private fun one(a: SystemFont?, b: SystemFont?) =
        a != null && b != null && (a.file.path == b.file.path || a.file.parentFile == context.cacheDir && b.file.parentFile == context.cacheDir && a.file.length() == b.file.length())

    private fun systemFontInfo(): JSObject {
        val out = JSObject()
        val f400 = resolveSystemFont("400") ?: return out.put("available", false)
        val f700 = resolveSystemFont("700")
        val fCyr400 = resolveSystemFont("cyr400")
        val fCyr700 = resolveSystemFont("cyr700")
        out.put("available", true)
        out.put("id", listOfNotNull(f400, f700, fCyr400, fCyr700).joinToString("") { "${it.file.path}${it.file.length()}${it.file.lastModified()}" }.hashCode().toUInt().toString(16))
        out.put("variable", one(f400, f700) && f700!!.axes)
        out.put("single", one(f400, f700) && !f700!!.axes)
        out.put("cyrFallback", fCyr400 != null && !one(f400, fCyr400))
        out.put("cyrVariable", one(fCyr400, fCyr700) && fCyr700!!.axes)
        out.put("cyrSingle", one(fCyr400, fCyr700) && !fCyr700!!.axes)
        return out
    }

    @Command
    fun systemFont(invoke: Invoke) {
        val key = invoke.parseArgs(FontArgs::class.java).key
        val resolved = resolveSystemFont(key)
        if (resolved == null) {
            invoke.resolve(JSObject().put("found", false))
        } else {
            invoke.resolve(
                JSObject()
                    .put("found", true)
                    .put("path", resolved.file.absolutePath)
                    .put("mime", resolved.mime)
            )
        }
    }

    @Command
    fun takeQuery(invoke: Invoke) {
        val activity = window(invoke)
        val intent = activity.intent
        val result = JSObject().put("popup", activity is Popup)
        side(activity)?.let { result.put("side", if (it) "top" else "bottom") }
        edges[activity]?.let { result.put("edges", JSObject().put("top", it.top).put("bottom", it.bottom).put("buttons", it.buttons)) }
        // Old WebViews do not tell the page about the theme of the system.
        val mode = activity.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
        result.put("night", mode == Configuration.UI_MODE_NIGHT_YES)
        result.put("dynamicColors", dynamicColors(activity))
        result.put("systemFont", systemFontInfo())
        if (intent?.getBooleanExtra(TAKEN, false) == false) {
            textOf(intent)?.let { result.put("query", it) }
            intent.putExtra(TAKEN, true)
        }
        invoke.resolve(result)
    }

    @Command
    fun popupFull(invoke: Invoke) {
        settings(context).edit().putBoolean("popupFull", invoke.parseArgs(FullArgs::class.java).full).apply()
        invoke.resolve()
    }

    /** Moves the popup to the other side of the screen. */
    @Command
    fun dock(invoke: Invoke) {
        val args = invoke.parseArgs(DockArgs::class.java)
        val activity = window(invoke)
        activity.runOnUiThread {
            dock(activity, args.top, args.smooth)
            invoke.resolve()
        }
    }

    @Command
    fun volumeKeys(invoke: Invoke) {
        volumeKeys = invoke.parseArgs(FullArgs::class.java).full
        invoke.resolve()
    }

    @Command
    fun openMain(invoke: Invoke) {
        val activity = window(invoke)
        val intent = context.packageManager.getLaunchIntentForPackage(context.packageName)!!
            .putExtra(WORD, invoke.parseArgs(WordArgs::class.java).word)
        activity.startActivity(intent)
        invoke.resolve()
        activity.finish()
    }

    @Command
    fun close(invoke: Invoke) {
        invoke.resolve()
        window(invoke).finish()
    }

    @Command
    fun pickFolder(invoke: Invoke) {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE)
            .addFlags(
                // Writing is only for deleting dictionaries on request.
                Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION or
                    Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION
            )
            // Before Android 10 the memory of the phone itself is hidden behind a menu.
            .putExtra("android.content.extra.SHOW_ADVANCED", true)
            .putExtra("android.provider.extra.SHOW_ADVANCED", true)
        startActivityForResult(invoke, intent, "folderPicked")
    }

    @ActivityCallback
    fun folderPicked(invoke: Invoke, result: ActivityResult) {
        val uri = result.data?.data
        if (uri != null) try {
            resolver.takePersistableUriPermission(uri, BOTH)
        } catch (e: SecurityException) {
            resolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        invoke.resolve(JSObject().put("picked", uri != null))
    }

    @Command
    fun folders(invoke: Invoke) {
        val list = JSArray()
        for (p in resolver.persistedUriPermissions.filter { it.isReadPermission }.sortedBy { it.persistedTime }) {
            list.put(JSObject().apply {
                put("id", p.uri.toString())
                put("name", DocumentsContract.getTreeDocumentId(p.uri).substringAfter(':').ifEmpty { "/" })
            })
        }
        invoke.resolve(JSObject().put("folders", list))
    }

    @Command
    fun forgetFolder(invoke: Invoke) {
        val uri = Uri.parse(invoke.parseArgs(UriArgs::class.java).uri)
        resolver.persistedUriPermissions.find { it.uri == uri }?.let {
            resolver.releasePersistableUriPermission(uri, if (it.isWritePermission) BOTH else Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        invoke.resolve()
    }

    @Command
    fun delete(invoke: Invoke) {
        val uri = Uri.parse(invoke.parseArgs(UriArgs::class.java).uri)
        thread {
            try {
                if (DocumentsContract.deleteDocument(resolver, uri)) invoke.resolve() else invoke.reject("the file was not deleted")
            } catch (e: SecurityException) {
                invoke.reject("readonly")
            } catch (e: Exception) {
                invoke.reject(e.message ?: e.toString())
            }
        }
    }

    /** All files in all folders the user gave access to. */
    @Command
    fun list(invoke: Invoke) {
        // Asking the system about every folder is slow, and a popup cannot wait.
        val saved = File(context.cacheDir, "files.json")
        if (invoke.parseArgs(ListArgs::class.java).quick && saved.exists()) try {
            return invoke.resolve(JSObject(saved.readText()))
        } catch (e: Exception) {
            android.util.Log.w("dict", "the saved list is damaged", e)
        }
        thread {
            val files = JSArray()
            for (p in resolver.persistedUriPermissions.filter { it.isReadPermission }.sortedBy { it.persistedTime }) {
                try {
                    val root = DocumentsContract.getTreeDocumentId(p.uri)
                    walk(p.uri, root, root.substringAfterLast('/').substringAfterLast(':'), files)
                } catch (e: Exception) {
                    // The folder was deleted, or the memory card was taken out.
                    android.util.Log.w("dict", "cannot list ${p.uri}", e)
                }
            }
            val result = JSObject().put("files", files)
            saved.writeText(result.toString())
            invoke.resolve(result)
        }
    }

    private fun walk(tree: Uri, dir: String, path: String, out: JSArray) {
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, dir)
        val columns = arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE, Document.COLUMN_SIZE)
        val folders = mutableListOf<Pair<String, String>>()
        resolver.query(children, columns, null, null, null)?.use { c ->
            while (c.moveToNext()) {
                val id = c.getString(0)
                val name = "$path/${c.getString(1)}"
                if (c.getString(2) == Document.MIME_TYPE_DIR) {
                    folders += id to name
                } else {
                    out.put(JSObject().apply {
                        put("path", name)
                        put("uri", DocumentsContract.buildDocumentUriUsingTree(tree, id).toString())
                        put("size", c.getLong(3))
                    })
                }
            }
        }
        for ((id, name) in folders) walk(tree, id, name, out)
    }

    @Command
    fun open(invoke: Invoke) {
        val uri = Uri.parse(invoke.parseArgs(UriArgs::class.java).uri)
        thread {
            try {
                val fd = resolver.openFileDescriptor(uri, "r") ?: throw Exception("the file is gone")
                invoke.resolve(JSObject().put("fd", fd.detachFd()))
            } catch (e: Exception) {
                invoke.reject(e.message ?: e.toString())
            }
        }
    }

    @Command
    fun openUrl(invoke: Invoke) {
        try {
            window(invoke).startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(invoke.parseArgs(UrlArgs::class.java).url)))
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: e.toString())
        }
    }

    @Command
    fun picture(invoke: Invoke) {
        val url = invoke.parseArgs(UrlArgs::class.java).url
        thread {
            try {
                invoke.resolve(JSObject().put("text", Base64.encodeToString(download(context, url), Base64.NO_WRAP)))
            } catch (e: Exception) {
                invoke.reject(e.message ?: e.toString())
            }
        }
    }

    private fun clipboard(activity: Activity) = activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager

    @Command
    fun paste(invoke: Invoke) {
        val activity = window(invoke)
        activity.runOnUiThread {
            val clip = clipboard(activity).primaryClip
            val text = if (clip != null && clip.itemCount > 0) clip.getItemAt(0).coerceToText(activity) else ""
            invoke.resolve(JSObject().put("text", text.toString()))
        }
    }

    @Command
    fun copy(invoke: Invoke) {
        val activity = window(invoke)
        val text = invoke.parseArgs(WordArgs::class.java).word
        activity.runOnUiThread {
            clipboard(activity).setPrimaryClip(ClipData.newPlainText(text, text))
            invoke.resolve()
        }
    }

    /** The subject becomes the front of a card in AnkiDroid, the text its back. */
    @Command
    fun share(invoke: Invoke) {
        val args = invoke.parseArgs(SaveArgs::class.java)
        val intent = Intent(Intent.ACTION_SEND).setType("text/plain")
            .putExtra(Intent.EXTRA_SUBJECT, args.name).putExtra(Intent.EXTRA_TEXT, args.text)
        val chooser = Intent.createChooser(intent, null)
        // The app takes text too, but not its own.
        val own = ownScreens(intent).map { ComponentName(it.activityInfo.packageName, it.activityInfo.name) }
        chooser.putExtra(Intent.EXTRA_EXCLUDE_COMPONENTS, own.toTypedArray())
        window(invoke).startActivity(chooser)
        invoke.resolve(JSObject().put("picked", true))
    }

    private fun ownScreens(intent: Intent) =
        context.packageManager.queryIntentActivities(Intent(intent).setPackage(context.packageName), 0)

    /** Names of languages: the browser inside older systems knows only codes. */
    @Command
    fun languageNames(invoke: Invoke) {
        val args = invoke.parseArgs(NamesArgs::class.java)
        val names = JSObject()
        for (code in args.codes) names.put(code, Locale(code).getDisplayLanguage(Locale.forLanguageTag(args.lang)))
        invoke.resolve(names)
    }

    @Command
    fun save(invoke: Invoke) {
        val name = invoke.parseArgs(SaveArgs::class.java).name
        // The type has to be the one the system itself gives to the extension, or it adds another one to the name.
        val type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substringAfterLast('.').lowercase())
        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .setType(type ?: "application/octet-stream")
            .putExtra(Intent.EXTRA_TITLE, name)
        startActivityForResult(invoke, intent, "placeChosen")
    }

    @ActivityCallback
    fun placeChosen(invoke: Invoke, result: ActivityResult) {
        val uri = result.data?.data ?: return invoke.resolve(JSObject().put("picked", false))
        thread {
            try {
                val out = resolver.openOutputStream(uri, "wt") ?: throw Exception("cannot write there")
                out.use { it.write(invoke.parseArgs(SaveArgs::class.java).text.toByteArray()) }
                invoke.resolve(JSObject().put("picked", true))
            } catch (e: Exception) {
                invoke.reject(e.message ?: e.toString())
            }
        }
    }

    @Command
    fun speak(invoke: Invoke) {
        val args = invoke.parseArgs(SpeakArgs::class.java)
        val say = { tts: TextToSpeech ->
            if (tts.setLanguage(Locale.forLanguageTag(args.lang)) < TextToSpeech.LANG_AVAILABLE) {
                invoke.reject("no voice for ${args.lang}")
            } else {
                tts.speak(args.text, TextToSpeech.QUEUE_FLUSH, null, "word")
                invoke.resolve()
            }
        }
        speech?.let { return say(it) }
        var created: TextToSpeech? = null
        created = TextToSpeech(context) { status ->
            // Posted, because the callback may come before the constructor returns.
            first.runOnUiThread {
                val tts = created
                if (status == TextToSpeech.SUCCESS && tts != null) {
                    speech = tts
                    say(tts)
                } else {
                    invoke.reject("no speech engine")
                }
            }
        }
    }
}
