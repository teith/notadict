//! For `research/shared/abroad`: words of different languages that dictionaries translate by one another. The table of letters in
//! [`crate::related::abroad`] is learned from these pairs.

use super::{abroad::letters, *};
use crate::related::abroad::Letters;
use std::{collections::hash_map::DefaultHasher, hash::{Hash, Hasher}, io::Write};

/// Pairs of words of two languages, and how many dictionaries have each. Of too many those stay that have the smallest hashes.
struct Sample {
    most: usize,
    limit: u64,
    pairs: HashMap<u64, ([String; 2], u32)>,
}
impl Sample {
    fn add(&mut self, hash: u64, words: [&str; 2]) {
        if hash >= self.limit {
            return;
        }
        self.pairs.entry(hash).or_insert_with(|| (words.map(String::from), 0)).1 += 1;
        if self.pairs.len() > 2 * self.most {
            self.cut();
        }
    }
    fn cut(&mut self) {
        let mut all: Vec<u64> = self.pairs.keys().copied().collect();
        if all.len() > self.most {
            self.limit = *all.select_nth_unstable(self.most).1;
            self.pairs.retain(|h, _| *h < self.limit);
        }
    }
}
/// A single word as the table has it, if its letters tell of its sounds.
fn single(lang: &str, word: &str) -> Option<String> {
    Some(letters(lang, word)).filter(|w| w.chars().all(char::is_alphabetic) && Letters::own().odds(w, w).is_some())
}

impl Engine {
    /// Writes lines of a language, a word, another language, a word, and how many dictionaries translate the one by the other: `most` for each
    /// two languages at most. A translation counts if some dictionary has it as a word of its language.
    pub(in crate::engine) fn translations(&self, out: &str, most: usize, threads: usize) -> Result<Value> {
        let mut dicts: Vec<Of> = self.active().into_iter().filter(|(info, _)| info.words < MOST && self.complete(info)).map(|(info, live)| {
            let (from, to) = (info.meta.from.clone(), info.meta.to.clone());
            Of { told: from.is_empty(), info, live, from, to, weight: 1.0, shift: 0, only: None }
        }).collect();
        self.tell_languages(&mut dicts, threads);
        let mut all: BTreeMap<[&str; 2], Sample> = BTreeMap::new();
        for to in dicts.iter().filter(|d| !d.from.is_empty() && d.from != d.to).map(|d| &d.to[..]).collect::<BTreeSet<_>>() {
            let (own, into): (Vec<&Of>, Vec<&Of>) = (dicts.iter().filter(|d| d.from == to).collect(), dicts.iter().filter(|d| d.to == to && d.from != to && !d.from.is_empty()).collect());
            let words: HashMap<u64, String> = each(threads, own.len(), |i| {
                let mut some = Vec::new();
                let _ = own[i].live.words().walk(0, |n, e| {
                    let word = if own[i].has(n) { single(to, e.word) } else { None };
                    some.extend(word.map(|w| (text(Space::Said, bare(e.fold)), w)));
                    true
                });
                some
            }).into_iter().flatten().collect();
            for part in into.chunks(threads.max(1)) {
                let found = each(threads, part.len(), |i| {
                    let d = part[i];
                    let mut heads: HashMap<u32, String> = HashMap::new();
                    let _ = d.live.words().walk(0, |n, e| {
                        heads.extend(Some(n).filter(|n| d.has(*n)).and_then(|n| Some((n, single(&d.from, e.word)?))));
                        true
                    });
                    let mut pairs: HashMap<u64, [String; 2]> = HashMap::new();
                    self.heard(d, &[], &mut |key, entry, note| {
                        if note.is_none_or(|n| unspelled(n).0 & 3 == WEAK) {
                            return;
                        }
                        if let Some((head, word)) = heads.get(&entry).zip(words.get(&key)) {
                            let two = if d.from[..] < *to { [head, word] } else { [word, head] };
                            let mut h = DefaultHasher::new();
                            two.hash(&mut h);
                            pairs.entry(h.finish()).or_insert_with(|| two.map(String::from));
                        }
                    });
                    pairs
                });
                for (d, pairs) in part.iter().zip(found) {
                    let langs = if d.from[..] < *to { [&d.from[..], to] } else { [to, &d.from[..]] };
                    let sample = all.entry(langs).or_insert_with(|| Sample { most, limit: u64::MAX, pairs: HashMap::new() });
                    pairs.iter().for_each(|(h, w)| sample.add(*h, [&w[0], &w[1]]));
                }
            }
            done(&format!("{to}: {} words, {} dictionaries lead there", words.len(), into.len()));
        }
        let (mut out, mut told) = (std::io::BufWriter::new(std::fs::File::create(out)?), 0);
        for ([a, b], sample) in &mut all {
            sample.cut();
            let mut lines: Vec<_> = sample.pairs.values().collect();
            lines.sort_unstable();
            for ([x, y], n) in lines {
                writeln!(out, "{a}\t{x}\t{b}\t{y}\t{n}")?;
                told += 1;
            }
        }
        Ok(json!({ "pairs": told, "languages": all.len() }))
    }
}
