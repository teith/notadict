//! Sorted headword index, one file per dictionary.
//!
//! Entries are stored in blocks of [`BLOCK`]. Only the first key of each block
//! is kept in memory, so a lookup costs one small read however large the
//! dictionary is. Even that is read with the first lookup and not before: an app
//! that starts opens the indexes of all dictionaries at once.
//!
//! ```text
//! magic | u32 count | u32 blocks | u64 table position
//! entry*  : str folded, str headword (empty = same as folded), var a, var b
//! table*  : var position, str folded key of the first entry
//! ```

use crate::{
    bad,
    engine::cores,
    fold,
    io::{read_vec, Draft, Scratch},
    Result, Source,
};
use std::{
    cmp::Ordering,
    collections::{binary_heap::PeekMut, BinaryHeap},
    io::{BufWriter, Cursor, Seek, SeekFrom, Write},
    ops::Range,
    sync::{Arc, Mutex, OnceLock},
};

const MAGIC: &[u8; 8] = b"DICTIX02";
const HEAD: usize = 24;
const BLOCK: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub fold: String,
    pub word: String,
    /// Where the article is. The meaning belongs to the format.
    pub loc: (u64, u64),
}

/// Collects entries in any order and writes them sorted. What does not fit in the memory can be
/// put away with [`IndexBuilder::spill`]; the file is the same with it and without.
#[derive(Default)]
pub struct IndexBuilder {
    /// Entries as they will lie in the file. In pieces: one long list would be copied, and
    /// be there twice, every time it has to grow.
    pieces: Vec<Vec<u8>>,
    count: usize,
    size: usize,
    /// Sorted parts that were put away, in the order they came, and the file they are in.
    parts: Vec<Range<u64>>,
    file: Option<Arc<dyn Scratch>>,
}

const PIECE: usize = 1 << 20;
/// For all sorted parts together while they are read back.
const READ: usize = 4 << 20;

/// The first bytes of a key as numbers, which are in the order of the keys, or equal. Most entries
/// differ in them already, and reading an entry costs more. In Cyrillic they are eight letters.
type First = (u64, u64);

/// Where an entry is, for sorting.
struct Row {
    first: First,
    /// The number of the piece and the place in it.
    at: u64,
}

impl IndexBuilder {
    pub fn add(&mut self, word: &str, loc: (u64, u64)) {
        self.add_as(&fold(word), word, loc)
    }

    /// For keys that are compared literally, such as resource paths.
    pub fn add_as(&mut self, folded: &str, word: &str, loc: (u64, u64)) {
        if folded.is_empty() {
            return;
        }
        let shown = if word == folded { "" } else { word };
        // Four numbers take ten bytes each at most.
        let most = folded.len() + shown.len() + 40;
        if self.pieces.last().is_none_or(|p| p.capacity() - p.len() < most) {
            self.pieces.push(Vec::with_capacity(most.max(PIECE)));
        }
        let out = self.pieces.last_mut().unwrap();
        let before = out.len();
        put_str(out, folded);
        put_str(out, shown);
        put_var(out, loc.0);
        put_var(out, loc.1);
        self.size += out.len() - before;
        self.count += 1;
    }

    /// How much memory the entries take, with what it takes to sort them.
    pub fn taken(&self) -> usize {
        self.size + self.count * (size_of::<Row>() + size_of::<Row>() / 2)
    }

    /// An entry and all after it.
    fn at(&self, at: u64) -> &[u8] {
        &self.pieces[(at >> 32) as usize][at as u32 as usize..]
    }

    fn sorted(&self) -> Vec<Row> {
        let mut rows = Vec::with_capacity(self.count);
        for (i, piece) in self.pieces.iter().enumerate() {
            let mut p = Parser(piece);
            while !p.0.is_empty() {
                let at = (i as u64) << 32 | (piece.len() - p.0.len()) as u64;
                let Ok(r) = p.record() else { break };
                rows.push(Row { first: first(r.key), at });
            }
        }
        // Stable, so equal words keep the order of the dictionary.
        let sort = |rows: &mut [Row]| rows.sort_by(|a, b| a.first.cmp(&b.first).then_with(|| order(self.at(a.at), self.at(b.at))));
        let part = rows.len().div_ceil(cores().min(4)).max(10_000);
        if rows.len() > part {
            std::thread::scope(|s| rows.chunks_mut(part).for_each(|p| _ = s.spawn(|| sort(p))));
        }
        // Finds the sorted parts and only puts them together.
        sort(&mut rows);
        rows
    }

    /// Puts what there is so far into a file that `scratch` makes. When that fails, everything
    /// stays in the memory and can still be written.
    pub fn spill(&mut self, scratch: impl FnOnce() -> std::io::Result<Arc<dyn Scratch>>) -> std::io::Result<()> {
        if self.count == 0 {
            return Ok(());
        }
        let file = match &self.file {
            Some(f) => f.clone(),
            None => self.file.insert(scratch()?).clone(),
        };
        let from = self.parts.last().map_or(0, |p| p.end);
        let mut out = Vec::with_capacity(PIECE);
        for row in self.sorted() {
            let whole = record(self.at(row.at)).whole;
            if out.len() + whole.len() > PIECE {
                file.append(&out)?;
                out.clear();
            }
            out.extend(whole);
        }
        file.append(&out)?;
        self.parts.push(from..from + self.size as u64);
        self.pieces.clear();
        (self.count, self.size) = (0, 0);
        Ok(())
    }

    pub fn write(&self, out: &mut dyn Draft) -> Result<()> {
        let room = (READ / (self.parts.len() + 1)).clamp(16 << 10, 256 << 10);
        let mut parts = BinaryHeap::new();
        let put_away = self.file.iter().flat_map(|f| self.parts.iter().map(move |p| (f, p.clone())));
        let mut feeds: Vec<_> = put_away.map(|(file, left)| Feed::File { file: &**file, left, room, data: vec![], at: 0, len: 0 }).collect();
        feeds.push(Feed::Memory { from: self, rows: self.sorted().into_iter(), at: 0 });
        for (number, feed) in feeds.into_iter().enumerate() {
            let mut part = Part { feed, first: (0, 0), number };
            if part.next()? {
                parts.push(part);
            }
        }

        let mut out = BufWriter::with_capacity(256 << 10, out);
        out.write_all(&[0; HEAD])?;
        let (mut at, mut count) = (HEAD as u64, 0u32);
        let mut table = Vec::new();
        let mut last: Vec<u8> = Vec::new();
        while let Some(mut part) = parts.peek_mut() {
            let r = record(part.data());
            // Nobody needs the same entry twice.
            if r.whole != last {
                if count as usize % BLOCK == 0 {
                    put_var(&mut table, at);
                    put_bytes(&mut table, r.key);
                }
                out.write_all(r.whole)?;
                at += r.whole.len() as u64;
                count += 1;
                last.clear();
                last.extend(r.whole);
            }
            if !part.next()? {
                PeekMut::pop(part);
            }
        }
        out.write_all(&table)?;
        out.seek(SeekFrom::Start(0))?;
        out.write_all(MAGIC)?;
        out.write_all(&count.to_le_bytes())?;
        out.write_all(&count.div_ceil(BLOCK as u32).to_le_bytes())?;
        out.write_all(&at.to_le_bytes())?;
        Ok(out.flush()?)
    }

    /// For small ones, of which nothing was put away.
    pub fn build(self) -> Vec<u8> {
        let mut out = Cursor::new(Vec::with_capacity(HEAD + self.size));
        self.write(&mut out).expect("there is no file that could fail");
        out.into_inner()
    }
}

fn first(key: &[u8]) -> First {
    let mut out = [0; 16];
    let n = key.len().min(16);
    out[..n].copy_from_slice(&key[..n]);
    let both = u128::from_be_bytes(out);
    ((both >> 64) as u64, both as u64)
}

/// Which of the entries that these begin with comes first.
fn order(a: &[u8], b: &[u8]) -> Ordering {
    let (mut a, mut b) = (Parser(a), Parser(b));
    let mut next = || a.bytes().unwrap_or_default().cmp(b.bytes().unwrap_or_default());
    // The key, and only when that is the same the word.
    next().then_with(next)
}

/// The entry that this begins with.
fn record(data: &[u8]) -> Record<'_> {
    Parser(data).record().unwrap_or_default()
}

/// A sorted part of all entries, at one of them.
struct Part<'a> {
    feed: Feed<'a>,
    first: First,
    /// Equal words keep the order of the dictionary.
    number: usize,
}
enum Feed<'a> {
    Memory { from: &'a IndexBuilder, rows: std::vec::IntoIter<Row>, at: u64 },
    /// The entry is `len` bytes long and lies at `at` in `data`, after which `left` is to be read.
    File { file: &'a dyn Scratch, left: Range<u64>, room: usize, data: Vec<u8>, at: usize, len: usize },
}
impl Part<'_> {
    /// The entry, and maybe more after it.
    fn data(&self) -> &[u8] {
        match &self.feed {
            Feed::Memory { from, at, .. } => from.at(*at),
            Feed::File { data, at, .. } => &data[*at..],
        }
    }
    /// Goes on to the next entry, if there is one.
    fn next(&mut self) -> Result<bool> {
        match &mut self.feed {
            Feed::Memory { rows, at, .. } => {
                let Some(row) = rows.next() else { return Ok(false) };
                (*at, self.first) = (row.at, row.first);
            }
            Feed::File { file, left, room, data, at, len } => {
                *at += *len;
                loop {
                    if let Ok(r) = Parser(&data[*at..]).record() {
                        (*len, self.first) = (r.whole.len(), first(r.key));
                        break;
                    }
                    if left.is_empty() {
                        return if *at == data.len() { Ok(false) } else { bad("index is cut") };
                    }
                    data.drain(..*at);
                    *at = 0;
                    let had = data.len();
                    let more = (left.end - left.start).min(had.max(*room) as u64);
                    data.resize(had + more as usize, 0);
                    file.read_at(left.start, &mut data[had..])?;
                    left.start += more;
                }
            }
        }
        Ok(true)
    }
}
/// The heap gives the greatest, and what is wanted is the first.
impl Ord for Part<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        let same = || order(other.data(), self.data()).then(other.number.cmp(&self.number));
        other.first.cmp(&self.first).then_with(same)
    }
}
impl PartialOrd for Part<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl PartialEq for Part<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
impl Eq for Part<'_> {}

pub struct Index {
    src: Source,
    pub count: u32,
    /// How many blocks there are, and where they end and their table begins.
    n: u32,
    end: u64,
    table: OnceLock<Table>,
    /// The block read last: neighbours are often asked for one by one.
    last: Mutex<(usize, Arc<Vec<u8>>)>,
}

/// Position and first key of each block, as they are in the file: a string for each would take
/// far longer to make than all the reading.
struct Table {
    data: Vec<u8>,
    /// Where the row of each block begins.
    rows: Vec<u32>,
}
impl Table {
    fn read(data: Vec<u8>, n: u32) -> Result<Self> {
        let mut rows = Vec::with_capacity((n as usize).min(data.len()));
        let mut p = Parser(&data);
        for _ in 0..n {
            rows.push((data.len() - p.0.len()) as u32);
            p.var()?;
            let len = p.var()? as usize;
            match p.0.get(len..) {
                Some(rest) => p.0 = rest,
                None => return bad("index is cut"),
            }
        }
        Ok(Table { data, rows })
    }
    fn row(&self, i: usize) -> Parser<'_> {
        Parser(&self.data[self.rows[i] as usize..])
    }
    fn position(&self, i: usize) -> u64 {
        self.row(i).var().unwrap_or(0)
    }
    fn first(&self, row: u32) -> &[u8] {
        let mut p = Parser(&self.data[row as usize..]);
        let _ = p.var();
        p.bytes().unwrap_or_default()
    }
    /// The block where entries with this key, or the first ones after it, begin.
    fn find(&self, key: &str) -> usize {
        // Equal keys may begin in the block before the first one that matches.
        self.rows.partition_point(|row| self.first(*row) < key.as_bytes()).saturating_sub(1)
    }
    /// How many blocks begin with such a key.
    fn starting(&self, prefix: &str) -> usize {
        let from = self.rows.partition_point(|row| self.first(*row) < prefix.as_bytes());
        self.rows[from..].partition_point(|row| self.first(*row).starts_with(prefix.as_bytes()))
    }
}

impl Index {
    pub fn open(src: Source) -> Result<Self> {
        let head = read_vec(&*src, 0, HEAD as u64)?;
        if &head[..8] != MAGIC {
            return bad("index has another version");
        }
        let count = u32::from_le_bytes(head[8..12].try_into().unwrap());
        let n = u32::from_le_bytes(head[12..16].try_into().unwrap());
        let end = u64::from_le_bytes(head[16..24].try_into().unwrap());
        if end > src.len() {
            return bad("index is cut");
        }
        Ok(Index { src, count, n, end, table: OnceLock::new(), last: Default::default() })
    }

    /// Reads what the first lookup would otherwise wait for.
    pub fn warm(&self) -> Result<()> {
        self.table().map(drop)
    }

    fn table(&self) -> Result<&Table> {
        if let Some(t) = self.table.get() {
            return Ok(t);
        }
        let data = read_vec(&*self.src, self.end, self.src.len().saturating_sub(self.end))?;
        let t = Table::read(data, self.n)?;
        Ok(self.table.get_or_init(|| t))
    }

    /// Goes through entries from a block on, with their numbers, until `f` returns false.
    fn scan(&self, block: usize, mut f: impl FnMut(u32, Raw) -> bool) -> Result<()> {
        for i in block..self.n as usize {
            let data = self.block(i)?;
            let mut p = Parser(&data);
            let mut n = (i * BLOCK) as u32;
            while !p.0.is_empty() {
                if !f(n, p.entry()?) {
                    return Ok(());
                }
                n += 1;
            }
        }
        Ok(())
    }

    /// Visits entries from the given number on, in order, until `f` returns false.
    pub fn walk(&self, from: u32, mut f: impl FnMut(u32, Entry) -> bool) -> Result<()> {
        self.scan(from as usize / BLOCK, |n, e| n < from || f(n, e.own()))
    }

    /// Where the articles of all entries are.
    pub fn places(&self, mut f: impl FnMut(u32, (u64, u64))) -> Result<()> {
        self.scan(0, |n, e| {
            f(n, e.loc);
            true
        })
    }

    /// The number of the first entry whose key is not before `key`; `count` when all are.
    pub fn position(&self, key: &str) -> Result<u32> {
        let i = self.table()?.find(key);
        let mut at = self.count;
        self.walk((i * BLOCK) as u32, |n, e| {
            let before = e.fold.as_str() < key;
            if !before {
                at = n;
            }
            before
        })?;
        Ok(at)
    }

    /// The entry with a number that `walk` told.
    pub fn get(&self, n: u32) -> Result<Option<Entry>> {
        let mut out = None;
        self.walk(n, |_, e| {
            out = Some(e);
            false
        })?;
        Ok(out)
    }

    fn block(&self, i: usize) -> Result<Arc<Vec<u8>>> {
        let table = self.table()?;
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        if last.0 == i && !last.1.is_empty() {
            return Ok(last.1.clone());
        }
        let from = table.position(i);
        let to = if i + 1 < table.rows.len() { table.position(i + 1) } else { self.end };
        *last = (i, Arc::new(read_vec(&*self.src, from, to.saturating_sub(from))?));
        Ok(last.1.clone())
    }

    /// Goes through entries whose key starts with `prefix`.
    fn starting(&self, prefix: &str, mut f: impl FnMut(u32, Raw) -> bool) -> Result<()> {
        self.scan(self.table()?.find(prefix), |n, e| if e.key.starts_with(prefix) { f(n, e) } else { e.key < prefix })
    }

    /// Visits entries whose key starts with `prefix`, in order, until `f`
    /// returns false.
    pub fn prefix(&self, prefix: &str, mut f: impl FnMut(Entry) -> bool) -> Result<()> {
        self.starting(prefix, |_, e| f(e.own()))
    }

    /// The same with the numbers of entries.
    pub fn those(&self, prefix: &str, mut f: impl FnMut(u32, Entry) -> bool) -> Result<()> {
        self.starting(prefix, |n, e| f(n, e.own()))
    }

    /// The keys alone, as [`Self::prefix`] visits them, for going through many of them quickly.
    pub fn keys(&self, prefix: &str, mut f: impl FnMut(u32, &str)) -> Result<()> {
        self.starting(prefix, |n, e| {
            f(n, e.key);
            true
        })
    }

    /// How many entries have a key that starts with `prefix`, to within two blocks.
    pub fn about(&self, prefix: &str) -> Result<usize> {
        Ok(self.table()?.starting(prefix) * BLOCK)
    }

    /// All entries whose key equals `key`.
    pub fn exact(&self, key: &str) -> Result<Vec<Entry>> {
        Ok(self.some(key, usize::MAX)?.into_iter().map(|e| e.1).collect())
    }

    /// The first entries whose key equals `key`, with their numbers. A list of all forms of
    /// words may have thousands of them.
    pub fn some(&self, key: &str, most: usize) -> Result<Vec<(u32, Entry)>> {
        let mut out = Vec::new();
        self.starting(key, |n, e| {
            let same = e.key == key && out.len() < most;
            if same {
                out.push((n, e.own()));
            }
            same
        })?;
        Ok(out)
    }
}

pub fn put_var(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}
pub fn put_str(out: &mut Vec<u8>, s: &str) {
    put_bytes(out, s.as_bytes())
}
fn put_bytes(out: &mut Vec<u8>, s: &[u8]) {
    put_var(out, s.len() as u64);
    out.extend(s);
}

/// An entry as it lies in the file, for sorting.
#[derive(Default)]
struct Record<'a> {
    key: &'a [u8],
    whole: &'a [u8],
}

struct Raw<'a> {
    key: &'a str,
    word: &'a str,
    loc: (u64, u64),
}
impl Raw<'_> {
    fn own(&self) -> Entry {
        let word = if self.word.is_empty() { self.key } else { self.word };
        Entry { fold: self.key.into(), word: word.into(), loc: self.loc }
    }
}

/// Reads what `put_var` and `put_str` have written.
pub struct Parser<'a>(pub &'a [u8]);
impl<'a> Parser<'a> {
    fn record(&mut self) -> Result<Record<'a>> {
        let all = self.0;
        let key = self.bytes()?;
        (self.bytes()?, self.var()?, self.var()?);
        Ok(Record { key, whole: &all[..all.len() - self.0.len()] })
    }
    fn entry(&mut self) -> Result<Raw<'a>> {
        Ok(Raw { key: self.str()?, word: self.str()?, loc: (self.var()?, self.var()?) })
    }
    #[inline]
    pub fn var(&mut self) -> Result<u64> {
        // Most are lengths of words.
        if let [b @ 0..=0x7f, rest @ ..] = self.0 {
            self.0 = rest;
            return Ok(*b as u64);
        }
        self.long_var()
    }
    fn long_var(&mut self) -> Result<u64> {
        let mut v = 0;
        for shift in (0..64).step_by(7) {
            let Some((&b, rest)) = self.0.split_first() else { break };
            self.0 = rest;
            v |= ((b & 0x7f) as u64) << shift;
            if b < 0x80 {
                return Ok(v);
            }
        }
        bad("index is cut")
    }
    fn bytes(&mut self) -> Result<&'a [u8]> {
        let n = self.var()? as usize;
        if n > self.0.len() {
            return bad("index is cut");
        }
        let (s, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(s)
    }
    pub fn str(&mut self) -> Result<&'a str> {
        std::str::from_utf8(self.bytes()?).or_else(|_| bad("index is not UTF-8"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ReadAt;

    #[test]
    fn finds_every_word_across_blocks() {
        let mut b = IndexBuilder::default();
        for i in 0..1000u64 {
            b.add(&format!("Word{i:04}"), (i, 7));
        }
        // More equal keys than fit in one block.
        for i in 0..200u64 {
            b.add("same", (i, 0));
        }
        let ix = Index::open(Arc::new(b.build())).unwrap();
        assert_eq!(ix.count, 1200);
        for i in 0..1000u64 {
            let e = ix.exact(&format!("word{i:04}")).unwrap();
            assert_eq!(e.len(), 1);
            assert_eq!((e[0].word.as_str(), e[0].loc), (format!("Word{i:04}").as_str(), (i, 7)));
        }
        assert_eq!(ix.exact("same").unwrap().len(), 200);
        assert!(ix.exact("nope").unwrap().is_empty());
        assert_eq!([ix.position("").unwrap(), ix.position("same").unwrap(), ix.position("word0500").unwrap()], [0, 0, 700]);
        assert_eq!([ix.position("word05005").unwrap(), ix.position("x").unwrap()], [701, 1200]);
        let mut n = 0;
        ix.prefix("word01", |_| { n += 1; true }).unwrap();
        assert_eq!(n, 100);
        let mut numbers = Vec::new();
        ix.keys("word001", |n, k| numbers.push((n, k.to_string()))).unwrap();
        assert_eq!((numbers.len(), &numbers[3]), (10, &(213, "word0013".to_string())));
        let some: Vec<_> = ix.some("same", 70).unwrap().into_iter().map(|(n, e)| (n as u64, e.loc.0)).collect();
        assert_eq!(some, (0..70).map(|i| (i, i)).collect::<Vec<_>>());
        for (prefix, all) in [("word", 1000), ("same", 200), ("word0", 1000), ("word05", 100), ("x", 0), ("", 1200)] {
            let about = ix.about(prefix).unwrap();
            assert!(about.abs_diff(all) <= 2 * BLOCK, "{prefix}: {about}");
        }
        let mut places = Vec::new();
        ix.places(|n, loc| places.push((n, loc))).unwrap();
        assert_eq!((places.len(), places[0], places[205]), (1200, (0, (0, 0)), (205, (5, 7))));
    }

    /// Has room for so many bytes.
    struct Small(std::fs::File, usize);
    impl ReadAt for Small {
        fn len(&self) -> u64 {
            ReadAt::len(&self.0)
        }
        fn read_at(&self, pos: u64, buf: &mut [u8]) -> std::io::Result<()> {
            ReadAt::read_at(&self.0, pos, buf)
        }
    }
    impl Scratch for Small {
        fn append(&self, data: &[u8]) -> std::io::Result<()> {
            if self.len() as usize + data.len() > self.1 {
                // A full disk takes a part of it.
                self.0.append(&data[..data.len() / 2])?;
                return Err(std::io::ErrorKind::StorageFull.into());
            }
            self.0.append(data)
        }
    }

    #[test]
    fn the_same_file_however_little_memory_there_is() {
        // Few different words, so that many are equal or begin alike; some entries come twice.
        let mut x = 1u32;
        let mut next = |n: u32| {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            (x >> 8) % n
        };
        let mut all: Vec<(String, String, (u64, u64))> = Vec::new();
        for i in 0..20_000 {
            let key = match next(4) {
                0 => format!("под{}", next(300)),
                1 => format!("a{}", "\0".repeat(next(12) as usize)),
                2 => format!("beginning {}", next(3000)),
                _ => "z".repeat(1 + next(400) as usize),
            };
            let word = if next(2) == 0 { key.to_uppercase() } else { key.clone() };
            all.push((key, word, (next(3) as u64, if next(9) == 0 { u64::MAX } else { 1 })));
            if i % 7 == 0 {
                all.push(all[next(all.len() as u32) as usize].clone());
            }
        }
        let mut want: Vec<Entry> = all.iter().map(|(fold, word, loc)| Entry { fold: fold.clone(), word: word.clone(), loc: *loc }).collect();
        // A word that is its own key comes before those written in another way.
        fn order(e: &Entry) -> (&str, &str) {
            (&e.fold, if e.word == e.fold { "" } else { &e.word })
        }
        want.sort_by(|a, b| order(a).cmp(&order(b)));
        want.dedup();

        let build = |every: usize, room: usize| {
            let mut b = IndexBuilder::default();
            let mut full = false;
            for (i, (key, word, loc)) in all.iter().enumerate() {
                b.add_as(key, word, *loc);
                if i % every == every - 1 && !full {
                    full = b.spill(|| Ok(Arc::new(Small(tempfile::tempfile()?, room)))).is_err();
                }
            }
            assert_eq!(full, room < usize::MAX);
            b.build()
        };
        let whole = build(usize::MAX, usize::MAX);
        let ix = Index::open(Arc::new(whole.clone())).unwrap();
        let mut found = Vec::new();
        ix.walk(0, |_, e| {
            found.push(e);
            true
        })
        .unwrap();
        assert!(found == want);
        for (every, room) in [(1000, usize::MAX), (7001, usize::MAX), (all.len(), usize::MAX), (1000, 300_000), (1000, 0)] {
            assert!(build(every, room) == whole, "{every} {room}");
        }
    }

    #[test]
    fn empty() {
        let ix = Index::open(Arc::new(IndexBuilder::default().build())).unwrap();
        assert!(ix.exact("a").unwrap().is_empty());
    }
}
