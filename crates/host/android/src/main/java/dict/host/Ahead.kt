package dict.host

import android.content.Context
import android.system.Os
import android.system.OsConstants
import java.io.File
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicBoolean

// When other apps have pushed the browser out of memory, a start reads nearly its whole library again:
// 80 MB in a thousand small pieces, and the main thread waits for most of them. So a thread reads
// it from the beginning to the end while the main thread is still busy with the window, together
// with the other files of the browser and of this app. Which those are, one start tells the next.
//
// After that it is the turn of the fonts. For its first letter the browser looks into every one that the
// system has, some 250, and a slow phone needs a third of a second for that, most of it for the disk.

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
    var there = true
    record.forEachLine {
        val piece = Piece.of(it)
        // An update puts the browser, or this app, into another folder.
        if (File(piece.path).length() == piece.size) there = read(piece, room, there) else same = false
    }
    unknown.set(!same)
}

/** `there` tells whether what was read before was in memory, and the answer is the same about this piece. */
private fun read(piece: Piece, room: ByteArray, there: Boolean): Boolean {
    val file = Os.open(piece.path, OsConstants.O_RDONLY, 0)
    fun quick(at: Long, size: Int): Boolean {
        val begun = System.nanoTime()
        Os.pread(file, room, 0, size, at)
        // Memory gives more than a byte in a nanosecond.
        return System.nanoTime() - begun < SLOW + size
    }
    try {
        var here = there
        var at = piece.from
        while (at < piece.to) {
            // One byte tells whether the rest is there too. After something that was not it is hardly worth the way.
            here = here && quick(at, 1)
            if (here) at += NEAR
            else {
                here = quick(at, minOf(STEP.toLong(), piece.to - at).toInt())
                at += STEP
            }
        }
        return here
    } finally {
        Os.close(file)
    }
}

/** Writes down for the next start what this one has used, unless that is known. */
internal fun writeDown(context: Context) {
    if (!unknown.getAndSet(false)) return
    val pieces = File("/proc/self/maps").useLines { piecesOf(it, context.packageName) } +
        listOf("/system/fonts", "/product/fonts").flatMap { File(it).listFiles().orEmpty().toList() }.flatMap { runCatching { partsOf(it) }.getOrDefault(listOf()) }
    // Through a temporary file: the app may be killed at any moment.
    val file = record(context)
    val new = File("$file.tmp")
    new.writeText(pieces.joinToString("\n"))
    new.renameTo(file)
}

/** Small gaps are read faster than left out. */
private fun joined(pieces: List<Piece>) = pieces.sortedBy { it.from }.fold(mutableListOf<Piece>()) { all, next ->
    val last = all.lastOrNull()
    if (last != null && next.from <= last.to + NEAR) all[all.size - 1] = last.copy(to = maxOf(last.to, next.to)) else all += next
    all
}

/** What this process has looked at of the memory between two places, page by page, or all of it when the system does not tell. */
private fun used(begin: Long, end: Long): List<Pair<Long, Long>> = runCatching {
    val page = Os.sysconf(OsConstants._SC_PAGESIZE)
    val about = ByteArray(((end - begin) / page * 8).toInt())
    RandomAccessFile("/proc/self/pagemap", "r").use {
        it.seek(begin / page * 8)
        it.readFully(about)
    }
    // Eight bytes about a page, and the highest two bits of the last one say that it is there, or was and has been put aside.
    (0 until about.size / 8).filter { about[it * 8 + 7].toInt() and 0xC0 != 0 }.map { begin + it * page to begin + (it + 1) * page }
}.getOrDefault(listOf()).ifEmpty { listOf(begin to end) }

/** The files of apps in memory, as /proc/self/maps has them. What the system itself uses is always there. */
internal fun piecesOf(maps: Sequence<String>, own: String, used: (Long, Long) -> List<Pair<Long, Long>> = ::used): List<Piece> {
    val found = mutableMapOf<String, MutableList<Piece>>()
    for (line in maps) {
        // 7c1c000000-7c20eeb000 r-xp 00630000 fd:05 1234      /product/app/WebView/WebView.apk
        val path = line.indexOf('/').let { if (it < 0) "" else line.substring(it) }
        if ("/app/" !in path && !path.endsWith(".relro") && !("/dalvik-cache/" in path && '@' in path)) continue
        val size = File(path).takeIf(File::canRead)?.length() ?: 0
        val (span, _, start) = line.split(' ', limit = 4)
        val (begin, end) = span.split('-').map { it.toLong(16) }
        // A quarter of our library no start needs: licences, other languages, what to do after an error. In the
        // files of the browser the process of the pages needs something else, about which we do not know.
        for ((first, last) in if (own in path) used(begin, end) else listOf(begin to end)) {
            val from = start.toLong(16) + first - begin
            if (from < size) found.getOrPut(path) { mutableListOf() } += Piece(path, size, from, minOf(size, from + last - first))
        }
    }
    // First what is needed first, and the library of the browser, the biggest of all, at the end.
    return found.values.map(::joined).sortedWith(compareBy({ own !in it[0].path }, { pieces -> pieces.sumOf { it.to - it.from } })).flatten()
}

/** What tells the browser which letters a font has and how it looks. The letters themselves, most of a large font, can wait. */
internal fun partsOf(font: File): List<Piece> {
    val size = font.length()
    val head = ByteBuffer.wrap(ByteArray(minOf(size, NEAR.toLong()).toInt()))
    font.inputStream().use { it.read(head.array()) }
    // A collection begins with the places of its fonts, and a font with those of its tables.
    val fonts = if (head.getInt(0) == 0x74746366) List(head.getInt(8)) { head.getInt(12 + 4 * it) } else listOf(0)
    val spans = mutableListOf(0L to NEAR.toLong())
    for (at in fonts) for (i in 0 until head.getShort(at + 4)) {
        val table = at + 12 + 16 * i
        val from = head.getInt(table + 8).toLong()
        val to = from + head.getInt(table + 12)
        when (String(head.array(), table, 4, Charsets.ISO_8859_1)) {
            "glyf", "CFF2", "CBDT", "sbix", "SVG ", "GSUB", "GPOS" -> {}
            // What it has besides the letters stands at both ends of it.
            "CFF " -> spans += listOf(from to from + 3 * NEAR, to - 10 * NEAR to to)
            else -> spans += from to to
        }
    }
    return joined(spans.map { (from, to) -> Piece(font.path, size, maxOf(0, from), minOf(size, to)) })
}
