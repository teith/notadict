package dict.host

import android.content.Context
import android.content.UriPermission
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.util.Log

/** Folders that the user gave access to, the oldest first. */
internal fun granted(context: Context): List<UriPermission> =
    context.contentResolver.persistedUriPermissions.filter { it.isReadPermission }.sortedBy { it.persistedTime }

/**
 * What Rust calls from threads of its own. Commands of the plugin go through the main thread,
 * and that is busy with the window and the browser just when the dictionaries are wanted.
 */
internal object Direct {
    lateinit var context: Context

    /** All files in all folders: a path, an address and a size for each, with zeros between them. */
    @JvmStatic
    fun list(): String {
        val out = StringBuilder()
        for (p in granted(context)) {
            try {
                val root = DocumentsContract.getTreeDocumentId(p.uri)
                walk(p.uri, root, root.substringAfterLast('/').substringAfterLast(':'), out)
            } catch (e: Exception) {
                // The folder was deleted, or the memory card was taken out.
                Log.w("dict", "cannot list ${p.uri}", e)
            }
        }
        return out.toString()
    }

    private fun walk(tree: Uri, dir: String, path: String, out: StringBuilder) {
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, dir)
        val columns = arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE, Document.COLUMN_SIZE)
        val folders = mutableListOf<Pair<String, String>>()
        context.contentResolver.query(children, columns, null, null, null)?.use { c ->
            while (c.moveToNext()) {
                val id = c.getString(0)
                val name = "$path/${c.getString(1)}"
                if (c.getString(2) == Document.MIME_TYPE_DIR) {
                    folders += id to name
                } else {
                    out.append(name).append('\u0000').append(DocumentsContract.buildDocumentUriUsingTree(tree, id)).append('\u0000').append(c.getLong(3)).append('\u0000')
                }
            }
        }
        for ((id, name) in folders) walk(tree, id, name, out)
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
