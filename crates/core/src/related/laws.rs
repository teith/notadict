//! How roots change in a language: "ie" in a verb and "u" in the noun beside it, "h" and "g" after them.
//!
//! [`Turns`](super::shared::Turns) know what comes instead of what as whole ends of words, "ießen" and "uss". So "ziehen" and
//! "Zug" are a rule for themselves. Here each word is taken apart: a beginning, the consonants before the vowel of the root, this
//! vowel, the consonants after it, an ending. What changes between two words with the same consonants before the vowel is
//! counted by roots: of so many roots that have both forms the first look believes in so many. A pair is judged by the other roots alone.
//! Which beginnings and endings there are is learned from the list of words. Nothing here belongs to a certain language, but for
//! the letters that are vowels in the Latin, Greek and Cyrillic alphabets.

use super::{
    family::{mix, sum, Quick, Texts},
    pieces::{Cut, Pieces},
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
}
type Set = HashSet<Vec<u16>, BuildHasherDefault<Quick>>;
#[derive(Default, Debug, PartialEq)]
pub struct Laws {
    starts: Set,
    ends: Set,
    all: Texts<String, Law>,
    pieces: Pieces,
}

fn vowel(c: u16) -> bool {
    char::from_u32(c as u32).is_some_and(|c| VOWELS.contains(c))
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
            vowels: (a[0] != b[0]).then(|| [text(&[a[0], b[0], a[2], b[2]]), text(&sorted(0))]),
            after: (a[1] != b[1]).then(|| format!("={}", text(&sorted(1)))),
            root: hash(&[self.before, sorted(1)[0]]),
        }
    }
}

impl Laws {
    /// `rows`: what the first look has found.
    pub fn learn(t: &Tongue, rows: &Rows, threads: usize) -> Laws {
        let mut best: Vec<u32> = (0..t.words.len() as u32).collect();
        // Those that are known equally well in no order: they are not all to begin with "a".
        best.sort_by_cached_key(|w| (Reverse(t.known[*w as usize]), mix(sum(t.words.get(*w as usize)))));
        best.truncate(LIST);
        let list: Vec<&[u16]> = best.iter().map(|w| t.words.get(*w as usize)).collect();
        let mut laws = Laws { pieces: Pieces::learn(&list), ..Laws::parts_of(list.into_iter()) };
        let some: Vec<u32> = best.into_iter().filter(|w| t.words.get(*w as usize).len() > 2).take(SHOWN).collect();
        type Roots = HashMap<String, BTreeMap<u16, bool>>;
        let found = share(threads, some.len(), 32, Roots::new, |roots, i| {
            let x = t.words.get(some[i] as usize);
            let own = laws.parts(x);
            for (c, p) in rows.of(some[i]) {
                laws.see((x, &own), t.words.get(c as usize), p >= SURE, roots);
            }
        });
        let mut all = Roots::new();
        for (k, r) in found.into_iter().flatten() {
            let own = all.entry(k).or_default();
            r.into_iter().for_each(|(root, yes)| *own.entry(root).or_default() |= yes);
        }
        laws.all = all.into_iter().map(|(k, r)| (k, law(&r))).filter(|(_, l)| l.yes > 0).collect();
        laws
    }
    fn see(&self, x: (Letters, &[Part]), y: Letters, yes: bool, roots: &mut HashMap<String, BTreeMap<u16, bool>>) {
        if let Some(t) = turn(&self.starts, x, (y, &self.parts(y))).filter(|t| !t.same()) {
            let k = t.keys();
            for key in k.vowels.into_iter().flatten().chain(k.after) {
                *roots.entry(key).or_default().entry(k.root).or_default() |= yes;
            }
        }
    }
    /// The beginnings and endings that many of these words have.
    fn parts_of<'a>(words: impl Iterator<Item = Letters<'a>>) -> Laws {
        /// So many are kept, if so many words have them, and how long they are at most.
        const ENDS: (usize, usize, usize) = (60, 20, 4);
        const STARTS: (usize, usize, usize) = (120, 15, 6);
        let words: HashSet<Letters> = words.collect();
        let mut stems: HashMap<Letters, Vec<Letters>> = HashMap::new();
        let mut starts: HashMap<Letters, usize> = HashMap::new();
        for w in &words {
            for at in (w.len().saturating_sub(ENDS.2).max(3)..=w.len()).filter(|at| w[..*at].iter().any(|c| vowel(*c))) {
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
        let run = |from: usize, of: bool| from + w[from..].iter().take_while(|c| vowel(**c) == of).count();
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
        out
    }
    pub fn take<'a>(&self, word: Letters<'a>) -> Taken<'a> {
        Taken { word, parts: self.parts(word), cut: self.pieces.word(word) }
    }
    /// How roots change, see [`Laws::changes`], and what the pieces of the words say, see [`Pieces::numbers`].
    pub fn numbers(&self, x: &Taken, y: &Taken) -> [f32; 8] {
        let ([v, a], p) = (self.changes((x.word, &x.parts), (y.word, &y.parts)), self.pieces.numbers(&x.cut, &y.cut));
        [v, a, p[0], p[1], p[2], p[3], p[4], p[5]]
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
    /// Lines: the beginnings, the endings, and each change with its numbers and its roots; and then the pieces.
    pub fn write(&self) -> String {
        let list = |of: &Set| of.iter().map(|w| String::from_utf16_lossy(w)).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(" ");
        let mut out = format!("{}\n{}\n", list(&self.starts), list(&self.ends));
        for (k, l) in self.all.iter().collect::<BTreeMap<_, _>>() {
            let _ = write!(out, "{k}\t{}\t{}", l.yes, l.seen);
            l.roots.iter().for_each(|(r, yes)| _ = write!(out, "\t{r:x}{}", if *yes { "+" } else { "" }));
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
            let roots = f.map(|r| Some((u16::from_str_radix(r.trim_end_matches('+'), 16).ok()?, r.ends_with('+')))).collect::<Option<_>>()?;
            Some((key.to_string(), Law { yes, seen, roots }))
        });
        Some(Laws { starts, ends, all: all.collect::<Option<_>>()?, pieces: Pieces::read(pieces)? })
    }
}
/// The best way to see both as one root: with the same consonants after the vowel, as many of them as there can be, and as little around
/// it as there can be. What stands before the root is the same in both or usual (`starts`).
fn turn<'a>(starts: &Set, (x, ours): (Letters<'a>, &[Part<'a>]), (y, theirs): (Letters<'a>, &[Part<'a>])) -> Option<Turn<'a>> {
    let mut best: Option<((bool, usize, Reverse<usize>, Reverse<usize>), Turn)> = None;
    for a in ours {
        for b in theirs {
            let same = x[a.from..a.at].iter().rev().zip(y[b.from..b.at].iter().rev()).take_while(|(a, b)| a == b).count();
            let (pa, pb) = (&x[..a.at - same], &y[..b.at - same]);
            let alike = a.after == b.after;
            if same == 0 || pa != pb && [pa, pb].iter().any(|p| !p.is_empty() && !starts.contains(*p)) || !alike && a.after[0] != b.after[0] && a.after.len() + b.after.len() > 5 {
                continue;
            }
            let how = (alike, same + if alike { a.after.len() } else { 0 }, Reverse(a.end.len() + b.end.len()), Reverse(pa.len() + pb.len()));
            if best.as_ref().is_none_or(|x| how > x.0) {
                best = Some((how, Turn { before: &x[a.at - same..a.at], one: [a.vowel, a.after, a.end], two: [b.vowel, b.after, b.end] }));
            }
        }
    }
    best.map(|b| b.1)
}
fn law(roots: &BTreeMap<u16, bool>) -> Law {
    let yes = roots.values().filter(|y| **y).count();
    let named = roots.iter().filter(|r| yes <= FEW && (*r.1 || roots.len() <= NAMED)).map(|(r, y)| (*r, *y)).collect();
    Law { yes: yes as u32, seen: roots.len() as u32, roots: named }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_is_learned_from_other_roots() {
        let of = |w: &str| w.encode_utf16().collect::<Vec<u16>>();
        let set = |w: &[&str]| w.iter().map(|w| of(w)).collect::<Set>();
        let mut laws = Laws { starts: set(&["ab", "ge"]), ends: set(&["", "en"]), ..Laws::default() };
        let mut roots = HashMap::new();
        for (x, y, yes) in [("fliegen", "flug", true), ("abfliegen", "flug", true), ("schliessen", "schluss", true), ("ziehen", "zug", true), ("biegen", "bug", false), ("singen", "sang", true)] {
            laws.see((&of(x), &laws.parts(&of(x))), &of(y), yes, &mut roots);
        }
        laws.all = roots.iter().map(|(k, r)| (k.clone(), law(r))).filter(|l| l.1.yes > 0).collect();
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
        assert_eq!(Laws::read(&laws.write()).unwrap(), laws);
    }
}
