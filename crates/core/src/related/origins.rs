//! What articles say of where words come from.
//!
//! "Préface" and "face" look alike and even mean things that could go together, and no list of translations tells them apart. Linguists
//! look at the origins: the one is Latin praefatio, the other facies. Many dictionaries state these, but each in a way of its own:
//! "étymologie", "[L. …]", "herkunft:", "from". So that is learned here from the book itself, without a word about any language: a rare word
//! that stands in the articles of two headwords is worth as much there as the headwords mostly look like relatives where the signs around it
//! are the same. A model of these signs is taught with the letters of the headwords alone, and then says of each word of each article how
//! likely another article with it is one of a relative.
//!
//! That needs nothing but the book, so each dictionary has a file of its own with what it states, made once.
//!
//! ```text
//! magic | f32 how often a word that two articles share is one of look-alikes, f32 how much better the best marks are | u32: headwords,
//!         bytes of the first ones
//! table: u32 (place of the first headword, place of the block) | first headwords
//! blocks of 32 headwords, packed: lines of a headword, a tab, and its marks: a sign for the rate, the word, a space
//! ```
//!
//! Derived words mostly have no origin stated, their families do. So words are compared with words, words with families, and families with
//! families.

use super::{
    families::Families,
    family::{mix, Map},
    shared::{coded, fill, lists, put_var, share, var, Tongue},
};
use crate::{bad, io::read_vec, Result, Source};
use flate2::{read::DeflateDecoder, write::DeflateEncoder, Compression};
use std::{
    collections::HashMap,
    io::{Read, Write},
};

const NONE: u32 = u32::MAX;
/// Rare is what no more articles have than so many.
const RARE: u32 = 64;
/// Items on each side of a place that are its signs.
const SIDE: usize = 12;
const BITS: u32 = 20;
/// Of a longer article only the beginning and the end are read: that is where origins stand.
const LONG: usize = 6000;
/// All articles of a dictionary together have no more items than that, or few more.
const ALL: usize = 60_000_000;
/// So many words of an article are kept, and so many more that no other article of the book has.
const KEPT: [usize; 2] = [16, 6];
/// Words that say less are not kept, nor those that say hardly more than others do in the same book, up to the second limit.
const LEAST: [f32; 2] = [0.1, 0.3];
/// With fewer articles there is nothing to learn from.
const FEW: usize = 200;

/// Texts by their numbers, in the order in which they came.
#[derive(Default)]
pub struct Names {
    text: String,
    ends: Vec<u32>,
    /// Their numbers at places that the letters tell.
    table: Vec<u32>,
}
impl Names {
    pub fn len(&self) -> usize {
        self.ends.len()
    }
    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }
    pub fn get(&self, i: u32) -> &str {
        let from = if i == 0 { 0 } else { self.ends[i as usize - 1] as usize };
        &self.text[from..self.ends[i as usize] as usize]
    }
    /// Where a text is in the table, or would be.
    fn place(&self, name: &str) -> usize {
        let last = self.table.len() - 1;
        let hash = name.as_bytes().chunks(8).fold(name.len() as u64, |h, c| {
            let mut x = [0; 8];
            x[..c.len()].copy_from_slice(c);
            mix(h ^ u64::from_le_bytes(x))
        });
        let mut at = hash as usize & last;
        while self.table[at] != NONE && self.get(self.table[at]) != name {
            at = (at + 1) & last;
        }
        at
    }
    pub fn find(&self, name: &str) -> Option<u32> {
        (!self.is_empty()).then(|| self.table[self.place(name)]).filter(|i| *i != NONE)
    }
    pub fn id(&mut self, name: &str) -> u32 {
        if (self.len() + 1) * 2 > self.table.len() {
            self.table = vec![NONE; (self.table.len() * 2).max(1024)];
            for i in 0..self.len() as u32 {
                let at = self.place(self.get(i));
                self.table[at] = i;
            }
        }
        let at = self.place(name);
        if self.table[at] == NONE {
            self.table[at] = self.len() as u32;
            self.text += name;
            self.ends.push(self.text.len() as u32);
        }
        self.table[at]
    }
}

fn is_letter(c: char) -> bool {
    crate::fold::is_word(c) || unicode_normalization::char::is_combining_mark(c)
}

/// An article: its place among all, its headword, where its items begin and how many they are.
#[derive(Clone, Copy)]
struct Card {
    n: u32,
    head: u32,
    from: usize,
    many: u32,
}
/// Reads articles for [`Texts`].
#[derive(Default)]
pub struct Reader {
    heads: Names,
    names: Names,
    cards: Vec<Card>,
    /// The numbers of the items, the usual ones in one byte.
    items: Vec<u8>,
    /// Words as they are written: most come again and again.
    raw: HashMap<Box<str>, u32>,
}
impl Reader {
    /// `n`: the place among all articles, `long`: how many items of it are read, `head`: the folded headword, `text`: plain text.
    pub fn read(&mut self, n: u32, long: usize, head: &str, text: &str) {
        /// So many ways to write words are remembered.
        const WAYS: usize = 1 << 16;
        /// An item with the space behind it has more bytes than that in most languages.
        const BYTES: usize = 3;
        if self.raw.len() > WAYS {
            self.raw.clear();
        }
        let (from, half) = (self.items.len(), long * BYTES / 2);
        let many = if text.len() <= 2 * half {
            self.part(text, long)
        } else {
            let cut = |at: usize| (at..=text.len()).find(|i| text.is_char_boundary(*i)).unwrap_or(text.len());
            self.part(&text[..cut(half)], long) + self.part("\u{2026}", 1) + self.part(&text[cut(text.len() - half)..], long)
        };
        let head = self.heads.id(head);
        self.cards.push(Card { n, head, from, many: many as u32 });
    }
    /// Puts down the items of a text, and answers how many there are.
    fn part(&mut self, mut rest: &str, long: usize) -> usize {
        let mut many = 0;
        while let Some(c) = rest.chars().next().filter(|_| many < long) {
            let end = if is_letter(c) { rest.find(|c| !is_letter(c)).unwrap_or(rest.len()) } else { c.len_utf8() };
            let (raw, more) = rest.split_at(end);
            rest = more;
            let id = match self.raw.get(raw) {
                Some(id) => *id,
                None => {
                    let item = if is_letter(c) { crate::fold_marks(raw).replace('ß', "ss") } else if c == '\n' { "\u{b6}".into() } else { c.to_string() };
                    let item = item.trim();
                    let id = if item.is_empty() { NONE } else { self.names.id(item) };
                    self.raw.insert(raw.into(), id);
                    id
                }
            };
            if id != NONE {
                put_var(&mut self.items, id);
                many += 1;
            }
        }
        many
    }
    pub fn items(&self) -> usize {
        self.cards.iter().map(|c| c.many as usize).sum()
    }
}
/// How many items of each article are read, when so many articles are left and so many items were read of others.
pub fn long(left: usize, items: usize) -> usize {
    // Few articles are that long.
    (ALL.saturating_sub(items) / left.max(1) * 4).clamp(100, LONG)
}

/// What a different item is.
#[derive(Clone, Copy, Default)]
struct Item {
    /// Its number among the headwords.
    head: u32,
    letters: u8,
    digit: bool,
}
/// The articles of a dictionary as folded words and signs.
#[derive(Default)]
pub struct Texts {
    heads: Names,
    names: Names,
    all: Vec<Item>,
    /// In the order of the book, with the part that each is in.
    cards: Vec<(Card, u32)>,
    /// What each reader has: the numbers of its items here, and its articles.
    parts: Vec<(Vec<u32>, Vec<u8>)>,
}
impl Texts {
    pub fn new(readers: Vec<Reader>) -> Texts {
        let mut t = Texts::default();
        for (i, r) in readers.into_iter().enumerate() {
            // The first one's numbers stay.
            let join = |all: &mut Names, new: Names| -> Vec<u32> {
                if all.is_empty() {
                    let n = new.len() as u32;
                    *all = new;
                    return (0..n).collect();
                }
                (0..new.len() as u32).map(|i| all.id(new.get(i))).collect()
            };
            let (heads, names) = (join(&mut t.heads, r.heads), join(&mut t.names, r.names));
            t.cards.extend(r.cards.into_iter().map(|c| (Card { head: heads[c.head as usize], ..c }, i as u32)));
            t.parts.push((names, r.items));
        }
        t.cards.sort_unstable_by_key(|c| c.0.n);
        // How a word sounds is written with letters that words are not written with, and nobody else has it.
        let sounds = '\u{250}'..='\u{2ff}';
        let mut own: Map<u32> = Map::default();
        (0..t.heads.len() as u32).for_each(|i| t.heads.get(i).chars().filter(|c| sounds.contains(c)).for_each(|c| *own.entry(c as u64).or_default() += 1));
        own.retain(|_, n| *n as usize * 1000 >= t.heads.len());
        let sound = |c: char| sounds.contains(&c) && !own.contains_key(&(c as u64));
        t.all = (0..t.names.len() as u32).map(|i| {
            let name = t.names.get(i);
            let letters = if name.starts_with(char::is_alphabetic) && !name.contains(|c: char| c.is_whitespace() || sound(c)) { name.chars().count().min(200) as u8 } else { 0 };
            let head = if letters > 0 { t.heads.find(name) } else { None };
            Item { head: head.unwrap_or(NONE), letters, digit: name.starts_with(|c: char| c.is_ascii_digit()) }
        }).collect();
        t
    }
    pub fn len(&self) -> usize {
        self.cards.len()
    }
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }
    pub fn items(&self) -> usize {
        self.cards.iter().map(|c| c.0.many as usize).sum()
    }
    fn head(&self, i: usize) -> &str {
        self.heads.get(self.cards[i].0.head)
    }
    /// The items of an article.
    fn article(&self, i: usize) -> impl Iterator<Item = u32> + '_ {
        let (c, part) = self.cards[i];
        let (ids, bytes) = &self.parts[part as usize];
        let mut rest = &bytes[c.from..];
        (0..c.many).map_while(move |_| var(&mut rest)).map(|x| ids[x as usize])
    }
}

/// How many items stand for a sign by itself, further ones are only of a kind.
struct Signs<'a> {
    texts: &'a Texts,
    /// How many articles have an item, and how often all have it.
    has: Vec<u32>,
    often: Vec<u32>,
    least: u32,
}
impl Signs<'_> {
    fn new(texts: &Texts) -> Signs<'_> {
        let n = texts.all.len();
        let (mut has, mut often, mut last) = (vec![0u32; n], vec![0u32; n], vec![NONE; n]);
        for i in 0..texts.len() {
            for t in texts.article(i) {
                let t = t as usize;
                often[t] += 1;
                if last[t] != i as u32 {
                    last[t] = i as u32;
                    has[t] += 1;
                }
            }
        }
        Signs { texts, has, often, least: (texts.len() / 500).clamp(20, 100) as u32 }
    }
    fn is_head(&self, item: u32) -> bool {
        self.texts.all[item as usize].head != NONE
    }
    /// Whether an item can be a word of an origin.
    fn good(&self, item: u32) -> bool {
        self.texts.all[item as usize].letters >= 3 && (self.has[item as usize] <= RARE || self.is_head(item))
    }
    fn kind(&self, item: u32, head: &str) -> u64 {
        let i = item as usize;
        let x = &self.texts.all[i];
        if self.often[i] >= self.least {
            item as u64 + 1000
        } else if x.letters == 0 {
            if x.digit { 1 } else { 2 }
        } else if self.texts.names.get(item).chars().zip(head.chars()).take_while(|(a, b)| a == b).take(4).count() == 4 {
            3
        } else if self.is_head(item) {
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
        add(10, (self.has[i] as f32 + 1.0).log2().min(12.0) as u64, self.is_head(item) as u64 + 2 * (self.often[i] >= self.least) as u64);
        let (left, step) = (m - 1 - p, |n: usize, a: usize, b: usize| (n >= a) as u64 + (n >= b) as u64);
        add(11, step(left, 12, 40), step(p, 6, 20));
        add(13, 0, 0);
        add(14, self.texts.all[i].letters.min(12) as u64, 0);
    }
}

/// A word that the article of another one has: how likely further words with it there are relatives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    /// The headword.
    pub of: u32,
    pub item: u32,
    pub rate: f32,
}
/// What a dictionary states.
#[derive(Default)]
pub struct Marks {
    pub heads: Names,
    /// The words that marks speak of.
    pub names: Names,
    /// Those of each headword together, the best ones first.
    pub all: Vec<Mark>,
    /// How often a word that two articles share is one of look-alikes, and how much better the marks are than that: the mean of the best
    /// one of each article.
    pub chance: f32,
    pub best: f32,
}

/// How much two words look like relatives by their letters alone: the more so the fewer headwords begin or end as they both do. "Über…" and
/// "…ation" say nothing, "heart…" does. That is wrong often enough, but as often with some signs as with others.
struct Alike {
    /// How many headwords begin and how many end in a way, at places that the letters tell.
    starts: Vec<u32>,
    ends: Vec<u32>,
    all: f32,
}
impl Alike {
    /// So many bytes at each end are looked at.
    const LONG: usize = 10;
    /// What this many bits say is nothing, and with so many more it is enough.
    const LESS: f32 = 7.0;
    const MORE: f32 = 3.0;

    fn new(heads: &Names) -> Alike {
        let slots = (heads.len() * 8).next_power_of_two().clamp(1 << 15, 1 << 23);
        let mut new = Alike { starts: vec![0; slots], ends: vec![0; slots], all: heads.len().max(2000) as f32 };
        for name in (0..heads.len() as u32).map(|i| heads.get(i).as_bytes()) {
            let add = |at: &mut Vec<u32>, bytes: &mut dyn Iterator<Item = &u8>| _ = bytes.take(Alike::LONG).fold(0, |h, b| {
                let h = Alike::step(h, *b);
                at[Alike::slot(h, slots)] += 1;
                h
            });
            add(&mut new.starts, &mut name.iter());
            add(&mut new.ends, &mut name.iter().rev());
        }
        new
    }
    fn step(hash: u64, b: u8) -> u64 {
        (hash ^ (b as u64 + 1)).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(23)
    }
    fn slot(hash: u64, slots: usize) -> usize {
        (hash.wrapping_mul(0xD6E8_FEB8_6659_FD93) >> 32) as usize & (slots - 1)
    }
    fn of(&self, a: &str, b: &str) -> f32 {
        let common = |a: &mut dyn Iterator<Item = &u8>, b: &mut dyn Iterator<Item = &u8>| a.zip(b).take(Alike::LONG).take_while(|(x, y)| x == y).fold(0, |h, (x, _)| Alike::step(h, *x));
        let many = |of: &[u32], h: u64| if h == 0 { self.all } else { (of[Alike::slot(h, of.len())] as f32).max(2.0) };
        let (a, b) = (a.as_bytes(), b.as_bytes());
        let least = many(&self.starts, common(&mut a.iter(), &mut b.iter())).min(many(&self.ends, common(&mut a.iter().rev(), &mut b.iter().rev())));
        (((self.all / least).log2() - Alike::LESS) / Alike::MORE).clamp(0.0, 1.0)
    }
}

pub fn marks(texts: &Texts, threads: usize) -> Marks {
    let n = texts.len();
    if n < FEW {
        return Marks::default();
    }
    let (signs, alike) = (Signs::new(texts), Alike::new(&texts.heads));
    let items = texts.all.len();
    // Which articles have a rare item.
    let mut at = vec![0u32; items + 1];
    let rare = |i: u32| texts.all[i as usize].letters >= 3 && signs.has[i as usize] <= RARE;
    (0..items).filter(|i| rare(*i as u32)).for_each(|i| at[i + 1] = signs.has[i]);
    (0..items).for_each(|i| at[i + 1] += at[i]);
    let (mut next, mut last, mut of) = (at.clone(), vec![NONE; items], vec![0u32; at[items] as usize]);
    for i in 0..n {
        for x in texts.article(i).filter(|x| rare(*x)) {
            let x = x as usize;
            if last[x] != i as u32 {
                last[x] = i as u32;
                of[next[x] as usize] = i as u32;
                next[x] += 1;
            }
        }
    }
    drop((next, last));
    // Teaching.
    let (mut w, mut g) = (vec![0f32; 1 << BITS], vec![1e-3f32; 1 << BITS]);
    let (mut sum, mut many) = (0f64, 0f64);
    let (mut article, mut kinds, mut x, mut dice, mut places) = (Vec::new(), Vec::new(), Vec::new(), 88_172_645_463_325_252u64, 0usize);
    for i in 0..(2 * n).min(120_000) {
        if places > 24_000_000 {
            break;
        }
        let i = (mix(i as u64 * 77 + 5) % n as u64) as usize;
        let (h, name) = (texts.cards[i].0.head, texts.head(i));
        article.clear();
        article.extend(texts.article(i));
        kinds.clear();
        kinds.extend(article.iter().map(|x| signs.kind(*x, name)));
        places += article.len();
        for (p, item) in article.iter().copied().enumerate() {
            let k = &texts.all[item as usize];
            if !signs.good(item) || k.head == h || name.contains(texts.names.get(item)) {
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
            // How many of the headwords that share it look alike.
            let (mut y, mut m) = (0f32, 0f32);
            for q in &of[at[item as usize] as usize..at[item as usize + 1] as usize] {
                if texts.cards[*q as usize].0.head != h {
                    y += alike.of(name, texts.head(*q as usize));
                    m += 1.0;
                }
            }
            if k.head != NONE {
                y += 2.0 * alike.of(name, texts.names.get(item));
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
    }
    drop((g, of));
    let chance = (sum / many.max(1.0)) as f32;
    // What each article states.
    let least = (2.0 * chance / (1.0 + chance)).clamp(LEAST[0], LEAST[1]);
    let mut order: Vec<u32> = (0..n as u32).collect();
    order.sort_unstable_by(|a, b| texts.head(*a as usize).cmp(texts.head(*b as usize)).then(a.cmp(b)));
    let cards: Vec<&[u32]> = order.chunk_by(|a, b| texts.cards[*a as usize].0.head == texts.cards[*b as usize].0.head).collect();
    type Own = (Vec<(u32, u32, f32)>, Vec<u32>, Vec<u64>, Vec<u32>, Map<f32>, f64);
    let parts = share(threads, cards.len(), 256, || -> Own { Default::default() }, |(out, article, kinds, x, mine, best), c| {
        let (h, name) = (texts.cards[cards[c][0] as usize].0.head, texts.head(cards[c][0] as usize));
        mine.clear();
        for i in cards[c] {
            article.clear();
            article.extend(texts.article(*i as usize));
            kinds.clear();
            kinds.extend(article.iter().map(|x| signs.kind(*x, name)));
            for (p, item) in article.iter().copied().enumerate() {
                if !signs.good(item) || texts.all[item as usize].head == h {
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
        let mut all: Vec<(u32, u32, f32)> = mine.iter().map(|(item, rate)| (c as u32, *item as u32, *rate)).collect();
        all.sort_unstable_by(|a, b| b.2.total_cmp(&a.2).then(a.1.cmp(&b.1)));
        *best += all.first().map_or(0.0, |m| m.2 as f64);
        let mut left = KEPT;
        all.retain(|(_, item, _)| {
            let left = &mut left[(signs.has[*item as usize] < 2 && !signs.is_head(*item)) as usize];
            let there = *left > 0;
            *left -= there as usize;
            there
        });
        out.extend(all);
    });
    let mut out = Marks { chance, best: (parts.iter().map(|p| p.5).sum::<f64>() / cards.len().max(1) as f64) as f32, ..Marks::default() };
    let mut all: Vec<(u32, u32, f32)> = parts.into_iter().flat_map(|p| p.0).collect();
    // By headwords in their order. Those of each one stay as they are.
    all.sort_by_key(|m| m.0);
    out.all = all.into_iter().map(|(c, item, rate)| Mark { of: out.heads.id(texts.head(cards[c as usize][0] as usize)), item: out.names.id(texts.names.get(item)), rate }).collect();
    out
}
fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

const MAGIC: &[u8; 8] = b"DICTFRO1";
const HEAD: u64 = 24;
/// Headwords in a block.
const BLOCK: usize = 32;
/// Rates are kept in so many steps, as signs from this one on.
const STEPS: f32 = 63.0;
const FROM: u8 = b'0';
impl Marks {
    /// These and others of the same dictionary.
    pub fn with(&self, more: &Marks) -> Marks {
        let mut all: std::collections::BTreeMap<&str, Vec<(&str, f32)>> = Default::default();
        for m in [more, self] {
            m.all.iter().for_each(|x| all.entry(m.heads.get(x.of)).or_default().push((m.names.get(x.item), x.rate)));
        }
        let mut out = Marks { chance: self.chance, best: self.best.max(more.best), ..Marks::default() };
        for (head, items) in all {
            let of = out.heads.id(head);
            for (i, (name, rate)) in items.iter().enumerate() {
                if !items[..i].iter().any(|x| x.0 == *name) {
                    let item = out.names.id(name);
                    out.all.push(Mark { of, item, rate: *rate });
                }
            }
        }
        out
    }
    /// The file of a dictionary.
    pub fn write(&self) -> Vec<u8> {
        let heads: Vec<&[Mark]> = self.all.chunk_by(|a, b| a.of == b.of).collect();
        let (mut table, mut firsts, mut data) = (Vec::<u8>::new(), Vec::<u8>::new(), Vec::<u8>::new());
        for some in heads.chunks(BLOCK) {
            [firsts.len(), data.len()].iter().for_each(|n| table.extend((*n as u32).to_le_bytes()));
            firsts.extend(self.heads.get(some[0][0].of).as_bytes());
            let mut text = String::new();
            for all in some {
                text += self.heads.get(all[0].of);
                text.push('\t');
                for m in *all {
                    text.push((FROM + (m.rate * STEPS).round() as u8) as char);
                    text += self.names.get(m.item);
                    text.push(' ');
                }
                text.push('\n');
            }
            let mut z = DeflateEncoder::new(&mut data, Compression::new(6));
            z.write_all(text.as_bytes()).unwrap();
            z.finish().unwrap();
        }
        let mut out = MAGIC.to_vec();
        [self.chance, self.best].iter().for_each(|x| out.extend(x.to_le_bytes()));
        [heads.len(), firsts.len()].iter().for_each(|n| out.extend((*n as u32).to_le_bytes()));
        out.extend(table);
        out.extend(firsts);
        out.extend(data);
        out
    }
}
/// Such a file.
pub struct Stated {
    src: Source,
    table: Vec<(u32, u32)>,
    firsts: Vec<u8>,
    data: u64,
    pub chance: f32,
    pub best: f32,
}
impl Stated {
    pub fn open(src: Source) -> Result<Stated> {
        let head = read_vec(&*src, 0, HEAD)?;
        if &head[..8] != MAGIC {
            return bad("what is stated has another version");
        }
        let num = |d: &[u8]| u32::from_le_bytes(d[..4].try_into().unwrap());
        let blocks = (num(&head[16..]) as u64).div_ceil(BLOCK as u64);
        let table = read_vec(&*src, HEAD, blocks * 8)?.chunks_exact(8).map(|c| (num(c), num(&c[4..]))).collect();
        let firsts = read_vec(&*src, HEAD + blocks * 8, num(&head[20..]) as u64)?;
        let data = HEAD + blocks * 8 + firsts.len() as u64;
        Ok(Stated { src, table, firsts, data, chance: f32::from_bits(num(&head[8..])), best: f32::from_bits(num(&head[12..])) })
    }
    fn block(&self, i: usize) -> Option<String> {
        let from = self.data + self.table[i].1 as u64;
        let to = self.table.get(i + 1).map_or(self.src.len(), |t| self.data + t.1 as u64);
        let mut text = String::new();
        DeflateDecoder::new(&read_vec(&*self.src, from, to.checked_sub(from)?).ok()?[..]).read_to_string(&mut text).ok()?;
        Some(text)
    }
    fn marks(line: &str) -> impl Iterator<Item = (&str, f32)> {
        line.split(' ').filter_map(|m| Some((m.get(1..)?, (m.as_bytes()[0].checked_sub(FROM)?) as f32 / STEPS)))
    }
    pub fn lists_forms(&self) -> bool {
        self.chance >= FORMS
    }
    /// What the article of a folded word states: words of its origin, and how likely others with these are relatives. The best first.
    pub fn of(&self, word: &str) -> Vec<(String, f32)> {
        let first = |i: usize| &self.firsts[self.table[i].0 as usize..self.table.get(i + 1).map_or(self.firsts.len(), |t| t.0 as usize)];
        let (mut from, mut to) = (0, self.table.len());
        while from < to {
            let mid = (from + to) / 2;
            if first(mid) <= word.as_bytes() { from = mid + 1 } else { to = mid }
        }
        let text = from.checked_sub(1).and_then(|b| self.block(b)).unwrap_or_default();
        let line = text.lines().find_map(|l| l.split_once('\t').filter(|l| l.0 == word));
        line.into_iter().flat_map(|l| Stated::marks(l.1)).map(|(name, rate)| (name.to_string(), rate)).collect()
    }
    /// How a text writes these words, or as they are where it does not have them.
    pub fn written(text: &str, words: &[String]) -> Vec<String> {
        let mut out: Vec<Option<&str>> = vec![None; words.len()];
        for raw in text.split(|c| !is_letter(c)).filter(|w| !w.is_empty()) {
            let word = crate::fold_marks(raw).replace('ß', "ss");
            if let Some(i) = words.iter().position(|w| *w == word).filter(|i| out[*i].is_none()) {
                out[i] = Some(raw);
            }
        }
        out.into_iter().zip(words).map(|(o, w)| o.unwrap_or(w).to_string()).collect()
    }
    /// Everything that it states.
    fn each(&self, mut f: impl FnMut(&str, &str, f32)) {
        for text in (0..self.table.len()).filter_map(|i| self.block(i)) {
            text.lines().filter_map(|l| l.split_once('\t')).for_each(|(head, marks)| Stated::marks(marks).for_each(|(name, rate)| f(head, name, rate)));
        }
    }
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
    fn len(&self) -> usize {
        self.at.len() - 1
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

/// Where the words that two articles share mostly go with look-alikes, whatever stands around them, the book lists forms, and two words may
/// have one in common by accident: "лечу" is one of "лететь" (to fly) and of "лечить" (to heal). Etymological dictionaries have 0.2 at most.
const FORMS: f32 = 0.25;
/// Whether a word is most likely a form of the headword.
fn begins_like(head: &str, name: &str) -> bool {
    let same = head.chars().zip(name.chars()).take_while(|(a, b)| a == b).count();
    same >= 3 && same * 10 >= 6 * head.chars().count().min(name.chars().count())
}

/// What all dictionaries of a language state, before it is laid on families. A word that begins like its headword and stands in no other
/// article of the book is a form of it rather than its origin.
#[derive(Default)]
pub struct Told {
    names: Names,
    /// Words of the language with the items that are stated of them.
    all: Vec<(u32, u32, f32)>,
    /// So many of them are one for each word and item already.
    tidy: usize,
    /// How many dictionaries that was.
    books: u32,
}
impl Told {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
    /// The signs of Chinese that are stated of words, see [`super::signs`]: nothing else has one letter.
    pub fn signs(&self) -> Vec<(u32, char)> {
        let of: Vec<Option<char>> = (0..self.names.len() as u32).map(|i| self.names.get(i).chars().next().filter(|c| c.len_utf8() == self.names.get(i).len())).collect();
        self.all.iter().filter_map(|x| Some((x.0, of[x.1 as usize]?))).collect()
    }
    /// `letters`: a headword as the web of the language has it.
    pub fn add(&mut self, t: &Tongue, s: &Stated, letters: impl Fn(&str) -> Vec<u16>) {
        if s.lists_forms() {
            return;
        }
        let before = self.all.len();
        let mut last = (String::new(), None);
        // How many articles of the book have it, and what is stated of words of the language.
        let mut many: HashMap<u32, u32> = HashMap::new();
        let mut all = Vec::new();
        s.each(|head, name, rate| {
            if last.0 != head {
                last = (head.to_string(), t.find(&letters(head)));
            }
            let item = self.names.id(name);
            *many.entry(item).or_default() += 1;
            if let Some(w) = last.1 {
                all.push((w, item, (1.0 - rate.min(0.98)).ln(), begins_like(head, name)));
            }
        });
        // What begins like its headword and is said of it alone is a form of it and no source.
        let kept = |x: &(u32, u32, f32, bool)| !x.3 || many[&x.1] > 1;
        self.all.extend(all.iter().filter(|x| kept(x)).map(|x| (x.0, x.1, x.2)));
        self.books += (self.all.len() > before) as u32;
        if self.all.len() > 2 * self.tidy + (1 << 20) {
            self.tidy();
        }
    }
    fn tidy(&mut self) {
        self.all.sort_unstable_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(a.2.total_cmp(&b.2)));
        self.all.dedup_by(|b, a| {
            let same = (a.0, a.1) == (b.0, b.1);
            if same {
                a.2 += b.2;
            }
            same
        });
        self.tidy = self.all.len();
    }
}

/// What trees get that weigh origins: the logarithm of the odds that two words had before, and [`NAMES`].
pub fn beside(odds: f32, x: &[f32]) -> [f32; 1 + NAMES.len()] {
    let mut out = [odds; 1 + NAMES.len()];
    out[1..].copy_from_slice(x);
    out
}
pub const NAMES: [&str; 18] = [
    "owner", "obest", "ocos", "oown", "owfmax", "owfmin", "offcos", "offbest", "offmany", "offown", "owidecos", "owidebest", "owideown", "osmin", "ofsmin", "owsmin", "offlike", "obooks",
];
/// Those of them that say something of two families.
pub const FAMILIES: [&str; 10] = ["offcos", "offbest", "offmany", "offown", "owidecos", "owidebest", "owideown", "ofsmin", "owsmin", "offlike"];
/// Members of a family that are asked, at most.
pub const ASKED: usize = 400;

/// What all dictionaries of a language state about its words and their families.
pub struct Origins {
    words: Bags,
    /// Close families and wide ones.
    of: [Vec<u32>; 2],
    families: [Bags; 2],
    /// Of close families also how the words of their origins begin and end.
    ends: Bags,
    /// How rare each item is among families, and its word in the language.
    rare: Vec<f32>,
    word: Vec<u32>,
    names: Names,
    /// How many dictionaries state something: one alone may be wrong, and so may all that comes of it.
    pub books: f32,
}
/// What two bags have in common.
#[derive(Clone, Copy, Default)]
struct Common {
    cos: f32,
    best: f32,
    many: f32,
}
/// How the best words of the origins of each family begin and end, as far as hardly any other word does: "inhibere" and "prohibere" are two
/// words, but most likely of one root.
fn ends(names: &Names, rare: &[f32], of: &Bags, threads: usize) -> Bags {
    /// So many words of each.
    const BEST: usize = 8;
    /// How many bits a beginning tells at least, and how much it is worth.
    const TELL: [(f32, f32); 2] = [(8.0, 0.6), (11.0, 1.0)];
    let alike = Alike::new(names);
    // The shortest beginning that says enough is the same for all words that have more in common.
    let keys: Vec<[u32; 4]> = fill(threads, names.len(), |i| {
        let mut out = [NONE; 4];
        for (side, many) in [&alike.starts, &alike.ends].into_iter().enumerate() {
            let bytes = names.get(i as u32).as_bytes();
            let (mut h, mut level) = (0u64, 0);
            for n in 0..bytes.len().min(Alike::LONG) {
                h = Alike::step(h, bytes[if side == 0 { n } else { bytes.len() - 1 - n }]);
                let bits = (alike.all / (many[Alike::slot(h, many.len())] as f32).max(1.0)).log2();
                while level < 2 && bits >= TELL[level].0 {
                    out[2 * side + level] = (h >> 34) as u32 * 2 + side as u32;
                    level += 1;
                }
            }
        }
        out
    });
    let (at, all) = lists(threads, of.len(), Default::default, |(best, own): &mut (Vec<(f32, u32)>, Vec<(u32, f32)>), i, out| {
        best.clear();
        best.extend(of.of(i as u32).iter().map(|(x, l)| (value(*l) * rare[*x as usize], *x)));
        best.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        for (v, x) in best.iter().take(BEST) {
            own.extend(keys[*x as usize].iter().enumerate().filter(|(_, k)| **k != NONE).map(|(j, k)| (*k, v * TELL[j % 2].1)));
        }
        own.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
        own.dedup_by_key(|x| x.0);
        out.append(own);
    });
    Bags { at, all, norms: vec![] }
}
/// How much alike the best words of two such lists are.
fn alike(a: &[(u32, f32)], b: &[(u32, f32)]) -> f32 {
    let (mut i, mut j, mut best) = (0, 0, 0f32);
    while i < a.len() && j < b.len() {
        match a[i].0.cmp(&b[j].0) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            _ => {
                best = best.max(a[i].1 * b[j].1);
                (i, j) = (i + 1, j + 1);
            }
        }
    }
    best.sqrt()
}
/// The word that others are laid beside.
#[derive(Default)]
pub struct Side {
    w: u32,
    /// By the family of the other word: what the two families have in common, how much each names words of the other, and how much alike the
    /// words of their origins are.
    met: [Map<(Common, f32, f32)>; 2],
    /// How much the families of the word name words of others.
    named: [Map<f32>; 2],
}
impl Origins {
    pub fn new(t: &Tongue, mut told: Told, families: [&Families; 2], threads: usize) -> Origins {
        told.tidy();
        let Told { names, all, books, .. } = told;
        let n = t.words.len();
        let mut words = Bags { at: vec![0; n + 1], all: Vec::with_capacity(all.len()), norms: vec![] };
        for (w, item, log) in all {
            words.at[w as usize + 1] += 1;
            words.all.push((item, log));
        }
        (0..n).for_each(|i| words.at[i + 1] += words.at[i]);
        let pool = |f: &Families| {
            let (at, all) = lists(threads, f.len(), Vec::new, |own: &mut Vec<(u32, f32)>, i, out| {
                own.clear();
                own.extend(f.words(i as u32).iter().take(ASKED).flat_map(|w| words.of(*w)));
                tidy(own);
                out.append(own);
            });
            Bags { at, all, norms: vec![] }
        };
        let mut pools = families.map(pool);
        let mut many = vec![0u32; names.len()];
        pools[0].all.iter().for_each(|x| many[x.0 as usize] += 1);
        let top = (1.0 + families[0].len() as f32).ln();
        let rare: Vec<f32> = many.iter().map(|n| (((1.0 + families[0].len() as f32) / (1.0 + *n as f32)).ln() / top).max(0.0)).collect();
        for b in pools.iter_mut().chain([&mut words]) {
            b.norms = fill(threads, b.len(), |i| b.of(i as u32).iter().map(|(x, l)| (value(*l) * rare[*x as usize]).powi(2)).sum::<f32>().sqrt());
        }
        let word = fill(threads, names.len(), |i| t.find(&coded(names.get(i as u32)).collect::<Vec<_>>()).unwrap_or(NONE));
        let [a, b] = pools;
        let ends = ends(&names, &rare, &a, threads);
        Origins { words, of: families.map(|f| f.of.clone()), families: [a, b], ends, rare, word, names, books: books as f32 }
    }
    /// Whether anything is stated at all.
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
    /// Whether something is stated of the family of a word.
    pub fn knows(&self, w: u32) -> bool {
        self.stated(w)[0] > 0.0
    }
    /// How much is stated of the close family of a word, and of the wide one.
    pub fn stated(&self, w: u32) -> [f32; 2] {
        [0, 1].map(|k| self.families[k].norms[self.of[k][w as usize] as usize])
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
        let of = self.of_families(s, b);
        out[6..13].copy_from_slice(&of[..7]);
        if same {
            out[9] = self.names_one(0, mine, fa).max(self.names_one(0, theirs, fb));
        }
        out[13..].copy_from_slice(&[norms[0].min(norms[1]), na.min(nb), of[8], of[9], self.books]);
        out
    }
    /// What the families of two words have in common, and how much is stated of them at least, by [`FAMILIES`].
    pub fn of_families(&self, s: &mut Side, b: u32) -> [f32; FAMILIES.len()] {
        let mut out = [-1f32; FAMILIES.len()];
        for k in 0..2 {
            let (fa, fb) = (self.of[k][s.w as usize], self.of[k][b as usize]);
            let f = &self.families[k];
            out[7 + k] = f.norms[fa as usize].min(f.norms[fb as usize]);
            if fa == fb {
                continue;
            }
            let known = s.met[k].get(&(fb as u64)).copied();
            let (c, own, like) = known.unwrap_or_else(|| {
                let c = self.common(f.of(fa), f.of(fb), f.norms[fa as usize] * f.norms[fb as usize]);
                let own = s.named[k].get(&(fb as u64)).map_or(0.0, |l| value(*l)).max(self.names_one(k, f.of(fb), fa));
                let like = if k == 0 { alike(self.ends.of(fa), self.ends.of(fb)) } else { 0.0 };
                s.met[k].insert(fb as u64, (c, own, like));
                (c, own, like)
            });
            if k == 0 {
                out[..4].copy_from_slice(&[c.cos, c.best, c.many, own]);
                out[9] = like;
            } else {
                out[4..7].copy_from_slice(&[c.cos, c.best, own]);
            }
        }
        out
    }
    /// The words of origins that two words, or their families, have in common, the most telling ones first.
    pub fn shared(&self, a: u32, b: u32) -> Vec<(&str, f32)> {
        let bags = [[self.words.of(a), self.words.of(b)], [self.families[0].of(self.of[0][a as usize]), self.families[0].of(self.of[0][b as usize])]];
        let mut out: Vec<(&str, f32)> = Vec::new();
        for [x, y] in bags {
            for (i, l) in x {
                if let Ok(j) = y.binary_search_by_key(i, |z| z.0) {
                    out.push((self.names.get(*i), (value(*l) * value(y[j].1)).sqrt() * self.rare[*i as usize]));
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
    use crate::related::{family::Words, shared::{joined, Hints, Masks, Rows}};

    /// Two words with one beginning or end that hardly any other has are of one root, whatever stands before or behind it.
    #[test]
    fn origins_that_are_alike() {
        let mut names = Names::default();
        for a in 0..26u8 {
            for b in 0..26u8 {
                for c in ["ab", "in", "ex", "pro", "re", "con", "de", "per"] {
                    names.id(&format!("{c}{}{}{}", (b'a' + a) as char, (b'a' + b) as char, ["mare", "dere"][a as usize % 2]));
                }
            }
        }
        let own = ["inhibere", "prohibere", "includere", "tractatus", "tractare", "inaamare"].map(|w| names.id(w));
        let rare = vec![1.0; names.len()];
        // Each family has one of them that is stated often, the last one another that is not.
        let mut of = Bags { at: vec![0], all: vec![], norms: vec![] };
        for x in own {
            of.all.push((x, 0.1f32.ln()));
            of.at.push(of.all.len() as u32);
        }
        of.all.push((own[0], 0.9f32.ln()));
        of.at[6] += 1;
        let ends = ends(&names, &rare, &of, 1);
        let like = |a: u32, b: u32| (alike(ends.of(a), ends.of(b)) * 10.0).round() / 10.0;
        assert_eq!([like(0, 1), like(1, 0), like(3, 4), like(0, 0)], [0.9; 4]);
        // "In…" and "…mare" say nothing.
        assert_eq!([like(0, 2), like(1, 3), like(2, 5)], [0.0; 3]);
        assert!(like(0, 5) > 0.2 && like(0, 5) < 0.4);
    }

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
        let mut books = [Reader::default(), Reader::default()];
        for (n, (w, i)) in all.iter().enumerate() {
            // Every seventh article has the same rare word as another one that has nothing to do with it.
            books[n % 2].read(n as u32, long(all.len(), 0), w, &format!("{w} |{w}\u{259}|, noun [from x{}um] It is a thing like qu{}, or so.", two(99 - i), two(n / 7)));
        }
        let texts = Texts::new(books.into());
        assert_eq!((texts.len(), texts.article(0).count(), texts.items()), (300, 20, 6000));
        assert!(all.iter().all(|(w, _)| texts.all[texts.names.find(&format!("{w}\u{259}")).unwrap() as usize].letters == 0));
        let m = marks(&texts, 2);
        let best = |w: &str| m.all.iter().find(|x| m.heads.get(x.of) == w).map(|x| m.names.get(x.item));
        let right = all.iter().filter(|(w, i)| best(w) == Some(&format!("x{}um", two(99 - i)))).count();
        assert!(right >= 298, "{right}");
        assert!(m.best > 1.3 * m.chance, "{} {}", m.chance, m.best);
        // Its file says the same.
        let mut s = Stated::open(std::sync::Arc::new(m.write())).unwrap();
        for w in all.iter().map(|x| &x.0[..]).chain(["", "aaa", "basa", "zzz"]) {
            let own: Vec<_> = m.all.iter().filter(|x| m.heads.get(x.of) == w).map(|x| (m.names.get(x.item), x.rate)).collect();
            let kept = s.of(w);
            assert_eq!(kept.len(), own.len(), "{w}");
            kept.iter().zip(own).for_each(|(a, b)| assert!(a.0 == b.0 && (a.1 - b.1).abs() < 0.01, "{w}: {a:?} {b:?}"));
        }
        // So small a book looks like one of forms, which is not asked.
        let mut told = Told::default();
        told.add(&t, &s, |w| coded(w).collect());
        assert!(told.is_empty() && s.lists_forms());
        s.chance = 0.1;
        told.add(&t, &s, |w| coded(w).collect());
        assert_eq!(told.all.len(), m.all.len());
        let close = Families::find(&t, &rows, [0.35, 0.45, 1.0, 0.0], 1);
        let o = Origins::new(&t, told, [&close, &close], 1);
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

    #[test]
    fn forms_are_no_origins() {
        let of = |w: &str| w.encode_utf16().collect::<Vec<u16>>();
        let mut words = super::super::family::Words::default();
        ["leaf", "leave", "sheaf"].iter().for_each(|w| _ = words.push(&of(w)));
        let t = Tongue::new(words, vec![1; 3], 1, 1);
        let mut m = Marks { chance: 0.1, ..Marks::default() };
        for (w, from) in [("leaf", "leafs"), ("leaf", "loub"), ("leaf", "leavum"), ("leave", "leavum"), ("sheaf", "schaub")] {
            m.all.push(Mark { of: m.heads.id(w), item: m.names.id(from), rate: 0.9 });
        }
        let mut told = Told::default();
        told.add(&t, &Stated::open(std::sync::Arc::new(m.write())).unwrap(), |w| coded(w).collect());
        let mut kept: Vec<_> = told.all.iter().map(|x| (t.text(x.0), told.names.get(x.1))).collect();
        kept.sort();
        assert_eq!(kept.iter().map(|x| (&x.0[..], x.1)).collect::<Vec<_>>(), [("leaf", "leavum"), ("leaf", "loub"), ("leave", "leavum"), ("sheaf", "schaub")]);
    }

    #[test]
    fn a_book_that_says_nothing_has_a_file_too() {
        let texts = Texts::new(vec![]);
        let s = Stated::open(std::sync::Arc::new(marks(&texts, 1).write())).unwrap();
        assert!(s.of("word").is_empty());
        s.each(|_, _, _| panic!());
    }

    #[test]
    fn long_articles_are_read_at_both_ends() {
        assert_eq!([long(1000, 0), long(100_000, 0), long(1_000_000, 50_000_000), long(10, ALL + 1)], [LONG, 2400, 100, 100]);
        let mut r = Reader::default();
        r.read(0, 100, "word", &format!("word {}, from Latin verbum.", "и ещё ".repeat(200)));
        let texts = Texts::new(vec![r]);
        let all: Vec<&str> = texts.article(0).map(|i| texts.names.get(i)).collect();
        assert_eq!((&all[..3], &all[all.len() - 6..]), (&["word", "и", "еще"][..], &["еще", ",", "from", "latin", "verbum", "."][..]));
        assert!(all.len() < 100 && all.contains(&"\u{2026}"), "{all:?}");
        let words = ["heorþ", "cor", "strasse"].map(String::from);
        assert_eq!(Stated::written("OE. Heorþ, heart; L. cor, cordis. Straße", &words), ["Heorþ", "cor", "Straße"]);
        assert_eq!(Stated::written("Cor", &words), ["heorþ", "Cor", "strasse"]);
    }

    #[test]
    fn letters_that_few_words_have_say_more() {
        let mut heads = Names::default();
        // 40 words begin with "über" and 60 end in "ung".
        let part = |i: usize| ["ba", "de", "fi", "go", "lu", "ka", "me", "ni", "po", "tu"][i % 10].to_string() + ["sar", "ten", "vil", "zom", "bur", "dag"][i / 10];
        (0..40).for_each(|i| _ = heads.id(&format!("über{}", part(i))));
        (0..60).for_each(|i| _ = heads.id(&(part(i) + "ung")));
        ["heart", "hearty", "hearth", "ziehen", "beziehen", "сердце", "сердечный", "а"].iter().for_each(|w| _ = heads.id(w));
        let alike = Alike::new(&heads);
        for (a, b, more, less) in [
            ("heart", "hearty", 0.7, 1.0), ("ziehen", "beziehen", 0.7, 1.0), ("сердце", "сердечный", 0.7, 1.0), ("überbasar", "überdeten", 0.0, 0.0), ("basarung", "detenung", 0.0, 0.0), ("а", "heart", 0.0, 0.0),
        ] {
            let much = alike.of(a, b);
            assert!((more..=less).contains(&much) && alike.of(b, a) == much, "{a} {b}: {much}");
        }
    }
}
