//! What words are made of: "anti", "komunista". Linguists compare roots, not words: what stands before and after the root has to be
//! something known, and a stretch of letters that both words have by chance leaves a rest that is nothing.
//!
//! The pieces are found without any rule of a language, as those with which the whole list of words can be written down shortest
//! (minimum description length, [Creutz and Lagus 2002](https://aclanthology.org/W02-0603/)): each piece has to be told once, letter
//! by letter, and each place where it stands costs the less the more words have it. So "komunista" is a piece since many words need
//! it, and "omunista" would cost as much as its letters. Of two words the best stretch is sought that may be a piece of both: how
//! rare it is less what it costs both to be cut there and nowhere better.

use super::family::{mix, Map, BASE};
use std::{collections::HashMap, fmt::Write};

/// How often all words are gone through.
const ROUNDS: usize = 2;
const LONG: usize = 30;
/// How much a letter of a piece that no word needs may tell at most.
const LETTER: f32 = 2.5;
/// So little is gained when nothing is common.
const NONE: f32 = -30.0;

#[derive(Default, Clone, Copy, Debug, PartialEq)]
struct Piece {
    /// In how many places it is, and in how many of them it begins a longer word or ends it.
    many: u32,
    first: u32,
    last: u32,
}
#[derive(Default, Debug, PartialEq)]
pub struct Pieces {
    /// By their hashes, see [`hashes`].
    all: Map<Piece>,
    /// Their letters, for the file.
    texts: Vec<String>,
    /// Logarithms: of how many words there were, and of how many places.
    words: f32,
    places: f32,
    /// What it costs to tell a letter, and that a piece ends.
    letters: HashMap<u16, f32>,
    end: f32,
}
/// A piece of a word: where it begins and ends, and how rare it is.
pub type Morph = (usize, usize, f32);
/// A word with what it costs from its beginning up to each place, and from there on.
pub struct Cut<'a> {
    word: &'a [u16],
    to: Vec<f32>,
    from: Vec<f32>,
}

/// What a stretch has of the pieces of a word: how rare the rarest one is that it has whole and the rarest one that it tears, and which
/// part it has of that. "sch" has no piece of "Huf|schmied", and it tears "schmied".
pub fn stretch(morphs: &[Morph], from: usize, to: usize) -> [f32; 3] {
    let mut out = [0.0, 0.0, (from < to) as u8 as f32];
    for (a, b, rare) in morphs {
        let has = (*b).min(to).saturating_sub((*a).max(from));
        if has == b - a {
            out[0] = rare.max(out[0]);
        } else if has > 0 && *rare > out[1] {
            (out[1], out[2]) = (*rare, has as f32 / (b - a) as f32);
        }
    }
    out
}

/// The hashes of the stretches that begin here, one letter after another.
fn hashes(w: &[u16]) -> impl Iterator<Item = u64> + '_ {
    w.iter().scan(0u64, |h, c| {
        *h = mix(h.wrapping_add(*c as u64 + 1).wrapping_mul(BASE));
        Some(*h)
    })
}
fn hash(w: &[u16]) -> u64 {
    hashes(w).last().unwrap_or(0)
}

/// The list of words as it is written down so far.
struct Book {
    many: Map<u32>,
    places: f64,
    letters: HashMap<u16, f64>,
    end: f64,
}
fn grown(x: f64) -> f64 {
    if x > 0.0 { x * x.ln() } else { 0.0 }
}
impl Book {
    fn text(&self, w: &[u16]) -> f64 {
        w.iter().map(|c| self.letters[c]).sum::<f64>() + self.end
    }
    /// What it costs to have a piece in one more place.
    fn cost(&self, h: u64, w: &[u16], more: &[u64]) -> f64 {
        let n = (self.many.get(&h).copied().unwrap_or(0) as usize + more.iter().filter(|m| **m == h).count()) as f64;
        let all = self.places + more.len() as f64;
        grown(all + 1.0) - grown(all) - (grown(n + 1.0) - grown(n)) + if n == 0.0 { self.text(w) } else { 0.0 }
    }
    fn put(&mut self, h: u64) {
        *self.many.entry(h).or_default() += 1;
        self.places += 1.0;
    }
    fn take(&mut self, h: u64) {
        self.places -= 1.0;
        if let Some(n) = self.many.get_mut(&h) {
            *n -= 1;
            if *n == 0 {
                self.many.remove(&h);
            }
        }
    }
    /// Cuts in two as long as that is cheaper. `at`: where in the word it stands, `ends`: where its pieces end.
    fn cut(&mut self, w: &[u16], at: usize, ends: &mut Vec<u8>) {
        let heads: Vec<u64> = hashes(w).collect();
        let whole = heads[w.len() - 1];
        let mut best = (self.cost(whole, w, &[]) - 1e-9, 0);
        for i in 1..w.len() {
            let head = self.cost(heads[i - 1], &w[..i], &[]);
            if head < best.0 {
                let c = head + self.cost(hash(&w[i..]), &w[i..], &heads[i - 1..i]);
                if c < best.0 {
                    best = (c, i);
                }
            }
        }
        if best.1 == 0 {
            self.put(whole);
            ends.push((at + w.len()) as u8);
        } else {
            self.cut(&w[..best.1], at, ends);
            self.cut(&w[best.1..], at + best.1, ends);
        }
    }
}

impl Pieces {
    /// `words`: single ones, the best known of a language.
    pub fn learn(words: &[&[u16]]) -> Pieces {
        let words: Vec<&[u16]> = words.iter().copied().filter(|w| (2..=LONG).contains(&w.len())).collect();
        if words.is_empty() {
            return Pieces::default();
        }
        let mut letters: HashMap<u16, f64> = HashMap::new();
        words.iter().copied().flatten().for_each(|c| *letters.entry(*c).or_default() += 1.0);
        let all = letters.values().sum::<f64>() + words.len() as f64;
        letters.values_mut().for_each(|n| *n = (all / *n).ln());
        let mut book = Book { many: Map::default(), places: 0.0, letters, end: (all / words.len() as f64).ln() };
        words.iter().for_each(|w| book.put(hash(w)));
        let mut cuts: Vec<Vec<u8>> = words.iter().map(|w| vec![w.len() as u8]).collect();
        for round in 0..ROUNDS as u64 {
            // Another order each time that means nothing, but always the same ones.
            let mut order: Vec<usize> = (0..words.len()).collect();
            order.sort_by_cached_key(|i| mix(hash(words[*i]) ^ round));
            for i in order {
                let (w, ends) = (words[i], &mut cuts[i]);
                pieces(w, ends).for_each(|p| book.take(hash(p)));
                ends.clear();
                book.cut(w, 0, ends);
            }
        }
        let mut all: HashMap<&[u16], Piece> = HashMap::new();
        for (w, ends) in words.iter().zip(&cuts) {
            for (i, p) in pieces(w, ends).enumerate() {
                let e = all.entry(p).or_default();
                e.many += 1;
                e.first += (ends.len() > 1 && i == 0) as u32;
                e.last += (ends.len() > 1 && i + 1 == ends.len()) as u32;
            }
        }
        let texts = {
            let mut texts: Vec<String> = all.keys().map(|w| String::from_utf16_lossy(w)).collect();
            texts.sort_unstable();
            texts
        };
        Pieces {
            texts,
            all: all.into_iter().map(|(w, p)| (hash(w), p)).collect(),
            words: (words.len() as f32).ln(),
            places: (book.places as f32).ln(),
            letters: book.letters.into_iter().map(|(c, x)| (c, x as f32)).collect(),
            end: book.end as f32,
        }
    }
    /// What a stretch costs that has these letters if it is a piece.
    fn cost(&self, h: u64, letters: f32) -> f32 {
        self.places - self.all.get(&h).map_or(-(letters + self.end), |p| (p.many as f32).ln())
    }
    fn letter(&self, c: u16) -> f32 {
        self.letters.get(&c).copied().unwrap_or(12.0)
    }
    /// The stretches from a place on: where they end and what they cost.
    fn from<'a>(&'a self, w: &'a [u16], i: usize) -> impl Iterator<Item = (usize, f32)> + 'a {
        let mut letters = 0.0;
        hashes(&w[i..]).enumerate().map(move |(k, h)| {
            letters += self.letter(w[i + k]);
            (i + k + 1, self.cost(h, letters))
        })
    }
    pub fn word<'a>(&self, w: &'a [u16]) -> Cut<'a> {
        let word = &w[..w.len().min(LONG)];
        let n = word.len();
        // What the stretch from one place to another costs.
        let mut costs = [[0f32; LONG + 1]; LONG];
        let (mut to, mut from) = (vec![f32::MAX; n + 1], vec![0.0; n + 1]);
        to[0] = 0.0;
        for i in 0..n {
            for (j, c) in self.from(word, i) {
                costs[i][j] = c;
                to[j] = to[j].min(to[i] + c);
            }
        }
        for i in (0..n).rev() {
            from[i] = (i + 1..=n).map(|j| costs[i][j] + from[j]).fold(f32::MAX, f32::min);
        }
        Cut { word, to, from }
    }
    /// The pieces of a word where it is cut the cheapest.
    pub fn morphs(&self, w: &[u16]) -> Vec<Morph> {
        /// What sums of the same costs differ by.
        const SAME: f32 = 1e-3;
        let Cut { word, to, from } = self.word(w);
        let mut at = 0;
        let ends = (1..=word.len()).filter(|i| to[*i] + from[*i] - from[0] < SAME);
        ends.map(|end| {
            let many = self.all.get(&hash(&word[at..end])).map_or(1, |p| p.many.max(1));
            let rare = (self.words - (many as f32).ln()).min((end - at) as f32 * LETTER);
            (std::mem::replace(&mut at, end), end, rare)
        })
        .collect()
    }
    /// Of the best common piece: how much it tells less what it costs, how rare it is, what the rest of the second word costs and that
    /// of the first, in which part of its places it begins a word, and in which part it ends one.
    pub fn numbers(&self, a: &Cut, b: &Cut) -> [f32; 6] {
        let mut best = [NONE, 0.0, 0.0, 0.0, -1.0, -1.0];
        for i in 0..a.word.len() {
            for j in 0..b.word.len() {
                // One that goes on to the left as well is looked at from there, but it may be a piece from here on only.
                if a.word[i] != b.word[j] {
                    continue;
                }
                let same = a.word[i..].iter().zip(&b.word[j..]).take_while(|(x, y)| x == y).count();
                let mut letters = 0.0;
                for (k, h) in (1..=same).zip(hashes(&a.word[i..])) {
                    letters += self.letter(a.word[i + k - 1]);
                    if k < 2 {
                        continue;
                    }
                    let piece = self.all.get(&h).copied().unwrap_or_default();
                    let cost = self.places - if piece.many > 0 { (piece.many as f32).ln() } else { -(letters + self.end) };
                    let rests = [(b, j), (a, i)].map(|(w, i)| w.to[i] + w.from[i + k]);
                    let rare = (self.words - (piece.many.max(1) as f32).ln()).min(k as f32 * LETTER);
                    let gain = rare - (rests[0] + cost - b.from[0]) - (rests[1] + cost - a.from[0]);
                    if gain > best[0] {
                        let part = |n: u32| if piece.many > 0 { n as f32 / piece.many as f32 } else { -1.0 };
                        best = [gain, rare, rests[0], rests[1], part(piece.first), part(piece.last)];
                    }
                }
            }
        }
        best
    }
    /// Lines: the numbers, the letters, the pieces.
    pub fn write(&self) -> String {
        let mut out = format!("{}\t{}\t{}\n", self.words, self.places, self.end);
        let mut letters: Vec<_> = self.letters.iter().collect();
        letters.sort_by_key(|x| *x.0);
        out += &letters.iter().map(|(c, x)| format!("{c}\t{x}")).collect::<Vec<_>>().join("\t");
        out.push('\n');
        for t in &self.texts {
            let p = self.all[&hash(&t.encode_utf16().collect::<Vec<_>>())];
            let _ = write!(out, "{t}\t{}", p.many);
            // Most have few places.
            if p.first + p.last > 0 {
                let _ = write!(out, "\t{}\t{}", p.first, p.last);
            }
            out.push('\n');
        }
        out
    }
    /// The letters of the pieces are not kept, so it cannot be written again.
    pub fn read(text: &str) -> Option<Pieces> {
        let mut lines = text.lines();
        let mut head = lines.next()?.split('\t').map(|x| x.parse().ok());
        let mut num = || head.next().flatten();
        let (words, places, end) = (num()?, num()?, num()?);
        let letters: Vec<&str> = lines.next()?.split('\t').filter(|x| !x.is_empty()).collect();
        let letters = letters.chunks_exact(2).map(|x| Some((x[0].parse().ok()?, x[1].parse().ok()?))).collect::<Option<_>>()?;
        let mut all = Map::default();
        let mut w = Vec::new();
        for l in lines {
            let mut f = l.split('\t');
            w.clear();
            w.extend(f.next()?.encode_utf16());
            let mut num = || f.next().map_or(Some(0), |x| x.parse().ok());
            all.insert(hash(&w), Piece { many: num()?, first: num()?, last: num()? });
        }
        Some(Pieces { all, texts: vec![], words, places, letters, end })
    }
}
fn pieces<'a>(w: &'a [u16], ends: &'a [u8]) -> impl Iterator<Item = &'a [u16]> {
    ends.iter().scan(0, |from, to| Some(&w[std::mem::replace(from, *to as usize)..*to as usize]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_common_beginning_is_no_common_root() {
        let of = |w: &str| w.encode_utf16().collect::<Vec<u16>>();
        let roots = "komunista katolik faszysta klerykal semita biotyk monarchista demokrata globalista imperialista";
        let ends = ["", "ow", "em", "ka"];
        let mut words: Vec<Vec<u16>> = roots.split(' ').flat_map(|r| ends.iter().flat_map(move |e| ["", "anty", "neo", "pro"].map(|p| format!("{p}{r}{e}")))).map(|w| of(&w)).collect();
        words.extend(["antyk", "antykow", "antykem", "antykwariat"].map(of));
        let list: Vec<&[u16]> = words.iter().map(|w| &w[..]).collect();
        let p = Pieces::learn(&list);
        let gain = |a: &str, b: &str| p.numbers(&p.word(&of(a)), &p.word(&of(b)));
        let (root, start) = (gain("komunista", "antykomunista"), gain("antyk", "antykomunista"));
        assert!(root[0] > start[0] && root[1] > start[1] && root[2] < start[2], "{root:?} {start:?}");
        assert!(gain("antykomunista", "antykatolik")[4] > 0.9);
        // Words that none of the list is go to pieces.
        let word = of("neoantykwariat");
        assert_eq!(p.morphs(&word).iter().map(|m| (m.0, m.1)).collect::<Vec<_>>(), [(0, 3), (3, 7), (7, 14)]);
        assert_eq!(gain("antyk", "bbb"), [NONE, 0.0, 0.0, 0.0, -1.0, -1.0]);
        let read = Pieces::read(&p.write()).unwrap();
        assert_eq!(read.numbers(&read.word(&of("antyk")), &read.word(&of("antykomunista"))), start);
        assert_eq!(read.all, p.all);
        assert_eq!(Pieces::read(&Pieces::default().write()).unwrap(), Pieces::default());
    }

    #[test]
    fn a_splinter_is_told_from_a_piece() {
        // "Huf|schmied"
        let morphs = [(0, 3, 6.0), (3, 10, 8.0)];
        assert_eq!(stretch(&morphs, 0, 10), [8.0, 0.0, 1.0]);
        assert_eq!(stretch(&morphs, 3, 6), [0.0, 8.0, 3.0 / 7.0]);
        assert_eq!(stretch(&morphs, 0, 6), [6.0, 8.0, 3.0 / 7.0]);
        assert_eq!(stretch(&morphs, 4, 4), [0.0; 3]);
    }
}
