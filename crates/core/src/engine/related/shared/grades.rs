//! All changes of the roots of a language, for a table. See [`crate::related::web::Grades`].

use super::{steps::threads, verdicts, *};
use crate::{crew::each, related::web::Grades};

/// So many dictionaries are asked how they write words, those with the most of them.
const ASKED: usize = 8;

/// Most of those that have a word write it so, and its letters have these marks.
#[derive(Clone)]
pub(super) struct Written {
    pub word: String,
    pub marks: Marks,
}

impl Engine {
    /// How one dictionary writes those of these words that it has articles about. Nothing of a word that it has as two: "fordern" and "fördern". `keys`: as
    /// its list may have them, in order, each with the number of the word.
    fn writes(&self, open: &Open, live: &Live, words: &[String], keys: &[(String, usize)]) -> Vec<Option<Written>> {
        let mut out: Vec<Option<Written>> = vec![None; words.len()];
        let mut two = vec![false; words.len()];
        let list: Vec<&str> = keys.iter().map(|k| &k.0[..]).collect();
        let _ = live.words().numbered(&list, |at, n, e| {
            let w = keys[at].1;
            if !open.roots.mains.has(n) || !whole(e.word) {
                return;
            }
            let Some(marks) = twins::marks(e.word, &words[w].encode_utf16().collect::<Vec<_>>()) else { return };
            let word = match open.large.get(n as usize) {
                Some(&bits) if bits != 0 && bits != OTHERWISE => with_capitals(e.word, bits),
                _ => e.word.to_string(),
            };
            match &mut out[w] {
                Some(own) if own.marks != marks => two[w] = true,
                // "essen", not "Essen".
                Some(own) if own.word.starts_with(char::is_uppercase) && !word.starts_with(char::is_uppercase) => own.word = word,
                Some(_) => {}
                new => *new = Some(Written { word, marks }),
            }
        });
        out.iter_mut().zip(two).filter(|x| x.1).for_each(|x| *x.0 = None);
        out
    }
    /// How most of the dictionaries of a language write these words, if any of them has an article about it.
    pub(super) fn written(&self, lang: &str, words: &[String], among: &HashSet<String>) -> Vec<Option<Written>> {
        let notes = self.notes();
        let mut books: Vec<(Arc<Open>, Arc<Live>)> = self.active().into_iter().filter(|d| among.contains(&d.0.id) && notes.has(lang, &d.0.id)).filter_map(|d| Some((self.open_related(&d.0, &d.1)?, d.1))).collect();
        books.sort_by_key(|b| std::cmp::Reverse(b.0.count));
        books.truncate(ASKED);
        // "ß" is "ss" in a web.
        let sharp = |w: &str| w.contains("ss").then(|| w.replace("ss", "ß"));
        let mut keys: Vec<(String, usize)> = words.iter().enumerate().flat_map(|(i, w)| { let w = net::plain_text(w); [sharp(&w).map(|s| (s, i)), Some((w, i))] }).flatten().collect();
        keys.sort_unstable();
        let all = each(books, |(open, live)| self.writes(&open, &live, words, &keys));
        (0..words.len()).map(|i| {
            let there = || all.iter().filter_map(|a| a[i].as_ref());
            let marks = most(there().map(|w| w.marks))?;
            Some(Written { word: most(there().filter(|w| w.marks == marks).map(|w| w.word.clone()))?, marks })
        }).collect()
    }
    /// The changes of the roots of a language, those of the vowels and of the consonants after them, each with how many roots show it and with two
    /// words of some of these. Empty for a language that has none or no web.
    pub(in crate::engine) fn related_grades(&self, lang: &str, among: &HashSet<String>) -> Result<Value> {
        let Some(web) = self.web_of(lang) else { return Ok(json!([])) };
        let mut grades: Grades = web.grades(threads()).unwrap_or_default();
        let parted = verdicts::parted(&self.said_of(lang), &web);
        grades.retain(|a, b| !parted.contains(&[a, b].map(String::from)));
        let written = self.written(lang, &grades.words, among);
        let marks: Vec<Option<Marks>> = written.iter().map(|w| w.as_ref().map(|w| w.marks)).collect();
        let text = |i: &usize| written[*i].as_ref().map(|w| &w.word[..]);
        Ok(grades.table(|e| web.is_ending(e), &marks).iter().map(|c| json!({ "vowels": c.vowels, "turn": c.turn, "roots": c.roots, "sure": c.sure, "pairs": c.pairs.iter().map(|p| p.each_ref().map(text)).collect::<Vec<_>>() })).collect())
    }
}
/// The one that comes most often, of several the first one.
fn most<T: PartialEq>(all: impl Iterator<Item = T>) -> Option<T> {
    let mut count: Vec<(T, usize)> = Vec::new();
    for x in all {
        match count.iter_mut().find(|c| c.0 == x) {
            Some(c) => c.1 += 1,
            None => count.push((x, 1)),
        }
    }
    count.into_iter().rev().max_by_key(|c| c.1).map(|c| c.0)
}
