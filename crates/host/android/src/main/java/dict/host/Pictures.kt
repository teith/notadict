package dict.host

import android.content.Context
import java.io.ByteArrayOutputStream
import java.net.URL
import javax.net.ssl.HttpsURLConnection

private const val LARGEST = 20 shl 20
private const val PATIENCE = 30_000

/**
 * The only thing the app takes from the internet: one picture over HTTPS. The site
 * gets no cookies and learns nothing about the phone, and cannot send us elsewhere.
 * What came is checked by the core, which knows pictures by their content.
 */
fun download(context: Context, address: String): ByteArray {
    val connection = URL(address).openConnection() as? HttpsURLConnection ?: throw Exception("not https")
    try {
        connection.instanceFollowRedirects = false
        connection.useCaches = false
        connection.connectTimeout = PATIENCE
        connection.readTimeout = PATIENCE
        val version = context.packageManager.getPackageInfo(context.packageName, 0).versionName
        connection.setRequestProperty("User-Agent", "notadict/$version (offline dictionary for Android)")
        connection.setRequestProperty("Accept", "image/*")
        val code = connection.responseCode
        // With how many seconds to wait, when the site says that.
        if (code != 200) throw Exception("$code ${connection.getHeaderField("Retry-After") ?: ""}".trim())
        val end = System.currentTimeMillis() + PATIENCE
        val out = ByteArrayOutputStream()
        val piece = ByteArray(1 shl 16)
        connection.inputStream.use { input ->
            while (true) {
                val n = input.read(piece)
                if (n < 0) break
                out.write(piece, 0, n)
                if (out.size() > LARGEST || System.currentTimeMillis() > end) throw Exception("too large or too slow")
            }
        }
        return out.toByteArray()
    } finally {
        connection.disconnect()
    }
}
