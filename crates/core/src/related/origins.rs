//! What articles say of where words come from.
//!
//! "Préface" and "face" look alike and even mean things that could go together, and no list of translations tells them apart. Linguists
//! look at the origins: the one is Latin praefatio, the other facies. Many dictionaries state these, but each in a way of its own:
//! "étymologie", "[L. …]", "herkunft:", "from". So that is learned here from the book itself, without a word about any language: a rare word
//! that stands in the articles of two headwords is worth as much there as the headwords mostly are relatives where the signs around it are
//! the same. A model of these signs is taught with what the web believes already, and then says of each word of each article how likely
//! another article with it is one of a relative.
//!
//! Derived words mostly have no origin stated, their families do. So words are compared with words, words with families, and families with
//! families.

use super::{
    families::Families,
    family::{mix, Map},
    shared::{fill, share, Rows, Tongue},
};
use std::collections::HashMap;

const NONE: u32 = u32::MAX;
/// Rare is what no more articles have than so many.
const RARE: u32 = 64;
/// Items on each side of a place that are its signs.
const SIDE: usize = 12;
const BITS: u32 = 20;
/// An article is read no further, and less far where there are so many that all of them together would have more items than that.
const LONG: usize = 6000;
const ALL: usize = 60_000_000;
/// So many words of an article are kept, and so many more that no other article of the book has.
const KEPT: [usize; 2] = [24, 12];

fn is_letter(c: char) -> bool {
    crate::fold::is_word(c) || unicode_normalization::char::is_combining_mark(c)
}

/// What a different item is.
#[derive(Clone, Copy, Default)]
struct Item {
    /// Its number among the words of the language.
    word: u32,
    /// Where its text begins.
    at: u32,
    letters: u8,
    digit: bool,
}
/// The articles of a dictionary as folded words and signs.
#[derive(Default)]
pub struct Texts {
    /// The word of each article by its number in the language, and where its items begin.
    heads: Vec<u32>,
    at: Vec<usize>,
    items: Vec<u32>,
    all: Vec<Item>,
    text: String,
}
/// Reads articles for [`Texts`].
#[derive(Default)]
pub struct Reader {
    /// Places among all articles, words, how many items.
    cards: Vec<(u32, u32, u32)>,
    items: Vec<u32>,
    by: HashMap<String, u32>,
    /// As they are written.
    raw: HashMap<Box<str>, u32>,
}
impl Reader {
    /// `n`: the place among all articles, of which there are `all`, `text`: plain text.
    pub fn read(&mut self, n: u32, all: usize, head: u32, text: &str) {
        let from = self.items.len();
        let long = (ALL / all.max(1)).clamp(100, LONG);
        let mut rest = text;
        while let Some(c) = rest.chars().next().filter(|_| self.items.len() < from + long) {
            let end = if is_letter(c) { rest.find(|c| !is_letter(c)).unwrap_or(rest.len()) } else { c.len_utf8() };
            let (raw, more) = rest.split_at(end);
            rest = more;
            let id = match self.raw.get(raw) {
                Some(id) => *id,
                None => {
                    let item = if is_letter(c) { crate::fold(raw) } else if c == '\n' { "\u{b6}".into() } else { c.to_string() };
                    let item = item.trim();
                    let id = if item.is_empty() {
                        NONE
                    } else {
                        let next = self.by.len() as u32;
                        *self.by.entry(item.to_string()).or_insert(next)
                    };
                    self.raw.insert(raw.into(), id);
                    id
                }
            };
            if id != NONE {
                self.items.push(id);
            }
        }
        self.cards.push((n, head, (self.items.len() - from) as u32));
    }
}
impl Texts {
    pub fn new(t: &Tongue, readers: Vec<Reader>) -> Texts {
        let mut texts = Texts { at: vec![0], ..Texts::default() };
        let mut by: HashMap<&str, u32> = HashMap::new();
        let mut parts = Vec::new();
        for r in &readers {
            let mut names = vec![""; r.by.len()];
            r.by.iter().for_each(|(text, i)| names[*i as usize] = text);
            let ids: Vec<u32> = names.into_iter().map(|name| {
                *by.entry(name).or_insert_with(|| {
                    let letters = if name.chars().next().is_some_and(char::is_alphabetic) { name.chars().count().min(200) as u8 } else { 0 };
                    let word = if letters > 0 { t.find(&name.encode_utf16().collect::<Vec<_>>()).unwrap_or(NONE) } else { NONE };
                    texts.all.push(Item { word, at: texts.text.len() as u32, letters, digit: name.starts_with(|c: char| c.is_ascii_digit()) });
                    texts.text += name;
                    texts.all.len() as u32 - 1
                })
            }).collect();
            parts.push(ids);
        }
        let mut cards: Vec<(u32, u32, usize, usize, usize)> = Vec::new();
        for (i, r) in readers.iter().enumerate() {
            let mut from = 0;
            for (n, head, many) in &r.cards {
                cards.push((*n, *head, i, from, from + *many as usize));
                from += *many as usize;
            }
        }
        cards.sort_unstable();
        for (_, head, i, from, to) in cards {
            texts.heads.push(head);
            texts.items.extend(readers[i].items[from..to].iter().map(|x| parts[i][*x as usize]));
            texts.at.push(texts.items.len());
        }
        texts
    }
    pub fn len(&self) -> usize {
        self.heads.len()
    }
    pub fn is_empty(&self) -> bool {
        self.heads.is_empty()
    }
    pub fn items(&self) -> usize {
        self.items.len()
    }
    fn name(&self, item: u32) -> &str {
        let i = item as usize;
        &self.text[self.all[i].at as usize..self.all.get(i + 1).map_or(self.text.len(), |x| x.at as usize)]
    }
    fn article(&self, i: usize) -> &[u32] {
        &self.items[self.at[i]..self.at[i + 1]]
    }
}

/// How many items stand for a sign by itself, further ones are only of a kind.
struct Signs<'a> {
    texts: &'a Texts,
    /// How many articles have an item, and how often all have it.
    has: Vec<u32>,
    often: Vec<u32>,
    least: u32,
    /// Items that are headwords.
    head: Vec<bool>,
}
impl Signs<'_> {
    fn new(texts: &Texts, words: usize) -> Signs<'_> {
        let n = texts.all.len();
        let (mut has, mut often, mut last) = (vec![0u32; n], vec![0u32; n], vec![NONE; n]);
        for i in 0..texts.len() {
            for t in texts.article(i) {
                let t = *t as usize;
                often[t] += 1;
                if last[t] != i as u32 {
                    last[t] = i as u32;
                    has[t] += 1;
                }
            }
        }
        let mut heads = vec![false; words];
        texts.heads.iter().for_each(|h| heads[*h as usize] = true);
        let head = texts.all.iter().map(|x| x.word != NONE && heads[x.word as usize]).collect();
        Signs { texts, has, often, least: (texts.len() / 500).clamp(20, 100) as u32, head }
    }
    /// Whether an item can be a word of an origin.
    fn good(&self, item: u32) -> bool {
        let i = item as usize;
        self.texts.all[i].letters >= 3 && (self.has[i] <= RARE || self.head[i])
    }
    fn kind(&self, item: u32, head: &str) -> u64 {
        let i = item as usize;
        let x = &self.texts.all[i];
        if self.often[i] >= self.least {
            item as u64 + 1000
        } else if x.letters == 0 {
            if x.digit { 1 } else { 2 }
        } else if self.texts.name(item).chars().zip(head.chars()).take_while(|(a, b)| a == b).take(4).count() == 4 {
            3
        } else if self.head[i] {
            4
        } else {
            5
        }
    }
    /// What is around a place, as places in the model.
    fn around(&self, kinds: &[u64], p: usize, item: u32, out: &mut Vec<u32>) {
        out.clear();
        let mut add = |what: u64, a: u64, b: u64| out.push((mix(what.wrapping_mul(0x100_0000_01b3) ^ mix(a.wrapping_add(11)) ^ mix(b.wrapping_add(77)).wrapping_mul(3)) >> (64 - BITS)) as u32);
        let m = kinds.len();
        let before = |d: usize| if p >= d { kinds[p - d] } else { 10 };
        let after = |d: usize| kinds.get(p + d).copied().unwrap_or(11);
        add(1, before(1), 0);
        add(2, after(1), 0);
        add(3, before(2), 0);
        add(4, after(2), 0);
        add(5, before(1), before(2));
        add(6, before(1), after(1));
        add(7, before(3), 0);
        add(12, after(1), after(2));
        kinds[p.saturating_sub(2 * SIDE)..p].iter().rev().filter(|k| **k >= 1000).take(SIDE).for_each(|k| add(8, *k, 0));
        kinds[p + 1..m.min(p + 1 + SIDE)].iter().filter(|k| **k >= 1000).take(SIDE / 2).for_each(|k| add(9, *k, 0));
        let i = item as usize;
        add(10, (self.has[i] as f32 + 1.0).log2().min(12.0) as u64, self.head[i] as u64 + 2 * (self.often[i] >= self.least) as u64);
        let (left, step) = (m - 1 - p, |n: usize, a: usize, b: usize| (n >= a) as u64 + (n >= b) as u64);
        add(11, step(left, 12, 40), step(p, 6, 20));
        add(13, 0, 0);
        add(14, self.texts.all[i].letters.min(12) as u64, 0);
    }
}

/// A word that the article of another one has: how likely further words with it there are relatives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    /// The headword, by its number in the language.
    pub of: u32,
    pub item: u32,
    pub rate: f32,
}
/// What a dictionary states.
#[derive(Default)]
pub struct Marks {
    pub all: Vec<Mark>,
    /// The words that marks speak of.
    pub names: Vec<String>,
    /// How often a word that two articles share is one of relatives, and how much better the marks are than that: the mean of the best one
    /// of each article.
    pub chance: f32,
    pub best: f32,
}

pub fn marks(texts: &Texts, t: &Tongue, rows: &Rows, threads: usize) -> Marks {
    let words = t.words.len();
    let signs = Signs::new(texts, words);
    let n = texts.len();
    let items = texts.all.len();
    // Which articles have a rare item.
    let mut at = vec![0u32; items + 1];
    let rare = |i: u32| texts.all[i as usize].letters >= 3 && signs.has[i as usize] <= RARE;
    (0..items).filter(|i| rare(*i as u32)).for_each(|i| at[i + 1] = signs.has[i]);
    (0..items).for_each(|i| at[i + 1] += at[i]);
    let (mut next, mut last, mut of) = (at.clone(), vec![NONE; items], vec![0u32; at[items] as usize]);
    for i in 0..n {
        for x in texts.article(i).iter().filter(|x| rare(**x)) {
            let x = *x as usize;
            if last[x] != i as u32 {
                last[x] = i as u32;
                of[next[x] as usize] = i as u32;
                next[x] += 1;
            }
        }
    }
    let names: Vec<String> = fill(threads, n, |i| t.text(texts.heads[i]));
    // Teaching.
    let (mut w, mut g) = (vec![0f32; 1 << BITS], vec![1e-3f32; 1 << BITS]);
    let (mut sum, mut many) = (0f64, 0f64);
    let mut near = vec![0f32; words];
    let (mut kinds, mut x, mut dice, mut places) = (Vec::new(), Vec::new(), 88_172_645_463_325_252u64, 0usize);
    for i in 0..(2 * n).min(120_000) {
        if places > 24_000_000 {
            break;
        }
        let i = (mix(i as u64 * 77 + 5) % n as u64) as usize;
        let (h, name) = (texts.heads[i], &names[i][..]);
        rows.of(h).for_each(|(c, p)| near[c as usize] = p);
        let article = texts.article(i);
        kinds.clear();
        kinds.extend(article.iter().map(|x| signs.kind(*x, name)));
        places += article.len();
        for (p, item) in article.iter().copied().enumerate() {
            let k = &texts.all[item as usize];
            if !signs.good(item) || k.word == h || name.contains(texts.name(item)) {
                continue;
            }
            let mut much = 1.0;
            if signs.has[item as usize] > RARE {
                dice ^= dice << 13;
                dice ^= dice >> 7;
                dice ^= dice << 17;
                if dice % 8 != 0 {
                    continue;
                }
                much = 8.0;
            }
            // What is believed about the headwords that share it.
            let (mut y, mut m) = (0f32, 0f32);
            for q in &of[at[item as usize] as usize..at[item as usize + 1] as usize] {
                let other = texts.heads[*q as usize];
                if other != h {
                    y += near[other as usize];
                    m += 1.0;
                }
            }
            if signs.head[item as usize] {
                y += 2.0 * near[k.word as usize];
                m += 2.0;
            }
            if m == 0.0 {
                continue;
            }
            y /= m;
            sum += (y * much) as f64;
            many += much as f64;
            signs.around(&kinds, p, item, &mut x);
            let e = (sigmoid(x.iter().map(|f| w[*f as usize]).sum()) - y) * much.min(4.0);
            for f in &x {
                let f = *f as usize;
                g[f] += e * e;
                w[f] -= 0.12 * e / g[f].sqrt();
            }
        }
        rows.of(h).for_each(|(c, _)| near[c as usize] = 0.0);
    }
    let chance = (sum / many.max(1.0)) as f32;
    // What each article states.
    let least = (2.0 * chance / (1.0 + chance)).max(0.04);
    let mut order: Vec<u32> = (0..n as u32).collect();
    order.sort_unstable_by_key(|i| (texts.heads[*i as usize], *i));
    let cards: Vec<&[u32]> = order.chunk_by(|a, b| texts.heads[*a as usize] == texts.heads[*b as usize]).collect();
    type Own = (Vec<Mark>, Vec<u64>, Vec<u32>, Map<f32>, f64);
    let parts = share(threads, cards.len(), 256, || -> Own { Default::default() }, |(out, kinds, x, mine, best), c| {
        let h = texts.heads[cards[c][0] as usize];
        let name = &names[cards[c][0] as usize][..];
        mine.clear();
        for i in cards[c] {
            let article = texts.article(*i as usize);
            kinds.clear();
            kinds.extend(article.iter().map(|x| signs.kind(*x, name)));
            for (p, item) in article.iter().copied().enumerate() {
                if !signs.good(item) || texts.all[item as usize].word == h {
                    continue;
                }
                signs.around(kinds, p, item, x);
                let rate = sigmoid(x.iter().map(|f| w[*f as usize]).sum());
                if rate >= least {
                    let r = mine.entry(item as u64).or_default();
                    *r = r.max(rate);
                }
            }
        }
        let mut all: Vec<Mark> = mine.iter().map(|(item, rate)| Mark { of: h, item: *item as u32, rate: *rate }).collect();
        all.sort_unstable_by(|a, b| b.rate.total_cmp(&a.rate).then(a.item.cmp(&b.item)));
        *best += all.first().map_or(0.0, |m| m.rate as f64);
        let mut left = KEPT;
        all.retain(|m| {
            let i = m.item as usize;
            let left = &mut left[(signs.has[i] < 2 && !signs.head[i]) as usize];
            let there = *left > 0;
            *left -= there as usize;
            there
        });
        out.extend(all);
    });
    let mut out = Marks { chance, best: (parts.iter().map(|p| p.4).sum::<f64>() / cards.len().max(1) as f64) as f32, ..Marks::default() };
    let mut ids = vec![NONE; items];
    for m in parts.into_iter().flat_map(|p| p.0) {
        let id = &mut ids[m.item as usize];
        if *id == NONE {
            *id = out.names.len() as u32;
            out.names.push(texts.name(m.item).to_string());
        }
        out.all.push(Mark { item: *id, ..m });
    }
    out.all.sort_unstable_by(|a, b| a.of.cmp(&b.of).then(b.rate.total_cmp(&a.rate)).then(a.item.cmp(&b.item)));
    out
}
fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

/// Items with the logarithm of how unlikely each is not to speak of relatives, for each word or family.
#[derive(Default)]
struct Bags {
    at: Vec<u32>,
    all: Vec<(u32, f32)>,
    norms: Vec<f32>,
}
impl Bags {
    fn of(&self, i: u32) -> &[(u32, f32)] {
        &self.all[self.at[i as usize] as usize..self.at[i as usize + 1] as usize]
    }
    fn new(parts: Vec<Vec<(u32, f32)>>) -> Bags {
        let mut b = Bags { at: vec![0], ..Bags::default() };
        for p in parts {
            b.all.extend(p);
            b.at.push(b.all.len() as u32);
        }
        b
    }
}
/// Several marks of the same item become one.
fn tidy(all: &mut Vec<(u32, f32)>) {
    all.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    all.dedup_by(|b, a| {
        let same = a.0 == b.0;
        if same {
            a.1 += b.1;
        }
        same
    });
}
fn value(log: f32) -> f32 {
    1.0 - log.exp()
}

pub const NAMES: [&str; 16] = [
    "owner", "obest", "ocos", "oown", "owfmax", "owfmin", "offcos", "offbest", "offmany", "offown", "owidecos", "owidebest", "owideown", "osmin", "ofsmin", "owsmin",
];
/// Members of a family that are asked, at most.
const ASKED: usize = 400;

/// What all dictionaries of a language state about its words and their families.
pub struct Origins {
    words: Bags,
    /// Close families and wide ones.
    of: [Vec<u32>; 2],
    families: [Bags; 2],
    /// How rare each item is among families, and its word in the language.
    rare: Vec<f32>,
    word: Vec<u32>,
    names: Vec<String>,
}
/// What two bags have in common.
#[derive(Clone, Copy, Default)]
struct Common {
    cos: f32,
    best: f32,
    many: f32,
}
/// The word that others are laid beside.
#[derive(Default)]
pub struct Side {
    w: u32,
    /// By the family of the other word: what the two families have in common, and how much each names words of the other.
    met: [Map<(Common, f32)>; 2],
    /// How much the families of the word name words of others.
    named: [Map<f32>; 2],
}
impl Origins {
    pub fn new(t: &Tongue, all: &[Marks], families: [&Families; 2], threads: usize) -> Origins {
        let mut by: HashMap<&str, u32> = HashMap::new();
        let mut names: Vec<String> = Vec::new();
        let mut parts: Vec<Vec<(u32, f32)>> = vec![vec![]; t.words.len()];
        for m in all {
            let ids: Vec<u32> = m.names.iter().map(|n| {
                *by.entry(n).or_insert_with(|| {
                    names.push(n.clone());
                    names.len() as u32 - 1
                })
            }).collect();
            m.all.iter().for_each(|x| parts[x.of as usize].push((ids[x.item as usize], (1.0 - x.rate.min(0.98)).ln())));
        }
        parts.iter_mut().for_each(tidy);
        let pool = |f: &Families| {
            Bags::new(fill(threads, f.len(), |i| {
                let mut all: Vec<(u32, f32)> = f.words(i as u32).iter().take(ASKED).flat_map(|w| parts[*w as usize].iter().copied()).collect();
                tidy(&mut all);
                all
            }))
        };
        let mut pools = families.map(pool);
        let mut many = vec![0u32; names.len()];
        pools[0].all.iter().for_each(|x| many[x.0 as usize] += 1);
        let top = (1.0 + families[0].len() as f32).ln();
        let rare: Vec<f32> = many.iter().map(|n| (((1.0 + families[0].len() as f32) / (1.0 + *n as f32)).ln() / top).max(0.0)).collect();
        let mut words = Bags::new(parts);
        for b in pools.iter_mut().chain([&mut words]) {
            b.norms = fill(threads, b.at.len() - 1, |i| b.of(i as u32).iter().map(|(x, l)| (value(*l) * rare[*x as usize]).powi(2)).sum::<f32>().sqrt());
        }
        let word = fill(threads, names.len(), |i| t.find(&names[i].encode_utf16().collect::<Vec<_>>()).unwrap_or(NONE));
        let [a, b] = pools;
        Origins { words, of: families.map(|f| f.of.clone()), families: [a, b], rare, word, names }
    }
    /// Whether anything is stated at all.
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
    fn common(&self, a: &[(u32, f32)], b: &[(u32, f32)], norms: f32) -> Common {
        let (a, b) = if a.len() <= b.len() { (a, b) } else { (b, a) };
        let mut c = Common::default();
        let mut rest = b;
        for (x, l) in a {
            let i = if rest.len() > 8 * a.len() { rest.partition_point(|y| y.0 < *x) } else { rest.iter().position(|y| y.0 >= *x).unwrap_or(rest.len()) };
            rest = &rest[i..];
            if let Some((_, m)) = rest.first().filter(|y| y.0 == *x) {
                let z = value(*l) * value(*m) * self.rare[*x as usize].powi(2);
                c.cos += z;
                c.many += 1.0;
                c.best = c.best.max(z.sqrt());
            }
        }
        c.cos = if norms > 0.0 { c.cos / norms } else { -1.0 };
        c
    }
    /// A word beside a family from which another word is taken out if it is in it. Also how much is stated of the rest.
    fn beside(&self, w: u32, family: u32, out: Option<u32>) -> (f32, f32) {
        let (mine, bag) = (self.words.of(w), self.families[0].of(family));
        let mut norm = self.families[0].norms[family as usize].powi(2);
        let less = out.map_or(&[][..], |o| self.words.of(o));
        let find = |all: &[(u32, f32)], x: u32| all.binary_search_by_key(&x, |y| y.0).ok().map(|i| all[i].1);
        for (x, l) in less {
            if let Some(all) = find(bag, *x) {
                let r = self.rare[*x as usize].powi(2);
                norm += (value((all - l).min(0.0)).powi(2) - value(all).powi(2)) * r;
            }
        }
        let norm = norm.max(0.0).sqrt();
        let own = self.words.norms[w as usize];
        if norm < 1e-4 || own == 0.0 {
            return (-1.0, norm);
        }
        let dot: f32 = mine.iter().filter_map(|(x, l)| {
            let all = find(bag, *x)? - find(less, *x).unwrap_or(0.0);
            Some(value(*l) * value(all.min(0.0)) * self.rare[*x as usize].powi(2))
        }).sum();
        (dot / (own * norm), norm)
    }
    pub fn turn(&self, s: &mut Side, w: u32) {
        s.w = w;
        for k in 0..2 {
            s.met[k].clear();
            s.named[k].clear();
            self.names_of(k, self.families[k].of(self.of[k][w as usize]), &mut s.named[k]);
        }
    }
    /// Whose words a bag names: the logarithm for each family.
    fn names_of(&self, k: usize, bag: &[(u32, f32)], out: &mut Map<f32>) {
        for (x, l) in bag {
            let w = self.word[*x as usize];
            if w != NONE {
                *out.entry(self.of[k][w as usize] as u64).or_default() += l;
            }
        }
    }
    fn names_one(&self, k: usize, bag: &[(u32, f32)], family: u32) -> f32 {
        value(bag.iter().filter(|(x, _)| Some(self.word[*x as usize]).is_some_and(|w| w != NONE && self.of[k][w as usize] == family)).map(|x| x.1).sum())
    }
    pub fn numbers(&self, s: &mut Side, b: u32) -> [f32; NAMES.len()] {
        let mut out = [-1f32; NAMES.len()];
        if self.is_empty() {
            return out;
        }
        let a = s.w;
        let (mine, theirs) = (self.words.of(a), self.words.of(b));
        let norms = [self.words.norms[a as usize], self.words.norms[b as usize]];
        let one = |bag: &[(u32, f32)], w: u32| bag.iter().find(|x| self.word[x.0 as usize] == w).map_or(0.0, |x| value(x.1));
        let c = self.common(mine, theirs, norms[0] * norms[1]);
        let own = one(mine, b).max(one(theirs, a));
        out[..4].copy_from_slice(&[c.best.max(own), c.best, c.cos, own]);
        let (fa, fb) = (self.of[0][a as usize], self.of[0][b as usize]);
        let same = fa == fb;
        let ((x, nb), (y, na)) = (self.beside(a, fb, same.then_some(a)), self.beside(b, fa, same.then_some(b)));
        out[4] = x.max(y);
        out[5] = if x < 0.0 { y } else if y < 0.0 { x } else { x.min(y) };
        for k in 0..2 {
            let (fa, fb) = (self.of[k][a as usize], self.of[k][b as usize]);
            if fa == fb {
                continue;
            }
            let known = s.met[k].get(&(fb as u64)).copied();
            let (c, own) = known.unwrap_or_else(|| {
                let f = &self.families[k];
                let c = self.common(f.of(fa), f.of(fb), f.norms[fa as usize] * f.norms[fb as usize]);
                let own = s.named[k].get(&(fb as u64)).map_or(0.0, |l| value(*l)).max(self.names_one(k, f.of(fb), fa));
                s.met[k].insert(fb as u64, (c, own));
                (c, own)
            });
            if k == 0 {
                out[6..10].copy_from_slice(&[c.cos, c.best, c.many, own]);
            } else {
                out[10..13].copy_from_slice(&[c.cos, c.best, own]);
            }
        }
        if same {
            out[9] = self.names_one(0, mine, fa).max(self.names_one(0, theirs, fb));
        }
        let wide = &self.families[1].norms;
        out[13..].copy_from_slice(&[norms[0].min(norms[1]), na.min(nb), wide[self.of[1][a as usize] as usize].min(wide[self.of[1][b as usize] as usize])]);
        out
    }
    /// The words of origins that two words, or their families, have in common, the most telling ones first.
    pub fn shared(&self, a: u32, b: u32) -> Vec<(&str, f32)> {
        let bags = [[self.words.of(a), self.words.of(b)], [self.families[0].of(self.of[0][a as usize]), self.families[0].of(self.of[0][b as usize])]];
        let mut out: Vec<(&str, f32)> = Vec::new();
        for [x, y] in bags {
            for (i, l) in x {
                if let Ok(j) = y.binary_search_by_key(i, |z| z.0) {
                    out.push((&self.names[*i as usize], (value(*l) * value(y[j].1)).sqrt() * self.rare[*i as usize]));
                }
            }
        }
        out.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        let mut seen = std::collections::HashSet::new();
        out.retain(|x| seen.insert(x.0));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::related::{family::Words, shared::{joined, Hints, Masks}};

    /// A book of 100 roots with three words each that says "[from …]" and also has rare words that say nothing.
    #[test]
    fn origins_are_found_where_the_book_has_them() {
        let two = |i: usize| format!("{}{}", ["ba", "de", "fi", "go", "lu", "ka", "me", "ni", "po", "tu"][i / 10], ["sar", "ten", "vil", "zom", "bur", "dag", "fek", "hin", "jol", "kup"][i % 10]);
        let mut all: Vec<(String, usize)> = (0..100).flat_map(|i| ["", "al", "ist"].map(|end| (two(i) + end, i))).collect();
        all.sort();
        let of = |w: &str| w.encode_utf16().collect::<Vec<u16>>();
        let mut words = Words::default();
        all.iter().for_each(|w| _ = words.push(&of(&w.0)));
        let mut t = Tongue::new(words, vec![1; all.len()], 1, 1);
        t.masks = Masks::new(all.len(), &[]);
        t.links = joined(all.len(), vec![]);
        t.learn(1);
        let id = |w: &str| t.find(&of(w)).unwrap();
        // The web does not know yet that "…ist" belongs to the others where the root is one of the first five.
        let pairs = (0..100).flat_map(|i| {
            let [a, b, c] = ["", "al", "ist"].map(|end| id(&(two(i) + end)));
            [(a, b), (b, c), (a, c)].into_iter().filter(move |p| i >= 5 || p.1 != c)
        });
        let mut rows = Rows::new(&t, pairs.map(|(a, b)| Rows::pack(a, b, 0.9, Hints(0))).collect(), 10, 1);
        rows.mark(&t, 1);
        let mut book = Reader::default();
        for (n, (w, i)) in all.iter().enumerate() {
            // Every seventh article has the same rare word as another one that has nothing to do with it.
            book.read(n as u32, all.len(), id(w), &format!("{w}, noun [from x{}um] It is a thing like qu{}, or so.", two(99 - i), two(n / 7)));
        }
        let texts = Texts::new(&t, vec![book]);
        assert_eq!((texts.len(), texts.article(0).len()), (300, 17));
        let m = marks(&texts, &t, &rows, 2);
        let best = |w: &str| m.all.iter().find(|x| x.of == id(w)).map(|x| &m.names[x.item as usize][..]);
        let right = all.iter().filter(|(w, i)| best(w) == Some(&format!("x{}um", two(99 - i)))).count();
        assert!(right >= 298, "{right}");
        assert!(m.best > 1.3 * m.chance, "{} {}", m.chance, m.best);
        let close = Families::find(&t, &rows, 0.35, 0.45, 1.0, 1);
        let o = Origins::new(&t, &[m], [&close, &close], 1);
        let mut side = Side::default();
        o.turn(&mut side, id("basar"));
        let (kin, other, same) = (o.numbers(&mut side, id("basarist")), o.numbers(&mut side, id("batenist")), o.numbers(&mut side, id("basaral")));
        let at = |n: &str| NAMES.iter().position(|x| *x == n).unwrap();
        // The families are two still, and have their origin in common.
        assert!(kin[at("ocos")] > 0.8 && kin[at("offcos")] > 0.8 && kin[at("owfmin")] > 0.8, "{kin:?}");
        assert!(other[at("ocos")] < 0.1 && other[at("offcos")] < 0.1 && other[at("ofsmin")] > 0.2, "{other:?}");
        // Of the same family: with what the others say.
        assert!(same[at("offcos")] == -1.0 && same[at("ocos")] > 0.8 && same[at("owfmin")] > 0.8, "{same:?}");
        assert_eq!(o.shared(id("basar"), id("basarist"))[0].0, format!("x{}um", two(99)));
        assert!(o.shared(id("basar"), id("batenist")).is_empty());
    }
}
