//! Words of one root, found by the headwords of a dictionary alone.
//!
//! No tables of prefixes or suffixes are built in. A dictionary itself shows
//! which endings take turns after one stem ("y" and "iness") and which
//! beginnings leave another headword ("un-"), and how often that happens by
//! chance. The more regular a change is in this very dictionary, the surer
//! two words that differ by it are of one root.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

/// Shorter words have too many chance neighbours.
pub const SHORT: usize = 3;
pub(super) const LONG: usize = 40;
/// Endings and beginnings longer than this say nothing about word formation.
const END: usize = 7;

/// The hashes are good already.
#[derive(Default)]
pub struct Plain(u64);
impl Hasher for Plain {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = self.0.wrapping_mul(31) + *b as u64;
        }
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = n;
    }
}
pub(super) type Map<V> = HashMap<u64, V, BuildHasherDefault<Plain>>;

/// For keys of some letters.
#[derive(Default)]
pub struct Quick(u64);
impl Hasher for Quick {
    fn finish(&self) -> u64 {
        mix(self.0)
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes.chunks(8) {
            let mut n = [0; 8];
            n[..b.len()].copy_from_slice(b);
            self.write_u64(u64::from_le_bytes(n));
        }
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(29) ^ n).wrapping_mul(BASE);
    }
    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }
}
pub(super) type Texts<K, V> = HashMap<K, V, BuildHasherDefault<Quick>>;

pub(super) const BASE: u64 = 0x9e37_79b9_7f4a_7c15;
pub(super) fn mix(h: u64) -> u64 {
    let h = (h ^ (h >> 32)).wrapping_mul(0xd6e8_feb8_6659_fd93);
    h ^ (h >> 29)
}
/// The first letter weighs least, so all beginnings and all ends of a word
/// are counted in one pass.
pub(super) fn sum(word: &[u16]) -> u64 {
    word.iter().rev().fold(0, |h, c| h.wrapping_mul(BASE).wrapping_add(*c as u64 + 1))
}
fn key(kind: u64, a: u64, b: u64) -> u64 {
    mix(mix(a.wrapping_add(kind)) ^ b.wrapping_mul(BASE))
}

/// The letters of a single word, or nothing if it is a phrase, a number or
/// something else that no root can be sought in.
pub fn letters(fold: &str) -> Option<Vec<u16>> {
    let mut o = Vec::with_capacity(fold.len());
    for c in fold.chars() {
        if !(c.is_alphabetic() || crate::is_letter_mark(c)) || c as u32 > 0xffff || o.len() == LONG {
            return None;
        }
        o.push(c as u16);
    }
    (o.len() >= SHORT).then_some(o)
}

/// How many letters two words have in common at their beginning.
pub fn common(a: &[u16], b: &[u16]) -> usize {
    a.iter().zip(b).take_while(|(x, y)| x == y).count()
}

/// The single headwords of a dictionary in their order.
#[derive(Default)]
pub struct Words {
    pub(super) text: Vec<u16>,
    pub(super) at: Vec<u32>,
}
impl Words {
    /// Answers whether the word is not the one before it once more.
    pub fn push(&mut self, word: &[u16]) -> bool {
        if !self.is_empty() && self.get(self.len() - 1) == word {
            return false;
        }
        self.at.push(self.text.len() as u32);
        self.text.extend_from_slice(word);
        true
    }
    /// The words of another list behind these.
    pub fn append(&mut self, more: &Words) {
        let before = self.text.len() as u32;
        self.at.extend(more.at.iter().map(|x| before + x));
        self.text.extend_from_slice(&more.text);
    }
    pub fn len(&self) -> usize {
        self.at.len()
    }
    pub fn is_empty(&self) -> bool {
        self.at.is_empty()
    }
    pub fn get(&self, i: usize) -> &[u16] {
        let to = self.at.get(i + 1).map_or(self.text.len(), |x| *x as usize);
        &self.text[self.at[i] as usize..to]
    }
    /// The number of a word.
    pub fn find(&self, word: &[u16]) -> Option<usize> {
        let (mut from, mut to) = (0, self.len());
        while from < to {
            let mid = (from + to) / 2;
            if self.get(mid) < word { from = mid + 1 } else { to = mid }
        }
        (from < self.len() && self.get(from) == word).then_some(from)
    }
}

/// All headwords by their hashes: is there such a word?
struct Set(Vec<u32>);
impl Set {
    fn new(words: &Words) -> Set {
        let mut set = Set(vec![0; (words.len() * 2).next_power_of_two().max(16)]);
        for i in 0..words.len() {
            let (at, mark) = set.find(sum(words.get(i)));
            set.0[at] = mark;
        }
        set
    }
    fn find(&self, h: u64) -> (usize, u32) {
        let h = mix(h);
        let mark = (h >> 32) as u32 | 1;
        let mut i = h as usize & (self.0.len() - 1);
        while self.0[i] != 0 && self.0[i] != mark {
            i = (i + 1) & (self.0.len() - 1);
        }
        (i, mark)
    }
    fn has(&self, h: u64) -> bool {
        self.0[self.find(h).0] != 0
    }
}

/// Remembers what was met at least once. Most pairs of endings are met only once and are of
/// no use, but a map of all of them would take a hundred megabytes.
struct Once(Vec<u64>);
impl Once {
    fn new(words: usize) -> Once {
        Once(vec![0; (words.min(STRETCH * STRETCHES) * 8).next_power_of_two()])
    }
    /// Whether it was met before. One new pair in a hundred looks as if it was.
    fn again(&mut self, key: u64) -> bool {
        let bits = self.0.len() * 64 - 1;
        [key as usize & bits, (key >> 32) as usize & bits].into_iter().fold(true, |all, i| {
            let (word, bit) = (&mut self.0[i / 64], 1 << (i % 64));
            let had = *word & bit != 0;
            *word |= bit;
            all && had
        })
    }
}

/// Stems of three, four, five, six and more letters are counted apart: a
/// short one is a word by chance far more often.
const LEVELS: usize = 5;
fn level(stem: usize) -> usize {
    stem.min(SHORT + LEVELS - 1) - SHORT
}
fn turn(stem: usize, a: u64, b: u64) -> u64 {
    key(level(stem) as u64 + 1, a.min(b), a.max(b))
}

/// How often two ends take turns after stems of one length, and how often
/// they would by chance, both as logarithms.
#[derive(Clone, Copy)]
pub struct Seen {
    pub times: f32,
    pub chance: f32,
}
const NEVER: Seen = Seen { times: -1.204, chance: -1.204 };
fn log(x: f32) -> f32 {
    (x + 0.3).ln()
}

/// What a dictionary shows about its word formation. The tables are sorted:
/// a hash above, what it stands for in the lowest two bytes.
#[derive(Default)]
pub struct Rules {
    /// Pairs of endings after a beginning.
    ends: Sorted,
    /// Beginnings that may be put before a word or taken away.
    starts: Sorted,
    /// How likely a letter is after two others, from the beginning of words and from their end.
    letters: Sorted,
    /// Letters that join two words into one, as "s" and "en" in German.
    pub(super) joints: Vec<Vec<u16>>,
    /// Which part of the longer words are two other words, as a logarithm: a third in German, one in fifty in French.
    pub(super) compounds: f32,
    /// How many words there are.
    size: u32,
}
const LOW: u64 = 0xffff;
/// Hashes in their order, and where those with the same first bits begin: some four each.
#[derive(Default)]
struct Sorted {
    all: Vec<u64>,
    first: Vec<u32>,
    shift: u32,
}
impl Sorted {
    /// `all`: in their order.
    fn new(all: Vec<u64>) -> Sorted {
        let bits = all.len().max(8).ilog2() - 2;
        let mut first = vec![0; (1 << bits) + 1];
        all.iter().for_each(|x| first[(x >> (64 - bits)) as usize + 1] += 1);
        (0..1 << bits).for_each(|i| first[i + 1] += first[i]);
        Sorted { all, first, shift: 64 - bits }
    }
    fn get(&self, key: u64) -> Option<[u8; 2]> {
        let at = (key >> self.shift) as usize;
        let some = &self.all[*self.first.get(at)? as usize..self.first[at + 1] as usize];
        some.iter().find(|x| **x & !LOW == key & !LOW).map(|x| (*x as u16).to_le_bytes())
    }
}
fn table(rows: impl Iterator<Item = (u64, [u8; 2])>) -> Sorted {
    let mut out: Vec<u64> = rows.map(|(k, v)| k & !LOW | u16::from_le_bytes(v) as u64).collect();
    out.sort_unstable();
    Sorted::new(out)
}
/// Logarithms take a byte in a file.
fn small(x: f32) -> u8 {
    ((x + 2.0) * 20.0).round().clamp(0.0, 255.0) as u8
}
fn large(x: u8) -> f32 {
    x as f32 / 20.0 - 2.0
}

/// How many ends stems of one length have, all together, and the same squared:
/// stems with many ends meet any two of them more often.
type Total = [(f64, f64); LEVELS];
fn chance(n: u32, m: u32, total: &Total, level: usize) -> f32 {
    let (k, kk) = total[level];
    (n as f64 * m as f64 * kk / (k * k).max(1.0)) as f32
}
/// Adds up, over words in their order, how many of them share each beginning.
fn count(total: &mut Total, run: &mut [u32; LONG + 1], word: &[u16], next: usize) {
    if word.len() >= SHORT {
        run[SHORT.max(word.len().saturating_sub(END))..=word.len()].iter_mut().for_each(|n| *n += 1);
    }
    for (p, k) in run.iter_mut().enumerate().skip(SHORT.max(next + 1)) {
        let k = std::mem::take(k) as f64;
        if k > 0.0 {
            total[level(p)].0 += k;
            total[level(p)].1 += k * k;
        }
    }
}

/// Learns the rules of a dictionary bit by bit.
pub struct Learner {
    words: Words,
    back: Vec<u32>,
    set: Set,
    at: usize,
    ends: Map<u32>,
    /// Pairs of ends met twice and more.
    pairs: Map<(u32, u64, u64, u8)>,
    once: Once,
    end_total: Total,
    /// Beginnings by the length of what follows: how many words, how many of them leave a word.
    starts: Map<(u32, u32, u8)>,
    lengths: [u32; LEVELS],
    start_total: Total,
    /// Three letters in a row and the first two of them, forwards and backwards.
    letters: Map<(u32, u64)>,
    /// One or two letters between two words: how often the rest is a word, how often it is not.
    joints: HashMap<Vec<u16>, (u32, u32)>,
    /// Words of eight letters and more, and how many of them are two other words.
    compounds: (u32, u32),
}
/// Both parts of a compound are at least so long.
pub(super) const PART: usize = 4;
/// Words that are compared with their neighbours, in stretches of the list.
const STRETCH: usize = 1024;
const STRETCHES: usize = 40;

impl Learner {
    pub fn new(words: Words) -> Self {
        let set = Set::new(&words);
        let back = backwards(&words);
        let once = Once::new(words.len());
        Learner { words, back, set, once, at: 0, ends: Map::default(), pairs: Map::default(), end_total: Total::default(), starts: Map::default(), lengths: [0; LEVELS], start_total: Total::default(), letters: Map::default(), joints: HashMap::new(), compounds: (0, 0) }
    }
    fn stretches(&self) -> usize {
        self.words.len().div_ceil(STRETCH).min(STRETCHES)
    }
    /// One step of the work. Answers how much is done, from 0 to 1.
    pub fn step(&mut self) -> f64 {
        let all = self.stretches();
        if self.at < all {
            self.stretch(self.at);
        } else if self.at == all {
            self.beginnings();
        }
        self.at += 1;
        self.at as f64 / (all + 1) as f64
    }
    /// Which endings follow one stem. The words are sorted, so words with one
    /// stem stand together.
    fn stretch(&mut self, n: usize) {
        let words = &self.words;
        let parts = words.len().div_ceil(STRETCH);
        let from = n * parts / self.stretches() * STRETCH;
        let to = (from + STRETCH).min(words.len());
        // Where a word may be cut so that a headword is left.
        let cuts: Vec<u64> = (from..to)
            .map(|i| {
                let w = words.get(i);
                let (mut h, mut bits) = (0u64, 0u64);
                for k in (1..w.len()).rev() {
                    h = h.wrapping_mul(BASE).wrapping_add(w[k] as u64 + 1);
                    if w.len() - k >= SHORT && self.set.has(h) {
                        bits |= 1 << k;
                    }
                }
                bits
            })
            .collect();
        let mut run = [0u32; LONG + 1];
        for i in from..to {
            let w = words.get(i);
            let n = w.len();
            let low = SHORT.max(n.saturating_sub(END));
            for p in low..=n {
                *self.ends.entry(mix(sum(&w[p..])).wrapping_add(level(p) as u64)).or_default() += 1;
            }
            count(&mut self.end_total, &mut run, w, if i + 1 < to { common(w, words.get(i + 1)) } else { 0 });
            for j in i + 1..to {
                let v = words.get(j);
                let p = common(w, v);
                if p < low {
                    break;
                }
                // "ausstehen" and "ausstellen" repeat "stehen" and "stellen".
                if v.len() - p > END || cuts[i - from] & cuts[j - from] & ((1 << p) - 1) != 0 {
                    continue;
                }
                let (a, b) = (mix(sum(&w[p..])), mix(sum(&v[p..])));
                let turn = turn(p, a, b);
                if self.once.again(turn) {
                    self.pairs.entry(turn).or_insert((1, a, b, level(p) as u8)).0 += 1;
                }
            }
        }
    }
    /// Which beginnings leave a word when they are taken away.
    fn beginnings(&mut self) {
        let words = &self.words;
        (0..words.len()).for_each(|i| self.lengths[level(words.get(i).len())] += 1);
        // As many words as the endings were learned from.
        for i in (0..words.len()).step_by(words.len().div_ceil(STRETCH * STRETCHES).max(1)) {
            let w = words.get(i);
            for back in [false, true] {
                let mut two = [0u16; 2];
                for i in 0..w.len().min(8) {
                    let c = if back { w[w.len() - 1 - i] } else { w[i] };
                    let pair = three(back, two[0], two[1], 0);
                    self.letters.entry(pair).or_insert((0, 0)).0 += 1;
                    self.letters.entry(three(back, two[0], two[1], c)).or_insert((0, pair)).0 += 1;
                    two = [two[1], c];
                }
            }
            // From the end, so that one pass gives the hashes of all tails.
            let (mut h, mut tails) = (0u64, [false; LONG + 1]);
            for k in (1..w.len()).rev() {
                h = h.wrapping_mul(BASE).wrapping_add(w[k] as u64 + 1);
                tails[k] = w.len() - k >= SHORT && self.set.has(h);
            }
            let (mut h, mut power) = (0u64, 1u64);
            self.compounds.0 += (w.len() >= 2 * PART) as u32;
            let mut two = false;
            for k in 1..=w.len().saturating_sub(PART) {
                h = h.wrapping_add((w[k - 1] as u64 + 1).wrapping_mul(power));
                power = power.wrapping_mul(BASE);
                if k >= PART && self.set.has(h) {
                    two |= tails[k];
                    for j in 1..=2.min(w.len() - k - PART) {
                        let e = self.joints.entry(w[k..k + j].to_vec()).or_default();
                        e.0 += tails[k + j] as u32;
                        e.1 += 1;
                    }
                }
            }
            self.compounds.1 += two as u32;
            let (mut h, mut power) = (0u64, 1u64);
            for k in 1..=END.min(w.len().saturating_sub(SHORT)) {
                h = h.wrapping_add((w[k - 1] as u64 + 1).wrapping_mul(power));
                power = power.wrapping_mul(BASE);
                let l = level(w.len() - k);
                let e = self.starts.entry(key(l as u64 + 1, mix(h), 0)).or_insert((0, 0, l as u8));
                e.0 += 1;
                e.1 += tails[k] as u32;
            }
        }
        let mut run = [0u32; LONG + 1];
        let word = |i: usize| -> Vec<u16> { words.get(self.back[i] as usize).iter().rev().copied().collect() };
        let mut now = if words.is_empty() { vec![] } else { word(0) };
        for i in 0..words.len() {
            let next = if i + 1 < words.len() { word(i + 1) } else { vec![] };
            count(&mut self.start_total, &mut run, &now, common(&now, &next));
            now = next;
        }
    }
    /// The words again, their rules and their order by the ends.
    pub fn finish(self) -> (Words, Rules, Vec<u32>) {
        let pack = |times: u32, chance: f32| [small(log(times as f32)), small(log(chance))];
        let ends = self.pairs.iter().map(|(k, (y, a, b, l))| {
            let n = |h: &u64| self.ends[&h.wrapping_add(*l as u64)];
            (*k, pack(*y, chance(n(a), n(b), &self.end_total, *l as usize)))
        });
        let starts = self.starts.iter().filter(|(_, s)| s.1 > 1).map(|(k, (n, y, l))| (*k, pack(*y, chance(*n, self.lengths[*l as usize], &self.start_total, *l as usize))));
        let letters = self.letters.iter().filter(|(_, l)| l.1 != 0).map(|(k, (n, pair))| {
            let p = *n as f32 / self.letters[pair].0 as f32;
            (*k, [(-p.ln() * 20.0).round().clamp(0.0, 255.0) as u8, 0])
        });
        let mut joints: Vec<_> = self.joints.iter().filter(|(_, (y, n))| *y >= 20 && y * 3 >= *n).collect();
        joints.sort_by_key(|j| std::cmp::Reverse(j.1 .0));
        let most = joints.first().map_or(0, |j| j.1 .0);
        let joints = joints.into_iter().take_while(|j| j.1 .0 * 5 >= most).take(4).map(|j| j.0.clone()).collect();
        let rules = Rules {
            ends: table(ends),
            starts: table(starts),
            letters: table(letters),
            joints,
            compounds: ((self.compounds.1 + 1) as f32 / (self.compounds.0 + 50) as f32).ln(),
            size: self.words.len() as u32,
        };
        (self.words, rules, self.back)
    }
}

fn three(back: bool, a: u16, b: u16, c: u16) -> u64 {
    mix((a as u64) << 32 | (b as u64) << 16 | c as u64 | (back as u64 + 1) << 48)
}

/// Numbers of words in the order of their letters from the last to the first.
fn backwards(words: &Words) -> Vec<u32> {
    let mut order: Vec<(u64, u32)> = (0..words.len())
        .map(|i| {
            let w = words.get(i);
            // The last four letters settle most comparisons.
            let k = (0..4).fold(0u64, |k, j| k << 16 | w.len().checked_sub(j + 1).map_or(0, |x| w[x] as u64));
            (k, i as u32)
        })
        .collect();
    order.sort_unstable_by(|a, b| {
        a.0.cmp(&b.0).then_with(|| words.get(a.1 as usize).iter().rev().cmp(words.get(b.1 as usize).iter().rev()))
    });
    order.into_iter().map(|x| x.1).collect()
}

impl Rules {
    pub fn end(&self, stem: usize, a: &[u16], b: &[u16]) -> Seen {
        Self::seen(self.ends.get(turn(stem, mix(sum(a)), mix(sum(b)))))
    }
    /// How often two words took turns as these do, and among how many words.
    pub fn turns(&self, a: &[u16], b: &[u16]) -> (f32, f32) {
        let stem = common(a, b);
        let times = if stem < SHORT { 0.0 } else { (self.end(stem, &a[stem..], &b[stem..]).times.exp() - 0.3).max(0.0) };
        (times, self.size.min((STRETCH * STRETCHES) as u32) as f32)
    }
    /// `start` before words of some length.
    pub fn start(&self, start: &[u16], rest: usize) -> Seen {
        Self::seen(self.starts.get(key(level(rest) as u64 + 1, mix(sum(start)), 0)))
    }
    /// How many words would begin (or end) with these letters by chance, as a logarithm.
    pub fn crowd(&self, part: &[u16], back: bool) -> f32 {
        let mut two = [0u16; 2];
        let mut sum = (self.size as f32).ln();
        for i in 0..part.len() {
            let c = if back { part[part.len() - 1 - i] } else { part[i] };
            sum -= self.letters.get(three(back, two[0], two[1], c)).map_or(8.0, |x| x[0] as f32 / 20.0);
            two = [two[1], c];
        }
        sum
    }
    /// [`Self::crowd`] of all beginnings of a word at once, or of all its ends.
    pub(super) fn crowds(&self, word: &[u16], back: bool) -> [f32; LONG + 1] {
        let mut out = [(self.size as f32).ln(); LONG + 1];
        let mut two = [0u16; 2];
        for i in 0..word.len().min(LONG) {
            let c = if back { word[word.len() - 1 - i] } else { word[i] };
            out[i + 1] = out[i] - self.letters.get(three(back, two[0], two[1], c)).map_or(8.0, |x| x[0] as f32 / 20.0);
            two = [two[1], c];
        }
        out
    }
    fn seen(x: Option<[u8; 2]>) -> Seen {
        x.map_or(NEVER, |x| Seen { times: large(x[0]), chance: large(x[1]) })
    }

    pub fn save(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(self.size.to_le_bytes());
        out.extend(self.compounds.to_le_bytes());
        out.push(self.joints.len() as u8);
        for j in &self.joints {
            out.push(j.len() as u8);
            j.iter().for_each(|c| out.extend(c.to_le_bytes()));
        }
        for t in [&self.ends.all, &self.starts.all, &self.letters.all] {
            out.extend((t.len() as u32).to_le_bytes());
            t.iter().for_each(|x| out.extend(x.to_le_bytes()));
        }
        out
    }
    pub fn load(data: &[u8]) -> Option<Rules> {
        let mut rest = data;
        let mut take = |n: usize| -> Option<&[u8]> {
            let (a, b) = rest.split_at_checked(n)?;
            rest = b;
            Some(a)
        };
        let size = u32::from_le_bytes(take(4)?.try_into().ok()?);
        let compounds = f32::from_le_bytes(take(4)?.try_into().ok()?);
        let mut joints = Vec::new();
        for _ in 0..take(1)?[0] {
            let n = take(1)?[0] as usize;
            joints.push(take(2 * n)?.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect());
        }
        let mut tables = [vec![], vec![], vec![]];
        for t in &mut tables {
            let n = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
            *t = take(n.checked_mul(8)?)?.chunks(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect();
        }
        let [ends, starts, letters] = tables.map(Sorted::new);
        Some(Rules { ends, starts, letters, joints, compounds, size })
    }
}

/// Where the headwords are.
pub trait Headwords {
    /// Single words in their order that share the first letters with a word: [`SHORT`] of them,
    /// or more where too many words do.
    fn beginning(&self, word: &[u16], f: &mut dyn FnMut(&[u16]));
    /// Single words that begin with all of these letters, or none where there are too many.
    fn under(&self, stem: &[u16], f: &mut dyn FnMut(&[u16]));
    /// Single words that end with the given letters: how many, and themselves if there are not more than `most`.
    fn ending(&self, with: &[u16], most: usize, f: &mut dyn FnMut(&[u16])) -> usize;
    fn has(&self, word: &[u16]) -> bool;
}

/// How a relative was found.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    /// One word is the other with something after it.
    After,
    /// One word is the other with something before it.
    Before,
    /// Another ending after the same stem.
    Turn,
    /// Another beginning before the same root.
    Front,
    /// Another vowel in the root.
    Vowel,
}
#[derive(Clone, Debug)]
pub struct Kin {
    pub word: Vec<u16>,
    /// The logarithm of the odds, by the way it was fitted.
    pub sure: f32,
    pub way: Way,
    /// Both parts of the longer word are words.
    pub compound: bool,
}

/// Weights fitted on derived and related terms of Wiktionary in sixteen
/// languages, every language judged by the weights that others gave.
/// `part`: the length of the rest when it is a word itself, and how usual the
/// other word is beside it.
#[allow(clippy::too_many_arguments)]
pub(super) fn grown(p: usize, rest: usize, seen: Seen, part: Option<(usize, Seen)>, k: usize, crowd: f32, w: &[f32; 16]) -> f32 {
    let mut z = w[0] + w[1] * p.min(8) as f32 + w[4] * rest.min(8) as f32 + w[6] * seen.times + w[7] * seen.chance;
    z += [w[2], w[3]].get(p.wrapping_sub(SHORT)).copied().unwrap_or(0.0);
    z += w[14] * (k.max(1) as f32).ln() + w[15] * crowd.clamp(-3.0, 12.0);
    if rest == 1 {
        z += w[5];
    }
    if let Some((n, o)) = part {
        z += w[5 + n.clamp(SHORT, 5)] + if p >= 5 { w[11] } else { 0.0 } + w[12] * o.times + w[13] * o.chance;
    }
    z
}
pub(super) const AFTER: [f32; 16] = [1.598, -0.078, -0.690, -0.777, -0.034, -0.316, 0.630, -0.298, 0.818, 1.099, 1.280, -0.857, -0.146, 0.040, -0.168, -0.344];
pub(super) const BEFORE: [f32; 16] = [1.859, -0.454, -1.037, -0.807, 0.069, -0.405, 0.510, -0.167, 1.322, 1.746, 1.829, -0.629, 0.620, -0.587, -0.098, -0.420];
pub(super) fn turned(n: usize, m: usize, p: usize, seen: Seen, k: usize, stem: bool, crowd: f32) -> f32 {
    let w = &TURN;
    let share = 2.0 * p as f32 / (n + m) as f32;
    w[0] + w[1] * p.min(8) as f32
        + [w[2], w[3]].get(p.wrapping_sub(SHORT)).copied().unwrap_or(0.0)
        + w[4] * share
        + w[5] * seen.times
        + w[6] * seen.chance
        + w[7] * (n.min(m) - p) as f32
        + w[8] * (n.max(m) - p) as f32
        + if stem { w[9] } else { 0.0 }
        + w[10] * (k.max(1) as f32).ln()
        + w[11] * crowd.clamp(-3.0, 12.0)
}
const TURN: [f32; 12] = [5.824, 0.051, -0.860, -0.169, -5.837, 0.544, -0.080, -0.223, -0.225, 0.370, -0.286, -0.471];

/// What samples from ten languages showed when read by eye: two parts of four
/// letters that are both words are hardly ever a chance where the language
/// makes compounds, unless the word comes apart in another place too ("hard-shell"
/// has no "hell" in it), and a word of three letters begins others by chance.
pub(super) fn weighed(z: f32, p: usize, part: usize, after: bool, compounds: f32, elsewhere: impl Fn() -> bool) -> f32 {
    z + match (p, part) {
        (PART.., PART..) if elsewhere() => 0.0,
        (PART.., PART..) => (1.6 + 0.5 * compounds).clamp(0.0, 1.2) + (1.9 * (compounds + 2.1)).clamp(0.0, 1.6),
        (6.., _) => 0.2,
        (3, _) if after => -0.5,
        _ => 0.0,
    }
}
/// From here on a word may be shown.
pub const SURE: f32 = 0.5;

/// Words made of one word directly, or the words it is made of. Nothing below `least`.
pub fn direct(rules: &Rules, list: &dyn Headwords, w: &[u16], least: f32) -> Vec<Kin> {
    let n = w.len();
    let mut out: Vec<Kin> = Vec::new();
    if n < SHORT {
        return out;
    }
    let mut near: Vec<(Vec<u16>, usize)> = Vec::new();
    // How many words share so many first letters.
    let mut k = vec![0usize; n + 1];
    list.beginning(w, &mut |c| {
        let p = common(w, c);
        k[SHORT..=p].iter_mut().for_each(|k| *k += 1);
        if c != w && (p == n || p == c.len() || n - p <= 9 && c.len() - p <= 9 && p * 100 >= 45 * n.min(c.len())) {
            near.push((c.to_vec(), p));
        }
    });

    let elsewhere = |long: &[u16], at: usize| (SHORT..long.len().saturating_sub(SHORT - 1)).any(|i| i != at && list.has(&long[i..]) && list.has(&long[..i]));

    // Something before the word, or the word after something.
    let before = |long: &[u16], short: usize, k: usize| {
        let (mut pre, rest) = long.split_at(long.len() - short);
        let mut whole = pre.len() >= SHORT && list.has(pre);
        let seen = rules.start(pre, short);
        if !whole && short >= PART {
            if let Some(j) = rules.joints.iter().find(|j| pre.ends_with(j) && pre.len() >= j.len() + PART && list.has(&pre[..pre.len() - j.len()])) {
                (pre, whole) = (&pre[..pre.len() - j.len()], true);
            }
        }
        // Is the short word a usual tail of a compound?
        let other = whole.then(|| rules.end(pre.len(), &[], rest));
        let z = grown(short, long.len() - short, seen, other.map(|o| (pre.len(), o)), k, rules.crowd(rest, true), &BEFORE);
        (weighed(z, short, if whole { pre.len() } else { 0 }, false, rules.compounds, || elsewhere(long, long.len() - short)), whole)
    };
    // Where the word comes apart for sure.
    let mut parts: Vec<usize> = Vec::new();
    for i in 1..=n - SHORT {
        if list.has(&w[i..]) {
            let (sure, compound) = before(w, n - i, list.ending(&w[i..], 0, &mut |_| ()));
            if sure >= 0.0 && n - i >= 4 {
                parts.push(i);
            }
            out.push(Kin { word: w[i..].to_vec(), sure, way: Way::Before, compound });
        }
    }
    let mut long: Vec<Vec<u16>> = Vec::new();
    let count = list.ending(w, 600, &mut |c| {
        if c.len() > n {
            long.push(c.to_vec())
        }
    });
    for c in long {
        let (sure, compound) = before(&c, n, count);
        out.push(Kin { word: c, sure, way: Way::Before, compound });
    }

    // "Scarcity" is no "city" with a "scar": it comes from "scarce", which is nearer to it.
    // Words that share more letters with a word stand beside it.
    let nearer = |c: &[u16], at: usize| {
        let i = near.partition_point(|r| r.0[..] < *c);
        let akin = |r: &&(Vec<u16>, usize)| common(&r.0, c) > at;
        near[..i].iter().rev().take_while(akin).take(300).chain(near[i..].iter().take_while(akin).take(300)).any(|(r, _)| {
            let q = common(r, c);
            r.len() < c.len() && q < r.len() && !list.has(&r[at..]) && turned(r.len(), c.len(), q, rules.end(q, &r[q..], &c[q..]), k[at], list.has(&c[..q]), rules.crowd(&c[..q], false)) >= SURE
        })
    };
    // What the beginnings of the word itself are like.
    let stems: Vec<(bool, f32)> = (0..=n).map(|p| if p < SHORT { (false, 0.0) } else { (list.has(&w[..p]), rules.crowd(&w[..p], false)) }).collect();
    for (c, p) in &near {
        let (p, m) = (*p, c.len());
        if p == n || p == m {
            let (short, long) = if p == n { (w, &c[..]) } else { (&c[..], w) };
            let rest = &long[p..];
            let mut tail = rest;
            let mut whole = rest.len() >= SHORT && list.has(rest);
            if !whole && p >= PART {
                // "Klasse", "n", "Raum".
                if let Some(j) = rules.joints.iter().find(|j| rest.starts_with(j) && rest.len() >= j.len() + PART && list.has(&rest[j.len()..])) {
                    (tail, whole) = (&rest[j.len()..], true);
                }
            }
            let other = whole.then(|| rules.start(short, tail.len()));
            let seen = rules.end(p, &[], rest);
            let z = grown(p, rest.len(), seen, other.map(|o| (tail.len(), o)), k[p], stems[p].1, &AFTER);
            let sure = weighed(z, p, if whole { tail.len() } else { 0 }, true, rules.compounds, || elsewhere(long, p) || nearer(long, p));
            out.push(Kin { word: c.clone(), sure, way: Way::After, compound: whole });
            continue;
        }
        let seen = rules.end(p, &w[p..], &c[p..]);
        let sure = turned(n, m, p, seen, k[p], stems[p].0, stems[p].1);
        if sure < least {
            continue;
        }
        // Words that share only a part of a compound or a prefix are not akin.
        let apart = |i: usize| p >= i && (p - i < SHORT || (p - i) * 100 < 45 * (n - i).min(m.saturating_sub(i)));
        if parts.iter().any(|i| apart(*i)) || (1..p).any(|i| n - i >= SHORT && m - i >= SHORT && apart(i) && list.has(&w[i..]) && list.has(&c[i..])) {
            continue;
        }
        out.push(Kin { word: c.clone(), sure, way: Way::Turn, compound: false });
    }
    out.retain(|k| k.sure >= least);
    out
}

/// Letters of alphabets, not rules of languages. Folded words have no marks.
pub(super) fn is_vowel(c: u16) -> bool {
    char::from_u32(c as u32).is_some_and(|c| "aeiouyаеиоуыэюяіїєαεηιουω".contains(c))
}

/// How many different consonants stand one after another in the word: "befund" has four, "ball" two.
pub fn consonants(w: &[u16]) -> usize {
    let mut all: Vec<u16> = w.iter().copied().filter(|c| !is_vowel(*c)).collect();
    all.dedup();
    all.len()
}

/// Words with another vowel in the root: "befund" beside "befinden", "song" beside "sing". There are
/// far more of them by chance, so the articles have to say something for each.
pub fn vowels(rules: &Rules, list: &dyn Headwords, w: &[u16]) -> Vec<Kin> {
    /// Endings on both sides, "en" and "ung", and how long they are together: with two of three
    /// letters a short root is too little, as in Finnish surnames.
    const TAIL: usize = 3;
    const BOTH: usize = 5;
    let n = w.len();
    let mut out: Vec<(f32, Kin)> = Vec::new();
    // The last vowels of which more than an ending is left behind them: "find" of "befinden".
    let until = |i: usize, vowel: bool| (i..n).find(|i| is_vowel(w[*i]) != vowel).unwrap_or(n);
    let solid = |end: usize| w[..end].iter().filter(|c| !is_vowel(**c)).count() >= 3;
    let mut groups = (1..n).filter(|i| is_vowel(w[*i]) && !is_vowel(w[*i - 1]))
        .map(|i| (i, until(i, true), until(until(i, true), false)));
    let Some((from, to, end)) = groups.find(|(_, to, end)| to < end && n - end <= TAIL && solid(*end)) else { return vec![] };
    // "Geburt" beside "gebären", "Griff" beside "greifen": the last consonant may be an ending, or there twice.
    let ends = [Some(end), Some(end - 1).filter(|e| *e > to && n - e <= TAIL && (solid(*e) || w[*e] == w[*e - 1]))];
    let mut others: Vec<u16> = Vec::new();
    for c in "aeiouyаеиоуыэюяіїєαεηιουω".encode_utf16() {
        // One alphabet.
        if c >> 7 == w[from] >> 7 {
            others.push(c);
        }
    }
    let one = others.iter().map(|c| vec![*c]);
    let two = others.iter().flat_map(|a| others.iter().map(|b| vec![*a, *b]));
    for vowels in one.chain(two).filter(|v| v[..] != w[from..to]) {
        // All that begin with the shorter one are asked for once.
        let least = ends[1].unwrap_or(end);
        let stem = [&w[..from], &vowels, &w[to..least]].concat();
        list.under(&stem, &mut |c| {
            let often = ends.iter().flatten().filter_map(|end| {
                let tail = c[stem.len()..].strip_prefix(&w[least..*end])?;
                // "Verschliffen" beside "verschleifen".
                let tail = tail.strip_prefix(&w[*end - 1..*end]).unwrap_or(tail);
                // "Sprachbit" and "Fundort" are more than another vowel.
                let short = tail.len() <= TAIL && (consonants(&w[..*end]) >= 4 || tail.len() + n - end <= BOTH);
                (short && (tail.len() <= 1 || is_vowel(tail[0]))).then(|| rules.end(*end, &w[*end..], tail).times)
            }).reduce(f32::max);
            if let Some(often) = often {
                out.push((often, Kin { word: c.to_vec(), sure: 0.0, way: Way::Vowel, compound: false }));
            }
        });
    }
    // "Brechen" is more likely beside "Bruch" than "Brachs": many words take turns with one that has "en" after it.
    out.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.word.len().abs_diff(n).cmp(&b.1.word.len().abs_diff(n))));
    out.into_iter().map(|k| k.1).collect()
}

/// Words of one root with the given one, the surest first.
pub fn family(rules: &Rules, list: &dyn Headwords, word: &[u16], least: f32) -> Vec<Kin> {
    let mut out: Vec<Kin> = direct(rules, list, word, least);
    out.sort_by(|a, b| b.sure.total_cmp(&a.sure));
    // A step further: "unhappiness" comes from "happy" through "happiness".
    let through: Vec<Kin> = out.iter().filter(|k| !k.compound && k.sure >= SURE + 0.3).take(24).cloned().collect();
    let mut there: HashSet<Vec<u16>> = out.iter().map(|k| k.word.clone()).collect();
    for k in through {
        // The same from both ends: one of the steps is surer.
        for mut far in direct(rules, list, &k.word, SURE + 0.3) {
            if far.word == word || far.compound || far.sure.max(k.sure) < SURE + 0.5 || !there.insert(far.word.clone()) {
                continue;
            }
            // Both steps have to be right.
            let p = |z: f32| 1.0 / (1.0 + (-z).exp());
            let both = p(far.sure) * p(k.sure);
            far.sure = (both / (1.0 - both)).ln();
            far.way = Way::Front;
            out.push(far);
        }
    }
    out
}

/// What two words are without a usual beginning that they share, where both are words too: "finden" and
/// "Fund" for "befinden" and "Befund". The longest first. "Schalter" and "schielt" are not "sc" and "halter".
pub fn without_beginning(rules: &Rules, list: &dyn Headwords, w: &[u16], other: &[u16]) -> Vec<[Vec<u16>; 2]> {
    const ROOT: usize = 4;
    // "Laid" and "load" are too short to tell anything.
    let solid = |w: &[u16]| w.len() >= ROOT && consonants(w) >= 3;
    (2..common(w, other))
        .filter(|i| solid(&w[*i..]) && solid(&other[*i..]))
        .filter(|i| is_usual(rules, &w[..*i], w.len().max(other.len()) - i, SELDOM) && list.has(&w[*i..]) && list.has(&other[*i..]))
        .map(|i| [w[i..].to_vec(), other[i..].to_vec()])
        .collect()
}

/// "Befinden" and "befingern" share more letters than "finden" and "fingern", the words that they are made from:
/// those have only a beginning in common, so the longer ones need their articles to tell that they are of one root.
pub fn apart(rules: &Rules, list: &dyn Headwords, w: &[u16], other: &[u16]) -> bool {
    /// "Morgensonne" and "Morgenstunde" have a word in common, and not a mere beginning.
    const START: usize = 3;
    const ROOT: usize = 5;
    let end = common(w, other).min(START);
    (2..=end).any(|i| {
        let (a, b) = (&w[i..], &other[i..]);
        a.len().min(b.len()) >= ROOT && common(a, b) <= SHORT && list.has(a) && list.has(b)
            && is_usual(rules, &w[..i], a.len().max(b.len()), SELDOM)
            && !direct(rules, list, a, 0.0).iter().any(|k| k.word == b)
    })
}
/// "Befinden" is "be" and "finden", while "befeinden" is "be" and no word, or "feinden", which comes from "Feind".
/// So the longer words are of two roots, whatever else they share: one of them is no word without a usual beginning,
/// or one that a shorter word is in. "Fund" of "Befund" is a word by itself, and may well be of the other.
pub fn parted(rules: &Rules, list: &dyn Headwords, w: &[u16], other: &[u16]) -> bool {
    const ROOT: usize = 4;
    /// "Hausfrau" and "Haushalt" have a word in common.
    const START: usize = 3;
    let derived = |x: &[u16], beside: &[u16]| (ROOT..x.len()).any(|i| i > common(x, beside) && list.has(&x[..i]));
    (2..=common(w, other).min(START)).any(|i| {
        let (a, b) = (&w[i..], &other[i..]);
        a.len().min(b.len()) >= ROOT && common(a, b) < SHORT && is_usual(rules, &w[..i], a.len().max(b.len()), SELDOM)
            && match (list.has(a), list.has(b)) {
                (true, true) => derived(a, b) || derived(b, a),
                (a, b) => a != b,
            }
    })
}

/// So many times a beginning leaves a word, and at least so often beside mere chance. Read by eye in
/// German, Dutch and English: below that are "cheroot" and "strijden" ("rijden"), above it hardly anything wrong.
const TIMES: f32 = 3.0;
const OFTEN: f32 = 0.19;
/// Where something else speaks for the pair: German "be" is below the other.
const SELDOM: f32 = 0.1;

/// Whether many words of this dictionary have this beginning before others, as "be" and not "schwieger".
pub fn is_usual(rules: &Rules, start: &[u16], root: usize, often: f32) -> bool {
    let seen = rules.start(start, root);
    start.len() > 1 && seen.times.exp() >= TIMES && (seen.times - seen.chance).exp() >= often
}

/// "Finden" for "befinden" where neither looks sure: the other way round it may be one of many.
pub fn root(rules: &Rules, list: &dyn Headwords, w: &[u16], enough: f32) -> Option<Vec<u16>> {
    (2..w.len().saturating_sub(3)).filter(|i| is_usual(rules, &w[..*i], w.len() - i, OFTEN) && list.has(&w[*i..])).take(2).find_map(|i| {
        let base = &w[i..];
        let mut of = direct(rules, list, base, enough);
        of.retain(|k| k.word != w);
        usual(rules, list, base, &mut of, enough).contains(w).then(|| base.to_vec())
    })
}

/// "Ankommen" beside "kommen": so many words begin with "an" that it says little by itself. But where a word
/// takes several beginnings for sure, others that are usual in this dictionary belong to it as well. Answers
/// which ones came to `found` by that.
pub fn usual(rules: &Rules, list: &dyn Headwords, w: &[u16], found: &mut Vec<Kin>, enough: f32) -> HashSet<Vec<u16>> {
    /// So many beginnings, and the shortest word. Shorter ones end others by chance.
    const SURELY: usize = 3;
    const ROOT: usize = 4;
    /// A longer word with so many beginnings takes nearly all there are: "angehen", "absehen".
    const MANY: usize = 12;
    const MOST: usize = 600;
    if w.len() < ROOT {
        return HashSet::new();
    }
    let common = |start: &[u16], often: f32| is_usual(rules, start, w.len(), often);
    let before = |k: &&Kin| k.way == Way::Before && k.word.len() > w.len() && common(&k.word[..k.word.len() - w.len()], OFTEN);
    let sure = found.iter().filter(before).count();
    if sure < SURELY {
        return HashSet::new();
    }
    let often = if sure >= MANY && w.len() > ROOT { SELDOM } else { OFTEN };
    let there: HashSet<&[u16]> = found.iter().map(|k| &k.word[..]).collect();
    let mut out = HashSet::new();
    list.ending(w, MOST, &mut |c| {
        let start = &c[..c.len() - w.len()];
        // "Ausgesehen" comes from "gesehen". But "unterstellen" is not "unt" and "erstellen": seldom beginnings do not count here.
        let nearer = || (2..start.len()).any(|i| common(&start[..i], OFTEN) && list.has(&c[i..]));
        if common(start, often) && !there.contains(c) && !nearer() {
            out.insert(c.to_vec());
        }
    });
    let mut all: Vec<_> = out.iter().cloned().collect();
    all.sort_unstable();
    found.extend(all.into_iter().map(|word| Kin { word, sure: enough, way: Way::Before, compound: false }));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct List(Words);
    impl Headwords for List {
        fn beginning(&self, word: &[u16], f: &mut dyn FnMut(&[u16])) {
            (0..self.0.len()).map(|i| self.0.get(i)).filter(|w| w.starts_with(&word[..SHORT])).for_each(f);
        }
        fn under(&self, stem: &[u16], f: &mut dyn FnMut(&[u16])) {
            (0..self.0.len()).map(|i| self.0.get(i)).filter(|w| w.starts_with(stem)).for_each(f);
        }
        fn ending(&self, with: &[u16], most: usize, f: &mut dyn FnMut(&[u16])) -> usize {
            let found: Vec<&[u16]> = (0..self.0.len()).map(|i| self.0.get(i)).filter(|w| w.ends_with(with)).collect();
            if found.len() <= most {
                found.iter().for_each(|w| f(w));
            }
            found.len()
        }
        fn has(&self, word: &[u16]) -> bool {
            (0..self.0.len()).any(|i| self.0.get(i) == word)
        }
    }

    /// Words of a language that nobody speaks: what belongs together is seen only from the list.
    #[test]
    fn a_language_teaches_its_own_word_formation() {
        let (hard, soft) = (['b', 'd', 'g', 'k', 'm', 'p', 'r', 't', 'v', 'z'], ['a', 'e', 'i', 'o', 'u']);
        // Five to seven letters.
        let stem = |n: usize| {
            let mut x = mix(n as u64 + 1);
            let mut s = String::new();
            for i in 0..5 + n % 3 {
                let of: &[char] = if i % 2 == 0 { &hard } else { &soft };
                s.push(of[x as usize % of.len()]);
                x /= of.len() as u64;
            }
            s
        };
        let mut all: Vec<String> = Vec::new();
        for n in 0..2000 {
            let s = stem(n);
            all.push(s.clone());
            if n % 3 != 0 {
                all.push(format!("{s}ost"));
            }
            if n % 5 < 3 {
                all.push(format!("pre{s}"));
            }
            if n % 7 < 2 {
                all.push(format!("{s}lik"));
            }
        }
        all.sort();
        all.dedup();
        let mut words = Words::default();
        all.iter().for_each(|w| assert!(words.push(&letters(w).unwrap())));
        let mut learner = Learner::new(words);
        while learner.step() < 1.0 {}
        let (words, rules, _) = learner.finish();
        let list = List(words);

        let of = |word: &str| {
            let mut out: Vec<String> = family(&rules, &list, &letters(word).unwrap(), 1.2).iter().map(|k| String::from_utf16_lossy(&k.word)).collect();
            out.sort();
            out
        };
        let (mut right, mut wrong, mut missed) = (0, 0, 0);
        for n in (0..2000).step_by(31) {
            let s = stem(n);
            let mine: Vec<&String> = all.iter().filter(|w| **w != s && (w.strip_prefix(&s).is_some_and(|e| e == "ost" || e == "lik") || w.strip_prefix("pre") == Some(&s))).collect();
            let found = of(&s);
            right += found.iter().filter(|w| mine.contains(w)).count();
            wrong += found.iter().filter(|w| !mine.contains(w)).count();
            missed += mine.iter().filter(|w| !found.contains(w)).count();
        }
        // The wrong ones are chance neighbours of the invented stems. In the app the articles
        // settle such pairs, here there are none.
        assert!(right > 80 && wrong * 8 < right && missed * 20 < right, "{right} right, {wrong} wrong, {missed} missed");

        // What was learnt is the same after it was written down.
        let again = Rules::load(&rules.save()).unwrap();
        let w = letters(&stem(13)).unwrap();
        let sure = |r: &Rules| family(r, &list, &w, 0.0).iter().map(|k| (k.word.clone(), (k.sure * 100.0) as i32)).collect::<Vec<_>>();
        assert_eq!(sure(&again), sure(&rules));
    }

    /// "An" stands before so many words by chance that it is not sure beside any. Where three others are, it is.
    #[test]
    fn usual_beginnings_of_a_word_that_has_several() {
        let (first, last) = (["bar", "den", "gol", "kim", "lut", "mer", "nos", "pil"], ["vod", "zan", "fip", "hul", "gor"]);
        let mut all: Vec<String> = Vec::new();
        for s in first.iter().flat_map(|a| last.iter().map(move |b| format!("{a}{b}"))) {
            all.extend(["", "an", "zer", "vor", "um"].iter().map(|start| format!("{start}{s}")));
        }
        // Another word stands nearer, one letter is too little, and nothing else begins like the last one.
        all.extend(["umzerbarvod", "sbarvod", "xobarvod"].map(String::from));
        all.sort();
        let mut words = Words::default();
        all.iter().for_each(|w| assert!(words.push(&letters(w).unwrap())));
        let mut learner = Learner::new(words);
        while learner.step() < 1.0 {}
        let (words, rules, _) = learner.finish();
        let (list, word) = (List(words), letters("barvod").unwrap());
        let added = |sure: &[&str]| {
            let mut found: Vec<Kin> = sure.iter().map(|w| Kin { word: letters(w).unwrap(), sure: 2.0, way: Way::Before, compound: false }).collect();
            let out = usual(&rules, &list, &word, &mut found, 1.2);
            assert_eq!(found.len(), sure.len() + out.len());
            out.iter().map(|w| String::from_utf16_lossy(w)).collect::<Vec<_>>()
        };
        assert_eq!(added(&["zerbarvod", "vorbarvod", "umbarvod"]), ["anbarvod"]);
        assert!(added(&["zerbarvod", "vorbarvod"]).is_empty());
    }
}
