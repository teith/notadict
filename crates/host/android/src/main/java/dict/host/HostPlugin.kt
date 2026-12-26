package dict.host

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.provider.DocumentsContract
import android.speech.tts.TextToSpeech
import android.util.Base64
import android.webkit.MimeTypeMap
import androidx.activity.ComponentActivity
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.view.WindowCompat
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.util.Locale
import kotlin.concurrent.thread

private const val BOTH = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION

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

@TauriPlugin
class HostPlugin(private val first: Activity) : Plugin(first) {
    private val context = first.applicationContext
    private val resolver = context.contentResolver
    private var speech: TextToSpeech? = null

    /** The window a command came from. */
    private fun window(invoke: Invoke): Activity = (invoke.activity as? Popup)?.heir ?: invoke.activity ?: first

    /** Asks another app for a file or a folder. Tauri would ask on behalf of the window that the page was made for. */
    private fun ask(invoke: Invoke, intent: Intent, answer: (Uri?) -> Unit) {
        var asked: ActivityResultLauncher<Intent>? = null
        asked = (window(invoke) as ComponentActivity).activityResultRegistry.register("host", ActivityResultContracts.StartActivityForResult()) {
            // An answer that comes at once was meant for a window that the system has made again since.
            val mine = asked ?: return@register
            mine.unregister()
            answer(it.data?.data)
        }
        asked.launch(intent)
    }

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

    @Command
    fun takeQuery(invoke: Invoke) = invoke.resolve(window(invoke).run { startOf(this).withLooks(applicationContext) })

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
        ask(invoke, intent) { uri ->
            if (uri != null) try {
                resolver.takePersistableUriPermission(uri, BOTH)
            } catch (e: SecurityException) {
                resolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            invoke.resolve(JSObject().put("picked", uri != null))
        }
    }

    @Command
    fun folders(invoke: Invoke) {
        val list = JSArray()
        for (p in granted(context)) {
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
        val args = invoke.parseArgs(SaveArgs::class.java)
        // The type has to be the one the system itself gives to the extension, or it adds another one to the name.
        val type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(args.name.substringAfterLast('.').lowercase())
        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .setType(type ?: "application/octet-stream")
            .putExtra(Intent.EXTRA_TITLE, args.name)
        ask(invoke, intent) { uri ->
            if (uri == null) invoke.resolve(JSObject().put("picked", false))
            else thread {
                try {
                    val out = resolver.openOutputStream(uri, "wt") ?: throw Exception("cannot write there")
                    out.use { it.write(args.text.toByteArray()) }
                    invoke.resolve(JSObject().put("picked", true))
                } catch (e: Exception) {
                    invoke.reject(e.message ?: e.toString())
                }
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
