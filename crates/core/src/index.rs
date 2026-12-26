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

use crate::{bad, fold, Result, Source};
use std::{
    mem::replace,
    ops::Range,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

const MAGIC: &[u8; 8] = b"DICTIX02";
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

#[derive(Default)]
pub struct IndexBuilder {
    text: String,
    rows: Vec<Row>,
}
struct Row {
    start: usize,
    fold: u32,
    word: u32,
    loc: (u64, u64),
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
        let start = self.text.len();
        let shown = if word == folded { "" } else { word };
        self.text.push_str(folded);
        self.text.push_str(shown);
        self.rows.push(Row { start, fold: folded.len() as u32, word: shown.len() as u32, loc });
    }

    /// How much memory the entries take.
    pub fn taken(&self) -> usize {
        self.text.capacity() + self.rows.capacity() * size_of::<Row>()
    }

    pub fn build(mut self) -> Vec<u8> {
        let text = &self.text;
        let key = |r: &Row| &text[r.start..r.start + r.fold as usize];
        let word = |r: &Row| &text[r.start + r.fold as usize..][..r.word as usize];
        // Stable, so equal words keep the order of the dictionary.
        self.rows.sort_by(|a, b| key(a).cmp(key(b)).then_with(|| word(a).cmp(word(b))));
        self.rows.dedup_by(|a, b| a.loc == b.loc && key(a) == key(b) && word(a) == word(b));

        let mut out = vec![0; HEAD];
        let mut table = Vec::new();
        for block in self.rows.chunks(BLOCK) {
            put_var(&mut table, out.len() as u64);
            put_str(&mut table, key(&block[0]));
            for r in block {
                put_str(&mut out, key(r));
                put_str(&mut out, word(r));
                put_var(&mut out, r.loc.0);
                put_var(&mut out, r.loc.1);
            }
        }
        let at = out.len() as u64;
        out[..HEAD].copy_from_slice(&head(self.rows.len() as u32, self.rows.len().div_ceil(BLOCK) as u32, at));
        out.extend(table);
        out
    }
}

fn head(count: u32, blocks: u32, table: u64) -> [u8; HEAD] {
    let mut out = [0; HEAD];
    out[..8].copy_from_slice(MAGIC);
    out[8..12].copy_from_slice(&count.to_le_bytes());
    out[12..16].copy_from_slice(&blocks.to_le_bytes());
    out[16..].copy_from_slice(&table.to_le_bytes());
    out
}

pub struct Index {
    src: Source,
    pub count: u32,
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
        if head.len() < HEAD || &head[..8] != MAGIC {
            return bad("index has another version");
        }
        let count = u32::from_le_bytes(head[8..12].try_into().unwrap());
        let n = u32::from_le_bytes(head[12..16].try_into().unwrap());
        let end = u64::from_le_bytes(head[16..HEAD].try_into().unwrap());
        if end > len {
            return bad("index is cut");
        }
        Ok(Index { src, count, n, end, len, table: OnceLock::new(), last: Default::default() })
    }

    /// All that is read before the first lookup, for `recall`.
    pub fn outline(&self) -> Result<Vec<u8>> {
        let table = self.table()?;
        Ok([&head(self.count, self.n, self.end), &table.data[table.place.clone()]].concat())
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
        Ok(data)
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

    /// All entries whose key equals `key`.
    pub fn exact(&self, key: &str) -> Result<Vec<Entry>> {
        let mut out = Vec::new();
        self.among(&[key], |_, e| out.push(e.own()))?;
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
            while !p.0.is_empty() {
                let e = p.entry()?;
                while keys.get(at).is_some_and(|key| key.as_bytes() < e.key) {
                    at += 1;
                }
                match keys.get(at) {
                    Some(key) if key.as_bytes() == e.key => f(at, e.see()?),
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
    put_var(out, s.len() as u64);
    out.extend(s.as_bytes());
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
    fn entry(&mut self) -> Result<Raw<'a>> {
        Ok(Raw { key: self.bytes()?, word: self.bytes()?, loc: (self.var()?, self.var()?) })
    }
    pub fn var(&mut self) -> Result<u64> {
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
