package dict.host

import android.content.Context
import android.system.Os
import android.system.OsConstants
import java.io.File
import java.util.concurrent.atomic.AtomicBoolean

// When other apps have pushed the browser out of memory, a start reads nearly its whole library again:
// 80 MB in a thousand small pieces, and the main thread waits for most of them. So a thread reads
// it from the beginning to the end while the main thread is still busy with the window, together
// with the other files of the browser and of this app. Which those are, one start tells the next.

/** A part of a file that a start uses, and the size that the file had then. */
internal data class Piece(val path: String, val size: Long, val from: Long, val to: Long) {
    override fun toString() = "$size $from $to $path"

    companion object {
        fun of(line: String) = line.split(' ', limit = 4).let { (size, from, to, path) -> Piece(path, size.toLong(), from.toLong(), to.toLong()) }
    }
}

/** So much is read at a time. An eighth of it is no faster than what the browser does itself. */
private const val STEP = 1024 * 1024
/** So much the system reads at least, so that what is next to each other is in memory together. */
private const val NEAR = 128 * 1024
/** Neither does a byte from memory take so long, in nanoseconds, nor one from the disk so little. */
private const val SLOW = 40_000L

/** The next start would not know what this one has used. */
private val unknown = AtomicBoolean()

private fun record(context: Context) = File(context.cacheDir, "start.parts")

/** Reads from the disk what is going to be used and is not in memory. */
internal fun readAhead(context: Context) {
    unknown.set(true)
    val record = record(context)
    if (!record.exists()) return
    val room = ByteArray(STEP)
    var same = true
    for (piece in record.readLines().map(Piece::of)) {
        // An update puts the browser, or this app, into another folder.
        if (File(piece.path).length() == piece.size) read(piece, room) else same = false
    }
    unknown.set(!same)
}

private fun read(piece: Piece, room: ByteArray) {
    val file = Os.open(piece.path, OsConstants.O_RDONLY, 0)
    try {
        var at = piece.from
        while (at < piece.to) {
            // One byte tells whether the rest is there too.
            val begun = System.nanoTime()
            Os.pread(file, room, 0, 1, at)
            val there = System.nanoTime() - begun < SLOW
            if (!there) Os.pread(file, room, 0, STEP, at)
            at += if (there) NEAR else STEP
        }
    } finally {
        Os.close(file)
    }
}

/** Writes down for the next start what this one has used, unless that is known. */
internal fun writeDown(context: Context) {
    if (!unknown.getAndSet(false)) return
    val pieces = File("/proc/self/maps").useLines { piecesOf(it, context.packageName) }
    // Through a temporary file: the app may be killed at any moment.
    val file = record(context)
    val new = File("$file.tmp")
    new.writeText(pieces.joinToString("\n"))
    new.renameTo(file)
}

/** The files of apps in memory, as /proc/self/maps has them. The system has its own always there. */
internal fun piecesOf(maps: Sequence<String>, own: String): List<Piece> {
    val found = mutableMapOf<String, MutableList<Piece>>()
    for (line in maps) {
        // 7c1c000000-7c20eeb000 r-xp 00630000 fd:05 1234      /product/app/WebView/WebView.apk
        val path = line.indexOf('/').let { if (it < 0) "" else line.substring(it) }
        if ("/app/" !in path && !path.endsWith(".relro") && !("/dalvik-cache/" in path && '@' in path)) continue
        val size = File(path).takeIf(File::canRead)?.length() ?: 0
        val (span, _, start) = line.split(' ', limit = 4)
        val (begin, end) = span.split('-').map { it.toLong(16) }
        val from = start.toLong(16)
        if (from < size) found.getOrPut(path) { mutableListOf() } += Piece(path, size, from, minOf(size, from + end - begin))
    }
    val whole = found.values.map { pieces ->
        pieces.sortedBy { it.from }.fold(mutableListOf<Piece>()) { all, next ->
            val last = all.lastOrNull()
            // Small gaps are read faster than left out.
            if (last != null && next.from <= last.to + NEAR) all[all.size - 1] = last.copy(to = maxOf(last.to, next.to)) else all += next
            all
        }
    }
    // First what is needed first, and the library of the browser, the biggest of all, at the end.
    return whole.sortedWith(compareBy({ own !in it[0].path }, { pieces -> pieces.sumOf { it.to - it.from } })).flatten()
}
