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

use crate::{bad, fold, io::read_vec, Result, Source};
use std::sync::{Arc, Mutex, OnceLock};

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
        out[..8].copy_from_slice(MAGIC);
        out[8..12].copy_from_slice(&(self.rows.len() as u32).to_le_bytes());
        out[12..16].copy_from_slice(&(self.rows.len().div_ceil(BLOCK) as u32).to_le_bytes());
        out[16..24].copy_from_slice(&at.to_le_bytes());
        out.extend(table);
        out
    }
}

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
    put_var(out, s.len() as u64);
    out.extend(s.as_bytes());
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
    fn entry(&mut self) -> Result<Raw<'a>> {
        Ok(Raw { key: self.str()?, word: self.str()?, loc: (self.var()?, self.var()?) })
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
        std::str::from_utf8(self.bytes()?).or_else(|_| bad("index is not UTF-8"))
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
    fn empty() {
        let ix = Index::open(Arc::new(IndexBuilder::default().build())).unwrap();
        assert!(ix.exact("a").unwrap().is_empty());
    }
}
