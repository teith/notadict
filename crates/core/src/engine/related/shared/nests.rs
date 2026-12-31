//! A list of relatives as a nest: which of them each word is made of. See [`crate::related::nest`].

use super::*;
use crate::{crew::each, related::nest::Member, related::origins::Stated};

/// What a dictionary states of an origin says something from here on.
const STATES: f32 = 0.2;

impl Engine {
    /// What is known of words of a language, as its web has them, for a [`Nest`](crate::related::nest::Nest).
    pub fn members(&self, lang: &str, words: &[String]) -> Vec<Member> {
        let Some(web) = self.web_of(lang) else { return vec![] };
        let notes = self.notes();
        let books: Vec<Stated> = self.active().into_iter().filter(|d| notes.has(lang, &d.0.id)).filter_map(|d| self.stated(&d.0)).filter(|s| !s.lists_forms()).collect();
        let plain: Vec<String> = words.iter().map(|w| net::plain_text(w)).collect();
        let at: HashMap<&str, usize> = plain.iter().enumerate().map(|(i, w)| (&w[..], i)).collect();
        let mut names: HashMap<String, u32> = HashMap::new();
        let stated = each(books.iter().collect(), |b: &Stated| plain.iter().map(|w| b.of(w)).collect::<Vec<_>>());
        web.among(words).into_iter().zip(words).enumerate().map(|(i, (m, word))| {
            let (heard, row) = m.unwrap_or_default();
            let mut new = Member { word: word.encode_utf16().collect(), heard, row, ..Member::default() };
            for marks in stated.iter().map(|b| &b[i]).filter(|m| m.iter().any(|m| m.1 >= STATES)) {
                new.books += 1.0;
                for (name, rate) in marks.iter().filter(|m| m.1 >= STATES) {
                    match at.get(&name[..]) {
                        Some(a) if *a == i => {}
                        Some(a) => match new.names.iter_mut().find(|n| n.0 == *a) {
                            Some(n) => (n.1, n.2) = (n.1.max(*rate), n.2 + 1.0),
                            None => new.names.push((*a, *rate, 1.0)),
                        },
                        None => {
                            let next = names.len() as u32;
                            let id = *names.entry(name.clone()).or_insert(next);
                            match new.origin.iter_mut().find(|o| o.0 == id) {
                                Some(o) => o.1 = o.1.max(*rate),
                                None => new.origin.push((id, *rate)),
                            }
                        }
                    }
                }
            }
            new.origin.sort_unstable_by_key(|o| o.0);
            new
        }).collect()
    }
}
