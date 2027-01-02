//! How roots change in a language: "ie" in a verb and "u" in the noun beside it, "h" and "g" after them.
//!
//! [`Turns`](super::shared::Turns) know what comes instead of what as whole ends of words, "ießen" and "uss". So "ziehen" and
//! "Zug" are a rule for themselves. Here each word is taken apart: a beginning, the consonants before the vowel of the root, this
//! vowel, the consonants after it, an ending. What changes between two words with the same consonants before the vowel is
//! counted by roots: of so many roots that have both forms the first look believes in so many. A pair is judged by the other roots alone.
//! A root may also begin with its vowel, "amicus" and "inimicus"; then the consonants after it have to be the same.
//! Which beginnings and endings there are is learned from the list of words. Nothing here belongs to a certain language, but for
//! the letters that are vowels in the Latin, Greek and Cyrillic alphabets and in the scripts of India and Southeast Asia, where an "a"
//! that nobody writes is one too.

use super::{
    family::{mix, sum, Quick, Texts},
    pieces::{Cut, Morph, Pieces},
    shared::{share, Rows, Tongue},
};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    hash::BuildHasherDefault,
    fmt::Write,
};

const VOWELS: &str = "aeiouyæøœıаеёиоуыэюяіїєαεηιουω";
/// The words that beginnings and endings are learned from, and those whose relatives show what changes: the best known ones.
const LIST: usize = 150_000;
const SHOWN: usize = 4000;
/// How likely a relative is that shows a change.
const SURE: f32 = 0.5;
/// Up to so many roots that show a change it is kept which ones, for a pair is no witness for itself.
const FEW: usize = 8;
const NAMED: usize = 24;

/// How likely a relative is that is shown as an example, how many roots are, and out of how many of the best they are chosen. A sound
/// that changes beside another one changes so in so many roots.
const LIKE: f32 = 0.9;
const EXAMPLES: usize = 5;
const OUT_OF: usize = 20;
const ALSO: u32 = 3;

/// So many endings are kept, if so many words have them, and how long they are at most. The same for beginnings.
const ENDS: (usize, usize, usize) = (60, 20, 4);
const STARTS: (usize, usize, usize) = (120, 15, 6);

/// A beginning of so many letters may be the word that two others are made of.
const STEM: usize = 3;
/// An ending that one word of so many has.
const OFTEN: usize = 33;

/// Between the laws and the pieces in the file.
const APART: &str = "\x0c\n";

pub type Letters<'a> = &'a [u16];

#[derive(Default, Debug, PartialEq, Clone)]
struct Law {
    /// How many roots have relatives that differ like this, and how many have words that do.
    yes: u32,
    seen: u32,
    /// These roots, and whether they are among the former.
    roots: Vec<(u16, bool)>,
    /// Some of the best known ones with two words each, the one whose sound comes first in the alphabet before the other.
    like: Vec<(u16, [String; 2])>,
}
/// Two words that show a change: how plainly they do, the plainest first, how badly known they are, their root, whatever else changes.
type Example = ((u8, u8), u16, [String; 2], Option<String>);
/// What is known of a change while it is learned: the roots that have it, and examples, the best ones first.
#[derive(Default)]
struct Shown {
    roots: BTreeMap<u16, bool>,
    like: Vec<Example>,
}
impl Shown {
    fn example(&mut self, new: Example) {
        // One for each root.
        match self.like.iter_mut().find(|l| l.1 == new.1) {
            Some(l) => *l = std::mem::take(l).min(new),
            None => self.like.push(new),
        }
        self.like.sort_unstable();
        self.like.truncate(OUT_OF);
    }
}
type Changes = HashMap<String, Shown>;
/// A change between two words, and pairs of other words that show it too.
#[derive(Debug, PartialEq)]
pub struct Like {
    pub turn: [String; 2],
    pub pairs: Vec<[String; 2]>,
    /// So many roots have it.
    pub many: u32,
}
/// A root that two words share, see [`Laws::grade`].
pub struct Grade {
    /// Where its vowel begins in either word, where the consonants after that do, and where these end.
    pub at: [[usize; 3]; 2],
    /// The consonants that it begins with.
    pub begin: Vec<u16>,
    /// Whether the letters are the same in both, so that only marks can tell them apart: "Haus" and "häuslich".
    pub same: bool,
    /// Whether both only go on with usual endings where they part, so that nothing of a root is seen to change.
    pub only: bool,
    /// If both have the same first vowel: the root up to where they part, and with which letter either goes on, 0 at its end, and whether that is a usual ending.
    pub parted: Option<(Vec<u16>, [(u16, bool); 2])>,
    /// Whether the consonants after the vowel are of the root in both words, and none of them begins an ending: "ть" in "мыть".
    pub after: bool,
    /// How much stands around the root in both.
    pub around: usize,
}
pub type Set = HashSet<Vec<u16>, BuildHasherDefault<Quick>>;
#[derive(Default, Debug, PartialEq)]
pub struct Laws {
    starts: Set,
    ends: Set,
    all: Texts<String, Law>,
    pieces: Pieces,
}

pub fn vowel(c: u16) -> bool {
    match c {
        // The scripts of India from Devanagari to Malayalam are laid out alike: vowels by themselves, and their signs behind a consonant.
        0x900..=0xd7f => matches!(c & 0x7f, 0x05..=0x14 | 0x3e..=0x4c | 0x55..=0x57 | 0x60..=0x63),
        // Sinhala, Thai, Lao, Tibetan, Burmese, Khmer.
        0xd80..=0xdff => matches!(c, 0xd85..=0xd96 | 0xdcf..=0xddf | 0xdf2..=0xdf3),
        0xe00..=0xe7f => matches!(c, 0xe30..=0xe3a | 0xe40..=0xe45 | 0xe47),
        0xe80..=0xeff => matches!(c, 0xeb0..=0xebb | 0xec0..=0xec4),
        0xf00..=0xfff => matches!(c, 0xf71..=0xf7d | 0xf80..=0xf81),
        0x1000..=0x109f => matches!(c, 0x1023..=0x1032 | 0x1056..=0x1059),
        0x1780..=0x17ff => matches!(c, 0x17a3..=0x17b3 | 0x17b6..=0x17c5),
        _ => char::from_u32(c as u32).is_some_and(|c| VOWELS.contains(c)),
    }
}
/// Whether a vowel stands between two letters that nobody writes: in the scripts of India, of Burma and Cambodia "a" behind each consonant
/// that has no other sign.
fn unwritten(a: u16, b: u16) -> bool {
    let consonant = |c: u16| match c {
        0x900..=0xd7f => matches!(c & 0x7f, 0x15..=0x39),
        0xd80..=0xdff => matches!(c, 0xd9a..=0xdc6),
        0x1000..=0x109f => matches!(c, 0x1000..=0x1021),
        0x1780..=0x17ff => matches!(c, 0x1780..=0x17a2),
        _ => false,
    };
    let after = |c: u16| consonant(c) || (0x900..=0xdff).contains(&c) && matches!(c & 0x7f, 0x01..=0x03);
    consonant(a) && after(b)
}
/// A vowel by itself: the letter for a sign of the scripts of India, and "a" for what is not written. `after`: the letter before it.
pub fn letter(vowel: Letters, after: u16) -> String {
    let a = match after {
        0x900..=0xd7f => after & 0xff80 | 5,
        0xd80..=0xdff => 0xd85,
        0x1000..=0x109f => 0x1021,
        _ => 0x17a2,
    };
    let of = |c: u16| if (0x900..=0xd7f).contains(&c) && matches!(c & 0x7f, 0x3e..=0x43 | 0x46..=0x48 | 0x4a..=0x4c) { c - 0x38 } else { c };
    String::from_utf16_lossy(&if vowel.is_empty() { vec![a] } else { vowel.iter().map(|c| of(*c)).collect() })
}
/// A place where the root of a word may stand: from where on its consonants are, the vowel, the consonants after it, and the ending.
#[derive(Clone, Copy)]
struct Part<'a> {
    from: usize,
    at: usize,
    vowel: Letters<'a>,
    after: Letters<'a>,
    end: Letters<'a>,
}
/// A word that is laid beside others: where its root may stand, and what its pieces cost.
pub struct Taken<'a> {
    pub word: Letters<'a>,
    parts: Vec<Part<'a>>,
    cut: Cut<'a>,
}
/// Two words as one root.
struct Turn<'a> {
    /// What stands before the root in each of them, and the consonants that both begin the root with.
    fronts: [Letters<'a>; 2],
    before: Letters<'a>,
    one: [Letters<'a>; 3],
    two: [Letters<'a>; 3],
}
/// What changes in it, as [`Laws::all`] has it, and the root.
struct Keys {
    /// The vowels with the endings, and without them.
    vowels: Option<[String; 2]>,
    after: Option<String>,
    root: u16,
}
fn text(parts: &[Letters]) -> String {
    parts.iter().map(|p| String::from_utf16_lossy(p)).collect::<Vec<_>>().join("~")
}
fn hash(parts: &[Letters]) -> u16 {
    let h = parts.iter().flat_map(|p| p.iter().copied().chain([0])).fold(0x811c_9dc5u32, |h, c| (h ^ c as u32).wrapping_mul(0x0100_0193));
    (h ^ h >> 16) as u16
}
impl Turn<'_> {
    fn same(&self) -> bool {
        self.one[..2] == self.two[..2]
    }
    fn keys(&self) -> Keys {
        let (a, b) = if self.one <= self.two { (self.one, self.two) } else { (self.two, self.one) };
        let sorted = |i: usize| [a[i].min(b[i]), a[i].max(b[i])];
        Keys {
            // See [`Turn::turned`].
            vowels: (a[0] != b[0]).then(|| [text(&[a[0], b[0], a[2], b[2]]), text(&sorted(0))]),
            after: (a[1] != b[1]).then(|| format!("={}", text(&sorted(1)))),
            root: hash(&[self.before, sorted(1)[0]]),
        }
    }
    /// How plainly the two words show what changes: bare roots before those with a beginning, and with the same consonants before those
    /// that change more. None if this may be no root: "e" and "u" in "Zeiten" and "Zeitung", or "Bier" and "Bierbude".
    fn plain(&self, starts: &Set, x: Letters, y: Letters) -> Option<u8> {
        let [a, b] = self.fronts;
        let (even, bare) = (self.one[1] == self.two[1], a.is_empty() as u8 + b.is_empty() as u8);
        let root = [a, b].iter().all(|f| f.is_empty() || starts.contains(*f));
        // The one word whole at the beginning of the other one.
        let built = a.len() != b.len() && (x.starts_with(y) || y.starts_with(x) || !b.is_empty() && x.starts_with(b) || !a.is_empty() && y.starts_with(a));
        (root && !built && (a == b || even)).then_some(4 * (a != b) as u8 + 2 * (!even) as u8 + (bare == 0) as u8)
    }
    /// Whether the second word comes first in each of these: the vowels with the endings, without them, and the consonants.
    fn turned(&self) -> [bool; 3] {
        [self.one > self.two, self.one[0] > self.two[0], self.one[1] > self.two[1]]
    }
}

impl Laws {
    #[cfg(test)]
    pub fn with_ends(ends: Set) -> Laws {
        Laws { ends, ..Laws::default() }
    }
    /// `rows`: what the first look has found.
    pub fn learn(t: &Tongue, rows: &Rows, threads: usize) -> Laws {
        let mut best: Vec<u32> = (0..t.words.len() as u32).collect();
        // Those that are known equally well in no order: they are not all to begin with "a".
        best.sort_by_cached_key(|w| (Reverse(t.known[*w as usize]), mix(sum(t.words.get(*w as usize)))));
        best.truncate(LIST);
        let list: Vec<&[u16]> = best.iter().map(|w| t.words.get(*w as usize)).collect();
        let mut laws = Laws { pieces: Pieces::learn(&list), ..Laws::parts_of(list.into_iter()) };
        let some: Vec<u32> = best.into_iter().filter(|w| t.words.get(*w as usize).len() > 2).take(SHOWN).collect();
        let found = share(threads, some.len(), 32, Changes::new, |all, i| {
            let x = t.words.get(some[i] as usize);
            let own = laws.parts(x);
            for ((c, p), hints) in rows.of(some[i]).zip(rows.hints(some[i])) {
                // Something else than letters has to speak for an example.
                let known = (p >= LIKE && hints.numbers()[0] > 0.0).then(|| t.known[some[i] as usize].min(t.known[c as usize]));
                laws.see((x, &own), t.words.get(c as usize), p >= SURE, known, all);
            }
        });
        let mut all = Changes::new();
        for (k, r) in found.into_iter().flatten() {
            let own = all.entry(k).or_default();
            r.roots.into_iter().for_each(|(root, yes)| *own.roots.entry(root).or_default() |= yes);
            r.like.into_iter().for_each(|l| own.example(l));
        }
        laws.all = laws_of(all);
        laws
    }
    /// `yes`: they are relatives, `known`: how well the less known one is known, if they may be an example.
    fn see(&self, x: (Letters, &[Part]), y: Letters, yes: bool, known: Option<u8>, all: &mut Changes) {
        if let Some(t) = turn(&self.starts, x, (y, &self.parts(y))).filter(|t| !t.same()) {
            let k = t.keys();
            let plain = known.and_then(|n| Some((t.plain(&self.starts, x.0, y)?, u8::MAX - n)));
            for (key, turned) in k.vowels.iter().flatten().zip(t.turned()).chain(k.after.iter().zip(t.turned().into_iter().nth(2))) {
                let shown = all.entry(key.clone()).or_default();
                *shown.roots.entry(k.root).or_default() |= yes;
                if let Some(plain) = plain {
                    let two = [x.0, y].map(String::from_utf16_lossy);
                    // What the consonants do beside the vowels, or the vowels beside them.
                    let other = if key.starts_with('=') { k.vowels.as_ref().map(|v| v[1].clone()) } else { k.after.clone() };
                    shown.example((plain, k.root, if turned { let [a, b] = two; [b, a] } else { two }, other));
                }
            }
        }
    }
    /// The beginnings and endings that many of these words have.
    fn parts_of<'a>(words: impl Iterator<Item = Letters<'a>>) -> Laws {
        let words: HashSet<Letters> = words.collect();
        let mut stems: HashMap<Letters, Vec<Letters>> = HashMap::new();
        let mut starts: HashMap<Letters, usize> = HashMap::new();
        for w in &words {
            for at in (w.len().saturating_sub(ENDS.2).max(3)..=w.len()).filter(|at| w[..*at].iter().any(|c| vowel(*c)) || w[..*at].windows(2).any(|c| unwritten(c[0], c[1]))) {
                stems.entry(&w[..at]).or_default().push(&w[at..]);
            }
            for at in (1..=STARTS.2).take_while(|at| at + 4 <= w.len()).filter(|at| words.contains(&w[*at..])) {
                *starts.entry(&w[..at]).or_default() += 1;
            }
        }
        let mut ends: HashMap<Letters, usize> = HashMap::new();
        stems.into_values().filter(|e| e.len() > 1).flatten().for_each(|e| *ends.entry(e).or_default() += 1);
        let most = |of: HashMap<Letters, usize>, (most, least, _): (usize, usize, usize)| -> Set {
            let mut all: Vec<_> = of.into_iter().filter(|x| x.1 >= least).collect();
            all.sort_unstable_by_key(|x| (Reverse(x.1), x.0));
            all.into_iter().take(most).map(|x| x.0.to_vec()).collect()
        };
        let mut ends = most(ends, ENDS);
        ends.insert(vec![]);
        Laws { starts: most(starts, STARTS), ends, ..Laws::default() }
    }
    fn parts<'a>(&self, w: Letters<'a>) -> Vec<Part<'a>> {
        let mut out = Vec::new();
        let run = |from: usize, of: bool| from + (from..w.len()).take_while(|i| vowel(w[*i]) == of && (of || *i == from || !unwritten(w[*i - 1], w[*i]))).count();
        let mut from = 0;
        while from < w.len() {
            let at = run(from, false);
            let vowels = run(at, true);
            let to = run(vowels, false);
            if from < at {
                // An ending may begin among the consonants.
                for end in (vowels + 1..=to).rev().filter(|e| self.ends.contains(&w[*e..])) {
                    out.push(Part { from, at, vowel: &w[at..vowels], after: &w[vowels..end], end: &w[end..] });
                }
            }
            from = vowels;
        }
        // Those that begin with their vowel. A beginning that is no syllable does not count there, for "gold" is not made of "old".
        let behind = (1..w.len().min(STARTS.2 + 1)).filter(|n| self.starts.contains(&w[..*n]) && w[..*n].iter().any(|c| vowel(*c)));
        for at in std::iter::once(0).chain(behind).filter(|at| w.get(*at).is_some_and(|c| vowel(*c))) {
            let vowels = run(at, true);
            for end in (vowels + 1..=run(vowels, false)).rev().filter(|e| self.ends.contains(&w[*e..])) {
                out.push(Part { from: at, at, vowel: &w[at..vowels], after: &w[vowels..end], end: &w[end..] });
            }
        }
        out
    }
    pub fn take<'a>(&self, word: Letters<'a>) -> Taken<'a> {
        Taken { word, parts: self.parts(word), cut: self.pieces.word(word) }
    }
    /// See [`Pieces::morphs`].
    pub fn morphs(&self, word: Letters) -> Vec<Morph> {
        self.pieces.morphs(word)
    }
    /// How roots change, see [`Laws::changes`], and what the pieces of the words say, see [`Pieces::numbers`].
    pub fn numbers(&self, x: &Taken, y: &Taken) -> [f32; 8] {
        let ([v, a], p) = (self.changes((x.word, &x.parts), (y.word, &y.parts)), self.pieces.numbers(&x.cut, &y.cut));
        [v, a, p[0], p[1], p[2], p[3], p[4], p[5]]
    }
    /// How often other roots change like these two words do, see [`Laws::changes`].
    pub fn turned(&self, x: &Taken, y: &Taken) -> [f32; 2] {
        self.changes((x.word, &x.parts), (y.word, &y.parts))
    }
    /// The root of a form if that is another one than in its word: the vowel and the consonants after it, or all of it if the two have none in common.
    pub fn root(&self, form: &Taken, word: &Taken) -> Option<Vec<u16>> {
        match turn(&self.starts, (form.word, &form.parts), (word.word, &word.parts)) {
            Some(t) => (!t.same()).then(|| [t.one[0], &[0], t.one[1]].concat()),
            None => Some(form.word.to_vec()),
        }
    }
    /// How often the vowels of other roots change like that among relatives, and how often the consonants after them do. 1: they are the
    /// same, 2: both are, less than 0: these two are not one root in any way.
    fn changes(&self, x: (Letters, &[Part]), y: (Letters, &[Part])) -> [f32; 2] {
        let Some(t) = turn(&self.starts, x, y) else { return [-1.0; 2] };
        if t.same() {
            return [2.0; 2];
        }
        let k = t.keys();
        let rate = |key: &str, before: f32, weight: f32| {
            let (yes, seen) = self.all.get(key).map_or((0, 0), |l| {
                let own = l.roots.iter().find(|r| r.0 == k.root);
                (l.yes - own.is_some_and(|r| r.1) as u32, l.seen - own.is_some() as u32)
            });
            (yes as f32 + before * weight) / (seen as f32 + weight)
        };
        [k.vowels.as_ref().map_or(1.0, |[ends, alone]| rate(ends, rate(alone, 0.05, 4.0), 3.0)), k.after.as_ref().map_or(1.0, |c| rate(c, 0.05, 3.0))]
    }
    /// What changes between two words, if other roots show it too: the vowels, then the consonants after them. `known`: whether
    /// something is a word.
    pub fn like(&self, x: &Taken, y: &Taken, known: impl Fn(Letters) -> bool) -> Vec<Like> {
        let Some(t) = turn(&self.starts, (x.word, &x.parts), (y.word, &y.parts)).filter(|t| !t.same()) else { return vec![] };
        // With a whole syllable before it no root changes, but an ending does: "écrivain" and "écrivailleur". Unless that is a usual
        // beginning before a word: "beschreiben" and "beschrieben".
        let before = [t.fronts[0], t.before].concat();
        let whole = |k: &usize| self.starts.contains(&before[..*k]) && (known(&x.word[*k..]) || known(&y.word[*k..]));
        if t.fronts[0] == t.fronts[1] && before[(1..=before.len()).rev().find(whole).unwrap_or(0)..].iter().any(|c| vowel(*c)) {
            return vec![];
        }
        let (k, [ends, alone, after]) = (t.keys(), t.turned());
        let of = |key: &str, turned: bool, at: usize| {
            let l = self.all.get(key)?;
            let own = l.roots.iter().any(|r| r.0 == k.root && r.1) || l.like.iter().any(|e| e.0 == k.root);
            let pairs: Vec<[String; 2]> = l.like.iter().filter(|e| e.0 != k.root).map(|e| { let [a, b] = e.1.clone(); if turned { [b, a] } else { [a, b] } }).collect();
            let turn = [t.one[at], t.two[at]].map(|v| if at == 0 { letter(v, t.before.last().copied().unwrap_or(0)) } else { String::from_utf16_lossy(v) });
            (pairs.len() > 1).then(|| Like { turn, pairs, many: l.yes - own as u32 })
        };
        let vowels = k.vowels.as_ref().and_then(|v| of(&v[0], ends, 0).or_else(|| of(&v[1], alone, 0)));
        vowels.into_iter().chain(k.after.as_ref().and_then(|a| of(a, after, 1))).collect()
    }
    /// The root of two relatives, for a list of all changes that a language has. That is stricter than [`Laws::like`], for the list is to have nothing that
    /// is no root: a syllable may only stand before it if a relative is left without that, and words that have more in common elsewhere, as "Wortwitz" and
    /// "Vorwort", show nothing. Nor do those that are the same but for their endings. `akin`: whether a part of the two words is akin to them, if it is a word.
    /// `often`: the endings that the most words have, see [`Laws::often`].
    pub fn grade(&self, x: &Taken, y: &Taken, often: &Set, akin: impl Fn(Letters) -> Option<bool>) -> Option<Grade> {
        let t = turn(&self.starts, (x.word, &x.parts), (y.word, &y.parts))?;
        let (same, [one, two]) = (t.same(), t.fronts);
        // What is left of both without so many letters at their beginnings: a relative of them, and no other word, or "arbetsmarknad" and "arbetsminne" were one root.
        let left = |fronts: [usize; 2]| {
            let rests = [(x.word, fronts[0]), (y.word, fronts[1])].map(|(w, n)| if n == 0 { Some(true) } else { w.get(n..).and_then(&akin) });
            rests.contains(&Some(true)) && !rests.contains(&Some(false))
        };
        let front = if one == two {
            let before = [one, t.before].concat();
            let front = (1..=before.len()).rev().find(|n| self.starts.contains(&before[..*n]) && left([*n; 2])).unwrap_or(0);
            if before[front..].iter().any(|c| vowel(*c)) || (STEM..=before.len()).any(|n| akin(&before[..n]) == Some(true)) {
                return None;
            }
            [front; 2]
        } else if left([one.len(), two.len()]) {
            [one.len(), two.len()]
        } else {
            return None;
        };
        let begin = &x.word[front[0]..one.len() + t.before.len()];
        // Nothing of their roots is the same: "szak-ember" and "szak-ács".
        if begin.is_empty() && t.one[0] != t.two[0] && t.one[1] != t.two[1] {
            return None;
        }
        let at = [(one, t.one), (two, t.two)].map(|(front, [vowel, after, end])| {
            let v = front.len() + t.before.len();
            // The second "t" of "Ritt" beside "reiten" is none of an ending.
            let twice = t.one[0] != t.two[0] && end.first().is_some_and(|c| Some(c) == after.last());
            [v, v + vowel.len(), v + vowel.len() + after.len() + twice as usize]
        });
        // The vowel is one of a beginning: "пре-дать" and "про-дать", or "пре-дание" and "при-дание", where the rest is no word by itself.
        let [a, b] = [(x.word, at[0]), (y.word, at[1])].map(|(w, at)| (at[0] + 1..w.len().min(STARTS.2 + 1)).filter(|n| self.starts.contains(&w[..*n])).map(|n| &w[n..]).collect::<Vec<_>>());
        if !same && (a.iter().chain(&b).any(|w| akin(w) == Some(true)) || a.iter().any(|w| w.len() >= STEM && w.iter().any(|c| vowel(*c)) && b.contains(w))) {
            return None;
        }
        let (ours, theirs) = (&x.word[front[0]..], &y.word[front[1]..]);
        let common = ours.iter().zip(theirs).take_while(|(a, b)| a == b).count();
        let ends = [ours, theirs].map(|w| self.ends_with(&w[common..]));
        let only = !same && common > begin.len() && ends == [true; 2];
        if !same && !only && (self.ends_with(&x.word[at[0][0]..]) && self.ends_with(&y.word[at[1][0]..])
            // The vowel is one of an ending in "лгать" and "лгун", but not in "sing" and "song".
            || t.one[1] != t.two[1] && [(x.word, at[0]), (y.word, at[1])].iter().any(|(w, at)| often.contains(&w[at[0]..]))
            || ours.len() == common || theirs.len() == common
            // "Kern" and "Kirschkern": the root of the one stands in the other as it is.
            || [(ours, y.word), (theirs, x.word)].iter().any(|(root, word)| root.len() >= STEM && word.ends_with(root))
            // "gaan" is what "ondergaan" and "doorgaan" have in common.
            || (at[0][1]..x.word.len()).map(|n| &x.word[n..]).any(|w| w.len() >= STEM && y.word[at[1][1]..].ends_with(w) && akin(w) == Some(true))
            || shared_elsewhere([x.word, y.word], [[front[0], at[0][1]], [front[1], at[1][1]]]))
        {
            return None;
        }
        let next = |w: Letters| w.get(common).copied().unwrap_or(0);
        Some(Grade {
            at,
            begin: begin.to_vec(),
            same,
            only,
            parted: (common > begin.len()).then(|| (ours[..common].to_vec(), [(next(ours), ends[0]), (next(theirs), ends[1])])),
            after: ![(x.word, at[0]), (y.word, at[1])].iter().any(|(w, at)| often.contains(&w[at[1]..])),
            around: [one, two, t.one[2], t.two[2]].iter().map(|p| p.len()).sum(),
        })
    }
    /// The endings that one of [`OFTEN`] of these words have or more. One that begins with a consonant has to be what most words have that go on so after a
    /// vowel: "ть" is one, but "ка" is not, for it has as many roots before the "а" as it has endings.
    pub fn often<'a>(&self, words: impl Iterator<Item = Letters<'a>>) -> Set {
        let (mut count, mut all): (HashMap<&[u16], usize>, usize) = Default::default();
        // Words by what stands behind the last consonant but one of them, if a vowel is before that.
        let mut after: HashMap<&[u16], usize> = HashMap::new();
        for w in words {
            all += 1;
            (1..=ENDS.2.min(w.len())).for_each(|n| if let Some(e) = self.ends.get(&w[w.len() - n..]) { *count.entry(e).or_default() += 1 });
            (2..=w.len().min(ENDS.2 + 1)).map(|n| &w[w.len() - n..]).filter(|e| vowel(e[0]) && !vowel(e[1])).for_each(|e| *after.entry(&e[2..]).or_default() += 1);
        }
        count.into_iter().filter(|(e, n)| n * OFTEN >= all && (vowel(e[0]) || after.get(&e[1..]).is_none_or(|all| n * 2 > *all))).map(|c| c.0.to_vec()).collect()
    }
    /// Whether that is a usual ending, or two of them, and nothing of a root: "igkeit", but not "chst". Nothing is one too.
    pub fn ends_with(&self, rest: Letters) -> bool {
        self.ends.contains(rest) || (1..rest.len()).any(|n| (n > 1 || vowel(rest[0])) && self.ends.contains(&rest[..n]) && self.ends.contains(&rest[n..]))
    }
    /// Lines: the beginnings, the endings, and each change with its numbers, its roots and examples; and then the pieces.
    pub fn write(&self) -> String {
        let list = |of: &Set| of.iter().map(|w| String::from_utf16_lossy(w)).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(" ");
        let mut out = format!("{}\n{}\n", list(&self.starts), list(&self.ends));
        for (k, l) in self.all.iter().collect::<BTreeMap<_, _>>() {
            let _ = write!(out, "{k}\t{}\t{}", l.yes, l.seen);
            l.roots.iter().for_each(|(r, yes)| _ = write!(out, "\t{r:x}{}", if *yes { "+" } else { "" }));
            l.like.iter().for_each(|(r, [a, b])| _ = write!(out, "\t{r:x}~{a}~{b}"));
            out.push('\n');
        }
        out + APART + &self.pieces.write()
    }
    pub fn read(text: &str) -> Option<Laws> {
        let (text, pieces) = text.split_once(APART)?;
        let mut lines = text.lines();
        let mut list = || -> Option<Set> { Some(lines.next()?.split(' ').map(|w| w.encode_utf16().collect()).collect()) };
        let (starts, ends) = (list()?, list()?);
        let all = lines.map(|l| {
            let mut f = l.split('\t');
            let (key, yes, seen) = (f.next()?, f.next()?.parse().ok()?, f.next()?.parse().ok()?);
            let (mut roots, mut like) = (Vec::new(), Vec::new());
            let root = |r: &str| u16::from_str_radix(r, 16).ok();
            for r in f {
                match r.split_once('~') {
                    Some((r, words)) => like.push((root(r)?, words.split_once('~').map(|(a, b)| [a.to_string(), b.to_string()])?)),
                    None => roots.push((root(r.trim_end_matches('+'))?, r.ends_with('+'))),
                }
            }
            Some((key.to_string(), Law { yes, seen, roots, like }))
        });
        Some(Laws { starts, ends, all: all.collect::<Option<_>>()?, pieces: Pieces::read(pieces)? })
    }
}
/// Whether two words have a syllable in common that is not at their roots: "wort" in "Wortwitz" and "Vorwort", if these are laid beside each other by "witz" and
/// "wort". `at`: where the root of each begins and its vowel ends. What both have behind that is an ending.
fn shared_elsewhere(words: [Letters; 2], at: [[usize; 2]; 2]) -> bool {
    let [x, y] = words;
    // If the roots stand beside each other, so does what is before them.
    let beside = |i: usize, j: usize| i + at[1][0] == j + at[0][0];
    (0..at[0][1]).any(|i| {
        (0..at[1][1]).filter(|j| !beside(i, *j)).any(|j| {
            let run = x[i..].iter().zip(&y[j..]).take_while(|(a, b)| a == b).count();
            let run = &x[i..i + run];
            run.len() >= STEM && run.iter().position(|c| vowel(*c)).is_some_and(|v| run[v..].iter().any(|c| !vowel(*c)))
        })
    })
}
/// The best way to see both as one root: with the same consonants after the vowel, as many of them as there can be, and as little around
/// it as there can be. What stands before the root is the same in both or usual (`starts`). If it begins with its vowel, that has to change and
/// nothing else: with other consonants after it nothing would be left in common, and the same root without any change the letters tell already.
fn turn<'a>(starts: &Set, (x, ours): (Letters<'a>, &[Part<'a>]), (y, theirs): (Letters<'a>, &[Part<'a>])) -> Option<Turn<'a>> {
    let mut best: Option<((bool, bool, usize, Reverse<usize>, Reverse<usize>), Turn)> = None;
    for a in ours {
        for b in theirs {
            let same = x[a.from..a.at].iter().rev().zip(y[b.from..b.at].iter().rev()).take_while(|(a, b)| a == b).count();
            let (pa, pb) = (&x[..a.at - same], &y[..b.at - same]);
            let (alike, bare) = (a.after == b.after, a.from == a.at && b.from == b.at);
            if (if bare { !alike || a.vowel == b.vowel } else { same == 0 }) || pa != pb && [pa, pb].iter().any(|p| !p.is_empty() && !starts.contains(*p)) || !alike && a.after[0] != b.after[0] && a.after.len() + b.after.len() > 5 {
                continue;
            }
            let how = (!bare, alike, same + if alike { a.after.len() } else { 0 }, Reverse(a.end.len() + b.end.len()), Reverse(pa.len() + pb.len()));
            if best.as_ref().is_none_or(|x| how > x.0) {
                best = Some((how, Turn { fronts: [pa, pb], before: &x[a.at - same..a.at], one: [a.vowel, a.after, a.end], two: [b.vowel, b.after, b.end] }));
            }
        }
    }
    best.map(|b| b.1)
}
/// The changes that any relatives show.
fn laws_of(all: Changes) -> Texts<String, Law> {
    let yes: HashMap<String, u32> = all.iter().map(|(k, r)| (k.clone(), r.roots.values().filter(|y| **y).count() as u32)).collect();
    let of = |k: &str| yes.get(k).copied().unwrap_or(0);
    let law = |k: &str, Shown { roots, like }: Shown| {
        let few = of(k) as usize <= FEW;
        let like = like.into_iter().filter(|e| e.3.as_ref().is_none_or(|k| of(k) >= ALSO)).take(EXAMPLES).map(|e| (e.1, e.2)).collect();
        Law { yes: of(k), seen: roots.len() as u32, like, roots: roots.iter().filter(|r| few && (*r.1 || roots.len() <= NAMED)).map(|(r, y)| (*r, *y)).collect() }
    };
    all.into_iter().filter(|x| of(&x.0) > 0).map(|(k, r)| { let l = law(&k, r); (k, l) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_is_learned_from_other_roots() {
        let of = |w: &str| w.encode_utf16().collect::<Vec<u16>>();
        let set = |w: &[&str]| w.iter().map(|w| of(w)).collect::<Set>();
        let mut laws = Laws { starts: set(&["ab", "ge"]), ends: set(&["", "en"]), ..Laws::default() };
        let mut all = Changes::new();
        for (i, (x, y, yes)) in [("fliegen", "flug", true), ("abfliegen", "flug", true), ("schliessen", "schluss", true), ("ziehen", "zug", true), ("biegen", "bug", false), ("singen", "sang", true)].into_iter().enumerate() {
            laws.see((&of(x), &laws.parts(&of(x))), &of(y), yes, yes.then_some(9 - i as u8), &mut all);
        }
        laws.all = laws_of(all);
        let l = &laws.all["ie~u~en~"];
        assert_eq!((l.yes, l.seen, l.roots.len()), (3, 4, 4));
        let changes = |x: &str, y: &str| laws.changes((&of(x), &laws.parts(&of(x))), (&of(y), &laws.parts(&of(y))));
        // Three other roots do it out of four, and all the same with less weight without the endings.
        let [vowels, after] = changes("giessen", "guss");
        assert!((vowels - (3.0 + 3.0 * 3.2 / 8.0) / 7.0).abs() < 1e-6 && after == 1.0, "{vowels} {after}");
        // It is no witness for itself.
        assert!(changes("fliegen", "abflug")[0] < vowels);
        assert!(changes("singen", "gesang")[0] < 0.1);
        assert_eq!(changes("flug", "abflug"), [2.0; 2]);
        assert_eq!(changes("flug", "tor"), [-1.0; 2]);
        assert_eq!(changes("guss", "giessen"), [vowels, after]);
        let like = |x: &str, y: &str| laws.like(&laws.take(&of(x)), &laws.take(&of(y)), |_| true).into_iter().map(|l| (l.turn.join(">"), l.pairs.iter().map(|p| p.join(" ")).collect::<Vec<_>>().join(", "), l.many)).collect::<Vec<_>>();
        // No other root changes "h" into "g", so "ziehen" and "Zug" are no example here.
        assert_eq!(like("giessen", "guss"), [("ie>u".into(), "fliegen flug, schliessen schluss".into(), 3)]);
        assert_eq!(like("guss", "abgiessen"), [("u>ie".into(), "flug fliegen, schluss schliessen".into(), 3)]);
        assert!(like("singen", "sang").is_empty() && like("flug", "abflug").is_empty() && like("flug", "abfliegen").is_empty());
        let plain = |x: &str, y: &str| turn(&laws.starts, (&of(x), &laws.parts(&of(x))), (&of(y), &laws.parts(&of(y)))).and_then(|t| t.plain(&laws.starts, &of(x), &of(y)));
        assert_eq!([("fliegen", "flug"), ("ziehen", "zug"), ("fliegen", "abflug"), ("gebiert", "geburt"), ("ab", "abfliegen"), ("datieren", "datum")].map(|(x, y)| plain(x, y)), [Some(0), Some(2), Some(4), Some(1), None, None]);
        assert_eq!(Laws::read(&laws.write()).unwrap(), laws);
    }

    #[test]
    fn a_root_may_begin_with_its_vowel() {
        let of = |w: &str| w.encode_utf16().collect::<Vec<u16>>();
        let set = |w: &[&str]| w.iter().map(|w| of(w)).collect::<Set>();
        let mut laws = Laws { starts: set(&["in", "g", "per"]), ends: set(&["", "us", "io"]), ..Laws::default() };
        let mut all = Changes::new();
        for (x, y) in [("canus", "incinus"), ("tagus", "intigus"), ("rapio", "perripio")] {
            laws.see((&of(x), &laws.parts(&of(x))), &of(y), true, Some(9), &mut all);
        }
        laws.all = laws_of(all);
        let changes = |x: &str, y: &str| laws.changes((&of(x), &laws.parts(&of(x))), (&of(y), &laws.parts(&of(y))));
        let [vowels, after] = changes("amicus", "inimicus");
        assert!(vowels < 0.0 && after < 0.0, "no ending {vowels} {after}");
        let [vowels, after] = changes("amus", "inimus");
        assert!(vowels > 0.4 && after == 1.0, "{vowels} {after}");
        assert_eq!(changes("inimus", "amus"), [vowels, after]);
        // Only its letters can tell that, or nothing does.
        for (x, y) in [("amus", "inamus"), ("amus", "inipus"), ("amus", "gimus"), ("amus", "canus"), ("amus", "incimus")] {
            assert_eq!(changes(x, y), [-1.0; 2], "{x} {y}");
        }
        let like = laws.like(&laws.take(&of("amus")), &laws.take(&of("inimus")), |_| true);
        assert_eq!(like.iter().map(|l| (l.turn.join(">"), l.pairs.len())).collect::<Vec<_>>(), [("a>i".to_string(), 2)]);
    }

    #[test]
    fn a_list_of_changes_takes_only_roots() {
        let of = |w: &str| w.encode_utf16().collect::<Vec<u16>>();
        let set = |w: &[&str]| w.iter().map(|w| of(w)).collect::<Set>();
        let laws = Laws { starts: set(&["um", "on", "vor", "wort", "zeit", "szak", "be", "пре", "при"]), ends: set(&["", "en", "e", "er", "t", "ten", "ich", "lich", "ung", "ern", "aan", "ать", "ание", "ун", "et", "ω", "ο"]), ..Laws::default() };
        let often = set(&["en", "ать", "ун"]);
        let grade = |x: &str, y: &str, akin: &[&str]| {
            // "!": a word that is none of their relatives.
            let (x, y, [other, akin]) = (of(x), of(y), [true, false].map(|o| akin.iter().filter(|w| w.starts_with('!') == o).map(|w| of(w.trim_start_matches('!'))).collect::<Set>()));
            laws.grade(&laws.take(&x), &laws.take(&y), &often, |w| if akin.contains(w) { Some(true) } else { other.contains(w).then_some(false) })
        };
        // What of each word is the vowel of the root and the consonants after it.
        let show = |x: &str, y: &str, akin: &[&str]| grade(x, y, akin).filter(|g| !g.only).map(|g| {
            let [a, b] = [(x, g.at[0]), (y, g.at[1])].map(|(w, at)| { let w = of(w); [&w[at[0]..at[1]], &w[at[1]..at[2]]].map(String::from_utf16_lossy).join("-") });
            format!("{}: {a} {b}{}", String::from_utf16_lossy(&g.begin), if g.same { " same" } else { "" })
        });
        for (x, y, akin, root) in [
            ("fliessen", "fluss", &[][..], "fl: ie-ss u-ss"),
            ("reiten", "ritt", &[], "r: ei-t i-tt"),
            ("haus", "hauslich", &[], "h: au-s au-s same"),
            ("sing", "song", &[], "s: i-ng o-ng"),
            // Both have "um" before their root, and a relative is left without it.
            ("umziehen", "umzug", &["ziehen", "zug"], "z: ie-h u-g"),
            ("umziehen", "umzug", &["ziehen"], "z: ie-h u-g"),
            ("bezug", "ziehen", &["zug"], "z: u-g ie-h"),
        ] {
            assert_eq!(show(x, y, akin).as_deref(), Some(root), "{x} {y}");
        }
        for (x, y, akin) in [
            ("umziehen", "umzug", &[][..]),
            ("umziehen", "umzug", &["ziehen", "!zug"]),
            ("bezug", "ziehen", &["!zug"]),
            // What stands before the same word is no root.
            ("ondergaan", "doorgaan", &["gaan"]),
            ("предать", "продание", &["дать"]),
            ("предание", "придание", &[]),
            // What they have in common is a word, and the rest is none of it.
            ("zeitalter", "zeitung", &["zeit", "alter"]),
            ("zeitalter", "zeitulter", &["zeit", "alter"]),
            ("szakember", "szakacs", &["ember"]),
            ("kern", "kirschkern", &[]),
            // "Wort" stands elsewhere in them.
            ("wortwitz", "vorwort", &["witz", "wort"]),
            // That is the vowel of an ending.
            ("лгать", "лгун", &[]),
            ("лгать", "лгуч", &[]),
        ] {
            assert_eq!(show(x, y, akin), None, "{x} {y}");
        }
        // Nothing is seen to change, but usual endings begin there.
        let bauten = grade("bauten", "baulich", &[]).unwrap();
        assert!(bauten.only && bauten.parted == Some((of("bau"), [(of("t")[0], true), (of("l")[0], true)])));
        // Here none does, though they part as well.
        let writes = grade("γραφω", "γραπτο", &[]).unwrap();
        assert!(!writes.only && writes.parted == Some((of("γρα"), [(of("φ")[0], false), (of("π")[0], false)])));
    }

    #[test]
    fn endings_that_begin_with_a_consonant_are_what_follows_a_vowel() {
        let words: Vec<Vec<u16>> = ["мыть", "пить", "бить", "рука", "щека", "наука", "луга", "нога", "беда", "воля"].iter().map(|w| w.encode_utf16().collect()).collect();
        let laws = Laws { ends: ["ть", "ка", "а", "я"].iter().map(|w| w.encode_utf16().collect()).collect(), ..Laws::default() };
        let often = laws.often(words.iter().map(|w| &w[..]));
        assert_eq!(often.iter().map(|w| String::from_utf16_lossy(w)).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>(), ["а", "ть", "я"]);
    }

    #[test]
    fn vowels_may_be_marks_or_not_written_at_all() {
        let of = |w: &str| w.encode_utf16().collect::<Vec<u16>>();
        let mut laws = Laws { ends: ["", "\u{94d}", "ति"].iter().map(|w| of(w)).collect(), ..Laws::default() };
        let mut all = Changes::new();
        for (x, y) in [("द्रोह", "द्रुह्"), ("रोद", "रुद्"), ("योग", "युज्"), ("शम्", "शाम"), ("मरति", "मार"), ("चल", "चाल")] {
            laws.see((&of(x), &laws.parts(&of(x))), &of(y), true, Some(9), &mut all);
        }
        laws.all = laws_of(all);
        let like = |x: &str, y: &str| laws.like(&laws.take(&of(x)), &laws.take(&of(y)), |_| true).into_iter().map(|l| (l.turn.join(">"), l.pairs.iter().map(|p| p.join(" ")).collect::<Vec<_>>().join(", "))).collect::<Vec<_>>();
        assert_eq!(like("बोध", "बुध्"), [("ओ>उ".into(), "द्रोह द्रुह्, रोद रुद्".into())]);
        assert_eq!(like("छल", "छाल"), [("अ>आ".into(), "चल चाल, मरति मार, शम् शाम".into())]);
        // The ending "ल" is not known, so the root is not at the beginning.
        assert_eq!(laws.parts(&of("कमल")).iter().map(|p| [p.from, p.at, p.after.len()]).collect::<Vec<_>>(), [[1, 2, 1]]);
    }
}
