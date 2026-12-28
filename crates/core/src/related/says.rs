//! For experiments: what the articles of a dictionary say, in the order of the texts themselves, each with the headwords
//! whose articles have it. See docs/SHARED.md.
//!
//! [`ties`](super::ties) keeps hashes, and only of texts that two articles have. Here nothing is left out and the texts
//! are there as they are: whatever is wanted of them later can be made from this file, and no article has to be read
//! again. It is made in parts that are in order, so that little memory is needed, and these are joined at the end.
//!
//! ```text
//! magic | block* | table | u32 bytes of the table | u32 blocks | u32 texts | u32 pairs
//! a block, packed, for each text: how many bytes are as in the one before, how many others, these; how many headwords,
//! each of them less the one before, and their notes
//! the table, for each block: its bytes packed and not, those of its first text, this text
//! ```

use super::{shared::{put_var, var}, ties::Space};
use crate::{bad, io::read_vec, Result, Source};
use std::{cmp::Ordering, ops::Range};

const MAGIC: &[u8; 8] = b"DICTSAY1";
const TAIL: u64 = 16;
/// Bytes of a block before it is packed.
const BLOCK: usize = 16 << 10;
/// Pairs in a part.
const PART: usize = 500_000;

struct Item {
    /// The first letters as a number: they tell most texts apart.
    head: u64,
    at: u32,
    len: u32,
    entry: u32,
    note: u16,
}
fn head(text: &[u8]) -> u64 {
    let mut first = [0; 8];
    let n = text.len().min(8);
    first[..n].copy_from_slice(&text[..n]);
    u64::from_be_bytes(first)
}
fn text<'a>(bytes: &'a [u8], i: &Item) -> &'a [u8] {
    &bytes[i.at as usize..][..i.len as usize]
}

/// Texts on their way to a part of the file.
#[derive(Default)]
pub struct Builder {
    bytes: Vec<u8>,
    items: Vec<Item>,
}
impl Builder {
    pub fn add(&mut self, space: Space, text: &str, entry: u32, note: u16) {
        let at = self.bytes.len();
        self.bytes.push(space as u8);
        self.bytes.extend(text.as_bytes());
        self.items.push(Item { head: head(&self.bytes[at..]), at: at as u32, len: (self.bytes.len() - at) as u32, entry, note });
    }
    pub fn take(&mut self, other: Builder) {
        let from = self.bytes.len() as u32;
        self.bytes.extend(other.bytes);
        self.items.extend(other.items.into_iter().map(|i| Item { at: i.at + from, ..i }));
    }
    pub fn full(&self) -> bool {
        self.items.len() >= PART
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn build(self) -> Vec<u8> {
        let Builder { bytes, mut items } = self;
        items.sort_unstable_by(|a, b| a.head.cmp(&b.head).then_with(|| text(&bytes, a).cmp(text(&bytes, b))).then(a.entry.cmp(&b.entry)).then(a.note.cmp(&b.note)));
        let (mut out, mut of) = (Writer::new(), Vec::new());
        for same in items.chunk_by(|a, b| a.head == b.head && text(&bytes, a) == text(&bytes, b)) {
            of.clear();
            of.extend(same.iter().map(|i| (i.entry, i.note)));
            out.put(text(&bytes, &same[0]), &mut of);
        }
        out.end()
    }
}

struct Writer {
    out: Vec<u8>,
    table: Vec<u8>,
    block: Vec<u8>,
    first: Vec<u8>,
    before: Vec<u8>,
    blocks: u32,
    texts: u32,
    pairs: u32,
}
impl Writer {
    fn new() -> Writer {
        Writer { out: MAGIC.to_vec(), table: vec![], block: vec![], first: vec![], before: vec![], blocks: 0, texts: 0, pairs: 0 }
    }
    /// `of`: the headwords with their notes, in order.
    fn put(&mut self, text: &[u8], of: &mut Vec<(u32, u16)>) {
        // An article that says it twice says it once.
        if text.first() == Some(&(Space::Said as u8)) {
            of.dedup_by_key(|x| x.0);
        } else {
            of.dedup();
        }
        if self.block.is_empty() {
            self.first = text.to_vec();
            self.before.clear();
        }
        let same = self.before.iter().zip(text).take_while(|(a, b)| a == b).count();
        put_var(&mut self.block, same as u32);
        put_var(&mut self.block, (text.len() - same) as u32);
        self.block.extend(&text[same..]);
        put_var(&mut self.block, of.len() as u32);
        let mut last = 0;
        for (entry, _) in of.iter() {
            put_var(&mut self.block, entry - last);
            last = *entry;
        }
        of.iter().for_each(|(_, note)| put_var(&mut self.block, *note as u32));
        self.before.clear();
        self.before.extend(text);
        self.texts += 1;
        self.pairs += of.len() as u32;
        if self.block.len() >= BLOCK {
            self.end_block();
        }
    }
    fn end_block(&mut self) {
        let packed = miniz_oxide::deflate::compress_to_vec(&self.block, 6);
        for n in [packed.len(), self.block.len(), self.first.len()] {
            put_var(&mut self.table, n as u32);
        }
        self.table.extend(&self.first);
        self.out.extend(packed);
        self.block.clear();
        self.blocks += 1;
    }
    fn end(mut self) -> Vec<u8> {
        if !self.block.is_empty() {
            self.end_block();
        }
        self.out.extend(&self.table);
        for n in [self.table.len() as u32, self.blocks, self.texts, self.pairs] {
            self.out.extend(n.to_le_bytes());
        }
        self.out
    }
}

struct Block {
    at: u64,
    packed: u32,
    full: u32,
    /// Its first text, in the table.
    first: Range<usize>,
}
pub struct Says {
    src: Source,
    table: Vec<u8>,
    blocks: Vec<Block>,
    pub texts: u32,
    pub pairs: u32,
}
impl Says {
    pub fn open(src: Source) -> Result<Says> {
        const DAMAGED: &str = "the file of texts is damaged";
        let len = src.len();
        if len < 8 + TAIL || read_vec(&*src, 0, 8)? != MAGIC {
            return bad(DAMAGED);
        }
        let tail = read_vec(&*src, len - TAIL, TAIL)?;
        let num = |i: usize| u32::from_le_bytes(tail[i * 4..][..4].try_into().unwrap());
        let size = num(0) as u64;
        let Some(from) = (len - TAIL).checked_sub(size).filter(|f| *f >= 8) else { return bad(DAMAGED) };
        let table = read_vec(&*src, from, size)?;
        let (mut rest, mut at, mut blocks) = (&table[..], 8u64, Vec::new());
        while !rest.is_empty() {
            let mut next = || Some((var(&mut rest)?, var(&mut rest)?, var(&mut rest)? as usize));
            let Some((packed, full, long)) = next() else { return bad(DAMAGED) };
            let start = table.len() - rest.len();
            let Some(after) = rest.get(long..) else { return bad(DAMAGED) };
            rest = after;
            blocks.push(Block { at, packed, full, first: start..start + long });
            at += packed as u64;
        }
        if at != from || blocks.len() != num(1) as usize {
            return bad(DAMAGED);
        }
        Ok(Says { src, table, blocks, texts: num(2), pairs: num(3) })
    }

    /// Goes through all texts in order.
    pub fn walk(&self) -> Walk<'_> {
        self.walk_from(0)
    }
    fn walk_from(&self, next: usize) -> Walk<'_> {
        Walk { says: self, next, block: vec![], at: 0, text: vec![], of: vec![] }
    }
    /// Headwords whose articles have the text, with their notes.
    pub fn find(&self, space: Space, text: &str) -> Result<Vec<(u32, u16)>> {
        let want: Vec<u8> = std::iter::once(space as u8).chain(text.bytes()).collect();
        let Some(block) = self.blocks.partition_point(|b| self.table[b.first.clone()] <= want[..]).checked_sub(1) else { return Ok(vec![]) };
        let mut w = self.walk_from(block);
        while w.step()? {
            match w.text.cmp(&want) {
                Ordering::Less => {}
                Ordering::Equal => return Ok(w.of),
                Ordering::Greater => break,
            }
        }
        Ok(vec![])
    }
}

pub struct Walk<'a> {
    says: &'a Says,
    /// The block after the one at hand.
    next: usize,
    block: Vec<u8>,
    at: usize,
    /// The first byte is the [`Space`].
    pub text: Vec<u8>,
    pub of: Vec<(u32, u16)>,
}
impl Walk<'_> {
    /// Goes to the next text. Answers whether there is one.
    pub fn step(&mut self) -> Result<bool> {
        if self.at == self.block.len() {
            let Some(b) = self.says.blocks.get(self.next) else { return Ok(false) };
            let packed = read_vec(&*self.says.src, b.at, b.packed as u64)?;
            let Ok(block) = miniz_oxide::inflate::decompress_to_vec_with_limit(&packed, b.full as usize) else { return bad("a block of texts is damaged") };
            (self.block, self.at) = (block, 0);
            self.next += 1;
            self.text.clear();
        }
        let mut rest = &self.block[self.at..];
        if read(&mut rest, &mut self.text, &mut self.of).is_none() {
            return bad("a block of texts is damaged");
        }
        self.at = self.block.len() - rest.len();
        Ok(true)
    }
}
fn read(rest: &mut &[u8], text: &mut Vec<u8>, of: &mut Vec<(u32, u16)>) -> Option<()> {
    let (same, more) = (var(rest)? as usize, var(rest)? as usize);
    if same > text.len() {
        return None;
    }
    let (new, after) = rest.split_at_checked(more)?;
    text.truncate(same);
    text.extend(new);
    *rest = after;
    let count = var(rest)?;
    of.clear();
    let mut entry = 0u32;
    for _ in 0..count {
        entry = entry.checked_add(var(rest)?)?;
        of.push((entry, 0));
    }
    for x in of {
        x.1 = var(rest)? as u16;
    }
    Some(())
}

/// Parts as one file.
pub fn join(parts: &[Says]) -> Result<Vec<u8>> {
    let mut left = Vec::new();
    for mut w in parts.iter().map(Says::walk) {
        if w.step()? {
            left.push(w);
        }
    }
    let (mut out, mut of) = (Writer::new(), Vec::new());
    while let Some(least) = left.iter().map(|w| &w.text).min().cloned() {
        of.clear();
        let mut i = 0;
        while i < left.len() {
            if left[i].text == least {
                of.extend(&left[i].of);
                if !left[i].step()? {
                    left.swap_remove(i);
                    continue;
                }
            }
            i += 1;
        }
        of.sort_unstable();
        out.put(&least, &mut of);
    }
    Ok(out.end())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn builder(entries: Range<u32>) -> Builder {
        let mut b = Builder::default();
        for i in entries {
            b.add(Space::Said, &format!("once {i}"), i, (i % 1000) as u16);
            b.add(Space::Said, "often", i, 1);
            b.add(Space::Said, "often", i, 2);
            b.add(Space::Named, &format!("word {}", i / 3), i, 7);
        }
        b
    }
    fn open(file: Vec<u8>) -> Says {
        Says::open(Arc::new(file)).unwrap()
    }
    fn all(s: &Says) -> Vec<(Vec<u8>, Vec<(u32, u16)>)> {
        let (mut w, mut out) = (s.walk(), vec![]);
        while w.step().unwrap() {
            out.push((w.text.clone(), w.of.clone()));
        }
        out
    }

    #[test]
    fn nothing_is_lost() {
        let s = open(builder(0..3000).build());
        assert!(s.blocks.len() > 1);
        assert_eq!((s.texts, s.pairs), (3000 + 1 + 1000, 3000 * 3));
        assert_eq!(s.find(Space::Said, "once 2999").unwrap(), [(2999, 999)]);
        assert_eq!(s.find(Space::Named, "word 7").unwrap(), [(21, 7), (22, 7), (23, 7)]);
        assert_eq!(s.find(Space::Said, "often").unwrap(), (0..3000).map(|i| (i, 1)).collect::<Vec<_>>());
        assert!(s.find(Space::Said, "word 7").unwrap().is_empty() && s.find(Space::Card, "x").unwrap().is_empty());
        assert!(all(&s).windows(2).all(|w| w[0].0 < w[1].0));
    }

    #[test]
    fn parts_are_the_same_as_the_whole() {
        let parts: Vec<Says> = [2000..3000, 0..500, 500..2000].map(|r| open(builder(r).build())).into();
        assert!(join(&parts).unwrap() == builder(0..3000).build());
        assert!(all(&open(join(&[]).unwrap())).is_empty());
    }

    #[test]
    fn a_damaged_file_is_told() {
        let file = builder(0..3000).build();
        assert!(Says::open(Arc::new(file[..file.len() - 1].to_vec())).is_err());
        for i in (8..file.len()).step_by(97) {
            let mut bad = file.clone();
            bad[i] ^= 0x55;
            if let Ok(s) = Says::open(Arc::new(bad)) {
                let mut w = s.walk();
                while let Ok(true) = w.step() {}
            }
        }
    }
}
