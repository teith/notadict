//! Families as nests: which word each word is made of. "Erziehungsheim" comes from "Erziehung", that from "erziehen", and that from
//! "ziehen". Dictionaries of word formation are made like that, and a list of a hundred relatives can be read that way.
//!
//! Every word may come from every other one of its family. How likely that is, trees say that were taught with etymologies of many languages
//! (`research/shared/nest`), out of numbers that no language is needed for: how likely the two are akin, how much of the one is in the other,
//! what is left over, and how many dictionaries have each. Then the tree is taken that is the most likely as a whole (Chu and Liu 1965,
//! Edmonds 1967).

use super::shared::{put_var, share, var, Trees};
use std::collections::HashMap;

/// A word of a family.
#[derive(Default)]
pub struct Member {
    pub word: Vec<u16>,
    /// The parts of the dictionaries that have it and of the sources that speak of it.
    pub heard: [f32; 2],
    /// Those of the others that are in its row, and how likely each is akin.
    pub row: Vec<(usize, f32)>,
    /// How many dictionaries state something of its origin, others that they name there, how likely that is an origin and how many name it, and
    /// the numbers of all other words that they have there, in their order.
    pub books: f32,
    pub names: Vec<(usize, f32, f32)>,
    pub origin: Vec<(u32, f32)>,
}
/// What the trees get of a word and another one that it may be made of. "less" is how much more the best of all others has.
#[rustfmt::skip]
pub const NAMES: [&str; 40] = [
    "p", "p.less", "letters.from", "letters", "longer", "common.from", "common", "common.less", "begins", "ends", "inside", "holds", "left", "left.less", "gone", "had.from", "had", "had.ratio", "voices.from", "voices", "voices.ratio",
    "held.from", "held", "alike", "back", "alike.less", "size", "best", "change", "change.less", "change.ratio",
    "names", "names.back", "names.books", "names.back.books", "origin", "origin.of", "origin.in", "books.from", "books",
];

/// Below this a word is made of none of the others, as a logarithm of the odds. "Reduce" and "produce" are of one root, and neither comes from the other.
pub const NONE: f32 = -1.0;

/// The longest stretch that both have.
fn common(a: &[u16], b: &[u16]) -> usize {
    let (mut best, mut last) = (0, vec![0; b.len() + 1]);
    for x in a {
        let mut row = vec![0; b.len() + 1];
        for (j, y) in b.iter().enumerate() {
            if x == y {
                row[j + 1] = last[j] + 1;
                best = best.max(row[j + 1]);
            }
        }
        last = row;
    }
    best
}
fn begins(a: &[u16], b: &[u16]) -> usize {
    a.iter().zip(b).take_while(|(x, y)| x == y).count()
}
fn ends(a: &[u16], b: &[u16]) -> usize {
    a.iter().rev().zip(b.iter().rev()).take_while(|(x, y)| x == y).count()
}
/// What is there instead of what: "en" and "ung", at the end or at the beginning.
type Change = (bool, Vec<u16>, Vec<u16>);
fn change(a: &[u16], b: &[u16]) -> Change {
    let (n, m) = (begins(a, b), ends(a, b));
    if n >= m { (true, a[n..].to_vec(), b[n..].to_vec()) } else { (false, a[..a.len() - m].to_vec(), b[..b.len() - m].to_vec()) }
}

/// How often each change stands between two words of a language that are surely akin, and how much more the second one is spoken of, as a logarithm.
/// "Ung" for "en" is there thousands of times, and those with "ung" are the rarer ones.
#[derive(Default, Debug, PartialEq)]
pub struct Changes {
    /// Each is there once, with the lesser one of its two parts first.
    all: HashMap<Change, [f32; 2]>,
}
impl Changes {
    /// The longest ones, how many are kept, and what is too rare to say anything.
    const LONG: usize = 8;
    const KEPT: usize = 2000;
    const RARE: u32 = 3;
    /// So many pairs of words are enough to look at.
    const PAIRS: usize = 2_000_000;
    /// Steps of the logarithm.
    const STEPS: f32 = 16.0;

    /// `word`: the letters of each of so many words and which part of the sources speaks of it, `near`: those behind it that are surely akin to it.
    pub fn find<'a>(words: usize, word: impl Fn(u32) -> (&'a [u16], f32) + Sync, near: impl Fn(u32, &mut dyn FnMut(u32)) + Sync, threads: usize) -> Changes {
        let pairs: usize = share(threads, words, 256, || 0, |n, i| near(i as u32, &mut |_| *n += 1)).into_iter().sum();
        let step = pairs.div_ceil(Self::PAIRS).max(1);
        let parts = share(threads, words.div_ceil(step), 64, HashMap::<Change, (u32, i64)>::new, |all, i| {
            let (x, a) = word((i * step) as u32);
            near((i * step) as u32, &mut |c| {
                let (y, b) = word(c);
                let (at, from, to) = change(x, y);
                if from.len().max(to.len()) <= Self::LONG {
                    let more = (((b + 0.005) / (a + 0.005)).ln() * 256.0).round() as i64;
                    let (key, more) = if from <= to { ((at, from, to), more) } else { ((at, to, from), -more) };
                    let e = all.entry(key).or_default();
                    *e = (e.0 + 1, e.1 + more);
                }
            });
        });
        let mut parts = parts.into_iter();
        let mut all = parts.next().unwrap_or_default();
        for (k, v) in parts.flatten() {
            let e = all.entry(k).or_default();
            *e = (e.0 + v.0, e.1 + v.1);
        }
        let mut all: Vec<(Change, (u32, i64))> = all.into_iter().filter(|x| x.1.0 >= Self::RARE).collect();
        all.sort_unstable_by(|a, b| b.1.0.cmp(&a.1.0).then_with(|| a.0.cmp(&b.0)));
        all.truncate(Self::KEPT);
        let mean = |(n, more): (u32, i64)| (more as f32 / 256.0 / n as f32 * Self::STEPS).round().clamp(-127.0, 127.0) / Self::STEPS;
        Changes { all: all.into_iter().map(|(k, v)| (k, [(v.0 as usize * step) as f32, mean(v)])).collect() }
    }
    pub fn len(&self) -> usize {
        self.all.len()
    }
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
    /// How often it is there, and how much more the second word is spoken of.
    fn get(&self, (at, from, to): &Change) -> [f32; 2] {
        let turned = from > to;
        let key = if turned { (*at, to.clone(), from.clone()) } else { (*at, from.clone(), to.clone()) };
        self.all.get(&key).map_or([0.0; 2], |x| [x[0], if turned { -x[1] } else { x[1] }])
    }
    /// For the file: how many, then for each how often it is there, by how much, how long both parts are and where they stand, and their letters.
    pub fn write(&self) -> Vec<u8> {
        let mut all: Vec<(&Change, &[f32; 2])> = self.all.iter().collect();
        all.sort_unstable_by(|a, b| b.1[0].total_cmp(&a.1[0]).then_with(|| a.0.cmp(b.0)));
        let mut out = Vec::new();
        put_var(&mut out, all.len() as u32);
        for ((at, from, to), x) in all {
            put_var(&mut out, x[0] as u32);
            out.extend([(x[1] * Self::STEPS) as i8 as u8, (*at as u8) << 7 | from.len() as u8, to.len() as u8]);
            from.iter().chain(to).for_each(|c| put_var(&mut out, *c as u32));
        }
        out
    }
    pub fn read(mut data: &[u8]) -> Option<Changes> {
        let rest = &mut data;
        let mut all = HashMap::new();
        for _ in 0..var(rest)? {
            let n = var(rest)? as f32;
            let [more, one, other, tail @ ..] = *rest else { return None };
            *rest = tail;
            let mut letters = |n: u8| (0..n).map(|_| var(rest).map(|c| c as u16)).collect::<Option<Vec<u16>>>();
            let (from, to) = (letters(one & 127)?, letters(*other)?);
            all.insert((one & 128 != 0, from, to), [n, *more as i8 as f32 / Self::STEPS]);
        }
        Some(Changes { all })
    }
}
/// How much of two origins is the same.
fn shared(a: &[(u32, f32)], b: &[(u32, f32)]) -> f32 {
    a.iter().filter_map(|x| Some(x.1.min(b[b.binary_search_by_key(&x.0, |y| y.0).ok()?].1))).sum()
}
fn inside(a: &[u16], b: &[u16]) -> bool {
    b.windows(a.len().max(1)).any(|w| w == a)
}

pub struct Nest<'a> {
    all: &'a [Member],
    /// How many words of the family have each word inside, and how often each change is there.
    held: Vec<f32>,
    own: HashMap<Change, f32>,
    changes: &'a Changes,
}
impl<'a> Nest<'a> {
    pub fn new(all: &'a [Member], changes: &'a Changes) -> Self {
        let held = all.iter().map(|a| all.iter().filter(|b| b.word.len() > a.word.len() && inside(&a.word, &b.word)).count() as f32).collect();
        let mut own: HashMap<Change, f32> = HashMap::new();
        for (i, a) in all.iter().enumerate() {
            for (_, b) in all.iter().enumerate().filter(|(j, _)| *j != i) {
                *own.entry(change(&a.word, &b.word)).or_default() += 1.0;
            }
        }
        Nest { all, held, own, changes }
    }
    /// The numbers of each other word that a word may come from, see [`NAMES`].
    pub fn numbers(&self, b: usize) -> Vec<(usize, [f32; NAMES.len()])> {
        let own = &self.all[b];
        let y = &own.word;
        let size = self.all.len() as f32;
        let ratio = |a: f32, b: f32| ((a + 0.005) / (b + 0.005)).ln();
        let mut out: Vec<(usize, [f32; NAMES.len()])> = Vec::with_capacity(self.all.len());
        for (i, a) in self.all.iter().enumerate().filter(|(i, _)| *i != b) {
            let x = &a.word;
            let p = own.row.iter().find(|r| r.0 == i).or_else(|| a.row.iter().find(|r| r.0 == b)).map_or(0.0, |r| r.1);
            let (both, n, m) = (common(x, y), x.len() as f32, y.len() as f32);
            let both = both as f32;
            let (forth, back) = (change(x, y), change(y, x));
            let r = self.changes.get(&forth);
            let [forth, back] = [forth, back].map(|c| (self.own.get(&c).copied().unwrap_or(0.0) - 1.0).max(0.0).ln_1p());
            let names = |x: &Member, y: usize| x.names.iter().find(|n| n.0 == y).map_or([0.0; 2], |n| [n.1, n.2 / x.books]);
            let (n1, n2) = (names(own, i), names(a, b));
            let sum = |x: &Member| x.origin.iter().map(|o| o.1).sum::<f32>();
            let both_have = shared(&a.origin, &own.origin);
            #[rustfmt::skip]
            out.push((i, [
                p, 0.0, n, m, m - n, both / n, both / m, 0.0, begins(x, y) as f32 / n, ends(x, y) as f32 / n, if !inside(x, y) { 0.0 } else if y.starts_with(x) { 1.0 } else if y.ends_with(x) { 2.0 } else { 3.0 }, inside(y, x) as u8 as f32,
                m - both, 0.0, n - both, a.heard[0], own.heard[0], ratio(a.heard[0], own.heard[0]), a.heard[1], own.heard[1], ratio(a.heard[1], own.heard[1]), self.held[i], self.held[b], forth, back, 0.0, size, 0.0,
                r[0].ln_1p(), 0.0, r[1] * r[0] / (r[0] + 3.0),
                n1[0], n2[0], n1[1], n2[1], both_have, both_have / sum(a).max(0.01), both_have / sum(own).max(0.01), a.books, own.books,
            ]));
        }
        // Beside the best of the others.
        for (from, to, sign) in [(0, 1, 1.0), (6, 7, 1.0), (12, 13, -1.0), (23, 25, 1.0), (28, 29, 1.0)] {
            let mut two = [f32::NEG_INFINITY; 2];
            for (_, x) in &out {
                let v = sign * x[from];
                if v > two[0] { two = [v, two[0]] } else { two[1] = two[1].max(v) }
            }
            for (_, x) in &mut out {
                let v = sign * x[from];
                x[to] = if v == two[0] { two[1] } else { two[0] } - v;
                x[to] = if x[to].is_finite() { x[to] } else { 0.0 };
            }
        }
        let best = (0..out.len()).max_by(|i, j| (out[*i].1[6] - 0.5 * out[*i].1[14] / out[*i].1[3]).total_cmp(&(out[*j].1[6] - 0.5 * out[*j].1[14] / out[*j].1[3])));
        if let Some(i) = best {
            out[i].1[27] = 1.0;
        }
        out
    }
    /// The word that each word comes from, if any. `none`: see [`NONE`].
    pub fn grow(&self, trees: &Trees, none: f32) -> Vec<Option<usize>> {
        let n = self.all.len();
        // The first ones begin with something that is no word.
        let mut odds = vec![vec![f32::NEG_INFINITY; n + 1]; n + 1];
        for b in 0..n {
            odds[n][b] = none;
            for (a, x) in self.numbers(b) {
                odds[a][b] = trees.odds(&x);
            }
        }
        let mut from = tree(&odds, n).0;
        from.truncate(n);
        from.into_iter().map(|a| a.filter(|a| *a < n)).collect()
    }
}
/// The heaviest tree that begins with `root`: from where each other word comes, and how heavy it is. `of[a][b]`: how much speaks for `b` coming
/// from `a`.
fn tree(of: &[Vec<f32>], root: usize) -> (Vec<Option<usize>>, f32) {
    let n = of.len();
    let from: Vec<Option<usize>> = (0..n).map(|b| if b == root { None } else { (0..n).filter(|a| *a != b).max_by(|x, y| of[*x][b].total_cmp(&of[*y][b])) }).collect();
    // A ring, if there is any.
    let mut seen = vec![0; n];
    let mut ring: Vec<usize> = Vec::new();
    'all: for start in 0..n {
        let mut at = start;
        while seen[at] == 0 {
            seen[at] = start + 1;
            match from[at] {
                Some(a) => at = a,
                None => continue 'all,
            }
        }
        if seen[at] == start + 1 && from[at].is_some() {
            ring.push(at);
            let mut next = from[at].unwrap();
            while next != at {
                ring.push(next);
                next = from[next].unwrap();
            }
            break;
        }
    }
    let weight = |from: &[Option<usize>]| from.iter().enumerate().filter_map(|(b, a)| Some(of[(*a)?][b])).sum();
    if ring.is_empty() {
        let w = weight(&from);
        return (from, w);
    }
    // The ring as one word: whatever leads into it takes the place of what leads to that word inside of it.
    let rest: Vec<usize> = (0..n).filter(|i| !ring.contains(i)).collect();
    let m = rest.len();
    let mut less = vec![vec![f32::NEG_INFINITY; m + 1]; m + 1];
    let (mut into, mut out) = (vec![0; m], vec![0; m]);
    for (i, a) in rest.iter().enumerate() {
        for (j, b) in rest.iter().enumerate() {
            less[i][j] = of[*a][*b];
        }
        let gain = |b: usize| of[*a][b] - of[from[b].unwrap()][b];
        into[i] = *ring.iter().max_by(|x, y| gain(**x).total_cmp(&gain(**y))).unwrap();
        less[i][m] = gain(into[i]);
        out[i] = *ring.iter().max_by(|x, y| of[**x][*a].total_cmp(&of[**y][*a])).unwrap();
        less[m][i] = of[out[i]][*a];
    }
    let (some, _) = tree(&less, rest.iter().position(|r| *r == root).unwrap());
    let mut all = from.clone();
    for (j, b) in rest.iter().enumerate() {
        all[*b] = some[j].map(|a| if a == m { out[j] } else { rest[a] });
    }
    if let Some(a) = some[m] {
        all[into[a]] = Some(rest[a]);
    }
    let w = weight(&all);
    (all, w)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letters(w: &str) -> Vec<u16> {
        w.encode_utf16().collect()
    }
    #[test]
    fn changes_of_a_language() {
        // Three verbs with their nouns, which fewer sources speak of, and a longer change that no other pair has.
        let words = ["achten", "achtung", "leiten", "leitung", "unterscheidungen", "warten", "wartung"].map(letters);
        let word = |w: u32| (&words[w as usize][..], if w % 2 == 0 { 0.4 } else { 0.1 });
        let near = |w: u32, f: &mut dyn FnMut(u32)| match w { 0 | 2 | 5 => f(w + 1), 1 => f(4), _ => {} };
        for threads in [1, 3] {
            let all = Changes::find(words.len(), word, near, threads);
            assert_eq!(all.len(), 1);
            let [en, ung] = ["en", "ung"].map(letters);
            // Twice it is less, and once more.
            let [n, more] = all.get(&(true, en.clone(), ung.clone()));
            assert!(n == 3.0 && (more + (0.405f32 / 0.105).ln() / 3.0).abs() < 0.04, "{more}");
            assert_eq!(all.get(&(true, ung, en.clone())), [3.0, -more]);
            assert_eq!(all.get(&(false, en.clone(), en)), [0.0; 2]);
            let file = all.write();
            assert_eq!(Changes::read(&file), Some(all));
            assert_eq!(Changes::read(&file[..file.len() - 1]), None);
        }
    }
    #[test]
    fn the_heaviest_tree() {
        let no = f32::NEG_INFINITY;
        // Each of the last two comes best from the other one, but one of them has to come from the first.
        let of = [vec![no, 1.0, 2.0], vec![no, no, 5.0], vec![no, 5.0, no]];
        assert_eq!(tree(&of, 0), (vec![None, Some(2), Some(0)], 7.0));
        let of = [vec![no, 4.0, 1.0, 0.0], vec![no, no, 3.0, 0.0], vec![no, 0.0, no, 2.0], vec![no, 0.0, 0.0, no]];
        assert_eq!(tree(&of, 0), (vec![None, Some(0), Some(1), Some(2)], 9.0));
    }
}
