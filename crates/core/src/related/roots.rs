//! What is known of the headwords of a dictionary besides their list: how its words
//! are formed, its words by their ends and which of them share an article. One file,
//! made once from the headwords alone.
//!
//! ```text
//! magic | u32 entries | u32 words | u8 habits
//! | u32 usual | u32 rules | u32 filter | u32 firsts | u32 blocks | u32 cards     lengths of what follows
//! usual words | rules | filter | (u32 first, u32 block)* | first word of each block* | blocks | cards
//! ```
//! Words in blocks are written from their ends, each without the letters it shares
//! with the word before it.

use super::{
    family::{Rules, Words},
    Known, Manner,
};
use crate::{bad, io::read_vec, Result, Source};

const MAGIC: &[u8; 8] = b"DICTKN01";
const HEAD: usize = 8 + 9 + 24;
const BLOCK: usize = 32;

/// Tells at once that something is not a headword. One time in a hundred it takes another
/// text for one, so a "yes" has to be looked up.
pub struct Filter(Vec<u64>);
const BITS: usize = 10;
const TRIES: u64 = 5;
impl Filter {
    pub fn new(count: usize) -> Self {
        Filter(vec![0; (count * BITS).div_ceil(64).max(1)])
    }
    fn places(&self, bytes: impl Iterator<Item = u8>) -> impl Iterator<Item = (usize, u64)> {
        let h = bytes.fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
        let h = (h ^ (h >> 32)).wrapping_mul(0xd6e8_feb8_6659_fd93);
        let bits = self.0.len() as u64 * 64;
        (0..TRIES).map(move |t| (h >> 32).wrapping_add((h | 1).wrapping_mul(t)) % bits).map(|n| (n as usize / 64, 1 << (n % 64)))
    }
    pub fn add(&mut self, fold: &str) {
        self.places(fold.bytes()).for_each(|(at, bit)| self.0[at] |= bit);
    }
    /// Whether there may be such a folded headword.
    pub fn maybe(&self, fold: &str) -> bool {
        self.places(fold.bytes()).all(|(at, bit)| self.0[at] & bit != 0)
    }
}

/// The letters from the last to the first as text.
fn back(word: &[u16], out: &mut Vec<u8>) {
    out.clear();
    for c in word.iter().rev() {
        let c = char::from_u32(*c as u32).unwrap_or('\u{fffd}');
        out.extend(c.encode_utf8(&mut [0; 4]).as_bytes());
    }
}

/// What a look at some articles has shown.
#[derive(Default, Debug)]
pub struct Habits {
    /// Words are explained in their own language: then short explanations are words of the
    /// same dictionary.
    pub own: bool,
    /// Lines of plain text are cut at some width.
    pub wrapped: bool,
    /// Translations are in another writing than headwords.
    pub apart: bool,
    /// Articles are texts about things, not definitions.
    pub prose: bool,
    /// An article begins with its word. One that begins with another word is about that one.
    pub heads: bool,
    /// The list has small letters only, but articles write their words as they should be.
    pub small: bool,
    /// Folded words that stand in many articles. They say nothing about any of them.
    pub usual: Vec<String>,
}
impl Habits {
    fn bits(&self) -> u8 {
        [self.own, self.wrapped, self.apart, self.prose, self.heads, self.small].iter().rev().fold(0, |bits, b| bits << 1 | *b as u8)
    }
}

pub struct Roots {
    pub rules: Rules,
    /// All headwords, phrases too.
    pub filter: Filter,
    pub habits: Habits,
    /// How many entries the list of headwords had.
    pub entries: u32,
    words: u32,
    /// For each block: where its first word is among `firsts`, where the block is in the file.
    table: Vec<(u32, u32)>,
    firsts: Vec<u8>,
    src: Source,
    blocks: (u64, u64),
    cards: (u64, u64),
}

/// `order`: numbers of words from the ends, as the learner gives them. `cards`: headwords
/// that share their articles with others.
pub fn build(words: &Words, order: &[u32], rules: &Rules, filter: &Filter, habits: &Habits, entries: u32, mut cards: Vec<u64>) -> Vec<u8> {
    let (mut table, mut firsts, mut blocks) = (Vec::new(), Vec::<u8>::new(), Vec::<u8>::new());
    let (mut last, mut now) = (Vec::<u8>::new(), Vec::<u8>::new());
    for (i, n) in order.iter().enumerate() {
        back(words.get(*n as usize), &mut now);
        if i % BLOCK == 0 {
            table.push((firsts.len() as u32, blocks.len() as u32));
            firsts.extend(&now);
            last.clear();
        }
        let same = last.iter().zip(&now).take_while(|(a, b)| a == b).count().min(255);
        blocks.push(same as u8);
        blocks.push((now.len() - same) as u8);
        blocks.extend(&now[same..]);
        std::mem::swap(&mut last, &mut now);
    }
    cards.sort_unstable();
    let (rules, usual) = (rules.save(), habits.usual.join("\n"));
    let mut out = MAGIC.to_vec();
    out.extend(entries.to_le_bytes());
    out.extend((words.len() as u32).to_le_bytes());
    out.push(habits.bits());
    for n in [usual.len(), rules.len(), filter.0.len() * 8, firsts.len(), blocks.len(), cards.len() * 8] {
        out.extend((n as u32).to_le_bytes());
    }
    out.extend(usual.as_bytes());
    out.extend(rules);
    filter.0.iter().for_each(|x| out.extend(x.to_le_bytes()));
    table.iter().for_each(|(a, b)| {
        out.extend(a.to_le_bytes());
        out.extend(b.to_le_bytes());
    });
    out.extend(firsts);
    out.extend(blocks);
    cards.iter().for_each(|c| out.extend(c.to_le_bytes()));
    out
}

/// The hash of the place of an article above, the number of a headword below.
pub fn card(loc: (u64, u64), n: u32) -> u64 {
    place(loc) | n as u64 & 0xff_ffff
}
fn place(loc: (u64, u64)) -> u64 {
    let h = (loc.0 ^ 0x9e37_79b9_7f4a_7c15).wrapping_mul(0xd6e8_feb8_6659_fd93) ^ loc.1.rotate_left(32);
    let h = (h ^ (h >> 32)).wrapping_mul(0xd6e8_feb8_6659_fd93);
    (h ^ (h >> 29)) & !0xff_ffff
}

impl Roots {
    pub fn open(src: Source) -> Result<Roots> {
        let head = read_vec(&*src, 0, HEAD as u64)?;
        if &head[..8] != MAGIC {
            return bad("the file of roots has another version");
        }
        let num = |at: usize| u32::from_le_bytes(head[at..at + 4].try_into().unwrap());
        let (entries, words) = (num(8), num(12));
        let [usual, rules, filter, firsts, blocks, cards] = [17, 21, 25, 29, 33, 37].map(|at| num(at) as u64);
        let mut at = HEAD as u64;
        let mut next = |n: u64| {
            at += n;
            (at - n, n)
        };
        let read = |(at, n): (u64, u64)| read_vec(&*src, at, n);
        let usual = String::from_utf8_lossy(&read(next(usual))?).lines().map(String::from).collect();
        let Some(rules) = Rules::load(&read(next(rules))?) else { return bad("the file of roots is cut") };
        let filter = Filter(read(next(filter))?.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect());
        if filter.0.is_empty() {
            return bad("the file of roots is cut");
        }
        let table = read(next((words as u64).div_ceil(BLOCK as u64) * 8))?;
        let table = table.chunks_exact(8).map(|c| (u32::from_le_bytes(c[..4].try_into().unwrap()), u32::from_le_bytes(c[4..].try_into().unwrap()))).collect();
        let firsts = read(next(firsts))?;
        let (blocks, cards) = (next(blocks), next(cards));
        if src.len() != cards.0 + cards.1 {
            return bad("the file of roots is cut");
        }
        let is = |bit: u8| head[16] >> bit & 1 != 0;
        let habits = Habits { own: is(0), wrapped: is(1), apart: is(2), prose: is(3), heads: is(4), small: is(5), usual };
        Ok(Roots { rules, habits, entries, words, filter, table, firsts, blocks, cards, src })
    }

    fn first(&self, block: usize) -> &[u8] {
        let to = self.table.get(block + 1).map_or(self.firsts.len(), |t| t.0 as usize);
        self.firsts.get(self.table[block].0 as usize..to).unwrap_or(&[])
    }

    /// Words with the given end, shortest letters first: how many, and themselves if there
    /// are not more than `most`. In long lists the number is rounded to blocks.
    pub fn ending(&self, with: &[u16], most: usize, f: &mut dyn FnMut(&[u16])) -> Result<usize> {
        let mut key = Vec::new();
        back(with, &mut key);
        // The end of the list comes after the last word that begins so.
        let (mut lo, mut hi) = (0, self.table.len());
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.first(mid) < &key[..] {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let from = lo.saturating_sub(1);
        let mut to = lo;
        while to < self.table.len() && self.first(to).starts_with(&key) {
            // A long list is measured, not read.
            to += 1;
        }
        let about = (to - from) * BLOCK;
        if about > most.max(BLOCK) + 2 * BLOCK {
            return Ok(about - BLOCK);
        }
        let end = self.table.get(to).map_or(self.blocks.1, |t| t.1 as u64);
        let Some(start) = self.table.get(from).map(|t| t.1 as u64) else { return Ok(0) };
        let data = read_vec(&*self.src, self.blocks.0 + start, end.saturating_sub(start))?;
        let (mut rest, mut word, mut found) = (&data[..], Vec::<u8>::new(), Vec::<Vec<u16>>::new());
        let mut count = 0;
        while let [same, more, tail @ ..] = rest {
            if *more as usize > tail.len() {
                return bad("the file of roots is cut");
            }
            word.truncate(*same as usize);
            word.extend(&tail[..*more as usize]);
            rest = &tail[*more as usize..];
            if word.starts_with(&key) {
                count += 1;
                if count <= most {
                    found.push(String::from_utf8_lossy(&word).chars().rev().map(|c| c as u32 as u16).collect());
                }
            }
        }
        if count <= most {
            found.iter().for_each(|w| f(w));
        }
        Ok(count)
    }

    /// Numbers of all headwords that lead to an article, if there are several.
    pub fn sharing(&self, loc: (u64, u64)) -> Result<Vec<u32>> {
        let want = place(loc);
        let n = self.cards.1 / 8;
        let read = |i: u64, n: u64| -> Result<Vec<u64>> {
            Ok(read_vec(&*self.src, self.cards.0 + i * 8, n * 8)?.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect())
        };
        let (mut lo, mut hi) = (0, n);
        while hi - lo > 64 {
            let mid = (lo + hi) / 2;
            if read(mid, 1)?[0] < want {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let mut out = Vec::new();
        let mut at = lo;
        while at < n {
            let part = read(at, (n - at).min(64))?;
            at += part.len() as u64;
            out.extend(part.iter().filter(|x| **x & !0xff_ffff == want).map(|x| (*x & 0xff_ffff) as u32));
            if part.last().is_some_and(|x| *x & !0xff_ffff > want) {
                break;
            }
        }
        Ok(out)
    }

    pub fn len(&self) -> usize {
        self.words as usize
    }
    pub fn is_empty(&self) -> bool {
        self.words == 0
    }
}

impl Manner for Roots {
    fn own(&self) -> bool {
        self.habits.own
    }
    fn apart(&self) -> bool {
        self.habits.apart
    }
    fn prose(&self) -> bool {
        self.habits.prose
    }
    /// "Headword" is not sure, see [`Filter`].
    fn known(&self, fold: &str) -> Known {
        match () {
            _ if self.habits.usual.iter().any(|u| u == fold) => Known::Usual,
            _ if self.filter.maybe(fold) => Known::Headword,
            _ => Known::No,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::family::{letters, Learner};
    use super::*;
    use std::sync::Arc;

    fn w(s: &str) -> Vec<u16> {
        letters(s).unwrap()
    }

    #[test]
    fn a_file_answers_as_the_list_does() {
        // Three thousand words: "aab", "aabun" and so on.
        let mut all: Vec<Vec<u16>> = Vec::new();
        for i in 0..1000u32 {
            let stem: String = [i / 100, i / 10 % 10, i % 10].map(|d| char::from(b'a' + d as u8)).iter().collect();
            all.extend([w(&stem), w(&format!("{stem}ness")), w(&format!("un{stem}ж"))]);
        }
        all.sort();
        let (mut words, mut filter) = (Words::default(), Filter::new(all.len()));
        for x in &all {
            assert!(words.push(x));
            filter.add(&String::from_utf16_lossy(x));
        }
        let mut learner = Learner::new(words);
        while learner.step() < 1.0 {}
        let (words, rules, order) = learner.finish();
        let cards = vec![card((5, 1), 7), card((5, 1), 9), card((6, 1), 8)];
        let habits = Habits { own: true, wrapped: true, apart: false, prose: false, heads: false, small: true, usual: vec!["of".into(), "и".into()] };
        let file = build(&words, &order, &rules, &filter, &habits, 3000, cards);
        let roots = Roots::open(Arc::new(file)).unwrap();
        assert!(roots.habits.bits() == habits.bits() && roots.habits.wrapped && !roots.habits.apart && roots.habits.usual == habits.usual && roots.entries == 3000 && roots.len() == 3000);
        assert!(all.iter().all(|x| roots.filter.maybe(&String::from_utf16_lossy(x))));
        let wrong = (0..10_000).filter(|i| roots.filter.maybe(&format!("no {i}"))).count();
        assert!(wrong < 200, "{wrong}");
        let ends = |with: &str| {
            let mut out = Vec::new();
            let with: Vec<u16> = with.encode_utf16().collect();
            let n = roots.ending(&with, 200, &mut |x| out.push(String::from_utf16_lossy(x))).unwrap();
            out.sort();
            (n, out)
        };
        assert_eq!(ends("abness"), (10, ('a'..='j').map(|c| format!("{c}abness")).collect()));
        assert_eq!(ends("jжж").0, 0);
        assert_eq!(ends("jjж"), (10, ('a'..='j').map(|c| format!("un{c}jjж")).collect()));
        assert!((900..1100).contains(&ends("ness").0) && ends("ness").1.is_empty());
        assert_eq!(roots.sharing((5, 1)).unwrap(), [7, 9]);
        assert!(roots.sharing((5, 2)).unwrap().is_empty());
        assert_eq!(roots.rules.end(3, &w("abc")[3..], &w("ness")).times, rules.end(3, &[], &w("ness")).times);
    }
}
