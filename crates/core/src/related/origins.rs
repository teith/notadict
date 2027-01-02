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
//! magic | f32 how often a word that two articles share is one of look-alikes, f32 how much better the best marks are | u32: whether only
//!         words of its own language are taken for origins, headwords, bytes of the first ones, bytes of the kinds of places
//! table: u32 (place of the first headword, place of the block) | first headwords | kinds of places, a line for each
//! blocks of 32 headwords, packed: lines of a headword, a tab, and its marks: a sign for the rate, one for the kind of place, the word, a space
//! ```
//!
//! An article names words for other reasons too: "foie" has "hom. foi" in it, and that is the very opposite of an origin. These look alike, so the model takes
//! the signs of such places for good ones. What the first look at the whole language has found tells them apart, see [`Stated::places`].
//!
//! Derived words mostly have no origin stated, their families do. So words are compared with words, words with families, and families with
//! families.

use super::{
    elsewhere::{comes, OWN},
    families::Families,
    family::{mix, Map},
    shared::{coded, fill, gather, lists, plain, put_var, share, var, Rows, Tongue},
};
use crate::{bad, io::read_vec, Result, Source};
use flate2::{read::DeflateDecoder, write::DeflateEncoder, Compression};
use std::{
    cmp::Reverse,
    collections::HashMap,
    io::{Read, Write},
};

const NONE: u32 = u32::MAX;
/// Rare is what no more articles have than so many.
const RARE: u32 = 64;
/// Items on each side of a place that are its signs.
const SIDE: usize = 12;
/// An item that stands for itself among them has its number and this.
const USUAL: u64 = 1000;
const BITS: u32 = 20;
/// Of a longer article only the beginning and the end are read: that is where origins stand.
const LONG: usize = 6000;
/// All articles of a dictionary together have no more items than that, or few more.
const ALL: usize = 60_000_000;
/// What a book takes at most while it is read and its marks are found, in bytes: however small it is, for each article, and for each item. Measured with the
/// largest free ones.
const TAKES: [u64; 3] = [24 << 20, 40, 14];
/// It is not worth it with fewer items for each article.
const WORTH: usize = 10;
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
/// Marks that only tell how a word sounds. No language writes its words with them.
fn is_sounded(c: char) -> bool {
    matches!(c, '\u{318}'..='\u{31a}' | '\u{31c}'..='\u{320}' | '\u{32a}' | '\u{32c}' | '\u{334}' | '\u{339}'..='\u{33d}' | '\u{346}'..='\u{34e}')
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
                    let mut item = if is_letter(c) { crate::fold_marks(raw).replace('ß', "ss") } else if c == '\n' { "\u{b6}".into() } else { c.to_string() };
                    // These would be folded away, and what is left looks like a word.
                    item.extend(raw.chars().find(|c| is_sounded(*c)));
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
/// How many items of a book with so many articles there is room for in so much memory. None if that is too little to begin.
pub fn most(articles: usize, room: Option<u64>) -> Option<usize> {
    let most = room.map_or(ALL as u64, |r| r.saturating_sub(TAKES[0] + TAKES[1] * articles as u64) / TAKES[2]).min(ALL as u64) as usize;
    (most >= articles.saturating_mul(WORTH).min(ALL)).then_some(most)
}
/// How many items of each article are read, when so many articles are left and there is room for so many items.
pub fn long(left: usize, room: usize) -> usize {
    // Few articles are that long.
    (room / left.max(1) * 4).clamp(40, LONG)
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
        let sound = |c: char| is_sounded(c) || sounds.contains(&c) && !own.contains_key(&(c as u64));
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
    /// Only headwords of the book can be words of an origin.
    own: bool,
    /// How many articles have an item, and how often all have it.
    has: Vec<u32>,
    often: Vec<u32>,
    least: u32,
}
impl Signs<'_> {
    fn new(texts: &Texts, own: bool) -> Signs<'_> {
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
        Signs { texts, own, has, often, least: (texts.len() / 500).clamp(20, 100) as u32 }
    }
    fn is_head(&self, item: u32) -> bool {
        self.texts.all[item as usize].head != NONE
    }
    /// Whether an item can be a word of an origin.
    fn good(&self, item: u32) -> bool {
        self.texts.all[item as usize].letters >= 3 && (self.is_head(item) || !self.own && self.has[item as usize] <= RARE)
    }
    fn kind(&self, item: u32, head: &str) -> u64 {
        let i = item as usize;
        let x = &self.texts.all[i];
        if self.often[i] >= self.least {
            item as u64 + USUAL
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
    fn place(what: u64, a: u64, b: u64) -> u32 {
        (mix(what.wrapping_mul(0x100_0000_01b3) ^ mix(a.wrapping_add(11)) ^ mix(b.wrapping_add(77)).wrapping_mul(3)) >> (64 - BITS)) as u32
    }
    /// The usual items before a place.
    fn before(kinds: &[u64], p: usize) -> impl Iterator<Item = u64> + '_ {
        kinds[p.saturating_sub(2 * SIDE)..p].iter().rev().filter(|k| **k >= USUAL).take(SIDE).copied()
    }
    /// Which one of these speaks most for the word behind them: "hom." where a book lists words that sound the same, "lat." where it says what they were.
    fn kind_of_place(kinds: &[u64], p: usize, w: &[f32]) -> u32 {
        Signs::before(kinds, p).max_by(|a, b| w[Signs::place(8, *a, 0) as usize].total_cmp(&w[Signs::place(8, *b, 0) as usize])).map_or(NONE, |k| (k - USUAL) as u32)
    }
    /// What is around a place, as places in the model.
    fn around(&self, kinds: &[u64], p: usize, item: u32, out: &mut Vec<u32>) {
        out.clear();
        let mut add = |what: u64, a: u64, b: u64| out.push(Signs::place(what, a, b));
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
        Signs::before(kinds, p).for_each(|k| add(8, k, 0));
        kinds[p + 1..m.min(p + 1 + SIDE)].iter().filter(|k| **k >= USUAL).take(SIDE / 2).for_each(|k| add(9, *k, 0));
        let i = item as usize;
        add(10, (self.has[i] as f32 + 1.0).log2().min(12.0) as u64, self.is_head(item) as u64 + 2 * (self.often[i] >= self.least) as u64);
        let (left, step) = (m - 1 - p, |n: usize, a: usize, b: usize| (n >= a) as u64 + (n >= b) as u64);
        add(11, step(left, 12, 40), step(p, 6, 20));
        add(13, 0, 0);
        add(14, self.texts.all[i].letters.min(12) as u64, 0);
        // Words that many articles have are seldom an origin, but between the signs of one they are.
        let many = [2, 8, RARE].iter().filter(|m| self.has[i] > **m).count() as u64 * 2 + self.is_head(item) as u64;
        add(15, mix(before(1)) ^ after(1), many);
        add(16, mix(before(1)) ^ before(2), many);
        add(17, mix(mix(before(1)) ^ before(2)) ^ after(1), 0);
        add(18, mix(mix(before(1)) ^ after(1)) ^ after(2), 0);
    }
}

/// A word that the article of another one has: how likely further words with it there are relatives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    /// The headword.
    pub of: u32,
    pub item: u32,
    pub rate: f32,
    /// Which one of [`Marks::places`] it stands at, from 1 on, or 0.
    pub place: u8,
}
/// What a dictionary states.
#[derive(Default)]
pub struct Marks {
    pub heads: Names,
    /// The words that marks speak of.
    pub names: Names,
    /// Those of each headword together, the best ones first.
    pub all: Vec<Mark>,
    /// The kinds of places where a book names words, each by the sign that speaks most for them there.
    pub places: Vec<String>,
    /// How often a word that two articles share is one of look-alikes, and how much better the marks are than that: the mean of the best
    /// one of each article.
    pub chance: f32,
    pub best: f32,
    /// Whether the book explains its words in another language, see [`marks`].
    pub own: bool,
}

/// How much two words look like relatives by their letters alone: the more so the fewer headwords begin or end as they both do. "Über…" and
/// "…ation" say nothing, "heart…" does. That is wrong often enough, but as often with some signs as with others.
pub struct Alike {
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
        Alike::of_words(heads.len(), (0..heads.len() as u32).map(|i| heads.get(i)), 1 << 23)
    }
    /// The same for the words of a web.
    pub fn of_tongue(t: &Tongue) -> Alike {
        Alike::of_words(t.words.len(), (0..t.words.len() as u32).map(|w| t.text(w)), 1 << 21)
    }
    /// `most`: places in each table. Where words share one they look a little less alike.
    fn of_words(n: usize, words: impl Iterator<Item = impl AsRef<str>>, most: usize) -> Alike {
        let slots = (n * 8).next_power_of_two().clamp(1 << 15, most);
        let mut new = Alike { starts: vec![0; slots], ends: vec![0; slots], all: n.max(2000) as f32 };
        for word in words {
            let name = word.as_ref().as_bytes();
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

/// `own`: the book explains its words in another language. What two of its articles have in common is mostly a translation then, and that is where
/// relatives meet, so it would be taken for an origin. But a word of its own language that stands there is none: "ac-cipio [capio]".
pub fn marks(texts: &Texts, own: bool, threads: usize) -> Marks {
    let n = texts.len();
    if n < FEW {
        return Marks { own, ..Marks::default() };
    }
    let (signs, alike) = (Signs::new(texts, own), Alike::new(&texts.heads));
    let items = texts.all.len();
    // Which articles have a rare item.
    let mut at = vec![0u32; items + 1];
    let rare = |i: u32| signs.good(i) && signs.has[i as usize] <= RARE;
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
    drop((g, of, alike));
    let chance = (sum / many.max(1.0)) as f32;
    // What each article states.
    let least = (2.0 * chance / (1.0 + chance)).clamp(LEAST[0], LEAST[1]);
    let mut order: Vec<u32> = (0..n as u32).collect();
    order.sort_unstable_by(|a, b| texts.head(*a as usize).cmp(texts.head(*b as usize)).then(a.cmp(b)));
    let cards: Vec<&[u32]> = order.chunk_by(|a, b| texts.cards[*a as usize].0.head == texts.cards[*b as usize].0.head).collect();
    type Own = (Vec<(u32, u32, f32, u32)>, Vec<u32>, Vec<u64>, Vec<u32>, Map<(f32, u32)>, f64);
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
                    if rate > r.0 {
                        *r = (rate, Signs::kind_of_place(kinds, p, &w));
                    }
                }
            }
        }
        let mut all: Vec<(u32, u32, f32, u32)> = mine.iter().map(|(item, (rate, place))| (c as u32, *item as u32, *rate, *place)).collect();
        all.sort_unstable_by(|a, b| b.2.total_cmp(&a.2).then(a.1.cmp(&b.1)));
        *best += all.first().map_or(0.0, |m| m.2 as f64);
        let mut left = KEPT;
        all.retain(|(_, item, ..)| {
            let left = &mut left[(signs.has[*item as usize] < 2 && !signs.is_head(*item)) as usize];
            let there = *left > 0;
            *left -= there as usize;
            there
        });
        out.extend(all);
    });
    let mut out = Marks { chance, best: (parts.iter().map(|p| p.5).sum::<f64>() / cards.len().max(1) as f64) as f32, own, ..Marks::default() };
    let mut all: Vec<(u32, u32, f32, u32)> = parts.into_iter().flat_map(|p| p.0).collect();
    // By headwords in their order. Those of each one stay as they are.
    all.sort_by_key(|m| m.0);
    // The kinds of places that most words are named at.
    let mut many: Map<u32> = Map::default();
    all.iter().filter(|m| m.3 != NONE).for_each(|m| *many.entry(m.3 as u64).or_default() += 1);
    let mut places: Vec<(u32, u32)> = many.into_iter().map(|(place, n)| (n, place as u32)).collect();
    places.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    places.truncate(PLACES);
    out.places = places.iter().map(|p| texts.names.get(p.1).to_string()).collect();
    let place: HashMap<u32, u8> = places.iter().zip(1..).map(|(p, i)| (p.1, i)).collect();
    let mark = |(c, item, rate, at): (u32, u32, f32, u32), out: &mut Marks| Mark { of: out.heads.id(texts.head(cards[c as usize][0] as usize)), item: out.names.id(texts.names.get(item)), rate, place: place.get(&at).copied().unwrap_or(0) };
    for m in all {
        let m = mark(m, &mut out);
        out.all.push(m);
    }
    out
}
fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

const MAGIC: &[u8; 8] = b"DICTFRO3";
const HEAD: u64 = 32;
/// So many kinds of places of a book are told from each other, each by a sign.
const PLACES: usize = 75;
/// Headwords in a block.
const BLOCK: usize = 32;
/// Rates are kept in so many steps, as signs from this one on.
const STEPS: f32 = 63.0;
const FROM: u8 = b'0';
impl Marks {
    /// These and others of the same dictionary.
    pub fn with(&self, more: &Marks) -> Marks {
        let mut all: std::collections::BTreeMap<&str, Vec<(&str, f32, u8)>> = Default::default();
        for m in [more, self] {
            m.all.iter().for_each(|x| all.entry(m.heads.get(x.of)).or_default().push((m.names.get(x.item), x.rate, x.place)));
        }
        let mut out = Marks { chance: self.chance, best: self.best.max(more.best), own: self.own, places: self.places.clone(), ..Marks::default() };
        for (head, items) in all {
            let of = out.heads.id(head);
            for (i, (name, rate, place)) in items.iter().enumerate() {
                if !items[..i].iter().any(|x| x.0 == *name) {
                    let item = out.names.id(name);
                    out.all.push(Mark { of, item, rate: *rate, place: *place });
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
                    text.push((FROM + m.place) as char);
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
        let places = self.places.join("\n");
        [self.own as usize, heads.len(), firsts.len(), places.len()].iter().for_each(|n| out.extend((*n as u32).to_le_bytes()));
        out.extend(table);
        out.extend(firsts);
        out.extend(places.as_bytes());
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
    /// Whether the book explains its words in another language, so that only words of its own are taken for origins.
    pub own: bool,
    /// See [`Marks::places`].
    pub places: Vec<String>,
}
impl Stated {
    pub fn open(src: Source) -> Result<Stated> {
        let head = read_vec(&*src, 0, HEAD)?;
        if &head[..8] != MAGIC {
            return bad("what is stated has another version");
        }
        let num = |d: &[u8]| u32::from_le_bytes(d[..4].try_into().unwrap());
        let blocks = (num(&head[20..]) as u64).div_ceil(BLOCK as u64);
        let table = read_vec(&*src, HEAD, blocks * 8)?.chunks_exact(8).map(|c| (num(c), num(&c[4..]))).collect();
        let firsts = read_vec(&*src, HEAD + blocks * 8, num(&head[24..]) as u64)?;
        let at = HEAD + blocks * 8 + firsts.len() as u64;
        let places = read_vec(&*src, at, num(&head[28..]) as u64)?;
        let data = at + places.len() as u64;
        let places = String::from_utf8_lossy(&places).split('\n').filter(|p| !p.is_empty()).map(String::from).collect();
        Ok(Stated { src, table, firsts, data, chance: f32::from_bits(num(&head[8..])), best: f32::from_bits(num(&head[12..])), own: num(&head[16..]) > 0, places })
    }
    fn block(&self, i: usize) -> Option<String> {
        let from = self.data + self.table[i].1 as u64;
        let to = self.table.get(i + 1).map_or(self.src.len(), |t| self.data + t.1 as u64);
        let mut text = String::new();
        DeflateDecoder::new(&read_vec(&*self.src, from, to.checked_sub(from)?).ok()?[..]).read_to_string(&mut text).ok()?;
        Some(text)
    }
    /// The marks of a line: each word, how sure it is, and the kind of its place.
    fn marks(line: &str) -> impl Iterator<Item = (&str, f32, u8)> {
        line.split(' ').filter_map(|m| Some((m.get(2..)?, (m.as_bytes()[0].checked_sub(FROM)?) as f32 / STEPS, m.as_bytes()[1].checked_sub(FROM)?)))
    }
    pub fn lists_forms(&self) -> bool {
        self.chance >= FORMS
    }
    /// The block that would have a headword.
    fn place(&self, word: &str) -> Option<usize> {
        let first = |i: usize| &self.firsts[self.table[i].0 as usize..self.table.get(i + 1).map_or(self.firsts.len(), |t| t.0 as usize)];
        let (mut from, mut to) = (0, self.table.len());
        while from < to {
            let mid = (from + to) / 2;
            if first(mid) <= word.as_bytes() { from = mid + 1 } else { to = mid }
        }
        from.checked_sub(1)
    }
    /// The marks of a headword in such a block.
    fn line<'a>(block: &'a str, word: &str) -> impl Iterator<Item = (&'a str, f32, u8)> + use<'a> {
        block.lines().find_map(|l| l.split_once('\t').filter(|l| l.0 == word)).into_iter().flat_map(|l| Stated::marks(l.1))
    }
    /// What the article of a folded word states: words of its origin, and how likely others with these are relatives. The best first. Without those at the
    /// kinds of places that are `doubted`.
    pub fn of(&self, word: &str, doubted: &[u8]) -> Vec<(String, f32)> {
        let text = self.place(word).and_then(|b| self.block(b)).unwrap_or_default();
        Stated::line(&text, word).filter(|m| !doubted.contains(&m.2)).map(|(name, rate, _)| (name.to_string(), rate)).collect()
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
    /// Everything that it states: a headword, a word that stands there, how sure it is, and the kind of its place. Not in the order of the headwords, for who
    /// stops listening should have heard of all letters.
    fn each(&self, mut f: impl FnMut(&str, &str, f32, u8)) {
        /// A prime, so that all blocks have their turn.
        const STEP: usize = 7919;
        let n = self.table.len();
        let step = if n % STEP == 0 { 1 } else { STEP };
        for text in (0..n).filter_map(|i| self.block(i * step % n)) {
            text.lines().filter_map(|l| l.split_once('\t')).for_each(|(head, marks)| Stated::marks(marks).for_each(|(name, rate, place)| f(head, name, rate, place)));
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
    /// `all`: for each of `n` words its items, in order.
    fn new(n: usize, all: Vec<(u32, u32, f32)>) -> Bags {
        let mut new = Bags { at: vec![0; n + 1], all: Vec::with_capacity(all.len()), norms: vec![] };
        for (w, item, log) in all {
            new.at[w as usize + 1] += 1;
            new.all.push((item, log));
        }
        (0..n).for_each(|i| new.at[i + 1] += new.at[i]);
        new
    }
    /// How sure the one is to have the other one.
    fn sum(&self, i: u32, of: u32) -> f32 {
        let all = self.of(i);
        all.binary_search_by_key(&of, |x| x.0).map_or(0.0, |k| -all[k].1)
    }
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

/// What is known of the look-alikes that a book names at one kind of place.
#[derive(Clone, Copy, Default)]
pub struct Place {
    /// How many there are, how many of them were looked up, and how much speaks for these together.
    many: u32,
    asked: u32,
    sum: f32,
    /// How many of those are without anything that speaks for them, and in how many of these the other word names the one at the same kind of place.
    alone: u32,
    back: u32,
}
/// So many of each kind are looked up at most, and so many more are taken for usual ones.
const LOOKED: u32 = 300;
const USUALS: f32 = 20.0;
/// Only pairs of words that so many dictionaries have are looked up. Of "netiquette" nobody says anything that "etiquette" could have in common with it, and
/// that is no reason to doubt the book that calls it a blend.
const KNOWN: u8 = 3;
/// Two words that say nothing of each other still may be akin.
const SILENT: f32 = 0.03;
/// What is less likely than that has nothing that speaks for it.
const ALONE: f32 = 0.5;
/// Kinds of places that are believed less than that are warnings as well.
const WARNS: f32 = 0.7;
impl Stated {
    /// What the kinds of places of the book are worth, by the relatives that the first look has found.
    ///
    /// Articles name words for all sorts of reasons: that they sound the same ("foie", hom. foi), that the letters of the one make the other, that one should not
    /// take the one for the other, or because a transcription has a syllable that happens to be a word. Such words look alike, and the model of signs has learned
    /// from nothing but that. But words that are akin also have relatives in common, and mostly mean something that others say of both. So where the look-alikes
    /// at a kind of place have less of that than those of all other places, it may be no origin that is told there. Or it is one that nobody else knows: a
    /// "blend" has nothing to do with its second half but by its origin. These two are told apart by whether the other article says it too: to sound the same is
    /// mutual, to come from something is not.
    pub fn places(&self, t: &Tongue, rows: &Rows, alike: &Alike, letters: impl Fn(&str) -> Vec<u16>) -> Vec<Place> {
        let mut out = vec![Place::default(); self.places.len() + 1];
        if self.lists_forms() {
            return out;
        }
        let main = |w: u32| if t.is_form(w) { t.main[w as usize] } else { w };
        let least = KNOWN.min(t.size()[0] as u8);
        // The block of the other word, that word, the one, and the kind of place.
        let mut alone: Vec<(usize, String, String, u8)> = Vec::new();
        let (mut last, mut near) = ((String::new(), None), (NONE, Map::<f32>::default()));
        self.each(|head, name, _, place| {
            let Some(p) = out.get_mut(place as usize) else { return };
            if last.0 != head {
                last = (head.to_string(), t.find(&letters(head)).map(main));
            }
            if alike.of(head, name) < 0.5 {
                return;
            }
            let Some(w) = last.1 else { return };
            let Some(v) = t.find(&coded(name).collect::<Vec<_>>()).map(main).filter(|v| *v != w) else { return };
            if t.known[w as usize].min(t.known[v as usize]) < least {
                return;
            }
            p.many += 1;
            if p.asked == LOOKED {
                return;
            }
            if near.0 != w {
                near = (w, rows.of(w).map(|(c, p)| (c as u64, p)).collect());
            }
            let third = rows.of(v).filter_map(|(c, p)| near.1.get(&(c as u64)).map(|q| p * q)).fold(SILENT, f32::max);
            let all = near.1.get(&(v as u64)).copied().unwrap_or(0.0).max(third);
            p.asked += 1;
            p.sum += all;
            if all < ALONE {
                p.alone += 1;
                alone.extend(self.place(name).map(|b| (b, name.to_string(), head.to_string(), place)));
            }
        });
        alone.sort_unstable();
        for same in alone.chunk_by(|a, b| a.0 == b.0) {
            let block = self.block(same[0].0).unwrap_or_default();
            for (_, name, head, place) in same {
                out[*place as usize].back += Stated::line(&block, name).any(|m| m.0 == head && m.2 == *place) as u32;
            }
        }
        out
    }
}
impl Place {
    /// How much is to be believed there, 1 where the look-alikes have as much for them as the `usual` ones. Less than that counts if most of those that have
    /// nothing for them are mutual, or if it is very little.
    fn trust(&self, usual: f32) -> f32 {
        let less = 1.0 - ((self.sum + USUALS * usual) / (self.asked as f32 + USUALS) / usual).min(1.0);
        let mutual = (self.back as f32 + 1.0) / (self.alone as f32 + 5.0);
        (1.0 - less * (3.0 * mutual).max(5.0 * less - 2.0).clamp(0.0, 1.0)).powi(2)
    }
}
/// How much is to be believed at each kind of place of each book.
pub fn trust(books: &[Vec<Place>]) -> Vec<Vec<f32>> {
    let (mut sum, mut all) = (0.0, 0.0);
    for p in books.iter().flatten().filter(|p| p.asked > 0) {
        sum += p.many as f32 * p.sum / p.asked as f32;
        all += p.many as f32;
    }
    let usual = if all > 0.0 { sum / all } else { 1.0 };
    books.iter().map(|b| b.iter().map(|p| p.trust(usual)).collect()).collect()
}

/// What all dictionaries of a language state, before it is laid on families.
#[derive(Default)]
pub struct Told {
    names: Names,
    /// Each item as a word of the language, for a mere form the word that it is one of, and [`NONE`] for all others.
    word: Vec<u32>,
    /// Whether a book that explains words in their own language has it. All others only tell of words of that language, see [`Marks::own`].
    free: Vec<bool>,
    /// Words of the language with the items that are stated of them, and with other words of it that their articles name: the logarithm of how unlikely it is
    /// that this does not speak of relatives, by the surest place in the surest book. Books that say the same are no further witnesses: they have it from
    /// each other. Mere forms stand for their words.
    items: Vec<(u32, u32, f32)>,
    named: Vec<(u32, u32, f32)>,
    /// What begins like its headword and is said of it alone. Most likely it is a form of it, and if another language has it as a word, a source.
    begins: Vec<(u32, u32, f32)>,
    /// Where the article of the one only warns of the other, see [`Stated::places`], and how sure that is, in the same way.
    warned: Vec<(u32, u32, f32)>,
    /// So many of them are one for each word and item already.
    tidy: [usize; 4],
    /// How many dictionaries that was.
    books: u32,
}
impl Told {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.named.is_empty()
    }
    /// `trust`: how much is to be believed at each kind of place, all where nothing is known of it. `letters`: a headword as the web of the language has it.
    pub fn add(&mut self, t: &Tongue, s: &Stated, trust: &[f32], letters: impl Fn(&str) -> Vec<u16>) {
        if s.lists_forms() {
            return;
        }
        let main = |w: u32| if t.is_form(w) { t.main[w as usize] } else { w };
        let mut last = (String::new(), None);
        // How many articles of the book have it, and what is stated of words of the language.
        let mut many: HashMap<u32, u32> = HashMap::new();
        let mut all = Vec::new();
        s.each(|head, name, rate, place| {
            if last.0 != head {
                last = (head.to_string(), t.find(&letters(head)).map(main));
            }
            let item = self.names.id(name);
            if item as usize == self.word.len() {
                self.word.push(t.find(&coded(name).collect::<Vec<_>>()).map_or(NONE, main));
                self.free.push(false);
            }
            self.free[item as usize] |= !s.own;
            *many.entry(item).or_default() += 1;
            if let Some(w) = last.1 {
                let (trust, log) = (trust.get(place as usize).copied().unwrap_or(1.0), |rate: f32| (1.0 - rate.min(0.98)).ln());
                all.push((w, item, log(rate * trust), begins_like(head, name)));
                let other = self.word[item as usize];
                if trust < WARNS && other != NONE && other != w {
                    self.warned.push((w, other, log(rate * (1.0 - trust))));
                }
            }
        });
        self.named.extend(all.iter().map(|x| (x.0, self.word[x.1 as usize], x.2)).filter(|x| x.1 != NONE && x.1 != x.0));
        for (w, item, log, begins) in &all {
            if *begins && many[item] == 1 { &mut self.begins } else { &mut self.items }.push((*w, *item, *log));
        }
        self.books += !all.is_empty() as u32;
        for (all, tidy) in [&mut self.items, &mut self.named, &mut self.begins, &mut self.warned].into_iter().zip(&mut self.tidy) {
            if all.len() > 2 * *tidy + (1 << 20) {
                surest(all);
                *tidy = all.len();
            }
        }
    }
}
/// Words that may be others' own, each with those that come from it as dictionaries say, and how sure that is, see [`comes`].
pub type Sources = Vec<(String, Vec<(u32, u8)>)>;
/// A word has no more of them than so many, and none at a place that is less sure.
const SOURCES: usize = 16;
const SOURCE: f32 = 0.15;
/// What a word of the same language is less likely a source than it seems until the other languages have been asked, in the steps of [`comes`].
const ASIDE: u8 = 12;
impl Told {
    /// What the words of the language come from. Others know more of that, see [`super::elsewhere`]: "œil" comes from oculus and "oculaire" from ocularis, and
    /// Latin has these two in one family.
    pub fn sources(&mut self, t: &Tongue, threads: usize) -> Sources {
        // Here those that begin alike count too.
        let begins = std::mem::take(&mut self.begins);
        let mut items: Vec<(u32, u32, f32)> = self.items.iter().chain(&begins).filter(|x| value(x.2) >= SOURCE && self.free[x.1 as usize] && self.word[x.1 as usize] != x.0).copied().collect();
        drop(begins);
        surest(&mut items);
        let words: Vec<&[(u32, u32, f32)]> = items.chunk_by(|a, b| a.0 == b.0).collect();
        let mut all: Vec<(u32, u32, u8)> = gather(share(threads, words.len(), 256, Vec::new, |out, i| {
            let w = words[i][0].0;
            let word = plain(t.words.get(w as usize));
            let own = |other: u32| (other != NONE).then(|| (t.known[other as usize] as f32 + 0.5) / (t.size()[0] + 1.0));
            let mut best: Vec<(u32, u8)> = words[i].iter().filter_map(|(_, item, log)| Some((*item, comes(&word, self.names.get(*item), value(*log), own(self.word[*item as usize]))?))).collect();
            best.sort_by_key(|(item, sure)| (Reverse(if sure & OWN > 0 { (sure & !OWN).saturating_sub(ASIDE) } else { *sure }), *item));
            out.extend(best.iter().take(SOURCES).map(|(item, sure)| (*item, w, *sure)));
        }));
        all.sort_unstable();
        all.chunk_by(|a, b| a.0 == b.0).map(|same| (self.names.get(same[0].0).to_string(), same.iter().map(|x| (x.1, x.2)).collect())).collect()
    }
}
/// Of several marks of the same two the surest one stays.
fn surest(all: &mut Vec<(u32, u32, f32)>) {
    all.sort_unstable_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(a.2.total_cmp(&b.2)));
    all.dedup_by_key(|x| (x.0, x.1));
}
/// The signs of Chinese that a dictionary states of words, see [`super::signs`]: nothing else has one letter.
pub fn signs(t: &Tongue, s: &Stated, letters: impl Fn(&str) -> Vec<u16>) -> Vec<(u32, char)> {
    let (mut out, mut last) = (Vec::new(), (String::new(), None));
    if !s.lists_forms() {
        s.each(|head, name, _, _| {
            if last.0 != head {
                last = (head.to_string(), t.find(&letters(head)));
            }
            let mut chars = name.chars();
            out.extend(last.1.zip(chars.next().filter(|_| chars.next().is_none())));
        });
    }
    out
}

/// What trees get that weigh origins: the logarithm of the odds that two words had before, and [`NAMES`].
pub fn beside(odds: f32, x: &[f32]) -> [f32; 1 + NAMES.len()] {
    let mut out = [odds; 1 + NAMES.len()];
    out[1..].copy_from_slice(x);
    out
}
/// Of two words: what they have in common at best, by an item or as the one names the other; an item and how much all of them are; whether the one names
/// the other. Of each and the family of the other one: what they have in common, at most and at least. Of their close families and of the wide ones: how much
/// all items are that both have, the best one, how many there are, and whether the one names words of the other. How much is stated at least of the words,
/// of the families and of the wide ones, and how much alike the words of the origins of the families are. How sure the surest item is that both words have,
/// how much they name at least, and how sure the surest item of both families is. How many dictionaries state anything. The last one is how surely an article
/// of the one only warns of the other, see [`Stated::places`].
pub const NAMES: [&str; 22] = [
    "owner", "obest", "ocos", "oown", "owfmax", "owfmin", "offcos", "offbest", "offmany", "offown", "owidecos", "owidebest", "owideown", "osmin", "ofsmin", "owsmin", "offlike",
    "oshared", "onsmin", "offshared", "obooks", "owarn",
];
/// Those of them that say something of two families.
pub const FAMILIES: [&str; 11] = ["offcos", "offbest", "offmany", "offown", "owidecos", "owidebest", "owideown", "ofsmin", "owsmin", "offlike", "offshared"];
/// The steps of [`Origins::said`].
const SAID: [f32; 3] = [0.3, 0.6, 0.85];
/// Words that dictionaries join are laid beside each other even if nothing else has brought them together: where the one names the other so surely, and
/// where both have a word of an origin in common that few others have. By how much they look alike, see [`Alike`]: not at all, somewhat, much. Of words that
/// do not look alike and that an article names beside each other most are synonyms.
const NAMED: [f32; 3] = [0.3, 0.1, 0.1];
const SHARED: [f32; 3] = [0.4, 0.2, 0.1];
const HAVE: usize = 32;
/// Members of a family that are asked, at most.
pub const ASKED: usize = 400;

/// What all dictionaries of a language state about its words and their families.
#[derive(Default)]
pub struct Origins {
    words: Bags,
    /// Other words that each one names, and how much that is together.
    names: Bags,
    /// Those that each one warns of.
    warned: Bags,
    /// Close families and wide ones.
    of: [Vec<u32>; 2],
    families: [Bags; 2],
    /// Other families whose words the words of each name.
    others: [Bags; 2],
    /// Of close families also how the words of their origins begin and end.
    ends: Bags,
    /// How rare each item is among families.
    rare: Vec<f32>,
    items: Names,
    /// How many dictionaries state something: one alone may be wrong, and so may all that comes of it.
    pub books: f32,
    /// Words that are to be laid beside each other because of that, see [`joins`].
    pairs: Vec<(u32, u32, f32)>,
}
/// What two bags have in common.
#[derive(Clone, Copy, Default)]
struct Common {
    cos: f32,
    best: f32,
    many: f32,
    sure: f32,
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
    /// By the family of the other word: what the two families have in common, how surely the one names words of the other, and how much alike the
    /// words of their origins are.
    met: [Map<(Common, f32, f32)>; 2],
}
/// The pairs of words that are to be laid beside each other because of what is stated, each from both sides, and how sure that is, see [`NAMED`].
fn joins(t: &Tongue, told: &Told) -> Vec<(u32, u32, f32)> {
    let alike = Alike::of_tongue(t);
    let sure = |a: &str, b: &str, rate: f32, least: &[f32; 3]| {
        let like = alike.of(a, b);
        rate >= least[if like == 0.0 { 0 } else if like <= 0.5 { 1 } else { 2 }]
    };
    let mut out: Vec<(u32, u32, f32)> = Vec::new();
    for some in told.named.chunk_by(|a, b| a.0 == b.0) {
        let own = t.text(some[0].0);
        out.extend(some.iter().map(|x| (x.0, x.1, value(x.2))).filter(|x| sure(&own, &t.text(x.1), x.2, &NAMED)));
    }
    let mut by: Vec<(u32, u32, f32)> = told.items.iter().map(|x| (x.1, x.0, value(x.2))).collect();
    by.sort_unstable_by_key(|x| (x.0, x.1));
    for some in by.chunk_by(|a, b| a.0 == b.0).filter(|c| (2..=HAVE).contains(&c.len())) {
        let words: Vec<String> = some.iter().map(|x| t.text(x.1)).collect();
        for (i, a) in some.iter().enumerate() {
            let others = some[i + 1..].iter().zip(&words[i + 1..]).map(|(b, word)| ((a.1, b.1, a.2.min(b.2)), word));
            out.extend(others.filter(|(x, word)| sure(&words[i], word, x.2, &SHARED)).map(|x| x.0));
        }
    }
    drop(by);
    out.extend_from_within(..);
    let half = out.len() / 2;
    out[half..].iter_mut().for_each(|x| *x = (x.1, x.0, x.2));
    out.sort_unstable_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(b.2.total_cmp(&a.2)));
    out.dedup_by_key(|x| (x.0, x.1));
    out
}
impl Origins {
    pub fn new(t: &Tongue, mut told: Told, families: [&Families; 2], threads: usize) -> Origins {
        surest(&mut told.items);
        surest(&mut told.named);
        surest(&mut told.warned);
        let pairs = joins(t, &told);
        let Told { names: items, items: all, named, warned, books, .. } = told;
        let n = t.words.len();
        let (mut words, mut names, warned) = (Bags::new(n, all), Bags::new(n, named), Bags::new(n, warned));
        let pool = |f: &Families, put: &(dyn Fn(u32, &mut Vec<(u32, f32)>) + Sync)| {
            let (at, all) = lists(threads, f.len(), Vec::new, |own: &mut Vec<(u32, f32)>, i, out| {
                own.clear();
                f.words(i as u32).iter().take(ASKED).for_each(|w| put(*w, own));
                own.retain(|x| x.0 != NONE);
                tidy(own);
                out.append(own);
            });
            Bags { at, all, norms: vec![] }
        };
        let mut pools = families.map(|f| pool(f, &|w, own| own.extend(words.of(w))));
        // Who names words of the same family says nothing of others.
        let mut others = families.map(|f| pool(f, &|w, own| own.extend(names.of(w).iter().map(|x| (if f.of[x.0 as usize] == f.of[w as usize] { NONE } else { f.of[x.0 as usize] }, x.1)))));
        let mut many = vec![0u32; items.len()];
        pools[0].all.iter().for_each(|x| many[x.0 as usize] += 1);
        let top = (1.0 + families[0].len() as f32).ln();
        let rare: Vec<f32> = many.iter().map(|n| (((1.0 + families[0].len() as f32) / (1.0 + *n as f32)).ln() / top).max(0.0)).collect();
        for b in pools.iter_mut().chain([&mut words]) {
            b.norms = fill(threads, b.len(), |i| b.of(i as u32).iter().map(|(x, l)| (value(*l) * rare[*x as usize]).powi(2)).sum::<f32>().sqrt());
        }
        for b in others.iter_mut().chain([&mut names]) {
            b.norms = fill(threads, b.len(), |i| b.of(i as u32).iter().map(|x| -x.1).fold(0.0, f32::max));
        }
        let ends = ends(&items, &rare, &pools[0], threads);
        Origins { words, names, warned, of: families.map(|f| f.of.clone()), families: pools, others, ends, rare, items, books: books as f32, pairs }
    }
    /// The words that what is stated joins with this one, and how sure that is.
    pub fn joined(&self, w: u32) -> impl Iterator<Item = (u32, f32)> + '_ {
        let from = self.pairs.partition_point(|p| p.0 < w);
        self.pairs[from..].iter().take_while(move |p| p.0 == w).map(|p| (p.1, p.2))
    }
    /// How many such pairs there are.
    pub fn many_joined(&self) -> usize {
        self.pairs.len() / 2
    }
    /// Whether anything is stated at all.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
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
                let rare = self.rare[*x as usize];
                let z = value(*l) * value(*m) * rare.powi(2);
                c.cos += z;
                c.many += 1.0;
                c.best = c.best.max(z.sqrt());
                c.sure = c.sure.max(-l.max(*m));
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
        s.met.iter_mut().for_each(Map::clear);
    }
    /// How surely a word names others of a family.
    fn names_one(&self, w: u32, family: u32) -> f32 {
        -self.names.of(w).iter().filter(|x| self.of[0][x.0 as usize] == family).map(|x| x.1).sum::<f32>()
    }
    pub fn numbers(&self, s: &mut Side, b: u32) -> [f32; NAMES.len()] {
        let mut out = [-1f32; NAMES.len()];
        if self.is_empty() {
            return out;
        }
        let a = s.w;
        let norms = [self.words.norms[a as usize], self.words.norms[b as usize]];
        let c = self.common(self.words.of(a), self.words.of(b), norms[0] * norms[1]);
        let own = value(-self.names.sum(a, b).max(self.names.sum(b, a)));
        out[..4].copy_from_slice(&[c.best.max(own), c.best, c.cos, own]);
        let (fa, fb) = (self.of[0][a as usize], self.of[0][b as usize]);
        let same = fa == fb;
        let ((x, nb), (y, na)) = (self.beside(a, fb, same.then_some(a)), self.beside(b, fa, same.then_some(b)));
        out[4] = x.max(y);
        out[5] = if x < 0.0 { y } else if y < 0.0 { x } else { x.min(y) };
        let of = self.of_families(s, b);
        out[6..13].copy_from_slice(&of[..7]);
        if same {
            out[9] = value(-self.names_one(a, fa).max(self.names_one(b, fb)));
        }
        out[13..17].copy_from_slice(&[norms[0].min(norms[1]), na.min(nb), of[8], of[9]]);
        let warned = value(-self.warned.sum(a, b).max(self.warned.sum(b, a)));
        out[17..].copy_from_slice(&[c.sure, self.names.norms[a as usize].min(self.names.norms[b as usize]), of[10], self.books, warned]);
        out
    }
    /// What is stated of two words themselves, in four bits: how surely the article of the one names the other, and above that how surely both come from a
    /// word that few others have. The file keeps it: what a dictionary says outright counts in all that comes after.
    pub fn said(&self, a: u32, b: u32) -> u8 {
        let step = |log: f32| SAID.iter().filter(|s| value(-log) >= **s).count() as u8;
        step(self.names.sum(a, b).max(self.names.sum(b, a))) | step(self.common(self.words.of(a), self.words.of(b), 0.0).sure) << 2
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
                let own = self.others[k].sum(fa, fb) + self.others[k].sum(fb, fa);
                let like = if k == 0 { alike(self.ends.of(fa), self.ends.of(fb)) } else { 0.0 };
                s.met[k].insert(fb as u64, (c, own, like));
                (c, own, like)
            });
            if k == 0 {
                out[..4].copy_from_slice(&[c.cos, c.best, c.many, value(-own)]);
                out[9..].copy_from_slice(&[like, c.sure]);
            } else {
                out[4..7].copy_from_slice(&[c.cos, c.best, value(-own)]);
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
                    out.push((self.items.get(*i), (value(*l) * value(y[j].1)).sqrt() * self.rare[*i as usize]));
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
            books[n % 2].read(n as u32, long(all.len(), ALL), w, &format!("{w} |{w}\u{259}|, noun [from x{}um] It is a thing like qu{}, or so.", two(99 - i), two(n / 7)));
        }
        let texts = Texts::new(books.into());
        assert_eq!((texts.len(), texts.article(0).count(), texts.items()), (300, 20, 6000));
        assert!(all.iter().all(|(w, _)| texts.all[texts.names.find(&format!("{w}\u{259}")).unwrap() as usize].letters == 0));
        let m = marks(&texts, false, 2);
        let best = |w: &str| m.all.iter().find(|x| m.heads.get(x.of) == w).map(|x| m.names.get(x.item));
        let right = all.iter().filter(|(w, i)| best(w) == Some(&format!("x{}um", two(99 - i)))).count();
        assert!(right >= 298, "{right}");
        assert!(m.best > 1.3 * m.chance, "{} {}", m.chance, m.best);
        // Its file says the same.
        let mut s = Stated::open(std::sync::Arc::new(m.write())).unwrap();
        for w in all.iter().map(|x| &x.0[..]).chain(["", "aaa", "basa", "zzz"]) {
            let own: Vec<_> = m.all.iter().filter(|x| m.heads.get(x.of) == w).map(|x| (m.names.get(x.item), x.rate)).collect();
            let kept = s.of(w, &[]);
            assert_eq!(kept.len(), own.len(), "{w}");
            kept.iter().zip(own).for_each(|(a, b)| assert!(a.0 == b.0 && (a.1 - b.1).abs() < 0.01, "{w}: {a:?} {b:?}"));
        }
        // So small a book looks like one of forms, which is not asked.
        let mut told = Told::default();
        told.add(&t, &s, &[], |w| coded(w).collect());
        assert!(told.is_empty() && s.lists_forms());
        s.chance = 0.1;
        told.add(&t, &s, &[], |w| coded(w).collect());
        assert_eq!((told.items.len(), told.named.len()), (m.all.len(), 0));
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
            m.all.push(Mark { of: m.heads.id(w), item: m.names.id(from), rate: 0.9, place: 0 });
        }
        let mut told = Told::default();
        told.add(&t, &Stated::open(std::sync::Arc::new(m.write())).unwrap(), &[], |w| coded(w).collect());
        let mut kept: Vec<_> = told.items.iter().map(|x| (t.text(x.0), told.names.get(x.1))).collect();
        kept.sort();
        assert_eq!(kept.iter().map(|x| (&x.0[..], x.1)).collect::<Vec<_>>(), [("leaf", "leavum"), ("leaf", "loub"), ("leave", "leavum"), ("sheaf", "schaub")]);
    }

    fn tongue(words: &[&str]) -> Tongue {
        known(&words.iter().map(|w| (*w, 1)).collect::<Vec<_>>(), 1)
    }
    /// Words, each with how many of these dictionaries have it.
    fn known(words: &[(&str, u8)], dicts: usize) -> Tongue {
        let mut all = Words::default();
        words.iter().for_each(|w| _ = all.push(&coded(w.0).collect::<Vec<_>>()));
        Tongue::new(all, words.iter().map(|w| w.1).collect(), dicts, 1)
    }
    /// What a book states, as its file has it.
    fn book(own: bool, all: &[(&str, &str, f32)]) -> Stated {
        placed(own, &[], all.iter().map(|x| (x.0, x.1, x.2, 0)))
    }
    /// The same with kinds of places.
    fn placed<'a>(own: bool, places: &[&str], all: impl Iterator<Item = (&'a str, &'a str, f32, u8)>) -> Stated {
        let mut m = Marks { chance: 0.1, own, places: places.iter().map(|p| p.to_string()).collect(), ..Marks::default() };
        all.for_each(|(w, from, rate, place)| m.all.push(Mark { of: m.heads.id(w), item: m.names.id(from), rate, place }));
        Stated::open(std::sync::Arc::new(m.write())).unwrap()
    }

    /// Words that sound the same name each other, and nobody knows a relative of both. That a word comes from another one only its own article says, even if
    /// nobody else knows of it.
    #[test]
    fn warnings_are_no_origins() {
        let roots: Vec<String> = ["b", "d", "f", "g", "k", "l", "m", "n", "p", "r", "s", "t"].iter().flat_map(|a| ["ab", "ec", "id", "of", "ug", "am", "en", "ir", "os", "ut", "al", "ek", "in", "or", "up"].map(|b| format!("{a}{b}"))).collect();
        let (n, words) = (roots.len(), |end: &'static str| roots.iter().map(move |r| format!("{r}{end}")));
        let all: Vec<String> = words("enta").chain(words("entung")).chain(words("onte")).chain(words("onto")).collect();
        let word = |i: usize, kind: usize| &all[i + kind * n][..];
        let t = tongue(&all.iter().map(|w| &w[..]).collect::<Vec<_>>());
        // Everybody knows the first and the second of each root for relatives, and the third and fourth of some.
        let (alike, sure) = (Alike::of_tongue(&t), |i: usize, a: usize, b: usize| Rows::pack((i + a * n) as u32, (i + b * n) as u32, 0.95, Default::default()));
        let rows = Rows::new(&t, (0..n).map(|i| sure(i, 0, 1)).chain((60..90).map(|i| sure(i, 2, 3))).collect(), 9, 1);
        assert!(alike.of(word(0, 2), word(0, 3)) >= 0.5);
        let from = (0..n).map(|i| (word(i, 1), word(i, 0), 0.9, 1));
        let sounds = (0..40).flat_map(|i| [(word(i, 2), word(i, 3), 0.9, 2), (word(i, 3), word(i, 2), 0.9, 2)]);
        let blends = (50..90).map(|i| (word(i, 2), word(i, 3), 0.9, 3));
        let book = placed(false, &["from", "sounds", "blend"], from.chain(sounds).chain(blends));
        let letters = |w: &str| coded(w).collect::<Vec<_>>();
        let trust = trust(&[book.places(&t, &rows, &alike, letters)]).remove(0);
        assert!(trust[1] > 0.95 && trust[2] < 0.2 && trust[3] > 0.8, "{trust:?}");
        let mut told = Told::default();
        told.add(&t, &book, &trust, letters);
        let families = Families::both(&t, &rows, 1);
        let o = Origins::new(&t, told, [&families[0], &families[1]], 1);
        let asked = |i: usize, a: usize, b: usize| {
            let mut side = Side::default();
            o.turn(&mut side, (i + a * n) as u32);
            let x = o.numbers(&mut side, (i + b * n) as u32);
            ["oown", "owarn"].map(|name| x[NAMES.iter().position(|n| *n == name).unwrap()])
        };
        // The file keeps what the two articles say of each other, and a warning is nothing of the kind.
        let said = |a: usize, b: usize| o.said((a * n) as u32, (b * n) as u32);
        assert_eq!((said(1, 0), said(0, 1), said(2, 3)), (3, 3, 0));
        let (warned, told) = (asked(0, 2, 3), asked(55, 2, 3));
        assert!(warned[0] < 0.2 && warned[1] > 0.7, "{warned:?}");
        assert!(told[0] > 0.7 && told[1] == 0.0, "{told:?}");
    }
    #[test]
    fn words_come_from_words_of_others() {
        let t = known(&[("oculaire", 15), ("oculus", 1), ("oeil", 20), ("maison", 20)], 20);
        let mut told = Told::default();
        let letters = |w: &str| coded(w).collect::<Vec<_>>();
        told.add(&t, &book(false, &[("oculaire", "ocularis", 0.8), ("oculaire", "oculus", 0.3), ("oeil", "oculus", 0.5), ("oeil", "ougil", 0.5), ("oeil", "maison", 0.5), ("oeil", "oeil", 0.9)]), &[], letters);
        told.add(&t, &book(false, &[("oculaire", "oculus", 0.6)]), &[], letters);
        let all = told.sources(&t, 2);
        // All dictionaries have "maison", and it is nothing that "oeil" could have been. One of them has "oculus" too.
        let of = |name: &str| all.iter().find(|s| s.0 == name).map(|s| s.1.iter().map(|(w, sure)| (*w, sure & OWN > 0)).collect::<Vec<_>>());
        assert_eq!((of("ocularis"), of("oculus"), of("maison"), of("oeil")), (Some(vec![(0, false)]), Some(vec![(0, true), (2, true)]), None, None));
        assert_eq!(all.iter().find(|s| s.0 == "ocularis").unwrap().1[0].1, comes("oculaire", "ocularis", 0.8, None).unwrap());
    }
    /// Dictionaries have it from each other, so ten of them that are not sure are worth no more than one.
    #[test]
    fn the_surest_book_decides() {
        let t = tongue(&["aas", "essen", "speise"]);
        let mut told = Told::default();
        for rate in [0.2, 0.3, 0.2] {
            told.add(&t, &book(false, &[("aas", "ezzan", rate), ("essen", "ezzan", rate), ("essen", "speise", rate)]), &[], |w| coded(w).collect());
        }
        surest(&mut told.items);
        surest(&mut told.named);
        let near = |all: &[(u32, u32, f32)]| all.iter().map(|x| (value(x.2) * 10.0).round() as u32).collect::<Vec<_>>();
        assert_eq!((near(&told.items), near(&told.named), told.books), (vec![3; 3], vec![3], 3));
    }

    /// Words that nothing else has brought together are laid beside each other where their articles have an old word in common, or one names the other.
    #[test]
    fn origins_join_words() {
        let t = tongue(&["aas", "essen", "speise", "zug", "ziehen", "ziehung"]);
        let pairs = |all: &[(&str, &str, f32)]| {
            let mut told = Told::default();
            told.add(&t, &book(false, all), &[], |w| coded(w).collect());
            joins(&t, &told).into_iter().map(|x| (t.text(x.0), t.text(x.1), (x.2 * 10.0).round() as u32)).collect::<Vec<_>>()
        };
        let both = |a: &str, b: &str, p: u32| vec![(a.to_string(), b.to_string(), p), (b.to_string(), a.to_string(), p)];
        assert_eq!(pairs(&[("aas", "ezzan", 0.9), ("essen", "ezzan", 0.5)]), both("aas", "essen", 5));
        assert_eq!(pairs(&[("aas", "essen", 0.4)]), both("aas", "essen", 4));
        // A word that stands beside another one like a synonym is not enough, unless the two look alike.
        assert!(pairs(&[("essen", "speise", 0.2)]).is_empty() && pairs(&[("aas", "ezzan", 0.9), ("essen", "ezzan", 0.3)]).is_empty());
        let many: Vec<String> = (0..HAVE).map(|i| format!("wort{i}")).collect();
        let t = tongue(&many.iter().map(|w| &w[..]).chain(["aas", "essen"]).collect::<Vec<_>>());
        let mut told = Told::default();
        told.add(&t, &book(false, &many.iter().map(|w| &w[..]).chain(["aas"]).map(|w| (w, "ezzan", 0.9)).collect::<Vec<_>>()), &[], |w| coded(w).collect());
        assert!(joins(&t, &told).is_empty(), "too many have it");
    }

    #[test]
    fn what_is_said_of_two_words() {
        let t = tongue(&["aas", "essen", "speise", "zug", "ziehen", "ziehung"]);
        let mut told = Told::default();
        told.add(&t, &book(false, &[("aas", "ezzan", 0.9), ("essen", "ezzan", 0.5), ("zug", "ziehen", 0.9), ("ziehung", "ziehen", 0.7)]), &[], |w| coded(w).collect());
        let families = Families::both(&t, &Rows::new(&t, vec![], 9, 1), 1);
        let o = Origins::new(&t, told, [&families[0], &families[1]], 1);
        let said = |a: &str, b: &str| {
            let [a, b] = [a, b].map(|w| t.find(&coded(w).collect::<Vec<_>>()).unwrap());
            assert_eq!(o.said(a, b), o.said(b, a));
            (o.said(a, b) & 3, o.said(a, b) >> 2)
        };
        // Of what both have the less sure one counts.
        assert_eq!([("aas", "essen"), ("zug", "ziehen"), ("ziehung", "ziehen"), ("zug", "ziehung"), ("aas", "speise")].map(|(a, b)| said(a, b)), [(0, 1), (3, 0), (2, 0), (0, 2), (0, 0)]);
    }

    /// Two articles of a dictionary that translates have a translation in common. That is no origin, but a word of its own language may be one.
    #[test]
    fn what_translates_tells_only_by_its_own_words() {
        let two = |i: usize| format!("{}{}", ["ba", "de", "fi", "go", "lu", "ka", "me", "ni", "po", "tu"][i / 10], ["sar", "ten", "vil", "zom", "bur", "dag", "fek", "hin", "jol", "kup"][i % 10]);
        let mut r = Reader::default();
        let all: Vec<(String, usize)> = (0..100).flat_map(|i| [(two(i), i), (format!("ac{}", two(i)), i), (format!("{}io", two(i)), i)]).collect();
        for (n, (w, i)) in all.iter().enumerate() {
            let from = if *w == two(*i) { String::new() } else { format!("[{}]", two(*i)) };
            r.read(n as u32, 1000, w, &format!("{w}, {from} thing{i}, take{i}"));
        }
        let texts = Texts::new(vec![r]);
        let items = |own: bool| {
            let m = marks(&texts, own, 1);
            let kept: std::collections::BTreeSet<String> = m.all.iter().filter(|x| m.heads.get(x.of) == "acbasar").map(|x| m.names.get(x.item).to_string()).collect();
            (m.own, Stated::open(std::sync::Arc::new(m.write())).unwrap().own, kept.contains("basar"), kept.contains("take0") || kept.contains("thing0"))
        };
        assert_eq!((items(true), items(false).3), ((true, true, true, false), true));
    }

    #[test]
    fn a_file_of_another_version_is_made_anew() {
        let mut m = Marks::default().write();
        assert!(Stated::open(std::sync::Arc::new(m.clone())).is_ok());
        m[7] = b'1';
        assert!(Stated::open(std::sync::Arc::new(m)).is_err());
    }

    #[test]
    fn a_book_that_says_nothing_has_a_file_too() {
        let texts = Texts::new(vec![]);
        let s = Stated::open(std::sync::Arc::new(marks(&texts, false, 1).write())).unwrap();
        assert!(s.of("word", &[]).is_empty());
        s.each(|_, _, _, _| panic!());
    }

    #[test]
    fn long_articles_are_read_at_both_ends() {
        assert_eq!([long(1000, ALL), long(100_000, ALL), long(1_000_000, ALL / 6), long(10, 0)], [LONG, 2400, 40, 40]);
        // A book gets no more than there is, and is not begun if most of each article would have to be left out.
        assert_eq!([most(1000, None), most(10_000_000, None), most(1000, Some(4 << 30)), most(1000, Some(0))], [Some(ALL), Some(ALL), Some(ALL), None]);
        assert!(most(500_000, Some(230 << 20)).is_some_and(|m| (13_000_000..15_000_000).contains(&m)) && most(900_000, Some(135 << 20)).is_none());
        let mut r = Reader::default();
        r.read(0, 100, "word", &format!("word {}, from Latin verbum.", "и ещё ".repeat(200)));
        let texts = Texts::new(vec![r]);
        let all: Vec<&str> = texts.article(0).map(|i| texts.names.get(i)).collect();
        assert_eq!((&all[..3], &all[all.len() - 6..]), (&["word", "и", "еще"][..], &["еще", ",", "from", "latin", "verbum", "."][..]));
        assert!(all.len() < 100 && all.contains(&"\u{2026}"), "{all:?}");
        // A word with a mark that only tells how it sounds is none, and reconstructed ones have others.
        let mut r = Reader::default();
        r.read(0, 100, "hueso", "hueso ['w\u{31d}eso] *d\u{2b0}eh\u{2081}i\u{32f}- o\u{31b}n");
        let texts = Texts::new(vec![r]);
        let letters = |w: &str| texts.names.find(w).map(|i| texts.all[i as usize].letters);
        assert_eq!([letters("weso"), letters("weso\u{31d}"), letters("dheh1i"), letters("on")], [None, Some(0), Some(6), Some(2)]);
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
