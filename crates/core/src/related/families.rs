//! Families of words: those that are akin for sure, taken together, so that what is told of one of them speaks for all.
//!
//! Who compares words by hand does not lay a word beside a word but a root beside a root. "Relieve", "reliever" and "relief" have
//! hundreds of translations, "believe", "believer" and "belief" too, and not one in common: that says more than two words can.
//! And what two words share has to be the root of both: "nager" is in "retournage", but this one belongs to "tourner", "retour" and
//! twenty others that have nothing of "nager".

use super::shared::{fill, gather, knob, share, text_of, word_of, Kins, Masks, Pairs, Rows, Tongue, Voice, CROWD};
use std::collections::HashMap;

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
    /// `least`: how likely relatives are that count, `dear`: see [`Net::settle`].
    pub fn find(rows: &Rows, words: usize, least: f32, dear: f32, threads: usize) -> Families {
        let (mut at, mut to) = (vec![0u32; words + 1], Vec::new());
        for w in 0..words {
            to.extend(rows.of(w as u32).take_while(|x| x.1 >= least));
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

/// Rows between two families: how much is believed in them together, how many there are, and the best one.
#[derive(Clone, Copy, Default)]
struct Link {
    sum: f32,
    many: f32,
    best: f32,
}
/// What one dictionary has for a pair of families.
struct Heard {
    pair: u64,
    source: u16,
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
/// What is known of two families, as the trees get it.
pub const NAMES: [&str; 43] = [
    "same", "fsum", "fbest", "fmany", "said", "text", "tbest", "tsecond", "overlap", "chance", "akin", "kin", "kbest", "langs2", "fboth", "fnone", "sizemin", "sizemax", "partmin", "partmax", "coremin", "coremax", "outmin", "outmax",
    "openmin", "openmax", "rivalmin", "rivalmax", "allymin", "allymax", "strongmin", "strongmax", "ownmin", "ownmax", "heardmin", "heardmax", "lead", "piecemin", "piecemax", "p", "lone", "missing", "best_out",
];
pub struct Kindred<'a> {
    t: &'a Tongue,
    rows: &'a Rows,
    pub families: Families,
    links: Pairs<Link>,
    told: Pairs<Told>,
    masks: Masks,
    /// How many texts each dictionary has for a family: the family and the source, and where each family begins.
    at: Vec<u32>,
    counts: Vec<(u16, f32)>,
    weights: Vec<f32>,
    /// Letters of each word that most of its family have.
    cores: Vec<u32>,
}
/// Relatives of a word that are looked at to see what others have in common with it.
const MATES: usize = 24;
const STRONG: f32 = 0.9;

impl<'a> Kindred<'a> {
    /// `all`: what each dictionary says, its weight, the number of the language that it leads to, and which texts are akin in that one.
    pub fn new(t: &'a Tongue, rows: &'a Rows, families: Families, all: &[(&Voice, f32, usize, Vec<&Kins>)], threads: usize) -> Self {
        let n = families.len();
        let of = &families.of;
        let mut between = gather(share(threads, of.len(), 1024, Vec::new, |out: &mut Vec<(u64, f32)>, w| {
            let f = of[w];
            out.extend(rows.of(w as u32).map(|(c, p)| (of[c as usize], p)).filter(|(g, _)| *g != f).map(|(g, p)| ((f.min(g) as u64) << 32 | f.max(g) as u64, p)));
        }));
        between.sort_unstable_by_key(|x| x.0);
        let link = |r: &[(u64, f32)]| Link { sum: r.iter().map(|x| x.1).sum::<f32>() / 2.0, many: r.len() as f32 / 2.0, best: r.iter().map(|x| x.1).fold(0.0, f32::max) };
        let links = Pairs::new(n, || between.chunk_by(|a, b| a.0 == b.0).map(|r| ((r[0].0 >> 32) as u32, r[0].0 as u32, link(r))));
        drop(between);

        // What each dictionary has for families.
        let parts = share(threads, all.len(), 1, Vec::new, |out: &mut Vec<(usize, Vec<Heard>, Vec<(u32, f32)>, Vec<u64>)>, i| {
            let (heard, counts, seen) = hear(&families, &links, all[i].0, i as u16, &all[i].3);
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
        let mut heard: Vec<Heard> = parts.into_iter().flat_map(|p| p.1).collect();
        heard.sort_unstable_by_key(|h| (h.pair, h.source));
        let sum = |run: &[Heard]| {
            let (mut x, mut languages) = (Told::default(), 0u64);
            for h in run {
                let (weight, to) = (all[h.source as usize].1, all[h.source as usize].2);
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
        let told = Pairs::new(n, || heard.chunk_by(|a, b| a.pair == b.pair).map(|r| ((r[0].pair >> 32) as u32, r[0].pair as u32, sum(r))));
        drop(heard);
        let l = &t.letters;
        let cores = fill(threads, of.len(), |w| {
            let (mut sums, mut all) = ([0f32; 32], 0f32);
            for (c, p) in rows.of(w as u32).filter(|x| of[x.0 as usize] == of[w]).take(MATES).take_while(|x| x.1 >= 0.5) {
                let m = l.piece(l.code(t, w as u32), l.code(t, c)).bits();
                all += p;
                (0..32).filter(|i| m >> i & 1 != 0).for_each(|i| sums[i] += p);
            }
            if all == 0.0 { ((1u64 << t.words.get(w).len().min(32)) - 1) as u32 } else { (0..32).filter(|i| sums[*i] >= 0.6 * all).fold(0, |b, i| b | 1 << i) }
        });
        Kindred { t, rows, families, links, told, masks, at, counts, weights: all.iter().map(|x| x.1).collect(), cores }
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
                std::cmp::Ordering::Less => i += 1,
                std::cmp::Ordering::Greater => j += 1,
                std::cmp::Ordering::Equal => {
                    sum += self.weights[x[i].0 as usize] * x[i].1.min(y[j].1);
                    (i, j) = (i + 1, j + 1);
                }
            }
        }
        sum
    }
    fn heard(&self, f: u32) -> f32 {
        self.counts(f).iter().map(|(s, n)| self.weights[*s as usize] * n).sum()
    }
    /// A word as others are laid beside it.
    pub fn word(&self, w: u32) -> Own {
        let mut by: HashMap<u32, (f32, f32)> = HashMap::new();
        let mut to: HashMap<u32, f32> = HashMap::new();
        for (c, p) in self.rows.of(w) {
            let sum = by.entry(self.families.of[c as usize]).or_default();
            (sum.0, sum.1) = (sum.0 + p, sum.1 + 1.0);
            to.insert(c, p);
        }
        let strong = self.rows.of(w).take(MATES).take_while(|x| x.1 >= STRONG).map(|x| x.0).collect();
        Own { word: w, by, to, strong }
    }
    /// What the relatives of `b` have to say of its being akin to `a`: how many are strong ones, how many of them are no relatives of `a`,
    /// how much of what the two share belongs to those, and how much to relatives of both.
    fn others(&self, a: &Own, b: &Own) -> [f32; 5] {
        let l = &self.t.letters;
        let y = l.code(self.t, b.word);
        let m = l.piece(y, l.code(self.t, a.word)).bits();
        let size = (m.count_ones() as f32).max(1.0);
        let (mut n, mut open, mut rival, mut ally, mut out) = (0f32, 0f32, 0f32, 0f32, 0f32);
        for r in b.strong.iter().filter(|r| **r != a.word) {
            let akin = a.to.get(r).copied().unwrap_or(0.0);
            let over = (l.piece(y, l.code(self.t, *r)).bits() & m).count_ones() as f32 / size;
            n += 1.0;
            open += (akin < 0.35) as u8 as f32;
            rival += over * (1.0 - akin);
            ally += over * akin;
            out = out.max(over * (1.0 - akin));
        }
        let part = |x: f32| if n > 0.0 { x / n } else { -1.0 };
        [n.ln_1p(), part(open), part(rival), part(ally), out]
    }
    pub fn numbers(&self, a: &Own, b: &Own) -> [f32; 43] {
        let of = &self.families.of;
        let (f, g) = (of[a.word as usize], of[b.word as usize]);
        let p = a.to.get(&b.word).copied().unwrap_or(0.0);
        let size = |f: u32| self.families.words(f).len() as f32;
        let link = if f == g { Link::default() } else { self.links.get(f, g).unwrap_or_default() };
        let x = if f == g { Told::default() } else { self.told.get(f, g).unwrap_or_default() };
        let chance = if f == g { 0.0 } else { self.chance(f, g) };
        let both = if f == g { 0.0 } else { self.masks.weight(f, g) };
        // Whether others of the family of the one are akin to the other one.
        let part = |x: &Own, g: u32, y: &Own| {
            let n = size(g) - 1.0 - (of[x.word as usize] == g) as u8 as f32;
            let sum = x.by.get(&g).map_or(0.0, |s| s.0) - x.to.get(&y.word).copied().unwrap_or(0.0);
            if n > 0.0 { sum / n } else { -1.0 }
        };
        let own = |x: &Own| {
            let f = of[x.word as usize];
            let n = size(f) - 1.0;
            if n > 0.0 { x.by.get(&f).map_or(0.0, |s| s.0) / n } else { -1.0 }
        };
        let l = &self.t.letters;
        let core = |x: &Own, y: &Own| {
            let m = l.piece(l.code(self.t, x.word), l.code(self.t, y.word)).bits();
            let core = self.cores[x.word as usize];
            [(m & core).count_ones() as f32 / (core.count_ones() as f32).max(1.0), (m & !core).count_ones() as f32 / (m.count_ones() as f32).max(1.0), m.count_ones() as f32]
        };
        let both_ways = |x: f32, y: f32| [x.min(y), x.max(y)];
        let ([c1, o1, m1], [c2, o2, m2]) = (core(a, b), core(b, a));
        let ([n1, open1, rival1, ally1, out1], [n2, open2, rival2, ally2, out2]) = (self.others(a, b), self.others(b, a));
        let [smin, smax] = both_ways(size(f), size(g));
        let [pmin, pmax] = both_ways(part(a, g, b), part(b, f, a));
        let [cmin, cmax] = both_ways(c1, c2);
        let [omin, omax] = both_ways(o1, o2);
        let [wmin, wmax] = both_ways(own(a), own(b));
        let [hmin, hmax] = both_ways(self.heard(f), self.heard(g));
        // The best known words of both.
        let lead = |f: u32| *self.families.words(f).iter().max_by_key(|w| (self.t.known[**w as usize], std::cmp::Reverse(**w))).unwrap();
        let (v, w) = (lead(f), lead(g));
        let lead = if f == g { 1.0 } else { self.rows.of(v).find(|x| x.0 == w).or_else(|| self.rows.of(w).find(|x| x.0 == v)).map_or(0.0, |x| x.1) };
        #[rustfmt::skip]
        let x = [
            (f == g) as u8 as f32, link.sum / (size(f) * size(g)), link.best, link.many.ln_1p(),
            x.said.min(12.0), x.text.ln_1p(), x.best, x.second, x.many / (chance + 1.0), chance.ln_1p(), x.akin.min(12.0), x.kin.ln_1p(), x.kin_best, x.languages, both.min(20.0), (both - x.any).min(20.0),
            smin.ln(), smax.ln(), pmin, pmax, cmin, cmax, omin, omax,
            open1.min(open2), open1.max(open2), rival1.min(rival2), rival1.max(rival2), ally1.min(ally2), ally1.max(ally2), n1.min(n2), n1.max(n2),
            wmin, wmax, hmin.ln_1p(), hmax.ln_1p(), lead, m1.min(m2), m1.max(m2), p, (smin == 1.0) as u8 as f32, (chance / (x.many + 0.5)).ln_1p(), out1.max(out2),
        ];
        x
    }
}
/// A word with its relatives: how much is believed in those of each family, and which ones are sure.
pub struct Own {
    word: u32,
    by: HashMap<u32, (f32, f32)>,
    to: HashMap<u32, f32>,
    strong: Vec<u32>,
}

/// What one dictionary says of families: of pairs that have rows between them, how many texts it has for each, and which ones it tells of.
fn hear(families: &Families, links: &Pairs<Link>, s: &Voice, source: u16, kins: &[&Kins]) -> (Vec<Heard>, Vec<(u32, f32)>, Vec<u64>) {
    let crowd = knob("fcrowd", CROWD) as usize;
    let of = &families.of;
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
            all.extend(one[i + 1..].iter().filter(|b| links.get(*a, **b).is_some()).map(|b| ((*a as u64) << 32 | *b as u64, rare, false)));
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
                all.extend(other.iter().filter(|b| one.binary_search(b).is_err() && links.get(*a, **b).is_some()).map(|b| ((*a.min(b) as u64) << 32 | *a.max(b) as u64, rare, true)));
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
        Heard { pair: run[0].0, source, text, kin }
    });
    let heard = heard.collect();
    let mut seen = vec![0u64; families.len().div_ceil(64)];
    counts.keys().for_each(|f| seen[*f as usize / 64] |= 1 << (f % 64));
    let mut counts: Vec<(u32, f32)> = counts.into_iter().collect();
    counts.sort_unstable_by_key(|x| x.0);
    (heard, counts, seen)
}
