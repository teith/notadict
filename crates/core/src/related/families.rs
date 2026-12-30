//! Families of words: those that are akin for sure, taken together, so that what is told of one of them speaks for all.
//!
//! Who compares words by hand does not lay a word beside a word but a root beside a root. "Relieve", "reliever" and "relief" have
//! hundreds of translations, "believe", "believer" and "belief" too, and not one in common: that says more than two words can.
//! And what two words share has to be the root of both: "nager" is in "retournage", but this one belongs to "tourner", "retour" and
//! twenty others that have nothing of "nager".

use super::{
    deep::Source,
    shared::{fill, gather, knob, share, text_of, word_of, Kins, Masks, Pairs, Rows, Tongue, Voice, CROWD},
};
use std::{
    cmp::{Ordering, Reverse},
    collections::HashMap,
};

/// Which words belong together. Every word is in one family, compounds in that of one of their parts.
pub struct Families {
    /// The number of the family of each word.
    pub of: Vec<u32>,
    /// Where the words of each family begin in `words`.
    at: Vec<u32>,
    words: Vec<u32>,
}

/// Things with neighbours, to be put together: how much speaks for each pair, and how many words each thing stands for.
struct Net {
    at: Vec<u32>,
    to: Vec<(u32, f32)>,
    size: Vec<f32>,
}
impl Net {
    /// Each thing goes where most speaks for it: what speaks for a family less `dear` for every word in it, so that one link
    /// does not outweigh all those that are not there.
    fn settle(&self, dear: f32) -> Vec<u32> {
        const ROUNDS: usize = 12;
        let n = self.size.len();
        let mut of: Vec<u32> = (0..n as u32).collect();
        let mut size = self.size.clone();
        let (mut sums, mut touched) = (vec![0f32; n], Vec::<u32>::new());
        for _ in 0..ROUNDS {
            let mut moved = 0;
            for w in 0..n {
                let near = &self.to[self.at[w] as usize..self.at[w + 1] as usize];
                if near.is_empty() {
                    continue;
                }
                let (own, mine) = (of[w], self.size[w]);
                size[own as usize] -= mine;
                for (c, p) in near {
                    let f = of[*c as usize];
                    if sums[f as usize] == 0.0 {
                        touched.push(f);
                    }
                    sums[f as usize] += p;
                }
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
    fn joined(&self, of: &[u32], n: usize, threads: usize) -> Net {
        let mut size = vec![0f32; n];
        self.size.iter().zip(of).for_each(|(s, f)| size[*f as usize] += s);
        let mut all: Vec<(u64, f32)> = share(threads, of.len(), 1024, Vec::new, |out, w| {
            let f = of[w];
            out.extend(self.to[self.at[w] as usize..self.at[w + 1] as usize].iter().map(|(c, p)| (of[*c as usize], p)).filter(|(g, _)| *g != f).map(|(g, p)| ((f as u64) << 32 | g as u64, *p)));
        }).into_iter().flatten().collect();
        all.sort_unstable_by_key(|x| x.0);
        let (mut at, mut to) = (vec![0u32; n + 1], Vec::new());
        for run in all.chunk_by(|a, b| a.0 == b.0) {
            at[(run[0].0 >> 32) as usize + 1] += 1;
            to.push((run[0].0 as u32, run.iter().map(|x| x.1).sum()));
        }
        (0..n).for_each(|i| at[i + 1] += at[i]);
        Net { at, to, size }
    }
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
    /// `least`: how likely relatives are that count, `dear`: see [`Net::settle`]. Two that so many dictionaries (`tested`) tell of
    /// and have nothing in common for do not hold a family together, however much they look alike.
    pub fn find(t: &Tongue, rows: &Rows, least: f32, dear: f32, tested: f32, threads: usize) -> Families {
        let words = t.words.len();
        let links = fill(threads, words, |w| {
            let w = w as u32;
            rows.of(w).zip(rows.hints(w)).take_while(|x| x.0 .1 >= least).filter(|((c, _), h)| h.numbers()[0] > 0.0 || t.masks.weight(w, *c) < tested).map(|x| x.0).collect::<Vec<_>>()
        });
        let (mut at, mut to) = (vec![0u32; words + 1], Vec::new());
        for (w, l) in links.into_iter().enumerate() {
            to.extend(l);
            at[w + 1] = to.len() as u32;
        }
        let mut net = Net { at, to, size: vec![1.0; words] };
        let mut of: Vec<u32> = (0..words as u32).collect();
        loop {
            let mut next = net.settle(dear);
            let n = close(&mut next);
            of.iter_mut().for_each(|f| *f = next[*f as usize]);
            if n == next.len() {
                break;
            }
            net = net.joined(&next, n, threads);
        }
        let n = close(&mut of);
        let mut at = vec![0u32; n + 1];
        of.iter().for_each(|f| at[*f as usize + 1] += 1);
        (0..n).for_each(|i| at[i + 1] += at[i]);
        let (mut next, mut list) = (at.clone(), vec![0u32; words]);
        for (w, f) in of.iter().enumerate() {
            list[next[*f as usize] as usize] = w as u32;
            next[*f as usize] += 1;
        }
        Families { of, at, words: list }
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
    sum: f32,
    many: f32,
    best: f32,
}
/// What one dictionary has for a pair of families.
struct Heard {
    pair: [u32; 2],
    /// How rare the texts are that both have, together, the best one, the next one, and how many there are.
    text: [f32; 4],
    /// The same of texts that are akin.
    kin: [f32; 3],
}
/// What all dictionaries have for a pair of families.
#[derive(Clone, Copy, Default)]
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
    told: Pairs<Told>,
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
                let link = |r: &[(u32, f32)]| Link { sum: r.iter().map(|x| x.1).sum(), many: r.len() as f32, best: r.iter().map(|x| x.1).fold(0.0, f32::max) };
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
                let (said, akin) = (h.text[1] >= 3.0, h.kin[1] >= 1.5);
                x.said += if said { weight } else { 0.0 };
                x.text += weight * h.text[0];
                x.many += weight * h.text[3];
                for v in [h.text[1], h.text[2]] {
                    (x.best, x.second) = if v > x.best { (v, x.best) } else { (x.best, x.second.max(v)) };
                }
                x.akin += if akin { weight } else { 0.0 };
                x.kin += weight * h.kin[0];
                x.kin_best = x.kin_best.max(h.kin[1]);
                if said || akin {
                    x.any += weight;
                    languages |= 1 << (to % 64);
                }
            }
            x.languages = languages.count_ones() as f32;
            x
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
        let (link, x, chance, both, lead) = if f == g {
            (Link::default(), Told::default(), 0.0, 0.0, 1.0)
        } else {
            let (v, w) = (self.leads[f as usize], self.leads[g as usize]);
            let lead = rows.of(v).find(|x| x.0 == w).or_else(|| rows.of(w).find(|x| x.0 == v)).map_or(0.0, |x| x.1);
            let [x, y] = [self.links.get(f, g), self.links.get(g, f)].map(Option::unwrap_or_default);
            let link = Link { sum: (x.sum + y.sum) / 2.0, many: (x.many + y.many) / 2.0, best: x.best.max(y.best) };
            (link, self.told.get(f.min(g), f.max(g)).unwrap_or_default(), self.chance(f, g), self.masks.weight(f, g), lead)
        };
        #[rustfmt::skip]
        let x = [
            (f == g) as u8 as f32, link.sum / (s * z), link.best, link.many.ln_1p(),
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
    let mut all: Vec<(u64, f32, bool)> = Vec::new();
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
            all.extend(one[i + 1..].iter().filter(|b| near(*a, **b)).map(|b| ((*a as u64) << 32 | *b as u64, rare, false)));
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
                all.extend(other.iter().filter(|b| one.binary_search(b).is_err() && near(*a, **b)).map(|b| ((*a.min(b) as u64) << 32 | *a.max(b) as u64, rare, true)));
            }
        }
    }
    all.sort_unstable_by_key(|x| x.0);
    let heard = all.chunk_by(|a, b| a.0 == b.0).map(|run| {
        let (mut text, mut kin) = ([0f32; 4], [0f32; 3]);
        for (_, rare, akin) in run {
            if *akin {
                kin[0] += rare;
                kin[1] = kin[1].max(*rare);
                kin[2] += 1.0;
            } else {
                text[0] += rare;
                (text[1], text[2]) = if *rare > text[1] { (*rare, text[1]) } else { (text[1], text[2].max(*rare)) };
                text[3] += 1.0;
            }
        }
        Heard { pair: [(run[0].0 >> 32) as u32, run[0].0 as u32], text, kin }
    });
    let heard = heard.collect();
    let mut seen = vec![0u64; families.len().div_ceil(64)];
    counts.keys().for_each(|f| seen[*f as usize / 64] |= 1 << (f % 64));
    let mut counts: Vec<(u32, f32)> = counts.into_iter().collect();
    counts.sort_unstable_by_key(|x| x.0);
    (heard, counts, seen)
}
