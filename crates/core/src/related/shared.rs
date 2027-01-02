//! Words of one root as all dictionaries of a language show them together, see docs/SHARED.md.
//!
//! Nothing here is about any language. All that is known is learned from the files that every dictionary has already:
//! which endings and which whole roots go with a common translation ("ießen" and "uss"), which letters take turns,
//! which dictionaries are copies of one another, and what other languages do with the same meanings.

use super::{
    family::{self, common, grown, is_vowel, mix, sum, turned, weighed, Map, Rules, Texts, Seen, Way, Words, AFTER, BASE, BEFORE, LONG, PART, SHORT},
    laws::{Laws, Taken},
    pieces::{stretch, Morph},
    radicals::Radicals,
    signs::{guard, Roots},
    stems::Link,
    syllables,
    twins::Twins,
};
use std::{
    borrow::Cow,
    cmp::{Ordering, Reverse},
    io::Read,
    collections::{binary_heap::PeekMut, BinaryHeap, HashMap},
    ops::Range,
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed},
        Mutex, OnceLock,
    },
};

/// Work with many things by several threads, each of which gathers something of its own.
pub fn share<T: Send>(threads: usize, n: usize, step: usize, start: impl Fn() -> T + Sync, f: impl Fn(&mut T, usize) + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut own = start();
        loop {
            let from = next.fetch_add(step, Relaxed);
            if from >= n {
                return own;
            }
            (from..(from + step).min(n)).for_each(|i| f(&mut own, i));
        }
    };
    // Browsers have no others.
    if threads < 2 {
        return vec![work()];
    }
    std::thread::scope(|s| {
        let all: Vec<_> = (0..threads).map(|_| s.spawn(&work)).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    })
}
fn spread(threads: usize, work: impl Fn() + Sync) {
    if threads < 2 {
        return work();
    }
    std::thread::scope(|s| (0..threads).for_each(|_| _ = s.spawn(&work)));
}
/// A list that several threads fill.
pub fn fill<T: Send + Clone + Default>(threads: usize, n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    const PIECE: usize = 1024;
    let mut out = vec![T::default(); n];
    {
        let pieces = Mutex::new(out.chunks_mut(PIECE).enumerate());
        let work = || loop {
            let next = pieces.lock().unwrap().next();
            let Some((i, piece)) = next else { return };
            piece.iter_mut().enumerate().for_each(|(j, x)| *x = f(i * PIECE + j));
        };
        spread(threads, work);
    }
    out
}
/// Lists of several threads as one.
pub fn gather<T>(mut all: Vec<Vec<T>>) -> Vec<T> {
    all.sort_by_key(|a| Reverse(a.len()));
    let rest = all.iter().skip(1).map(Vec::len).sum();
    let mut all = all.into_iter();
    let mut out = all.next().unwrap_or_default();
    out.reserve_exact(rest);
    all.for_each(|a| out.extend(a));
    out
}
/// Lists for each of `n` things, one after another: where each begins, and all of them. `f` puts down those of one thing with what `start`
/// has made for its thread.
pub fn lists<S: Send, T: Send>(threads: usize, n: usize, start: impl Fn() -> S + Sync, f: impl Fn(&mut S, usize, &mut Vec<T>) + Sync) -> (Vec<u32>, Vec<T>) {
    const PIECE: usize = 1024;
    let mut parts = gather(share(threads, n.div_ceil(PIECE), 1, || (start(), Vec::new(), Vec::new()), |(own, all, parts), i| {
        let mut ends = Vec::with_capacity(PIECE);
        for j in i * PIECE..((i + 1) * PIECE).min(n) {
            f(own, j, all);
            ends.push(all.len() as u32);
        }
        // No more room than it needs, there are many of them.
        let mut kept = Vec::with_capacity(all.len());
        kept.append(all);
        parts.push((i, ends, kept));
    }).into_iter().map(|p| p.2).collect());
    parts.sort_unstable_by_key(|p| p.0);
    let (mut at, mut all) = (Vec::with_capacity(n + 1), Vec::with_capacity(parts.iter().map(|p| p.2.len()).sum()));
    at.push(0);
    for (_, ends, mut own) in parts {
        let before = all.len() as u32;
        at.extend(ends.into_iter().map(|e| before + e));
        all.append(&mut own);
    }
    (at, all)
}
/// A number in two bytes that is right to one part in four thousand. For numbers of which there are millions, none less than 0.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(super) struct Short(u16);
impl Short {
    /// Eleven bits of the number and five of its size, which goes from 2^-15 to 2^16.
    const LOW: u32 = (127 - 15) << 11;
    pub(super) fn new(x: f32) -> Short {
        Short((((x.max(0.0).to_bits() + 0x800) >> 12).saturating_sub(Self::LOW)).min(u16::MAX as u32) as u16)
    }
    pub(super) fn get(self) -> f32 {
        if self.0 == 0 { 0.0 } else { f32::from_bits((self.0 as u32 + Self::LOW) << 12) }
    }
}
/// Called when a part of the work is done, with what it was.
pub static DONE: Mutex<Option<fn(&str)>> = Mutex::new(None);
pub fn done(what: &str) {
    let f = *DONE.lock().unwrap();
    f.into_iter().for_each(|f| f(what));
}
/// Numbers that are tried out, by their names.
pub static KNOBS: Mutex<Vec<(String, f32)>> = Mutex::new(Vec::new());
pub fn knob(name: &str, usual: f32) -> f32 {
    KNOBS.lock().unwrap().iter().find(|k| k.0 == name).map_or(usual, |k| k.1)
}
/// The first number from which on it is no longer so.
pub(super) fn first(mut from: usize, mut to: usize, so: impl Fn(usize) -> bool) -> usize {
    while from < to {
        let mid = (from + to) / 2;
        if so(mid) {
            from = mid + 1;
        } else {
            to = mid;
        }
    }
    from
}
fn bits(mut of: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        let i = (of != 0).then(|| of.trailing_zeros() as usize)?;
        of &= of - 1;
        Some(i)
    })
}

pub fn hashed(word: &[u16]) -> u64 {
    sum(word)
}
/// The letters of a folded word as [`family::letters`], with "ss" for "ß" as Unicode has it for comparing: "Schloß" and "Schloss" are one
/// word, and that "Maße" and "Masse" are two the [`Twins`] know.
pub fn letters(fold: &str) -> Option<Vec<u16>> {
    if fold.contains('ß') {
        return family::letters(&fold.replace('ß', "ss"));
    }
    if fold.is_ascii() || !fold.encode_utf16().any(|c| is_sign(c) || is_jamo(c) || syllables::is_unit(c)) {
        return family::letters(fold);
    }
    if fold.encode_utf16().all(syllables::is_unit) {
        return Some(fold.encode_utf16().collect()).filter(|all: &Vec<u16>| all.len() <= LONG);
    }
    let all: Vec<u16> = coded(fold).collect();
    ((SHORT..=LONG).contains(&all.len()) && fold.chars().all(|c| (c.is_alphabetic() || crate::is_letter_mark(c)) && c as u32 <= 0xffff) && !is_torn(&all)).then_some(all)
}
/// A headword as the webs of a language have it: `fold`, but where a script writes letters as marks with these, and the syllables of
/// Vietnamese as signs.
pub fn headword<'a>(lang: &str, word: &str, fold: &'a str) -> Cow<'a, str> {
    if let Some(signs) = syllables::apart(lang).then(|| syllables::signs(word)).flatten() {
        return signs.into();
    }
    if crate::has_letter_marks(word) { crate::fold_marks(word).into() } else { fold.into() }
}
/// A sign of Chinese or Korean between letters of an alphabet: "gro괞ziehen" is "großziehen" in a file that was taken for a Korean one.
pub fn is_torn(word: &[u16]) -> bool {
    let is_letter = |c: &u16| !is_sign(*c) && !is_jamo(*c) && *c < 0x2e80;
    let ends = word.iter().position(is_letter).zip(word.iter().rposition(is_letter));
    ends.is_some_and(|(from, to)| word[from..to].iter().any(|c| is_sign(*c)))
}
/// A sign of Chinese says as much as some letters do together, and so does a syllable of Korean, where most words are made of such signs:
/// "역사", history, and "역시", also, have four letters of five in common and nothing else. It takes as many places in the lists of
/// words, and nothing else has to know of scripts: one sign that two words share is as good as a root of three letters.
pub(super) const SIGN: usize = 3;
fn is_sign(c: u16) -> bool {
    is_han(c) || is_syllable(c)
}
pub(super) fn is_han(c: u16) -> bool {
    matches!(c, 0x3400..=0x9fff | 0xf900..=0xfaff)
}
pub(super) fn is_syllable(c: u16) -> bool {
    matches!(c, 0xac00..=0xd7a3)
}
/// The letters that a folded syllable falls into.
fn is_jamo(c: u16) -> bool {
    matches!(c, 0x1100..=0x11ff)
}
/// A letter, or the syllable that it begins with the next ones.
fn syllable(c: u16, rest: &mut std::iter::Peekable<impl Iterator<Item = u16>>) -> u16 {
    if !matches!(c, 0x1100..=0x1112) {
        return c;
    }
    let Some(vowel) = rest.next_if(|v| matches!(v, 0x1161..=0x1175)) else { return c };
    let last = rest.next_if(|t| matches!(t, 0x11a8..=0x11c2)).map_or(0, |t| t - 0x11a7);
    0xac00 + ((c - 0x1100) * 21 + vowel - 0x1161) * 28 + last
}
/// A folded text as the lists have it.
pub fn coded(fold: &str) -> impl Iterator<Item = u16> + '_ {
    let mut rest = fold.encode_utf16().peekable();
    std::iter::from_fn(move || rest.next().map(|c| syllable(c, &mut rest))).flat_map(|c| std::iter::repeat_n(c, if is_sign(c) { SIGN } else { 1 }))
}
/// The way back.
pub fn plain(letters: &[u16]) -> String {
    if letters.first().is_some_and(|c| syllables::is_unit(*c)) {
        return syllables::text(letters);
    }
    if !letters.iter().any(|c| is_sign(*c)) {
        return String::from_utf16_lossy(letters);
    }
    let mut out = Vec::with_capacity(letters.len());
    let mut i = 0;
    while let Some(c) = letters.get(i) {
        if is_syllable(*c) {
            let n = c - 0xac00;
            out.extend([0x1100 + n / 588, 0x1161 + n % 588 / 28]);
            out.extend((n % 28 > 0).then_some(0x11a7 + n % 28));
        } else {
            out.push(*c);
        }
        i += if is_sign(*c) { SIGN } else { 1 };
    }
    String::from_utf16_lossy(&out)
}
/// "Flexion:ziehen" and "Template:happy" are pages of a wiki, but no words.
pub fn is_page(word: &str) -> bool {
    word.split_once(':').is_some_and(|(kind, name)| kind.chars().count() > 3 && kind.chars().all(char::is_alphabetic) && name.starts_with(|c: char| c.is_alphanumeric() || c == '-'))
}
/// "Fly;flyvemaskine", "забывАть\\забЫть" and "новини<новина" are two words each under one headword. Folded they would be a long one that is akin to
/// both, and the bridge between them. In Chinese proverbs have commas.
pub fn is_joined(word: &str) -> bool {
    const BETWEEN: [char; 5] = [';', ',', '\\', '<', '>'];
    let has_letters = |part: &str| part.chars().any(|c| c.is_alphabetic() && c < '\u{2e80}');
    word.contains(BETWEEN) && word.split(BETWEEN).filter(|part| has_letters(part)).nth(1).is_some()
}
/// "Забытьtransitive": a note of the dictionary that was glued to its word. Single letters of another alphabet are there on purpose.
fn is_glued(word: &[u16]) -> bool {
    const NOTE: usize = 4;
    let latin = |c: &u16| matches!(c, 0x61..=0x7a);
    word.iter().any(|c| matches!(c, 0x370..=0x10ff)) && word.chunk_by(|a, b| latin(a) == latin(b)).any(|run| run.len() >= NOTE && latin(&run[0]))
}
/// Whether a word may be one of a language by its signs. In files that were read with a wrong encoding once, Japanese and Chinese words
/// consist of Korean syllables, or of these and other signs together.
pub fn fits(lang: &str, word: &[u16]) -> bool {
    if word.iter().any(|c| syllables::is_unit(*c)) {
        return syllables::apart(lang);
    }
    let has = |is: fn(u16) -> bool| word.iter().any(|c| is(*c));
    let (han, korean, kana) = (has(is_han), has(|c| is_syllable(c) || is_jamo(c)), has(|c| matches!(c, 0x3040..=0x30ff)));
    // Greek, Cyrillic, Arabic and so on.
    let other = has(|c| matches!(c, 0x370..=0x10ff));
    match lang {
        "ja" | "jpn" => !korean && !other,
        "zh" | "zho" => !korean && !other && !kana,
        "ko" | "kor" => !other && !kana && !(han && korean),
        _ => !han && !korean && !kana && !(other && is_glued(word)),
    }
}
/// Whether a word is another one in the files of the dictionaries, which know neither the marks that are letters nor those of Vietnamese.
/// `text`: what [`plain`] makes of it.
pub fn is_marked(word: &[u16], text: &str) -> bool {
    word.first().is_some_and(|c| syllables::is_unit(*c)) || crate::has_letter_marks(text)
}
/// The same of a word of a [`super::web::Web`].
pub fn plain_text(word: &str) -> String {
    if word.is_ascii() { word.to_string() } else { plain(&word.encode_utf16().collect::<Vec<_>>()) }
}

/// The keys by which the files of dictionaries have the words of a language. They know no marks, so words that only marks tell apart have none, a 0:
/// what is said of "कम" there may be meant for "काम".
pub fn keys(words: &Words, key: impl Fn(&str) -> u64 + Sync, threads: usize) -> Vec<u64> {
    let marked = AtomicBool::new(false);
    let mut keys = fill(threads, words.len(), |w| {
        let text = plain(words.get(w));
        if !is_marked(words.get(w), &text) {
            return key(&text);
        }
        marked.store(true, Relaxed);
        key(&crate::fold(&text))
    });
    if marked.into_inner() {
        let mut all: Vec<(u64, u32)> = keys.iter().copied().zip(0..).collect();
        all.sort_unstable();
        all.chunk_by(|a, b| a.0 == b.0).filter(|same| same.len() > 1).flatten().for_each(|x| keys[x.1 as usize] = 0);
    }
    keys
}

/// Powers of the base of the hashes, and what undoes them.
fn powers() -> &'static [[u64; 64]; 2] {
    static ALL: OnceLock<[[u64; 64]; 2]> = OnceLock::new();
    ALL.get_or_init(|| {
        let back = (0..6).fold(BASE, |x, _| x.wrapping_mul(2u64.wrapping_sub(BASE.wrapping_mul(x))));
        let mut all = [[1u64; 64]; 2];
        for i in 1..64 {
            all[0][i] = all[0][i - 1].wrapping_mul(BASE);
            all[1][i] = all[1][i - 1].wrapping_mul(back);
        }
        all
    })
}

/// Words by the hashes of their letters.
pub(super) struct Table(Vec<u64>);
impl Table {
    pub(super) fn new(n: usize) -> Table {
        Table(vec![0; (n * 2).next_power_of_two().max(16)])
    }
    pub(super) fn put(&mut self, h: u64, id: u32) {
        let h = mix(h);
        let mut i = h as usize & (self.0.len() - 1);
        while self.0[i] != 0 && self.0[i] >> 32 != h >> 32 {
            i = (i + 1) & (self.0.len() - 1);
        }
        if self.0[i] == 0 {
            self.0[i] = h >> 32 << 32 | (id as u64 + 1);
        }
    }
    pub(super) fn get(&self, h: u64) -> Option<u32> {
        let h = mix(h);
        let mut i = h as usize & (self.0.len() - 1);
        loop {
            let x = self.0[i];
            if x == 0 {
                return None;
            }
            if x >> 32 == h >> 32 {
                return Some(x as u32 - 1);
            }
            i = (i + 1) & (self.0.len() - 1);
        }
    }
}

/// A text, a word that goes with it, and the kind of the note: 37 bits of the hash of the text, 22 of the number, 5.
pub(super) const KIND: u32 = 5;
const ID: u32 = 22;
/// More words than that are too many.
pub const WORDS: usize = 1 << ID;
/// `text`: as [`text_of`] gives it.
pub fn fact(text: u64, id: u32, kind: u16) -> u64 {
    text << (ID + KIND) | (id as u64) << KIND | (kind & 31) as u64
}
pub fn text_of(fact: u64) -> u64 {
    fact >> (ID + KIND)
}
pub fn word_of(fact: u64) -> u32 {
    (fact >> KIND) as u32 & ((1 << ID) - 1)
}

/// Numbers of words by such texts.
pub struct Keys(Vec<u64>);
impl Keys {
    /// `all`: the text of each word, or 0, `more`: others that stand for them too.
    pub fn new(all: &[u64], more: &[(u64, u32)]) -> Keys {
        let mut keys = Keys(vec![0; ((all.len() + more.len()) * 2).next_power_of_two().max(16)]);
        for (text, id) in all.iter().copied().zip(0..).chain(more.iter().copied()).filter(|k| k.0 != 0) {
            let mut i = mix(text) as usize & (keys.0.len() - 1);
            while keys.0[i] != 0 {
                i = (i + 1) & (keys.0.len() - 1);
            }
            keys.0[i] = fact(text, id, 1);
        }
        keys
    }
    pub fn get(&self, text: u64) -> Option<u32> {
        let mut i = mix(text) as usize & (self.0.len() - 1);
        while self.0[i] != 0 {
            if text_of(self.0[i]) == text {
                return Some(word_of(self.0[i]));
            }
            i = (i + 1) & (self.0.len() - 1);
        }
        None
    }
}

/// What one dictionary says of the words of a language.
pub struct Voice {
    pub facts: Vec<u64>,
    /// The same of words inside of longer texts, those that have kin in their language.
    inner: Vec<u64>,
    /// Words that it says anything of.
    pub seen: Vec<u64>,
    pub(super) n: f32,
}
impl Voice {
    pub fn new(mut facts: Vec<u64>, mut inner: Vec<u64>, words: usize) -> Voice {
        for facts in [&mut facts, &mut inner] {
            facts.sort_unstable();
            facts.dedup_by_key(|f| *f >> KIND);
        }
        let mut seen = vec![0u64; words.div_ceil(64)];
        for f in &facts {
            seen[word_of(*f) as usize / 64] |= 1 << (word_of(*f) % 64);
        }
        let n = seen.iter().map(|x| x.count_ones()).sum::<u32>().max(1) as f32;
        Voice { facts, inner, seen, n }
    }
    pub(super) fn groups(&self) -> impl Iterator<Item = &[u64]> {
        self.facts.chunk_by(|a, b| text_of(*a) == text_of(*b))
    }
    /// The words that have a text, by itself or inside of a longer one.
    pub(super) fn group(&self, text: u64, out: &mut Vec<u32>) {
        out.clear();
        for facts in [&self.facts, &self.inner] {
            let from = facts.partition_point(|f| text_of(*f) < text);
            out.extend(facts[from..].iter().take_while(|f| text_of(**f) == text).map(|f| word_of(*f)));
        }
        if !self.inner.is_empty() {
            out.sort_unstable();
            out.dedup();
        }
    }
    /// A sixteenth of the facts, always the same ones.
    pub fn sketch(&self) -> Vec<u64> {
        self.facts.iter().map(|f| *f >> KIND).filter(|f| mix(*f) & 15 == 0).collect()
    }
    /// Pairs of words with a rare text in common.
    pub fn links(&self) -> Vec<u64> {
        const MOST: usize = 40;
        const RARE: f32 = 4.5;
        let mut out = Vec::new();
        for g in self.groups().filter(|g| (2..=MOST).contains(&g.len()) && (self.n / g.len() as f32).ln() >= RARE) {
            for (i, a) in g.iter().enumerate() {
                out.extend(g[i + 1..].iter().map(|b| (word_of(*a) as u64) << 32 | word_of(*b) as u64));
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// Dictionaries made of one another must not vote twice: how much each one counts, by the languages that they lead to
/// and by their sketches. The largest of several copies counts in full.
pub fn weigh(all: &[(usize, Vec<u64>)]) -> Vec<f32> {
    let part = |a: &[u64], b: &[u64]| {
        let (mut i, mut j, mut n) = (0, 0, 0);
        while i < a.len() && j < b.len() {
            match a[i].cmp(&b[j]) {
                Ordering::Less => i += 1,
                Ordering::Greater => j += 1,
                Ordering::Equal => (i, j, n) = (i + 1, j + 1, n + 1),
            }
        }
        n as f32 / a.len() as f32
    };
    let of = |i: usize| {
        let (to, own) = &all[i];
        if own.len() < 8 {
            return 1.0;
        }
        let larger = |(j, x): &(usize, &(usize, Vec<u64>))| x.0 == *to && (x.1.len(), Reverse(*j)) > (own.len(), Reverse(i));
        let most = all.iter().enumerate().filter(larger).map(|(_, x)| part(own, &x.1)).fold(0.0, f32::max);
        (1.0 - (most - 0.55) / 0.3).clamp(0.05, 1.0)
    };
    (0..all.len()).map(of).collect()
}

/// Which dictionaries tell of a word.
#[derive(Default)]
pub struct Masks {
    width: usize,
    bits: Vec<u64>,
    /// How much each of them counts.
    weights: Vec<f32>,
}
impl Masks {
    /// `all`: the weight of each, and the words that it tells of.
    pub fn new(words: usize, all: &[(f32, &[u64])]) -> Masks {
        let width = all.len().div_ceil(64).max(1);
        let mut masks = Masks { width, bits: vec![0; words * width], weights: all.iter().map(|x| x.0).collect() };
        for (s, (_, seen)) in all.iter().enumerate() {
            for (i, x) in seen.iter().enumerate() {
                bits(*x).for_each(|b| masks.bits[(i * 64 + b) * width + s / 64] |= 1 << (s % 64));
            }
        }
        masks
    }
    fn both(&self, a: u32, b: u32) -> impl Iterator<Item = u64> + '_ {
        let of = |w: u32| &self.bits[w as usize * self.width..][..self.width];
        of(a).iter().zip(of(b)).map(|(a, b)| a & b)
    }
    pub(super) fn any(&self, a: u32, b: u32) -> bool {
        self.both(a, b).any(|x| x != 0)
    }
    fn count(&self, a: u32, b: u32) -> u32 {
        self.both(a, b).map(|x| x.count_ones()).sum()
    }
    /// How much those count that tell of both.
    pub(super) fn weight(&self, a: u32, b: u32) -> f32 {
        self.both(a, b).enumerate().flat_map(|(i, x)| bits(x).map(move |s| i * 64 + s)).map(|s| self.weights[s]).sum()
    }
}

/// Pairs of words, to be found from either side, each with something small.
#[derive(Default)]
pub struct Pairs<T> {
    at: Vec<u32>,
    to: Vec<u32>,
    with: Vec<T>,
}
impl<T: Copy + Default> Pairs<T> {
    /// `all`: the lesser word first, in order, each pair once.
    pub fn new<I: Iterator<Item = (u32, u32, T)>>(words: usize, all: impl Fn() -> I) -> Self {
        let mut at = vec![0u32; words + 1];
        for (a, b, _) in all() {
            at[a as usize + 1] += 1;
            at[b as usize + 1] += 1;
        }
        (0..words).for_each(|i| at[i + 1] += at[i]);
        let mut next = at.clone();
        let n = at[words] as usize;
        let (mut to, mut with) = (vec![0u32; n], vec![T::default(); n]);
        let mut put = |x: u32, y: u32, t: T| {
            let i = next[x as usize] as usize;
            next[x as usize] += 1;
            (to[i], with[i]) = (y, t);
        };
        // All lesser ones come before the greater ones, and so everything is in order.
        all().for_each(|(a, b, t)| put(b, a, t));
        all().for_each(|(a, b, t)| put(a, b, t));
        Pairs { at, to, with }
    }
    /// Pairs that are to be found from the second one alone. `all` is as for [`Pairs::new`].
    fn back<I: Iterator<Item = (u32, u32, T)>>(words: usize, all: impl Fn() -> I) -> Self {
        let mut at = vec![0u32; words + 1];
        all().for_each(|x| at[x.1 as usize + 1] += 1);
        (0..words).for_each(|i| at[i + 1] += at[i]);
        let (mut next, n) = (at.clone(), at[words] as usize);
        let (mut to, mut with) = (vec![0u32; n], vec![T::default(); n]);
        for (a, b, t) in all() {
            let i = next[b as usize] as usize;
            next[b as usize] += 1;
            (to[i], with[i]) = (a, t);
        }
        Pairs { at, to, with }
    }
    /// Pairs that are to be found from the first one alone. `f`: puts down those of some first ones, in order.
    pub fn one_way(words: usize, threads: usize, f: impl Fn(Range<u32>, &mut Vec<(u32, u32, T)>) + Sync) -> Self
    where
        T: Send,
    {
        const PIECE: usize = 1024;
        let mut parts = gather(share(threads, words.div_ceil(PIECE), 1, || (Vec::new(), Vec::new()), |(parts, all), i| {
            all.clear();
            f((i * PIECE) as u32..((i + 1) * PIECE).min(words) as u32, all);
            parts.push((i, all.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>(), all.iter().map(|x| x.2).collect::<Vec<_>>()));
        }).into_iter().map(|p| p.0).collect());
        parts.sort_unstable_by_key(|p| p.0);
        let n = parts.iter().map(|p| p.1.len()).sum();
        let (mut at, mut to, mut with) = (vec![0u32; words + 1], Vec::with_capacity(n), Vec::with_capacity(n));
        for (_, pairs, t) in parts {
            pairs.iter().for_each(|p| at[p.0 as usize + 1] += 1);
            to.extend(pairs.into_iter().map(|p| p.1));
            with.extend(t);
        }
        (0..words).for_each(|i| at[i + 1] += at[i]);
        Pairs { at, to, with }
    }
    fn range(&self, w: u32) -> Range<usize> {
        match self.at.get(w as usize..w as usize + 2) {
            Some(&[from, to]) => from as usize..to as usize,
            // Nothing was told of any word.
            _ => 0..0,
        }
    }
    pub fn of(&self, w: u32) -> impl Iterator<Item = (u32, T)> + '_ {
        self.range(w).map(|i| (self.to[i], self.with[i]))
    }
    pub fn get(&self, a: u32, b: u32) -> Option<T> {
        let r = self.range(a);
        self.to[r.clone()].binary_search(&b).ok().map(|i| self.with[r.start + i])
    }
    pub fn len(&self) -> usize {
        self.to.len() / 2
    }
    pub fn is_empty(&self) -> bool {
        self.to.is_empty()
    }
}
/// How many dictionaries give each pair a rare text in common.
pub fn joined(words: usize, mut all: Vec<u64>) -> Pairs<u8> {
    all.sort_unstable();
    Pairs::new(words, || all.chunk_by(|a, b| a == b).map(|r| ((r[0] >> 32) as u32, r[0] as u32, r.len().min(255) as u8)))
}

/// Endings and roots are not longer than that.
const REST: usize = 8;
/// What stands instead of another ending, or of a whole root, behind the same letters: how many pairs of words there
/// are that both have an article in one dictionary, and how many of them have a rare text in common.
struct Turn {
    u: Vec<u16>,
    v: Vec<u16>,
    tested: f32,
    linked: f32,
}
/// What may stand instead of an ending.
#[derive(Clone, Copy)]
struct Other {
    hash: u64,
    /// The shorter one of the two has so many letters.
    short: u8,
    /// Often enough also behind other beginnings.
    often: bool,
}
#[derive(Default)]
pub struct Turns {
    all: Vec<Turn>,
    id: Map<u32>,
    others: Map<Vec<Other>>,
    /// Usual beginnings, the first one is none at all, and how often they take turns before the same root.
    starts: Texts<Vec<u16>, u8>,
    beside: Vec<(f32, f32)>,
    /// Words by what is behind such a beginning: 35 bits of the hash, the number of the word, that of the beginning. And where those with
    /// the same first bits begin, some four each.
    roots: Vec<u64>,
    index: Vec<u32>,
    bits: u32,
}
/// Beginnings beside "none".
const STARTS: usize = 120;
const START: u32 = 7;
fn turn(u: &[u16], v: &[u16]) -> u64 {
    let (a, b) = if u < v { (u, v) } else { (v, u) };
    let side = |x: &[u16]| mix(sum(x).wrapping_add(x.len() as u64));
    mix(side(a) ^ side(b).wrapping_mul(BASE))
}
impl Turns {
    fn learn(t: &Tongue, threads: usize) -> Turns {
        let words = &t.words;
        let mut seen: Vec<(u64, u32, u32)> = gather(share(threads, words.len(), 1024, Vec::new, |out, a| {
            let x = words.get(a);
            for (b, _) in t.links.of(a as u32).filter(|b| b.0 as usize > a) {
                let y = words.get(b as usize);
                let p = common(x, y);
                if p > 0 && x.len() - p <= REST && y.len() - p <= REST {
                    out.push((turn(&x[p..], &y[p..]), a as u32, b));
                }
            }
        }));
        seen.sort_unstable();
        let mut out = Turns::default();
        for run in seen.chunk_by(|a, b| a.0 == b.0).filter(|r| r.len() > 1) {
            let (x, y) = (words.get(run[0].1 as usize), words.get(run[0].2 as usize));
            let p = common(x, y);
            let (u, v) = if x[p..] < y[p..] { (&x[p..], &y[p..]) } else { (&y[p..], &x[p..]) };
            out.id.insert(run[0].0, out.all.len() as u32);
            out.all.push(Turn { u: u.to_vec(), v: v.to_vec(), tested: 0.0, linked: 0.0 });
        }
        drop(seen);
        // How often each would hold. Of the two endings the one that fewer words have is gone through.
        let up = &powers()[0];
        let counts = share(threads, out.all.len(), 8, Vec::new, |found, i| {
            let r = &out.all[i];
            let (u, v) = (t.ending(&r.u), t.ending(&r.v));
            let (range, own, other) = if u.len() <= v.len() { (u, &r.u, &r.v) } else { (v, &r.v, &r.u) };
            let other = sum(other);
            let (mut tested, mut linked) = (0f32, 0f32);
            for a in t.back[range].iter().copied() {
                let x = words.get(a as usize);
                let k = x.len() - own.len();
                if k == 0 {
                    continue;
                }
                let Some(b) = t.table.get(sum(&x[..k]).wrapping_add(up[k].wrapping_mul(other))) else { continue };
                if t.masks.any(a, b) {
                    tested += 1.0;
                    linked += t.linked(a, b);
                }
            }
            found.push((i, tested, linked));
        });
        for (i, tested, linked) in counts.into_iter().flatten() {
            (out.all[i].tested, out.all[i].linked) = (tested, linked);
        }
        for r in out.all.iter().filter(|r| r.linked >= 2.0 && r.linked >= 0.12 * r.tested) {
            let (short, often) = (r.u.len().min(r.v.len()) as u8, r.linked >= 3.0 && r.linked >= 0.2 * r.tested);
            for (own, other) in [(&r.u, &r.v), (&r.v, &r.u)] {
                out.others.entry(sum(own).wrapping_add(own.len() as u64)).or_default().push(Other { hash: sum(other), short, often });
            }
        }
        out.beginnings(t, threads);
        out
    }
    fn beginnings(&mut self, t: &Tongue, threads: usize) {
        let words = &t.words;
        let mut count: HashMap<&[u16], u32> = HashMap::new();
        for i in 0..words.len() {
            lengths(t.strips[i]).for_each(|k| *count.entry(&words.get(i)[..k]).or_default() += 1);
        }
        let mut most: Vec<_> = count.into_iter().collect();
        most.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        self.starts = most.iter().take(STARTS).enumerate().map(|(i, s)| (s.0.to_vec(), i as u8 + 1)).collect();
        self.starts.insert(vec![], 0);
        let mut roots: Vec<u64> = gather(share(threads, words.len(), 4096, Vec::new, |out, i| {
            let x = words.get(i);
            for k in std::iter::once(0).chain(lengths(t.strips[i])) {
                if let Some(s) = self.starts.get(&x[..k]) {
                    out.push(root(sum(&x[k..])) << (ID + START) | (i as u64) << START | *s as u64);
                }
            }
        }));
        roots.sort_unstable();
        self.bits = roots.len().max(8).ilog2() - 2;
        self.index = vec![0; (1 << self.bits) + 1];
        roots.iter().for_each(|r| self.index[(r >> (64 - self.bits)) as usize + 1] += 1);
        (0..1 << self.bits).for_each(|i| self.index[i + 1] += self.index[i]);
        let n = STARTS + 1;
        self.beside = vec![(0.0, 0.0); n * n];
        for g in roots.chunk_by(|a, b| a >> (ID + START) == b >> (ID + START)).filter(|g| (2..=300).contains(&g.len())) {
            for (i, x) in g.iter().enumerate() {
                for y in &g[i + 1..] {
                    let ((a, s), (b, r)) = (parts(*x), parts(*y));
                    if s != r && a != b && t.masks.any(a, b) {
                        let e = &mut self.beside[s.min(r) as usize * n + s.max(r) as usize];
                        e.0 += 1.0;
                        e.1 += t.linked(a, b);
                    }
                }
            }
        }
        self.roots = roots;
    }
    /// Words that have this root behind some usual beginning or behind none, with the number of that.
    fn with_root(&self, hash: u64) -> impl Iterator<Item = (u32, u8)> + '_ {
        let k = root(hash);
        let shard = (k >> (35 - self.bits)) as usize;
        let part = &self.roots[self.index[shard] as usize..self.index[shard + 1] as usize];
        part.iter().skip_while(move |r| **r >> (ID + START) < k).take_while(move |r| **r >> (ID + START) == k).map(|r| parts(*r))
    }
    /// How many times two words differ as these do, and how many of those have a text in common; `own`: what this
    /// pair itself has added to that.
    fn hit(&self, x: &[u16], y: &[u16], own: (f32, f32)) -> (f32, f32) {
        let p = common(x, y);
        if x.len() - p > REST || y.len() - p > REST {
            return (0.0, 0.0);
        }
        self.id.get(&turn(&x[p..], &y[p..])).map_or((0.0, 0.0), |i| {
            let r = &self.all[*i as usize];
            ((r.tested - own.0).max(0.0), (r.linked - own.1).max(0.0))
        })
    }
    fn beginning(&self, a: &[u16], b: &[u16]) -> (f32, f32) {
        match (self.starts.get(a), self.starts.get(b)) {
            (Some(a), Some(b)) if a != b => self.beside[*a.min(b) as usize * (STARTS + 1) + *a.max(b) as usize],
            _ => (0.0, 0.0),
        }
    }
    pub fn len(&self) -> usize {
        self.all.len()
    }
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
}
fn root(hash: u64) -> u64 {
    mix(hash) >> (64 - 35)
}
fn parts(root: u64) -> (u32, u8) {
    ((root >> START) as u32 & ((1 << ID) - 1), (root & ((1 << START) - 1)) as u8)
}
/// Lengths of beginnings: the lowest bit stands for two letters.
fn lengths(strips: u8) -> impl Iterator<Item = usize> {
    bits(strips as u64).map(|i| i + 2)
}

/// Which letters take turns, learned from pairs with common translations as the tables of amino acids are learned from
/// related proteins: the score of two letters is the logarithm of how much oftener they stand side by side than by
/// chance. Words are laid side by side from the beginnings of their roots, what is left at the ends costs nothing.
#[derive(Default)]
pub struct Letters {
    pub(super) size: usize,
    pub(super) codes: HashMap<u16, u8>,
    /// All words in such codes.
    coded: Vec<u8>,
    pub(super) inside: Vec<f32>,
    first: Vec<f32>,
    pub(super) gap: Vec<f32>,
    /// For each tenth of a score how surprising it is.
    chance: Vec<f32>,
}
/// A piece of a word: its first letter and how many there are, of the first 32.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Piece {
    pub from: u8,
    pub n: u8,
}
impl Piece {
    /// From the first one of some letters to the last one.
    fn of(letters: u32) -> Piece {
        if letters == 0 { Piece::default() } else { Piece { from: letters.trailing_zeros() as u8, n: (32 - letters.leading_zeros() - letters.trailing_zeros()) as u8 } }
    }
    /// How many letters two pieces of one word have in common.
    pub(super) fn bits(self) -> u32 {
        (((1u64 << self.n) - 1) << self.from) as u32
    }
    pub(super) fn over(self, other: Piece) -> u32 {
        let (from, to) = (self.from.max(other.from), (self.from + self.n).min(other.from + other.n));
        to.saturating_sub(from) as u32
    }
}
/// Letters of a root that are looked at.
const CUT: usize = 12;
impl Letters {
    /// What a file keeps of them: enough for [`Letters::piece`].
    pub(super) fn kept(size: usize, codes: HashMap<u16, u8>, inside: Vec<f32>, gap: Vec<f32>) -> Letters {
        Letters { size, codes, inside, gap, ..Default::default() }
    }
    pub(super) fn code<'a>(&'a self, t: &Tongue, w: u32) -> &'a [u8] {
        let to = t.words.at.get(w as usize + 1).map_or(self.coded.len(), |x| *x as usize);
        &self.coded[t.words.at[w as usize] as usize..to]
    }
    fn pair(&self, i: usize, j: usize, x: u8, y: u8) -> f32 {
        let of = if i == 1 && j == 1 { &self.first } else { &self.inside };
        of[x as usize * self.size + y as usize]
    }
    fn gap(&self, first: bool, x: u8) -> f32 {
        self.gap[x as usize] - if first { 1.0 } else { 0.0 }
    }
    /// The best score of two roots laid side by side.
    fn run(&self, x: &[u8], y: &[u8]) -> f32 {
        let (x, y) = (&x[..x.len().min(CUT)], &y[..y.len().min(CUT)]);
        let mut row = [0f32; CUT + 1];
        let mut best = 0f32;
        for j in 1..=y.len() {
            row[j] = row[j - 1] + self.gap(j == 1, y[j - 1]);
        }
        for i in 1..=x.len() {
            let down = self.gap(i == 1, x[i - 1]);
            let mut corner = row[0];
            row[0] += down;
            for j in 1..=y.len() {
                let v = (corner + self.pair(i, j, x[i - 1], y[j - 1])).max(row[j] + down).max(row[j - 1] + self.gap(j == 1, y[j - 1]));
                corner = row[j];
                row[j] = v;
                best = best.max(v);
            }
        }
        best
    }
    /// The same with the letters that stand side by side, 0 where there is none.
    fn path(&self, x: &[u8], y: &[u8]) -> Vec<(u8, u8)> {
        let (x, y) = (&x[..x.len().min(CUT)], &y[..y.len().min(CUT)]);
        let mut d = [[0f32; CUT + 1]; CUT + 1];
        let mut way = [[0u8; CUT + 1]; CUT + 1];
        let mut best = (0f32, 0, 0);
        for i in 0..=x.len() {
            for j in 0..=y.len() {
                if i + j == 0 {
                    continue;
                }
                let mut top = (f32::MIN, 0u8);
                let mut one = |v: f32, w: u8| {
                    if v > top.0 {
                        top = (v, w);
                    }
                };
                if i > 0 && j > 0 {
                    one(d[i - 1][j - 1] + self.pair(i, j, x[i - 1], y[j - 1]), 1);
                }
                if i > 0 {
                    one(d[i - 1][j] + self.gap(i == 1, x[i - 1]), 2);
                }
                if j > 0 {
                    one(d[i][j - 1] + self.gap(j == 1, y[j - 1]), 3);
                }
                (d[i][j], way[i][j]) = top;
                if top.0 > best.0 {
                    best = (top.0, i, j);
                }
            }
        }
        let (mut i, mut j) = (best.1, best.2);
        let mut out = Vec::new();
        while i + j > 0 {
            let w = way[i][j];
            out.push((if w == 3 { 0 } else { x[i - 1] }, if w == 2 { 0 } else { y[j - 1] }));
            i -= (w != 3) as usize;
            j -= (w != 2) as usize;
        }
        out.reverse();
        out
    }
    /// The best piece that two words both have: where it is in the first one.
    pub(super) fn piece(&self, x: &[u8], y: &[u8]) -> Piece {
        const MOST: usize = 32;
        let (x, y) = (&x[..x.len().min(MOST)], &y[..y.len().min(MOST)]);
        // The best piece that ends here: its score and its letters.
        let mut row = [(0f32, 0u32); MOST + 1];
        let mut best = (0f32, 0u32);
        for (i, a) in x.iter().enumerate() {
            let mut corner = (0f32, 0u32);
            for (j, b) in y.iter().enumerate() {
                let like = self.inside[*a as usize * self.size + *b as usize];
                let mut top = (corner.0 + like, corner.1 | ((like > 0.0) as u32) << i);
                for (one, gap) in [(row[j + 1], *a), (row[j], *b)] {
                    let v = one.0 + self.gap[gap as usize];
                    if v > top.0 {
                        top = (v, one.1);
                    }
                }
                if top.0 <= 0.0 {
                    top = (0.0, 0);
                }
                corner = row[j + 1];
                row[j + 1] = top;
                if top.0 > best.0 {
                    best = top;
                }
            }
        }
        Piece::of(best.1)
    }
    /// The score of two words, and how many letters of a usual beginning are left out of each.
    fn of(&self, t: &Tongue, a: u32, b: u32) -> (f32, usize, usize) {
        let p = common(t.words.get(a as usize), t.words.get(b as usize));
        let (x, y) = (self.code(t, a), self.code(t, b));
        let (s, r) = (t.strips[a as usize], t.strips[b as usize]);
        let mut top = (-1f32, 0, 0);
        let mut one = |i: usize, j: usize, cost: f32| {
            let v = self.run(&x[i..], &y[j..]) - cost;
            if v > top.0 {
                top = (v, i, j);
            }
        };
        let same = lengths(s & r).take_while(|k| *k <= p).last().unwrap_or(0);
        one(same, same, 0.0);
        for k in lengths(s).filter(|k| *k > p) {
            one(k, 0, 1.0);
            lengths(r).filter(|l| *l > p).for_each(|l| one(k, l, 1.5));
        }
        lengths(r).filter(|l| *l > p).for_each(|l| one(0, l, 1.0));
        (top.0.max(0.0), top.1, top.2)
    }
    /// The score of two words with everything that they begin with.
    fn whole(&self, t: &Tongue, a: u32, b: u32) -> f32 {
        self.run(self.code(t, a), self.code(t, b)).max(0.0)
    }
    /// How surprising a score is, as minus the logarithm of how often unrelated words get it.
    fn surprise(&self, score: f32) -> f32 {
        self.chance[((score * 10.0) as usize).min(self.chance.len() - 1)]
    }
    fn learn(t: &Tongue, threads: usize) -> Letters {
        const LETTERS: usize = 100;
        const ROUNDS: usize = 5;
        const SAMPLE: usize = 30_000;
        let words = &t.words;
        let (mut n, mut n0) = (HashMap::<u16, f64>::new(), HashMap::<u16, f64>::new());
        for i in 0..words.len() {
            let w = words.get(i);
            *n0.entry(w[0]).or_default() += 1.0;
            w[1..].iter().for_each(|c| *n.entry(*c).or_default() += 1.0);
        }
        let mut most: Vec<(u16, f64)> = n.iter().map(|(c, k)| (*c, k + n0.get(c).unwrap_or(&0.0))).collect();
        most.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        // Rare letters are strangers in an alphabet, and nothing is learned of them. Where words are made of thousands of signs the rare
        // ones say the most: they share the numbers that are left, so two that are the same have one number, and others hardly ever.
        let rare = most.iter().skip(LETTERS).map(|x| x.1).sum::<f64>() > knob("rare", 0.02) as f64 * most.iter().map(|x| x.1).sum::<f64>();
        let shared = if rare { most.split_off(LETTERS) } else { vec![] };
        most.truncate(LETTERS);
        let size = if rare { 256 } else { most.len() + 1 };
        let number = |c: u16| LETTERS as u8 + 1 + (mix(c as u64) % (255 - LETTERS as u64)) as u8;
        let codes: HashMap<u16, u8> = most.iter().enumerate().map(|(i, c)| (c.0, i as u8 + 1)).chain(shared.into_iter().map(|c| (c.0, number(c.0)))).collect();
        let part = |of: &HashMap<u16, f64>| -> Vec<f64> {
            let all: f64 = of.values().sum::<f64>().max(1.0);
            let mut out = vec![0f64; size];
            of.iter().filter_map(|(c, k)| Some((codes.get(c)?, k))).for_each(|(i, k)| out[*i as usize] += k / all);
            out.into_iter().map(|q| q.max(1e-5)).collect()
        };
        let (q, q0) = (part(&n), part(&n0));
        let mut l = Letters { size, codes, inside: vec![-2.5; size * size], first: vec![-4.0; size * size], gap: vec![-1.6; size], ..Default::default() };
        l.coded = words.text.iter().map(|c| l.codes.get(c).copied().unwrap_or(0)).collect();
        for i in 1..size {
            for j in 1..size {
                if [i, j].iter().all(|x| most.get(x - 1).is_some_and(|c| is_vowel(c.0))) {
                    l.inside[i * size + j] = -0.5;
                }
            }
            l.inside[i * size + i] = (-q[i].ln() - 0.3).min(5.0) as f32;
            l.first[i * size + i] = (-q0[i].ln() - 0.3).min(5.0) as f32;
        }
        // Pairs that two dictionaries give a common text, or one where there are few such.
        let pairs = |two: bool| -> Vec<(u32, u32)> {
            gather(share(threads, words.len(), 1024, Vec::new, |out, a| {
                let a = a as u32;
                out.extend(t.links.of(a).filter(|(b, n)| *b > a && (*n >= 2) == two).map(|(b, _)| (a, b)));
            }))
        };
        let mut akin = pairs(true);
        if akin.len() < 20_000 {
            akin.extend(pairs(false));
        }
        akin.sort_by_cached_key(|(a, b)| mix((*a as u64) << 32 | *b as u64));
        akin.truncate(SAMPLE);
        let other: Vec<(u32, u32)> = (0..akin.len()).map(|i| (akin[i].0, akin[(i + 1) % akin.len()].1)).filter(|(a, b)| a != b && t.links.get(*a, *b).is_none()).collect();
        if other.len() < 100 {
            l.chance = (0..400).map(|k| k as f32 / 10.0).collect();
            return l;
        }
        for round in 0.. {
            let far: Vec<f32> = fill(threads, other.len(), |i| l.of(t, other[i].0, other[i].1).0);
            l.chance = chance(&far);
            if round == ROUNDS {
                break;
            }
            let near: Vec<f32> = fill(threads, akin.len(), |i| l.of(t, akin[i].0, akin[i].1).0);
            // How many of the pairs with such a score are more than chance.
            let half = |of: &[f32]| {
                let mut h = [0f64; 41];
                of.iter().for_each(|v| h[((v * 2.0) as usize).min(40)] += 1.0 / of.len() as f64);
                h
            };
            let (hp, hn) = (half(&near), half(&far));
            let noise = (hp[..3].iter().sum::<f64>() / hn[..3].iter().sum::<f64>().max(1e-9)).min(1.0);
            let mut sure = [0f64; 41];
            let mut last = 0f64;
            for k in 0..41usize {
                let around = k.saturating_sub(1)..(k + 2).min(41);
                let (a, b) = (hp[around.clone()].iter().sum::<f64>(), hn[around].iter().sum::<f64>());
                if a > 0.0 {
                    last = last.max(1.0 - noise * b / a).min(1.0);
                }
                sure[k] = last;
            }
            let counted = share(threads, akin.len(), 64, || (vec![0f64; size * size], vec![0f64; size * size], vec![0f64; size]), |(inside, first, gap), i| {
                let g = sure[((near[i] * 2.0) as usize).min(40)];
                if g < 0.05 {
                    return;
                }
                let (a, b) = akin[i];
                let (_, s, r) = l.of(t, a, b);
                for (k, (x, y)) in l.path(&l.code(t, a)[s..], &l.code(t, b)[r..]).into_iter().enumerate() {
                    let (x, y) = (x as usize, y as usize);
                    if x > 0 && y > 0 {
                        let to = if k == 0 { &mut *first } else { &mut *inside };
                        to[x * size + y] += g / 2.0;
                        to[y * size + x] += g / 2.0;
                    } else {
                        gap[x + y] += g;
                    }
                }
            });
            let add = |of: &dyn Fn(&(Vec<f64>, Vec<f64>, Vec<f64>)) -> &Vec<f64>| -> Vec<f64> {
                (0..of(&counted[0]).len()).map(|i| counted.iter().map(|c| of(c)[i]).sum()).collect()
            };
            let (inside, first, gap) = (add(&|c| &c.0), add(&|c| &c.1), add(&|c| &c.2));
            let all: f64 = inside.iter().sum::<f64>() + gap.iter().sum::<f64>();
            let all0: f64 = first.iter().sum();
            const M: f64 = 3000.0;
            for x in 1..size {
                for y in 1..size {
                    let (i, same) = (x * size + y, (x == y) as u8 as f64);
                    l.inside[i] = ((inside[i] + M * 0.12 * q[x] * q[y] + same * M * 0.02 * q[x]) / (all + M * 0.14) / (q[x] * q[y])).ln().clamp(-4.5, 5.0) as f32;
                    l.first[i] = ((first[i] + M * 0.1 * q0[x] * q0[y] + same * M * 0.1 * q0[x]) / (all0 + M * 0.2) / (q0[x] * q0[y])).ln().clamp(-4.5, 5.5) as f32;
                }
                l.gap[x] = (((gap[x] + 10.0 * q[x]) / (all + 20.0) / (q[x] * 0.5)).ln() - 0.7).clamp(-4.0, -0.2) as f32;
            }
        }
        l
    }
}
/// How surprising each tenth of a score is, by what unrelated words get.
fn chance(far: &[f32]) -> Vec<f32> {
    const N: usize = 400;
    let mut h = [0f64; N];
    far.iter().for_each(|v| h[((v * 10.0) as usize).min(N - 1)] += 1.0);
    let all = far.len() as f64;
    let (mut sum, mut out) = (0.0, vec![0f32; N]);
    for k in (0..N).rev() {
        sum += h[k];
        out[k] = -((sum + 0.5) / (all + 1.0)).ln() as f32;
    }
    // Where there are too few of them the line goes on as before.
    let end = (0..N).rev().find(|k| out[*k] <= (all / 30.0).ln() as f32).unwrap_or(0);
    let from = end.saturating_sub(30);
    let slope = if end > from { (out[end] - out[from]) / (end - from) as f32 } else { 0.1 };
    (end + 1..N).for_each(|k| out[k] = out[end] + slope * (k - end) as f32);
    out
}

/// One list of words out of many.
pub fn merge(lists: &[Words]) -> Words {
    let mut heap: BinaryHeap<Reverse<(&[u16], usize, usize)>> = lists.iter().enumerate().filter(|l| !l.1.is_empty()).map(|(i, l)| Reverse((l.get(0), i, 0))).collect();
    let mut words = Words::default();
    while let Some(mut top) = heap.peek_mut() {
        let Reverse((w, i, n)) = *top;
        words.push(w);
        if n + 1 < lists[i].len() {
            *top = Reverse((lists[i].get(n + 1), i, n + 1));
        } else {
            PeekMut::pop(top);
        }
    }
    words
}

/// What an article may state of two words: one is a form of the other, one explains the other, they have one root, they
/// mean something alike or belong to one thing, or it only leads from one to the other.
pub const FORM: u8 = 0;
pub const EXPLAINS: u8 = 1;
pub const FAMILY: u8 = 2;
pub const MEANING: u8 = 3;
pub const OTHER: u8 = 4;
/// Which of them any dictionary states of a pair, a bit for each.
#[derive(Clone, Copy, Default)]
pub struct Stated(u8);
impl Stated {
    /// `all`: the kinds, each as often as it comes.
    pub fn new(all: impl Iterator<Item = u8>) -> Stated {
        Stated(all.fold(0, |s, kind| s | 1 << kind))
    }
    pub(super) fn says(self, kind: u8) -> bool {
        self.0 >> kind & 1 != 0
    }
}

/// The longest beginning that is taken away from words.
const LONGEST: usize = 7;
/// A beginning that is more than its letters.
#[derive(Clone, Copy)]
struct Start {
    /// How much oftener it leaves a word when it is taken away than other letters do, as the logarithm of the odds.
    odds: f32,
    /// The same of how often other sure beginnings stand before what it leaves.
    friends: f32,
    /// How few words begin with it, as minus the logarithm of their part.
    rare: f32,
}
/// Finds them: "ver" leaves a word far oftener than "vel" does. "con" often leaves none, but "ceive" stands behind "re" and
/// "de" too, and nothing like that is behind "st" or "ch". Short rests are words by chance more often than long ones, so each
/// length has its own chance, and what all lengths say is put together as Mantel and Haenszel do it.
fn beginnings(words: &Words, table: &Table, threads: usize) -> Texts<Vec<u16>, Start> {
    /// So many words are looked at, and so many beginnings are kept: the ones with the most words behind them.
    const SAMPLE: usize = 200_000;
    const MOST: usize = 300;
    /// The company that others are known by: so many, and how sure they have to be.
    const COMPANY: usize = 150;
    const SURE: f32 = 1.2;
    const LENGTHS: usize = 5;
    /// A word without its first letters: the hashes of these and of the rest, and which chance the rest has.
    struct Cut {
        start: u64,
        rest: u64,
        word: u32,
        k: u8,
        length: u8,
    }
    let least = knob("odds", 0.4);
    let step = words.len().div_ceil(SAMPLE).max(1);
    let cut = |i: usize| {
        let w = words.get(i);
        (2..=LONGEST.min(w.len().saturating_sub(SHORT))).map(move |k| {
            let length = (w.len() - k - SHORT).min(LENGTHS - 1) as u8;
            Cut { start: mix(sum(&w[..k])), rest: sum(&w[k..]), word: i as u32, k: k as u8, length }
        })
    };
    let mut cuts: Vec<Cut> = (0..words.len()).step_by(step).flat_map(cut).collect();
    cuts.sort_unstable_by_key(|c| (c.start, c.word));
    let groups: Vec<&[Cut]> = cuts.chunk_by(|a, b| a.start == b.start).collect();
    // For each beginning how many words are as they should be, and the odds of that.
    let marks = |right: &(dyn Fn(&Cut) -> bool + Sync)| -> Vec<(usize, f32)> {
        let yes = fill(threads, cuts.len(), |i| right(&cuts[i]));
        let mut all = [(0.0f32, 0.0f32); LENGTHS];
        for (c, yes) in cuts.iter().zip(&yes) {
            let a = &mut all[c.length as usize];
            *a = (a.0 + 1.0, a.1 + *yes as u8 as f32);
        }
        let chance = all.map(|(n, y)| (y / n.max(1.0)).clamp(0.01, 0.98));
        let mut from = 0;
        groups.iter().map(|g| {
            let (mut n, mut more, mut less) = (0, 0.5f32, 0.5f32);
            for (c, yes) in g.iter().zip(&yes[from..]) {
                let p = chance[c.length as usize];
                if *yes {
                    (n, more) = (n + 1, more + 1.0 - p);
                } else {
                    less += p;
                }
            }
            from += g.len();
            (n, (more / less).ln())
        }).collect()
    };
    let enough = |n: usize| n >= 3 && n * step >= 10;
    let left = marks(&|c| table.get(c.rest).is_some());
    let mut sure: Vec<(usize, u64)> = groups.iter().zip(&left).filter(|(_, l)| l.0 >= 5 && enough(l.0) && l.1 >= SURE).map(|(g, l)| (l.0, g[0].start)).collect();
    sure.sort_unstable_by(|a, b| b.cmp(a));
    let sure: Map<()> = sure.iter().take(COMPANY).map(|s| (s.1, ())).collect();
    // What stands behind these: the one that it was seen with, or 0 if there are more.
    let mut behind: Map<u64> = Map::default();
    for c in (0..words.len()).flat_map(cut).filter(|c| sure.contains_key(&c.start)) {
        let with = behind.entry(mix(c.rest)).or_insert(c.start);
        if *with != c.start {
            *with = 0;
        }
    }
    let friends = marks(&|c| behind.get(&mix(c.rest)).is_some_and(|with| *with != c.start));
    let mut out: Vec<(usize, Vec<u16>, Start)> = Vec::new();
    for ((g, (n, odds)), (_, friends)) in groups.iter().zip(left).zip(friends) {
        if enough(n) && odds + friends >= least {
            let rare = -(g.len() as f32 * step as f32 / words.len() as f32).ln();
            out.push((n, words.get(g[0].word as usize)[..g[0].k as usize].to_vec(), Start { odds, friends, rare }));
        }
    }
    out.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    out.truncate(MOST);
    out.into_iter().map(|(_, w, s)| (w, s)).collect()
}

/// All that is known of the words of one language.
pub struct Tongue {
    pub words: Words,
    /// How some of them are written with "ß" where they have "ss" here.
    pub sharp: Vec<(u32, String)>,
    /// How many dictionaries have each word, and how many there are.
    pub known: Vec<u8>,
    dicts: f32,
    /// Numbers of words in their order from the ends.
    back: Vec<u32>,
    rules: Rules,
    table: Table,
    /// Usual beginnings, and which of them each word has, see [`lengths`].
    usual: Texts<Vec<u16>, Start>,
    strips: Vec<u8>,
    /// Where each word may be cut so that a word is left, and how many words end with it.
    tails: Vec<u64>,
    ends: Vec<u32>,
    /// How many letters each word has in common with the one before it.
    next: Vec<u8>,
    pub masks: Masks,
    pub links: Pairs<u8>,
    /// Words that are forms of others, as dictionaries lead from the ones to the articles of the others.
    pub forms: Pairs<Link>,
    /// The word that each one is a form of, or [`super::forms::NONE`]. Empty as long as nobody has asked.
    pub main: Vec<u32>,
    /// What articles state of two words: [`FORM`] and its neighbours.
    pub stated: Pairs<Stated>,
    pub turns: Turns,
    /// Roots that stand apart in the words, if the language has such ones.
    pub radicals: Option<Radicals>,
    /// How the words are written, as far as that is known.
    pub twins: Twins,
    /// The signs of Chinese that their syllables stand for.
    pub roots: Roots,
    pub(super) letters: Letters,
    /// First letters of the roots of a word, and those that may take turns with them, as bits.
    heads: Vec<u64>,
    likes: Vec<u64>,
    /// How alike two words have to be to be looked at for their texts alone, and how much both have to be together.
    wanted: [f32; 2],
}
/// How a pair came to be looked at.
const LETTERS: u16 = 1;
const TEXTS: u16 = 2;
const STATED: u16 = 8;
const TURNED: u16 = 16;
const ROOT: u16 = 32;
const START_ONLY: u16 = 64;
/// One root stands apart in both: see [`Radicals`], and how likely this has to be.
const WITHIN: u16 = 256;
const APART: f32 = 0.25;
/// One word is a part of the other, and the rest is a word or usual in such a place.
const FITS: u16 = 4;
#[derive(Clone, Copy)]
struct Candidate {
    word: u32,
    from: u16,
    sure: f32,
    way: Way,
    compound: bool,
    /// How often what the two do not share takes such a place, and how often it would by chance.
    seen: [f32; 2],
}
const NEVER: f32 = -9.0;
/// The least that is told of a pair that the letters speak for.
const WORST: f32 = -7.0;

impl Tongue {
    pub fn new(words: Words, known: Vec<u8>, dicts: usize, threads: usize) -> Tongue {
        let mut learner = family::Learner::new(words);
        while learner.step() < 1.0 {}
        let (words, rules, back) = learner.finish();
        let n = words.len();
        let mut table = Table::new(n);
        (0..n).for_each(|i| table.put(sum(words.get(i)), i as u32));
        let usual = beginnings(&words, &table, threads);
        let strips = fill(threads, n, |i| {
            let w = words.get(i);
            (2..=LONGEST.min(w.len().saturating_sub(SHORT))).filter(|k| usual.contains_key(&w[..*k])).fold(0u8, |b, k| b | 1 << (k - 2))
        });
        let ends: Vec<AtomicU32> = (0..n).map(|_| AtomicU32::new(1)).collect();
        let tails = fill(threads, n, |i| {
            let w = words.get(i);
            let (mut h, mut out) = (0u64, 0u64);
            for k in (1..w.len()).rev() {
                h = h.wrapping_mul(BASE).wrapping_add(w[k] as u64 + 1);
                if w.len() - k >= SHORT {
                    if let Some(c) = table.get(h) {
                        ends[c as usize].fetch_add(1, Relaxed);
                        out |= 1 << k;
                    }
                }
            }
            out
        });
        let next = fill(threads, n, |i| if i == 0 { 0 } else { common(words.get(i - 1), words.get(i)) as u8 });
        let ends = ends.into_iter().map(|x| x.into_inner()).collect();
        Tongue { words, sharp: vec![], known, dicts: dicts.max(1) as f32, back, rules, table, usual, strips, tails, ends, next, masks: Masks::default(), links: Pairs::default(), forms: Pairs::default(), main: vec![], stated: Pairs::default(), turns: Turns::default(), radicals: None, twins: Twins::default(), roots: Roots::default(), letters: Letters::default(), heads: vec![], likes: vec![], wanted: [knob("clear", 1.6), knob("enough", 5.5)] }
    }
    /// Whether a word is nothing but a form of another one.
    pub fn is_form(&self, w: u32) -> bool {
        self.main.get(w as usize).is_some_and(|m| *m != super::forms::NONE)
    }
    /// The masks and the links have to be there.
    pub fn learn(&mut self, threads: usize) {
        // Letters that take turns as seldom as that are not laid side by side.
        let seldom = knob("seldom", -2.5);
        self.turns = Turns::learn(self, threads);
        let (apart, radicals) = Radicals::find(&self.words, &self.known, threads);
        done(&format!("{:.1} % of its usual words have roots that change inside{}", 100.0 * apart, radicals.as_ref().map_or(String::new(), |r| format!(", {} roots stand apart", r.len()))));
        self.radicals = radicals;
        self.letters = Letters::learn(self, threads);
        let l = &self.letters;
        let like: Vec<u64> = (0..l.size).map(|x| (0..l.size).filter(|y| x == *y || l.first[x * l.size + y] >= seldom).fold(0, |b, y| b | 1 << (y % 64))).collect();
        let heads: Vec<u64> = fill(threads, self.words.len(), |w| {
            let code = l.code(self, w as u32);
            std::iter::once(0).chain(lengths(self.strips[w])).fold(0, |b, k| b | 1 << (code[k] % 64))
        });
        self.likes = heads.iter().map(|h| bits(*h).fold(0, |b, x| b | (x..l.size).step_by(64).fold(0, |b, x| b | like[x]))).collect();
        self.heads = heads;
    }
    pub fn text(&self, w: u32) -> String {
        plain(self.words.get(w as usize))
    }
    /// How likely two words are akin when the signs of Chinese are known that they are made of: see [`guard`].
    pub fn guard(&self, a: u32, b: u32, p: f32) -> f32 {
        if self.roots.is_empty() {
            return p;
        }
        let of = |w: u32| (self.words.get(w as usize), self.roots.of(w));
        guard(p, of(a), of(b))
    }
    /// See [`keys`].
    pub fn keys(&self, key: impl Fn(&str) -> u64 + Sync, threads: usize) -> Vec<u64> {
        keys(&self.words, key, threads)
    }
    /// How large the collection is, by [`SIZE`]. What three of a hundred dictionaries say is not what one of one says.
    pub(super) fn size(&self) -> [f32; SIZE.len()] {
        [self.dicts, self.masks.weights.len() as f32]
    }
    /// By the hash that [`hashed`] gives.
    pub fn by_hash(&self, h: u64) -> Option<u32> {
        self.table.get(h)
    }
    pub fn find(&self, word: &[u16]) -> Option<u32> {
        self.table.get(sum(word)).filter(|i| self.words.get(*i as usize) == word)
    }
    /// Places in the order from the ends of the words that end with these letters.
    fn ending(&self, with: &[u16]) -> Range<usize> {
        let word = |i: usize| self.words.get(self.back[i] as usize);
        let from = first(0, self.back.len(), |i| word(i).iter().rev().cmp(with.iter().rev()) == Ordering::Less);
        from..first(from, self.back.len(), |i| word(i).ends_with(with))
    }

    /// How likely two words are akin because one root stands apart in both.
    pub fn rooted(&self, a: u32, b: u32) -> f32 {
        self.radicals.as_ref().map_or(0.0, |r| r.part(a, b))
    }

    /// Whether a dictionary gives two words a rare text in common.
    fn linked(&self, a: u32, b: u32) -> f32 {
        self.links.get(a, b).is_some() as u8 as f32
    }

    /// The logarithm of the odds that two words are akin, quickly.
    fn kin(&self, a: u32, b: u32) -> f32 {
        let (score, pa, pb) = self.letters.of(self, a, b);
        let surprise = self.letters.surprise(score);
        if surprise < 1.2 {
            return -5.0;
        }
        let (x, y) = (self.words.get(a as usize), self.words.get(b as usize));
        let (both, times) = (self.masks.count(a, b) as f32, self.links.get(a, b).unwrap_or(0) as f32);
        let own = ((both > 0.0) as u8 as f32, self.linked(a, b));
        let whole = self.turns.hit(x, y, own);
        let part = if pa + pb > 0 { self.turns.hit(&x[pa..], &y[pb..], if pa == pb { own } else { (0.0, 0.0) }) } else { whole };
        let rate = |(t, l): (f32, f32)| (l + 0.12) / (t + 4.0);
        let r = rate(whole).max(rate(part));
        let least = x.len().min(y.len()) as f32;
        -1.7762 + 0.4486 * surprise - 0.5240 * surprise.min(3.0) + 0.2869 * score / least + 0.4095 * (r / (1.0 - r)).ln() + 0.0205 * whole.1.max(part.1).ln_1p() - 0.1031 * both.min(6.0)
            + 1.2795 * times.ln_1p() - 1.1927 * times / (both + 1.0) + if times > 0.0 { 0.0 } else { 0.0739 * both.min(6.0) } + 0.0438 * (pa != pb) as u8 as f32
            + 0.4567 * common(x, y) as f32 / least + 0.0211 * least.min(8.0)
    }
    /// Words that have something else instead of an ending of this one.
    fn by_turns(&self, w: u32, f: &mut impl FnMut(u32)) {
        let x = self.words.get(w as usize);
        let n = x.len();
        let up = &powers()[0];
        for k in n.saturating_sub(REST).max(1)..=n {
            let Some(others) = self.turns.others.get(&sum(&x[k..]).wrapping_add((n - k) as u64)) else { continue };
            let stem = sum(&x[..k]);
            others.iter().filter_map(|o| self.table.get(stem.wrapping_add(up[k].wrapping_mul(o.hash)))).filter(|c| *c != w).for_each(&mut *f);
        }
    }
    /// The nearest relatives of the words that `used` has, for the sake of other languages: the lesser one first.
    pub fn kins(&self, used: &[u64], threads: usize) -> Vec<(u32, u32, f32)> {
        let (most, least) = (knob("kins", 8.0) as usize, knob("least", -1.1));
        let mut all = gather(share(threads, self.words.len(), 256, Vec::new, |out: &mut Vec<(u32, u32, f32)>, w| {
            if used.get(w / 64).is_none_or(|x| x >> (w % 64) & 1 == 0) {
                return;
            }
            let w = w as u32;
            let mut found: Vec<u32> = self.links.of(w).map(|x| x.0).collect();
            self.by_turns(w, &mut |c| found.push(c));
            found.sort_unstable();
            found.dedup();
            let mut sure: Vec<(f32, u32)> = found.into_iter().map(|c| (self.kin(w, c), c)).filter(|x| x.0 >= least).collect();
            sure.sort_by(|a, b| b.0.total_cmp(&a.0));
            out.extend(sure.into_iter().take(most).map(|(z, c)| (w.min(c), w.max(c), 1.0 / (1.0 + (-z).exp()))));
        }));
        all.sort_unstable_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(b.2.total_cmp(&a.2)));
        all.dedup_by_key(|x| (x.0, x.1));
        all
    }
}

/// Texts whose words are akin in their own language. Those of forty languages stay in memory while webs are made, so a pair has four
/// bytes: it stands with the lesser one of its texts.
#[derive(Default)]
pub struct Kins {
    /// All of them, in order.
    pub texts: Vec<u64>,
    /// Where the others of each begin.
    from: Vec<u32>,
    /// The place of the other one, and in the last byte how likely they are akin.
    to: Vec<u32>,
}
impl Kins {
    pub fn new(mut all: Vec<(u64, u64, f32)>) -> Kins {
        all.iter_mut().filter(|k| k.0 > k.1).for_each(|k| *k = (k.1, k.0, k.2));
        all.sort_unstable_by_key(|k| (k.0, k.1));
        let mut texts: Vec<u64> = all.iter().flat_map(|k| [k.0, k.1]).collect();
        texts.sort_unstable();
        texts.dedup();
        texts.shrink_to_fit();
        // There are fewer words than that.
        debug_assert!(texts.len() < 1 << 24);
        let (mut from, mut to) = (Vec::with_capacity(texts.len() + 1), Vec::with_capacity(all.len()));
        let mut rest = all.iter().peekable();
        for text in &texts {
            from.push(to.len() as u32);
            while let Some(k) = rest.next_if(|k| k.0 == *text) {
                let at = texts.binary_search(&k.1).unwrap_or_default();
                to.push((at as u32) << 8 | (k.2 * 255.0).round() as u32);
            }
        }
        from.push(to.len() as u32);
        Kins { texts, from, to }
    }
    pub fn len(&self) -> usize {
        self.to.len()
    }
    pub fn is_empty(&self) -> bool {
        self.to.is_empty()
    }
    fn others(&self, at: usize) -> impl Iterator<Item = (u64, f32)> + '_ {
        self.to[self.from[at] as usize..self.from[at + 1] as usize].iter().map(|x| (self.texts[(x >> 8) as usize], (x & 255) as f32 / 255.0))
    }
    /// Each text with those that it is akin to.
    pub fn runs(&self) -> impl Iterator<Item = (u64, impl Iterator<Item = (u64, f32)> + '_)> + '_ {
        (0..self.texts.len()).filter(|i| self.from[*i] < self.from[i + 1]).map(|i| (self.texts[i], self.others(i)))
    }
    /// How likely two of them are akin.
    pub fn get(&self, a: u64, b: u64) -> f32 {
        let at = self.texts.binary_search(&a.min(b)).ok();
        at.and_then(|i| self.others(i).find(|o| o.0 == a.max(b))).map_or(0.0, |o| o.1)
    }
}

/// What one dictionary has for a pair of words, in tenths.
#[derive(Clone, Copy)]
pub struct Hint {
    pub(super) pair: u64,
    pub(super) source: u16,
    /// How rare the texts are that both have.
    pub(super) text: u8,
    /// How rare texts are that are akin, and how likely these are that.
    pub(super) kin: u8,
    pub(super) likely: u8,
    pub(super) surprise: u8,
}
/// More words than that have a text that says little of them.
pub(super) const CROWD: f32 = 40.0;
/// From here on a dictionary speaks for a pair.
const SAID: f32 = 3.0;
const KIN: f32 = 1.5;
/// `among`: only pairs with one of these words, as all of them at once may take too much memory.
pub fn hints(t: &Tongue, s: &Voice, number: usize, kins: &[&Kins], among: &Range<u32>) -> Vec<Hint> {
    let (crowd, beside) = (knob("crowd", CROWD) as usize, knob("beside", CROWD) as usize);
    let mut all: Vec<(u64, f32, f32)> = Vec::new();
    let near = |a: u32, b: u32| t.likes[a as usize] & t.heads[b as usize] != 0 && (among.contains(&a) || among.contains(&b));
    let pair = |a: u32, b: u32| (a.min(b) as u64) << 32 | a.max(b) as u64;
    for g in s.groups().filter(|g| (2..=crowd).contains(&g.len())) {
        let rare = (s.n / g.len() as f32).ln();
        for (i, a) in g.iter().map(|f| word_of(*f)).enumerate() {
            all.extend(g[i + 1..].iter().map(|f| word_of(*f)).filter(|b| near(a, *b)).map(|b| (pair(a, b), rare, 0.0)));
        }
    }
    let (mut one, mut other) = (Vec::new(), Vec::new());
    for (text, others) in kins.iter().flat_map(|k| k.runs()) {
        s.group(text, &mut one);
        if one.is_empty() || one.len() > beside {
            continue;
        }
        for (text, likely) in others {
            s.group(text, &mut other);
            let rare = (s.n / (one.len() + other.len()) as f32).ln() * likely;
            if other.is_empty() || other.len() > beside || rare < 1.0 {
                continue;
            }
            for a in one.iter().filter(|a| other.binary_search(a).is_err()) {
                all.extend(other.iter().filter(|b| near(*a, **b) && one.binary_search(b).is_err()).map(|b| (pair(*a, *b), rare, likely)));
            }
        }
    }
    all.sort_unstable_by_key(|x| x.0);
    let tenth = |x: f32| (x * 10.0).round().clamp(0.0, 255.0) as u8;
    let mut out = Vec::new();
    for run in all.chunk_by(|a, b| a.0 == b.0) {
        let (mut text, mut kin) = ([0f32; 2], (0f32, 0f32));
        for (_, rare, likely) in run {
            if *likely > 0.0 {
                if *rare > kin.0 {
                    kin = (*rare, *likely);
                }
            } else if *rare > text[0] {
                text = [*rare, text[0]];
            } else {
                text[1] = text[1].max(*rare);
            }
        }
        let text = text[0] + 0.5 * text[1];
        if text < 2.0 && kin.0 < 1.0 {
            continue;
        }
        let surprise = t.letters.surprise(t.letters.of(t, (run[0].0 >> 32) as u32, run[0].0 as u32).0);
        if surprise >= 1.2 {
            out.push(Hint { pair: run[0].0, source: number as u16, text: tenth(text), kin: tenth(kin.0), likely: (kin.1 * 255.0) as u8, surprise: tenth(surprise) });
        }
    }
    out
}

/// What all dictionaries have for a pair, each by its weight. The numbers take a byte each.
#[derive(Clone, Copy, Default)]
pub struct Told([u8; 11]);
/// What the bytes stand for: how many say it, the sum of what they say, the best and the next one; the same through
/// kins with how likely those are; how many say either; languages; surprise.
const STEPS: [f32; 11] = [0.05, 0.5, 0.1, 0.1, 0.05, 0.5, 0.1, 1.0 / 255.0, 0.05, 0.05, 0.1];
impl Told {
    pub(super) fn get(&self, i: usize) -> f32 {
        self.0[i] as f32 * STEPS[i]
    }
}
/// `sources`: the weight of each and the number of the language that it leads to.
pub fn told(words: usize, mut hints: Vec<Hint>, sources: &[(f32, usize)], threads: usize) -> Pairs<Told> {
    /// So many hints for a thread at a time, and the rest of the last pair.
    const AT_ONCE: usize = 100_000;
    type Pieces = Vec<(usize, Vec<(u32, u32, Told)>)>;
    hints.sort_unstable_by_key(|h| h.pair);
    let sum = |run: &[Hint]| {
        let (mut x, mut languages) = ([0f32; 11], 0u64);
        for h in run {
            let (weight, to) = sources[h.source as usize];
            let (text, kin) = (h.text as f32 / 10.0, h.kin as f32 / 10.0);
            let (said, akin) = (text >= SAID, kin >= KIN);
            x[0] += if said { weight } else { 0.0 };
            x[1] += weight * text;
            (x[2], x[3]) = if text > x[2] { (text, x[2]) } else { (x[2], x[3].max(text)) };
            x[4] += if akin { weight } else { 0.0 };
            x[5] += weight * kin;
            (x[6], x[7]) = (x[6].max(kin), x[7].max(h.likely as f32 / 255.0));
            if said || akin {
                x[8] += weight;
                languages |= 1 << (to % 64);
            }
        }
        (x[9], x[10]) = (languages.count_ones() as f32, run[0].surprise as f32 / 10.0);
        Told(std::array::from_fn(|i| (x[i] / STEPS[i]).round().clamp(0.0, 255.0) as u8))
    };
    let mut cuts = vec![0];
    while cuts[cuts.len() - 1] < hints.len() {
        let mut to = (cuts[cuts.len() - 1] + AT_ONCE).min(hints.len());
        while to < hints.len() && hints[to].pair == hints[to - 1].pair {
            to += 1;
        }
        cuts.push(to);
    }
    let parts = share(threads, cuts.len() - 1, 1, Pieces::new, |out, i| {
        let runs = hints[cuts[i]..cuts[i + 1]].chunk_by(|a, b| a.pair == b.pair);
        out.push((i, runs.map(|r| ((r[0].pair >> 32) as u32, r[0].pair as u32, sum(r))).collect()));
    });
    drop(hints);
    // Gone through several times, but added up once.
    let mut all = gather(parts);
    all.sort_unstable_by_key(|p| p.0);
    Pairs::new(words, || all.iter().flat_map(|p| p.1.iter().copied()))
}

/// How many numbers a pair of words is judged by, and what they are called.
pub const NUMBERS: usize = 51;
pub const NAMES: [&str; NUMBERS] = [
    "none", "z", "after", "before", "turn", "front", "comp", "least", "gap", "start", "dfw", "dfc", "su", "al", "pa", "pb", "samep", "t1", "r1", "l1", "t2", "r2", "l2", "tt", "rt", "nb", "nw", "fw", "aw",
    "mw", "mw2", "nk", "fk", "ak", "mk", "pk", "any", "none_of", "langs", "named", "example", "form", "often", "odds", "whole", "cut", "support", "rare",
    "family", "meaning", "trust",
];
pub struct Item {
    pub word: u32,
    pub from: u16,
    pub x: [f32; NUMBERS],
    pub hints: Hints,
}

impl Tongue {
    /// What may be akin to a word, once each. Longer words that a word begins or ends are found from their side.
    fn candidates(&self, w: u32, told: &Pairs<Told>, out: &mut Vec<Candidate>) {
        /// Neighbours in the list that are looked at on each side.
        const NEAR: usize = 150;
        const LEAST: f32 = -2.0;
        /// A beginning or an ending is usual from here on: three times, and a tenth of the words that could have it.
        const OFTEN: f32 = 1.1;
        const CHANCE: f32 = -2.3;
        let [clear, enough] = self.wanted;
        out.clear();
        let [up, down] = powers();
        let x = self.words.get(w as usize);
        let n = x.len();
        let tails = self.tails[w as usize];
        let (mut pre, mut suf) = ([0u64; LONG + 1], [0u64; LONG + 1]);
        let mut heads = 0u64;
        for k in 0..n {
            pre[k + 1] = pre[k].wrapping_add((x[k] as u64 + 1).wrapping_mul(up[k]));
            if (SHORT..n).contains(&(k + 1)) && self.table.get(pre[k + 1]).is_some() {
                heads |= 1 << (k + 1);
            }
        }
        for k in (0..n).rev() {
            suf[k] = suf[k + 1].wrapping_mul(BASE).wrapping_add(x[k] as u64 + 1);
        }
        // Of two words, one of which begins or ends the other, the longer one judges both.
        let over = |word: u32| {
            let c = self.words.get(word as usize);
            c.len() > n && (c.starts_with(x) || c.ends_with(x))
        };
        let push = |out: &mut Vec<Candidate>, word: u32, from: u16| {
            if !over(word) {
                out.push(Candidate { word, from, sure: NEVER, way: Way::Front, compound: false, seen: [0.0; 2] });
            }
        };

        // How many words begin with the same letters, and how many would by chance.
        let crowd = self.rules.crowds(x, false);
        let mut many = [1usize; LONG + 1];
        let mut range = 0..self.words.len();
        for p in SHORT..=n {
            let from = first(range.start, range.end, |i| self.words.get(i) < &x[..p]);
            range = from..first(from, range.end, |i| self.words.get(i).starts_with(&x[..p]));
            many[p] = range.len();
            if range.len() < 2 {
                break;
            }
        }

        // Neighbours in the list. `seen`: with so many letters in common all were looked at.
        let mut seen = SHORT;
        let mut inner: Vec<(usize, usize)> = Vec::new();
        for back in [false, true] {
            let (mut p, mut i) = (n, w as usize);
            for k in 0.. {
                if back {
                    p = p.min(self.next[i] as usize);
                    i = i.wrapping_sub(1);
                } else {
                    i += 1;
                    p = p.min(self.next.get(i).map_or(0, |x| *x as usize));
                }
                if p < SHORT {
                    break;
                }
                if k == NEAR {
                    seen = seen.max(p + 1);
                    break;
                }
                let c = self.words.get(i);
                let m = c.len();
                if p == n || p == m || n - p > 9 || m - p > 9 || p * 100 < 45 * n.min(m) {
                    continue;
                }
                // Words that share only a part of a compound or a beginning are not akin.
                let apart = |i: usize| p - i < SHORT || (p - i) * 100 < 45 * (n - i).min(m - i);
                let ends = self.rules.end(p, &x[p..], &c[p..]);
                let sure = if bits(tails & self.tails[i] & ((1 << p) - 1)).any(apart) { NEVER } else { turned(n, m, p, ends, many[p], heads >> p & 1 != 0, crowd[p]) };
                if sure >= family::SURE && m < n {
                    inner.push((p, i));
                }
                if sure >= LEAST {
                    out.push(Candidate { word: i as u32, from: LETTERS, sure, way: Way::Turn, compound: false, seen: [ends.times, ends.times - ends.chance] });
                }
                let (tested, linked) = self.turns.hit(x, c, (0.0, 0.0));
                if linked >= 2.0 && linked >= 0.12 * tested {
                    push(out, i as u32, TURNED);
                }
            }
        }
        // Where too many begin alike, only what is known to take turns.
        for k in n.saturating_sub(REST).max(1)..seen.min(n + 1) {
            let others = self.turns.others.get(&suf[k].wrapping_add((n - k) as u64));
            for c in others.into_iter().flatten().filter_map(|o| self.table.get(pre[k].wrapping_add(up[k].wrapping_mul(o.hash)))).filter(|c| *c != w) {
                push(out, c, TURNED);
            }
        }

        // Words that this one begins or ends with.
        let joints = &self.rules.joints;
        let elsewhere = |at: usize| heads & tails & !(1 << at) != 0;
        let add = |out: &mut Vec<Candidate>, word: u32, sure: f32, way: Way, fits: bool, compound: bool, rest: Seen| {
            let fits = fits || compound || rest.times >= OFTEN && rest.times - rest.chance >= CHANCE;
            if sure >= LEAST || fits {
                let from = if fits { LETTERS | FITS } else { LETTERS };
                out.push(Candidate { word, from, sure: sure.max(WORST), way, compound, seen: [rest.times, rest.times - rest.chance] });
            }
            let (tested, linked) = self.turns.hit(x, self.words.get(word as usize), (0.0, 0.0));
            if linked >= 2.0 && linked >= 0.12 * tested {
                push(out, word, TURNED);
            }
        };
        for p in bits(heads) {
            let Some(c) = self.table.get(pre[p]) else { continue };
            let rest = &x[p..];
            let (mut tail, mut whole) = (p, tails >> p & 1 != 0);
            if !whole && p >= PART {
                if let Some(j) = joints.iter().find(|j| rest.starts_with(j) && rest.len() >= j.len() + PART && tails >> (p + j.len()) & 1 != 0) {
                    (tail, whole) = (p + j.len(), true);
                }
            }
            let other = whole.then(|| (n - tail, self.rules.start(&x[..p], n - tail)));
            let seen = self.rules.end(p, &[], rest);
            let z = grown(p, n - p, seen, other, many[p], crowd[p], &AFTER);
            let nearer = || inner.iter().any(|(q, i)| *q > p && self.tails[*i] >> p & 1 == 0);
            let sure = weighed(z, p, if whole { n - tail } else { 0 }, true, self.rules.compounds, || elsewhere(p) || nearer());
            add(out, c, sure, Way::After, false, whole, seen);
        }
        let ends = if tails != 0 { self.rules.crowds(x, true) } else { [0.0; LONG + 1] };
        for i in bits(tails) {
            let Some(c) = self.table.get(suf[i]) else { continue };
            let short = n - i;
            let (mut pre, mut whole) = (i, i >= SHORT && heads >> i & 1 != 0);
            let seen = self.rules.start(&x[..i], short);
            if !whole && short >= PART {
                if let Some(j) = joints.iter().find(|j| x[..i].ends_with(j) && i >= j.len() + PART && heads >> (i - j.len()) & 1 != 0) {
                    (pre, whole) = (i - j.len(), true);
                }
            }
            let other = whole.then(|| (pre, self.rules.end(pre, &[], &x[i..])));
            let z = grown(short, i, seen, other, self.ends[c as usize] as usize, ends[short], &BEFORE);
            let sure = weighed(z, short, if whole { pre } else { 0 }, false, self.rules.compounds, || elsewhere(i));
            add(out, c, sure, Way::Before, self.usual.contains_key(&x[..i]), whole, seen);
        }

        // The same root, or one that takes turns with it, behind another beginning.
        for a in std::iter::once(0).chain(lengths(self.strips[w as usize])) {
            let own = self.turns.starts.get(&x[..a]).copied().unwrap_or(u8::MAX);
            if a > 0 {
                for (c, _) in self.turns.with_root(suf[a]).filter(|(c, s)| *s != 0 && *s != own && *c != w) {
                    push(out, c, START_ONLY);
                }
            }
            for k in n.saturating_sub(REST).max(a + 1)..=n {
                let Some(others) = self.turns.others.get(&suf[k].wrapping_add((n - k) as u64)) else { continue };
                let middle = pre[k].wrapping_sub(pre[a]).wrapping_mul(down[a]);
                for o in others.iter().filter(|o| o.often && k - a + o.short as usize >= SHORT) {
                    for (c, _) in self.turns.with_root(middle.wrapping_add(up[k - a].wrapping_mul(o.hash))).filter(|(c, s)| *s != own && *c != w) {
                        push(out, c, ROOT);
                    }
                }
            }
        }
        // What the texts say.
        for (c, t) in told.of(w) {
            let (text, kin) = (t.get(2), t.get(6));
            if (text >= SAID || kin >= KIN) && t.get(10) >= clear && t.get(10) + 0.35 * text.max(kin) + t.get(8).ln_1p() >= enough {
                push(out, c, TEXTS);
            }
        }
        self.stated.of(w).for_each(|(c, _)| push(out, c, STATED));
        if let Some(r) = &self.radicals {
            r.with(w).filter(|c| r.part(w, *c) >= APART).for_each(|c| push(out, c, WITHIN));
        }

        out.sort_unstable_by(|a, b| a.word.cmp(&b.word).then(b.sure.total_cmp(&a.sure)));
        out.dedup_by(|b, a| {
            let same = a.word == b.word;
            if same {
                a.from |= b.from;
            }
            same
        });
    }

    /// Everything that may be akin to a word, with what is known of each. `wanted`: words that are of interest.
    pub fn look(&self, w: u32, told: &Pairs<Told>, wanted: impl Fn(u32) -> bool, f: &mut impl FnMut(Item)) {
        let mut all = Vec::new();
        self.candidates(w, told, &mut all);
        let x = self.words.get(w as usize);
        for c in all.iter().filter(|c| wanted(c.word)) {
            let (score, pa, pb) = self.letters.of(self, w, c.word);
            let surprise = self.letters.surprise(score);
            let t = told.get(w, c.word);
            let y = self.words.get(c.word as usize);
            // Those that only a beginning, an ending or a relation speaks for.
            if t.is_none() && c.sure < -1.0 && c.from & (FITS | WITHIN) == 0 {
                if c.from & (START_ONLY | STATED) == 0 {
                    if surprise < 1.6 {
                        continue;
                    }
                    let (tested, linked) = self.turns.hit(&x[pa..], &y[pb..], (0.0, 0.0));
                    if linked < 3.0 || linked < 0.25 * tested {
                        continue;
                    }
                } else if c.from & (START_ONLY | TURNED | ROOT) == 0 && surprise < 1.2 {
                    continue;
                }
            }
            // Where nothing else speaks for a pair the marks may say that it is none.
            let silent = c.from & STATED == 0 && t.is_none_or(|t| t.get(8) == 0.0);
            if silent && self.twins.apart((w, x), (c.word, y), |piece| self.find(piece)) {
                continue;
            }
            f(self.item(w, c, score, pa, pb, surprise, t.unwrap_or_default()));
        }
    }
    /// The same of a pair that no look has found.
    pub fn judge(&self, w: u32, c: u32, told: &Pairs<Told>) -> Item {
        let (score, pa, pb) = self.letters.of(self, w, c);
        let c = Candidate { word: c, from: 128, sure: NEVER, way: Way::Front, compound: false, seen: [0.0; 2] };
        self.item(w, &c, score, pa, pb, self.letters.surprise(score), told.get(w, c.word).unwrap_or_default())
    }
    #[allow(clippy::too_many_arguments)]
    fn item(&self, w: u32, c: &Candidate, score: f32, pa: usize, pb: usize, surprise: f32, t: Told) -> Item {
        let (x, y) = (self.words.get(w as usize), self.words.get(c.word as usize));
        let least = x.len().min(y.len()) as f32;
        let yes = |b: bool| b as u8 as f32;
        let none = c.sure <= -8.0;
        let same = pa == pb && x[..pa] == y[..pb];
        let part = |w: u32| self.known[w as usize] as f32 / self.dicts;
        let (one, two) = (part(w), part(c.word));
        let own = (yes(self.masks.any(w, c.word)), self.linked(w, c.word));
        let whole = self.turns.hit(x, y, own);
        let inner = if pa + pb > 0 { self.turns.hit(&x[pa..], &y[pb..], if pa == pb { own } else { (0.0, 0.0) }) } else { whole };
        let starts = if same { (0.0, 0.0) } else { self.turns.beginning(&x[..pa], &y[..pb]) };
        let rate = |(t, l): (f32, f32)| (l + 0.3) / (t + 3.0);
        let both = self.masks.weight(w, c.word);
        let d = both + 1.0;
        let stated = self.stated.get(w, c.word).unwrap_or_default();
        // That one word is a form of the other, or of one family, is said by few dictionaries, and these know it.
        let said = |kinds: &[u8]| yes(kinds.iter().any(|k| stated.says(*k)));
        let way = |w: Way| yes(!none && c.way == w);
        // What one word has before the other, and what both begin with but do not owe to a common root.
        let (long, short) = if x.len() > y.len() { (x, y) } else { (y, x) };
        let front = if long.ends_with(short) { self.usual.get(&long[..long.len() - short.len()]).map_or(0.0, |s| s.odds) } else { 0.0 };
        let cut = if same { pa } else { 0 };
        let entire = if pa + pb > 0 { self.letters.surprise(self.letters.whole(self, w, c.word)) } else { surprise };
        let roots = |x: &[u16]| self.turns.with_root(sum(&x[cut..])).count() as f32;
        let support = if cut > 0 { roots(x).min(roots(y)).ln_1p() } else { 0.0 };
        let rare = self.usual.get(&x[..cut]).map_or(12.0, |s| s.rare);
        // The less sure one of the beginnings that are left out.
        let trust = |start: &[u16]| self.usual.get(start).map_or(8.0, |s| s.odds + s.friends);
        let trust = trust(&x[..pa]).min(trust(&y[..pb]));
        let hints = Hints::new([t.get(4), t.get(0), t.get(9), t.get(8), said(&[FAMILY, MEANING, OTHER])], if whole.0 > inner.0 { rate(whole) } else { rate(inner) });
        #[rustfmt::skip]
        let x = [
            yes(none), if none { NEVER } else { c.sure }, way(Way::After), way(Way::Before), way(Way::Turn), front, yes(c.compound), least, x.len().abs_diff(y.len()) as f32, common(x, y) as f32 / least,
            one.min(two), one.max(two), surprise, score / least, yes(pa.max(pb) > 0), yes(pa.min(pb) > 0), yes(same),
            whole.0.ln_1p(), rate(whole), whole.1.min(20.0), inner.0.ln_1p(), rate(inner), inner.1.min(20.0), starts.0.ln_1p(), rate(starts),
            both.min(12.0), t.get(0).min(6.0), t.get(0) / d, t.get(1) / d, t.get(2), t.get(3), t.get(4).min(6.0), t.get(4) / d, t.get(5) / d, t.get(6), t.get(7), t.get(8) / d, (both - t.get(8)).min(12.0), t.get(9).min(8.0),
            said(&[FAMILY, MEANING, OTHER]), said(&[EXPLAINS]), said(&[FORM]), c.seen[0], c.seen[1], entire, cut as f32, support, rare,
            said(&[FAMILY]), said(&[MEANING]), trust,
        ];
        Item { word: c.word, from: c.from, x, hints }
    }
}

/// Boosted trees as `research/shared/teach.cpp` writes them. No tree is walked down: each number is laid beside all limits that the trees have for
/// it, the lowest first, and each one that it passes strikes out the leaves on the other side. The first leaf that is left of a tree is the one
/// that it would have led to. That is four times as quick ([QuickScorer](https://doi.org/10.1145/2766462.2767733)).
pub struct Trees {
    base: f32,
    trees: usize,
    /// The numbers that are asked for, and where the limits of each end.
    numbers: Vec<(usize, usize)>,
    limits: Vec<Limit>,
    /// What each leaf adds, [`LEAVES`] places for each tree.
    leaves: Vec<f32>,
}
struct Limit {
    to: f32,
    tree: u32,
    /// The leaves that are left beyond it.
    left: u32,
}
/// A tree has so many leaves at most.
const LEAVES: usize = 32;
/// And so many trees there are at most.
const TREES: usize = 256;
impl Trees {
    pub fn read(text: &str) -> Option<Trees> {
        /// Puts down the leaves below a node from the left to the right and answers which ones they are.
        fn below(nodes: &[[f32; 5]], at: usize, tree: usize, leaves: &mut Vec<f32>, limits: &mut Vec<(usize, Limit)>) -> Option<u32> {
            let [of, to, left, right, leaf] = *nodes.get(at)?;
            if of < 0.0 {
                leaves.push(leaf);
                return 1u32.checked_shl((leaves.len() - tree * LEAVES) as u32 - 1);
            }
            let one = below(nodes, left as usize, tree, leaves, limits)?;
            let two = below(nodes, right as usize, tree, leaves, limits)?;
            limits.push((of as usize, Limit { to, tree: tree as u32, left: !one }));
            Some(one | two)
        }
        let mut parts = text.split_ascii_whitespace();
        let mut num = || parts.next()?.parse::<f32>().ok();
        let (base, trees) = (num()?, num()? as usize);
        let (mut leaves, mut all) = (Vec::new(), Vec::new());
        for tree in 0..trees {
            let nodes = (0..num()? as usize).map(|_| Some([num()?, num()?, num()?, num()?, num()?])).collect::<Option<Vec<_>>>()?;
            below(&nodes, 0, tree, &mut leaves, &mut all)?;
            leaves.resize((tree + 1) * LEAVES, 0.0);
        }
        all.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.to.total_cmp(&b.1.to)));
        let mut numbers: Vec<(usize, usize)> = Vec::new();
        for (i, (of, _)) in all.iter().enumerate() {
            match numbers.last_mut().filter(|n| n.0 == *of) {
                Some(n) => n.1 = i + 1,
                None => numbers.push((*of, i + 1)),
            }
        }
        (trees <= TREES).then(|| Trees { base, trees, numbers, limits: all.into_iter().map(|x| x.1).collect(), leaves })
    }
    /// Those of the app: for the first look, for words that only a third one leads to, for the order, for another look with all that
    /// families have in common, two for what dictionaries state of origins, after that other look and after the ways through third
    /// words, one for which word of a family another one is made of, one for what other languages say, one for what the best known words
    /// of two families do, and one for two words of one meaning in two languages. Made by `teach.cpp` in the folders of `research/shared`.
    pub fn own() -> &'static [Trees; 10] {
        static OWN: OnceLock<[Trees; 10]> = OnceLock::new();
        OWN.get_or_init(|| {
            [&include_bytes!("trees/1.z")[..], include_bytes!("trees/2.z"), include_bytes!("trees/3.z"), include_bytes!("trees/4.z"), include_bytes!("trees/5.z"), include_bytes!("trees/6.z"), include_bytes!("trees/7.z"), include_bytes!("trees/8.z"), include_bytes!("trees/9.z"), include_bytes!("trees/10.z")].map(|file| {
                let mut text = String::new();
                flate2::read::DeflateDecoder::new(file).read_to_string(&mut text).unwrap();
                Trees::read(&text).unwrap()
            })
        })
    }
    /// The logarithm of the odds.
    pub fn odds(&self, x: &[f32]) -> f32 {
        let mut left = [u32::MAX; TREES];
        let mut from = 0;
        for (of, end) in &self.numbers {
            let x = x[*of];
            for l in self.limits[from..*end].iter().take_while(|l| x > l.to) {
                left[l.tree as usize % TREES] &= l.left;
            }
            from = *end;
        }
        left[..self.trees].iter().zip(self.leaves.chunks_exact(LEAVES)).fold(self.base, |sum, (l, leaves)| sum + leaves[l.trailing_zeros() as usize % LEAVES])
    }
    pub fn part(&self, x: &[f32]) -> f32 {
        1.0 / (1.0 + (-self.odds(x)).exp())
    }
}

/// How likely something is, in 64 steps that are even in the logarithm of the odds, from 0.1 to 0.996. What is less likely is at the first one.
pub(super) const SURE: u8 = 63;
pub(super) fn step(p: f32) -> u8 {
    let p = p.clamp(0.001, 0.999);
    (((p / (1.0 - p)).ln() + 2.2) * 8.0).round().clamp(0.0, SURE as f32) as u8
}
/// What each step stands for. The first one is for all that is less likely than the next, [`REFUSED`].
fn steps() -> &'static [f32; 64] {
    static ALL: OnceLock<[f32; 64]> = OnceLock::new();
    ALL.get_or_init(|| std::array::from_fn(|step| if step == 0 { REFUSED } else { 1.0 / (1.0 + (2.2 - step as f32 / 8.0).exp()) }))
}
pub(super) fn likely(step: u8) -> f32 {
    steps()[(step & SURE) as usize]
}
/// From here on it does not matter how likely relatives are, but how many dictionaries have them.
pub(super) fn sure() -> f32 {
    knob("sure", 1.0)
}
/// Why the first look believed in a pair, in four bits: how many dictionaries and languages speak for it, and how often words that
/// differ in the same way are linked.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Hints(pub(super) u8);
impl Hints {
    /// `said`: in how many languages the two are akin or one word, and whatever else speaks for them; the first two count.
    fn new(said: [f32; 5], rate: f32) -> Hints {
        let most = said[0].max(said[1]);
        let voices = said.iter().any(|n| *n > 0.0) as u8 + (most >= 2.0) as u8 + (most >= 5.0) as u8;
        Hints(voices | ([0.1501, 0.3, 0.55].iter().filter(|r| rate >= **r).count() as u8) << 2)
    }
    pub(super) fn numbers(self) -> [f32; 2] {
        [(self.0 & 3) as f32, (self.0 >> 2 & 3) as f32]
    }
    /// What dictionaries state of the two words themselves, see [`super::origins::Origins::said`]. Only the file has it, in four more bits.
    pub fn said(self) -> [f32; 2] {
        [(self.0 >> 4 & 3) as f32, (self.0 >> 6) as f32]
    }
}
/// From here on a pair is taken for akin: only these teach laws, families and stems and lead on to further words, and the first look keeps no others. It
/// knows little and is asked not to trust letters: 98 of a hundred relatives of the sixteen largest languages are believed this much, and 86 of a hundred
/// of all pairs that it is asked of. What another look has judged stays in the rows however little comes of it, so that nobody asks again. It is one of
/// the [`steps`].
pub const AKIN: f32 = 0.148;
/// What was looked at, the likeliest first: the [`Hints`] of each relative, how many [`step`]s are missing, and the number of the word.
#[derive(Default)]
pub struct Rows {
    at: Vec<u32>,
    to: Vec<u32>,
    /// Which piece of the word each of them has too, once [`Rows::mark`] has been there.
    marks: Vec<Piece>,
    /// Pairs that only the look at the second word has found, to be found from that one.
    late: Pairs<()>,
    /// No word has more relatives.
    most: usize,
}
/// Of the two words of a packed pair the second one has found it.
const LATE: u64 = 1 << 10;
/// What a place is worth grows with this power of how many dictionaries have the other word, where a word has more relatives than places.
const KNOWN: f32 = 0.25;
impl Rows {
    /// `all`: pairs as [`Rows::pack`] makes them. Words that more dictionaries have come first among those as likely, and
    /// each word keeps so many. Out of a thousand dictionaries "ziehen" has thousands of relatives like "Hebelbeziehung", which a single one of them
    /// has, and they left no place for "Zug". So a place goes to what is worth most: how likely a pair is, by how well known the other word is.
    pub fn new(t: &Tongue, mut all: Vec<u64>, most: usize, threads: usize) -> Rows {
        let (known, words) = (&t.known, t.words.len());
        all.sort_unstable_by_key(|x| (x ^ (SURE as u64) << 4) & !LATE);
        all.dedup_by(|x, kept| {
            let same = *x >> 12 == *kept >> 12;
            if same {
                *kept &= *x | !LATE;
            }
            same
        });
        let mut at = vec![0u32; words + 1];
        let ends = |x: u64| ((x >> 34) as u32, (x >> 12) as u32 & (WORDS as u32 - 1));
        for x in &all {
            let (a, b) = ends(*x);
            at[a as usize + 1] += 1;
            at[b as usize + 1] += 1;
        }
        (0..words).for_each(|i| at[i + 1] += at[i]);
        let late = Pairs::back(words, || all.iter().filter(|x| *x & LATE != 0).map(|x| ends(*x)).map(|(a, b)| (a, b, ())));
        let mut next = at.clone();
        let mut to = vec![0u32; at[words] as usize];
        for x in all {
            let (a, b) = ends(x);
            let less = (SURE - ((x >> 4) as u8 & SURE)) as u32 | (x as u32 & 15) << 6;
            for (w, c) in [(a, b), (b, a)] {
                to[next[w as usize] as usize] = less << ID | c;
                next[w as usize] += 1;
            }
        }
        // Each by itself: sorted and cut.
        let mut rows: Vec<&mut [u32]> = Vec::with_capacity(words);
        let mut rest = &mut to[..];
        for w in 0..words {
            let (row, more) = rest.split_at_mut((at[w + 1] - at[w]) as usize);
            rows.push(row);
            rest = more;
        }
        const PIECE: usize = 4096;
        let number = |x: u32| (x & (WORDS as u32 - 1)) as usize;
        let sure = (SURE - step(sure())) as u32;
        let order = |x: &u32| (less(*x).max(sure), Reverse(known[number(*x)]), less(*x), number(*x));
        // How likely a pair is, by how many dictionaries have the other word.
        let power = knob("known", KNOWN);
        let by: Vec<f32> = (0..=u8::MAX).map(|k| (k.max(1) as f32).powf(power)).collect();
        let worth = |x: u32| likely(SURE - less(x) as u8) * by[known[number(x)] as usize];
        let pieces = Mutex::new(rows.chunks_mut(PIECE).enumerate());
        let work = || loop {
            let next = pieces.lock().unwrap().next();
            let Some((_, piece)) = next else { return };
            for row in piece {
                row.sort_unstable_by_key(order);
                if row.len() > most {
                    row.sort_by(|x, y| worth(*y).total_cmp(&worth(*x)));
                    row[..most].sort_unstable_by_key(order);
                }
            }
        };
        spread(threads, work);
        drop(pieces);
        drop(rows);
        let (mut cut, mut end) = (vec![0u32; words + 1], 0usize);
        for w in 0..words {
            let n = ((at[w + 1] - at[w]) as usize).min(most);
            to.copy_within(at[w] as usize..at[w] as usize + n, end);
            end += n;
            cut[w + 1] = end as u32;
        }
        to.truncate(end);
        to.shrink_to_fit();
        Rows { at: cut, to, marks: vec![], late, most }
    }
    pub fn mark(&mut self, t: &Tongue, threads: usize) {
        let l = &t.letters;
        self.marks = fill(threads, self.to.len(), |i| {
            let w = self.at.partition_point(|x| *x as usize <= i) - 1;
            l.piece(l.code(t, w as u32), l.code(t, self.to[i] & (WORDS as u32 - 1)))
        });
    }
    pub(super) fn words(&self) -> usize {
        self.at.len().saturating_sub(1)
    }
    /// The place of the first relative of a word among all.
    pub(super) fn first(&self, w: u32) -> usize {
        self.at[w as usize] as usize
    }
    /// Those relatives of a word that `count` has a bit for by their places.
    pub(super) fn counted<'a>(&'a self, w: u32, count: &'a [AtomicU64]) -> impl Iterator<Item = (u32, f32)> + 'a {
        let (steps, mut at) = (steps(), self.places(w));
        // The bits of the relatives from this place on.
        let mut left = count.get(at.start / 64).map_or(0, |b| b.load(Relaxed) >> (at.start % 64));
        std::iter::from_fn(move || {
            while left == 0 {
                let next = (at.start / 64 + 1) * 64;
                if next >= at.end {
                    return None;
                }
                at.start = next;
                left = count[next / 64].load(Relaxed);
            }
            let skip = left.trailing_zeros() as usize;
            let i = at.start + skip;
            if i >= at.end {
                return None;
            }
            // Never past the last bit of 64.
            left = left >> skip >> 1;
            at.start = i + 1;
            if at.start % 64 == 0 {
                left = count.get(at.start / 64).map_or(0, |b| b.load(Relaxed));
            }
            let x = self.to[i];
            Some((x & (WORDS as u32 - 1), steps[(SURE - less(x) as u8) as usize]))
        })
    }
    fn places(&self, w: u32) -> Range<usize> {
        self.at[w as usize] as usize..self.at[w as usize + 1] as usize
    }
    /// The same with the pieces of the word that they have.
    pub(super) fn marked(&self, w: u32) -> impl Iterator<Item = (u32, f32, Piece)> + '_ {
        self.of(w).zip(&self.marks[self.places(w)]).map(|((c, p), m)| (c, p, *m))
    }
    pub(super) fn all_marked(&self, w: u32) -> impl Iterator<Item = (u32, f32, Piece)> + '_ {
        self.all(w).zip(&self.marks[self.places(w)]).map(|((c, p), m)| (c, p, *m))
    }
    /// Why each of them is there.
    pub(super) fn hints(&self, w: u32) -> impl Iterator<Item = Hints> + '_ {
        self.to[self.places(w)].iter().map(|x| Hints((x >> (ID + 6)) as u8))
    }
    /// How likely the relative at a place is, and whether dictionaries speak for it.
    pub(super) fn at(&self, w: u32, i: usize) -> (f32, bool) {
        let x = self.to[self.places(w).start + i];
        (likely(SURE - less(x) as u8), Hints((x >> (ID + 6)) as u8).numbers()[0] > 0.0)
    }
    /// Words and how likely each is akin.
    pub fn of(&self, w: u32) -> impl Iterator<Item = (u32, f32)> + '_ {
        self.all(w).take_while(|x| x.1 >= AKIN)
    }
    /// The same with those that are none after all.
    pub fn all(&self, w: u32) -> impl Iterator<Item = (u32, f32)> + '_ {
        self.to[self.places(w)].iter().map(|x| (x & (WORDS as u32 - 1), likely(SURE - less(*x) as u8)))
    }
    pub fn len(&self) -> usize {
        self.to.len()
    }
    pub fn is_empty(&self) -> bool {
        self.to.is_empty()
    }
    /// Whether there was room for no more relatives of a word, so others may have it that are not in its row.
    pub fn full(&self, w: u32) -> bool {
        self.places(w).len() >= self.most
    }
    /// Whether another look at two words of the rows is due when `w` has its turn. Each pair is looked at once: with the first word if that finds the other
    /// one, else with the second. It is also due with the second one if the row of the first had no room for it.
    pub fn due(&self, w: u32, c: u32) -> bool {
        let late = self.late.get(w.max(c), w.min(c)).is_some();
        late == (w > c) || self.full(c) && !self.all(c).any(|x| x.0 == w)
    }
    /// 22 bits for each word, the lesser one first, one if the word that is looked at is the other one, 6 for how likely they are akin, and 4 for the hints.
    /// `w`: the word that is looked at.
    pub fn pack(w: u32, c: u32, p: f32, hints: Hints) -> u64 {
        (w.min(c) as u64) << 34 | (w.max(c) as u64) << 12 | if w > c { LATE } else { 0 } | (step(p) as u64) << 4 | hints.0 as u64
    }
}
/// How many steps are missing.
fn less(x: u32) -> u32 {
    x >> ID & SURE as u32
}

/// How many dictionaries have words of the language, and how many say something of them, those that lead to the language too.
pub const SIZE: [&str; 2] = ["lists", "voices"];
/// What is known of a pair when the relatives of relatives are known: how likely it was, the best way through a third
/// word, the next one, all of them together, how many there are, whether the third word is in both, and how many of its
/// letters both have ("Haus" and "Tür" are both in "Haustür", but not in the same place); then whether the longer word
/// begins or ends with the other one, which part of the shorter both begin with, how long that is, the [`Hints`], and what [`Laws`] say.
pub const WAYS: [&str; 21] = ["p1", "best", "second", "sum", "ways", "inside", "over", "begins", "ends", "alike", "short", "voice", "rule", "vowels", "coda", "gain", "scarce", "rest", "own", "first", "last"];
/// What two words share of the third one that the best way leads through: which part of the shorter stretch and of the longer one that each
/// is akin to they have in common, and what that has of the pieces of this word, see [`stretch`]. "Schmied" and "Hufschlag" are both
/// akin to "Huf|schmied", but all that they share there is a splinter, "sch".
pub const THIRD: [&str; 5] = ["lesser", "larger", "entire", "torn", "splinter"];
/// The ways from one word to another.
#[derive(Clone, Copy, Default)]
pub struct Ways {
    pub(super) best: f32,
    second: f32,
    sum: f32,
    many: u32,
    pub(super) by: u32,
    /// The stretches of that word that the two are akin to.
    stretches: [Piece; 2],
}
impl Ways {
    pub fn best(&self) -> f32 {
        self.best
    }
    /// Through the word `by`, and the stretches of it that each of them is akin to.
    pub(super) fn add(&mut self, likely: f32, by: u32, stretches: [Piece; 2]) {
        if likely > self.best {
            (self.second, self.best, self.by, self.stretches) = (self.best, likely, by, stretches);
        } else {
            self.second = self.second.max(likely);
        }
        self.sum += likely;
        self.many += (likely >= LIKELY) as u32;
    }
    /// How many letters of the third word both have.
    fn over(&self) -> u32 {
        self.stretches[0].over(self.stretches[1])
    }
    /// [`THIRD`]. `morphs`: the pieces of the third word.
    pub(super) fn third(&self, morphs: &[Morph]) -> [f32; THIRD.len()] {
        if self.best <= 0.0 {
            return [0.0; 5];
        }
        let ([a, b], over) = (self.stretches, self.over() as f32);
        let [whole, torn, splinter] = stretch(morphs, a.from.max(b.from) as usize, (a.from + a.n).min(b.from + b.n) as usize);
        [over / a.n.min(b.n).max(1) as f32, over / a.n.max(b.n).max(1) as f32, whole, torn, splinter]
    }
    /// [`WAYS`] of the words `x` and `y`. `p`: how likely the two were by themselves, `inside`: in how many of them the third
    /// word is.
    pub fn numbers(&self, p: f32, inside: u8, hints: Hints, one: &Taken, two: &Taken, laws: &Laws) -> [f32; 21] {
        let (x, y) = (one.word, two.word);
        let (long, short) = if y.len() > x.len() { (y, x) } else { (x, y) };
        let least = short.len() as f32;
        let [voice, rule] = hints.numbers();
        let [vowels, after, gain, rare, rest, own, first, last] = laws.numbers(one, two);
        let [begins, ends] = [long.starts_with(short), long.ends_with(short)].map(|b| b as u8 as f32);
        let alike = common(x, y) as f32 / least;
        [p, self.best, self.second, self.sum.min(6.0), self.many.min(10) as f32, inside as f32, self.over() as f32, begins, ends, alike, least, voice, rule, vowels, after, gain, rare, rest, own, first, last]
    }
}
/// So many relatives are asked for theirs, those that are likely enough by themselves; and the best way to new ones.
pub(super) const ASKED: usize = 16;
pub(super) const LIKELY: f32 = 0.3;
pub const NEW: f32 = 0.25;
/// How likely two words are that no look has found, and those that one has judged and does not believe in: one of thirty is akin after all.
pub const UNSEEN: f32 = 0.03;
pub const REFUSED: f32 = 0.033;
pub(super) fn has(long: &[u16], short: &[u16]) -> bool {
    long.windows(short.len()).any(|s| s == short)
}
impl Tongue {
    /// The ways from a word to others through its nearest relatives. `rows` have to be marked. `wanted`: words that they are of interest for.
    pub fn ways(&self, w: u32, rows: &Rows, ways: &mut Map<Ways>, wanted: impl Fn(u32) -> bool) {
        ways.clear();
        let l = &self.letters;
        for (m, p) in rows.of(w).take(ASKED).take_while(|x| x.1 >= LIKELY) {
            let mine = l.piece(l.code(self, m), l.code(self, w));
            for (c, q, piece) in rows.marked(m).filter(|x| x.0 != w && wanted(x.0)) {
                ways.entry(c as u64).or_default().add(p * q, m, [mine, piece]);
            }
        }
    }
    /// [`WAYS`] of two words. `p`: how likely they were by themselves.
    pub fn way(&self, x: &Taken, y: &Taken, p: f32, hints: Hints, e: Ways, laws: &Laws) -> [f32; 21] {
        let third = self.words.get(e.by as usize);
        let inside = if e.best > 0.0 { has(x.word, third) as u8 + has(y.word, third) as u8 } else { 0 };
        e.numbers(p, inside, hints, x, y, laws)
    }
    /// In how many of the dictionaries a word is, and how many of the sources say something of it, both as parts.
    pub(super) fn heard_of(&self, w: u32) -> [f32; 2] {
        [self.known[w as usize] as f32 / self.dicts, self.masks.count(w, w) as f32 / self.masks.weights.len().max(1) as f32]
    }
}
/// What the place of a relative in the list depends on besides how likely it is.
pub(super) fn shape(x: &[u16], y: &[u16], [own, _]: [f32; 2], [part, voices]: [f32; 2]) -> [f32; 7] {
    let least = x.len().min(y.len()) as f32;
    let inside = if has(y, x) { 2.0 } else if has(x, y) { 1.0 } else { 0.0 };
    [part, own, y.len() as f32 - x.len() as f32, inside, common(x, y) as f32 / least, least, voices]
}

/// Numbers of variable length, as the files have them.
pub(super) fn put_var(out: &mut Vec<u8>, mut n: u32) {
    while n >= 128 {
        out.push(n as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
}
pub(super) fn var(data: &mut &[u8]) -> Option<u32> {
    let (mut n, mut shift) = (0u32, 0);
    loop {
        let (b, rest) = data.split_first()?;
        *data = rest;
        n |= ((b & 127) as u32).checked_shl(shift)?;
        shift += 7;
        if b & 128 == 0 {
            return Some(n);
        }
    }
}

/// Leaves out so many of them. The last byte of each is below 128.
pub(super) fn skip(data: &mut &[u8], mut n: usize) -> Option<()> {
    while let Some((some, rest)) = data.split_first_chunk().filter(|_| n > 8) {
        n -= (!u64::from_le_bytes(*some) & 0x8080_8080_8080_8080).count_ones() as usize;
        *data = rest;
    }
    (0..n).try_for_each(|_| var(data).map(|_| ()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_two_bytes() {
        assert_eq!([0.0, 1.0, 0.5, 3.0, 17.0].map(|x| Short::new(x).get()), [0.0, 1.0, 0.5, 3.0, 17.0]);
        for x in [0.0001f32, 0.123, 0.98765, 7.77, 1234.5, 99_999.0] {
            assert!((Short::new(x).get() / x - 1.0).abs() < 1.0 / 4000.0, "{x}");
        }
        assert_eq!((Short::new(-1.0).get(), Short::new(1e-9).get()), (0.0, 0.0));
        assert!(Short::new(1e9).get() > 100_000.0);
    }

    #[test]
    fn lists_one_after_another() {
        for threads in [1, 3] {
            let (at, all) = lists(threads, 3000, || 7, |seven, i, out| out.extend((0..i % 4).map(|x| x * *seven + i)));
            assert_eq!((at.len(), at[3000] as usize), (3001, all.len()));
            assert!((0..3000).all(|i| all[at[i] as usize..at[i + 1] as usize] == (0..i % 4).map(|x| x * 7 + i).collect::<Vec<_>>()[..]));
        }
        assert_eq!(lists(2, 0, || (), |_, i, out| out.push(i)), (vec![0], vec![]));
    }

    #[test]
    fn relatives_that_count() {
        // Words with different numbers of relatives, some of more than one piece of 64 bits, and every pattern of what counts.
        let sizes = [0usize, 1, 63, 64, 65, 0, 200, 3];
        let mut at = vec![0u32];
        sizes.iter().for_each(|n| at.push(at[at.len() - 1] + *n as u32));
        let rows = Rows { to: (0..at[8]).map(|i| (SURE as u32 - i % 60) << ID | i).collect(), at, ..Rows::default() };
        for so in [|i: usize| i % 3 == 0, |i: usize| i % 64 == 63, |i: usize| i % 64 == 0, |i: usize| i > 190, |_: usize| true, |_: usize| false] {
            let count: Vec<AtomicU64> = (0..rows.len().div_ceil(64)).map(|w| AtomicU64::new((0..64).filter(|b| so(w * 64 + b)).fold(0, |x, b| x | 1 << b))).collect();
            for w in 0..8 {
                let found: Vec<(u32, f32)> = rows.counted(w, &count).collect();
                assert_eq!(found, rows.all(w).enumerate().filter(|(i, _)| so(rows.first(w) + i)).map(|x| x.1).collect::<Vec<_>>(), "{w}");
            }
        }
    }

    #[test]
    fn what_dictionaries_say_of_a_pair() {
        let all: [(f32, &[u64]); 3] = [(1.0, &[0b11]), (0.5, &[0b11]), (1.0, &[0b01])];
        let m = Masks::new(2, &all);
        assert_eq!((m.weight(0, 1), m.count(0, 1), m.count(0, 0), m.any(0, 1)), (1.5, 2, 3, true));
        let s = Stated::new([MEANING, FAMILY, MEANING].into_iter());
        assert_eq!([FAMILY, MEANING, FORM].map(|k| s.says(k)), [true, true, false]);
    }

    #[test]
    fn signs_of_chinese_take_more_places() {
        let of = |w: &str| letters(w).map(|l| (l.len(), plain(&l)));
        assert_eq!(["学", "学生", "食へる", "はは", "flug", "schloß"].map(of), [Some((3, "学".into())), Some((6, "学生".into())), Some((5, "食へる".into())), None, Some((4, "flug".into())), Some((7, "schloss".into()))]);
        assert_eq!((of("一衣帯水一衣帯水一衣帯水一衣"), of("学 生"), plain_text("電電電話話話")), (None, None, "電話".into()));
        // Korean comes folded, that is in single letters.
        for w in ["역사", "물", "읽다", "까닭없이", "tv방송"] {
            let fold = crate::fold(w);
            let l = letters(&fold).unwrap();
            assert_eq!((l.len(), plain(&l)), (w.chars().map(|c| if is_sign(c as u32 as u16) { 3 } else { 1 }).sum(), fold.clone()), "{w}");
            assert!(l.iter().any(|c| *c == w.encode_utf16().last().unwrap()) && fold != w);
        }
        assert_eq!(letters(&crate::fold("역사")).unwrap()[..3], letters(&crate::fold("역시")).unwrap()[..3]);
        // Dictionaries have single letters too, which are no words.
        assert_eq!(["ㄱ", "ㅏ", "ㅅㅅ", "ㄳ"].map(|w| letters(&crate::fold(w))), [None, None, None, None]);
        let fits = |lang: &str, w: &str| super::fits(lang, &coded(&crate::fold(w)).collect::<Vec<_>>());
        assert!(["食べる", "学生", "テレビ", "cd"].iter().all(|w| fits("ja", w)) && !["슬朋", "학생", "жизнь"].iter().any(|w| fits("jpn", w) || fits("zh", w)));
        assert!(["학생", "學生"].iter().all(|w| fits("ko", w)) && !fits("ko", "始벧") && !fits("zh", "食べる") && !fits("en", "学生") && fits("en", "flügel"));
        // Letters of two scripts stand beside one another, but one is not inside the other.
        assert_eq!(["gro괞ziehen", "tv방송", "卡拉ok", "tシャツ", "großziehen"].map(|w| is_torn(&coded(&crate::fold(w)).collect::<Vec<_>>())), [true, false, false, false, false]);
        assert_eq!((letters(&crate::fold("gro괞ziehen")), letters("卡拉ok").map(|l| l.len())), (None, Some(8)));
    }

    #[test]
    fn two_words_under_one_headword() {
        for word in ["fly;flyvemaskine", "забывАть\\забЫть", "новини<новина", "umblicken,sich", "Angel\\sup{1}", "a; b"] {
            assert!(is_joined(word), "{word}");
        }
        for word in ["fly", "fly;", "an|fangen", "Abend=Essen", "col·legi", "1,000", "don't", "arzh(ed)", "不入虎穴,焉得虎子", "<", ""] {
            assert!(!is_joined(word), "{word}");
        }
    }

    /// The teaching finds its columns by these names.
    #[test]
    fn each_number_has_a_name_of_its_own() {
        let all: std::collections::HashSet<_> = NAMES.iter().chain(&WAYS).collect();
        assert_eq!(all.len(), NAMES.len() + WAYS.len());
    }

    #[test]
    fn hints_and_relatives_are_packed() {
        assert_eq!([Hints::new([0.0; 5], 0.1), Hints::new([0.0, 0.0, 0.0, 0.0, 1.0], 0.2), Hints::new([5.0, 1.0, 2.0, 0.0, 0.0], 0.6)].map(|h| h.numbers()), [[0.0, 0.0], [1.0, 1.0], [3.0, 3.0]]);
        let mut words = Words::default();
        ["abflug", "flug", "fuge", "zug"].iter().for_each(|w| _ = words.push(&w.encode_utf16().collect::<Vec<_>>()));
        let t = Tongue::new(words, vec![1, 1, 1, 1], 1, 1);
        // The likelier one of two that say something of the same words counts, with its hints.
        let rows = Rows::new(&t, vec![Rows::pack(0, 1, 0.5, Hints(15)), Rows::pack(1, 0, 0.9, Hints(5)), Rows::pack(1, 2, 0.06, Hints(1)), Rows::pack(3, 1, 0.3, Hints(8))], 10, 1);
        assert_eq!(rows.of(1).zip(rows.hints(1)).map(|((c, p), h)| (c, (p * 10.0).round(), h)).collect::<Vec<_>>(), [(0, 9.0, Hints(5)), (3, 3.0, Hints(8))]);
        // One that is hardly likely is only there to be looked at again.
        assert_eq!((rows.all(1).map(|x| x.0).collect::<Vec<_>>(), rows.of(2).count(), rows.all(2).count()), (vec![0, 3, 2], 0, 1));
        let laws = Laws::default();
        let x = Ways::default().numbers(UNSEEN, 0, Hints(6), &laws.take(t.words.get(1)), &laws.take(t.words.get(0)), &laws);
        assert_eq!(x[7..15], [0.0, 1.0, 0.0, 4.0, 2.0, 1.0, -1.0, -1.0]);
    }

    #[test]
    fn well_known_relatives_have_places_of_their_own() {
        let mut words = Words::default();
        ["abziehen", "drahtziehen", "hebelbeziehung", "winkelbeziehung", "zeichnen", "ziehbrunnen", "ziehen", "ziehstrumpf", "zug"].iter().for_each(|w| _ = words.push(&w.encode_utf16().collect::<Vec<_>>()));
        let t = Tongue::new(words, vec![60, 1, 1, 1, 90, 2, 90, 1, 70], 1, 1);
        let pairs = [(0, 0.95), (1, 0.99), (2, 0.98), (3, 0.98), (4, 0.05), (5, 0.97), (7, 0.97), (8, 0.6)].map(|(c, p)| Rows::pack(6, c, p, Hints(0)));
        let of = |most: usize| Rows::new(&t, pairs.to_vec(), most, 1).all(6).map(|x| x.0).collect::<Vec<_>>();
        // Those that most dictionaries have come before the likeliest ones, but not if hardly anything speaks for them. All stand by how likely they are.
        assert_eq!(of(4), [1, 5, 0, 8]);
        assert_eq!(of(7), [1, 2, 3, 5, 7, 0, 8]);
    }

    #[test]
    fn each_pair_has_one_turn() {
        let mut words = Words::default();
        ["abflug", "abzug", "flug", "zug"].iter().for_each(|w| _ = words.push(&w.encode_utf16().collect::<Vec<_>>()));
        let t = Tongue::new(words, vec![1; 4], 1, 1);
        // Both words have found the first pair, and "flug" alone the second one.
        let pairs = [(0, 2, 0.9), (2, 0, 0.8), (2, 1, 0.5), (0, 3, 0.3), (1, 3, 0.95)].map(|(w, c, p)| Rows::pack(w, c, p, Hints(0)));
        let turns = |most: usize| {
            let rows = Rows::new(&t, pairs.to_vec(), most, 1);
            let mut all: Vec<(u32, u32)> = (0..4).flat_map(|w| rows.all(w).filter(|x| rows.due(w, x.0)).map(|x| (w, x.0)).collect::<Vec<_>>()).collect();
            all.sort_unstable();
            (all, (0..4).map(|w| rows.full(w)).collect::<Vec<_>>())
        };
        assert_eq!(turns(3), (vec![(0, 2), (0, 3), (1, 3), (2, 1)], vec![false; 4]));
        // "abflug" has no room for "zug", nor the other way round. Nobody has room for "flug" and "abzug" any more.
        assert_eq!(turns(1), (vec![(0, 2), (1, 3)], vec![true; 4]));
        // Where "zug" has room, it has its turn with the one that has none.
        let rows = Rows::new(&t, [(0, 1, 0.9), (0, 2, 0.9), (0, 3, 0.3)].map(|(w, c, p)| Rows::pack(w, c, p, Hints(0))).to_vec(), 2, 1);
        assert_eq!((rows.all(0).map(|x| x.0).collect::<Vec<_>>(), rows.all(3).map(|x| x.0).collect::<Vec<_>>()), (vec![1, 2], vec![0]));
        assert!(rows.due(3, 0) && !rows.due(2, 0) && rows.due(0, 2));
    }

    /// "un" leaves words when it is taken away, "con" what others leave too, "ve" and "co" do so once in a while.
    #[test]
    fn beginnings_that_are_more_than_letters() {
        let roots: Vec<&str> = "able arm bend bolt cover do fair fold hand happy kind lace lawful like load lock pack real safe seen sold tie true usual wise".split(' ').collect();
        let bound = "ceive clude duct fer gress sist spect".split(' ');
        let more = "velvet velour vela verse vest veto vein vend cobalt cobra cocoa code coffee coil cold colt comet comic";
        let mut all: Vec<Vec<u16>> = roots.iter().flat_map(|w| [w.to_string(), format!("un{w}"), format!("re{w}")])
            .chain(roots[..12].iter().map(|w| format!("con{w}"))).chain(bound.flat_map(|w| [format!("con{w}"), format!("re{w}")]))
            .chain(more.split(' ').map(String::from)).map(|w| w.encode_utf16().collect()).collect();
        all.sort();
        let mut words = Words::default();
        all.iter().for_each(|w| _ = words.push(w));
        let mut table = Table::new(words.len());
        (0..words.len()).for_each(|i| table.put(sum(words.get(i)), i as u32));
        let found = beginnings(&words, &table, 2);
        let of = |w: &str| found.get(&w.encode_utf16().collect::<Vec<_>>());
        let mut names: Vec<String> = found.keys().map(|w| String::from_utf16_lossy(w)).collect();
        names.sort();
        assert_eq!(names, ["con", "re", "un"]);
        assert!(of("con").unwrap().odds < 1.0 && of("con").unwrap().friends > 2.0);
    }
}
