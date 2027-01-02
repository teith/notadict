//! Which articles say a word: pairs of the hash of a text and the number of a headword.
//!
//! A dictionary has one to several parts, each complete in itself, so that building
//! never needs much memory. Nothing of them is kept in memory either: a question costs
//! two or three small reads in each part.
//!
//! ```text
//! magic | u32 pairs | u32 bits | u32 number of the first pair for each value of the first bits | u64 pair*
//! ```

use super::says;
use crate::{bad, io::read_vec, Result, Source};

/// To be raised when the same dictionary has to get other files.
pub const VERSION: &str = "DICTTI12";
const HEAD: u64 = 16;
/// Pairs in a part.
const PART: usize = 2_000_000;

/// A hash has 38 bits: these eight are told by the place in the file, the rest is in the pair.
const TOP: u32 = 8;
const REST: u32 = 30;
const NUMBER: u32 = 24;
const NOTE: u32 = 10;

/// What the texts are.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Space {
    /// A translation or a short definition. One that a single article has says nothing.
    Said,
    /// The other word of a relation that an article states. The note is its kind.
    Named,
    /// A subject that an article gives for its word.
    Topic,
    /// Headwords of one article, by its place.
    Card,
}

pub fn key(space: Space, text: &str) -> u64 {
    key_of(std::iter::once(space as u8).chain(text.bytes()))
}
/// The first byte is the space.
pub fn key_of(bytes: impl Iterator<Item = u8>) -> u64 {
    let h = bytes.fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    let h = (h ^ (h >> 32)).wrapping_mul(0xd6e8_feb8_6659_fd93);
    h ^ (h >> 29)
}

/// As much of a key as [`Part::all`] tells.
pub fn short(key: u64) -> u64 {
    key >> (64 - TOP - REST)
}
/// The place among the shards, and what a pair begins with.
fn cut(key: u64) -> (usize, u64) {
    ((key >> (64 - TOP)) as usize, (key << TOP) >> (64 - REST) << (NUMBER + NOTE))
}

pub struct Builder {
    /// Pairs that need company, and pairs that do not.
    loose: Vec<Vec<u64>>,
    firm: Vec<Vec<u64>>,
    /// Those of the first kind whose text is a single word, once more.
    words: Vec<Vec<u64>>,
    len: usize,
    pub says: says::Builder,
}
impl Default for Builder {
    fn default() -> Self {
        let new = || vec![vec![]; 1 << TOP];
        Builder { loose: new(), firm: new(), words: new(), len: 0, says: Default::default() }
    }
}
/// For experiments: whoever listens gets every text that is written down, with its entry, before any is left out.
pub static TOLD: std::sync::Mutex<Option<Box<dyn std::io::Write + Send>>> = std::sync::Mutex::new(None);
pub static LISTEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn listened() -> bool {
    LISTEN.load(std::sync::atomic::Ordering::Relaxed)
}
/// For experiments: which files are made. 0: these as always; 1: these with texts that a single article has;
/// 2: one of [`says`](super::says) instead.
pub static MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub fn mode() -> u8 {
    MODE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Pairs on their way to a [`Builder`]. Several threads have them for one.
#[derive(Default)]
pub struct Notes(Vec<(Space, bool, u8, u64)>, Vec<u8>, says::Builder);
impl Notes {
    pub fn add(&mut self, space: Space, text: &str, entry: u32, note: u16) {
        if space != Space::Card && listened() {
            use std::io::Write;
            let _ = writeln!(self.1, "{}\t{entry}\t{note}\t{}", space as u8, text.replace(['\t', '\n', '\r'], " "));
        }
        if mode() == 2 {
            return self.2.add(space, text, entry, note);
        }
        let (shard, rest) = cut(key(space, text));
        let pair = rest | (entry as u64 & ((1 << NUMBER) - 1)) << NOTE | (note as u64 & ((1 << NOTE) - 1));
        self.0.push((space, !text.contains(' '), shard as u8, pair));
    }
}
impl Builder {
    pub fn take(&mut self, notes: Notes) {
        self.len += notes.0.len();
        if listened() {
            if let Some(out) = TOLD.lock().unwrap().as_mut() {
                let _ = out.write_all(&notes.1);
            }
        }
        self.says.take(notes.2);
        for (space, word, shard, pair) in notes.0 {
            let to = if space == Space::Said { &mut self.loose } else { &mut self.firm };
            to[shard as usize].push(pair);
            if word && space == Space::Said {
                self.words[shard as usize].push(pair);
            }
        }
    }
    pub fn full(&self) -> bool {
        self.len >= PART || self.says.full()
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0 && self.says.is_empty()
    }

    /// All of it as it is, to go on with it another time.
    pub fn save(&self, out: &mut Vec<u8>) {
        for pairs in self.loose.iter().chain(&self.firm).chain(&self.words) {
            out.extend((pairs.len() as u32).to_le_bytes());
            pairs.iter().for_each(|p| out.extend(p.to_le_bytes()));
        }
    }
    pub fn load(mut file: &[u8]) -> Option<Builder> {
        let mut b = Builder::default();
        for pairs in b.loose.iter_mut().chain(&mut b.firm).chain(&mut b.words) {
            let (count, rest) = file.split_first_chunk()?;
            let (these, rest) = rest.split_at_checked(u32::from_le_bytes(*count) as usize * 8)?;
            pairs.extend(these.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())));
            file = rest;
        }
        b.len = b.loose.iter().chain(&b.firm).map(Vec::len).sum();
        file.is_empty().then_some(b)
    }

    /// `whole`: there are no other parts where a text may be met once more.
    pub fn build(self, whole: bool) -> Vec<u8> {
        let mut all: Vec<Vec<u64>> = Vec::new();
        for (mut loose, firm) in self.loose.into_iter().zip(self.firm) {
            loose.sort_unstable();
            loose.dedup_by_key(|p| *p >> NOTE);
            if whole {
                loose = alone(&loose, false);
            }
            loose.extend(firm);
            loose.sort_unstable();
            loose.dedup();
            all.push(loose);
        }
        written(all)
    }
    /// What `whole` leaves out of the file, as far as it is a word: another file of the same kind. Which articles go together these do not
    /// tell, but they tell which word translates which: "absorber" has "Absorber" to itself.
    pub fn lone(&self) -> Vec<u8> {
        written(self.words.iter().map(|words| {
            let mut words = words.clone();
            words.sort_unstable();
            words.dedup_by_key(|p| *p >> NOTE);
            alone(&words, true)
        }).collect())
    }
}
/// Those of sorted pairs that share their text with no other one, or that do.
fn alone(pairs: &[u64], alone: bool) -> Vec<u64> {
    pairs.chunk_by(|a, b| a >> (NUMBER + NOTE) == b >> (NUMBER + NOTE)).filter(|same| (same.len() == 1) == alone).flatten().copied().collect()
}
/// A file of pairs, by what their hashes begin with.
fn written(all: Vec<Vec<u64>>) -> Vec<u8> {
    let count: usize = all.iter().map(Vec::len).sum();
    // About thirty pairs for each value.
    let bits = (count / 32).max(1).ilog2().clamp(TOP, 20);
    let mut starts = vec![0u32; (1 << bits) + 1];
    for (shard, pairs) in all.iter().enumerate() {
        for p in pairs {
            starts[bucket(shard, *p, bits) + 1] += 1;
        }
    }
    for i in 1..starts.len() {
        starts[i] += starts[i - 1];
    }
    let mut out = Vec::with_capacity(HEAD as usize + starts.len() * 4 + count * 8);
    out.extend(VERSION.as_bytes());
    out.extend((count as u32).to_le_bytes());
    out.extend(bits.to_le_bytes());
    starts.iter().for_each(|x| out.extend(x.to_le_bytes()));
    all.iter().flatten().for_each(|x| out.extend(x.to_le_bytes()));
    out
}
fn bucket(shard: usize, pair: u64, bits: u32) -> usize {
    let more = bits - TOP;
    shard << more | if more == 0 { 0 } else { (pair >> (64 - more)) as usize }
}

pub struct Part {
    src: Source,
    pairs: u64,
    bits: u32,
}
impl Part {
    pub fn open(src: Source) -> Result<Part> {
        let head = read_vec(&*src, 0, HEAD)?;
        let num = |at: usize| u32::from_le_bytes(head[at..at + 4].try_into().unwrap());
        let (pairs, bits) = (num(8) as u64, num(12));
        if &head[..8] != VERSION.as_bytes() || !(TOP..=20).contains(&bits) || src.len() != HEAD + ((1u64 << bits) + 1) * 4 + pairs * 8 {
            return bad("the file of ties is damaged");
        }
        Ok(Part { src, pairs, bits })
    }
    fn read(&self, from: u64, n: u64) -> Result<Vec<u64>> {
        let at = HEAD + ((1u64 << self.bits) + 1) * 4;
        Ok(read_vec(&*self.src, at + from * 8, n * 8)?.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect())
    }

    /// All pairs in their order: as much of the key as [`short`] leaves, the headword, and the note.
    pub fn all(&self, mut f: impl FnMut(u64, u32, u16)) -> Result<()> {
        const MANY: u64 = 1 << 17;
        let starts = read_vec(&*self.src, HEAD, ((1u64 << self.bits) + 1) * 4)?;
        let start = |shard: u64| {
            let at = (shard << (self.bits - TOP)) as usize * 4;
            u32::from_le_bytes(starts[at..at + 4].try_into().unwrap()) as u64
        };
        let (mut shard, mut at) = (0u64, 0u64);
        while at < self.pairs {
            for p in self.read(at, (self.pairs - at).min(MANY))? {
                while shard + 1 < 1 << TOP && at >= start(shard + 1) {
                    shard += 1;
                }
                f(shard << REST | p >> (NUMBER + NOTE), (p >> NOTE) as u32 & ((1 << NUMBER) - 1), (p & ((1 << NOTE) - 1)) as u16);
                at += 1;
            }
        }
        Ok(())
    }

    /// Headwords whose articles have the text, with their notes; `most` at the most and
    /// one more, to tell that there are others.
    pub fn find(&self, key: u64, most: usize) -> Result<Vec<(u32, u16)>> {
        let (shard, want) = cut(key);
        let b = bucket(shard, want, self.bits) as u64;
        let ends = read_vec(&*self.src, HEAD + b * 4, 8)?;
        let mut lo = u32::from_le_bytes(ends[..4].try_into().unwrap()) as u64;
        let mut hi = u32::from_le_bytes(ends[4..].try_into().unwrap()) as u64;
        if lo > hi || hi > self.pairs {
            return bad("the file of ties is damaged");
        }
        let end = hi;
        // Something said everywhere may fill the whole piece.
        while hi - lo > 128 {
            let mid = (lo + hi) / 2;
            if self.read(mid, 1)?[0] < want {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let mut out = Vec::new();
        while lo < end {
            let part = self.read(lo, (end - lo).min(128))?;
            lo += part.len() as u64;
            for p in part {
                let rest = p >> (NUMBER + NOTE) << (NUMBER + NOTE);
                if rest > want || out.len() > most {
                    return Ok(out);
                }
                if rest == want {
                    out.push(((p >> NOTE) as u32 & ((1 << NUMBER) - 1), (p & ((1 << NOTE) - 1)) as u16));
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashSet, sync::Arc};

    /// "Each" as a translation was once taken for "Dach" as a synonym.
    #[test]
    fn a_text_is_not_the_same_everywhere() {
        let words = ["each", "dach", "bach", "saving", "raving", "", "a"];
        let keys: HashSet<u64> = [Space::Said, Space::Named, Space::Topic].iter().flat_map(|s| words.map(|w| key(*s, w))).collect();
        assert_eq!(keys.len(), 3 * words.len());
    }

    /// Which word a single article says is kept beside the ties, but no phrases, and nothing that others say too.
    #[test]
    fn words_of_a_single_article() {
        let mut notes = Notes::default();
        for (entry, texts) in [["абсорбер", "поглощающее вещество", "поглотитель"], ["поглотитель", "губка", "губка"]].iter().enumerate() {
            texts.iter().for_each(|t| notes.add(Space::Said, t, entry as u32, 5));
        }
        notes.add(Space::Named, "absorb", 0, 1);
        let mut b = Builder::default();
        b.take(notes);
        let mut kept = Vec::new();
        b.save(&mut kept);
        let b = Builder::load(&kept).unwrap();
        let [lone, ties] = [b.lone(), b.build(true)].map(|file| Part::open(Arc::new(file)).unwrap());
        let find = |part: &Part, text: &str| part.find(key(Space::Said, text), 9).unwrap();
        assert_eq!((find(&lone, "абсорбер"), find(&lone, "губка")), (vec![(0, 5)], vec![(1, 5)]));
        assert!(find(&lone, "поглотитель").is_empty() && find(&lone, "поглощающее вещество").is_empty() && lone.pairs == 2);
        assert_eq!((find(&ties, "поглотитель").len(), find(&ties, "абсорбер").len()), (2, 0));
    }

    #[test]
    fn finds_what_was_added() {
        for (count, whole) in [(0, true), (10, true), (3000, false), (100_000, true)] {
            // In whatever order they come.
            let mut notes = [Notes::default(), Notes::default()];
            for i in 0..count {
                let n = &mut notes[(i / 10 % 2) as usize];
                n.add(Space::Said, &format!("text {}", i / 3), i, i as u16 % 1024);
                n.add(Space::Said, "everywhere", i, 0);
                n.add(Space::Said, &format!("once {i}"), i, 1);
                n.add(Space::Named, &format!("text {i}"), i, 2);
            }
            let mut b = Builder::default();
            notes.into_iter().rev().for_each(|n| b.take(n));
            let part = Part::open(Arc::new(b.build(whole))).unwrap();
            let find = |space, text: &str| part.find(key(space, text), 50).unwrap();
            assert!(find(Space::Said, "nothing").is_empty() && find(Space::Topic, "text 1").is_empty());
            for i in (0..count).step_by(count as usize / 10 + 1) {
                let n = i / 3 * 3;
                let want: Vec<_> = (n..(n + 3).min(count)).map(|n| (n, n as u16 % 1024)).collect();
                // The last one may be alone.
                let want = if whole && want.len() < 2 { vec![] } else { want };
                assert_eq!(find(Space::Said, &format!("text {}", i / 3)), want);
                assert_eq!(find(Space::Named, &format!("text {i}")), [(i, 2)]);
                assert_eq!(find(Space::Said, &format!("once {i}")).len(), !whole as usize);
            }
            assert_eq!(find(Space::Said, "everywhere").len(), (count as usize).min(51));
        }
    }
}
