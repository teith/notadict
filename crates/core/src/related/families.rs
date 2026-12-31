//! Families of words: those that are akin for sure, taken together, so that what is told of one of them speaks for all.
//!
//! Who compares words by hand does not lay a word beside a word but a root beside a root. "Relieve", "reliever" and "relief" have
//! hundreds of translations, "believe", "believer" and "belief" too, and not one in common: that says more than two words can.
//! And what two words share has to be the root of both: "nager" is in "retournage", but this one belongs to "tourner", "retour" and
//! twenty others that have nothing of "nager".

use super::{
    deep::Source,
    shared::{done, fill, gather, knob, lists, share, text_of, word_of, Hints, Kins, Masks, Pairs, Rows, Short, Tongue, Voice, CROWD},
};
use std::{
    cmp::{Ordering, Reverse},
    collections::HashMap,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
};

/// Which words belong together. Every word is in one family, compounds in that of one of their parts.
pub struct Families {
    /// The number of the family of each word.
    pub of: Vec<u32>,
    /// Where the words of each family begin in `words`.
    at: Vec<u32>,
    words: Vec<u32>,
}

/// Things with neighbours, to be put together: how much speaks for each pair.
trait Net {
    fn near(&self, thing: usize) -> impl Iterator<Item = (u32, f32)>;
    /// Each thing goes where most speaks for it: what speaks for a family less `dear` for every word in it, so that one link
    /// does not outweigh all those that are not there.
    /// `mine`: how many words each thing stands for.
    fn settle(&self, mine: &[f32], dear: f32) -> Vec<u32> {
        const ROUNDS: usize = 12;
        let n = mine.len();
        let mut of: Vec<u32> = (0..n as u32).collect();
        let mut size = mine.to_vec();
        let (mut sums, mut touched) = (vec![0f32; n], Vec::<u32>::new());
        for _ in 0..ROUNDS {
            let mut moved = 0;
            for w in 0..n {
                for (c, p) in self.near(w) {
                    let f = of[c as usize];
                    if sums[f as usize] == 0.0 {
                        touched.push(f);
                    }
                    sums[f as usize] += p;
                }
                if touched.is_empty() {
                    continue;
                }
                let (own, mine) = (of[w], mine[w]);
                size[own as usize] -= mine;
                let gain = |f: u32| sums[f as usize] - dear * mine * size[f as usize];
                // It stays where it is if nothing is better, and goes to an empty one if nothing is good.
                let mut best = (gain(own).max(0.0), if gain(own) >= 0.0 { own } else { w as u32 });
                if best.1 != own && size[best.1 as usize] > 0.0 {
                    best = (0.0, own);
                }
                for f in &touched {
                    let g = gain(*f);
                    if g > best.0 + 1e-4 {
                        best = (g, *f);
                    }
                }
                touched.drain(..).for_each(|f| sums[f as usize] = 0.0);
                size[best.1 as usize] += mine;
                moved += (best.1 != own) as usize;
                of[w] = best.1;
            }
            if moved * 1000 <= n {
                break;
            }
        }
        of
    }
    /// Families as things of their own.
    fn joined(&self, of: &[u32], n: usize, threads: usize) -> Joined
    where
        Self: Sync,
    {
        let (from, all) = grouped(of, n);
        let (at, to) = lists(threads, n, Vec::<(u32, f32)>::new, |own, f, out| {
            own.clear();
            for w in &all[from[f] as usize..from[f + 1] as usize] {
                own.extend(self.near(*w as usize).map(|(c, p)| (of[c as usize], p)).filter(|x| x.0 as usize != f));
            }
            own.sort_by_key(|x| x.0);
            out.extend(own.chunk_by(|a, b| a.0 == b.0).map(|run| (run[0].0, run.iter().map(|x| x.1).sum::<f32>())));
        });
        Joined { at, to }
    }
}
struct Joined {
    at: Vec<u32>,
    to: Vec<(u32, f32)>,
}
impl Net for Joined {
    fn near(&self, thing: usize) -> impl Iterator<Item = (u32, f32)> {
        self.to[self.at[thing] as usize..self.at[thing + 1] as usize].iter().copied()
    }
}
/// Words with those of their relatives that count, and with those that should rather be in another family: a bit for each by its place, for
/// there are too many of them to be kept once more.
struct Links<'a> {
    rows: &'a Rows,
    count: Vec<AtomicU64>,
    apart: Vec<AtomicU64>,
    /// How much speaks against a family with two of the latter.
    dear: f32,
}
impl<'a> Links<'a> {
    /// `counts`: whether a relative counts, or should be apart.
    fn new(rows: &'a Rows, dear: f32, threads: usize, counts: impl Fn(u32, u32, f32, Hints) -> Option<bool> + Sync) -> Self {
        let none = || (0..rows.len().div_ceil(64)).map(|_| AtomicU64::new(0)).collect::<Vec<_>>();
        let links = Links { rows, count: none(), apart: if dear > 0.0 { none() } else { vec![] }, dear };
        share(threads, rows.words(), 256, || (), |_, w| {
            let w = w as u32;
            for (i, ((c, p), h)) in rows.of(w).zip(rows.hints(w)).enumerate() {
                let at = rows.first(w) + i;
                let bits = match counts(w, c, p, h) {
                    Some(true) => &links.count,
                    Some(false) if dear > 0.0 => &links.apart,
                    _ => continue,
                };
                bits[at / 64].fetch_or(1 << (at % 64), Relaxed);
            }
        });
        links
    }
}
impl Net for Links<'_> {
    fn near(&self, thing: usize) -> impl Iterator<Item = (u32, f32)> {
        let apart = (!self.apart.is_empty()).then(|| self.rows.counted(thing as u32, &self.apart));
        self.rows.counted(thing as u32, &self.count).chain(apart.into_iter().flatten().map(|(c, _)| (c, -self.dear)))
    }
}
/// The things of each group, one after another: where each begins, and all.
fn grouped(of: &[u32], n: usize) -> (Vec<u32>, Vec<u32>) {
    let mut at = vec![0u32; n + 1];
    of.iter().for_each(|f| at[*f as usize + 1] += 1);
    (0..n).for_each(|i| at[i + 1] += at[i]);
    let (mut next, mut all) = (at.clone(), vec![0u32; of.len()]);
    for (w, f) in of.iter().enumerate() {
        all[next[*f as usize] as usize] = w as u32;
        next[*f as usize] += 1;
    }
    (at, all)
}
/// Numbers without gaps, in the order in which they come first.
fn close(of: &mut [u32]) -> usize {
    let mut new = vec![u32::MAX; of.len()];
    let mut n = 0;
    for f in of {
        let to = &mut new[*f as usize];
        if *to == u32::MAX {
            *to = n;
            n += 1;
        }
        *f = *to;
    }
    n as usize
}

impl Families {
    /// Close families, and those that hold together by what is believed alone.
    pub fn both(t: &Tongue, rows: &Rows, threads: usize) -> [Families; 2] {
        [("tested", 1.0, "apart", 2.0), ("wide", 1000.0, "wideapart", 0.0)].map(|(name, tested, other, apart)| {
            let f = Families::find(t, rows, [knob("fleast", 0.35), knob("dear", 0.45), knob(name, tested), knob(other, apart)], threads);
            done(&format!("{} families", f.len()));
            f
        })
    }
    /// `least`: how likely relatives are that count, `dear`: see [`Net::settle`]. Two that so many dictionaries (`tested`) tell of
    /// and have nothing in common for do not hold a family together, however much they look alike. And if it is as many as `tried`, they
    /// hold it apart (by `apart`): everybody has "fat" and "fate", and nobody has anything in common for them, but "fatest", which
    /// a single list has, goes with both of them, and so do "infat" and "unfated".
    pub fn find(t: &Tongue, rows: &Rows, [least, dear, tested, apart]: [f32; 4], threads: usize) -> Families {
        let words = t.words.len();
        let tried = knob("tried", 2.0);
        // Words first, and then families for as long as some of them go together.
        let links = Links::new(rows, apart, threads, |w, c, p, h| {
            let both = if h.numbers()[0] > 0.0 { 0.0 } else { t.masks.weight(w, c) };
            if apart > 0.0 && both >= tried { Some(false) } else { (p >= least && both < tested).then_some(true) }
        });
        let mut size = vec![1.0; words];
        let mut of = links.settle(&size, dear);
        let mut n = close(&mut of);
        let mut net = links.joined(&of, n, threads);
        drop(links);
        let mut now = words;
        let mut last = of.clone();
        while n < now {
            let mut sum = vec![0f32; n];
            size.iter().zip(&last).for_each(|(s, f)| sum[*f as usize] += s);
            size = sum;
            now = n;
            last = net.settle(&size, dear);
            n = close(&mut last);
            of.iter_mut().for_each(|f| *f = last[*f as usize]);
            if n < now {
                net = net.joined(&last, n, threads);
            }
        }
        let n = close(&mut of);
        let (at, words) = grouped(&of, n);
        Families { of, at, words }
    }
    pub fn len(&self) -> usize {
        self.at.len() - 1
    }
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }
    /// The words of a family.
    pub fn words(&self, family: u32) -> &[u32] {
        &self.words[self.at[family as usize] as usize..self.at[family as usize + 1] as usize]
    }
}

/// Rows from the words of one family to those of another: how much is believed in them together, how many there are, and the best one.
#[derive(Clone, Copy, Default)]
struct Link {
    sum: Short,
    many: Short,
    best: Short,
}
/// What one dictionary has for a pair of families: how rare the texts are that both have, together, the best one, the next one, and how
/// many there are; and all together and the best one of texts that are akin.
struct Heard {
    pair: [u32; 2],
    says: [Short; 6],
}
/// What all dictionaries have for a pair of families, as it is kept.
type Kept = [Short; 10];
#[derive(Default)]
struct Told {
    said: f32,
    text: f32,
    best: f32,
    second: f32,
    many: f32,
    akin: f32,
    kin: f32,
    kin_best: f32,
    any: f32,
    languages: f32,
}
impl Told {
    fn keep(&self) -> Kept {
        [self.said, self.text, self.best, self.second, self.many, self.akin, self.kin, self.kin_best, self.any, self.languages].map(Short::new)
    }
    fn of(kept: Kept) -> Told {
        let [said, text, best, second, many, akin, kin, kin_best, any, languages] = kept.map(Short::get);
        Told { said, text, best, second, many, akin, kin, kin_best, any, languages }
    }
}
/// What is known of two families, as the trees get it, and then of two words with regard to them.
pub const NAMES: [&str; 31] = [
    "same", "fsum", "fbest", "fmany", "said", "text", "tbest", "tsecond", "overlap", "chance", "akin", "kin", "kbest", "langs2", "fboth", "fnone", "sizemin", "sizemax", "heardmin", "heardmax", "lead", "lone", "missing",
    "partmin", "partmax", "ownmin", "ownmax", "coremin", "coremax", "outmin", "outmax",
];
const PAIR: usize = 23;
pub struct Kindred {
    pub families: Families,
    links: Pairs<Link>,
    /// To be found from the lesser one.
    told: Pairs<Kept>,
    masks: Masks,
    /// How many texts each dictionary has for a family: the family and the source, and where each family begins.
    at: Vec<u32>,
    counts: Vec<(u16, f32)>,
    weights: Vec<f32>,
    /// Letters of each word that most of its family have, and the best known word of each family.
    cores: Vec<u32>,
    leads: Vec<u32>,
}
/// Relatives of a word that are looked at to see what others have in common with it.
const MATES: usize = 24;
pub(super) const STRONG: f32 = 0.9;

impl Kindred {
    /// `rows` have to be marked. All further questions are asked with the same ones.
    pub fn new(t: &Tongue, rows: &Rows, families: Families, all: &[Source], threads: usize) -> Self {
        let n = families.len();
        let of = &families.of;
        let links = Pairs::one_way(n, threads, |some, out| {
            let mut own: Vec<(u32, f32)> = Vec::new();
            for f in some {
                own.clear();
                own.extend(families.words(f).iter().flat_map(|w| rows.of(*w)).map(|(c, p)| (of[c as usize], p)).filter(|x| x.0 != f));
                own.sort_unstable_by_key(|x| x.0);
                let link = |r: &[(u32, f32)]| Link { sum: Short::new(r.iter().map(|x| x.1).sum()), many: Short::new(r.len() as f32), best: Short::new(r.iter().map(|x| x.1).fold(0.0, f32::max)) };
                out.extend(own.chunk_by(|a, b| a.0 == b.0).map(|r| (f, r[0].0, link(r))));
            }
        });

        // What each dictionary has for families.
        let parts = share(threads, all.len(), 1, Vec::new, |out: &mut Vec<(usize, Vec<Heard>, Vec<(u32, f32)>, Vec<u64>)>, i| {
            let (heard, counts, seen) = hear(&families, &links, all[i].0, &all[i].3);
            out.push((i, heard, counts, seen));
        });
        let mut parts = gather(parts);
        parts.sort_by_key(|p| p.0);
        let seen: Vec<(f32, &[u64])> = parts.iter().map(|p| (all[p.0].1, &p.3[..])).collect();
        let masks = Masks::new(n, &seen);
        let mut at = vec![0u32; n + 1];
        parts.iter().flat_map(|p| &p.2).for_each(|(f, _)| at[*f as usize + 1] += 1);
        (0..n).for_each(|i| at[i + 1] += at[i]);
        let (mut next, mut counts) = (at.clone(), vec![(0u16, 0f32); at[n] as usize]);
        for p in &parts {
            for (f, k) in &p.2 {
                counts[next[*f as usize] as usize] = (p.0 as u16, *k);
                next[*f as usize] += 1;
            }
        }
        let sum = |run: &[(usize, &Heard)]| {
            let (mut x, mut languages) = (Told::default(), 0u64);
            for (source, h) in run {
                let (weight, to) = (all[*source].1, all[*source].2);
                let [text, best, second, many, kin, kin_best] = h.says.map(Short::get);
                let (said, akin) = (best >= 3.0, kin_best >= 1.5);
                x.said += if said { weight } else { 0.0 };
                x.text += weight * text;
                x.many += weight * many;
                for v in [best, second] {
                    (x.best, x.second) = if v > x.best { (v, x.best) } else { (x.best, x.second.max(v)) };
                }
                x.akin += if akin { weight } else { 0.0 };
                x.kin += weight * kin;
                x.kin_best = x.kin_best.max(kin_best);
                if said || akin {
                    x.any += weight;
                    languages |= 1 << (to % 64);
                }
            }
            x.languages = languages.count_ones() as f32;
            x.keep()
        };
        let told = Pairs::one_way(n, threads, |some, out| {
            let mut own: Vec<(usize, &Heard)> = Vec::new();
            for p in &parts {
                let from = |f: u32| p.1.partition_point(|h| h.pair[0] < f);
                own.extend(p.1[from(some.start)..from(some.end)].iter().map(|h| (p.0, h)));
            }
            own.sort_unstable_by_key(|x| (x.1.pair, x.0));
            out.extend(own.chunk_by(|a, b| a.1.pair == b.1.pair).map(|r| (r[0].1.pair[0], r[0].1.pair[1], sum(r))));
        });
        drop(parts);
        let cores = fill(threads, of.len(), |w| {
            let (mut sums, mut all) = ([0f32; 32], 0f32);
            for (_, p, piece) in rows.marked(w as u32).filter(|x| of[x.0 as usize] == of[w]).take(MATES).take_while(|x| x.1 >= 0.5) {
                let m = piece.bits();
                all += p;
                (0..32).filter(|i| m >> i & 1 != 0).for_each(|i| sums[i] += p);
            }
            if all == 0.0 { ((1u64 << t.words.get(w).len().min(32)) - 1) as u32 } else { (0..32).filter(|i| sums[*i] >= 0.6 * all).fold(0, |b, i| b | 1 << i) }
        });
        let leads = fill(threads, n, |f| *families.words(f as u32).iter().max_by_key(|w| (t.known[**w as usize], Reverse(**w))).unwrap());
        Kindred { families, links, told, masks, at, counts, weights: all.iter().map(|x| x.1).collect(), cores, leads }
    }
    fn counts(&self, f: u32) -> &[(u16, f32)] {
        &self.counts[self.at[f as usize] as usize..self.at[f as usize + 1] as usize]
    }
    /// How many texts two families would have in common if the smaller had none of its own.
    fn chance(&self, a: u32, b: u32) -> f32 {
        let (x, y) = (self.counts(a), self.counts(b));
        let (mut i, mut j, mut sum) = (0, 0, 0.0);
        while i < x.len() && j < y.len() {
            match x[i].0.cmp(&y[j].0) {
                Ordering::Less => i += 1,
                Ordering::Greater => j += 1,
                Ordering::Equal => {
                    sum += self.weights[x[i].0 as usize] * x[i].1.min(y[j].1);
                    (i, j) = (i + 1, j + 1);
                }
            }
        }
        sum
    }
    /// The first of [`NAMES`], for two families.
    fn pair(&self, rows: &Rows, f: u32, g: u32) -> [f32; PAIR] {
        let heard = |f: u32| self.counts(f).iter().map(|(s, n)| self.weights[*s as usize] * n).sum::<f32>().ln_1p();
        let size = |f: u32| self.families.words(f).len() as f32;
        let ([s, z], [h, k]) = ([size(f), size(g)], [heard(f), heard(g)]);
        let ([sum, many, best], x, chance, both, lead) = if f == g {
            ([0.0; 3], Told::default(), 0.0, 0.0, 1.0)
        } else {
            let (v, w) = (self.leads[f as usize], self.leads[g as usize]);
            let lead = rows.of(v).find(|x| x.0 == w).or_else(|| rows.of(w).find(|x| x.0 == v)).map_or(0.0, |x| x.1);
            let [x, y] = [self.links.get(f, g), self.links.get(g, f)].map(|l| l.map_or([0.0; 3], |l| [l.sum, l.many, l.best].map(Short::get)));
            let link = [(x[0] + y[0]) / 2.0, (x[1] + y[1]) / 2.0, x[2].max(y[2])];
            (link, self.told.get(f.min(g), f.max(g)).map(Told::of).unwrap_or_default(), self.chance(f, g), self.masks.weight(f, g), lead)
        };
        #[rustfmt::skip]
        let x = [
            (f == g) as u8 as f32, sum / (s * z), best, many.ln_1p(),
            x.said.min(12.0), x.text.ln_1p(), x.best, x.second, x.many / (chance + 1.0), chance.ln_1p(), x.akin.min(12.0), x.kin.ln_1p(), x.kin_best, x.languages, both.min(20.0), (both - x.any).min(20.0),
            s.min(z).ln(), s.max(z).ln(), h.min(k), h.max(k), lead, (s.min(z) == 1.0) as u8 as f32, (chance / (x.many + 0.5)).ln_1p(),
        ];
        x
    }
}
/// What is known of the letters that two words share: of either word a bit for each, and how likely the two were.
pub struct Shared {
    pub bits: [u32; 2],
    pub p: f32,
}
/// How much is believed in the relatives of a word that each family has, for one word at a time.
pub struct Sums {
    of: u32,
    all: Vec<f32>,
    pairs: HashMap<u32, [f32; PAIR]>,
}
impl Kindred {
    pub fn sums(&self) -> Sums {
        Sums { of: 0, all: vec![0.0; self.families.len()], pairs: HashMap::new() }
    }
    /// Turns to a word.
    pub fn turn(&self, rows: &Rows, sums: &mut Sums, w: u32) {
        let of = &self.families.of;
        rows.of(sums.of).for_each(|(c, _)| sums.all[of[c as usize] as usize] = 0.0);
        rows.of(w).for_each(|(c, p)| sums.all[of[c as usize] as usize] += p);
        sums.of = w;
        sums.pairs.clear();
    }
    /// [`NAMES`] of the word that `sums` are turned to and another one.
    pub fn numbers(&self, rows: &Rows, sums: &mut Sums, b: u32, shared: &Shared) -> [f32; NAMES.len()] {
        let (a, of) = (sums.of, &self.families.of);
        let (f, g) = (of[a as usize], of[b as usize]);
        let of_two = *sums.pairs.entry(g).or_insert_with(|| self.pair(rows, f, g));
        // How much of the relatives of the other word belong to either family.
        let (mut theirs, mut own) = (0f32, 0f32);
        for (c, p) in rows.of(b) {
            let h = of[c as usize];
            theirs += if h == f { p } else { 0.0 };
            own += if h == g { p } else { 0.0 };
        }
        let size = |f: u32| self.families.words(f).len() as f32;
        // Whether others of the family of the one are akin to the other one.
        let less = 1.0 + (f == g) as u8 as f32;
        let part = |sum: f32, n: f32| if n > 0.0 { sum / n } else { -1.0 };
        let (p, q) = (part(sums.all[g as usize] - shared.p, size(g) - less), part(theirs - shared.p, size(f) - less));
        let (x, y) = (part(sums.all[f as usize], size(f) - 1.0), part(own, size(g) - 1.0));
        let core = |w: u32, m: u32| {
            let core = self.cores[w as usize];
            [(m & core).count_ones() as f32 / (core.count_ones() as f32).max(1.0), (m & !core).count_ones() as f32 / (m.count_ones() as f32).max(1.0)]
        };
        let ([c, o], [d, r]) = (core(a, shared.bits[0]), core(b, shared.bits[1]));
        let mut out = [0f32; NAMES.len()];
        out[..PAIR].copy_from_slice(&of_two);
        out[PAIR..].copy_from_slice(&[p.min(q), p.max(q), x.min(y), x.max(y), c.min(d), c.max(d), o.min(r), o.max(r)]);
        out
    }
}

/// What the sure relatives of two words have to say: how many there are, which part of them is no relative of the other word, how much of what
/// the two share these have too, and how much relatives of both have; then how much the two share, how likely they are, and the relative of
/// one that has most of it and is none of the other; and which part of those that some dictionary tells of beside the other word has a text in
/// common with it, and how many these are: who is believed for his letters alone cannot speak for others.
pub const MATED: [&str; 16] = ["openmin", "openmax", "rivalmin", "rivalmax", "allymin", "allymax", "strongmin", "strongmax", "piecemin", "piecemax", "p", "best_out", "vouchmin", "vouchmax", "vouchers", "vouchersmax"];
/// A word with its sure relatives and the letters of it that each of them has, and where in its row each word is.
pub struct Mates {
    of: u32,
    strong: Vec<(u32, u32)>,
    /// One more than the place, up to 300.
    at: Vec<u16>,
}
impl Mates {
    pub fn new(words: usize) -> Mates {
        Mates { of: 0, strong: vec![], at: vec![0; words] }
    }
    pub fn turn(&mut self, rows: &Rows, w: u32) {
        rows.of(self.of).for_each(|(c, _)| self.at[c as usize] = 0);
        self.strong.clear();
        for (i, (c, p, piece)) in rows.marked(w).enumerate() {
            self.at[c as usize] = i as u16 + 1;
            if i < MATES && p >= STRONG {
                self.strong.push((c, piece.bits()));
            }
        }
        self.of = w;
    }
    /// How likely a word is akin, and the letters of the own word that it has.
    pub fn find(&self, rows: &Rows, c: u32) -> Option<(f32, u32)> {
        match self.at[c as usize] {
            0 => None,
            i => rows.marked(self.of).nth(i as usize - 1).map(|x| (x.1, x.2.bits())),
        }
    }
    /// What two words share.
    pub fn shared(&self, other: &Mates, t: &Tongue, rows: &Rows) -> Shared {
        let l = &t.letters;
        let bits = |x: &Mates, y: &Mates, found: Option<(f32, u32)>| found.map_or_else(|| l.piece(l.code(t, x.of), l.code(t, y.of)).bits(), |f| f.1);
        let (one, two) = (self.find(rows, other.of), other.find(rows, self.of));
        Shared { p: one.or(two).map_or(0.0, |f| f.0), bits: [bits(self, other, one), bits(other, self, two)] }
    }
    /// [`MATED`].
    pub fn numbers(&self, other: &Mates, shared: &Shared, t: &Tongue, rows: &Rows) -> [f32; MATED.len()] {
        // What the relatives of `y` say of `x`.
        let ask = |x: &Mates, y: &Mates, m: u32| {
            let size = (m.count_ones() as f32).max(1.0);
            let (mut n, mut open, mut rival, mut ally, mut out, mut asked, mut yes) = (0f32, 0f32, 0f32, 0f32, 0f32, 0f32, 0f32);
            for (r, bits) in y.strong.iter().filter(|r| r.0 != x.of) {
                let (akin, said) = match x.at[*r as usize] {
                    0 => (0.0, false),
                    i => rows.at(x.of, i as usize - 1),
                };
                let over = (bits & m).count_ones() as f32 / size;
                n += 1.0;
                open += (akin < 0.35) as u8 as f32;
                rival += over * (1.0 - akin);
                ally += over * akin;
                out = out.max(over * (1.0 - akin));
                if t.masks.any(x.of, *r) {
                    asked += 1.0;
                    yes += said as u8 as f32;
                }
            }
            let part = |x: f32, n: f32| if n > 0.0 { x / n } else { -1.0 };
            [part(open, n), part(rival, n), part(ally, n), n.ln_1p(), out, part(yes, asked), asked.ln_1p()]
        };
        let (x, y) = (ask(self, other, shared.bits[1]), ask(other, self, shared.bits[0]));
        let (min, max) = (|i: usize| x[i].min(y[i]), |i: usize| x[i].max(y[i]));
        let [m, n] = shared.bits.map(|b| b.count_ones() as f32);
        [min(0), max(0), min(1), max(1), min(2), max(2), min(3), max(3), m.min(n), m.max(n), shared.p, max(4), min(5), max(5), min(6), max(6)]
    }
}

/// What one dictionary says of families: of pairs that have rows between them, how many texts it has for each, and which ones it tells of.
fn hear(families: &Families, links: &Pairs<Link>, s: &Voice, kins: &[&Kins]) -> (Vec<Heard>, Vec<(u32, f32)>, Vec<u64>) {
    let crowd = knob("fcrowd", CROWD) as usize;
    let of = &families.of;
    let near = |a: u32, b: u32| links.get(a, b).is_some() || links.get(b, a).is_some();
    let mut counts: HashMap<u32, f32> = HashMap::new();
    let mut one: Vec<u32> = Vec::new();
    for g in s.groups() {
        one.clear();
        one.extend(g.iter().map(|f| of[word_of(*f) as usize]));
        one.sort_unstable();
        one.dedup();
        one.iter().for_each(|f| *counts.entry(*f).or_default() += 1.0);
    }
    let n = counts.len().max(1) as f32;
    // Two families, how rare what they share is, and whether it is akin only.
    let mut all: Vec<(u32, u32, Short, bool)> = Vec::new();
    let mut last = u64::MAX;
    for g in s.groups() {
        debug_assert!(text_of(g[0]) != last);
        last = text_of(g[0]);
        one.clear();
        one.extend(g.iter().map(|f| of[word_of(*f) as usize]));
        one.sort_unstable();
        one.dedup();
        if one.len() < 2 || one.len() > crowd {
            continue;
        }
        let rare = (n / one.len() as f32).ln();
        for (i, a) in one.iter().enumerate() {
            all.extend(one[i + 1..].iter().filter(|b| near(*a, **b)).map(|b| (*a, *b, Short::new(rare), false)));
        }
    }
    let mut other = Vec::new();
    let group = |text: u64, out: &mut Vec<u32>| {
        s.group(text, out);
        out.iter_mut().for_each(|w| *w = of[*w as usize]);
        out.sort_unstable();
        out.dedup();
    };
    for run in kins.iter().flat_map(|k| k.chunk_by(|a, b| a.0 == b.0)) {
        group(run[0].0, &mut one);
        if one.is_empty() || one.len() > crowd {
            continue;
        }
        for (_, text, likely) in run {
            group(*text, &mut other);
            let rare = (n / (one.len() + other.len()) as f32).ln() * likely;
            if other.is_empty() || other.len() > crowd || rare < 1.0 {
                continue;
            }
            for a in one.iter().filter(|a| other.binary_search(a).is_err()) {
                all.extend(other.iter().filter(|b| one.binary_search(b).is_err() && near(*a, **b)).map(|b| (*a.min(b), *a.max(b), Short::new(rare), true)));
            }
        }
    }
    all.sort_unstable_by_key(|x| (x.0 as u64) << 32 | x.1 as u64);
    let heard = all.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)).map(|run| {
        let [mut text, mut best, mut second, mut many, mut kin, mut kin_best] = [0f32; 6];
        for (.., rare, akin) in run {
            let rare = rare.get();
            if *akin {
                kin += rare;
                kin_best = kin_best.max(rare);
            } else {
                text += rare;
                (best, second) = if rare > best { (rare, best) } else { (best, second.max(rare)) };
                many += 1.0;
            }
        }
        Heard { pair: [run[0].0, run[0].1], says: [text, best, second, many, kin, kin_best].map(Short::new) }
    });
    let mut heard: Vec<Heard> = heard.collect();
    heard.shrink_to_fit();
    let mut seen = vec![0u64; families.len().div_ceil(64)];
    counts.keys().for_each(|f| seen[*f as usize / 64] |= 1 << (f % 64));
    let mut counts: Vec<(u32, f32)> = counts.into_iter().collect();
    counts.sort_unstable_by_key(|x| x.0);
    (heard, counts, seen)
}

#[cfg(test)]
mod tests {
    use super::{super::family::Words, *};

    #[test]
    fn known_words_with_nothing_in_common_keep_families_apart() {
        let all = ["fat", "fate", "fatest", "infat"];
        let mut words = Words::default();
        all.iter().for_each(|w| _ = words.push(&w.encode_utf16().collect::<Vec<_>>()));
        let mut t = Tongue::new(words, vec![3, 3, 1, 1], 3, 1);
        // Each has something of its own to say of the first two.
        t.masks = Masks::new(4, &[(1.0, &[3]), (1.0, &[3]), (1.0, &[3])]);
        let pairs = [(0, 1), (0, 2), (1, 2), (0, 3), (1, 3), (2, 3)].map(|(a, b)| Rows::pack(a, b, 0.7, Hints::default()));
        let rows = Rows::new(&t, pairs.to_vec(), 10, 1);
        let of = |apart: f32| Families::find(&t, &rows, [0.35, 0.45, 1.0, apart], 1).of;
        assert_eq!(of(0.0), [0; 4]);
        let two = of(2.0);
        assert!(two[0] != two[1] && two[2..].iter().all(|f| two[..2].contains(f)), "{two:?}");
    }
}
