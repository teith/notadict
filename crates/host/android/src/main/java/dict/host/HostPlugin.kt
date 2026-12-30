package dict.host

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.VibrationEffect
import android.os.Vibrator
import android.provider.DocumentsContract
import android.speech.tts.TextToSpeech
import android.util.Base64
import android.webkit.MimeTypeMap
import androidx.activity.ComponentActivity
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.view.WindowCompat
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.util.Locale
import kotlin.concurrent.thread

private const val BOTH = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION

/**
 * What the page asks of the system. Arguments are read as plain JSON: the library that Tauri has for
 * that is not in the app, see its build.gradle.kts.
 */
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
        val args = invoke.getArgs()
        val dark = args.getBoolean("dark")
        val bg = Color.parseColor(args.getString("color"))
        val activity = window(invoke)
        activity.runOnUiThread {
            val window = activity.window
            window.decorView.setBackgroundColor(bg)
            settings(context).edit().putInt(paperKey(activity), bg).apply()
            // What the system shows before the app is there.
            if (Build.VERSION.SDK_INT >= 31 && activity !is Popup) runCatching {
                activity.splashScreen.setSplashScreenTheme(when {
                    bg == Color.BLACK -> R.style.dict_start_black
                    dark -> R.style.dict_start_dark
                    else -> R.style.dict_start_light
                })
            }
            if (Build.VERSION.SDK_INT >= 29) window.isNavigationBarContrastEnforced = false
            WindowCompat.getInsetsController(window, window.decorView).apply {
                isAppearanceLightStatusBars = !dark
                isAppearanceLightNavigationBars = !dark
            }
            invoke.resolve()
        }
    }

    @Command
    fun takeQuery(invoke: Invoke) = invoke.resolve(window(invoke).run { startOf(this).withLooks(applicationContext) })

    @Command
    fun popupFull(invoke: Invoke) {
        settings(context).edit().putBoolean("popupFull", invoke.getArgs().getBoolean("full")).apply()
        invoke.resolve()
    }

    /** Moves the popup to the other side of the screen. */
    @Command
    fun dock(invoke: Invoke) {
        val args = invoke.getArgs()
        val activity = window(invoke)
        activity.runOnUiThread {
            dock(activity, args.getBoolean("top"), args.getBoolean("smooth"))
            invoke.resolve()
        }
    }

    @Command
    fun keyboard(invoke: Invoke) {
        val activity = window(invoke)
        activity.runOnUiThread { bringKeyboard(activity) }
        invoke.resolve()
    }

    @Command
    fun follow(invoke: Invoke) {
        val activity = window(invoke)
        val on = invoke.getArgs().getBoolean("on")
        activity.runOnUiThread { follow(activity, on) }
        invoke.resolve()
    }

    @Command
    fun volumeKeys(invoke: Invoke) {
        volumeKeys = invoke.getArgs().getBoolean("full")
        invoke.resolve()
    }

    /** A short vibration under a finger, as strong as the reader likes it. */
    @Command
    fun tick(invoke: Invoke) {
        val power = invoke.getArgs().getInt("power").coerceIn(1, 100)
        val motor = first.getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator
        // Not every motor can be weaker or stronger, but on all of them a shorter push is felt less.
        val time = 3L + power / 4
        when {
            motor == null || !motor.hasVibrator() -> {}
            Build.VERSION.SDK_INT >= 26 ->
                motor.vibrate(VibrationEffect.createOneShot(time, if (motor.hasAmplitudeControl()) 20 + power * 235 / 100 else VibrationEffect.DEFAULT_AMPLITUDE))
            else -> @Suppress("DEPRECATION") motor.vibrate(time)
        }
        invoke.resolve()
    }

    /** What the reader is reading in the app; no word on other screens. */
    @Command
    fun reading(invoke: Invoke) {
        val args = invoke.getArgs()
        val word = args.getString("word")
        val activity = window(invoke)
        if (word.isEmpty()) reading.remove(activity) else reading[activity] = word to args.getInt("tab")
        invoke.resolve()
    }

    /** See Away.kt. */
    @Command
    fun busy(invoke: Invoke) {
        val work = invoke.getArgs().optJSONObject("work")
        val activity = window(invoke)
        activity.runOnUiThread { invoke.resolve(JSObject().put("picked", busy(activity, work))) }
    }

    @Command
    fun askToTell(invoke: Invoke) {
        val activity = window(invoke)
        activity.runOnUiThread { askToTell(activity) }
        invoke.resolve()
    }

    @Command
    fun openMain(invoke: Invoke) {
        val activity = window(invoke)
        val intent = context.packageManager.getLaunchIntentForPackage(context.packageName)!!
            .putExtra(WORD, invoke.getArgs().getString("word"))
        activity.startActivity(intent)
        invoke.resolve()
        activity.finish()
    }

    /** An icon on the home screen, see Pins.kt. */
    @Command
    fun pin(invoke: Invoke) {
        val args = invoke.getArgs()
        val activity = window(invoke)
        activity.runOnUiThread {
            val picked = runCatching { pin(activity, args.getString("group"), args.getString("name"), args.getString("letters")) }.getOrDefault(false)
            invoke.resolve(JSObject().put("picked", picked))
        }
    }

    @Command
    fun keepPins(invoke: Invoke) {
        val args = invoke.getArgs()
        runCatching { keepPins(context, args.getJSONObject("names"), args.getString("gone")) }
        invoke.resolve()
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
        val uri = Uri.parse(invoke.getArgs().getString("uri"))
        resolver.persistedUriPermissions.find { it.uri == uri }?.let {
            resolver.releasePersistableUriPermission(uri, if (it.isWritePermission) BOTH else Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        invoke.resolve()
    }

    @Command
    fun openUrl(invoke: Invoke) {
        try {
            window(invoke).startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(invoke.getArgs().getString("url"))))
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: e.toString())
        }
    }

    /** Shows a folder of the phone or of its card in the file manager. */
    @Command
    fun openFolder(invoke: Invoke) {
        val folder = DocumentsContract.buildDocumentUri("com.android.externalstorage.documents", invoke.getArgs().getString("id"))
        // On its own: whoever comes back to this app wants the app and not the folder.
        val intent = Intent(Intent.ACTION_VIEW).setDataAndType(folder, DocumentsContract.Document.MIME_TYPE_DIR).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        val picked = try {
            window(invoke).startActivity(intent)
            true
        } catch (e: ActivityNotFoundException) {
            false
        }
        invoke.resolve(JSObject().put("picked", picked))
    }

    @Command
    fun picture(invoke: Invoke) {
        val url = invoke.getArgs().getString("url")
        thread {
            try {
                invoke.resolve(JSObject().put("text", Base64.encodeToString(download(context, url), Base64.NO_WRAP)))
            } catch (e: Exception) {
                invoke.reject(e.message ?: e.toString())
            }
        }
    }

    /** New versions of the app, see Update.kt. */
    @Command
    fun update(invoke: Invoke) {
        val step = invoke.getArgs().getString("step")
        val activity = window(invoke)
        thread {
            try {
                when (step) {
                    "look" -> invoke.resolve(lookForUpdate(context))
                    "load" -> {
                        loadUpdate(context)
                        invoke.resolve(JSObject())
                    }
                    "part" -> invoke.resolve(JSObject().put("part", updatePart()))
                    else -> installUpdate(activity) { wrong -> if (wrong == null) invoke.resolve(JSObject()) else invoke.reject(wrong) }
                }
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
        val text = invoke.getArgs().getString("word")
        activity.runOnUiThread {
            clipboard(activity).setPrimaryClip(ClipData.newPlainText(text, text))
            invoke.resolve()
        }
    }

    /** The subject becomes the front of a card in AnkiDroid, the text its back. */
    @Command
    fun share(invoke: Invoke) {
        val args = invoke.getArgs()
        val intent = Intent(Intent.ACTION_SEND).setType("text/plain")
            .putExtra(Intent.EXTRA_SUBJECT, args.getString("name")).putExtra(Intent.EXTRA_TEXT, args.getString("text"))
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
        val args = invoke.getArgs()
        val codes = args.getJSONArray("codes")
        val lang = Locale.forLanguageTag(args.getString("lang"))
        val names = JSObject()
        for (i in 0 until codes.length()) codes.getString(i).let { names.put(it, Locale(it).getDisplayLanguage(lang)) }
        invoke.resolve(names)
    }

    @Command
    fun save(invoke: Invoke) {
        val args = invoke.getArgs()
        val name = args.getString("name")
        // The type has to be the one the system itself gives to the extension, or it adds another one to the name.
        val type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substringAfterLast('.').lowercase())
        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .setType(type ?: "application/octet-stream")
            .putExtra(Intent.EXTRA_TITLE, name)
        ask(invoke, intent) { uri ->
            if (uri == null) invoke.resolve(JSObject().put("picked", false))
            else thread {
                try {
                    val out = resolver.openOutputStream(uri, "wt") ?: throw Exception("cannot write there")
                    out.use { it.write(args.getString("text").toByteArray()) }
                    invoke.resolve(JSObject().put("picked", true))
                } catch (e: Exception) {
                    invoke.reject(e.message ?: e.toString())
                }
            }
        }
    }

    @Command
    fun speak(invoke: Invoke) {
        val args = invoke.getArgs()
        val lang = args.getString("lang")
        val say = { tts: TextToSpeech ->
            if (tts.setLanguage(Locale.forLanguageTag(lang)) < TextToSpeech.LANG_AVAILABLE) {
                invoke.reject("no voice for $lang")
            } else {
                tts.speak(args.getString("text"), TextToSpeech.QUEUE_FLUSH, null, "word")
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
