//! What other languages say of two words that look alike.
//!
//! Spanish "hombre" and "hombro" differ in one letter. Whoever compares languages asks what became of both elsewhere: French has "homme" beside the
//! one and "humérus" beside the other, Portuguese "homem" and "ombro", and there nobody takes them for one root. If two words are akin their
//! relatives in the next language are akin as well, and if they only look alike by accident, the accident does not happen twice.
//!
//! [`Translated`] has the words that dictionaries translate by one another. Those whose letters go together, see [`super::abroad`], are of one origin,
//! and so are, a little less surely, two words that have a translation in a third language in common. [`Abroad`] keeps the best of them for each word
//! and each other language. Then two words of a web are looked at, each with the relatives that are surely its own: which of those that they have in
//! another language are akin there, as the web of that language knows it? [`Look::numbers`] are what trees get to know of it.
//!
//! Some relatives elsewhere nobody has to find by their letters, for dictionaries state them: "œil" comes from oculus, "oculaire" from ocularis.
//! Linguists ask the older language, and it knows that these two are one family. Words that come from akin ones are laid beside each other even
//! if nothing in their own language has brought them together, see [`Joined`].
//!
//! See docs/SHARED.md for what that is worth and what was tried and left out.

use super::{
    abroad::Letters,
    family::Map,
    shared::{fill, likely, lists, plain, step},
    web::Web,
};
use std::{
    ops::Range,
    sync::{Arc, OnceLock},
};

/// The words of all languages in one row, those of one after those of another: where each language begins, and the end.
pub struct Order(Vec<u32>);
impl Order {
    /// `many`: how many words each language has.
    pub fn new(many: impl Iterator<Item = usize>) -> Order {
        let mut all = vec![0];
        many.for_each(|n| all.push(all[all.len() - 1] + n as u32));
        Order(all)
    }
    /// All words of a language.
    pub fn of(&self, lang: usize) -> Range<u32> {
        self.0[lang]..self.0[lang + 1]
    }
    pub fn len(&self) -> usize {
        self.0[self.0.len() - 1] as usize
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// The language of a word.
    pub fn lang(&self, word: u32) -> usize {
        self.0.partition_point(|x| *x <= word) - 1
    }
    /// Sorted words by their languages.
    fn parts<'a, T>(&'a self, mut all: &'a [T], word: impl Fn(&T) -> u32 + 'a) -> impl Iterator<Item = (usize, &'a [T])> + 'a {
        std::iter::from_fn(move || {
            let lang = self.lang(word(all.first()?));
            let to = self.0[lang + 1];
            let (own, rest) = all.split_at(all.iter().position(|x| word(x) >= to).unwrap_or(all.len()));
            all = rest;
            Some((lang, own))
        })
    }
}

/// A word that has more translations into a language, or from it, than this has too many meanings to tell which two of them are one word.
const MANY: usize = 40;
/// From here on the letters of two words go together well enough, in the logarithm of the odds. It takes this much more where the two are no
/// translations of each other but only have some in common, and less again for each time that there are e times as many of these.
const LEAST: f32 = 2.0;
const ROUND: f32 = 2.5;
const EACH: f32 = 1.5;
/// So many relatives are kept of a word in each other language.
const KEEP: usize = 3;
/// Steps of how sure it is that a word is a relative, in the logarithm of the odds, and what the first one stands for.
const STEP: f32 = 16.0;
const FIRST: f32 = -3.0;
fn steps(sure: f32) -> u8 {
    ((sure - FIRST) * STEP).round().clamp(0.0, 255.0) as u8
}

/// Which words of two languages dictionaries translate by one another.
pub struct Translated {
    at: Vec<u32>,
    to: Vec<u32>,
    /// The letters of those words, see [`Letters::word`].
    ends: Vec<u32>,
    letters: Vec<u16>,
}
/// A relative elsewhere: its place in the [`Order`], the steps of how sure it is, and how many letters of the word it goes with, or [`STATED`] and how
/// likely it is, in parts of 127, if dictionaries say that the word comes from it. What they say of a word they say of all of it.
type Kin = (u32, u8, u8);
const STATED: u8 = 128;
/// Relatives of the words of a language elsewhere, and where those of each begin.
pub type Found = (Vec<u32>, Vec<Kin>);
/// A word, another one that it comes from as dictionaries say, both by their places in the [`Order`], and how likely that is, in parts of 255.
pub type From = (u32, u32, u8);
/// How sure it is that a translation is a relative by the odds of its letters, as a line in the logarithm of the odds. Measured in research/shared/abroad.
const TRUST: [f32; 2] = [0.35, 0.4];
/// Not every word that stands where origins do is one: "boire" has names of places there. How sure it is that a word comes from another one, in the
/// logarithm of the odds: by how sure the place is, by the odds of the letters, and by how long the word is, for short ones have lost the most, as "œil"
/// has of oculus. The second row is for names that dictionaries of the same language have as a word, like "mater" in English ones: the more of them have it,
/// the less it is a foreign one. Measured on what Wiktionary says of French, Spanish and English words, and then the first numbers on how often two words are
/// akin whose sources are.
const COMES: [[f32; 5]; 2] = [[3.3, 0.19, 0.2, -1.6, 0.0], [0.7, 0.17, 0.13, -1.5, -0.85]];
/// And the more dictionaries of the other language have such a word, the more it is one of its own.
const THERE: f32 = 0.57;
/// What is less likely than .15 is none. Files keep the steps from there on, and [`OWN`] for a word of the same language.
const DOUBTED: f32 = -1.735;
pub const OWN: u8 = 128;
/// How sure it is that a word comes from another one as dictionaries say, for [`come`]. `place`: how sure they make it. `own`: which part of the
/// dictionaries of the same language have the other word too, if any does.
pub fn comes(word: &str, name: &str, place: f32, own: Option<f32>) -> Option<u8> {
    let (by, place) = (COMES[own.is_some() as usize], place.clamp(0.02, 0.98));
    let letters = Letters::own().odds(word, name)?.clamp(-12.0, 20.0);
    let long = word.chars().count() as f32;
    let sure = by[0] + by[1] * (place / (1.0 - place)).ln() + by[2] * letters + by[3] * long.ln() + by[4] * own.unwrap_or(1.0).ln();
    (sure >= DOUBTED).then(|| ((sure - DOUBTED) * STEP).round().min(OWN as f32 - 1.0) as u8 | if own.is_some() { OWN } else { 0 })
}
/// How likely that is, in parts of 255, where such a part of the dictionaries of the other language have the word.
pub fn come(sure: u8, there: f32) -> Option<u8> {
    let own = if sure & OWN > 0 { THERE * there.ln() } else { 0.0 };
    let sure = DOUBTED + (sure & !OWN) as f32 / STEP + own;
    (sure >= DOUBTED).then(|| (255.0 / (1.0 + (-sure).exp())).round() as u8)
}
impl Translated {
    /// `pairs`: places in the [`Order`] of `words` words, the lesser one above 32 bits, each pair once.
    pub fn new(words: usize, pairs: &[u64]) -> Translated {
        let ends = |x: &u64| [(x >> 32) as usize, *x as u32 as usize];
        let mut at = vec![0u32; words + 1];
        pairs.iter().flat_map(ends).for_each(|w| at[w + 1] += 1);
        (0..words).for_each(|i| at[i + 1] += at[i]);
        let mut next = at.clone();
        let mut to = vec![0u32; 2 * pairs.len()];
        let mut put = |w: usize, c: usize| {
            to[next[w] as usize] = c as u32;
            next[w] += 1;
        };
        // They are sorted, so each gets the lesser ones first, and all of them in their order.
        pairs.iter().map(ends).for_each(|[a, b]| put(b, a));
        pairs.iter().map(ends).for_each(|[a, b]| put(a, b));
        Translated { at, to, ends: vec![0], letters: vec![] }
    }
    fn of(&self, w: u32) -> &[u32] {
        &self.to[self.at[w as usize] as usize..self.at[w as usize + 1] as usize]
    }
    pub fn has(&self, w: u32) -> bool {
        !self.of(w).is_empty()
    }
    /// Tells how the next words of the [`Order`] are written, those that have no translation in any way.
    pub fn spell(&mut self, words: &[Option<Vec<u16>>]) {
        for w in words {
            self.letters.extend(w.iter().flatten());
            self.ends.push(self.letters.len() as u32);
        }
    }
    fn letters(&self, w: u32) -> &[u16] {
        &self.letters[self.ends[w as usize] as usize..self.ends[w as usize + 1] as usize]
    }
    /// The best relatives of the words of a language in each other one. `from`: what these come from, in their order.
    pub fn relatives(&self, order: &Order, lang: usize, from: &[From], threads: usize) -> Found {
        let (own, table) = (order.of(lang), Letters::own());
        type Room = (Map<u16>, Vec<(u32, f32)>);
        lists(threads, own.len(), Room::default, |(met, best), i, out| {
            let x = own.start + i as u32;
            let (letters, said) = (self.letters(x), self.of(x));
            let stated = &from[from.partition_point(|f| f.0 < x)..];
            let stated = &stated[..stated.partition_point(|f| f.0 == x)];
            met.clear();
            best.clear();
            best.extend(stated.iter().map(|f| (f.1, f.2 as f32 / 255.0)).map(|(z, p)| (z, (p / (1.0 - p).max(0.01)).ln())));
            let said = if letters.is_empty() { &[] } else { said };
            // Words that have a translation in common with it, and how many.
            for b in said {
                let all = self.of(*b);
                let from = all.partition_point(|z| *z < own.start);
                if all[from..].iter().take(MANY + 1).take_while(|z| **z < own.end).count() > MANY {
                    continue;
                }
                for (_, some) in order.parts(all, |z| *z).filter(|(l, some)| *l != lang && some.len() <= MANY) {
                    some.iter().for_each(|z| *met.entry(*z as u64).or_default() += 1);
                }
            }
            let mut add = |z: u32, more: f32| {
                let other = self.letters(z);
                let odds = if other.is_empty() { f32::MIN } else { table.between(letters, other) + more };
                if odds >= LEAST {
                    best.push((z, TRUST[0] + TRUST[1] * odds));
                }
            };
            said.iter().for_each(|z| add(*z, 0.0));
            met.iter().map(|(z, n)| (*z as u32, *n)).filter(|z| said.binary_search(&z.0).is_err()).for_each(|(z, n)| add(z, EACH * (n as f32).ln() - ROUND));
            best.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
            best.dedup_by_key(|z| z.0);
            let reach = |z: u32| stated.iter().find(|f| f.1 == z).map_or_else(|| table.reach(letters, self.letters(z)).round().min(STATED as f32 - 1.0) as u8, |f| STATED | f.2 >> 1);
            for (_, some) in order.parts(best, |z| z.0) {
                let mut some = some.to_vec();
                some.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
                some.truncate(KEEP);
                some.sort_unstable_by_key(|z| z.0);
                out.extend(some.into_iter().map(|(z, sure)| (z, steps(sure), reach(z))));
            }
        })
    }
}

/// The best relatives of all words in other languages.
pub struct Abroad {
    languages: usize,
    at: Vec<u32>,
    word: Vec<u32>,
    odds: Vec<u8>,
    reach: Vec<u8>,
}
impl Default for Abroad {
    fn default() -> Abroad {
        Abroad { languages: 0, at: vec![0], word: vec![], odds: vec![], reach: vec![] }
    }
}
impl Abroad {
    /// Those of the words of the next language in the [`Order`].
    pub fn add(&mut self, (at, all): Found) {
        let from = self.word.len() as u32;
        self.languages += 1;
        self.at.extend(at[1..].iter().map(|x| from + x));
        self.word.extend(all.iter().map(|x| x.0));
        self.odds.extend(all.iter().map(|x| x.1));
        self.reach.extend(all.iter().map(|x| x.2));
    }
    fn of(&self, w: u32) -> impl Iterator<Item = Kin> + '_ {
        (self.at[w as usize] as usize..self.at[w as usize + 1] as usize).map(|i| (self.word[i], self.odds[i], self.reach[i]))
    }
    pub fn has(&self, w: u32) -> bool {
        self.at[w as usize] < self.at[w as usize + 1]
    }
    /// Of how many languages it has them.
    pub fn languages(&self) -> usize {
        self.languages
    }
    pub fn len(&self) -> usize {
        self.word.len()
    }
    pub fn is_empty(&self) -> bool {
        self.word.is_empty()
    }
}

/// Which words of a language are akin and how likely, as its web has it.
#[derive(Default)]
pub struct Kept {
    at: Vec<u32>,
    word: Vec<u32>,
    likely: Vec<u8>,
}
impl Kept {
    /// `wanted`: the words that will be asked for. The others are left out, and so is what is less likely than `least`.
    pub fn read(web: &Web, threads: usize, least: f32, wanted: impl Fn(u32) -> bool + Sync) -> Option<Kept> {
        let parts = web.parts(threads, |part| {
            let mut out = Kept::default();
            for (w, row) in part.rows() {
                if wanted(w) {
                    for (_, (c, p)) in row.filter(|x| wanted(x.1.0) && likely(x.1.1) >= least) {
                        out.word.push(*c);
                        out.likely.push(*p);
                    }
                }
                out.at.push(out.word.len() as u32);
            }
            // No more room than it needs, there are many of them.
            out.word.shrink_to_fit();
            out.likely.shrink_to_fit();
            out
        })?;
        let all = parts.iter().map(|p| p.word.len()).sum();
        let mut kept = Kept { at: Vec::with_capacity(web.len() + 1), word: Vec::with_capacity(all), likely: Vec::with_capacity(all) };
        kept.at.push(0);
        for p in parts {
            let before = kept.word.len() as u32;
            kept.at.extend(p.at.iter().map(|x| before + x));
            kept.word.extend(p.word);
            kept.likely.extend(p.likely);
        }
        Some(kept)
    }
    fn places(&self, w: u32) -> Range<usize> {
        self.at[w as usize] as usize..self.at[w as usize + 1] as usize
    }
    fn likely(&self, a: u32, b: u32) -> f32 {
        if a == b {
            return 1.0;
        }
        let own = self.places(a);
        self.word[own.clone()].binary_search(&b).map_or(0.0, |i| likely(self.likely[own.start + i]))
    }
    pub fn len(&self) -> usize {
        self.word.len()
    }
    pub fn is_empty(&self) -> bool {
        self.word.is_empty()
    }
}

/// A word that more words of a language come from than so many says little of any two of them.
const COME: usize = 32;
/// So likely it has to be that two words come from akin ones.
const AKIN: f32 = 0.2;
/// Words of a language that come from akin ones, to be laid beside each other. There are many of them, so they are only told word by word.
#[derive(Default)]
pub struct Joined {
    from: Arc<Vec<From>>,
    /// The first word of the language, and what its words come from: the words of each, with how likely that is, and those that are akin to it.
    start: u32,
    sources: Vec<u32>,
    words: (Vec<u32>, Vec<(u32, u8)>),
    akin: (Vec<u32>, Vec<(u32, u8)>),
}
impl Joined {
    /// `from`: what the words of a language come from, in their order, `webs`: those of all languages.
    pub fn new(from: Arc<Vec<From>>, lang: usize, order: &Order, webs: &[Kept], threads: usize) -> Joined {
        let mut by: Vec<(u32, u32, u8)> = from.iter().map(|f| (f.1, f.0, f.2)).collect();
        by.sort_unstable();
        let all: Vec<&[(u32, u32, u8)]> = by.chunk_by(|a, b| a.0 == b.0).filter(|some| some.len() <= COME).collect();
        let sources: Vec<u32> = all.iter().map(|some| some[0].0).collect();
        let words = lists(threads, all.len(), || (), |_, i, out| out.extend(all[i].iter().map(|x| (x.1, x.2))));
        let akin = lists(threads, all.len(), || (), |_, i, out| {
            let other = order.lang(sources[i]);
            let (web, start) = (&webs[other], order.of(other).start);
            out.push((i as u32, step(1.0)));
            out.extend(web.places(sources[i] - start).filter(|k| likely(web.likely[*k]) >= AKIN).filter_map(|k| Some((sources.binary_search(&(start + web.word[k])).ok()? as u32, web.likely[k]))));
        });
        Joined { from, start: order.of(lang).start, sources, words, akin }
    }
    /// Those that go with a word, by their numbers in the language, in their order.
    pub fn of(&self, w: u32, out: &mut Vec<u32>) {
        out.clear();
        let own = self.start + w;
        fn some((at, all): &(Vec<u32>, Vec<(u32, u8)>), i: usize) -> &[(u32, u8)] {
            &all[at[i] as usize..at[i + 1] as usize]
        }
        for (_, z, sure) in self.from[self.from.partition_point(|f| f.0 < own)..].iter().take_while(|f| f.0 == own) {
            let Ok(i) = self.sources.binary_search(z) else { continue };
            for (k, p) in some(&self.akin, i) {
                let p = likely(*p) / 255.0;
                out.extend(some(&self.words, *k as usize).iter().filter(|x| x.0 != own && (*sure).min(x.1) as f32 * p >= AKIN).map(|x| x.0 - self.start));
            }
        }
        out.sort_unstable();
        out.dedup();
    }
}

/// A word stands with so many of its relatives that are as sure as this.
const FAMILY: usize = 6;
const SURE: f32 = 0.97;
/// So many relatives of such a family are looked at in each other language.
const LOOKED: usize = 5;
/// What the trees get. First how likely two words are akin by themselves, as the logarithm of the odds. Then of their families, and once more of the
/// two words alone: in how many languages their relatives go together, and in how many not | the same, but each language counts as much as it is sure
/// that these are relatives | how surely they go together where they do so best, and in the mean | the sum of the logarithms of the odds. And in the end of the
/// families and of the words alone, if dictionaries state where both come from: how surely these are akin, and how surely not.
///
/// How many relatives there are, here or elsewhere, is not among them. It says which dictionaries somebody has and how well known a word is, and
/// trees that know it are worse in languages that they have not seen.
pub const NAMES: [&str; NUMBERS] =
    ["p", "together", "apart", "surely", "not", "best", "mean", "odds", "wtogether", "wapart", "wsurely", "wnot", "wbest", "wmean", "wodds", "one", "two", "wone", "wtwo", "named", "shared"];
pub const NUMBERS: usize = 21;
const SAID: usize = 7;
/// Words that are not as likely akin as this come from two sources.
const APART: f32 = 0.3;

/// Where two words have a stretch of letters in common that is at least so long, and so much of the shorter one, all that is asked is whether that
/// is one root: "Haus" in "Landhaus" and "Haustür". What only goes with the "Land" says nothing about it, nor does a relative that has none of it.
const STRETCH: usize = 3;
const PART: f32 = 0.5;

/// Which words of the language that is looked at are surely akin, the best known ones of these for each word, and how the words are written.
pub struct Own {
    web: Kept,
    near: Vec<[u32; FAMILY]>,
    ends: Vec<u32>,
    letters: Vec<u16>,
}
/// The longest stretch of letters that two words have in common: where it is in the first one.
fn stretch(x: &[u16], y: &[u16]) -> Range<usize> {
    const LONG: usize = 40;
    let (x, y) = (&x[..x.len().min(LONG)], &y[..y.len().min(LONG)]);
    let (mut before, mut best) = ([0u8; LONG + 1], 0..0);
    for (i, a) in x.iter().enumerate() {
        let mut last = 0;
        for (j, b) in y.iter().enumerate() {
            let same = if a == b { last + 1 } else { 0 };
            last = std::mem::replace(&mut before[j + 1], same);
            if same as usize > best.len() {
                best = i + 1 - same as usize..i + 1;
            }
        }
    }
    best
}
/// The stretch of letters in the first of two words that is asked about, or nothing if all of both words is.
fn in_question(x: &[u16], y: &[u16]) -> Option<Range<usize>> {
    Some(stretch(x, y)).filter(|s| s.len() >= STRETCH && s.len() as f32 >= PART * x.len().min(y.len()) as f32)
}
/// How many letters of either word a relative elsewhere has to go with if it is to say something of the two together.
pub fn asked_from(x: &str, y: &str) -> [usize; 2] {
    let [x, y] = [x, y].map(|w| w.encode_utf16().collect::<Vec<_>>());
    [(&x, &y), (&y, &x)].map(|(x, y)| in_question(x, y).map_or(0, |s| s.start + s.len().div_ceil(2)))
}
impl Own {
    pub fn read(web: &Web, threads: usize) -> Option<Own> {
        let words = web.words(threads)?;
        let known = web.known(threads)?;
        let web = Kept::read(web, threads, SURE, |_| true)?;
        // Dictionaries of other languages tell most of the words that are known best.
        let near = fill(threads, words.len(), |w| {
            let mut all: Vec<(u8, u8, u32)> = web.places(w as u32).map(|i| (known[web.word[i] as usize], web.likely[i], web.word[i])).collect();
            all.sort_unstable_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)).then(a.2.cmp(&b.2)));
            std::array::from_fn(|i| all.get(i).map_or(u32::MAX, |x| x.2))
        });
        let (mut ends, mut letters) = (Vec::with_capacity(words.len() + 1), Vec::new());
        ends.push(0);
        for i in 0..words.len() {
            letters.extend(plain(words.get(i)).encode_utf16());
            ends.push(letters.len() as u32);
        }
        Some(Own { web, near, ends, letters })
    }
    fn letters(&self, w: u32) -> &[u16] {
        &self.letters[self.ends[w as usize] as usize..self.ends[w as usize + 1] as usize]
    }
    /// The stretch of letters that is asked about, or none if all of both words is.
    fn shared(&self, w: u32, c: u32) -> &[u16] {
        let (x, y) = (self.letters(w), self.letters(c));
        in_question(x, y).map_or(&[], |s| &x[s])
    }
    /// How many letters of a word a relative elsewhere has to go with if it is to say something of such a stretch. Nothing if the word itself does not
    /// have most of it.
    fn least(&self, w: u32, shared: &[u16]) -> Option<u8> {
        if shared.is_empty() {
            return Some(0);
        }
        let own = stretch(self.letters(w), shared);
        (own.len() as f32 > PART * shared.len() as f32).then(|| (own.start + own.len().div_ceil(2)) as u8)
    }
}
/// What it takes to look at the words of a language.
pub struct Look<'a> {
    pub order: &'a Order,
    pub abroad: &'a Abroad,
    /// The webs of all languages, as far as their words have relatives elsewhere.
    pub webs: &'a [Kept],
    pub lang: usize,
    pub own: &'a Own,
}
/// Room for one thread.
#[derive(Default)]
pub struct Room([Vec<Kin>; 2]);
/// How likely it is that a word is a relative, by these steps.
fn trust(steps: u8) -> f32 {
    static ALL: OnceLock<[f32; 256]> = OnceLock::new();
    ALL.get_or_init(|| std::array::from_fn(|i| 1.0 / (1.0 + (-(FIRST + i as f32 / STEP)).exp())))[steps as usize]
}
impl Look<'_> {
    /// The relatives elsewhere of a word that say something of the stretch of letters that is asked about.
    fn relatives(&self, w: u32, shared: &[u16], out: &mut Vec<Kin>) {
        if let Some(least) = self.own.least(w, shared) {
            out.extend(self.abroad.of(self.order.of(self.lang).start + w).filter(|x| x.2 >= least));
        }
    }
    /// The same of a word and of those that are surely its own: not of the other one, and nearer to this than to that.
    fn family(&self, w: u32, other: u32, shared: &[u16], out: &mut Vec<Kin>) {
        out.clear();
        self.relatives(w, shared, out);
        let (web, near) = (&self.own.web, &self.own.near);
        let mut many = 1;
        for m in near[w as usize].iter().take_while(|m| **m != u32::MAX) {
            if *m != other && !near[other as usize].contains(m) && web.likely(*m, other) < web.likely(*m, w) {
                self.relatives(*m, shared, out);
                many += 1;
            }
        }
        if many == 1 {
            return;
        }
        // The best of each language, once each.
        out.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
        out.dedup_by_key(|x| x.0);
        let (mut i, mut kept) = (0, 0);
        while i < out.len() {
            let to = self.order.of(self.order.lang(out[i].0)).end;
            let end = i + out[i..].iter().position(|x| x.0 >= to).unwrap_or(out.len() - i);
            if end - i > LOOKED {
                out[i..end].sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            }
            for j in i..end.min(i + LOOKED) {
                out[kept] = out[j];
                kept += 1;
            }
            i = end;
        }
        out.truncate(kept);
    }
    /// What each language says that has relatives of both.
    fn says(&self, one: &[Kin], other: &[Kin], out: &mut [f32], stated: &mut [f32]) {
        let mut others = self.order.parts(other, |x| x.0).peekable();
        let mut sum = 0.0f32;
        for (lang, x) in self.order.parts(one, |x| x.0) {
            while others.next_if(|y| y.0 < lang).is_some() {}
            let Some((_, y)) = others.next_if(|y| y.0 == lang) else { continue };
            let (web, from) = (&self.webs[lang], self.order.of(lang).start);
            let (mut sure, mut akin) = (0.0f32, 0.0f32);
            let (mut named, mut come) = (0.0f32, 0.0f32);
            for (i, p, r) in x {
                for (j, q, s) in y {
                    let (both, likely) = (trust(*p) * trust(*q), web.likely(i - from, j - from));
                    sure = sure.max(both);
                    akin = akin.max(likely * both.sqrt().max(0.5));
                    if *r.min(s) >= STATED {
                        let least = (r.min(s) - STATED) as f32 / 127.0;
                        named = named.max(least);
                        come = come.max(least * likely);
                    }
                }
            }
            sum += sure;
            stated[0] = stated[0].max(come);
            if come < APART * named {
                stated[1] = stated[1].max(named);
            }
            let p = akin.clamp(0.02, 0.98);
            let apart = (akin < 0.5) as usize;
            out[apart] += 1.0;
            out[2 + apart] += sure;
            out[4] = out[4].max(akin);
            out[5] += sure * akin;
            out[6] += sure * (p / (1.0 - p)).ln();
        }
        out[5] /= sum.max(f32::MIN_POSITIVE);
    }
    /// What is known of two words of the language, or nothing if no other one has relatives of both. `p`: how likely they are akin by themselves, `said`: what
    /// dictionaries state of the two.
    pub fn numbers(&self, w: u32, c: u32, p: f32, said: [f32; 2], room: &mut Room) -> Option<[f32; NUMBERS]> {
        let (w, c) = (w.min(c), w.max(c));
        let Room([one, other]) = room;
        let shared = self.own.shared(w, c);
        self.family(w, c, shared, one);
        if one.is_empty() {
            return None;
        }
        self.family(c, w, shared, other);
        if other.is_empty() {
            return None;
        }
        let mut x = [0.0; NUMBERS];
        let (told, stated) = x.split_at_mut(1 + 2 * SAID);
        let (families, words) = told[1..].split_at_mut(SAID);
        self.says(one, other, families, &mut stated[..2]);
        if families[0] + families[1] == 0.0 {
            return None;
        }
        for (out, w) in [(&mut *one, w), (&mut *other, c)] {
            out.clear();
            self.relatives(w, shared, out);
        }
        self.says(one, other, words, &mut stated[2..4]);
        stated[4..].copy_from_slice(&said);
        x[0] = (p / (1.0 - p)).ln();
        Some(x)
    }
}

#[cfg(test)]
mod tests {
    use super::super::web::small;
    use super::*;

    /// "Hueso" and "osario" share two letters and no translation, but Latin has a family of the two words that they come from. "Oso" comes from another one.
    #[test]
    fn words_of_one_source_are_akin() {
        let (es, la) = (["hueso", "osario", "oso"], ["ossarium", "ossum", "ursus"]);
        let webs = [small(&es, &[]), small(&la, &[("ossarium", "ossum", 0.97), ("ossum", "ursus", 0.1)])];
        let order = Order::new([3, 3].into_iter());
        let from: Vec<From> = vec![(0, 4, 230), (1, 3, 230), (2, 5, 230)];
        let mut said = Translated::new(6, &[]);
        said.spell(&vec![None; 6]);
        let mut abroad = Abroad::default();
        abroad.add(said.relatives(&order, 0, &from, 1));
        abroad.add(said.relatives(&order, 1, &[], 1));
        assert!(abroad.of(0).map(|k| k.0).eq([4]) && !abroad.has(4));
        let kept = webs.each_ref().map(|w| Kept::read(w, 1, 0.0, |_| true).unwrap());
        let own = Own::read(&webs[0], 1).unwrap();
        let look = Look { order: &order, abroad: &abroad, webs: &kept, lang: 0, own: &own };
        let best = |a: u32, b: u32| look.numbers(a, b, 0.03, [0.0; 2], &mut Room::default()).unwrap()[NAMES.iter().position(|n| *n == "best").unwrap()];
        assert!(best(0, 1) > 0.8 && best(0, 2) < 0.4, "{} {}", best(0, 1), best(0, 2));
        let stated = |a: u32, b: u32| look.numbers(a, b, 0.03, [0.0; 2], &mut Room::default()).unwrap()[15..19].iter().map(|x| (x * 10.0).round() as u32).collect::<Vec<_>>();
        assert_eq!((stated(0, 1), stated(0, 2)), (vec![9, 0, 9, 0], vec![0, 9, 0, 9]));
        let laid = |from: &[From]| {
            let all = Joined::new(Arc::new(from.to_vec()), 0, &order, &kept, 1);
            (0..3).map(|w| { let mut out = vec![]; all.of(w, &mut out); out }).collect::<Vec<_>>()
        };
        assert_eq!(laid(&from), [vec![1], vec![0], vec![]]);
        assert_eq!(laid(&[(0, 4, 230), (1, 4, 230), (2, 4, 40)]), [vec![1], vec![0], vec![]]);
    }

    /// Names of places stand in the article of "boire" too. A short word may have lost all that its source is known by, a long one has not.
    #[test]
    fn letters_tell_what_a_word_comes_from() {
        let likely = |w: &str, name: &str| comes(w, name, 0.55, None).and_then(|p| come(p, 0.5)).map_or(0.0, |p| p as f32 / 255.0);
        assert!(likely("boire", "bibere") > likely("boire", "badil") + 0.1, "{} {}", likely("boire", "bibere"), likely("boire", "badil"));
        assert!(likely("insulaire", "insularis") > 0.7 && likely("insulaire", "bibere") == 0.0 && likely("oeil", "oculus") > 0.3);
        assert!(comes("bref", "brevis", 0.8, None) > comes("bref", "brevis", 0.2, None));
        // One of fifty French dictionaries has "oculus", and most Latin ones. All have "ocelot", and some Latin one does too.
        let own = |name: &str, here: f32, there: f32| comes("oeil", name, 0.55, Some(here)).and_then(|p| come(p, there)).unwrap_or(0);
        assert!(own("oculus", 0.03, 0.9) > 100 && own("oculus", 0.03, 0.9) > own("oculus", 0.03, 0.1) && own("oculus", 0.9, 0.9) == 0, "{} {}", own("oculus", 0.03, 0.9), own("oculus", 0.03, 0.1));
    }

    /// Two Spanish words that look alike, two that are akin, and what became of them in Portuguese and French.
    #[test]
    fn other_languages_know_better() {
        let (es, fr, pt) = (["hombre", "hombro", "humanidad", "humano"], ["homme", "humain", "humanité"], ["homem", "humanidade", "humano", "ombro"]);
        let webs = [
            small(&es, &[("hombre", "hombro", 0.9), ("humanidad", "humano", 0.9)]),
            small(&fr, &[("humain", "humanité", 0.97)]),
            small(&pt, &[("humanidade", "humano", 0.97)]),
        ];
        let names: Vec<&str> = es.into_iter().chain(fr).chain(pt).collect();
        let order = Order::new([es.len(), fr.len(), pt.len()].into_iter());
        assert_eq!((order.len(), order.of(1), [0, 3, 4, 7, 10].map(|w| order.lang(w))), (names.len(), 4..7, [0, 0, 1, 2, 2]));
        let id = |lang: usize, w: &str| order.of(lang).find(|i| names[*i as usize] == w).unwrap();
        // Nobody translates "hombre" by "homem", but both by "homme".
        let mut pairs: Vec<u64> = [((0, "hombre"), (1, "homme")), ((1, "homme"), (2, "homem")), ((0, "hombro"), (2, "ombro")), ((0, "humano"), (1, "humain")), ((0, "humano"), (2, "humano")), ((0, "humanidad"), (1, "humanité")), ((0, "humanidad"), (2, "humanidade"))]
            .map(|(a, b)| (id(a.0, a.1) as u64) << 32 | id(b.0, b.1) as u64).into();
        pairs.sort_unstable();
        let mut said = Translated::new(order.len(), &pairs);
        let letters: Vec<_> = names.iter().map(|w| Letters::own().word(&crate::fold(w))).collect();
        letters.chunks(3).for_each(|some| said.spell(some));
        let mut abroad = Abroad::default();
        (0..3).for_each(|lang| abroad.add(said.relatives(&order, lang, &[], 2)));
        assert_eq!(abroad.languages(), 3);
        let of = |lang: usize, w: &str| abroad.of(id(lang, w)).map(|x| names[x.0 as usize]).collect::<Vec<_>>();
        assert_eq!((of(0, "hombro"), of(0, "humano"), of(2, "ombro")), (vec!["ombro"], vec!["humain", "humano"], vec!["hombro"]));
        assert!(of(0, "hombre").contains(&"homem"), "{:?}", of(0, "hombre"));
        let kept: Vec<Kept> = webs.iter().enumerate().map(|(i, w)| Kept::read(w, 2, 0.0, |w| abroad.has(order.of(i).start + w)).unwrap()).collect();
        let own = Own::read(&webs[0], 2).unwrap();
        let look = Look { order: &order, abroad: &abroad, webs: &kept, lang: 0, own: &own };
        let numbers = |a: &str, b: &str| look.numbers(id(0, a), id(0, b), 0.9, [2.0, 1.0], &mut Room::default()).unwrap();
        let number = |x: &[f32; NUMBERS], name: &str| x[NAMES.iter().position(|n| *n == name).unwrap()];
        let (apart, together) = (numbers("hombre", "hombro"), numbers("humanidad", "humano"));
        assert_eq!((number(&apart, "together"), number(&apart, "apart"), number(&apart, "best")), (0.0, 1.0, 0.0));
        assert_eq!((number(&together, "together"), number(&together, "apart"), number(&together, "wtogether")), (2.0, 0.0, 2.0));
        assert!(number(&together, "best") > 0.8 && number(&together, "odds") > 0.0 && number(&apart, "odds") < 0.0);
        assert_eq!((numbers("hombro", "hombre"), &apart[19..]), (apart, &[2.0, 1.0][..]));
        // Trees of the app take from the one and give to the other.
        let trees = &super::super::shared::Trees::own()[7];
        assert!(trees.odds(&apart) < 0.0 && trees.odds(&together) > 0.0, "{} {}", trees.odds(&apart), trees.odds(&together));
    }
}
