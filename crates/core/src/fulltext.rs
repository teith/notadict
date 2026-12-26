//! Search in the text of articles.
//!
//! The index of a dictionary is a number of parts, each complete in itself, so
//! that building never needs much memory. A part is two files: words with the
//! places of their lists, and the lists: numbers of entries in the index of
//! headwords, each stored as the distance from the previous one.

use crate::{
    fold::fold,
    index::{put_var, Entry, Index, IndexBuilder},
    io::read_vec,
    Result, Source,
};
use std::collections::HashMap;

/// Postings kept in memory before a part is written.
const PART: usize = 6_000_000;
const LONGEST: usize = 40;

/// Words of a text: folded, with their places.
pub fn words(text: &str) -> impl Iterator<Item = (String, std::ops::Range<usize>)> + '_ {
    let mut at = 0;
    std::iter::from_fn(move || loop {
        let start = at + text[at..].find(char::is_alphanumeric)?;
        let first = text[start..].chars().next()?;
        let mut end = start + first.len_utf8();
        // Languages without spaces: every sign is a word.
        if !single(first) {
            for (i, c) in text[end..].char_indices() {
                // An apostrophe or a stress mark does not cut a word.
                let inside = c.is_alphanumeric() || unicode_normalization::char::is_combining_mark(c) || (matches!(c, '\'' | '’') && text[end + i + c.len_utf8()..].starts_with(char::is_alphanumeric));
                if !inside || single(c) {
                    end += i;
                    break;
                }
                if end + i + c.len_utf8() == text.len() {
                    end = text.len();
                    break;
                }
            }
        }
        at = end;
        let word = fold(&text[start..end]);
        if word.len() <= LONGEST * 4 {
            return Some((word, start..end));
        }
    })
}
fn single(c: char) -> bool {
    matches!(c as u32, 0xe00..=0xeff | 0x3040..=0x30ff | 0x3400..=0x9fff | 0x20000..=0x3ffff)
}

#[derive(Default)]
pub struct PartBuilder {
    lists: HashMap<String, Vec<u32>>,
    size: usize,
}
impl PartBuilder {
    pub fn add(&mut self, entry: u32, text: &str) {
        for (word, _) in words(text) {
            match self.lists.get_mut(&word) {
                Some(l) if l.last() == Some(&entry) => continue,
                Some(l) => l.push(entry),
                None => {
                    self.lists.insert(word, vec![entry]);
                }
            }
            self.size += 1;
        }
    }
    pub fn full(&self) -> bool {
        self.size >= PART
    }
    pub fn is_empty(&self) -> bool {
        self.lists.is_empty()
    }
    /// The words and the lists.
    pub fn build(self) -> (Vec<u8>, Vec<u8>) {
        let mut words = IndexBuilder::default();
        let mut lists = Vec::new();
        for (word, mut list) in self.lists {
            list.sort_unstable();
            let start = lists.len();
            let mut last = 0;
            for n in list {
                put_var(&mut lists, (n - last) as u64);
                last = n;
            }
            words.add_as(&word, &word, (start as u64, (lists.len() - start) as u64));
        }
        (words.build(), lists)
    }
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
    fn fits(&self, word: &str) -> bool {
        if self.open { word.starts_with(&self.word) } else { word == self.word }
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

    /// The place in a text where the words stand closest together. Every second
    /// piece is one of the words. None when quoted words are not side by side.
    pub fn snippet(&self, text: &str) -> Option<Vec<String>> {
        let all: Vec<_> = words(text).collect();
        // Which group a word may begin, for every word of the text.
        let mut hits: Vec<(usize, usize, usize)> = Vec::new();
        for i in 0..all.len() {
            for (g, terms) in self.0.iter().enumerate() {
                if terms.len() <= all.len() - i && terms.iter().zip(&all[i..]).all(|(t, w)| t.fits(&w.0)) {
                    hits.push((i, g, terms.len()));
                }
            }
        }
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
        let from = hits[a].0.saturating_sub(6);
        let to = (hits[b].0 + 14).min(hits[a].0 + 40).min(all.len());
        let mut out = vec![String::new()];
        let mut at = if from == 0 { 0 } else { all[from].1.start };
        if from > 0 {
            out[0].push('…');
        }
        let mut skip = 0;
        for h in &hits {
            if h.0 < from.max(skip) || h.0 >= to {
                continue;
            }
            let end = all[h.0 + h.2 - 1].1.end;
            let start = all[h.0].1.start;
            out.last_mut().unwrap().push_str(&text[at..start]);
            out.push(text[start..end].to_string());
            out.push(String::new());
            at = end;
            skip = h.0 + h.2;
        }
        let end = all[to - 1].1.end.max(at);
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
    use std::sync::Arc;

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
        let (words, lists) = b.build();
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
        let long = format!("{} fox {} quick fox {}", "a ".repeat(50), "b ".repeat(50), "c ".repeat(50));
        assert_eq!(show("fox quick", &long).unwrap(), "…b b b b b b  |quick| |fox| c c c c c c c c c c c c c…");
    }
}
