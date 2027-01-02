//! Which letters of two languages answer to one another in words of one origin: "z" of German to "t" of English in "zehn" and "ten", "Zunge" and "tongue",
//! "pf" to "p" in "Pfeffer" and "pepper". By that linguists tell what two languages have from one ancestor, or from each other, from what only looks alike.
//!
//! No such rule is written down here. Dictionaries tell which words mean the same; those of them are taken whose letters go together as those of any two
//! languages do ([`Letters`]), and all of them at once teach which letters of these two belong together. Several letters may write one sound, so that any few
//! consonants may answer to any few, and the vowels between two consonants stay together. That is the usual way to find letters for sounds: each pair of
//! words is laid side by side in all ways, each way counts as much as is known of its parts, and what comes of that is known the next time.
//!
//! What is told at the end are the consonants before the vowel of a root, that vowel, and the consonants after it, each with how many roots show it.

use super::{abroad::Letters, family::Texts, laws};
use std::{cmp::Reverse, collections::{BTreeMap, BTreeSet, HashMap, HashSet}};

/// So many letters of one word may be one part, and so many of both together.
const LONG: usize = 4;
const BOTH: usize = 6;
/// How often everything is laid side by side. After that hardly anything changes.
const ROUNDS: usize = 8;
/// A part that comes so much less often than it seems is none: an accident of a few words.
const RARE: f64 = 0.5;
/// What is known of parts before the first round: of a letter by itself, of two that are as alike as any, and of more of them.
const LOST: f64 = 0.003;
const ALIKE: f64 = 0.02;
const MORE: f64 = 0.002;
const MOST_ALIKE: f64 = 8.0;
/// A part that nobody has seen yet, and a letter or a few that hardly anybody has.
const UNSEEN: f64 = 1e-7;
const SELDOM: f64 = 1e-5;
/// No part says more than that against two words, or for them (logarithms).
const LEAST: f64 = -6.0;
const MOST: f64 = 9.0;
/// "ch" and "h" are "sch" and "sh" if the same letters stand before them in so many of such words.
const JOINED: f32 = 0.75;
/// So many roots make a line. So many lines of each kind are told, each with so many roots.
const ROOTS: usize = 3;
const LINES: usize = 40;
const SHOWN: usize = 300;
/// Scripts are two if not even so many pairs have a letter in common.
const SCRIPTS: f32 = 0.1;
/// No part: one of two words has nothing there.
const NONE: u32 = u32::MAX;
/// From here on the number of a part says only how many letters it has: nobody has seen it.
const STRANGE: u32 = u32::MAX - 16;

/// Two words that mean the same and are likely of one origin.
#[derive(Default, Clone)]
pub struct Two {
    /// Their letters without marks, and as many with those marks that tell one sound from another.
    pub plain: [Vec<u16>; 2],
    pub letters: [Vec<u16>; 2],
    /// Other pairs, by their numbers, with a word that is akin to one of these in its language.
    pub kin: Vec<usize>,
    /// Whether they are surely of one origin.
    pub sure: bool,
}
/// Where in the root something stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Place {
    Before,
    Vowel,
    After,
}
/// What answers to what.
#[derive(Debug, PartialEq)]
pub struct Answer {
    pub place: Place,
    /// Nothing for what the other language has lost.
    pub two: [String; 2],
    /// Whether this is just what one script has most often for a letter of the other one.
    pub usual: bool,
    /// So many roots show it, of so many that have there what the first language has.
    pub roots: usize,
    pub of: usize,
    /// Pairs by their numbers, one for each of some roots: first the sure ones, so many of them, and of either part the earlier ones first.
    pub pairs: Vec<usize>,
    pub sure: usize,
}

/// A letter that writes no vowel though it looks like one with a mark: "й" and "ў", and a "y" that stands before a vowel and behind none.
fn is_vowel(plain: &[u16], letters: &[u16], i: usize) -> bool {
    let vowel = |i: usize| laws::vowel(plain[i]);
    let glide = matches!(letters[i], 0x439 | 0x45e) || plain[i] == 'y' as u16 && plain.len() > i + 1 && vowel(i + 1) && (i == 0 || vowel(i - 1));
    vowel(i) && !glide
}
/// A word and where its vowels are: for each letter whether it is one, and where those of the same kind end.
struct Word<'a> {
    letters: &'a [u16],
    vowels: Vec<bool>,
    ends: Vec<usize>,
}
impl<'a> Word<'a> {
    fn new(plain: &[u16], letters: &'a [u16]) -> Word<'a> {
        let n = plain.len();
        let vowels: Vec<bool> = (0..n).map(|i| is_vowel(plain, letters, i)).collect();
        let mut ends = vec![n; n];
        (0..n.saturating_sub(1)).rev().filter(|i| vowels[*i] != vowels[*i + 1]).for_each(|i| ends[i] = i + 1);
        (0..n.saturating_sub(1)).rev().filter(|i| vowels[*i] == vowels[*i + 1]).for_each(|i| ends[i] = ends[i + 1]);
        Word { letters, vowels, ends }
    }
    /// Whether letters of one kind begin here.
    fn begins(&self, i: usize) -> bool {
        i == 0 || i < self.vowels.len() && self.vowels[i] != self.vowels[i - 1]
    }
}
/// A part of one word and one of the other that answer to each other, or one of them alone: where they begin and end.
type Piece = [[u8; 2]; 2];
/// All parts of two words that there may be, those that begin first before the others.
fn pieces(x: &Word, y: &Word, mut f: impl FnMut(Piece)) {
    let (n, m) = (x.letters.len(), y.letters.len());
    for (i, j) in (0..=n).flat_map(|i| (0..=m).map(move |j| (i, j))) {
        let mut piece = |k: usize, l: usize| f([[i as u8, k as u8], [j as u8, l as u8]]);
        match (x.vowels.get(i), y.vowels.get(j)) {
            (Some(true), Some(true)) => piece(x.ends[i], y.ends[j]),
            (Some(true), _) => piece(x.ends[i], j),
            (_, Some(true)) => piece(i, y.ends[j]),
            _ => {}
        }
        match (x.vowels.get(i), y.vowels.get(j)) {
            (Some(false), Some(false)) => {
                for p in 1..=LONG.min(x.ends[i] - i) {
                    (1..=LONG.min(y.ends[j] - j).min(BOTH - p)).for_each(|q| piece(i + p, j + q));
                }
                // "Regen" and "rain": a consonant is lost with the vowel after it, and another one follows in both.
                if x.begins(i) && x.ends[i] < n {
                    piece(x.ends[x.ends[i]], j);
                }
                if y.begins(j) && y.ends[j] < m {
                    piece(i, y.ends[y.ends[j]]);
                }
            }
            (Some(false), _) if x.begins(i) => piece(x.ends[i], j),
            (_, Some(false)) if y.begins(j) => piece(i, y.ends[j]),
            _ => {}
        }
    }
}
/// What of two words some part is.
trait Both {
    fn letters(&self, p: &Piece) -> [&[u16]; 2];
    /// A consonant and the vowel behind it, of one word alone, are two parts.
    fn cut(&self, p: &Piece) -> Option<[Piece; 2]>;
}
impl Both for [&Word<'_>; 2] {
    fn letters(&self, p: &Piece) -> [&[u16]; 2] {
        [0, 1].map(|s| &self[s].letters[p[s][0] as usize..p[s][1] as usize])
    }
    fn cut(&self, p: &Piece) -> Option<[Piece; 2]> {
        let s = (0..2).find(|s| p[1 - s][0] == p[1 - s][1])?;
        let end = *self[s].ends.get(p[s][0] as usize)? as u8;
        let [mut first, mut second] = [*p; 2];
        (first[s][1], second[s][0]) = (end, end);
        (end < p[s][1]).then_some([first, second])
    }
}
/// A few letters as one number.
fn packed(letters: &[u16]) -> Option<u64> {
    (letters.len() <= LONG).then(|| letters.iter().fold(0, |all, c| all << 16 | *c as u64))
}
/// What is known of each part: how often it comes, and how much that weighs. More letters weigh as much as they would one by one, or nothing would be
/// taken apart.
#[derive(Default)]
struct Parts {
    numbers: Texts<[u64; 2], u32>,
    /// How much one has of a single part, and what it was at first.
    sizes: Vec<f64>,
    weights: Vec<f64>,
    shares: Vec<f64>,
}
impl Parts {
    fn number(&mut self, two: [&[u16]; 2], start: impl FnOnce() -> f64) -> Option<u32> {
        let key = [packed(two[0])?, packed(two[1])?];
        let new = self.sizes.len() as u32;
        let number = *self.numbers.entry(key).or_insert(new);
        if number == new {
            self.sizes.push(size(two[0].len() + two[1].len()));
            self.weights.push(start());
        }
        Some(number)
    }
    /// The number of a part that there is already, or how long it is.
    fn find(&self, two: [&[u16]; 2]) -> Option<u32> {
        let key = [packed(two[0])?, packed(two[1])?];
        Some(self.numbers.get(&key).copied().unwrap_or(STRANGE + (two[0].len() + two[1].len()) as u32))
    }
    fn learn(&mut self, count: Vec<f64>) {
        let all: f64 = count.iter().map(|n| (n - RARE).max(0.0)).sum();
        self.shares = count.into_iter().map(|n| (n - RARE).max(0.0) / all.max(1.0)).collect();
        for ((w, size), share) in self.weights.iter_mut().zip(&self.sizes).zip(&self.shares) {
            *w = share.max(UNSEEN).powf(*size);
        }
    }
    /// How often each part of either language comes, whatever answers to it.
    fn alone(&self) -> [HashMap<u64, f64>; 2] {
        let mut out: [HashMap<u64, f64>; 2] = Default::default();
        for (key, n) in &self.numbers {
            (0..2).for_each(|s| *out[s].entry(key[s]).or_default() += self.shares[*n as usize]);
        }
        out
    }
    fn weight(&self, of: [u32; 2]) -> f64 {
        of.iter().filter(|n| **n != NONE).map(|n| self.weights.get(*n as usize).copied().unwrap_or_else(|| UNSEEN.powf(size((n - STRANGE) as usize)))).product()
    }
}
/// How much a part of so many letters counts.
fn size(letters: usize) -> f64 {
    (letters as f64 / 2.0).max(1.0)
}
/// Two words with all parts that there may be. `of`: the numbers of a part, two for a consonant that is lost with the vowel after it.
struct Laid {
    size: [usize; 2],
    parts: Vec<(Piece, [u32; 2])>,
}
impl Laid {
    /// `number`: that of a part, if it may be one.
    fn new(words: [&Word; 2], mut number: impl FnMut(Piece) -> Option<u32>) -> Laid {
        let mut parts = Vec::new();
        pieces(words[0], words[1], |p| {
            let numbers = match words.cut(&p) {
                Some([first, second]) => number(first).zip(number(second)).map(|(a, b)| [a, b]),
                None => number(p).map(|a| [a, NONE]),
            };
            parts.extend(numbers.map(|n| (p, n)));
        });
        Laid { size: words.map(|w| w.letters.len()), parts }
    }
    fn at(&self, i: u8, j: u8) -> usize {
        i as usize * (self.size[1] + 1) + j as usize
    }
    /// How much of all ways to lay the words side by side has each part, added to `count`.
    fn count(&self, known: &Parts, count: &mut [f64]) {
        let all = (self.size[0] + 1) * (self.size[1] + 1);
        let (mut before, mut after) = (vec![0.0; all], vec![0.0; all]);
        (before[0], after[all - 1]) = (1.0, 1.0);
        let weights: Vec<f64> = self.parts.iter().map(|p| known.weight(p.1)).collect();
        for (([x, y], _), w) in self.parts.iter().zip(&weights) {
            before[self.at(x[1], y[1])] += before[self.at(x[0], y[0])] * w;
        }
        for (([x, y], _), w) in self.parts.iter().zip(&weights).rev() {
            after[self.at(x[0], y[0])] += after[self.at(x[1], y[1])] * w;
        }
        let sum = before[all - 1];
        if sum > 0.0 {
            for (([x, y], of), w) in self.parts.iter().zip(&weights) {
                let n = before[self.at(x[0], y[0])] * w * after[self.at(x[1], y[1])] / sum;
                of.iter().filter(|n| **n != NONE).for_each(|i| count[*i as usize] += n);
            }
        }
    }
    /// The best of all ways.
    fn way(&self, known: &Parts) -> Vec<Piece> {
        let all = (self.size[0] + 1) * (self.size[1] + 1);
        let mut best: Vec<(f64, usize)> = vec![(0.0, usize::MAX); all];
        best[0].0 = 1.0;
        for (n, ([x, y], of)) in self.parts.iter().enumerate() {
            let new = best[self.at(x[0], y[0])].0 * known.weight(*of);
            let old = &mut best[self.at(x[1], y[1])];
            if new > old.0 {
                *old = (new, n);
            }
        }
        let (mut way, mut at) = (Vec::new(), all - 1);
        while let Some((p, _)) = self.parts.get(best[at].1) {
            way.push(*p);
            at = self.at(p[0][0], p[1][0]);
        }
        way.reverse();
        way
    }
}

/// Two words side by side, as far as their roots go.
struct Side<'a> {
    words: [Word<'a>; 2],
    way: Vec<Piece>,
}
impl<'a> Side<'a> {
    fn new(words: [Word<'a>; 2], all: Vec<Piece>) -> Side<'a> {
        let both = [&words[0], &words[1]];
        let way = all.into_iter().flat_map(|p| both.cut(&p).map_or(vec![p], Vec::from)).collect();
        Side { words, way }
    }
    fn has(&self, p: &Piece, s: usize) -> bool {
        p[s][0] < p[s][1]
    }
    fn letters(&self, p: &Piece, s: usize) -> &[u16] {
        &self.words[s].letters[p[s][0] as usize..p[s][1] as usize]
    }
    fn vowel(&self, p: &Piece) -> bool {
        (0..2).any(|s| self.has(p, s) && self.words[s].vowels[p[s][0] as usize])
    }
    /// Consonants of both words.
    fn consonants(&self, p: &Piece) -> Option<[&[u16]; 2]> {
        (self.has(p, 0) && self.has(p, 1) && !self.vowel(p)).then(|| [0, 1].map(|s| self.letters(p, s)))
    }
    /// What answers to what in the root, which begins the words: nothing if one of them has a vowel before it that the other one lacks.
    fn root(&self) -> Option<Vec<(Place, Piece)>> {
        let Some(vowel) = self.way.iter().position(|p| self.vowel(p)) else {
            // Nobody writes vowels here.
            return Some(self.way.iter().enumerate().map(|(i, p)| (if i == 0 { Place::Before } else { Place::After }, *p)).collect());
        };
        let both = (0..2).all(|s| self.has(&self.way[vowel], s));
        let after = self.way[vowel + 1..].iter().take_while(|p| !self.vowel(p)).map(|p| (Place::After, *p));
        both.then(|| self.way[..vowel].iter().map(|p| (Place::Before, *p)).chain([(Place::Vowel, self.way[vowel])]).chain(after).collect())
    }
    /// How a part is told. What nobody writes is a vowel too.
    fn text(&self, place: Place, p: &Piece, s: usize) -> String {
        let letters = self.letters(p, s);
        if place == Place::Vowel {
            return laws::letter(letters, (p[s][0] as usize).checked_sub(1).map_or(0, |i| self.words[s].letters[i]));
        }
        String::from_utf16_lossy(letters)
    }
}
/// The same with each letter once: "tt" says no more than "t".
fn single(text: &str) -> String {
    let mut last = None;
    text.chars().filter(|c| last.replace(*c) != Some(*c)).collect()
}

/// Pairs of words, by their numbers, with all ways to lay them side by side.
type All<'a> = Vec<(usize, [Word<'a>; 2], Laid)>;
/// What these pairs teach of the letters of their languages.
fn teach(pairs: &[Two]) -> (Parts, All<'_>) {
    let (table, mut known, mut all) = (Letters::own(), Parts::default(), All::new());
    for (n, two) in pairs.iter().enumerate() {
        let words = [0, 1].map(|s| Word::new(&two.plain[s], &two.letters[s]));
        let codes = [0, 1].map(|s| table.word(&String::from_utf16_lossy(&two.plain[s])));
        let [Some(x), Some(y)] = &codes else { continue };
        let both = [&words[0], &words[1]];
        let laid = Laid::new(both, |p| {
            let parts = both.letters(&p);
            known.number(parts, || {
                if parts.iter().any(|t| t.is_empty()) {
                    return LOST;
                }
                let codes = [&x[p[0][0] as usize..p[0][1] as usize], &y[p[1][0] as usize..p[1][1] as usize]];
                let best = codes[0].iter().flat_map(|a| codes[1].iter().map(|b| table.two(*a, *b))).fold(0.0, f64::max).min(MOST_ALIKE);
                let size = size(parts[0].len() + parts[1].len());
                if size == 1.0 || both[0].vowels[p[0][0] as usize] { ALIKE * best } else { (MORE * best).powf(size / 2.0) }
            })
        });
        all.push((n, words, laid));
    }
    for _ in 0..ROUNDS {
        let mut count = vec![0.0; known.weights.len()];
        all.iter().for_each(|a| a.2.count(&known, &mut count));
        known.learn(count);
    }
    (known, all)
}
/// What the letters of two languages say of any two words.
pub struct Taught {
    known: Parts,
    alone: [HashMap<u64, f64>; 2],
}
impl Taught {
    /// By words that are likely of one origin.
    pub fn by(pairs: &[Two]) -> Taught {
        let (known, _) = teach(pairs);
        let alone = known.alone();
        Taught { known, alone }
    }
    /// How much likelier the letters of two words answer to each other because of one origin than by chance, as a logarithm: those of the whole words, and
    /// those of their roots, if these can be told.
    pub fn odds(&self, plain: [&[u16]; 2]) -> (f32, Option<f32>) {
        let words = plain.map(|w| Word::new(w, w));
        let both = [&words[0], &words[1]];
        let way = Laid::new(both, |p| self.known.find(both.letters(&p))).way(&self.known);
        let side = Side::new(words, way);
        let one = |p: &Piece| {
            let keys = [0, 1].map(|s| packed(side.letters(p, s)).unwrap_or(0));
            let share = self.known.numbers.get(&keys).map_or(0.0, |n| self.known.shares[*n as usize]).max(UNSEEN);
            let [a, b] = [0, 1].map(|s| self.alone[s].get(&keys[s]).copied().unwrap_or(0.0).max(SELDOM));
            (share / (a * b)).ln().clamp(LEAST, MOST) as f32
        };
        (side.way.iter().map(one).sum(), side.root().map(|r| r.iter().map(|r| one(&r.1)).sum()))
    }
}
/// What answers to what in these words, the best known ones first. What most roots show comes first.
pub fn answers(pairs: &[Two]) -> Vec<Answer> {
    let (known, all) = teach(pairs);
    let mut sides: Vec<(usize, Side)> = all.into_iter().map(|(n, words, laid)| (n, Side::new(words, laid.way(&known)))).filter(|s| !s.1.way.is_empty()).collect();
    join(&mut sides);
    lines(pairs, &sides)
}
/// What nearly always has the same letters beside it, before the vowel of a root or after it, is one with these: "ch" and "h" in "Schild" and "shield".
fn join(sides: &mut [(usize, Side)]) {
    type Turn = (bool, [Vec<u16>; 2]);
    let same = |two: &[&[u16]; 2]| two[0] == two[1];
    // Each part of a word with two consonants, and whether a vowel has come before.
    fn consonants<'a>(side: &'a Side) -> Vec<Option<(bool, [&'a [u16]; 2])>> {
        let mut behind = false;
        side.way.iter().map(|p| { behind |= side.vowel(p); side.consonants(p).map(|two| (behind, two)) }).collect()
    }
    let owned = |(behind, two): (bool, [&[u16]; 2])| (behind, two.map(<[u16]>::to_vec));
    let mut count: HashMap<Turn, f32> = HashMap::new();
    let mut beside: HashMap<(Turn, Vec<u16>, bool), f32> = HashMap::new();
    for (_, side) in sides.iter() {
        let all = consonants(side);
        for (i, part) in all.iter().enumerate() {
            let Some(part) = part.filter(|p| !same(&p.1)) else { continue };
            *count.entry(owned(part)).or_default() += 1.0;
            for (at, next) in [(i.wrapping_sub(1), false), (i + 1, true)] {
                if let Some((_, [a, _])) = all.get(at).copied().flatten().filter(|o| same(&o.1)) {
                    *beside.entry((owned(part), a.to_vec(), next)).or_default() += 1.0;
                }
            }
        }
    }
    // Before which, and behind which, something belongs to it.
    let joined: BTreeSet<(Turn, bool)> = beside.into_iter().filter(|((two, _, _), n)| count[two] >= ROOTS as f32 && *n >= JOINED * count[two]).map(|((two, _, next), _)| (two, next)).collect();
    for (_, side) in sides {
        let all = consonants(side);
        let one: Vec<bool> = (0..all.len()).map(|i| {
            let (Some(x), Some(y)) = (i.checked_sub(1).and_then(|b| all[b]), all[i]) else { return false };
            same(&x.1) && joined.contains(&(owned(y), false)) || same(&y.1) && joined.contains(&(owned(x), true))
        }).collect();
        let mut way: Vec<Piece> = Vec::new();
        for (p, one) in side.way.iter().zip(one) {
            match way.last_mut().filter(|_| one) {
                Some(last) => (last[0][1], last[1][1]) = (p[0][1], p[1][1]),
                None => way.push(*p),
            }
        }
        side.way = way;
    }
}
/// The lines of the table.
fn lines(pairs: &[Two], sides: &[(usize, Side)]) -> Vec<Answer> {
    let mut rows: BTreeMap<(Place, [String; 2]), Vec<usize>> = BTreeMap::new();
    // The pairs whose first word has something there.
    let mut with: HashMap<(Place, String), Vec<usize>> = HashMap::new();
    // How each pair's words go as far as the consonants after the vowel.
    let mut roots: HashMap<usize, [&[u16]; 2]> = HashMap::new();
    for (n, side) in sides {
        let Some(root) = side.root() else { continue };
        let ends = [0, 1].map(|s| root.iter().map(|r| r.1[s][1]).max().unwrap_or(0) as usize);
        let own = [0, 1].map(|s| &pairs[*n].plain[s][..ends[s]]);
        roots.insert(*n, own);
        // Nothing is there too if a word begins with its vowel, or ends with it.
        for place in [Place::Before, Place::After] {
            if root.iter().all(|r| r.0 != place || !side.has(&r.1, 0)) {
                with.entry((place, String::new())).or_default().push(*n);
            }
        }
        for (place, p) in &root {
            let two = [0, 1].map(|s| side.text(*place, p, s));
            with.entry((*place, two[0].clone())).or_default().push(*n);
            if single(&two[0]) != single(&two[1]) {
                rows.entry((*place, two)).or_default().push(*n);
            }
        }
    }
    let with: HashMap<(Place, String), usize> = with.into_iter().map(|(what, all)| (what, one_each(pairs, all, &roots).0.len())).collect();
    let mut out: Vec<Answer> = rows.into_iter().filter_map(|((place, two), all)| {
        let (found, sure) = one_each(pairs, all, &roots);
        let of = with[&(place, two[0].clone())];
        (found.len() >= ROOTS).then(|| Answer { place, two, usual: false, roots: found.len(), of, pairs: found.into_iter().take(SHOWN).collect(), sure: sure.min(SHOWN) })
    }).collect();
    out.sort_by_key(|a| (a.place, Reverse(a.roots)));
    // What one script has most often for a letter of another one is no change.
    let alike = sides.iter().filter(|(n, _)| { let [a, b] = &pairs[*n].plain; a.iter().any(|c| b.contains(c)) }).count();
    if (alike as f32) < SCRIPTS * sides.len() as f32 {
        let mut seen: HashSet<(Place, String)> = HashSet::new();
        out.iter_mut().for_each(|a| a.usual = seen.insert((a.place, a.two[0].clone())) && a.two.iter().all(|t| !t.is_empty()));
        out.sort_by_key(|a| (a.place, a.usual));
    }
    let mut left: HashMap<(Place, bool), usize> = HashMap::new();
    out.retain(|a| { let n = left.entry((a.place, a.usual)).or_insert(LINES); let some = *n > 0; *n = n.saturating_sub(1); some });
    out
}
/// One pair for each root, and how many are sure. Words that are akin have one root, and so have those that begin alike.
fn one_each(pairs: &[Two], mut all: Vec<usize>, roots: &HashMap<usize, [&[u16]; 2]>) -> (Vec<usize>, usize) {
    all.dedup();
    let mut of: Vec<usize> = (0..all.len()).collect();
    fn top(of: &mut [usize], mut i: usize) -> usize {
        while of[i] != i {
            of[i] = of[of[i]];
            i = of[i];
        }
        i
    }
    let mut first: HashMap<(usize, &[u16]), usize> = HashMap::new();
    for (i, n) in all.iter().enumerate() {
        let akin = pairs[*n].kin.iter().filter_map(|k| all.binary_search(k).ok());
        let alike = [0, 1].map(|s| *first.entry((s, roots[n][s])).or_insert(i));
        for other in akin.chain(alike) {
            let (x, y) = (top(&mut of, other), top(&mut of, i));
            of[x.max(y)] = x.min(y);
        }
    }
    let mut best: BTreeMap<usize, (bool, usize)> = BTreeMap::new();
    for (i, n) in all.iter().enumerate() {
        let new = (!pairs[*n].sure, *n);
        best.entry(top(&mut of, i)).and_modify(|b| *b = (*b).min(new)).or_insert(new);
    }
    let mut found: Vec<(bool, usize)> = best.into_values().collect();
    found.sort_unstable();
    let sure = found.partition_point(|b| !b.0);
    (found.into_iter().map(|b| b.1).collect(), sure)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two(pairs: &[(&str, &str)]) -> Vec<Two> {
        let plain = |w: &str| crate::fold(w).replace('ß', "ss").encode_utf16().collect::<Vec<u16>>();
        let marked = |w: &str| w.to_lowercase().replace('ß', "ss").encode_utf16().collect::<Vec<u16>>();
        pairs.iter().map(|(a, b)| Two { plain: [plain(a), plain(b)], letters: [marked(a), marked(b)], kin: vec![], sure: true }).collect()
    }
    fn shown(pairs: &[(&str, &str)], place: Place) -> Vec<String> {
        answers(&two(pairs)).iter().filter(|a| a.place == place).map(|a| format!("{}~{} {}/{}", a.two[0], a.two[1], a.roots, a.of)).collect()
    }
    /// Words that two languages have in common, and words that they have taken from a third one.
    const GERMAN: &[(&str, &str)] = &[
        ("zehn", "ten"), ("Zunge", "tongue"), ("zwei", "two"), ("Zinn", "tin"), ("zahm", "tame"), ("Zimmer", "timber"), ("Zoll", "toll"),
        ("Pfeffer", "pepper"), ("Pfad", "path"), ("Pflaume", "plum"), ("Pfeife", "pipe"), ("Pflug", "plough"),
        ("Schaf", "sheep"), ("Schiff", "ship"), ("Schild", "shield"), ("scharf", "sharp"), ("Schulter", "shoulder"), ("Schuh", "shoe"), ("schmal", "small"), ("Schwein", "swine"), ("Schnee", "snow"), ("Schlaf", "sleep"),
        ("Wasser", "water"), ("besser", "better"), ("essen", "eat"), ("hassen", "hate"), ("Nuss", "nut"), ("heiß", "hot"),
        ("machen", "make"), ("Buch", "book"), ("Milch", "milk"), ("Woche", "week"), ("brechen", "break"), ("Kirche", "kirk"),
        ("tief", "deep"), ("Tag", "day"), ("Tochter", "daughter"), ("Tür", "door"), ("trinken", "drink"), ("Teufel", "devil"),
        ("Hand", "hand"), ("Land", "land"), ("Finger", "finger"), ("Ring", "ring"), ("Gras", "grass"), ("singen", "sing"), ("lang", "long"), ("bringen", "bring"), ("Name", "name"), ("mein", "my"), ("rot", "red"), ("Feld", "field"), ("Haus", "house"), ("Maus", "mouse"), ("Laus", "louse"), ("Nacht", "night"), ("Licht", "light"), ("recht", "right"), ("Macht", "might"),
    ];

    #[test]
    fn letters_of_two_languages_answer_to_each_other() {
        let before = shown(GERMAN, Place::Before);
        for line in ["z~t 7/7", "pf~p 5/5", "sch~sh 6/10", "sch~s 4/10", "t~d 6/6"] {
            assert!(before.iter().any(|b| b == line), "{line} {before:?}");
        }
        let after = shown(GERMAN, Place::After);
        for line in ["ss~t 5/6", "ch~k 6/6", "cht~ght 5/5"] {
            assert!(after.iter().any(|b| b == line), "{line} {after:?}");
        }
        let vowels = shown(GERMAN, Place::Vowel);
        assert!(vowels.iter().any(|b| b == "au~ou 3/4"), "{vowels:?}");
    }
    /// Two words of one root say no more than one of them, and what is not sure comes last.
    #[test]
    fn roots_count_and_not_words() {
        let mut pairs = two(&[("zehn", "ten"), ("zehnte", "tenth"), ("Zunge", "tongue"), ("Zinn", "tin"), ("zahm", "tame"), ("Zähmung", "taming")]);
        (pairs[2].sure, pairs[0].kin) = (false, vec![1]);
        // "zahm" and "Zähmung" begin alike without their marks.
        let all = answers(&pairs);
        let z = all.iter().find(|a| a.two == ["z", "t"]).unwrap();
        assert_eq!((z.roots, &z.pairs[..], z.sure), (4, &[0, 3, 4, 2][..], 3));
    }
    /// What begins with more in one of the two languages tells nothing of its root.
    #[test]
    fn a_word_with_more_before_its_root_is_left_out() {
        let side = |a: &str, b: &str| {
            let pairs = two(&[(a, b)]);
            let (known, mut all) = teach(&pairs);
            let (_, words, laid) = all.pop().unwrap();
            Side::new(words, laid.way(&known)).root().map(|r| r.len())
        };
        assert_eq!((side("gewinnen", "win"), side("winnen", "win").is_some()), (None, true));
    }
    #[test]
    fn scripts_without_vowels_are_laid_too() {
        let all = answers(&two(&[("שלום", "سلام"), ("שמש", "شمس"), ("לשון", "لسان"), ("שם", "اسم"), ("ראש", "رأس"), ("שבע", "سبع"), ("שנה", "سنة")]));
        assert!(all.iter().any(|a| a.two == ["ש", "س"]), "{all:?}");
    }
    #[test]
    fn nothing_comes_of_nothing() {
        assert!(answers(&[]).is_empty());
        assert!(answers(&two(&[("a", "b"), ("ab", "ab"), ("x", "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx")])).is_empty());
    }
}
