package dict.host

import android.content.Context
import java.io.ByteArrayOutputStream
import java.util.concurrent.TimeUnit
import okhttp3.OkHttp
import okhttp3.OkHttpClient
import okhttp3.Request

private const val LARGEST = 20 shl 20

/** Speaks HTTP/2, unlike the client of the system: Wikimedia refuses those with the old protocol after a few pictures. */
private val client by lazy {
    OkHttpClient.Builder().followRedirects(false).followSslRedirects(false).callTimeout(30, TimeUnit.SECONDS).build()
}

/**
 * The only thing the app takes from the internet: one picture or recording over HTTPS. The site
 * gets no cookies and learns nothing about the phone, and cannot send us elsewhere.
 * What came is checked by the core, which knows them by their content.
 */
fun download(context: Context, address: String): ByteArray {
    if (!address.startsWith("https://")) throw Exception("not https")
    val version = context.packageManager.getPackageInfo(context.packageName, 0).versionName
    val request = Request.Builder().url(address)
        // Wikimedia wants a name and a way to reach those who make the app, and limits or blocks the rest.
        .header("User-Agent", "notadict/$version (https://github.com/teith/notadict) okhttp/${OkHttp.VERSION}")
        .header("Accept", "image/*, audio/*, application/ogg")
        .build()
    client.newCall(request).execute().use { answer ->
        // With how many seconds to wait, when the site says that.
        if (answer.code != 200) throw Exception("${answer.code} ${answer.header("Retry-After") ?: ""}".trim())
        val out = ByteArrayOutputStream()
        val piece = ByteArray(1 shl 16)
        val input = answer.body!!.byteStream()
        while (true) {
            val n = input.read(piece)
            if (n < 0) break
            out.write(piece, 0, n)
            if (out.size() > LARGEST) throw Exception("too large")
        }
        return out.toByteArray()
    }
}
