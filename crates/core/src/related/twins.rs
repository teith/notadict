//! For experiments: words that only marks tell apart, such as "fordern" and "fördern", or "Masse" and "Maße". The list of words
//! of a language has them as one. See docs/SHARED.md.
//!
//! Which of them are two words the dictionaries show: one that has both gives each an article of its own, and enough of
//! those that have the one have the other too. "Mütter" stands beside "Mutter" only where all forms are listed, and of
//! "ёлка" and "елка" each dictionary has one. "Schloß" and "Schloss" stand beside each other in some, but mean the same.
//!
//! Which of the two a relative goes with is told by the texts first. "Protection" stands with "Schutz", not with
//! "Schütz", and is akin to "protect", which stands with "schützen". Where no text tells it the marks do: "Förderband"
//! goes with "fördern".

use super::{
    family::{Words, LONG, SHORT},
    shared::{coded, fact, plain, put_var, text_of, var, word_of, Kins, Voice},
};
use crate::fold;
use std::collections::{HashMap, HashSet};
use unicode_normalization::UnicodeNormalization;

/// The letters of a word that have marks, the first three of them: 5 bits for the place of each and 16 for the letter.
/// 0 if there are none.
pub type Marks = u64;
const BITS: u32 = 21;
const PLACES: usize = 1 << 5;

/// `word`: as a dictionary writes it, `letters`: the same folded. Nothing if the letters of the two do not match.
pub fn marks(word: &str, letters: &[u16]) -> Option<Marks> {
    if word.is_ascii() {
        return Some(0);
    }
    let (mut at, mut n, mut out) = (0, 0, 0u64);
    for c in word.nfc().filter(|c| c.is_alphabetic()) {
        if at == letters.len() {
            break;
        }
        let small = c.to_lowercase().next().unwrap_or(c);
        let bare = if small == 'ß' { "ss".to_string() } else { fold(small.encode_utf8(&mut [0; 4])) };
        let from = at;
        for x in coded(&bare) {
            if letters.get(at) != Some(&x) {
                return None;
            }
            at += 1;
        }
        // The dots of "ё" are often left out and tell nothing.
        let marked = (at == from + 1 || small == 'ß') && small != 'ё' && !bare.starts_with(small);
        if marked && n < 3 && from < PLACES && small as u32 <= u16::MAX as u32 {
            out |= ((from as u64) << 16 | small as u64) << (BITS * n);
            n += 1;
        }
    }
    (at == letters.len()).then_some(out)
}
/// The letter at a place if it has a mark there, or 0.
fn mark(m: Marks, at: usize) -> u16 {
    (0..3).map(|i| m >> (BITS * i)).find(|x| *x as u16 != 0 && (*x >> 16) as usize % PLACES == at).map_or(0, |x| x as u16)
}
/// Which letters stand where.
pub fn letters_of(m: Marks) -> impl Iterator<Item = (usize, u16)> {
    (0..3).map(move |i| m >> (BITS * i)).filter(|x| *x as u16 != 0).map(|x| ((x >> 16) as usize % PLACES, x as u16))
}
/// A folded word with its marks.
pub fn written(word: &str, m: Marks) -> String {
    // "ß" stands for two letters.
    let sharp = |i: usize| mark(m, i) == 'ß' as u16;
    let letters = word.encode_utf16().enumerate().filter(|(i, _)| *i == 0 || !sharp(i - 1)).map(|(i, c)| Some(mark(m, i)).filter(|x| *x != 0).unwrap_or(c));
    plain(&letters.collect::<Vec<u16>>())
}

/// Of more ways to write a word than that the rarest are left out.
const WAYS: usize = 4;
/// So many dictionaries have to have both of two words, and such a part of those that have either.
const BOTH: usize = 2;
const PART: f32 = 0.35;
/// If so many of the texts of the one, or more, stand with the other too, they are one word.
const ONE: f32 = 0.5;

/// How one dictionary writes the words that have articles.
#[derive(Default)]
pub struct Spelled {
    /// Those with marks: the entry, the number of the word, and the marks.
    pub marked: Vec<(u32, u32, Marks)>,
    /// Bits of the words that it has without any.
    pub plain: Vec<u64>,
}
/// How the words of a language are written.
#[derive(Default)]
pub struct Twins {
    /// Those that are several, by the number of the word: the marks of each, the one that most dictionaries have first.
    several: HashMap<u32, Vec<Marks>>,
    /// The marks of the others that have any, as most dictionaries write them.
    usual: HashMap<u32, Marks>,
    /// Bits of the words that are in either.
    known: Vec<u64>,
}
fn has(bits: &[u64], w: u32) -> bool {
    bits.get(w as usize / 64).is_some_and(|b| b >> (w % 64) & 1 != 0)
}
impl Twins {
    pub fn find(words: usize, lists: &[Spelled]) -> Twins {
        let least = if lists.len() <= 3 { 1 } else { BOTH };
        let mut all: Vec<(u32, Marks, u16)> = lists.iter().enumerate().flat_map(|(i, l)| l.marked.iter().map(move |m| (m.1, m.2, i as u16))).collect();
        all.sort_unstable();
        all.dedup();
        let mut out = Twins { known: vec![0; words.div_ceil(64)], ..Default::default() };
        for word in all.chunk_by(|a, b| a.0 == b.0) {
            let w = word[0].0;
            // Each way to write it, with the dictionaries that do.
            let mut ways: Vec<(Marks, Vec<u16>)> = word.chunk_by(|a, b| a.1 == b.1).map(|r| (r[0].1, r.iter().map(|x| x.2).collect())).collect();
            let plain: Vec<u16> = (0..lists.len()).filter(|i| has(&lists[*i].plain, w)).map(|i| i as u16).collect();
            if !plain.is_empty() {
                ways.push((0, plain));
            }
            ways.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
            // From the most usual one to those that stand beside it, and on from these.
            let mut words = vec![0];
            let mut next = 0;
            while let Some(&i) = words.get(next) {
                next += 1;
                for j in 0..ways.len() {
                    let (one, other) = (&ways[i].1, &ways[j].1);
                    let both = one.iter().filter(|d| other.binary_search(d).is_ok()).count();
                    if !words.contains(&j) && both >= least && both as f32 >= PART * one.len().max(other.len()) as f32 {
                        words.push(j);
                    }
                }
            }
            words.sort_unstable();
            words.truncate(WAYS);
            if words.len() > 1 {
                out.several.insert(w, words.iter().map(|i| ways[*i].0).collect());
            } else if ways[0].0 != 0 {
                out.usual.insert(w, ways[0].0);
            } else {
                continue;
            }
            out.known[w as usize / 64] |= 1 << (w % 64);
        }
        out
    }
    /// Those that mean the same are one word, so "Schloß" is one with "Schloss". `heard`: the texts that stand with them.
    pub fn join(&mut self, heard: &Heard) {
        // How many texts stand with each of them, with those that do so.
        let mut texts: HashMap<u32, [u32; 16]> = HashMap::new();
        heard.0.iter().for_each(|(f, ways)| texts.entry(word_of(*f)).or_default()[*ways as usize & 15] += 1);
        self.several.retain(|w, marks| {
            let Some(all) = texts.get(w) else { return true };
            let of = |ways: usize| (0..16).filter(|s| s & ways == ways).map(|s| all[s]).sum::<u32>() as f32;
            let one = (1..marks.len()).all(|i| {
                let fewer = of(1).min(of(1 << i));
                fewer >= 2.0 && of(1 | 1 << i) >= ONE * fewer
            });
            if one {
                self.usual.insert(*w, marks[0]);
            }
            !one
        });
    }
    fn knows(&self, w: u32) -> bool {
        has(&self.known, w)
    }
    /// The marks of a word that is several, for each of them.
    pub fn several(&self, w: u32) -> Option<&[Marks]> {
        self.knows(w).then(|| self.several.get(&w))?.map(|m| &m[..])
    }
    /// The words that are several.
    pub fn all(&self) -> impl Iterator<Item = u32> + '_ {
        self.several.keys().copied()
    }
    pub fn len(&self) -> usize {
        self.several.len()
    }
    pub fn is_empty(&self) -> bool {
        self.several.is_empty()
    }
    /// All ways to write a word.
    fn of(&self, w: u32) -> &[Marks] {
        const PLAIN: &[Marks] = &[0];
        if !self.knows(w) {
            return PLAIN;
        }
        self.several.get(&w).map(|m| &m[..]).or_else(|| self.usual.get(&w).map(std::slice::from_ref)).unwrap_or(PLAIN)
    }
    /// Whether marks say that two words are strangers: "Schonzeit" and "verschönern" both have "schon" in them, and that
    /// is two words. `find`: the number of a word.
    pub fn apart(&self, (w, x): (u32, &[u16]), (c, y): (u32, &[u16]), find: impl Fn(&[u16]) -> Option<u32>) -> bool {
        if self.is_empty() || !self.knows(w) && !self.knows(c) {
            return false;
        }
        let (a, b) = (self.of(w), self.of(c));
        let (i, j, n) = piece(x, y);
        let differ = |m: Marks, o: Marks, k: usize| mark(m, i + k) != mark(o, j + k);
        if n < SHORT || a.iter().any(|m| b.iter().any(|o| !(0..n).any(|k| differ(*m, *o, k)))) {
            return false;
        }
        let (m, o) = (a[0], b[0]);
        (0..n).filter(|k| differ(m, o, *k)).any(|k| {
            (0..=k).flat_map(|from| (k + 1..=n).map(move |to| (from, to))).filter(|(from, to)| to - from >= SHORT).any(|(from, to)| {
                let Some(ways) = find(&x[i + from..i + to]).and_then(|root| self.several(root)) else { return false };
                let way = |m: Marks, at: usize| ways.iter().position(|t| (from..to).all(|l| mark(*t, l - from) == mark(m, at + l)));
                matches!((way(m, i), way(o, j)), (Some(one), Some(other)) if one != other)
            })
        })
    }
}

/// The longest piece that two words have in common: where it is in each, and how long it is.
fn piece(x: &[u16], y: &[u16]) -> (usize, usize, usize) {
    let mut row = [0usize; LONG + 1];
    let mut best = (0, 0, 0);
    for (i, a) in x.iter().enumerate() {
        // From the end, so that the one before is still that of the letter before.
        for (j, b) in y.iter().enumerate().rev() {
            row[j + 1] = if a == b { row[j] + 1 } else { 0 };
            if row[j + 1] > best.2 {
                best = (i + 1 - row[j + 1], j + 1 - row[j + 1], row[j + 1]);
            }
        }
    }
    best
}
/// Which of the ways to write `x` go with `y` as that is written: a bit for each, 0 if the marks do not tell.
fn agree(x: &[u16], ways: &[Marks], y: &[u16], other: Marks) -> u8 {
    let (i, j, n) = piece(x, y);
    let telling: Vec<usize> = (0..n).filter(|k| ways.iter().any(|m| mark(*m, i + k) != mark(ways[0], i + k))).collect();
    if n < SHORT || telling.is_empty() {
        return 0;
    }
    let same = |m: &Marks| telling.iter().all(|k| mark(*m, i + k) == mark(other, j + k));
    ways.iter().enumerate().filter(|(_, m)| same(m)).fold(0, |b, (a, _)| b | 1 << a)
}

/// How a word is written where a text stands with it: both as [`fact`] has them, with the number of the language of the
/// text as the kind, and a bit for each way. In order.
#[derive(Default)]
pub struct Heard(Vec<(u64, u8)>);
impl Heard {
    pub fn new(mut all: Vec<(u64, u8)>) -> Heard {
        all.sort_unstable();
        all.dedup_by(|b, a| {
            let same = a.0 == b.0;
            if same {
                a.1 |= b.1;
            }
            same
        });
        Heard(all)
    }
    fn get(&self, text: u64, w: u32, to: u16) -> u8 {
        self.0.binary_search_by_key(&fact(text, w, to), |x| x.0).map_or(0, |i| self.0[i].1)
    }
}

pub fn pair(w: u32, c: u32) -> u64 {
    (w as u64) << 32 | c as u64
}
/// What one dictionary says of which way a word goes with its relatives, for the pairs that are `wanted`: the way of the
/// first word times four and that of the other. `to`: the number of the language of its texts, `kins`: which of them are akin.
pub fn votes(twins: &Twins, heard: &Heard, to: u16, s: &Voice, kins: &[&Kins], wanted: &HashSet<u64>) -> Vec<(u64, u8)> {
    /// A text that more words have says little, and so does one that is hardly akin.
    const CROWD: usize = 40;
    const LIKELY: f32 = 0.3;
    let mut out: Vec<(u64, u8)> = Vec::new();
    let several = |w: u32| twins.several(w).is_some();
    let way = |text: u64, w: u32| if several(w) { heard.get(text, w, to) } else { 1 };
    let mut say = |w: u32, a: u8, c: u32, b: u8| {
        if a != 0 && b != 0 && wanted.contains(&pair(w, c)) {
            let cells = (0..16u8).filter(|i| a >> (i / 4) & b >> (i % 4) & 1 != 0);
            out.extend(cells.map(|i| (pair(w, c), i)));
        }
    };
    for g in s.groups().filter(|g| (2..=CROWD).contains(&g.len())) {
        let text = text_of(g[0]);
        for w in g.iter().map(|f| word_of(*f)).filter(|w| several(*w)) {
            let a = way(text, w);
            g.iter().map(|f| word_of(*f)).filter(|c| *c != w).for_each(|c| say(w, a, c, way(text, c)));
        }
    }
    let mine: HashSet<u64> = heard.0.iter().filter(|x| x.0 & 31 == to as u64 & 31).map(|x| text_of(x.0)).collect();
    let (mut one, mut other) = (Vec::new(), Vec::new());
    let all = kins.iter().flat_map(|k| k.runs()).flat_map(|(x, others)| others.map(move |(y, likely)| (x, y, likely)));
    for (x, y, _) in all.filter(|k| k.2 >= LIKELY && (mine.contains(&k.0) || mine.contains(&k.1))) {
        s.group(x, &mut one);
        s.group(y, &mut other);
        if one.is_empty() || other.is_empty() || one.len() + other.len() > CROWD {
            continue;
        }
        for (these, text, those, akin) in [(&one, x, &other, y), (&other, y, &one, x)] {
            for w in these.iter().copied().filter(|w| several(*w)) {
                let a = way(text, w);
                those.iter().copied().filter(|c| *c != w).for_each(|c| say(w, a, c, way(akin, c)));
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Which relatives go with which way to write a word. Of others nothing is known.
#[derive(Default)]
pub struct Goes(HashMap<u32, Ways>);
/// A word that is several.
pub struct Ways {
    pub marks: Vec<Marks>,
    /// For each relative which pairs of the ways of the word and of its own ways go together, as [`votes`] numbers them.
    of: HashMap<u32, u16>,
}
impl Goes {
    /// `near`: the relatives of a word, `votes`: what all dictionaries say.
    pub fn new(words: &Words, twins: &Twins, near: impl Fn(u32) -> Vec<u32>, mut votes: Vec<(u64, u8)>) -> Goes {
        votes.sort_unstable();
        let of = |w: u32, marks: &[Marks]| {
            let x = words.get(w as usize);
            near(w).into_iter().map(|c| {
                let from = votes.partition_point(|v| v.0 < pair(w, c));
                let mut said = [0u32; 16];
                votes[from..].iter().take_while(|v| v.0 == pair(w, c)).for_each(|v| said[v.1 as usize] += 1);
                let y = words.get(c as usize);
                let signs = twins.of(c).iter().enumerate().fold(0u16, |all, (b, m)| {
                    let with = Some(agree(x, marks, y, *m)).filter(|a| *a != 0).unwrap_or(15);
                    (0..marks.len()).filter(|a| with >> a & 1 != 0).fold(all, |all, a| all | 1 << (4 * a + b))
                });
                (c, together(&said, signs))
            }).collect::<HashMap<u32, u16>>()
        };
        Goes(twins.several.iter().map(|(w, marks)| (*w, Ways { marks: marks.clone(), of: of(*w, marks) })).collect())
    }
    pub fn get(&self, w: u32) -> Option<&Ways> {
        self.0.get(&w)
    }
    pub fn write(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut all: Vec<_> = self.0.iter().collect();
        all.sort_unstable_by_key(|x| x.0);
        put_var(&mut out, all.len() as u32);
        for (w, ways) in all {
            put_var(&mut out, *w);
            put_var(&mut out, ways.marks.len() as u32);
            ways.marks.iter().for_each(|m| out.extend(m.to_le_bytes()));
            let mut of: Vec<_> = ways.of.iter().collect();
            of.sort_unstable();
            put_var(&mut out, of.len() as u32);
            let mut last = 0;
            for (c, cells) in of {
                put_var(&mut out, c - last);
                out.extend(cells.to_le_bytes());
                last = *c;
            }
        }
        out
    }
    pub fn read(data: &[u8]) -> Option<Goes> {
        let mut rest = data;
        let mut out = HashMap::new();
        for _ in 0..var(&mut rest)? {
            let (w, n) = (var(&mut rest)?, var(&mut rest)? as usize);
            let (marks, tail) = rest.split_at_checked(8 * n)?;
            rest = tail;
            let marks = marks.chunks_exact(8).map(|b| Marks::from_le_bytes(b.try_into().unwrap())).collect();
            let (mut of, mut c) = (HashMap::new(), 0);
            for _ in 0..var(&mut rest)? {
                c += var(&mut rest)?;
                let (cells, tail) = rest.split_first_chunk()?;
                rest = tail;
                of.insert(c, u16::from_le_bytes(*cells));
            }
            out.insert(w, Ways { marks, of });
        }
        Some(Goes(out))
    }
}
impl Ways {
    /// Bits of the ways to write a relative that go with one way to write the word, or with any. All if nothing is known.
    pub fn with(&self, way: Option<usize>, c: u32) -> u8 {
        let Some(cells) = self.of.get(&c) else { return 15 };
        (0..4).filter(|a| way.is_none_or(|w| w == *a)).fold(0, |b, a| b | (cells >> (4 * a)) as u8 & 15)
    }
    /// Bits of the ways to write the word that go with a relative.
    pub fn from(&self, c: u32) -> u8 {
        let Some(cells) = self.of.get(&c) else { return 15 };
        (0..4).filter(|a| cells >> (4 * a) & 15 != 0).fold(0, |b, a| b | 1 << a)
    }
}
/// Dictionaries go before marks. A single one may be wrong, so then what the marks say counts too, and it does for ways
/// that no dictionary speaks of.
fn together(said: &[u32; 16], signs: u16) -> u16 {
    let most = said.iter().copied().max().unwrap_or(0);
    if most == 0 {
        return signs;
    }
    let sure = (0..16).filter(|i| said[*i] > 0 && said[*i] as f32 >= PART * most as f32).fold(0u16, |b, i| b | 1 << i);
    if most == 1 {
        return sure | signs;
    }
    let open = |i: &usize| sure >> (i / 4 * 4) & 15 == 0 && sure & 0x1111 << (i % 4) == 0;
    (0..16).filter(open).fold(sure, |b, i| b | signs & 1 << i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::related::shared::letters;

    fn of(w: &str) -> Vec<u16> {
        letters(&fold(w)).unwrap()
    }
    fn signs(w: &str) -> Marks {
        marks(w, &of(w)).unwrap()
    }

    #[test]
    fn marks_of_words() {
        assert_eq!((signs("fordern"), signs("Ёлка"), signs("до\u{301}м")), (0, 0, 0));
        assert_eq!(signs("Fördern"), signs("fo\u{308}rdern"));
        for w in ["fördern", "côté", "część", "strauß", "größenmaß", "flosse", "año"] {
            assert_eq!(written(&String::from_utf16_lossy(&of(w)), signs(w)), w);
        }
        assert_eq!(mark(signs("côté"), 3), 'é' as u16);
        assert!(marks("ära", &of("oper")).is_none());
        // A number that tells one word from another is not looked at.
        assert_eq!(marks("Bär 2", &of("bär")), Some(signs("bär")));
    }

    /// Five dictionaries, by the words that each has.
    fn twins(words: &Words, lists: &[&str]) -> Twins {
        let id = |w: &str| (0..words.len()).find(|i| words.get(*i) == of(w)).unwrap() as u32;
        let lists: Vec<Spelled> = lists.iter().map(|list| {
            let mut s = Spelled { marked: vec![], plain: vec![0; words.len().div_ceil(64)] };
            for (i, w) in list.split(' ').enumerate() {
                match signs(w) {
                    0 => s.plain[id(w) as usize / 64] |= 1 << (id(w) % 64),
                    m => s.marked.push((i as u32, id(w), m)),
                }
            }
            s
        }).collect();
        Twins::find(words.len(), &lists)
    }
    fn words() -> Words {
        let mut all: Vec<Vec<u16>> = ["bruder", "elite", "fordern", "forderung", "forderband", "schon", "schonzeit", "schutz", "schutzen", "verschonern"].iter().map(|w| of(w)).collect();
        all.sort();
        let mut words = Words::default();
        all.iter().for_each(|w| _ = words.push(w));
        words
    }

    #[test]
    fn two_words_or_one() {
        let words = words();
        let usual = "fordern fördern schon schön schütz schutz forderung förderung bruder schonzeit verschönern";
        let t = twins(&words, &[&format!("{usual} elite"), &format!("{usual} élite"), &format!("{usual} brüder elite"), "schon bruder élite", "élite förderband"]);
        let id = |w: &str| (0..words.len()).find(|i| words.get(*i) == of(w)).unwrap() as u32;
        let mut both: Vec<String> = t.all().map(|w| String::from_utf16_lossy(words.get(w as usize))).collect();
        both.sort();
        assert_eq!(both, ["fordern", "forderung", "schon", "schutz"]);
        assert_eq!(t.several(id("schon")).unwrap(), [0, signs("schön")]);
        assert_eq!((t.of(id("elite")), t.of(id("bruder"))), (&[signs("élite")][..], &[0][..]));
        let find = |w: &[u16]| (0..words.len()).find(|i| words.get(*i) == w).map(|i| i as u32);
        let apart = |a: &str, b: &str| t.apart((id(a), &of(a)), (id(b), &of(b)), find);
        assert!(apart("schonzeit", "verschönern") && !apart("schon", "verschönern") && !apart("fordern", "förderband") && !apart("bruder", "schon"));
    }

    #[test]
    fn those_that_mean_the_same_are_one() {
        let mut all: Vec<Vec<u16>> = ["masse", "massstab", "schloss"].iter().map(|w| of(w)).collect();
        all.sort();
        let mut words = Words::default();
        all.iter().for_each(|w| _ = words.push(w));
        let list = "masse maße schloss schloß maßstab";
        let mut t = twins(&words, &[list, list, list]);
        let id = |w: &str| (0..words.len()).find(|i| words.get(*i) == of(w)).unwrap() as u32;
        assert_eq!((t.len(), t.several(id("maße")).unwrap()), (2, &[0, signs("maße")][..]));
        // 1 mass, 2 crowd, 3 measure, 4 size; 5 castle, 6 lock, 7 palace.
        let said = [("masse", 0, 1), ("masse", 0, 2), ("masse", 1, 3), ("masse", 1, 4), ("schloss", 0, 5), ("schloss", 1, 5), ("schloss", 0, 6), ("schloss", 1, 6), ("schloss", 0, 7)];
        t.join(&Heard::new(said.map(|(w, way, text)| (fact(text, id(w), 3), 1 << way)).to_vec()));
        assert_eq!((t.len(), t.several(id("schloss")), t.of(id("schloss"))), (1, None, &[0][..]));
        assert!(t.several(id("masse")).is_some());
    }

    #[test]
    fn relatives_go_with_one_of_them() {
        let words = words();
        let usual = "fordern fördern schön schon schutz schütz forderung förderung schützen verschönern förderband";
        let t = twins(&words, &[usual, usual, usual, usual]);
        let id = |w: &str| (0..words.len()).find(|i| words.get(*i) == of(w)).unwrap() as u32;
        // 7 protection, 8 protect, 9 sluice; 20 demand, 21 promote.
        let one = |w: &str, text: u64| (fact(text, id(w), 3), 1u8 << t.several(id(w)).map_or(0, |all| all.iter().position(|m| *m == signs(w)).unwrap()));
        let heard = Heard::new(vec![one("schutz", 7), one("schütz", 9), one("fordern", 20), one("forderung", 20), one("fördern", 21), one("förderung", 21)]);
        let facts = [("schutz", 7), ("schutz", 9), ("schützen", 8), ("fordern", 20), ("forderung", 20), ("fordern", 21), ("forderung", 21)].map(|(w, text)| fact(text, id(w), 0));
        let voice = Voice::new(facts.to_vec(), vec![], words.len());
        let akin = Kins::new(vec![(8, 7, 0.9)]);
        let near = |w: u32| (0..words.len() as u32).filter(|c| *c != w).collect::<Vec<_>>();
        let wanted = t.all().flat_map(|w| near(w).into_iter().map(move |c| pair(w, c))).collect();
        let said = votes(&t, &heard, 3, &voice, &[&akin], &wanted);
        let goes = Goes::new(&words, &t, near, said.repeat(2));
        let goes = Goes::read(&goes.write()).unwrap();
        let with = |w: &str, c: &str| {
            let ways = goes.get(id(w)).unwrap();
            ways.with(ways.marks.iter().position(|m| *m == signs(w)), id(c))
        };
        // The texts know better than the marks.
        assert_eq!((with("schutz", "schützen"), with("schütz", "schützen")), (1, 0));
        assert_eq!((with("fördern", "förderband"), with("fordern", "förderband")), (1, 0));
        assert_eq!((with("schön", "verschönern"), with("schon", "verschönern")), (1, 0));
        // Both are two words.
        let of = t.several(id("forderung")).unwrap();
        let bit = |w: &str| 1u8 << of.iter().position(|m| *m == signs(w)).unwrap();
        assert_eq!((with("fördern", "forderung"), with("fordern", "forderung")), (bit("förderung"), bit("forderung")));
        assert_eq!(goes.get(id("schutz")).unwrap().from(id("schützen")).count_ones(), 1);
    }
}
