package dict.host

import android.app.Activity
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.os.Build
import app.tauri.plugin.JSObject
import java.io.File
import java.security.MessageDigest
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicReference
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import org.json.JSONObject

// New versions of the app from its page on GitHub. The page of the app says when to look, to load and to install, see
// updates.svelte.ts; from where and what is decided here. In the end Android itself compares the signatures: it puts
// nothing in place of the app that was not signed with the same key.

private const val REPO = "https://github.com/teith/notadict/releases"
private const val LATEST = "https://api.github.com/repos/teith/notadict/releases/latest"
private const val MOST = 200L shl 20

private class Release(val url: String, val size: Long, val sha: String)

/** What the last look has found. */
@Volatile private var release: Release? = null
/** How much of it is there. */
@Volatile private var loaded = 0L

/** GitHub sends whoever wants a file on to another of its sites. */
private val client by lazy {
    OkHttpClient.Builder().followSslRedirects(false).connectTimeout(20, TimeUnit.SECONDS).readTimeout(30, TimeUnit.SECONDS).build()
}

/** GitHub wants a name, but need not know who has which version. */
private fun get(url: String): Response {
    val answer = client.newCall(Request.Builder().url(url).header("User-Agent", "notadict").build()).execute()
    if (answer.code == 200) return answer
    answer.close()
    throw Exception("GitHub: ${answer.code}")
}

internal fun updateFile(context: Context) = File(context.cacheDir, "update.apk")

/** Whether version `a` comes after `b`. */
internal fun isNewer(a: String, b: String): Boolean {
    val (x, y) = listOf(a, b).map { v -> v.substringBefore('-').split('.').map { it.toIntOrNull() ?: 0 } }
    for (i in 0 until maxOf(x.size, y.size)) {
        val by = (x.getOrNull(i) ?: 0) - (y.getOrNull(i) ?: 0)
        if (by != 0) return by > 0
    }
    return false
}

/** `{ version, size, page, notes }`, or nothing in it when this is the last version. */
internal fun lookForUpdate(context: Context): JSObject {
    // Drafts and trial versions are never the latest one.
    val last = JSONObject(get(LATEST).use { it.body!!.string() })
    val version = last.getString("tag_name").removePrefix("v")
    val mine = context.packageManager.getPackageInfo(context.packageName, 0).versionName ?: "0"
    if (!isNewer(version, mine)) {
        release = null
        updateFile(context).delete()
        return JSObject()
    }
    // The same names as in every release: the first that fits the processor.
    val kinds = Build.SUPPORTED_ABIS.mapNotNull { mapOf("arm64-v8a" to "arm64", "armeabi-v7a" to "arm")[it] }
    val files = last.getJSONArray("assets").let { all -> (0 until all.length()).map(all::getJSONObject) }
    val file = kinds.firstNotNullOfOrNull { kind -> files.find { it.getString("name").endsWith("-$kind.apk") } }
        ?: throw Exception("no file for this device")
    val url = file.getString("browser_download_url")
    val sha = file.optString("digest")
    val size = file.getLong("size")
    if (!url.startsWith("$REPO/download/") || !sha.startsWith("sha256:") || size !in 1..MOST) throw Exception("no file for this device")
    release = Release(url, size, sha.removePrefix("sha256:"))
    return JSObject().put("version", version).put("size", size).put("page", "$REPO/tag/v$version").put("notes", last.optString("body"))
}

private fun hex(sum: MessageDigest) = sum.digest().joinToString("") { "%02x".format(java.util.Locale.ROOT, it) }

internal fun updatePart() = release?.let { loaded.toDouble() / it.size } ?: 0.0

/** Loads the file that was found, unless it is there already. */
internal fun loadUpdate(context: Context) {
    val wanted = release ?: throw Exception("nothing was found")
    val file = updateFile(context)
    val sum = MessageDigest.getInstance("SHA-256")
    val piece = ByteArray(1 shl 16)
    loaded = 0
    if (file.length() == wanted.size) {
        file.inputStream().use { input ->
            while (true) {
                val n = input.read(piece)
                if (n < 0) break
                sum.update(piece, 0, n)
            }
        }
        if (hex(sum) == wanted.sha) return
    }
    try {
        get(wanted.url).use { answer ->
            val input = answer.body!!.byteStream()
            file.outputStream().use { out ->
                while (true) {
                    val n = input.read(piece)
                    if (n < 0) break
                    loaded += n
                    if (loaded > wanted.size) break
                    out.write(piece, 0, n)
                    sum.update(piece, 0, n)
                }
            }
        }
        if (loaded != wanted.size || hex(sum) != wanted.sha) throw Exception("the loaded file is damaged")
    } catch (e: Exception) {
        file.delete()
        throw e
    }
}

private const val SESSION = "session"
/** The installation that counts; those before it were given up. */
@Volatile private var current = 0
/** Who waits for the end of an installation: gets null when the reader did not want it, or what went wrong. */
private val asked = AtomicReference<((String?) -> Unit)?>()

/** Has Android ask the reader. When the reader agrees, this process ends before there is an answer. */
internal fun installUpdate(activity: Activity, answer: (String?) -> Unit) {
    val context = activity.applicationContext
    val file = updateFile(context)
    val installer = context.packageManager.packageInstaller
    // The question may have been left without an answer.
    asked.getAndSet(null)?.invoke(null)
    for (old in installer.mySessions) runCatching { installer.abandonSession(old.sessionId) }
    val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
    // Nothing else than this app.
    params.setAppPackageName(context.packageName)
    params.setSize(file.length())
    val id = installer.createSession(params)
    installer.openSession(id).use { session ->
        session.openWrite("update", 0, file.length()).use { out ->
            file.inputStream().use { it.copyTo(out) }
            session.fsync(out)
        }
        current = id
        asked.set(answer)
        // Android writes its answer into the intent.
        val flags = PendingIntent.FLAG_UPDATE_CURRENT or if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
        val intent = Intent(context, Installing::class.java).putExtra(SESSION, id)
        session.commit(PendingIntent.getBroadcast(context, id, intent, flags).intentSender)
    }
}

/** What Android says about an installation. */
class Installing : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.getIntExtra(SESSION, 0) != current) return
        when (val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                @Suppress("DEPRECATION")
                val question = intent.getParcelableExtra<Intent>(Intent.EXTRA_INTENT) ?: return
                try {
                    context.startActivity(question.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                } catch (e: Exception) {
                    asked.getAndSet(null)?.invoke(e.message ?: e.toString())
                }
            }
            else -> {
                val fine = status == PackageInstaller.STATUS_SUCCESS || status == PackageInstaller.STATUS_FAILURE_ABORTED
                asked.getAndSet(null)?.invoke(if (fine) null else intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE) ?: "status $status")
            }
        }
    }
}
