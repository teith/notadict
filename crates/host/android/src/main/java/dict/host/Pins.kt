package dict.host

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.ShortcutInfo
import android.content.pm.ShortcutManager
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.Typeface
import android.graphics.drawable.Icon
import android.os.Build
import androidx.annotation.RequiresApi
import org.json.JSONObject

// Icons on the home screen that open the app in one group of dictionaries.

/** Id of the group that the app is opened in, as the page knows it. */
internal const val GROUP = "group"

/** That of the icon that has opened the app, until the page has taken it. */
internal fun groupOf(intent: Intent?): String? = if (intent == null || isOld(intent)) null else intent.getStringExtra(GROUP)

/** The system makes a window anew with the intent it had first, long after the reader has chosen another group. */
fun forgetGroup(activity: Activity) = activity.intent.removeExtra(GROUP)

private fun manager(context: Context) = if (Build.VERSION.SDK_INT < 26) null else context.getSystemService(ShortcutManager::class.java)

/** Asks the home screen for an icon with these letters, and that asks the reader. False when it knows no such icons. */
internal fun pin(activity: Activity, group: String, name: String, letters: String): Boolean {
    val manager = manager(activity) ?: return false
    if (Build.VERSION.SDK_INT < 26 || !manager.isRequestPinShortcutSupported) return false
    return manager.requestPinShortcut(shortcut(activity, group, name, letters), null)
}

@RequiresApi(26)
private fun shortcut(context: Context, group: String, name: String, letters: String) = ShortcutInfo.Builder(context, group)
    .setShortLabel(name)
    .setIcon(Icon.createWithAdaptiveBitmap(draw(context, letters)))
    .setIntent(context.packageManager.getLaunchIntentForPackage(context.packageName)!!.putExtra(GROUP, group))
    .build()

/** Icons follow their groups: `names` have a name and the letters for each id. One without a group says `gone` when it is tapped, until the group is there again. */
internal fun keepPins(context: Context, names: JSONObject, gone: String) {
    val manager = manager(context) ?: return
    if (Build.VERSION.SDK_INT < 26) return
    // Languages are no groups of the reader's, and always there.
    for (pin in manager.pinnedShortcuts) if (!pin.id.startsWith("lang:")) {
        val now = names.optJSONArray(pin.id)
        if (now == null) {
            if (pin.isEnabled) manager.disableShortcuts(listOf(pin.id), gone)
            continue
        }
        if (!pin.isEnabled) manager.enableShortcuts(listOf(pin.id))
        val name = now.getString(0)
        if (pin.shortLabel != name) manager.updateShortcuts(listOf(shortcut(context, pin.id, name, now.getString(1))))
    }
}

/** White letters on the green of the app, in one line or two. The home screen gives the icon its shape and puts that of the app in its corner. */
private fun draw(context: Context, letters: String): Bitmap {
    val size = (108 * context.resources.displayMetrics.density).toInt()
    val bitmap = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(bitmap)
    canvas.drawColor(Color.parseColor("#12655f"))
    val lines = letters.split('\n')
    val pen = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.WHITE
        typeface = Typeface.create("sans-serif-medium", Typeface.BOLD)
        textAlign = Paint.Align.CENTER
        textSize = size * if (lines.size > 1) 0.24f else 0.32f
    }
    // Only the middle of it is seen under every shape.
    val room = size * 0.46f
    lines.maxOf(pen::measureText).let { if (it > room) pen.textSize *= room / it }
    val box = Rect().also { pen.getTextBounds("H", 0, 1, it) }
    val step = box.height() * 1.35f
    lines.forEachIndexed { i, line -> canvas.drawText(line, size / 2f, size / 2f + box.height() / 2f + (i - (lines.size - 1) / 2f) * step, pen) }
    return bitmap
}
