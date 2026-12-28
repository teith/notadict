package dict.host

import android.content.Context
import android.content.UriPermission
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document

/** Folders that the user gave access to, the oldest first. */
internal fun granted(context: Context): List<UriPermission> =
    context.contentResolver.persistedUriPermissions.filter { it.isReadPermission }.sortedBy { it.persistedTime }

/**
 * What Rust calls from threads of its own. Commands of the plugin go through the main thread,
 * and that is busy with the window and the browser just when the dictionaries are wanted.
 */
internal object Direct {
    lateinit var context: Context

    /** The folders that the user gave access to: a name and an address for each. Between all of them are zeros, as in `look`. */
    @JvmStatic
    fun roots(@Suppress("UNUSED_PARAMETER") none: String): String = granted(context).joinToString("") {
        val id = DocumentsContract.getTreeDocumentId(it.uri)
        "${id.substringAfterLast('/').substringAfterLast(':')}\u0000${DocumentsContract.buildDocumentUriUsingTree(it.uri, id)}\u0000"
    }

    /** When something was put into a folder or taken out of it, if the system knows. */
    @JvmStatic
    fun changed(folder: String): String? = context.contentResolver
        .query(Uri.parse(folder), arrayOf(Document.COLUMN_LAST_MODIFIED), null, null, null)
        ?.use { if (it.moveToFirst()) it.getString(0) else null }

    /** What is in a folder: a name, an address, a size, which a folder has none of, and the time of the last change for each. */
    @JvmStatic
    fun look(folder: String): String {
        val tree = Uri.parse(folder)
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, DocumentsContract.getDocumentId(tree))
        val columns = arrayOf(Document.COLUMN_DISPLAY_NAME, Document.COLUMN_DOCUMENT_ID, Document.COLUMN_MIME_TYPE, Document.COLUMN_SIZE, Document.COLUMN_LAST_MODIFIED)
        val out = StringBuilder()
        // Without an answer the folder may be out of reach, which is not the same as empty.
        val found = context.contentResolver.query(children, columns, null, null, null) ?: throw Exception("the folder cannot be read")
        found.use { c ->
            while (c.moveToNext()) {
                val size = if (c.getString(2) == Document.MIME_TYPE_DIR) "" else c.getLong(3)
                for (part in listOf(c.getString(0), DocumentsContract.buildDocumentUriUsingTree(tree, c.getString(1)), size, c.getLong(4))) out.append(part).append('\u0000')
            }
        }
        return out.toString()
    }

    /** A descriptor of the file, which is then Rust's to close. */
    @JvmStatic
    fun open(uri: String): Int {
        val fd = context.contentResolver.openFileDescriptor(Uri.parse(uri), "r") ?: throw Exception("the file is gone")
        return fd.detachFd()
    }

    /** What went wrong, or null. */
    @JvmStatic
    fun delete(uri: String): String? = try {
        if (DocumentsContract.deleteDocument(context.contentResolver, Uri.parse(uri))) null else "the file was not deleted"
    } catch (e: SecurityException) {
        "readonly"
    }

    /** The file of a font of the system and its type, with a zero between them. */
    @JvmStatic
    fun font(key: String): String? = systemFont(context, key)?.run { "${file.absolutePath}\u0000$mime" }

    /** Rust is about to make the first window, for which it needs the main thread. */
    @JvmStatic
    fun answer(@Suppress("UNUSED_PARAMETER") none: String): String? {
        // The page comes before all that has gathered while the browser was starting.
        main.postAtFrontOfQueue(::answerRust)
        return null
    }

    /** What the page of a window is told about it. Given out once. */
    @JvmStatic
    fun start(window: String): String? = starts.remove(window)

    /** The page of a window has drawn itself, or it is ready for the word that it waits for. */
    @JvmStatic
    fun shown(window: String): String? {
        // Nobody else has anything more urgent, and a message in the queue waits for the next frame.
        main.postAtFrontOfQueue { if (!told(window)) uncover(window) }
        return null
    }
}
