//! The file with the web of a language, and the question that the app asks it. See docs/SHARED.md.
//!
//! The file holds what the looks have judged: for each word the others, how likely each is akin, and which piece of the word it has too. That stands. Words
//! that no look has laid beside it are judged when it is asked for, by the ways through third words, which needs no more than the rows of its best known
//! relatives. That is far less work than looking at all of them beforehand.
//!
//! ```text
//! magic | u32 of the head: words, dictionaries, bytes of the letters, of the rules, of the first words, of the texts, of
//!         the rows, of the words of the same meaning, of the laws, of what origins change; families that these know, bytes of these;
//!         1 if words have signs of Chinese, and 2 if other languages were asked, see [`super::elsewhere`]; how many dictionaries say something of
//!         the words; bytes of the changes
//! letters: their number | u32 (letter, code) | f32 scores of two letters | f32 of gaps
//! rules of forms: lines of what goes and what comes instead
//! how roots change, packed, see [`Laws::write`]
//! what stands between words that are surely akin, packed, see [`Changes::write`]
//! table of the texts: u32 (place of the first word, place of the block) | first words
//! texts: 32 words each without what they have in common with the one before; for each two bytes: how many dictionaries
//!        have it, which part of the sources say something of it; then for each the word that it is a form of, its family, and, where
//!        dictionaries tell signs of Chinese, how many it has and these, see [`signs`]
//! table of the rows: u32 place of the block | blocks, packed: how many relatives each word has | how far they are from
//!        one another in the list | how likely, and whether an article names it | where the piece begins | how long it is |
//!        why it is there, and what dictionaries state of the two, see [`Hints`]
//! table and blocks of the words of the same meaning: how many each word has | how far they are from it | in how many
//!        languages the two are one word, and whether a dictionary calls them synonyms | the number of the meaning
//! what is stated of the origins of families, packed, see [`Turned`]: what comes of it if two have nothing in common, by how much is stated
//!        of them | how much is of each close family, then of each wide one
//! table and blocks of families with which it is not so: how many others each has | how far these are from one another | how much more or less
//!        likely, from 128 on
//! words that only marks tell apart, packed, see [`Goes::write`]
//! until other languages were asked: words that those of the language come from, packed, see [`Sources`], and how many bytes that is
//! ```

use super::{
    families::Families,
    family::{Map, Words, SHORT},
    forms::{Rule, NONE},
    laws::{Laws, Like},
    nest::Changes,
    origins::{self, Origins, Side, Sources, Told, FAMILIES},
    pieces::Morph,
    same::Same,
    shared::{fill, gather, has, likely, lists, put_var, shape, share, skip, step, var, Hints, Letters, Piece, Rows, Tongue, Trees, Ways, AKIN, ASKED, FAMILY, LIKELY, NEW, SIZE, THIRD, UNSEEN, WAYS},
    signs::{self, Sign},
    twins::{Goes, Marks},
};
use crate::{bad, io::{read_vec, Draft}, Result, Source};
use flate2::{read::DeflateDecoder, write::DeflateEncoder, Compression};
use std::{
    cmp::Ordering,
    collections::{hash_map::Entry, HashMap},
    io::{BufWriter, Read, Seek, SeekFrom, Write},
    ops::Range,
    sync::Mutex,
};

mod grades;
pub use grades::{with_marks, Best, Change, Grades};

const MAGIC: &[u8; 8] = b"DICTWEBE";
const HEAD: u64 = 68;
/// Words in a block.
pub const BLOCK: usize = 32;
/// Set beside the number of languages if a dictionary calls two words synonyms, and beside how likely a relative is if an article has
/// the one word among the relatives of the other.
const NAMED: u8 = 128;
/// Numbers of the head: how many bytes the rows take, and bits for what is there.
const ROWS: usize = 6;
const FLAGS: usize = 12;
const SIGNED: u32 = 1;
/// What was done with the rows of a web when it was there: other languages were asked, see [`super::elsewhere`], and the best known words of the families
/// that its words are in, see [`super::heads`].
pub const BY_LANGUAGES: u32 = 2;
pub const BY_FAMILIES: u32 = 4;
/// There are [`Sources`] at the end.
const SOURCED: u32 = 8;

fn zigzag(n: i64) -> u32 {
    (n << 1 ^ n >> 63) as u32
}
fn back(n: u32) -> i64 {
    (n >> 1) as i64 ^ -((n & 1) as i64)
}

/// Columns of numbers, or whatever it is, one after another.
fn packed<T: AsRef<[u8]>>(parts: &[T]) -> Vec<u8> {
    let mut z = DeflateEncoder::new(Vec::new(), Compression::new(6));
    parts.iter().for_each(|p| z.write_all(p.as_ref()).unwrap());
    z.finish().unwrap()
}
/// The rows of a block as the file has them.
#[derive(Default)]
struct Columns([Vec<u8>; 6]);
impl Columns {
    /// The row of a word: its relatives by their numbers, each with the step of how likely it is and [`NAMED`], its piece, and its [`Hints`].
    fn add(&mut self, w: u32, row: &[(u32, u8, [u8; 2], u8)]) {
        put_var(&mut self.0[0], row.len() as u32);
        let mut last = None;
        for (c, step, piece, hints) in row {
            put_var(&mut self.0[1], last.map_or_else(|| zigzag(*c as i64 - w as i64), |l: u32| c - l - 1));
            last = Some(*c);
            [*step, piece[0], piece[1], *hints].iter().zip(&mut self.0[2..]).for_each(|(n, column)| column.push(*n));
        }
    }
}
/// Packed blocks one after another, and where each of them begins.
#[derive(Default)]
pub struct Blocks {
    places: Vec<u32>,
    data: Vec<u8>,
}
impl Blocks {
    fn add(&mut self, block: &[u8]) {
        self.places.push(self.data.len() as u32);
        self.data.extend(block);
    }
}
/// A file that is written from its beginning on. What is only known later gets its place then.
struct Filling<'a> {
    out: BufWriter<&'a mut dyn Draft>,
    later: Vec<(u64, Vec<u32>)>,
}
impl Filling<'_> {
    /// Leaves room for so many numbers.
    fn room(&mut self, n: usize) -> Result<u64> {
        let at = self.out.stream_position()?;
        self.out.write_all(&vec![0; 4 * n])?;
        Ok(at)
    }
    /// What [`Table`] reads, without all of it ever being in the memory. Answers how many bytes that is.
    fn blocks<const N: usize>(&mut self, n: usize, threads: usize, columns: impl Fn(usize) -> [Vec<u8>; N] + Sync) -> Result<usize> {
        /// So many are made at once.
        const SOME: usize = 1024;
        let (at, mut places, mut end) = (self.room(n)?, Vec::with_capacity(n), 0);
        for from in (0..n).step_by(SOME) {
            for block in in_order(threads, from..(from + SOME).min(n), |b| Some(packed(&columns(b)))).unwrap_or_default() {
                places.push(end as u32);
                end += block.len();
                self.out.write_all(&block)?;
            }
        }
        self.later.push((at, places));
        Ok(4 * n + end)
    }
    fn finish(mut self) -> Result<()> {
        for (at, all) in std::mem::take(&mut self.later) {
            self.out.seek(SeekFrom::Start(at))?;
            all.iter().try_for_each(|n| self.out.write_all(&n.to_le_bytes()))?;
        }
        Ok(self.out.flush()?)
    }
}

/// What origins say of two families when all else is known. The ways through third words lead from "leave" to "leaf", since both have
/// "leaves", and only their origins know better.
#[derive(Default)]
pub struct Turned {
    /// The family of each word, from 1 on. Those of which nothing is stated have none.
    of: Vec<u32>,
    /// How much is stated of each close family, and of the wide one that its words are in.
    sums: Vec<[u8; 2]>,
    /// How much more or less likely two words that third words lead to are akin if their families have nothing in common, by the lesser ones of these. In steps
    /// of the logarithm of the odds.
    apart: Vec<i8>,
    at: Vec<u32>,
    /// For each family those behind it that have something in common with it, and what comes of that, see [`turn`].
    all: Vec<u32>,
    /// What is stated of each word and its relatives in the order of the rows, see [`Origins::said`], and where those of each word begin.
    said: (Vec<u32>, Vec<u8>),
}
/// A family and what comes of it, in one number. There are at most as many families as words.
fn turn(family: u32, by: i8) -> u32 {
    family << 8 | (by as u8).wrapping_add(128) as u32
}
/// Steps for a change by e, and what makes no difference.
const TURN: f32 = 8.0;
const LITTLE: f32 = 0.35;
/// Words that no way as good as this leads to are hardly ever in the list, so nothing has to be known of them but what speaks for them.
const SHOWN: f32 = 0.45;
/// Steps for how much is stated of a family.
const SUMS: usize = 32;
const ROOT: f32 = 6.0;
fn sum(stated: f32) -> u8 {
    (stated.max(0.0).sqrt() * ROOT).round().clamp(1.0, SUMS as f32 - 1.0) as u8
}
fn stated(sum: usize) -> f32 {
    (sum as f32 / ROOT).powi(2)
}
fn steps(by: f32) -> i8 {
    (by * TURN).round().clamp(-120.0, 120.0) as i8
}
fn odds(steps: i8) -> f32 {
    steps as f32 / TURN
}
/// Where it is said what comes of it if two families have nothing in common.
fn apart(a: [u8; 2], b: [u8; 2]) -> usize {
    a[0].min(b[0]) as usize * SUMS + a[1].min(b[1]) as usize
}
impl Turned {
    /// `rows` have to be marked. `trees`: those that weigh the origins of two families.
    pub fn find(t: &Tongue, rows: &Rows, told: Told, trees: &Trees, threads: usize) -> Turned {
        if told.is_empty() {
            return Turned::default();
        }
        let families = Families::both(t, rows, threads);
        let origins = Origins::new(t, told, [&families[0], &families[1]], threads);
        let close = &families[0];
        let said = lists(threads, t.words.len(), || (), |_, w, out| out.extend(rows.all(w as u32).map(|(c, p)| if p >= AKIN { origins.said(w as u32, c) } else { 0 })));
        let first = |f: u32| close.words(f)[0];
        let weigh = |x: &[f32; FAMILIES.len()]| trees.odds(&then(x, origins.books));
        let nothing: Vec<i8> = fill(threads, SUMS * SUMS, |i| {
            let mut x = [0.0; FAMILIES.len()];
            (x[STATED], x[STATED + 1]) = (stated(i / SUMS), stated(i % SUMS));
            steps(weigh(&x))
        });
        let sums = |f: u32| origins.stated(first(f)).map(sum);
        let new = || (Side::default(), Map::<f32>::default(), Map::<usize>::default(), Vec::<(u32, bool)>::new());
        let (at, all) = lists(threads, close.len(), new, |(side, thirds, judged, met), f, out: &mut Vec<u32>| {
            let (f, own) = (f as u32, close.words(f as u32));
            if !origins.knows(first(f)) {
                return;
            }
            // Families that a question about one of the words can lead to.
            thirds.clear();
            judged.clear();
            met.clear();
            for w in own.iter().take(origins::ASKED) {
                rows.all(*w).for_each(|x| *judged.entry(close.of[x.0 as usize] as u64).or_default() += 1);
                met.extend(rows.of(*w).map(|x| (close.of[x.0 as usize], x.1 >= SHOWN)));
                for (m, p) in rows.of(*w).take(ASKED).take_while(|x| x.1 >= LIKELY) {
                    let best = thirds.entry(m as u64).or_default();
                    *best = best.max(p);
                }
            }
            for (m, p) in thirds.iter() {
                // As the file keeps them, some are a little more likely than they were.
                met.extend(rows.of(*m as u32).take_while(|x| p * x.1 >= 0.95 * NEW).map(|x| (close.of[x.0 as usize], p * x.1 >= SHOWN)));
            }
            // The best way to each comes first.
            met.sort_unstable_by_key(|x| (x.0, !x.1));
            met.dedup_by_key(|x| x.0);
            origins.turn(side, first(f));
            let sum = sums(f);
            for (other, shown) in met.iter().filter(|o| o.0 != f && origins.knows(first(o.0))) {
                // What the looks say of two words stands, so nobody asks about families if they have judged each word of the one with each of the other.
                if judged.get(&(*other as u64)).is_some_and(|n| *n == own.len() * close.words(*other).len()) {
                    continue;
                }
                let x = origins.of_families(side, first(*other));
                if x[..STATED].iter().chain(&x[STATED + 2..]).all(|x| *x == 0.0) {
                    continue;
                }
                let (by, none) = (weigh(&x), odds(nothing[apart(sum, sums(*other))]));
                if (by - none).abs() >= LITTLE && (*shown || by >= LITTLE) {
                    out.push(turn(*other, steps(by)));
                }
            }
        });
        // In the order of their first words, and only those that something is stated of.
        let (mut names, mut order) = (vec![0u32; close.len()], Vec::new());
        for f in &close.of {
            if names[*f as usize] == 0 && origins.knows(first(*f)) {
                order.push(*f);
                names[*f as usize] = order.len() as u32;
            }
        }
        // What is stated may be of no word that is here.
        if order.is_empty() {
            return Turned { said, ..Turned::default() };
        }
        // Each pair is put down at the one that comes first. Most were met from both sides.
        let (mut ends, mut pairs) = (vec![0u32; order.len() + 2], vec![0u32; all.len()]);
        let each = |f: &mut dyn FnMut(usize, u32)| {
            for g in &order {
                let own = names[*g as usize];
                for x in &all[at[*g as usize] as usize..at[*g as usize + 1] as usize] {
                    let other = names[(x >> 8) as usize];
                    f(own.min(other) as usize, own.max(other) << 8 | x & 255);
                }
            }
        };
        each(&mut |first, _| ends[first + 1] += 1);
        (0..=order.len()).for_each(|i| ends[i + 1] += ends[i]);
        each(&mut |first, x| {
            pairs[ends[first] as usize] = x;
            ends[first] += 1;
        });
        drop(all);
        let (mut at, mut end, mut from) = (Vec::with_capacity(order.len() + 1), 0, 0);
        at.push(0);
        for to in &ends[1..=order.len()] {
            let to = *to as usize;
            pairs[from..to].sort_unstable();
            for i in from..to {
                if i == from || pairs[i] >> 8 != pairs[end - 1] >> 8 {
                    pairs[end] = pairs[i];
                    end += 1;
                }
            }
            at.push(end as u32);
            from = to;
        }
        pairs.truncate(end);
        pairs.shrink_to_fit();
        Turned { of: close.of.iter().map(|f| names[*f as usize]).collect(), sums: order.iter().map(|f| sums(*f)).collect(), apart: nothing, at, all: pairs, said }
    }
    /// How many families it knows, and how many pairs of them that have something in common.
    pub fn len(&self) -> (usize, usize) {
        (self.sums.len(), self.all.len())
    }
    fn row(&self, family: usize) -> &[u32] {
        &self.all[self.at[family] as usize..self.at[family + 1] as usize]
    }
    /// What is stated of a word and the relatives in its row.
    fn said(&self, w: usize) -> &[u8] {
        if self.said.1.is_empty() { &[] } else { &self.said.1[self.said.0[w] as usize..self.said.0[w + 1] as usize] }
    }
}
/// Where [`FAMILIES`] has how much is stated of them.
const STATED: usize = 7;
/// What these trees get: [`FAMILIES`], and how many dictionaries state origins.
fn then(x: &[f32; FAMILIES.len()], books: f32) -> [f32; FAMILIES.len() + 1] {
    let mut out = [books; FAMILIES.len() + 1];
    out[..x.len()].copy_from_slice(x);
    out
}

/// Writes the file. `rows` have to be marked. `forms`: for each word the one that it is a form of, or [`NONE`], and how forms are made.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
pub fn save(t: &Tongue, rows: &Rows, same: &Same, forms: (&[u32], &[Rule]), (laws, changes): (&Laws, &Changes), goes: &Goes, turned: &Turned, sources: &Sources, threads: usize, out: &mut dyn Draft) -> Result<()> {
    let words = &t.words;
    let l = &t.letters;
    let mut letters = (l.size as u32).to_le_bytes().to_vec();
    let mut codes: Vec<(u16, u8)> = l.codes.iter().map(|(c, n)| (*c, *n)).collect();
    codes.sort_unstable();
    letters.extend((codes.len() as u32).to_le_bytes());
    codes.iter().for_each(|(c, n)| letters.extend(((*c as u32) << 8 | *n as u32).to_le_bytes()));
    l.inside.iter().chain(&l.gap).for_each(|x| letters.extend(x.to_le_bytes()));
    let rules: String = forms.1.iter().map(|r| format!("{}\t{}\n", String::from_utf16_lossy(&r.from), String::from_utf16_lossy(&r.to))).collect();
    let [laws, changes] = [laws.write().into_bytes(), changes.write()].map(|x| packed(&[x]));

    let blocks = words.len().div_ceil(BLOCK);
    let of = |block: usize| block * BLOCK..((block + 1) * BLOCK).min(words.len());
    let (mut table, mut firsts, mut texts) = (Vec::<u8>::with_capacity(8 * blocks), Vec::<u8>::new(), Vec::<u8>::new());
    for some in (0..blocks).map(of) {
        [firsts.len(), texts.len()].iter().for_each(|n| table.extend((*n as u32).to_le_bytes()));
        let mut last = String::from_utf16_lossy(words.get(some.start));
        firsts.extend(last.as_bytes());
        for i in some.clone().skip(1) {
            let now = String::from_utf16_lossy(words.get(i));
            let same = last.bytes().zip(now.bytes()).take_while(|(a, b)| a == b).count();
            texts.extend([same as u8, (now.len() - same) as u8]);
            texts.extend(&now.as_bytes()[same..]);
            last = now;
        }
        for i in some.clone() {
            texts.extend([t.known[i], (t.heard_of(i as u32)[1] * 255.0).round() as u8]);
        }
        for i in some.clone() {
            put_var(&mut texts, forms.0.get(i).filter(|m| **m != NONE).map_or(0, |m| zigzag(*m as i64 - i as i64)));
        }
        let mut last = 0;
        for i in some.clone().take(turned.of.len()) {
            let family = turned.of[i] as i64;
            put_var(&mut texts, if family == 0 { 0 } else { 1 + zigzag(family - last) });
            last = if family == 0 { last } else { family };
        }
        for i in some.filter(|_| !t.roots.is_empty()) {
            let own = t.roots.of(i as u32);
            put_var(&mut texts, own.len() as u32);
            own.iter().for_each(|s| [s.at as u32, s.of as u32, s.books as u32, s.part as u32].iter().for_each(|n| put_var(&mut texts, *n)));
        }
    }
    // Relatives and words of the same meaning take nearly all of the room, so they go straight to the file.
    let mut out = Filling { out: BufWriter::new(out), later: vec![] };
    out.out.write_all(MAGIC)?;
    let head = out.room((HEAD as usize - MAGIC.len()) / 4)?;
    for part in [&letters, rules.as_bytes(), &laws, &changes, &table, &firsts, &texts] {
        out.out.write_all(part)?;
    }
    let kin = out.blocks(blocks, threads, |b| {
        let mut columns = Columns::default();
        for i in of(b) {
            let said = turned.said(i).iter().copied().chain(std::iter::repeat(0));
            let mut row: Vec<((u32, f32, Piece), u8)> = rows.all_marked(i as u32).zip(rows.hints(i as u32).zip(said).map(|(h, s)| h.0 | s << 4)).collect();
            row.sort_unstable_by_key(|r| r.0.0);
            let named = |c: u32| t.stated.get(i as u32, c).is_some_and(|s| s.says(FAMILY));
            // Nobody asks what speaks for a word that was refused.
            let row = row.into_iter().map(|((c, p, piece), hints)| (c, step(p) | if named(c) { NAMED } else { 0 }, [piece.from, piece.n], if p >= AKIN { hints } else { 0 }));
            columns.add(i as u32, &row.collect::<Vec<_>>());
        }
        columns.0
    })?;
    let alike = out.blocks(blocks, threads, |b| {
        let mut columns: [Vec<u8>; 4] = Default::default();
        for i in of(b) {
            let row = same.of(i as u32);
            put_var(&mut columns[0], row.len() as u32);
            for o in row {
                put_var(&mut columns[1], zigzag(o.word as i64 - i as i64));
                columns[2].push(o.languages.min(NAMED - 1) | if o.named { NAMED } else { 0 });
                columns[3].push(o.sense);
            }
        }
        columns
    })?;
    let sums = packed(&[turned.apart.iter().map(|x| *x as u8).chain((0..2).flat_map(|i| turned.sums.iter().map(move |x| x[i]))).collect::<Vec<_>>()]);
    out.out.write_all(&sums)?;
    let families = turned.sums.len();
    let turns = out.blocks(families.div_ceil(BLOCK), threads, |b| {
        let mut columns: [Vec<u8>; 3] = Default::default();
        for f in b * BLOCK..((b + 1) * BLOCK).min(families) {
            put_var(&mut columns[0], turned.row(f).len() as u32);
            let mut last = 0;
            for x in turned.row(f) {
                put_var(&mut columns[1], (x >> 8) - last);
                last = x >> 8;
                columns[2].push(*x as u8);
            }
        }
        columns
    })?;
    out.out.write_all(&packed(&[goes.write()]))?;
    if !sources.is_empty() {
        let mut all = Vec::new();
        for (name, words) in sources {
            put_var(&mut all, name.len() as u32);
            all.extend(name.as_bytes());
            put_var(&mut all, words.len() as u32);
            let mut last = 0;
            for (w, sure) in words {
                put_var(&mut all, w - last);
                all.push(*sure);
                last = *w;
            }
        }
        let all = packed(&[all]);
        out.out.write_all(&all)?;
        out.out.write_all(&(all.len() as u32).to_le_bytes())?;
    }
    let [dicts, voices] = t.size().map(|n| n as usize);
    let signed = (if t.roots.is_empty() { 0 } else { SIGNED } | if sources.is_empty() { 0 } else { SOURCED }) as usize;
    let sizes = [words.len(), dicts, letters.len(), rules.len(), firsts.len(), texts.len(), kin, alike, laws.len(), turns, families, sums.len(), signed, voices, changes.len()];
    out.later.push((head, sizes.map(|n| n as u32).to_vec()));
    out.finish()
}

/// What a block of the texts tells of a word.
#[derive(Clone)]
struct Text {
    word: String,
    /// See [`Tongue::heard_of`].
    heard: [f32; 2],
    /// The word that it is a form of.
    main: Option<u32>,
    /// See [`Turned`].
    family: u32,
    signs: Vec<Sign>,
}
#[derive(Clone, Copy)]
struct Relative {
    word: u32,
    likely: f32,
    /// An article has the one among the relatives of the other.
    named: bool,
    piece: Piece,
    hints: Hints,
}
/// What the trees of a list get of each word: [`WAYS`], [`SIZE`] and [`THIRD`].
pub const WAY: usize = WAYS.len() + SIZE.len() + THIRD.len();
/// A relative of a word: how likely it is, its place in the list, and what that place depends on.
pub struct Near {
    pub word: String,
    pub likely: f32,
    pub place: f32,
    pub x: [f32; 15],
    /// If marks make several words of it, those of the ones that go with the word asked for.
    pub ways: Vec<Marks>,
}
/// A word of the same meaning, see [`Other`](super::same::Other).
#[derive(Debug, PartialEq)]
pub struct Alike {
    pub word: String,
    pub languages: u8,
    pub named: bool,
    pub sense: u8,
    /// See [`Near::ways`].
    pub ways: Vec<Marks>,
}
/// Places in [`Near::x`]: how many dictionaries have the word and how many sources speak of it, each also as the part of
/// the list that has less.
const DC: usize = 2;
const VOICES: usize = 8;
const POP: usize = 10;
const VOP: usize = 11;
/// So much less each further relative of a kind counts in the order.
const AGAIN: f32 = 0.85;
/// From here on a word stands in the list of relatives: one of 40 is a stranger, be its origins written anywhere or not.
pub const SURE: f32 = 0.95;
/// The word is in it ("abfliegen" at "fliegen"), its beginning is ("flieger"), it is in the word, or it has another form of
/// the root ("Flug"). German verbs have dozens of the first kind, and these would fill the front of the list.
fn kind(word: &[u16], other: &[u16]) -> usize {
    let start = word.len().saturating_sub(2).max(3);
    if has(other, word) {
        0
    } else if word.len() > start && has(other, &word[..start]) {
        1
    } else if has(word, other) {
        2
    } else {
        3
    }
}
/// Where the blocks of [`Blocks`] are in the file.
struct Table {
    places: Vec<u32>,
    from: u64,
    to: u64,
}
impl Table {
    fn open(src: &Source, at: u64, to: u64, blocks: u64) -> Result<Table> {
        let places = read_vec(&**src, at, blocks * 4)?.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect();
        Ok(Table { places, from: at + blocks * 4, to })
    }
    fn packed(&self, src: &Source, block: usize) -> Option<Vec<u8>> {
        let from = self.from + self.places[block] as u64;
        let to = self.places.get(block + 1).map_or(self.to, |t| self.from + *t as u64);
        read_vec(&**src, from, to - from).ok()
    }
    /// A block as it is unpacked.
    fn read(&self, src: &Source, block: usize) -> Option<Vec<u8>> {
        unpacked(&self.packed(src, block)?)
    }
}
fn unpacked(packed: &[u8]) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    DeflateDecoder::new(packed).read_to_end(&mut data).ok()?;
    Some(data)
}
/// The rows of a block: the number of its first word, where those of each word end, and all relatives with the steps of how likely each is.
pub struct Part {
    pub first: u32,
    pub ends: Vec<u32>,
    pub all: Vec<(u32, u8)>,
    /// Which piece of the word each relative goes with: where it begins and how long it is.
    pub pieces: Vec<[u8; 2]>,
    /// The [`Hints`] of each.
    pub hints: Vec<u8>,
}
impl Part {
    /// Each word with its relatives and their places among all.
    pub fn rows(&self) -> impl Iterator<Item = (u32, impl Iterator<Item = (usize, &(u32, u8))>)> {
        (0..self.ends.len()).map(|i| {
            let from = if i == 0 { 0 } else { self.ends[i - 1] as usize };
            (self.first + i as u32, self.all[from..self.ends[i] as usize].iter().enumerate().map(move |(j, x)| (from + j, x)))
        })
    }
}
/// What several threads make of a few things, in their order, or nothing if one of them fails.
fn in_order<T: Send>(threads: usize, of: Range<usize>, f: impl Fn(usize) -> Option<T> + Sync) -> Option<Vec<T>> {
    let mut all = gather(share(threads, of.len(), 8, Vec::new, |out, i| out.push((i, f(of.start + i)))));
    all.sort_unstable_by_key(|x| x.0);
    all.into_iter().map(|x| x.1).collect()
}
/// How many things the words of a block have: what comes before those of the one at `at`, its own, and all.
fn counts(rest: &mut &[u8], words: usize, at: usize) -> Option<(usize, usize, usize)> {
    let all: Vec<usize> = (0..words).map(|_| var(rest).map(|n| n as usize)).collect::<Option<_>>()?;
    Some((all[..at].iter().sum(), all[at], all.iter().sum()))
}
/// How often the relatives of relatives are asked for theirs, and from where on it does not matter how likely one is, but how well known: a rare
/// word such as "Schlagwortwolke" leads to few others, and "Schlag" to its whole family.
const ROUNDS: usize = 2;
const KNOWN: f32 = 0.95;
/// Of two words, by how many dictionaries have them and how long they are, the one to be asked first.
fn better(a: (f32, usize), b: (f32, usize)) -> Ordering {
    b.0.total_cmp(&a.0).then(a.1.cmp(&b.1))
}
/// What a question has unpacked already.
struct Unpacked<'a> {
    web: &'a Web,
    texts: Map<Vec<Text>>,
    rows: Map<Vec<u8>>,
    turns: Map<Vec<u8>>,
    /// What origins say of the family that is asked for and others.
    by: Map<f32>,
}
impl<'a> Unpacked<'a> {
    fn new(web: &'a Web) -> Unpacked<'a> {
        Unpacked { web, texts: Map::default(), rows: Map::default(), turns: Map::default(), by: Map::default() }
    }
    fn text(&mut self, w: u32) -> Option<&Text> {
        let block = w as usize / BLOCK;
        let texts = match self.texts.entry(block as u64) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => e.insert(self.web.texts(block)?),
        };
        texts.get(w as usize % BLOCK)
    }
    /// In which part of the dictionaries a word is, and how long it is.
    fn known(&mut self, w: u32) -> Option<(f32, usize)> {
        self.text(w).map(|t| (t.heard[0], t.word.chars().count()))
    }
    fn row(&mut self, w: u32) -> Option<Vec<Relative>> {
        let block = w as usize / BLOCK;
        let data = match self.rows.entry(block as u64) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => e.insert(self.web.rows(block)?),
        };
        self.web.row(data, w)
    }
    /// `own` has to be the same family each time.
    fn turned(&mut self, own: u32, other: u32) -> Option<f32> {
        Some(match self.by.entry(other as u64) {
            Entry::Occupied(e) => *e.get(),
            Entry::Vacant(e) => *e.insert(self.web.turned(own, other, &mut self.turns)?),
        })
    }
}
/// Such a file. What finds the blocks is kept in memory.
pub struct Web {
    src: Source,
    words: usize,
    /// How large the collection is, see [`Tongue::size`].
    pub size: [f32; SIZE.len()],
    letters: Letters,
    /// What goes and what comes instead in forms.
    rules: Vec<(String, String)>,
    laws: Laws,
    /// Where they are.
    changes: (u64, u64),
    table: Vec<(u32, u32)>,
    firsts: Vec<u8>,
    texts: (u64, u64),
    kin: Table,
    alike: Table,
    turns: Table,
    /// Those of [`Turned`].
    sums: Vec<[u8; 2]>,
    apart: Vec<i8>,
    signed: bool,
    /// Which of these was done: [`BY_LANGUAGES`] and [`BY_FAMILIES`].
    pub by: u32,
    /// How many bytes its [`Sources`] take at the end.
    sourced: u64,
    twins: Goes,
    /// How many blocks of rows and of texts were read so far.
    pub read: Mutex<[usize; 2]>,
}
impl Web {
    pub fn open(src: Source) -> Result<Web> {
        let head = read_vec(&*src, 0, HEAD)?;
        let num = |d: &[u8]| u32::from_le_bytes(d[..4].try_into().unwrap());
        if &head[..8] != MAGIC {
            return bad("the web has another version");
        }
        let [words, dicts, letters, rules, firsts, texts, rows, same, laws_len, turns, families, sums_len, signed, voices, changes_len] = std::array::from_fn(|i| num(&head[8 + 4 * i..]));
        let l = read_vec(&*src, HEAD, letters as u64)?;
        let l: Vec<&[u8]> = l.chunks_exact(4).collect();
        let (size, codes) = (num(l[0]) as usize, num(l[1]) as usize);
        let scores: Vec<f32> = l[2 + codes..].iter().map(|b| f32::from_bits(num(b))).collect();
        if scores.len() != size * size + size {
            return bad("the web has no letters");
        }
        let codes = l[2..2 + codes].iter().map(|b| num(b)).map(|c| ((c >> 8) as u16, c as u8)).collect();
        let kept = Letters::kept(size, codes, scores[..size * size].to_vec(), scores[size * size..].to_vec());
        let blocks = (words as usize).div_ceil(BLOCK) as u64;
        let mut at = HEAD + letters as u64;
        let lines = read_vec(&*src, at, rules as u64)?;
        let rules = String::from_utf8_lossy(&lines).lines().filter_map(|l| l.split_once('\t')).map(|(a, b)| (a.to_string(), b.to_string())).collect();
        at += lines.len() as u64;
        let mut told = String::new();
        DeflateDecoder::new(&read_vec(&*src, at, laws_len as u64)?[..]).read_to_string(&mut told)?;
        let Some(laws) = Laws::read(&told) else { return bad("the web has no laws") };
        at += laws_len as u64;
        let changes = (at, changes_len as u64);
        at += changes.1;
        let table = read_vec(&*src, at, blocks * 8)?.chunks_exact(8).map(|c| (num(c), num(&c[4..]))).collect();
        at += blocks * 8;
        let firsts = read_vec(&*src, at, firsts as u64)?;
        at += firsts.len() as u64;
        let texts = (at, at + texts as u64);
        let kin = Table::open(&src, texts.1, texts.1 + rows as u64, blocks)?;
        let alike = Table::open(&src, kin.to, kin.to + same as u64, blocks)?;
        let (mut told, families) = (Vec::new(), families as usize);
        DeflateDecoder::new(&read_vec(&*src, alike.to, sums_len as u64)?[..]).read_to_end(&mut told)?;
        let apart = if families > 0 { SUMS * SUMS } else { 0 };
        if told.len() != 2 * families + apart {
            return bad("the web has no origins");
        }
        let (apart, sums) = told.split_at(apart);
        let (apart, (close, wide)) = (apart.iter().map(|x| *x as i8).collect(), sums.split_at(families));
        let sums = close.iter().zip(wide).map(|(a, b)| [*a, *b]).collect();
        let at = alike.to + sums_len as u64;
        let turns = Table::open(&src, at, at + turns as u64, (families as u64).div_ceil(BLOCK as u64))?;
        let sourced = if signed & SOURCED != 0 { num(&read_vec(&*src, src.len() - 4, 4)?) as u64 + 4 } else { 0 };
        let Some(goes) = (src.len() - turns.to).checked_sub(sourced) else { return bad("the web is cut") };
        let mut data = Vec::new();
        DeflateDecoder::new(&read_vec(&*src, turns.to, goes)?[..]).read_to_end(&mut data)?;
        let Some(twins) = Goes::read(&data) else { return bad("the web is cut") };
        Ok(Web { src, words: words as usize, size: [dicts, voices].map(|n| n as f32), letters: kept, rules, laws, changes, table, firsts, texts, kin, alike, turns, sums, apart, signed: signed & SIGNED != 0, by: signed & (BY_LANGUAGES | BY_FAMILIES), sourced, twins, read: Mutex::default() })
    }
    fn first(&self, block: usize) -> &[u8] {
        let to = self.table.get(block + 1).map_or(self.firsts.len(), |t| t.0 as usize);
        &self.firsts[self.table[block].0 as usize..to]
    }
    fn count(&self, block: usize) -> usize {
        BLOCK.min(self.words - block * BLOCK)
    }
    fn texts(&self, block: usize) -> Option<Vec<Text>> {
        self.read.lock().unwrap()[1] += 1;
        let from = self.texts.0 + self.table[block].1 as u64;
        let to = self.table.get(block + 1).map_or(self.texts.1, |t| self.texts.0 + t.1 as u64);
        let data = read_vec(&*self.src, from, to - from).ok()?;
        let mut words = vec![self.first(block).to_vec()];
        let mut rest = &data[..];
        while words.len() < self.count(block) {
            let [same, more, tail @ ..] = rest else { return None };
            let (own, tail) = tail.split_at_checked(*more as usize)?;
            let word = [words.last()?.get(..*same as usize)?, own].concat();
            words.push(word);
            rest = tail;
        }
        let (heard, mut rest) = rest.split_at_checked(2 * words.len())?;
        let mut all: Vec<Text> = words.into_iter().zip(heard.chunks_exact(2)).enumerate().map(|(i, (w, x))| {
            let main = Some(var(&mut rest)?).filter(|m| *m != 0).map(|m| ((block * BLOCK + i) as i64 + back(m)) as u32);
            Some(Text { word: String::from_utf8(w).ok()?, heard: [x[0] as f32 / self.size[0], x[1] as f32 / 255.0], main, family: 0, signs: vec![] })
        }).collect::<Option<_>>()?;
        let mut last = 0;
        for t in all.iter_mut().filter(|_| !self.sums.is_empty()) {
            if let Some(n) = var(&mut rest)?.checked_sub(1) {
                last += back(n);
                t.family = last as u32;
            }
        }
        for t in all.iter_mut().filter(|_| self.signed) {
            t.signs = (0..var(&mut rest)?).map(|_| Some(Sign { at: var(&mut rest)? as u8, of: var(&mut rest)? as u16, books: var(&mut rest)? as u16, part: var(&mut rest)? as u8 })).collect::<Option<_>>()?;
        }
        Some(all)
    }
    /// A block of the rows as it is unpacked.
    fn rows(&self, block: usize) -> Option<Vec<u8>> {
        self.read.lock().unwrap()[0] += 1;
        self.kin.read(&self.src, block)
    }
    /// The row of a word out of its block, by the numbers of the words.
    fn row(&self, data: &[u8], w: u32) -> Option<Vec<Relative>> {
        let mut rest = data;
        let (before, own, all) = counts(&mut rest, self.count(w as usize / BLOCK), w as usize % BLOCK)?;
        skip(&mut rest, before)?;
        let bytes = data.get(data.len().checked_sub(4 * all)?..)?;
        let mut last = None;
        (before..before + own).map(|i| {
            let n = var(&mut rest)?;
            let word = last.map_or_else(|| (w as i64 + back(n)) as u32, |l: u32| l + n + 1);
            last = Some(word);
            Some(Relative { word, likely: likely(bytes[i] & !NAMED), named: bytes[i] & NAMED != 0, piece: Piece { from: bytes[all + i], n: bytes[2 * all + i] }, hints: Hints(bytes[3 * all + i]) })
        }).collect()
    }
    /// What origins change for the words of two families: so much is added to the logarithm of the odds. `read`: blocks that are unpacked.
    fn turned(&self, a: u32, b: u32, read: &mut Map<Vec<u8>>) -> Option<f32> {
        let (a, b) = (a.min(b), a.max(b));
        let Some(f) = (a as usize).checked_sub(1).filter(|_| a != b) else { return Some(0.0) };
        let block = match read.entry((f / BLOCK) as u64) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => e.insert(self.turns.read(&self.src, f / BLOCK)?),
        };
        let mut rest = &block[..];
        let (before, own, all) = counts(&mut rest, BLOCK.min(self.sums.len() - f / BLOCK * BLOCK), f % BLOCK)?;
        skip(&mut rest, before)?;
        let mut last = 0;
        for i in before..before + own {
            last += var(&mut rest)?;
            if last >= b {
                let Some(bytes) = block.get(block.len().checked_sub(all)?..).filter(|_| last == b) else { break };
                return Some(odds(bytes[i].wrapping_sub(128) as i8));
            }
        }
        // They have nothing in common.
        let sums = |f: u32| self.sums.get(f as usize - 1).copied();
        Some(odds(*self.apart.get(apart(sums(a)?, sums(b)?))?))
    }
    /// The number of a folded word.
    fn find(&self, word: &str) -> Option<u32> {
        let (mut from, mut to) = (0, self.table.len());
        while from < to {
            let mid = (from + to) / 2;
            // In the order of their letters as the lists have it.
            if std::str::from_utf8(self.first(mid)).ok()?.encode_utf16().le(word.encode_utf16()) { from = mid + 1 } else { to = mid }
        }
        let block = from.checked_sub(1)?;
        Some((block * BLOCK + self.texts(block)?.iter().position(|t| t.word == word)?) as u32)
    }
    /// Whether a folded word is one of its words.
    pub fn knows(&self, word: &str) -> bool {
        self.find(word).is_some()
    }
    /// The number that [`Web::kin`] and [`Web::between`] want: that of the word itself, or of the one that it is a form of.
    pub fn number(&self, word: &str) -> Option<u32> {
        let w = self.find(word).or_else(|| self.main_of(word))?;
        Some(self.text_of(w)?.main.unwrap_or(w))
    }
    fn text_of(&self, w: u32) -> Option<Text> {
        self.texts(w as usize / BLOCK)?.into_iter().nth(w as usize % BLOCK)
    }
    pub fn word(&self, w: u32) -> Option<String> {
        Some(self.text_of(w)?.word)
    }
    /// Whether the dictionaries have a word as a form of another one.
    pub fn is_form(&self, word: &str) -> bool {
        self.find(word).and_then(|w| self.text_of(w)?.main).is_some()
    }
    /// How many dictionaries have a word.
    pub fn books(&self, w: u32) -> Option<usize> {
        Some((self.text_of(w)?.heard[0] * self.size[0]).round() as usize)
    }
    /// What the looks have laid beside a word, by their numbers, and how likely each is akin.
    pub fn kin(&self, w: u32) -> Option<Vec<(u32, f32)>> {
        Some(self.row(&self.rows(w as usize / BLOCK)?, w)?.into_iter().map(|r| (r.word, r.likely)).collect())
    }
    /// The same with what dictionaries state of the two words, see [`Hints::said`].
    pub fn kin_said(&self, w: u32) -> Option<Vec<(u32, f32, [f32; 2])>> {
        Some(self.row(&self.rows(w as usize / BLOCK)?, w)?.into_iter().map(|r| (r.word, r.likely, r.hints.said())).collect())
    }
    /// Of some words: how many dictionaries have each and how many sources speak of it, and those of the others that are akin to it, by their places. A form is
    /// akin to what its word is akin to, and to that one itself.
    pub fn among(&self, words: &[String]) -> Vec<Option<([f32; 2], Vec<(usize, f32)>)>> {
        let all: Vec<Option<(u32, [f32; 2], bool)>> = words.iter().map(|word| {
            let w = self.number(word)?;
            let own = self.find(word);
            Some((w, own.and_then(|o| self.text_of(o)).map_or([0.0; 2], |t| t.heard), own == Some(w)))
        }).collect();
        let at: HashMap<u32, usize> = all.iter().enumerate().filter_map(|(i, w)| w.filter(|w| w.2).map(|w| (w.0, i))).collect();
        all.iter().map(|w| {
            let (w, heard, itself) = (*w)?;
            let word = (!itself).then(|| Some((*at.get(&w)?, likely(super::shared::SURE)))).flatten();
            Some((heard, self.kin(w)?.into_iter().filter(|k| k.1 >= AKIN).filter_map(|(c, p)| Some((*at.get(&c)?, p))).chain(word).collect()))
        }).collect()
    }
    /// How many words there are.
    pub fn len(&self) -> usize {
        self.words
    }
    pub fn is_empty(&self) -> bool {
        self.words == 0
    }
    /// How large the file is.
    pub fn bytes(&self) -> u64 {
        self.src.len()
    }
    /// All words, in their order.
    pub fn words(&self, threads: usize) -> Option<Words> {
        let parts = in_order(threads, 0..self.blocks(), |b| {
            let mut own = Words::default();
            self.texts(b)?.iter().for_each(|t| _ = own.push(&t.word.encode_utf16().collect::<Vec<_>>()));
            Some(own)
        })?;
        let mut all = Words::default();
        parts.iter().for_each(|p| all.append(p));
        Some(all)
    }
    /// For each of its words the one that it is a form of, or itself.
    pub fn mains(&self, threads: usize) -> Option<Vec<u32>> {
        let all = in_order(threads, 0..self.blocks(), |b| Some(self.texts(b)?.iter().zip((b * BLOCK) as u32..).map(|(t, w)| t.main.unwrap_or(w)).collect::<Vec<_>>()))?;
        Some(all.concat())
    }
    /// How many dictionaries have each of its words.
    pub fn known(&self, threads: usize) -> Option<Vec<u8>> {
        Some(self.sizes(threads)?.into_iter().map(|s| s[0]).collect())
    }
    /// The same, and how many letters each word has.
    pub fn sizes(&self, threads: usize) -> Option<Vec<[u8; 2]>> {
        let size = |t: &Text| [(t.heard[0] * self.size[0]).round() as u8, t.word.encode_utf16().count().min(255) as u8];
        Some(in_order(threads, 0..self.blocks(), |b| Some(self.texts(b)?.iter().map(size).collect::<Vec<_>>()))?.concat())
    }
    /// How many blocks its rows are in.
    pub fn blocks(&self) -> usize {
        self.table.len()
    }
    /// Something of the rows of each block, in their order.
    pub fn parts<T: Send>(&self, threads: usize, f: impl Fn(Part) -> T + Sync) -> Option<Vec<T>> {
        self.some_parts(0..self.blocks(), threads, f)
    }
    /// The same of some blocks.
    pub fn some_parts<T: Send>(&self, blocks: Range<usize>, threads: usize, f: impl Fn(Part) -> T + Sync) -> Option<Vec<T>> {
        in_order(threads, blocks, |b| Some(f(self.part(&self.rows(b)?, b)?)))
    }
    /// How many relatives all of its words have together.
    pub fn pairs(&self, threads: usize) -> Option<usize> {
        // Each block begins with how many each of its words has, and the rest need not be unpacked.
        let many = in_order(threads, 0..self.blocks(), |b| {
            let mut head = Vec::with_capacity(5 * BLOCK);
            DeflateDecoder::new(&self.kin.packed(&self.src, b)?[..]).take(5 * BLOCK as u64).read_to_end(&mut head).ok()?;
            Some(counts(&mut &head[..], self.count(b), 0)?.2)
        })?;
        Some(many.iter().sum())
    }
    /// All rows of an unpacked block.
    fn part(&self, data: &[u8], block: usize) -> Option<Part> {
        let (mut rest, words) = (data, self.count(block));
        let mut part = Part { first: (block * BLOCK) as u32, ends: Vec::with_capacity(words), all: vec![], pieces: vec![], hints: vec![] };
        let mut all = 0;
        for _ in 0..words {
            all += var(&mut rest)?;
            part.ends.push(all);
        }
        part.all.reserve_exact(all as usize);
        let steps = data.get(data.len().checked_sub(4 * all as usize)?..)?;
        for (i, end) in part.ends.iter().enumerate() {
            let mut last = None;
            while part.all.len() < *end as usize {
                let n = var(&mut rest)?;
                let word = last.map_or_else(|| ((part.first as usize + i) as i64 + back(n)) as u32, |l: u32| l + n + 1);
                last = Some(word);
                part.all.push((word, steps[part.all.len()] & !NAMED));
            }
        }
        let n = all as usize;
        part.pieces = (0..n).map(|i| [steps[n + i], steps[2 * n + i]]).collect();
        part.hints = steps[3 * n..4 * n].to_vec();
        Some(part)
    }
    /// Some blocks of the rows once more, with something else as how likely two words are akin, and without those that `f` has nothing for. `start`: what each
    /// thread needs for `f`. `last`: nothing is done with them after this, so a word that was refused needs no piece any more.
    /// `more`: puts down others that are laid beside a word, in their order.
    pub fn again<S: Send>(&self, blocks: Range<usize>, threads: usize, last: bool, more: impl Fn(u32, &mut Vec<u32>) + Sync, start: impl Fn() -> S + Sync, f: impl Fn(&mut S, u32, u32, f32, Hints) -> Option<f32> + Sync) -> Option<Blocks> {
        let done = share(threads, blocks.len(), 8, || (start(), Vec::new()), |(own, out), i| {
            let b = blocks.start + i;
            out.push((b, self.block_again(b, last, &more, &mut |w, c, p, h| f(own, w, c, p, h))));
        });
        let mut all: Vec<(usize, Option<Vec<u8>>)> = gather(done.into_iter().map(|d| d.1).collect());
        all.sort_unstable_by_key(|x| x.0);
        let mut out = Blocks::default();
        for (_, block) in all {
            out.add(&block?);
        }
        // No more room than they need, all of them wait for the last one.
        out.data.shrink_to_fit();
        Some(out)
    }
    fn block_again(&self, block: usize, last: bool, more: &dyn Fn(u32, &mut Vec<u32>), f: &mut dyn FnMut(u32, u32, f32, Hints) -> Option<f32>) -> Option<Vec<u8>> {
        let before = self.kin.packed(&self.src, block)?;
        let data = unpacked(&before)?;
        let part = self.part(&data, block)?;
        let named = &data[data.len() - 4 * part.all.len()..];
        let (mut columns, mut new, mut others) = (Columns::default(), Vec::new(), Vec::new());
        for (w, row) in part.rows() {
            new.clear();
            more(w, &mut others);
            for (i, (c, s)) in row {
                let Some(p) = f(w, *c, likely(*s), Hints(part.hints[i])) else { continue };
                let piece = if last && p < AKIN { [0; 2] } else { part.pieces[i] };
                new.push((*c, named[i] & NAMED | step(p), piece, part.hints[i]));
            }
            // Nobody has to remember that these were refused: nothing else has brought them together.
            let own = new.len();
            for c in &others {
                if new[..own].binary_search_by_key(c, |x| x.0).is_err() {
                    new.extend(f(w, *c, UNSEEN, Hints::default()).filter(|p| *p >= AKIN).map(|p| (*c, step(p), [0; 2], 0)));
                }
            }
            if new.len() > own {
                new.sort_unstable_by_key(|x| x.0);
            }
            columns.add(w, &new);
        }
        Some(if columns.0.concat() == data { before } else { packed(&columns.0) })
    }
    /// The file once more with these rows, all of them. `by`: what was done with them.
    pub fn with(&self, rows: Vec<Blocks>, by: u32) -> Result<Vec<u8>> {
        // Other languages are asked once, and nobody else needs to know what they were asked with.
        let end = self.src.len() - if by & BY_LANGUAGES != 0 { self.sourced } else { 0 };
        let table = self.kin.from - 4 * self.blocks() as u64;
        let len = 4 * self.blocks() + rows.iter().map(|b| b.data.len()).sum::<usize>();
        let mut out = Vec::with_capacity(self.src.len() as usize - (self.kin.to - table) as usize + len);
        out.extend(read_vec(&*self.src, 0, table)?);
        let mut put = |place: usize, n: u32| out[8 + 4 * place..12 + 4 * place].copy_from_slice(&n.to_le_bytes());
        put(ROWS, len as u32);
        put(FLAGS, self.signed as u32 * SIGNED | if self.sourced > 0 && end == self.src.len() { SOURCED } else { 0 } | by);
        let mut before = 0;
        for b in &rows {
            b.places.iter().for_each(|x| out.extend((before + x).to_le_bytes()));
            before += b.data.len() as u32;
        }
        rows.into_iter().for_each(|b| out.extend(b.data));
        out.extend(read_vec(&*self.src, self.kin.to, end - self.kin.to)?);
        Ok(out)
    }
    /// What its words come from, if other languages are still to be asked.
    pub fn sources(&self) -> Option<Sources> {
        let mut data = Vec::new();
        if self.sourced > 0 {
            DeflateDecoder::new(&read_vec(&*self.src, self.src.len() - self.sourced, self.sourced - 4).ok()?[..]).read_to_end(&mut data).ok()?;
        }
        let (mut rest, mut all) = (&data[..], Vec::new());
        while !rest.is_empty() {
            let n = var(&mut rest)? as usize;
            let (name, tail) = rest.split_at_checked(n)?;
            rest = tail;
            let mut last = 0;
            let words = (0..var(&mut rest)?).map(|_| {
                last += var(&mut rest)?;
                let (sure, tail) = rest.split_first()?;
                rest = tail;
                Some((last, *sure))
            });
            let words = words.collect::<Option<Vec<_>>>()?;
            all.push((String::from_utf8(name.to_vec()).ok()?, words));
        }
        Some(all)
    }
    /// What stands between words that are surely akin.
    pub fn changes(&self) -> Option<Changes> {
        let mut data = Vec::new();
        DeflateDecoder::new(&read_vec(&*self.src, self.changes.0, self.changes.1).ok()?[..]).read_to_end(&mut data).ok()?;
        Changes::read(&data)
    }
    /// The best third word, of a few, that both words are akin to.
    pub fn between(&self, one: u32, other: u32) -> Option<String> {
        /// Of so many that are nearly as good the most common one says more to a reader: "écrire", not "écriturier".
        const FEW: usize = 12;
        const AS_GOOD: f32 = 0.85;
        let (x, y) = (self.kin(one)?, self.kin(other)?);
        let theirs: HashMap<u32, f32> = y.into_iter().collect();
        let mut all: Vec<(u32, f32)> = x.iter().filter_map(|(c, p)| Some((*c, p * theirs.get(c)?))).filter(|x| x.1 >= NEW).collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        let best = all.first()?.1;
        let texts = all.into_iter().take(FEW).take_while(|c| c.1 >= AS_GOOD * best).filter_map(|(c, _)| self.text_of(c));
        Some(texts.max_by(|a, b| a.heard[0].total_cmp(&b.heard[0]))?.word)
    }
    /// What changes between the roots of two words, where other roots show it too.
    pub fn like(&self, one: &str, other: &str) -> Vec<Like> {
        let [x, y] = [one, other].map(|w| w.encode_utf16().collect::<Vec<u16>>());
        self.laws.like(&self.laws.take(&x), &self.laws.take(&y), |w| w.len() >= SHORT && self.knows(&String::from_utf16_lossy(w)))
    }
    /// The word that this one is a form of, by the rule with the most words behind it.
    fn main_of(&self, form: &str) -> Option<u32> {
        self.rules.iter().find_map(|(from, to)| {
            let stem = form.strip_suffix(&to[..])?;
            (stem.chars().count() + from.chars().count() >= SHORT).then(|| self.find(&[stem, &from[..]].concat()))?
        })
    }
    fn code(&self, word: &str) -> Vec<u8> {
        word.encode_utf16().map(|c| self.letters.codes.get(&c).copied().unwrap_or(0)).collect()
    }
    /// Which of the ways to write another word go with this one as it is written, a bit for each: none if that goes with
    /// the twin of this one, and all if there is nothing to tell. `marks`: those of this word, if they matter.
    fn goes(&self, w: u32, marks: Option<Marks>, c: u32) -> u8 {
        match (self.twins.get(w), self.twins.get(c)) {
            (Some(own), _) => own.with(marks.and_then(|m| own.marks.iter().position(|x| *x == m)), c),
            (None, Some(other)) => other.from(w),
            _ => 15,
        }
    }
    /// The marks of those ways, where there are several.
    fn ways(&self, c: u32, goes: u8) -> Vec<Marks> {
        self.twins.get(c).map_or(vec![], |of| of.marks.iter().enumerate().filter(|(i, _)| goes >> i & 1 != 0).map(|m| *m.1).collect())
    }
    /// Words of the same meaning as a folded one, the best first. `marks`: how it is written, if that matters.
    pub fn same(&self, word: &str, marks: Option<Marks>) -> Option<Vec<Alike>> {
        let w = self.number(word)?;
        let data = self.alike.read(&self.src, w as usize / BLOCK)?;
        let mut rest = &data[..];
        let (before, own, all) = counts(&mut rest, self.count(w as usize / BLOCK), w as usize % BLOCK)?;
        skip(&mut rest, before)?;
        let bytes = data.get(data.len().checked_sub(2 * all)?..)?;
        let ids: Vec<u32> = (0..own).map(|_| Some((w as i64 + back(var(&mut rest)?)) as u32)).collect::<Option<_>>()?;
        let mut blocks: HashMap<usize, Vec<Text>> = HashMap::new();
        let mut out = Vec::with_capacity(own);
        for (i, c) in ids.iter().enumerate() {
            let block = *c as usize / BLOCK;
            if !blocks.contains_key(&block) {
                blocks.insert(block, self.texts(block)?);
            }
            let text = blocks[&block].get(*c as usize % BLOCK)?;
            // Its word says as much as a form.
            let goes = self.goes(w, marks, *c);
            if goes != 0 && text.main.is_none_or(|m| m != w && !ids.contains(&m)) {
                let (languages, sense) = (bytes[before + i], bytes[all + before + i]);
                out.push(Alike { word: text.word.clone(), languages: languages & (NAMED - 1), named: languages & NAMED != 0, sense, ways: self.ways(*c, goes) });
            }
        }
        Some(out)
    }
    /// Relatives of a folded word in their order. `marks`: how it is written, if that matters, `two`: the trees of the second
    /// look, `three`: those of the order.
    pub fn near(&self, word: &str, marks: Option<Marks>, two: &Trees, three: Option<&Trees>, least: f32) -> Option<Vec<Near>> {
        self.near_told(word, marks, two, three, least, &mut |_, _, _, _| {})
    }
    /// The same, and `told` hears of each word that only third words lead to what the trees get, what origins add to their odds, and through which word the
    /// best way leads.
    pub fn near_told(&self, word: &str, marks: Option<Marks>, two: &Trees, three: Option<&Trees>, least: f32, told: &mut dyn FnMut(&str, &[f32; WAY], f32, &str)) -> Option<Vec<Near>> {
        let w = self.number(word)?;
        let mut open = Unpacked::new(self);
        let own = open.text(w)?.clone();
        // A form has the relatives of its word, and that one before all of them.
        let main = (own.word != word).then(|| Near { word: own.word.clone(), place: 1.0, likely: likely(super::shared::SURE), x: Default::default(), ways: self.ways(w, !0) });
        let marks = marks.filter(|_| main.is_none());
        let (word, x): (_, Vec<u16>) = (&own.word[..], own.word.encode_utf16().collect());
        let (code, taken) = (self.code(word), self.laws.take(&x));
        let row = open.row(w)?.into_iter().filter(|r| self.goes(w, marks, r.word) != 0);
        let mut row: Vec<(Relative, (f32, usize))> = row.map(|r| Some((r, open.known(r.word)?))).collect::<Option<_>>()?;
        let sure = likely(step(KNOWN));
        row.sort_unstable_by(|(a, x), (b, y)| b.likely.min(sure).total_cmp(&a.likely.min(sure)).then_with(|| better(*x, *y)).then(b.likely.total_cmp(&a.likely)).then(a.word.cmp(&b.word)));
        let mut next: Vec<(u32, f32)> = row.iter().take(ASKED).map(|r| (r.0.word, r.0.likely)).take_while(|r| r.1 >= LIKELY).collect();
        let row: Map<Relative> = row.into_iter().map(|(r, _)| (r.word as u64, r)).collect();
        // With the pieces of each third word.
        let (mut thirds, mut ways) = (Map::<(Vec<u16>, Vec<Morph>)>::default(), Map::<Ways>::default());
        let guard = |p: f32, y: &[u16], other: &Text| signs::guard(p, (&x, &own.signs), (y, &other.signs));
        // How likely a word is, and, if no look has laid it beside this one, what the trees get of it and what origins add to their odds.
        let judge = |open: &mut Unpacked, thirds: &Map<(Vec<u16>, Vec<Morph>)>, c: u32, e: &Ways| {
            let other = open.text(c)?;
            let (family, y): (_, Vec<u16>) = (other.family, other.word.encode_utf16().collect());
            // What the looks say stands: they knew more of the two than a question does.
            if let Some(r) = row.get(&(c as u64)) {
                return Some((guard(r.likely, &y, other), None));
            }
            let by = open.turned(own.family, family)?;
            let third = thirds.get(&(e.by as u64)).filter(|_| e.best() > 0.0);
            let inside = third.map_or(0, |(t, _)| has(&x, t) as u8 + has(&y, t) as u8);
            let mut way = [0.0; WAY];
            let (ways, rest) = way.split_at_mut(WAYS.len());
            ways.copy_from_slice(&e.numbers(UNSEEN, inside, Hints::default(), &taken, &self.laws.take(&y), &self.laws));
            rest[..SIZE.len()].copy_from_slice(&self.size);
            rest[SIZE.len()..].copy_from_slice(&third.map_or([0.0; THIRD.len()], |t| e.third(&t.1)));
            let odds = two.odds(&way) + by;
            Some((guard(1.0 / (1.0 + (-odds).exp()), &y, open.text(c)?), Some((way, by))))
        };
        for round in 1.. {
            for (m, p) in &next {
                let third = open.text(*m)?.word.clone();
                let theirs = open.row(*m)?;
                let mine = theirs.iter().find(|r| r.word == w && r.likely >= AKIN).map_or_else(|| self.letters.piece(&self.code(&third), &code), |r| r.piece);
                // What goes with its twin alone is no way on.
                let (goes, twins) = (self.goes(w, marks, *m), self.twins.get(*m));
                let on = |c: u32| twins.is_none_or(|of| (0..4).any(|i| goes >> i & 1 != 0 && of.with(Some(i), c) != 0));
                for c in theirs.iter().filter(|c| c.likely >= AKIN && c.word != w && on(c.word)) {
                    ways.entry(c.word as u64).or_default().add(p * c.likely, *m, [mine, c.piece]);
                }
                let third: Vec<u16> = third.encode_utf16().collect();
                let morphs = self.laws.morphs(&third);
                thirds.insert(*m as u64, (third, morphs));
            }
            if round == ROUNDS {
                break;
            }
            // The best known ones of the family that these have led to are asked as well.
            let there = row.values().filter(|r| r.likely >= KNOWN).map(|r| r.word).chain(ways.iter().filter(|(c, e)| e.best >= NEW && !row.contains_key(c)).map(|c| *c.0 as u32));
            let there = there.filter(|c| !thirds.contains_key(&(*c as u64)) && self.goes(w, marks, *c) != 0);
            let mut there: Vec<(u32, (f32, usize))> = there.map(|c| Some((c, open.known(c)?))).collect::<Option<_>>()?;
            there.sort_unstable_by(|a, b| better(a.1, b.1).then(a.0.cmp(&b.0)));
            next.clear();
            for (c, _) in there {
                let p = judge(&mut open, &thirds, c, &ways.get(&(c as u64)).copied().unwrap_or_default())?.0;
                if p >= KNOWN {
                    next.push((c, p));
                    if next.len() == ASKED {
                        break;
                    }
                }
            }
        }
        for c in row.keys() {
            ways.entry(*c).or_default();
        }
        let mut out = Vec::new();
        for (c, e) in ways.iter().filter(|(c, e)| e.best >= NEW || row.contains_key(c)).map(|(c, e)| (*c as u32, e)) {
            let goes = self.goes(w, marks, c);
            if goes == 0 {
                continue;
            }
            let (p, new) = judge(&mut open, &thirds, c, e)?;
            if let Some((way, by)) = new {
                let through = open.text(e.by)?.word.clone();
                told(&open.text(c)?.word, &way, by, &through);
            }
            if p >= least {
                let other = open.text(c)?;
                let y: Vec<u16> = other.word.encode_utf16().collect();
                let (kind, s) = (kind(&x, &y), shape(&x, &y, own.heard, other.heard));
                let (before, named, hints) = row.get(&(c as u64)).map_or((UNSEEN, false, Hints::default()), |r| (r.likely, r.named, r.hints));
                let [voice, rule] = hints.numbers();
                let x = [p, before, s[0], s[1], s[2], s[3], s[4], s[5], s[6], ((s[0] + 0.005) / (s[1] + 0.005)).ln(), 0.0, 0.0, named as u8 as f32, voice, rule];
                out.push((kind, Near { word: other.word.clone(), place: p, likely: p, x, ways: self.ways(c, goes) }));
            }
        }
        // How common a word is says something beside its neighbours only: collections are of all sizes.
        for (from, to) in [(DC, POP), (VOICES, VOP)] {
            let mut all: Vec<f32> = out.iter().map(|r| r.1.x[from]).collect();
            all.sort_unstable_by(f32::total_cmp);
            for (_, r) in &mut out {
                let v = r.x[from];
                r.x[to] = (all.partition_point(|x| *x < v) + all.partition_point(|x| *x <= v)) as f32 / (2 * all.len()) as f32;
            }
        }
        if let Some(m) = three {
            // What the editors would name, but a word that may be a stranger is worse than one that is missed.
            out.iter_mut().for_each(|(_, r)| r.place = m.part(&r.x) * r.likely.powi(4));
        }
        let by_place = |a: &(usize, Near), b: &(usize, Near)| b.1.place.total_cmp(&a.1.place).then(a.1.word.cmp(&b.1.word));
        out.sort_by(by_place);
        let mut many = [0i32; 4];
        for (kind, r) in &mut out {
            r.place *= AGAIN.powi(many[*kind].min(30));
            many[*kind] += 1;
        }
        out.sort_by(by_place);
        Some(main.into_iter().chain(out.into_iter().map(|r| r.1)).collect())
    }
}

/// A web of these words, which are in their order, with so much belief in these pairs.
#[cfg(test)]
pub(crate) fn small(names: &[&str], pairs: &[(&str, &str, f32)]) -> Web {
    small_known(&names.iter().map(|w| (*w, 1)).collect::<Vec<_>>(), pairs)
}
/// The same where so many dictionaries have each word.
#[cfg(test)]
pub(super) fn small_known(names: &[(&str, u8)], pairs: &[(&str, &str, f32)]) -> Web {
    small_said(names, pairs, 0)
}
/// The same with what dictionaries state of each two of them, see [`Origins::said`].
#[cfg(test)]
pub(super) fn small_said(names: &[(&str, u8)], pairs: &[(&str, &str, f32)], said: u8) -> Web {
    use super::{same, shared::joined};
    let (t, rows) = small_rows(names, pairs);
    let none = || joined(names.len(), vec![]);
    let same = same::find(names.len(), &[], &none(), &none(), 1);
    let said = lists(1, names.len(), || (), |_, w, out| out.extend(rows.all(w as u32).map(|_| said)));
    saved(&t, &rows, &same, (&vec![NONE; names.len()], &[]), &Turned { said, ..Turned::default() })
}
/// The file of these, opened.
#[cfg(test)]
fn saved(t: &Tongue, rows: &Rows, same: &Same, forms: (&[u32], &[Rule]), turned: &Turned) -> Web {
    sourced(t, rows, same, forms, turned, &vec![])
}
/// The same with what its words come from.
#[cfg(test)]
fn sourced(t: &Tongue, rows: &Rows, same: &Same, forms: (&[u32], &[Rule]), turned: &Turned, sources: &Sources) -> Web {
    let mut out = std::io::Cursor::new(Vec::new());
    save(t, rows, same, forms, (&Laws::default(), &Changes::default()), &Goes::default(), turned, sources, 2, &mut out).unwrap();
    Web::open(std::sync::Arc::new(out.into_inner())).unwrap()
}
/// What such a web is made of.
#[cfg(test)]
pub(crate) fn small_rows(names: &[(&str, u8)], pairs: &[(&str, &str, f32)]) -> (Tongue, Rows) {
    use super::shared::{joined, Masks, Pairs};
    let of = |w: &str| w.encode_utf16().collect::<Vec<u16>>();
    let mut words = Words::default();
    names.iter().for_each(|w| _ = words.push(&of(w.0)));
    let known: Vec<u8> = names.iter().map(|w| w.1).collect();
    let dicts = known.iter().copied().max().unwrap_or(1) as usize;
    let mut t = Tongue::new(words, known, dicts, 1);
    t.masks = Masks::new(names.len(), &[]);
    t.links = joined(names.len(), vec![]);
    t.learn(1);
    t.stated = Pairs::new(names.len(), || [].into_iter());
    let id = |w: &str| t.find(&of(w)).unwrap();
    let mut rows = Rows::new(&t, pairs.iter().map(|(a, b, p)| Rows::pack(id(a), id(b), *p, Hints(0))).collect(), 10, 1);
    rows.mark(&t, 1);
    (t, rows)
}

#[cfg(test)]
mod tests {
    use super::super::{same, shared::{fact, joined, Masks, Pairs, Stated, REFUSED}};
    use super::*;
    use std::sync::Arc;

    #[test]
    fn a_web_is_written_once_more() {
        let names: Vec<String> = (b'a'..=b'z').flat_map(|a| ["ob", "oc", "od"].map(|b| format!("{}{b}", a as char))).collect();
        let names: Vec<&str> = names.iter().map(|w| &w[..]).collect();
        let web = small(&names, &[("aob", "aoc", 0.9), ("aob", "aod", 0.5), ("zob", "zoc", 0.95)]);
        assert!(web.by == 0 && web.blocks() == 3 && web.len() == names.len());
        let words = web.words(2).unwrap();
        assert!((0..names.len()).all(|i| String::from_utf16_lossy(words.get(i)) == names[i] && web.word(i as u32).unwrap() == names[i]));
        let id = |w: &str| names.iter().position(|n| *n == w).unwrap() as u32;
        // In two parts, as the app does it.
        let once = |web: &Web, f: &(dyn Fn(u32, u32, f32) -> Option<f32> + Sync)| {
            let parts = [0..1, 1..3].map(|some| web.again(some, 2, false, |_, _| (), || (), |_, w, c, p, _| f(w, c, p)).unwrap());
            Web::open(Arc::new(web.with(parts.into(), BY_FAMILIES).unwrap())).unwrap()
        };
        let same = once(&web, &|_, _, p| Some(p));
        assert!(same.by == BY_FAMILIES && same.src.len() == web.src.len());
        let other = once(&web, &|w, c, p| Some(if (w.min(c), w.max(c)) == (id("aob"), id("aoc")) { 0.2 } else { p }));
        for (a, b, was, now) in [("aob", "aoc", 0.9, 0.2), ("aoc", "aob", 0.9, 0.2), ("aob", "aod", 0.5, 0.5), ("aod", "aob", 0.5, 0.5), ("zoc", "zob", 0.95, 0.95)] {
            let likely = |w: &Web| w.kin(id(a)).unwrap().iter().find(|k| k.0 == id(b)).unwrap().1;
            assert!((likely(&web) - was).abs() < 0.03 && (likely(&same) - was).abs() < 0.03 && (likely(&other) - now).abs() < 0.03, "{a} {b}: {} {}", likely(&web), likely(&other));
        }
        assert_eq!(other.pairs(2), Some(6));
        // Without one of them, which only one of the two words keeps.
        let less = once(&web, &|w, c, p| (w != id("aod") || c != id("aob")).then_some(p));
        let kin = |w: &str| less.kin(id(w)).unwrap().into_iter().map(|k| k.0).collect::<Vec<_>>();
        assert_eq!((less.pairs(2), kin("aod"), kin("aob"), kin("zob")), (Some(5), vec![], vec![id("aoc"), id("aod")], vec![id("zoc")]));
    }

    /// What words come from is there until other languages were asked. What these bring together is there from then on.
    #[test]
    fn sources_are_kept_until_they_are_asked() {
        let names = [("oculaire", 1), ("oeil", 1), ("oeillet", 1)];
        let (t, rows) = small_rows(&names, &[("oeil", "oeillet", 0.95)]);
        let same = same::find(3, &[], &joined(3, vec![]), &joined(3, vec![]), 1);
        let from: Sources = vec![("ocularis".into(), vec![(0, 230)]), ("oculus".into(), vec![(0, 128), (1, 255)])];
        let web = sourced(&t, &rows, &same, (&[NONE; 3], &[]), &Turned::default(), &from);
        assert_eq!(web.sources().unwrap(), from);
        let more = |w: u32, out: &mut Vec<u32>| *out = [&[1][..], &[0, 2], &[]][w as usize].to_vec();
        let asked = |by: u32| {
            let rows = web.again(0..1, 1, false, more, || (), |_, w, c, p, _| Some(if w.min(c) == 0 { 0.9 } else if p == UNSEEN { 0.1 } else { p })).unwrap();
            Web::open(Arc::new(web.with(vec![rows], by).unwrap())).unwrap()
        };
        assert_eq!(asked(BY_FAMILIES).sources().unwrap(), from);
        let after = asked(BY_LANGUAGES);
        assert!(after.sources().unwrap().is_empty() && after.src.len() < web.src.len());
        let kin = |w: u32| after.kin(w).unwrap().into_iter().map(|k| (k.0, (k.1 * 20.0).round() as u32)).collect::<Vec<_>>();
        assert_eq!((kin(0), kin(1), kin(2)), (vec![(1, 18)], vec![(0, 18), (2, 19)], vec![(1, 19)]));
        assert!(small(&["oculaire", "oeil"], &[]).sources().unwrap().is_empty());
    }

    #[test]
    fn steps_and_numbers() {
        for p in [0.12, 0.25, 0.5, 0.9, 0.99] {
            assert!((likely(step(p)) - p).abs() < 0.03, "{p}");
        }
        assert!([0.001, 0.1].iter().all(|p| likely(step(*p)) == REFUSED) && step(REFUSED) == 0 && likely(step(AKIN)) >= AKIN);
        for n in [0, 1, -1, 77, -4_000_000, 4_000_000] {
            assert_eq!(back(zigzag(n)), n);
        }
    }

    #[test]
    fn kinds_of_relatives() {
        let of = |a: &str, b: &str| kind(&a.encode_utf16().collect::<Vec<_>>(), &b.encode_utf16().collect::<Vec<_>>());
        assert_eq!(["abfliegen", "flieger", "flug"].map(|w| of("fliegen", w)), [0, 1, 3]);
        assert_eq!((of("abflug", "flug"), of("tor", "tür")), (2, 3));
    }

    #[test]
    fn a_web_is_read_as_it_was_written() {
        let of = |w: &str| w.encode_utf16().collect::<Vec<u16>>();
        let mut names: Vec<String> = ["abflug", "fliege", "fliegen", "flug", "tor", "tör", "tür"].map(String::from).into();
        names.extend((b'a'..=b'z').flat_map(|a| ["b", "ung"].map(|end| format!("{}o{end}", a as char))));
        names.sort_by_key(|w| of(w));
        let mut words = Words::default();
        names.iter().for_each(|w| _ = words.push(&of(w)));
        let known = names.iter().map(|w| if w == "flug" { 2 } else { 1 }).collect();
        let mut t = Tongue::new(words, known, 2, 1);
        t.masks = Masks::new(names.len(), &[]);
        t.links = joined(names.len(), vec![]);
        t.learn(1);
        let id = |w: &str| t.find(&of(w)).unwrap();
        let stated = (id("fliegen"), id("flug"), Stated::new([FAMILY].into_iter()));
        t.stated = Pairs::new(names.len(), || [stated].into_iter());
        let id = |w: &str| t.find(&of(w)).unwrap();
        let pairs = [("fliegen", "flug", 0.9), ("abflug", "flug", 0.95), ("fliege", "fliegen", 0.5)];
        let mut rows = Rows::new(&t, pairs.map(|(a, b, p)| Rows::pack(id(a), id(b), p, Hints(9))).into(), 10, 1);
        rows.mark(&t, 1);
        let rules = [Rule::new("en", "st"), Rule::new("", "s")];
        let facts = [("flug", 1), ("fliege", 1), ("tor", 2), ("tür", 2), ("tör", 2)].map(|(w, text)| fact(text, id(w), 0));
        let none = joined(names.len(), vec![]);
        let same = same::find(names.len(), &[same::Source { facts: &facts, weight: 1.0, to: 0 }], &none, &none, 1);
        let of_none = vec![NONE; names.len()];
        let web = saved(&t, &rows, &same, (&of_none, &rules), &Turned::default());
        let before = Web::open(web.src.clone()).unwrap();
        for (i, w) in names.iter().enumerate() {
            assert_eq!(web.find(w), Some(i as u32), "{w}");
            let mut own: Vec<_> = rows.marked(i as u32).collect();
            own.sort_by_key(|r| r.0);
            let read = web.row(&web.rows(i / BLOCK).unwrap(), i as u32).unwrap();
            assert_eq!(read.iter().map(|r| (r.word, r.likely, r.piece)).collect::<Vec<_>>(), own, "{w}");
            assert!(read.iter().all(|r| r.hints == Hints(9)));
        }
        // As likely as the looks say, and where only a third word leads there, as the trees do.
        let two = Trees::read("0 1 3  1 0.3 1 2 0  -1 0 0 0 -3  -1 0 0 0 1").unwrap();
        let row = web.near("fliegen", None, &two, None, 0.5).unwrap();
        assert_eq!(row.iter().map(|r| &r.word[..]).collect::<Vec<_>>(), ["flug", "abflug", "fliege"]);
        let steps = [0.9, 0.5].map(|p| likely(step(p)));
        assert!(row[0].likely == steps[0] && row[2].likely == steps[1] && (row[1].likely - 0.731).abs() < 0.001);
        assert_eq!((row[1].x[1], row[0].x[2]), (UNSEEN, 1.0));
        assert_eq!([0, 1, 2].map(|i| row[i].x[12..].to_vec()), [[1.0, 1.0, 2.0], [0.0; 3], [0.0, 1.0, 2.0]]);
        assert_eq!((row[2].x[POP], row[0].x[POP]), (1.0 / 3.0, 5.0 / 6.0));
        assert!(web.near("fluss", None, &two, None, 0.5).is_none());
        // Forms have what their words have, and first of all these.
        let near = |web: &Web, word: &str| web.near(word, None, &two, None, 0.5).unwrap().into_iter().map(|r| r.word).collect::<Vec<_>>();
        assert_eq!(near(&web, "fliegst"), ["fliegen", "flug", "abflug", "fliege"]);
        assert_eq!(near(&web, "flugs"), ["flug", "abflug", "fliegen", "fliege"]);
        assert_eq!(web.same("tor", None).unwrap().into_iter().map(|w| w.word).collect::<Vec<_>>(), ["tör", "tür"]);
        assert_eq!(web.same("flug", None).unwrap(), [Alike { word: "fliege".into(), languages: 1, named: false, sense: 0, ways: vec![] }]);
        assert!(web.same("bung", None).unwrap_or_default().is_empty());
        // So do those that stand among the words, and they have no meaning of their own.
        let mut forms = of_none.clone();
        forms[id("fliege") as usize] = id("flug");
        let mut less = Rows::new(&t, pairs[..2].iter().map(|(a, b, p)| Rows::pack(id(a), id(b), *p, Hints(9))).collect(), 10, 1);
        less.mark(&t, 1);
        let web = saved(&t, &less, &same, (&forms, &rules), &Turned::default());
        assert_eq!((near(&web, "fliege"), near(&web, "flugs")), (near(&web, "flugs"), ["flug", "abflug", "fliegen"].map(String::from).to_vec()));
        assert!(web.near("fliege", None, &two, None, 0.5).unwrap()[0].likely >= SURE);
        assert!(web.knows("fliege") && web.is_form("fliege") && !web.is_form("flug"));
        assert_eq!((web.number("fliege"), web.number("flug"), web.mains(2).unwrap()[id("fliege") as usize]), (Some(id("flug")), Some(id("flug")), id("flug")));
        assert!(web.same("flug", None).unwrap().is_empty());
        // Beside its word it is akin to that, and without it to what that is akin to.
        let among = |words: [&str; 3]| web.among(&words.map(String::from)).into_iter().map(|m| m.unwrap().1.into_iter().map(|x| x.0).collect::<Vec<_>>()).collect::<Vec<_>>();
        assert_eq!(among(["fliege", "flug", "abflug"]), [vec![2, 1], vec![2], vec![1]]);
        assert_eq!(among(["fliege", "tor", "abflug"]), [vec![2], vec![], vec![]]);
        // What origins say of families comes after everything else.
        let mut of = vec![0; names.len()];
        [("fliegen", 1), ("fliege", 1), ("abflug", 2), ("flug", 3)].iter().for_each(|(w, f)| of[id(w) as usize] = *f);
        // The first and the second one have nothing in common, and that is worth the more the more is stated of both.
        let apart = (0..SUMS * SUMS).map(|i| -((i / SUMS + i % SUMS) as i8)).collect();
        let turned = Turned { of, sums: vec![[9, 31], [20, 7], [1, 1]], apart, at: vec![0, 1, 1, 1], all: vec![turn(3, 4)], ..Turned::default() };
        let web = saved(&t, &rows, &same, (&of_none, &rules), &turned);
        let of_two = |a: u32, b: u32| web.turned(a, b, &mut Map::default()).unwrap();
        assert_eq!([(1, 3), (3, 1), (1, 2), (3, 2)].map(|(a, b)| of_two(a, b)), [0.5, 0.5, -2.0, -0.25]);
        assert_eq!([(2, 2), (0, 1), (1, 0), (0, 0)].map(|(a, b)| of_two(a, b)), [0.0; 4]);
        let odds = |web: &Web| web.near("fliegen", None, &two, None, 0.0).unwrap().into_iter().map(|r| (r.word, (r.likely / (1.0 - r.likely)).ln())).collect::<HashMap<_, _>>();
        let (then, now) = (odds(&before), odds(&web));
        // Only a third word leads to the first one. What the looks say of the others stands.
        for (w, by) in [("abflug", -2.0), ("flug", 0.0), ("fliege", 0.0)] {
            assert!((now[w] - then[w] - by).abs() < 0.001, "{w}: {then:?} {now:?}");
        }
    }

    #[test]
    fn what_was_refused_stays_refused() {
        // "rates" leads from "rat" to "rate", and to "rated", which nobody has laid beside it.
        let web = small(&["rat", "rate", "rated", "rates"], &[("rat", "rate", 0.02), ("rat", "rates", 0.96), ("rate", "rates", 0.99), ("rated", "rates", 0.97)]);
        // Whatever third words lead to is sure.
        let two = Trees::read("0 1 1 -1 0 0 0 9").unwrap();
        let mut told = Vec::new();
        let near = web.near_told("rat", None, &two, None, 0.0, &mut |w, _, _, by| told.push((w.to_string(), by.to_string()))).unwrap();
        let likely = |w: &str| near.iter().find(|n| n.word == w).unwrap().likely;
        assert!(likely("rate") == REFUSED && likely("rated") > 0.99 && (likely("rates") - 0.96).abs() < 0.01);
        assert_eq!(told, [("rated".to_string(), "rates".to_string())]);
        // It is known that the two were looked at, and that they are no relatives.
        let id = |w: &str| web.number(w).unwrap();
        assert!(web.kin(id("rate")).unwrap().contains(&(id("rat"), REFUSED)));
        let words = ["rat", "rate", "rates"].map(String::from);
        assert_eq!(web.among(&words)[0].as_ref().unwrap().1.iter().map(|x| x.0).collect::<Vec<_>>(), [2]);
        assert_eq!((web.between(id("rat"), id("rate")), web.between(id("rat"), id("rates"))), (Some("rates".into()), None));
    }

    /// Two roots that look alike, a word that belongs to both, and a book that says where they come from.
    #[test]
    fn origins_have_the_last_word() {
        let of = |w: &str| w.encode_utf16().collect::<Vec<u16>>();
        let mut names: Vec<String> = ["leaf", "leafy", "leave", "leaver", "leaves"].map(String::from).into();
        names.extend((b'a'..=b'z').flat_map(|a| (b'a'..=b'z').map(move |b| format!("{}{}ock", a as char, b as char))));
        names.sort();
        let mut words = Words::default();
        names.iter().for_each(|w| _ = words.push(&of(w)));
        let mut t = Tongue::new(words, vec![1; names.len()], 1, 1);
        t.masks = Masks::new(names.len(), &[]);
        t.links = joined(names.len(), vec![]);
        t.learn(1);
        t.stated = Pairs::new(names.len(), || [].into_iter());
        let id = |w: &str| t.find(&of(w)).unwrap();
        let pairs = [("leaf", "leaves", 0.95), ("leaf", "leafy", 0.95), ("leave", "leaves", 0.95), ("leave", "leaver", 0.95)];
        let mut rows = Rows::new(&t, pairs.map(|(a, b, p)| Rows::pack(id(a), id(b), p, Hints(0))).into(), 10, 1);
        rows.mark(&t, 1);
        let mut marks = super::super::origins::Marks::default();
        for (w, from) in [("leaf", "loub"), ("leafy", "loub"), ("leave", "laefan"), ("leaver", "laefan")] {
            marks.all.push(super::super::origins::Mark { of: marks.heads.id(w), item: marks.names.id(from), rate: 0.9, place: 0 });
        }
        let mut told = Told::default();
        told.add(&t, &super::super::origins::Stated::open(Arc::new(marks.write())).unwrap(), &[], |w| super::super::shared::letters(w).unwrap());
        // The best way decides, and then whether the families have an origin in common, and a little how many dictionaries state any.
        let two = Trees::read("0 1 3  1 0.3 1 2 0  -1 0 0 0 -3  -1 0 0 0 2").unwrap();
        let last = Trees::read(&format!("0 2 5  0 -0.5 1 2 0  -1 0 0 0 0  0 0.5 3 4 0  -1 0 0 0 -3  -1 0 0 0 1  3  {} 0.5 1 2 0  -1 0 0 0 0  -1 0 0 0 -0.5", FAMILIES.len())).unwrap();
        let turned = Turned::find(&t, &rows, told, &last, 1);
        let family = |w: &str| turned.of[id(w) as usize];
        // They have nothing in common, so nothing is kept of the two together.
        assert_eq!((turned.len(), family("leaf"), family("leave")), ((2, 0), family("leafy"), family("leaver")));
        assert!(names.iter().filter(|w| w.ends_with("ock")).all(|w| family(w) == 0));
        let same = same::find(names.len(), &[], &joined(names.len(), vec![]), &joined(names.len(), vec![]), 1);
        let web = |turned: &Turned| saved(&t, &rows, &same, (&vec![NONE; names.len()], &[]), turned);
        let has = |w: &Web, a: &str| w.near(a, None, &two, None, 0.5).unwrap().into_iter().map(|r| r.word).collect::<Vec<_>>();
        assert!(has(&web(&Turned::default()), "leave").contains(&"leaf".to_string()));
        assert!(!has(&web(&turned), "leave").contains(&"leaf".to_string()));
        let by = |of: &Turned, a: &str, b: &str| web(of).turned(of.of[id(a) as usize], of.of[id(b) as usize], &mut Map::default()).unwrap();
        assert_eq!([("leave", "leaf"), ("leaf", "leave"), ("leaf", "leafy")].map(|(a, b)| by(&turned, a, b)), [-3.5, -3.5, 0.0]);
        // What is stated of two words themselves goes with them, also when their rows are written once more.
        let said = |web: &Web, a: &str, b: &str| web.kin_said(id(a)).unwrap().into_iter().find(|k| k.0 == id(b)).unwrap().2;
        let first = web(&turned);
        let rows_again = first.again(0..first.blocks(), 1, false, |_, _| (), || (), |_, w, c, p, hints| (hints.said() == said(&first, &names[w as usize], &names[c as usize])).then_some(p)).unwrap();
        let second = Web::open(Arc::new(first.with(vec![rows_again], BY_LANGUAGES).unwrap())).unwrap();
        for web in [&first, &second] {
            assert_eq!([("leaf", "leafy"), ("leafy", "leaf"), ("leaf", "leaves")].map(|(a, b)| said(web, a, b)), [[0.0, 3.0], [0.0, 3.0], [0.0; 2]]);
        }
        // With one origin that both have, that is what is kept.
        marks.all.push(super::super::origins::Mark { of: marks.heads.id("leave"), item: marks.names.id("loub"), rate: 0.9, place: 0 });
        let mut told = Told::default();
        told.add(&t, &super::super::origins::Stated::open(Arc::new(marks.write())).unwrap(), &[], |w| super::super::shared::letters(w).unwrap());
        let turned = Turned::find(&t, &rows, told, &last, 1);
        assert_eq!((turned.len().1, by(&turned, "leave", "leaf"), by(&turned, "leaf", "leave")), (1, 0.5, 0.5));
        // An article that names only a form of its own word says nothing of any family.
        let mut marks = super::super::origins::Marks::default();
        marks.all.push(super::super::origins::Mark { of: marks.heads.id("leave"), item: marks.names.id("leaver"), rate: 0.9, place: 0 });
        let mut told = Told::default();
        told.add(&t, &super::super::origins::Stated::open(Arc::new(marks.write())).unwrap(), &[], |w| super::super::shared::letters(w).unwrap());
        assert!(!told.is_empty());
        let turned = Turned::find(&t, &rows, told, &last, 1);
        assert_eq!((turned.len(), said(&web(&turned), "leave", "leaver")), ((0, 0), [3.0, 0.0]));
        assert!(has(&web(&turned), "leave").contains(&"leaver".to_string()));
    }
}
