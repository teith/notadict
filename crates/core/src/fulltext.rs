//! Search in the text of articles.
//!
//! The index of a dictionary is a number of parts, each complete in itself, so
//! that building never needs much memory. A part is two files: words with the
//! places of their lists, and the lists: numbers of entries in the index of
//! headwords, each stored as the distance from the previous one.

use crate::{
    crew::each,
    fold::fold,
    index::{put_var, Entry, Index, IndexBuilder},
    io::read_vec,
    Result, Source,
};
use std::ops::Range;
use unicode_normalization::char::is_combining_mark;

/// Postings kept in memory before a part is written.
pub const PART: usize = 6_000_000;
const LONGEST: usize = 40;

/// Words of a text: folded, with their places.
pub fn words(text: &str) -> impl Iterator<Item = (String, Range<usize>)> + '_ {
    let mut at = 0;
    std::iter::from_fn(move || loop {
        let place = word(text, at)?;
        at = place.end;
        let word = fold(&text[place.clone()]);
        if word.len() <= LONGEST * 4 {
            return Some((word, place));
        }
    })
}
/// The first word that begins at `at` or later.
fn word(text: &str, at: usize) -> Option<Range<usize>> {
    let start = at + text[at..].find(letter)?;
    let mut end = start;
    loop {
        // Most letters are known at once.
        end += text.as_bytes()[end..].iter().take_while(|b| b.is_ascii_alphanumeric()).count();
        let mut rest = text[end..].chars();
        let Some(c) = rest.next() else { break };
        // Languages without spaces: every sign is a word.
        let alone = single(c);
        // An apostrophe or a stress mark does not cut a word.
        let inside = letter(c) || is_combining_mark(c) || (matches!(c, '\'' | '’') && rest.as_str().starts_with(letter));
        if alone && end == start {
            return Some(start..start + c.len_utf8());
        }
        if alone || !inside {
            break;
        }
        end += c.len_utf8();
    }
    Some(start..end)
}
/// `char::is_alphanumeric`, which has to search for letters that are not ASCII. Here those of most dictionaries are
/// known at once.
fn letter(c: char) -> bool {
    matches!(c, '\u{400}'..='\u{481}' | '\u{d8}'..='\u{f6}' | '\u{c0}'..='\u{d6}') || c.is_alphanumeric()
}
fn single(c: char) -> bool {
    matches!(c as u32, 0xe00..=0xeff | 0x3040..=0x30ff | 0x3400..=0x9fff | 0x20000..=0x3ffff)
}

/// Different words, each with a number, in the order they come.
#[derive(Default)]
struct Words {
    text: String,
    /// The hash of each, and where it ends.
    all: Vec<(u32, u32)>,
    /// Numbers from 1 on: at the place the hash tells or, if that is taken, after it.
    places: Vec<u32>,
}
impl Words {
    fn len(&self) -> usize {
        self.all.len()
    }
    fn get(&self, n: usize) -> &str {
        let start = if n == 0 { 0 } else { self.all[n - 1].1 };
        &self.text[start as usize..self.all[n].1 as usize]
    }
    fn number(&mut self, word: &str) -> usize {
        if self.places.len() <= 2 * self.all.len() {
            self.places = vec![0; (2 * self.places.len()).max(1 << 10)];
            for n in 0..self.all.len() {
                let at = self.place(self.all[n].0, "");
                self.places[at] = n as u32 + 1;
            }
        }
        let hash = hash(word);
        let at = self.place(hash, word);
        if self.places[at] == 0 {
            self.text.push_str(word);
            self.all.push((hash, self.text.len() as u32));
            self.places[at] = self.all.len() as u32;
        }
        self.places[at] as usize - 1
    }
    /// Where the number of a word is, or can be.
    fn place(&self, hash: u32, word: &str) -> usize {
        let mask = self.places.len() - 1;
        let mut at = hash as usize & mask;
        while let Some(n) = (self.places[at] as usize).checked_sub(1) {
            if self.all[n].0 == hash && self.get(n) == word {
                break;
            }
            at = (at + 1) & mask;
        }
        at
    }
}
fn hash(word: &str) -> u32 {
    let mut hash = 0u64;
    for some in word.as_bytes().chunks(8) {
        let mut eight = [0; 8];
        eight[..some.len()].copy_from_slice(some);
        hash = (hash.rotate_left(5) ^ u64::from_le_bytes(eight)).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    (hash >> 32) as u32
}

/// Most of a text are words that have just been there: so many are at hand as they were written, with their numbers.
/// They need neither folding nor a search.
const FREQUENT: usize = 1 << 12;
type Frequent = (u8, [u8; 23], u32);

/// Entries in which each word stands.
#[derive(Default)]
pub struct PartBuilder {
    words: Words,
    /// The last entry of each word.
    last: Vec<u32>,
    /// Which words an entry has, each of them once, and the entries, with the ends of what they have.
    has: Vec<u32>,
    entries: Vec<(u32, usize)>,
    frequent: Vec<Frequent>,
}
impl PartBuilder {
    pub fn add(&mut self, entry: u32, text: &str) {
        self.frequent.resize(FREQUENT, Default::default());
        let mut at = 0;
        while let Some(place) = word(text, at) {
            at = place.end;
            let word = &text[place];
            let known = &mut self.frequent[hash(word) as usize % FREQUENT];
            let n = if known.1.get(..known.0 as usize) == Some(word.as_bytes()) {
                known.2 as usize
            } else {
                let folded = fold(word);
                if folded.len() > LONGEST * 4 {
                    continue;
                }
                let n = self.words.number(&folded);
                if let Some(text) = known.1.get_mut(..word.len()) {
                    text.copy_from_slice(word.as_bytes());
                    (known.0, known.2) = (word.len() as u8, n as u32);
                }
                n
            };
            if n == self.last.len() {
                self.last.push(!entry);
            }
            if self.last[n] != entry {
                self.last[n] = entry;
                self.has.push(n as u32);
            }
        }
        self.entries.push((entry, self.has.len()));
    }
    /// How many words all entries have.
    pub fn size(&self) -> usize {
        self.has.len()
    }

    /// `ends` are the first words of all shares but the first one.
    fn turn(self, ends: &[String]) -> Turned {
        let mut shares = vec![Vec::new(); ends.len() + 1];
        for n in 0..self.words.len() {
            let word = self.words.get(n);
            shares[ends.partition_point(|end| end.as_str() <= word)].push(n as u32);
        }
        let mut places = vec![0; self.words.len() + 1];
        self.has.iter().for_each(|n| places[*n as usize + 1] += 1);
        for n in 1..places.len() {
            places[n] += places[n - 1];
        }
        let mut entries = vec![0; self.has.len()];
        let mut free = places.clone();
        let mut from = 0;
        for (entry, to) in self.entries {
            for n in &self.has[from..to] {
                let at = &mut free[*n as usize];
                entries[*at as usize] = entry;
                *at += 1;
            }
            from = to;
        }
        Turned { words: self.words, places, entries, shares }
    }
}

/// The same the other way round: which entries a word has.
struct Turned {
    words: Words,
    /// Where those of each word begin, and the end of all.
    places: Vec<u32>,
    entries: Vec<u32>,
    /// Which words belong to each share.
    shares: Vec<Vec<u32>>,
}

/// The words are divided into so many shares, for as many threads as there are.
const SHARES: usize = 8;

/// The words and the lists of a part. Each entry has been read by one of the builders.
pub fn build(parts: Vec<PartBuilder>) -> (Vec<u8>, Vec<u8>) {
    // A few words tell where to divide all of them.
    let few = |p: &PartBuilder| (0..p.words.len()).step_by(p.words.len() / 200 + 1).map(|n| p.words.get(n).to_string()).collect::<Vec<_>>();
    let mut few: Vec<String> = parts.iter().flat_map(few).collect();
    few.sort_unstable();
    let ends: Vec<String> = (1..SHARES).filter_map(|i| few.get(i * few.len() / SHARES).cloned()).collect();

    let parts = each(parts, |part| part.turn(&ends));
    let shares = each((0..=ends.len()).collect(), |share| {
        let mut all: Vec<(&str, &[u32])> = Vec::new();
        for part in &parts {
            let entries = |n: usize| &part.entries[part.places[n] as usize..part.places[n + 1] as usize];
            all.extend(part.shares[share].iter().map(|n| (part.words.get(*n as usize), entries(*n as usize))));
        }
        all.sort_unstable();
        let (mut words, mut lists, mut list) = (Vec::new(), Vec::new(), Vec::new());
        for same in all.chunk_by(|a, b| a.0 == b.0) {
            list.clear();
            same.iter().for_each(|(_, entries)| list.extend_from_slice(entries));
            list.sort_unstable();
            let start = lists.len();
            let mut last = 0;
            for n in &list {
                put_var(&mut lists, (n - last) as u64);
                last = *n;
            }
            words.push((same[0].0, (lists.len() - start) as u64));
        }
        (words, lists)
    });
    let mut words = IndexBuilder::default();
    let mut lists = Vec::with_capacity(shares.iter().map(|s| s.1.len()).sum());
    for (mine, list) in shares {
        let mut start = lists.len() as u64;
        for (word, len) in mine {
            words.add_as(word, word, (start, len));
            start += len;
        }
        lists.extend(list);
    }
    (words.build(), lists)
}

pub struct Part {
    pub words: Index,
    pub lists: Source,
}
impl Part {
    fn list(&self, e: &Entry) -> Result<Vec<u32>> {
        let raw = read_vec(&*self.lists, e.loc.0, e.loc.1)?;
        let mut out = Vec::new();
        let (mut n, mut v, mut shift) = (0u32, 0u32, 0);
        for b in raw {
            v |= ((b & 0x7f) as u32) << shift;
            shift += 7;
            if b < 0x80 {
                n = n.wrapping_add(v);
                out.push(n);
                (v, shift) = (0, 0);
            }
        }
        Ok(out)
    }

    /// Entries that have every word of the query, in order.
    pub fn find(&self, query: &Query) -> Result<Vec<u32>> {
        let mut found: Option<Vec<u32>> = None;
        for term in query.0.iter().flatten() {
            let mut mine = Vec::new();
            if term.open {
                let mut entries = Vec::new();
                self.words.prefix(&term.word, |e| {
                    entries.push(e.own());
                    entries.len() < 2000
                })?;
                for e in entries {
                    mine.extend(self.list(&e)?);
                }
                mine.sort_unstable();
                mine.dedup();
            } else if let Some(e) = self.words.exact(&term.word)?.first() {
                mine = self.list(e)?;
            }
            if let Some(f) = found {
                let mut it = mine.iter().peekable();
                mine = f
                    .into_iter()
                    .filter(|n| {
                        while it.next_if(|m| *m < n).is_some() {}
                        it.peek() == Some(&n)
                    })
                    .collect();
            }
            if mine.is_empty() {
                return Ok(mine);
            }
            found = Some(mine);
        }
        Ok(found.unwrap_or_default())
    }
}

struct Term {
    word: String,
    /// Written with `*`: words may go on.
    open: bool,
}
impl Term {
    /// Whether it is this word, whose letters come one after the other, folded.
    fn fits(&self, mut word: impl Iterator<Item = u8>) -> bool {
        self.word.bytes().all(|b| word.next() == Some(b)) && (self.open || word.next().is_none())
    }
}

/// Words that all have to be there; those in quotes stand together.
pub struct Query(Vec<Vec<Term>>);

impl Query {
    pub fn new(text: &str) -> Query {
        let mut out: Vec<Vec<Term>> = Vec::new();
        let text = text.replace(['«', '»', '“', '”', '„'], "\"");
        for (i, piece) in text.split('"').enumerate() {
            let terms = words(piece).map(|(word, at)| Term { word, open: piece[at.end..].starts_with('*') });
            if i % 2 == 1 {
                out.push(terms.collect());
            } else {
                out.extend(terms.map(|t| vec![t]));
            }
        }
        out.retain(|g| !g.is_empty());
        Query(out)
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Which groups stand where in a text: the number of the first word, the group, and how many words it has.
    fn hits(&self, text: &str) -> Vec<(usize, usize, usize)> {
        let mut hits = Vec::new();
        // The same for those that have begun, with as many words as have been there.
        let mut begun: Vec<(usize, usize, usize)> = Vec::new();
        let (mut at, mut i) = (0, 0);
        while let Some(place) = word(text, at) {
            at = place.end;
            let word = &text[place];
            // Folding takes most of the time, and these need none.
            let plain = word.len() <= LONGEST * 4 && word.is_ascii();
            let folded = if plain { String::new() } else { fold(word) };
            if folded.len() > LONGEST * 4 {
                continue;
            }
            begun.extend((0..self.0.len()).map(|g| (i, g, 0)));
            begun.retain_mut(|(start, g, n)| {
                let (terms, plainly) = (&self.0[*g], word.bytes().filter(|b| *b != b'\'').map(|b| b.to_ascii_lowercase()));
                if !(if plain { terms[*n].fits(plainly) } else { terms[*n].fits(folded.bytes()) }) {
                    return false;
                }
                *n += 1;
                if *n == terms.len() {
                    hits.push((*start, *g, *n));
                }
                *n < terms.len()
            });
            i += 1;
        }
        hits.sort_unstable();
        hits
    }

    /// The place in a text where the words stand closest together. Every second
    /// piece is one of the words. None when quoted words are not side by side.
    pub fn snippet(&self, text: &str) -> Option<Vec<String>> {
        let hits = self.hits(text);
        // The shortest stretch with every group in it.
        let mut best: Option<(usize, usize)> = None;
        let mut seen = vec![0; self.0.len()];
        let (mut left, mut missing) = (0, self.0.len());
        for right in 0..hits.len() {
            let g = hits[right].1;
            missing -= (seen[g] == 0) as usize;
            seen[g] += 1;
            while missing == 0 {
                let far = hits[right].0 - hits[left].0;
                if best.is_none_or(|(a, b)| far < hits[b].0 - hits[a].0) {
                    best = Some((left, right));
                }
                let g = hits[left].1;
                seen[g] -= 1;
                missing += (seen[g] == 0) as usize;
                left += 1;
            }
        }
        let (a, b) = best?;
        let all: Vec<_> = words(text).map(|w| w.1).collect();
        let from = hits[a].0.saturating_sub(6);
        let to = (hits[b].0 + 14).min(hits[a].0 + 40).min(all.len());
        let mut out = vec![String::new()];
        let mut at = if from == 0 { 0 } else { all[from].start };
        if from > 0 {
            out[0].push('…');
        }
        let mut skip = 0;
        for h in &hits {
            if h.0 < from.max(skip) || h.0 >= to {
                continue;
            }
            let end = all[h.0 + h.2 - 1].end;
            let start = all[h.0].start;
            out.last_mut().unwrap().push_str(&text[at..start]);
            out.push(text[start..end].to_string());
            out.push(String::new());
            at = end;
            skip = h.0 + h.2;
        }
        let end = all[to - 1].end.max(at);
        out.last_mut().unwrap().push_str(&text[at..end]);
        if to < all.len() {
            out.last_mut().unwrap().push('…');
        }
        for s in &mut out {
            *s = s.replace('\n', " ");
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashSet, sync::Arc};

    #[test]
    fn cuts_words() {
        let w = |t: &str| words(t).map(|w| w.0).collect::<Vec<_>>();
        assert_eq!(w("Don't stop-me, ко\u{301}шка 日本!x"), ["dont", "stop", "me", "кошка", "日", "本", "x"]);
        assert!(w(" ,.").is_empty());
    }

    #[test]
    fn finds_and_shows() {
        let texts = ["the quick brown fox", "a fox that is quick", "quickly the brown dog", "nothing"];
        let mut b = PartBuilder::default();
        texts.iter().enumerate().for_each(|(i, t)| b.add(i as u32 * 300, t));
        let (words, lists) = build(vec![b]);
        let part = Part { words: Index::open(Arc::new(words)).unwrap(), lists: Arc::new(lists) };
        let find = |q: &str| part.find(&Query::new(q)).unwrap();
        assert_eq!(find("Fox quick"), [0, 300]);
        assert_eq!(find("quick*"), [0, 300, 600]);
        assert_eq!(find("quick* brown"), [0, 600]);
        assert!(find("quick cat").is_empty());
        let show = |q: &str, t: &str| Query::new(q).snippet(t).map(|s| s.join("|"));
        assert_eq!(show("fox quick", texts[1]).unwrap(), "a |fox| that is |quick|");
        assert_eq!(show("\"quick brown\"", texts[0]).unwrap(), "the |quick brown| fox");
        assert_eq!(show("\"quick fox\"", texts[0]), None);
        assert_eq!(show("\"DONT stop*\" e\u{301}te", "I don't stopped l'\u{e9}t\u{e9}; Don't Stopping \u{c9}TE").unwrap(), "I |don't stopped| l'\u{e9}t\u{e9}; |Don't Stopping| |\u{c9}TE|");
        assert_eq!(show("\"b b\" b", "a b b b").unwrap(), "a |b b| |b|");
        let long = format!("{} fox {} quick fox {}", "a ".repeat(50), "b ".repeat(50), "c ".repeat(50));
        assert_eq!(show("fox quick", &long).unwrap(), "…b b b b b b  |quick| |fox| c c c c c c c c c c c c c…");
    }

    #[test]
    fn many_words_and_several_builders() {
        // Some are written in several ways, some are long, some too long.
        let word = |n: u32| match n % 5 {
            0 => format!("word{n}"),
            1 => format!("WORD{}", n - 1),
            2 => format!("Слово{n}"),
            3 => format!("é{}", "long".repeat(n as usize % 61)),
            _ => format!("o'word {n}"),
        };
        let text = |entry: u32| (0..30).map(|i| word((entry * 7919 + i * i * 31) % 6000)).collect::<Vec<_>>().join(", ");
        let part = |builders: u32| {
            let mut all: Vec<_> = (0..builders).map(|_| PartBuilder::default()).collect();
            (0..2000).for_each(|entry| all[(entry * 7 % builders) as usize].add(entry, &text(entry)));
            build(all)
        };
        let (names, lists) = part(1);
        assert!((names.clone(), lists.clone()) == part(3));
        let part = Part { words: Index::open(Arc::new(names)).unwrap(), lists: Arc::new(lists) };
        let has: Vec<HashSet<String>> = (0..2000).map(|entry| words(&text(entry)).map(|w| w.0).collect()).collect();
        for n in (0..6000).step_by(37) {
            let query = word(n);
            let wanted: Vec<String> = words(&query).map(|w| w.0).collect();
            let fits = |entry: &u32| !wanted.is_empty() && wanted.iter().all(|w| has[*entry as usize].contains(w));
            let expected: Vec<u32> = (0..2000).filter(fits).collect();
            assert_eq!(part.find(&Query::new(&query)).unwrap(), expected, "{query}");
        }
    }
}
