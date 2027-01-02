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
//!
//! Packed indexes ([`Index::pack`]) have another magic and are the same but for the blocks: each is `var` its length
//! and then what LZ4 has made of it. They take less than half the room, but [`Index::having`] has to unpack them.

use crate::{
    bad,
    crew::cores,
    fold,
    io::{Draft, Scratch},
    Result, Source,
};
use std::{
    cmp::Ordering,
    collections::{binary_heap::PeekMut, BinaryHeap},
    io::{BufWriter, Cursor, Seek, SeekFrom, Write},
    mem::replace,
    ops::Range,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

const MAGIC: &[u8; 8] = b"DICTIX02";
/// Of packed ones. A digit comes after it: how deep into phrases it goes, see `DEEPEST` in the engine.
const PACKED: &[u8; 7] = b"DICTLZ1";
const HEAD: usize = 24;
const BLOCK: usize = 64;
/// How many blocks are read at a time when it goes on and on.
const MANY: usize = 32;
/// What takes longer to read was not in memory.
const SLOW: Duration = Duration::from_micros(50);
/// From a slow disk this much comes sooner than a piece somewhere else.
const NEAR: u64 = 64 << 10;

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
        self.write_as(out, None)
    }
    /// Packed, with a note how deep it goes.
    pub fn pack(&self, out: &mut dyn Draft, deep: u8) -> Result<()> {
        self.write_as(out, Some(deep))
    }
    fn write_as(&self, out: &mut dyn Draft, deep: Option<u8>) -> Result<()> {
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

        let mut out = Writer::new(out, deep)?;
        while let Some(mut part) = parts.peek_mut() {
            let r = record(part.data());
            out.push(&r)?;
            if !part.next()? {
                PeekMut::pop(part);
            }
        }
        out.finish()
    }

    /// For small ones, of which nothing was put away.
    pub fn build(self) -> Vec<u8> {
        let mut out = Cursor::new(Vec::with_capacity(HEAD + self.size));
        self.write(&mut out).expect("there is no file that could fail");
        out.into_inner()
    }
}

/// Writes an index out of entries that come in order.
struct Writer<'a> {
    out: BufWriter<&'a mut dyn Draft>,
    /// Packed, and how deep it goes.
    deep: Option<u8>,
    at: u64,
    count: u32,
    table: Vec<u8>,
    last: Vec<u8>,
    /// What is still to be packed.
    block: Vec<u8>,
}
impl<'a> Writer<'a> {
    fn new(out: &'a mut dyn Draft, deep: Option<u8>) -> Result<Self> {
        let mut out = BufWriter::with_capacity(256 << 10, out);
        out.write_all(&[0; HEAD])?;
        Ok(Writer { out, deep, at: HEAD as u64, count: 0, table: vec![], last: vec![], block: vec![] })
    }
    fn push(&mut self, r: &Record) -> Result<()> {
        // Nobody needs the same entry twice.
        if r.whole == self.last {
            return Ok(());
        }
        if self.count as usize % BLOCK == 0 {
            self.put_block()?;
            put_var(&mut self.table, self.at);
            put_bytes(&mut self.table, r.key);
        }
        if self.deep.is_some() {
            self.block.extend(r.whole);
        } else {
            self.out.write_all(r.whole)?;
            self.at += r.whole.len() as u64;
        }
        self.count += 1;
        self.last.clear();
        self.last.extend(r.whole);
        Ok(())
    }
    fn put_block(&mut self) -> Result<()> {
        if self.block.is_empty() {
            return Ok(());
        }
        let mut len = Vec::new();
        put_var(&mut len, self.block.len() as u64);
        let packed = lz4_flex::block::compress(&self.block);
        self.out.write_all(&len)?;
        self.out.write_all(&packed)?;
        self.at += (len.len() + packed.len()) as u64;
        self.block.clear();
        Ok(())
    }
    fn finish(mut self) -> Result<()> {
        self.put_block()?;
        self.out.write_all(&self.table)?;
        self.out.seek(SeekFrom::Start(0))?;
        self.out.write_all(&head(magic(self.deep), self.count, self.count.div_ceil(BLOCK as u32), self.at))?;
        Ok(self.out.flush()?)
    }
}

fn magic(deep: Option<u8>) -> [u8; 8] {
    let mut out = *MAGIC;
    if let Some(deep) = deep {
        out[..7].copy_from_slice(PACKED);
        out[7] = b'0' + deep;
    }
    out
}

/// Adds what `Writer::put_block` was given.
fn unpack(packed: &[u8], out: &mut Vec<u8>) -> Result<()> {
    let mut p = Parser(packed);
    let len = p.var()? as usize;
    // LZ4 cannot make more of it, so a damaged length does not take all the memory.
    if len > 255 * packed.len() {
        return bad("index is damaged");
    }
    let from = out.len();
    out.resize(from + len, 0);
    match lz4_flex::block::decompress_into(p.0, &mut out[from..]) {
        Ok(n) if n == len => Ok(()),
        _ => bad("index is damaged"),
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

fn head(magic: [u8; 8], count: u32, blocks: u32, table: u64) -> [u8; HEAD] {
    let mut out = [0; HEAD];
    out[..8].copy_from_slice(&magic);
    out[8..12].copy_from_slice(&count.to_le_bytes());
    out[12..16].copy_from_slice(&blocks.to_le_bytes());
    out[16..].copy_from_slice(&table.to_le_bytes());
    out
}

pub struct Index {
    src: Source,
    pub count: u32,
    /// Of packed ones: how deep into phrases it goes.
    pub deep: Option<u8>,
    /// How many blocks there are, where they end and their table begins, and where that ends.
    n: u32,
    end: u64,
    len: u64,
    table: OnceLock<Table>,
    /// The block read last: neighbours are often asked for one by one.
    last: Mutex<(usize, Arc<Vec<u8>>)>,
}

/// Position and first key of each block, as they are in the file: a string for each would take
/// far longer to make than all the reading.
struct Table {
    /// Other things may be there too.
    data: Arc<Vec<u8>>,
    place: Range<usize>,
    /// Where the row of each block begins.
    rows: Vec<u32>,
}
impl Table {
    fn read(data: Arc<Vec<u8>>, place: Range<usize>, n: u32) -> Result<Self> {
        let mut rows = Vec::with_capacity((n as usize).min(place.len()));
        let Some(mine) = data.get(..place.end).filter(|d| place.start <= d.len()) else { return bad("index is cut") };
        let mut p = Parser(&mine[place.start..]);
        for _ in 0..n {
            rows.push((place.end - p.0.len()) as u32);
            p.var()?;
            let len = p.var()? as usize;
            match p.0.get(len..) {
                Some(rest) => p.0 = rest,
                None => return bad("index is cut"),
            }
        }
        Ok(Table { data, place, rows })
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
    /// The first block, from this one on, that does not begin before the key. Mostly it is this one, when several keys
    /// are looked for in their order.
    fn from(&self, i: usize, key: &[u8]) -> usize {
        let (mut i, mut end) = (i, self.rows.len());
        let mut middle = i;
        while i < end {
            if self.first(self.rows[middle]) < key {
                i = middle + 1;
            } else {
                end = middle;
            }
            middle = (i + end) / 2;
        }
        i
    }
    /// The block where entries with this key, or the first ones after it, begin.
    fn find(&self, key: &str) -> usize {
        // Equal keys may begin in the block before the first one that matches.
        self.from(0, key.as_bytes()).saturating_sub(1)
    }
    /// How many blocks begin with such a key.
    fn starting(&self, prefix: &str) -> usize {
        let from = self.from(0, prefix.as_bytes());
        self.rows[from..].partition_point(|row| self.first(*row).starts_with(prefix.as_bytes()))
    }
}

/// One without any entries.
impl Default for Index {
    fn default() -> Self {
        Self::open(Arc::new(IndexBuilder::default().build())).unwrap()
    }
}

impl Index {
    pub fn open(src: Source) -> Result<Self> {
        let mut head = [0; HEAD];
        src.read_at(0, &mut head)?;
        Self::with(src, &head)
    }
    fn with(src: Source, head: &[u8]) -> Result<Self> {
        let len = src.len();
        let deep = match head.get(..8) {
            Some(m) if m == MAGIC => None,
            Some([m @ .., deep @ b'0'..=b'9']) if head.len() >= HEAD && m == PACKED => Some(deep - b'0'),
            _ => return bad("index has another version"),
        };
        if head.len() < HEAD {
            return bad("index is cut");
        }
        let count = u32::from_le_bytes(head[8..12].try_into().unwrap());
        let n = u32::from_le_bytes(head[12..16].try_into().unwrap());
        let end = u64::from_le_bytes(head[16..HEAD].try_into().unwrap());
        if end > len {
            return bad("index is cut");
        }
        Ok(Index { src, count, deep, n, end, len, table: OnceLock::new(), last: Default::default() })
    }

    /// All that is read before the first lookup, for `recall`.
    pub fn outline(&self) -> Result<Vec<u8>> {
        let table = self.table()?;
        Ok([&head(magic(self.deep), self.count, self.n, self.end), &table.data[table.place.clone()]].concat())
    }
    /// The same as `open`, with nothing read but what is in this place already. It fails when the file is another one.
    pub fn recall(src: Source, data: &Arc<Vec<u8>>, outline: Range<usize>) -> Result<Self> {
        let index = Self::with(src, data.get(outline.clone()).unwrap_or_default())?;
        let table = outline.start + HEAD..outline.end;
        if index.len - index.end != table.len() as u64 {
            return bad("index is another one");
        }
        let _ = index.table.set(Table::read(data.clone(), table, index.n)?);
        Ok(index)
    }

    /// Reads what the first lookup would otherwise wait for.
    pub fn warm(&self) -> Result<()> {
        self.table().map(drop)
    }

    fn table(&self) -> Result<&Table> {
        if let Some(t) = self.table.get() {
            return Ok(t);
        }
        let mut data = vec![0; (self.len - self.end) as usize];
        self.src.read_at(self.end, &mut data)?;
        let all = 0..data.len();
        let t = Table::read(Arc::new(data), all, self.n)?;
        Ok(self.table.get_or_init(|| t))
    }

    /// Where the entries of some blocks are.
    fn place(&self, blocks: &Range<usize>) -> Result<Range<u64>> {
        let table = self.table()?;
        let from = |i| if i < table.rows.len() { table.position(i) } else { self.end };
        let place = from(blocks.start)..from(blocks.end);
        if place.start > place.end || place.end > self.end {
            return bad("index is cut");
        }
        Ok(place)
    }
    fn read(&self, blocks: Range<usize>) -> Result<Vec<u8>> {
        let place = self.place(&blocks)?;
        let mut data = vec![0; (place.end - place.start) as usize];
        self.src.read_at(place.start, &mut data)?;
        if self.deep.is_none() {
            return Ok(data);
        }
        let mut out = Vec::with_capacity(3 * data.len());
        for i in blocks {
            let mine = self.place(&(i..i + 1))?;
            let Some(packed) = data.get((mine.start - place.start) as usize..(mine.end - place.start) as usize) else { return bad("index is cut") };
            unpack(packed, &mut out)?;
        }
        Ok(out)
    }
    /// Writes the same, packed and only with what is not deeper into phrases than that. Nothing has to be sorted.
    pub fn pack(&self, out: &mut dyn Draft, deep: u8) -> Result<()> {
        let mut out = Writer::new(out, Some(deep))?;
        let mut whole = Vec::new();
        self.scan(0, |_, e| {
            if e.loc.0 <= deep as u64 {
                whole.clear();
                put_bytes(&mut whole, e.key);
                put_bytes(&mut whole, e.word);
                put_var(&mut whole, e.loc.0);
                put_var(&mut whole, e.loc.1);
                out.push(&Record { key: e.key, whole: &whole })?;
            }
            Ok(true)
        })?;
        out.finish()
    }
    fn block(&self, i: usize) -> Result<Arc<Vec<u8>>> {
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        if last.0 != i || last.1.is_empty() {
            *last = (i, Arc::new(self.read(i..i + 1)?));
        }
        Ok(last.1.clone())
    }

    /// Goes through entries from a block on, with their numbers, until `f` returns false.
    fn scan(&self, block: usize, mut f: impl FnMut(u32, Raw) -> Result<bool>) -> Result<()> {
        self.read_on(block, |blocks, data| {
            let mut p = Parser(data);
            let mut n = (blocks.start * BLOCK) as u32;
            while !p.0.is_empty() {
                if !f(n, p.entry()?)? {
                    return Ok(false);
                }
                n += 1;
            }
            Ok(true)
        })
    }
    /// Reads from a block on until `f` returns false. Mostly that is with the first one already.
    fn read_on(&self, mut block: usize, mut f: impl FnMut(Range<usize>, &[u8]) -> Result<bool>) -> Result<()> {
        let end = self.n as usize;
        let mut many = 1;
        while block < end {
            let next = (block + many).min(end);
            let data = if many == 1 { self.block(block)? } else { Arc::new(self.read(block..next)?) };
            if !f(block..next, &data)? {
                break;
            }
            block = next;
            many = (many * 2).min(MANY);
        }
        Ok(())
    }

    /// Visits entries from the given number on, in order, until `f` returns false.
    pub fn walk(&self, from: u32, mut f: impl FnMut(u32, Seen) -> bool) -> Result<()> {
        self.scan(from as usize / BLOCK, |n, e| Ok(n < from || f(n, e.see()?)))
    }

    /// Where the articles of all entries are.
    pub fn places(&self, mut f: impl FnMut(u32, (u64, u64))) -> Result<()> {
        self.scan(0, |n, e| {
            f(n, e.loc);
            Ok(true)
        })
    }

    /// The number of the first entry whose key is not before `key`; `count` when all are.
    pub fn position(&self, key: &str) -> Result<u32> {
        let mut at = self.count;
        self.scan(self.table()?.find(key), |n, e| {
            let before = e.key < key.as_bytes();
            if !before {
                at = n;
            }
            Ok(before)
        })?;
        Ok(at)
    }

    /// Visits entries from the given number on that have `piece` in their key, in order, until `f` returns false.
    /// Blocks without it are only passed by.
    pub fn having(&self, piece: &str, from: u32, mut f: impl FnMut(u32, Seen) -> bool) -> Result<()> {
        if piece.is_empty() {
            return self.walk(from, f);
        }
        if self.deep.is_some() {
            return self.walk(from, |n, e| !e.fold.contains(piece) || f(n, e));
        }
        let finder = memchr::memmem::Finder::new(piece);
        self.read_on(from as usize / BLOCK, |blocks, mut data| {
            for i in blocks {
                let place = self.place(&(i..i + 1))?;
                let Some((block, rest)) = data.split_at_checked((place.end - place.start) as usize) else { return bad("index is cut") };
                data = rest;
                let mut p = Parser(block);
                let mut n = (i * BLOCK) as u32;
                // Where it is next: in a key, in a word as it is written, or where two of them meet.
                let mut next = finder.find(block);
                while let Some(at) = next {
                    let e = p.entry()?;
                    let end = block.len() - p.0.len();
                    if at < end {
                        if n >= from && finder.find(e.key).is_some() && !f(n, e.see()?) {
                            return Ok(false);
                        }
                        next = finder.find(p.0).map(|at| end + at);
                    }
                    n += 1;
                }
            }
            Ok(true)
        })
    }

    /// The entry with a number that `walk` told.
    pub fn get(&self, n: u32) -> Result<Option<Entry>> {
        let mut out = None;
        self.walk(n, |_, e| {
            out = Some(e.own());
            false
        })?;
        Ok(out)
    }
    /// The entries with these numbers, which are in order. `f` gets the place among them.
    pub fn these(&self, numbers: &[u32], mut f: impl FnMut(usize, Seen)) -> Result<()> {
        let mut i = 0;
        while let Some(first) = numbers.get(i).filter(|n| **n < self.count) {
            let block = *first as usize / BLOCK;
            let data = self.block(block)?;
            let mut p = Parser(&data);
            let mut n = block * BLOCK;
            while let Some(wanted) = numbers.get(i).filter(|n| **n as usize / BLOCK == block) {
                if p.0.is_empty() {
                    i += 1;
                    continue;
                }
                let e = p.entry()?;
                if n == *wanted as usize {
                    f(i, e.see()?);
                    i += 1;
                }
                n += 1;
            }
        }
        Ok(())
    }

    /// Goes through entries whose key starts with `prefix`.
    fn starting(&self, prefix: &str, mut f: impl FnMut(u32, Raw) -> Result<bool>) -> Result<()> {
        let key = prefix.as_bytes();
        self.scan(self.table()?.find(prefix), |n, e| if e.key.starts_with(key) { f(n, e) } else { Ok(e.key < key) })
    }

    /// Visits entries whose key starts with `prefix`, in order, until `f` returns false.
    pub fn prefix(&self, prefix: &str, mut f: impl FnMut(Seen) -> bool) -> Result<()> {
        self.starting(prefix, |_, e| Ok(f(e.see()?)))
    }

    /// The same with the numbers of entries.
    pub fn those(&self, prefix: &str, mut f: impl FnMut(u32, Seen) -> bool) -> Result<()> {
        self.starting(prefix, |n, e| Ok(f(n, e.see()?)))
    }

    /// The keys alone, as [`Self::prefix`] visits them, for going through many of them quickly.
    pub fn keys(&self, prefix: &str, mut f: impl FnMut(u32, &str)) -> Result<()> {
        self.starting(prefix, |n, e| {
            f(n, text(e.key)?);
            Ok(true)
        })
    }

    /// How many entries have a key that starts with `prefix`, to within two blocks.
    pub fn about(&self, prefix: &str) -> Result<usize> {
        Ok(self.table()?.starting(prefix) * BLOCK)
    }

    /// All entries whose key equals `key`.
    pub fn exact(&self, key: &str) -> Result<Vec<Entry>> {
        let mut out = Vec::new();
        self.among(&[key], |_, e| out.push(e.own()))?;
        Ok(out)
    }

    /// The first entries whose key equals `key`, with their numbers. A list of all forms of
    /// words may have thousands of them.
    pub fn some(&self, key: &str, most: usize) -> Result<Vec<(u32, Entry)>> {
        let mut out = Vec::new();
        self.starting(key, |n, e| {
            let same = e.key == key.as_bytes() && out.len() < most;
            if same {
                out.push((n, e.see()?.own()));
            }
            Ok(same)
        })?;
        Ok(out)
    }

    /// How much of the beginning of a key any entry has, in bytes.
    pub fn common(&self, key: &str) -> Result<usize> {
        let mut most = 0;
        self.scan(self.table()?.find(key), |_, e| {
            most = most.max(e.key.iter().zip(key.as_bytes()).take_while(|(a, b)| a == b).count());
            Ok(e.key < key.as_bytes())
        })?;
        Ok(most)
    }

    /// Visits entries whose key is one of `keys`, with the place of that key among them. They are in order, and so is
    /// the reading: hundreds of them take little longer than one.
    pub fn among(&self, keys: &[&str], mut f: impl FnMut(usize, Seen)) -> Result<()> {
        self.numbered(keys, |at, _, e| f(at, e))
    }
    /// The same with the numbers of entries.
    pub fn numbered(&self, keys: &[&str], mut f: impl FnMut(usize, u32, Seen)) -> Result<()> {
        let table = self.table()?;
        // Blocks that follow one another are read together.
        let mut parts: Vec<Range<usize>> = Vec::new();
        let mut next = 0;
        for key in keys {
            let key = key.as_bytes();
            next = table.from(next, key);
            // Those with this key may begin in the block before, and go on for several.
            let end = table.rows[next..].iter().position(|row| table.first(*row) != key).map_or(table.rows.len(), |n| next + n);
            let start = next.saturating_sub(1);
            match parts.last_mut() {
                Some(part) if part.end >= start => part.end = part.end.max(end),
                _ if start < end => parts.push(start..end),
                _ => {}
            }
        }
        let mut at = 0;
        let mut fetched = cfg!(target_family = "wasm");
        for (i, part) in parts.iter().enumerate() {
            let since = (!fetched).then(Instant::now);
            let data = self.read(part.clone())?;
            if since.is_some_and(|t| t.elapsed() > SLOW) {
                fetched = true;
                self.fetch(&parts[i + 1..])?;
            }
            let mut p = Parser(&data);
            for n in (part.start * BLOCK) as u32.. {
                if p.0.is_empty() {
                    break;
                }
                let e = p.entry()?;
                while keys.get(at).is_some_and(|key| key.as_bytes() < e.key) {
                    at += 1;
                }
                match keys.get(at) {
                    Some(key) if key.as_bytes() == e.key => f(at, n, e.see()?),
                    Some(_) => {}
                    None => return Ok(()),
                }
            }
        }
        Ok(())
    }

    /// Lets the disk bring what is not in memory all at once instead of piece after piece.
    fn fetch(&self, parts: &[Range<usize>]) -> Result<()> {
        let mut all = parts.iter().map(|p| self.place(p));
        let Some(mut run) = all.next().transpose()? else { return Ok(()) };
        for place in all {
            let place = place?;
            if place.start.saturating_sub(run.end) > NEAR {
                self.src.ahead(replace(&mut run, place));
            } else {
                run.end = place.end;
            }
        }
        self.src.ahead(run);
        Ok(())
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

/// An entry as it is in the file. Most are only passed by.
struct Raw<'a> {
    key: &'a [u8],
    word: &'a [u8],
    loc: (u64, u64),
}
impl<'a> Raw<'a> {
    fn see(&self) -> Result<Seen<'a>> {
        let word = if self.word.is_empty() { self.key } else { self.word };
        Ok(Seen { fold: text(self.key)?, word: text(word)?, loc: self.loc })
    }
}
fn text(bytes: &[u8]) -> Result<&str> {
    std::str::from_utf8(bytes).or_else(|_| bad("index is not UTF-8"))
}

/// An entry that is only looked at.
pub struct Seen<'a> {
    pub fold: &'a str,
    pub word: &'a str,
    pub loc: (u64, u64),
}
impl Seen<'_> {
    pub fn own(&self) -> Entry {
        Entry { fold: self.fold.into(), word: self.word.into(), loc: self.loc }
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
        Ok(Raw { key: self.bytes()?, word: self.bytes()?, loc: (self.var()?, self.var()?) })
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
        text(self.bytes()?)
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

    #[test]
    fn packed_ones_answer_the_same() {
        let mut b = IndexBuilder::default();
        for i in 0..5000u64 {
            b.add(&format!("The {} house of phrase {}", i * 7919 % 5000, i % 40), (i % 9 + 1, 0));
        }
        b.add(&"long ".repeat(20_000), (1, 0));
        let mut packed = Cursor::new(Vec::new());
        b.pack(&mut packed, 9).unwrap();
        let (packed, plain) = (packed.into_inner(), b.build());
        assert!(packed.len() * 2 < plain.len(), "{} {}", packed.len(), plain.len());
        let plain = Index::open(Arc::new(plain)).unwrap();
        let mut again = Cursor::new(Vec::new());
        plain.pack(&mut again, 9).unwrap();
        // From the lists of a dictionary or from its old index.
        assert!(packed == again.into_inner());
        let index = Index::open(Arc::new(packed.clone())).unwrap();
        assert_eq!((index.deep, index.count, plain.deep), (Some(9), plain.count, None));
        let all = |ix: &Index, prefix: &str| {
            let mut out = Vec::new();
            ix.prefix(prefix, |e| { out.push(e.own()); true }).unwrap();
            out
        };
        let having = |ix: &Index| {
            let mut out = Vec::new();
            ix.having("77 house", 100, |n, e| { out.push((n, e.own())); true }).unwrap();
            out
        };
        for prefix in ["", "the 1", "the 4999 house", "long", "x"] {
            assert_eq!(all(&index, prefix), all(&plain, prefix), "{prefix}");
        }
        assert_eq!(having(&index), having(&plain));
        assert_eq!(index.exact("the 77 house of phrase 3").unwrap(), plain.exact("the 77 house of phrase 3").unwrap());
        // Only a part of it.
        let mut less = Cursor::new(Vec::new());
        index.pack(&mut less, 2).unwrap();
        let less = Index::open(Arc::new(less.into_inner())).unwrap();
        assert_eq!((less.deep, all(&less, "")), (Some(2), all(&plain, "").into_iter().filter(|e| e.loc.0 <= 2).collect()));
        // A damaged file is an error and nothing worse.
        for at in (0..packed.len()).step_by(97) {
            let mut bad = packed.clone();
            bad[at] ^= 0x55;
            if let Ok(ix) = Index::open(Arc::new(bad)) {
                let _ = ix.prefix("", |_| true);
            }
        }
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
            found.push(e.own());
            true
        })
        .unwrap();
        assert!(found == want);
        for (every, room) in [(1000, usize::MAX), (7001, usize::MAX), (all.len(), usize::MAX), (1000, 300_000), (1000, 0)] {
            assert!(build(every, room) == whole, "{every} {room}");
        }
    }

    /// Remembers what has been read.
    struct Counted(Vec<u8>, Mutex<Vec<Range<u64>>>);
    impl crate::ReadAt for Counted {
        fn len(&self) -> u64 {
            self.0.len() as u64
        }
        fn read_at(&self, pos: u64, buf: &mut [u8]) -> std::io::Result<()> {
            self.1.lock().unwrap().push(pos..pos + buf.len() as u64);
            self.0.read_at(pos, buf)
        }
    }

    #[test]
    fn finds_many_words_in_one_pass() {
        let mut b = IndexBuilder::default();
        for i in 0..2000u64 {
            b.add(&format!("w{i:04}"), (i, 1));
        }
        for i in 0..150u64 {
            b.add("w1000", (10_000 + i, 1));
        }
        let src = Arc::new(Counted(b.build(), Mutex::default()));
        let ix = Index::open(src.clone()).unwrap();
        ix.warm().unwrap();
        // Before the first, after the last, twice the same, on both sides of blocks, and in none.
        let mut keys: Vec<String> = (0..2000).step_by(7).map(|i| format!("w{i:04}")).collect();
        keys.extend(["", "a", "w", "w0062", "w0064", "w0065", "w1000", "w1000", "w1000x", "w1999", "w1999x", "x", "zzz"].map(String::from));
        keys.sort();
        let keys: Vec<&str> = keys.iter().map(|k| k.as_str()).collect();
        let mut found = vec![vec![]; keys.len()];
        src.1.lock().unwrap().clear();
        ix.among(&keys, |i, e| found[i].push(e.own())).unwrap();
        // What comes twice is told once.
        let twice = keys.iter().rposition(|k| *k == "w1000").unwrap();
        assert!(found[twice].is_empty());
        found[twice] = found[twice - 1].clone();
        let mut reads = std::mem::take(&mut *src.1.lock().unwrap());
        for (key, found) in keys.iter().zip(&found) {
            assert_eq!(found, &ix.exact(key).unwrap(), "{key}");
        }
        assert_eq!(found[twice].len(), 151);
        // One after another, and nothing again.
        assert!(reads.windows(2).all(|r| r[0].end <= r[1].start), "{reads:?}");
        reads.retain(|r| r.is_empty());
        assert!(reads.is_empty());

        // With their numbers.
        let mut many = 0;
        ix.numbered(&keys, |i, n, e| {
            many += 1;
            assert!(e.own() == ix.get(n).unwrap().unwrap() && ix.exact(keys[i]).unwrap().contains(&e.own()), "{} {n}", keys[i]);
        }).unwrap();
        assert!(many > 150 + 2000 / 7);

        assert_eq!(["w0005", "w00055", "w2", "w19999", "v", "x", "w0", "wort"].map(|k| ix.common(k).unwrap()), [5, 5, 1, 5, 0, 0, 2, 1]);
    }

    #[test]
    fn many_entries_by_their_numbers() {
        let mut b = IndexBuilder::default();
        (0..1000u64).for_each(|i| b.add(&format!("word{i:04}"), (i, i * 7)));
        let ix = Index::open(Arc::new(b.build())).unwrap();
        for step in [1, 3, 63, 64, 65, 500, 2000] {
            let numbers: Vec<u32> = (step as u32 / 2..1200).step_by(step).collect();
            let mut got = Vec::new();
            ix.these(&numbers, |i, e| got.push((i, e.own()))).unwrap();
            let all: Vec<_> = numbers.iter().enumerate().filter_map(|(i, n)| Some((i, ix.get(*n).unwrap()?))).collect();
            assert!(got == all && got.len() == numbers.iter().filter(|n| **n < 1000).count(), "{step}");
        }
        // Nobody asks like that, but it comes to an end.
        ix.these(&[5, 5, 3, 70, 2], |_, _| {}).unwrap();
    }

    #[test]
    fn finds_a_piece_in_the_middle() {
        let mut b = IndexBuilder::default();
        for i in 0..5000u64 {
            // The length of a key that has 97 letters looks like an "a", and what is written may have more than its key.
            let (key, word) = match i % 7 {
                0 => (format!("{}{i}", "na".repeat(48)), format!("Na{i}")),
                1 => (format!("word{i}"), format!("banana{i}")),
                _ => (format!("{:x} anna{}", i * 7919 % 5000, i % 100), String::new()),
            };
            b.add_as(&key, if word.is_empty() { &key } else { &word }, (i, 0));
        }
        let ix = Index::open(Arc::new(b.build())).unwrap();
        for piece in ["ana", "anna7", "aana", "a", "word", "nothing", "f3 ", ""] {
            for from in [0, 1, 64, 1000, 4999, 5000] {
                let mut all = Vec::new();
                ix.walk(from, |n, e| {
                    if e.fold.contains(piece) {
                        all.push((n, e.own()));
                    }
                    true
                })
                .unwrap();
                for most in [1, 3, usize::MAX] {
                    let mut got = Vec::new();
                    ix.having(piece, from, |n, e| {
                        got.push((n, e.own()));
                        got.len() < most
                    })
                    .unwrap();
                    assert_eq!(got[..], all[..all.len().min(most)], "{piece} from {from}");
                }
            }
        }
    }

    #[test]
    fn empty() {
        let ix = Index::open(Arc::new(IndexBuilder::default().build())).unwrap();
        assert!(ix.exact("a").unwrap().is_empty());
        assert_eq!((ix.common("a").unwrap(), ix.position("a").unwrap()), (0, 0));
        ix.among(&["a", "b"], |_, _| panic!("nothing is there")).unwrap();
    }

    #[test]
    fn a_damaged_index_is_no_disaster() {
        let mut b = IndexBuilder::default();
        (0..500u64).for_each(|i| b.add(&format!("word{i}"), (i, 1)));
        let whole = b.build();
        for at in (0..whole.len()).step_by(37) {
            for with in [0, 0x7f, 0xff] {
                let mut data = whole.clone();
                data[at] = with;
                let Ok(ix) = Index::open(Arc::new(data)) else { continue };
                // Whatever they say, they come back.
                let _ = (ix.exact("word77"), ix.prefix("word4", |_| true), ix.walk(0, |_, _| true), ix.position("word9"), ix.common("wordy"), ix.having("7", 0, |_, _| true), ix.these(&[1, 70, 99, 999], |_, _| {}));
                let _ = ix.among(&["word1", "word2", "word3", "x"], |_, _| {});
            }
            assert!(Index::open(Arc::new(whole[..at].to_vec())).and_then(|ix| ix.warm()).is_err());
        }
    }
}
