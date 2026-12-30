//! For experiments: words of one meaning, as the translations of all dictionaries show them. See docs/SHARED.md.
//!
//! "Umzug" and "Schachzug" are both "move" in English, and one word nowhere else. "Umzug" and "Übersiedlung" are one in
//! French, Czech and Finnish too. The more languages do not tell two words apart, the closer their meanings are. How many
//! dictionaries say so matters less: those that lead to one language are all misled by the same word of it.
//!
//! The words are parted by the translations that they share with the word asked for. "Zug" is "train" with "Eisenbahn", a
//! draught with "Durchzug", and a move in a game with "Schachzug": so its meanings show themselves, and no article has to
//! tell them.

use super::shared::{gather, share, text_of, word_of, Pairs, KIND};
use std::cmp::Ordering;

/// A translation that more words have says nothing of them.
const CROWD: usize = 300;
/// So many are kept for a word.
const MOST: usize = 40;
/// How much a translation says by its place in the article. The last ones stand beside a longer phrase.
const PLACES: [f32; 4] = [1.0, 0.8, 0.6, 0.4];
/// A dictionary that calls two words synonyms is worth so many languages.
const NAMED: u16 = 2;
/// Words belong to one meaning if they have so much of what they share with the word in common, on average.
const ALIKE: f32 = 0.12;
/// How sure a word has a translation, in the bits that are left beside its number.
const SURE: u32 = 10;
const FULL: f32 = 1023.0;

/// What a dictionary says: its facts, how much it counts, and the number of the language that it leads to.
pub struct Source<'a> {
    pub facts: &'a [u64],
    pub weight: f32,
    pub to: usize,
}

/// What all dictionaries that lead to one language say together.
#[derive(Default)]
struct Told {
    /// How many words each text has, these one after another, each with how sure it is, and how rare each text is.
    counts: Vec<u32>,
    words: Vec<u32>,
    rare: Vec<f32>,
}
impl Told {
    fn new(words: usize, sources: &[&Source]) -> Told {
        const LOW: u64 = (1 << KIND) - 1;
        let mut all: Vec<u64> = Vec::with_capacity(sources.iter().map(|s| s.facts.len()).sum());
        for s in sources {
            let sure = PLACES.map(|p| (s.weight * p * LOW as f32).round() as u64);
            all.extend(s.facts.iter().map(|f| f & !LOW | sure[(f & 3) as usize]));
        }
        all.sort_unstable();
        let mut heard = vec![0u64; words.div_ceil(64)];
        all.iter().for_each(|f| heard[word_of(*f) as usize / 64] |= 1 << (word_of(*f) % 64));
        let heard = heard.iter().map(|x| x.count_ones()).sum::<u32>() as f32;
        let mut told = Told::default();
        for text in all.chunk_by(|a, b| text_of(*a) == text_of(*b)) {
            let before = told.words.len();
            for same in text.chunk_by(|a, b| a >> KIND == b >> KIND) {
                let not = same.iter().map(|f| 1.0 - 0.9 * (f & LOW) as f32 / LOW as f32).product::<f32>();
                told.words.push(word_of(same[0]) << SURE | ((1.0 - not) * FULL).round() as u32);
            }
            let n = told.words.len() - before;
            if (2..=CROWD).contains(&n) {
                told.counts.push(n as u32);
                told.rare.push((heard / n as f32).ln());
            } else {
                told.words.truncate(before);
            }
        }
        told.words.shrink_to_fit();
        told
    }
}
/// The same of all languages, one after another.
struct Said {
    /// Where the texts of each language begin.
    langs: Vec<u32>,
    /// Where the texts of each word begin, and these.
    at: Vec<u32>,
    texts: Vec<u32>,
    /// Where the words of each text begin, and these.
    from: Vec<u32>,
    words: Vec<u32>,
    rare: Vec<f32>,
}
impl Said {
    fn new(words: usize, told: Vec<Told>) -> Said {
        let sum = |of: fn(&Told) -> usize| told.iter().map(of).sum::<usize>();
        let (texts, all) = (sum(|t| t.rare.len()), sum(|t| t.words.len()));
        let mut said = Said { langs: vec![0], at: vec![0; words + 1], texts: vec![0; all], from: Vec::with_capacity(texts + 1), words: Vec::with_capacity(all), rare: Vec::with_capacity(texts) };
        said.from.push(0);
        for t in told {
            for n in t.counts {
                said.from.push(said.from[said.from.len() - 1] + n);
            }
            said.words.extend(t.words);
            said.rare.extend(t.rare);
            said.langs.push(said.rare.len() as u32);
        }
        said.words.iter().for_each(|w| said.at[(w >> SURE) as usize + 1] += 1);
        (0..words).for_each(|i| said.at[i + 1] += said.at[i]);
        let mut next = said.at.clone();
        for t in 0..said.rare.len() {
            for w in &said.words[said.from[t] as usize..said.from[t + 1] as usize] {
                let to = &mut next[(w >> SURE) as usize];
                said.texts[*to as usize] = t as u32;
                *to += 1;
            }
        }
        said
    }
    /// For each text of a word all others that have it: the number of the language, that of the text, the word, and how much the text says.
    fn each(&self, w: usize, f: &mut dyn FnMut(usize, u32, usize, f32)) {
        let sure = |x: u32| x & ((1 << SURE) - 1);
        let mut lang = 0;
        for t in &self.texts[self.at[w] as usize..self.at[w + 1] as usize] {
            while self.langs[lang + 1] <= *t {
                lang += 1;
            }
            let group = &self.words[self.from[*t as usize] as usize..self.from[*t as usize + 1] as usize];
            let own = group.iter().find(|x| (**x >> SURE) as usize == w).map_or(0, |x| sure(*x));
            for x in group.iter().filter(|x| (**x >> SURE) as usize != w) {
                f(lang, *t, (x >> SURE) as usize, self.rare[*t as usize] * own.min(sure(*x)) as f32 / FULL);
            }
        }
    }
}

/// A word of the same meaning as another one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Other {
    pub word: u32,
    /// How many languages do not tell the two apart.
    pub languages: u8,
    /// Whether a dictionary calls them synonyms.
    pub named: bool,
    /// Those with one number share a meaning of the word.
    pub sense: u8,
}
/// For each word the closest others, the best first.
#[derive(Default)]
pub struct Same {
    at: Vec<u32>,
    to: Vec<Other>,
}
impl Same {
    pub fn of(&self, w: u32) -> &[Other] {
        let end = |i: usize| self.at.get(i).map_or(self.to.len(), |x| *x as usize);
        &self.to[end(w as usize)..end(w as usize + 1)]
    }
    pub fn len(&self) -> usize {
        self.to.len()
    }
    pub fn is_empty(&self) -> bool {
        self.to.is_empty()
    }
}

/// What a thread knows of all words beside the one that it is at.
struct Desk {
    says: Vec<f32>,
    /// How many languages, and what is given for dictionaries that name them.
    votes: Vec<u16>,
    /// The last language that has spoken for a word; then its place in the list.
    last: Vec<u8>,
    seen: Vec<u32>,
    /// The words that it was at, how many others each has, and these.
    counts: Vec<(u32, u32)>,
    out: Vec<Other>,
}

/// `synonyms`, `opposites`: how many dictionaries call two words so.
pub fn find(words: usize, sources: &[Source], synonyms: &Pairs<u8>, opposites: &Pairs<u8>, threads: usize) -> Same {
    let languages = sources.iter().map(|s| s.to + 1).max().unwrap_or(0);
    let mut of: Vec<Vec<&Source>> = vec![vec![]; languages];
    sources.iter().for_each(|s| of[s.to].push(s));
    of.retain(|s| !s.is_empty());
    of.truncate(u8::MAX as usize - 1);
    let mut told = gather(share(threads, of.len(), 1, Vec::new, |out, i| out.push((i, Told::new(words, &of[i])))));
    told.sort_by_key(|s| s.0);
    let said = Said::new(words, told.into_iter().map(|t| t.1).collect());
    let start = || Desk { says: vec![0.0; words], votes: vec![0; words], last: vec![0; words], seen: vec![], counts: vec![], out: vec![] };
    let desks = share(threads, words, 256, start, |d, w| {
        said.each(w, &mut |l, _, o, says| {
            if d.votes[o] == 0 {
                d.seen.push(o as u32);
            }
            if d.last[o] != l as u8 + 1 {
                d.last[o] = l as u8 + 1;
                d.votes[o] += 1;
            }
            d.says[o] += says;
        });
        for (o, n) in synonyms.of(w as u32).filter(|x| x.0 as usize != w) {
            if d.votes[o as usize] == 0 {
                d.seen.push(o);
            }
            d.votes[o as usize] += NAMED * n as u16;
        }
        // Dictionaries that take one for the other are fewer than those that do not.
        let against = |o: &(u32, u8)| o.1 >= synonyms.get(w as u32, o.0).unwrap_or(0);
        opposites.of(w as u32).filter(against).for_each(|(o, _)| d.votes[o as usize] = 0);
        let (says, votes) = (&d.says, &d.votes);
        let better = |a: &u32, b: &u32| {
            let (a, b) = (*a as usize, *b as usize);
            votes[b].cmp(&votes[a]).then(says[b].total_cmp(&says[a])).then(a.cmp(&b))
        };
        let mut best: Vec<u32> = d.seen.iter().copied().filter(|o| votes[*o as usize] > 0).collect();
        if best.len() > MOST {
            best.select_nth_unstable_by(MOST, better);
            best.truncate(MOST);
        }
        best.sort_unstable_by(better);
        d.seen.iter().for_each(|o| d.last[*o as usize] = 0);
        best.iter().enumerate().for_each(|(i, o)| d.last[*o as usize] = i as u8 + 1);
        let mut shared: Vec<Vec<(u32, f32)>> = vec![vec![]; best.len()];
        if best.len() > 1 {
            said.each(w, &mut |_, t, o, says| {
                if let Some(i) = (d.last[o] as usize).checked_sub(1) {
                    shared[i].push((t, says));
                }
            });
        }
        if !best.is_empty() {
            let row = best.iter().zip(senses(&shared)).map(|(o, sense)| {
                let named = synonyms.get(w as u32, *o).unwrap_or(0) as u16;
                Other { word: *o, languages: (d.votes[*o as usize] - NAMED * named) as u8, named: named > 0, sense }
            });
            d.out.extend(row);
            d.counts.push((w as u32, best.len() as u32));
        }
        for o in d.seen.drain(..) {
            let o = o as usize;
            (d.says[o], d.votes[o], d.last[o]) = (0.0, 0, 0);
        }
    });
    drop(said);
    let rows: Vec<(Vec<(u32, u32)>, Vec<Other>)> = desks.into_iter().map(|d| (d.counts, d.out)).collect();
    let mut at = vec![0u32; words + 1];
    rows.iter().flat_map(|r| &r.0).for_each(|(w, n)| at[*w as usize + 1] = *n);
    (0..words).for_each(|i| at[i + 1] += at[i]);
    let mut to = vec![Other { word: 0, languages: 0, named: false, sense: 0 }; at[words] as usize];
    for (counts, others) in rows {
        let mut from = 0;
        for (w, n) in counts {
            let start = at[w as usize] as usize;
            to[start..start + n as usize].copy_from_slice(&others[from..from + n as usize]);
            from += n as usize;
        }
    }
    Same { at, to }
}

/// Parts words by what each of them shares with the word asked for, texts in their order: groups are joined as long as
/// their words have enough in common on average. The first word is always in group 0, and so on.
fn senses(of: &[Vec<(u32, f32)>]) -> Vec<u8> {
    let n = of.len();
    let sum: Vec<f32> = of.iter().map(|x| x.iter().map(|y| y.1).sum()).collect();
    let mut like = vec![0.0f32; n * n];
    for i in 0..n {
        for j in 0..i {
            let (mut a, mut b, mut both) = (&of[i][..], &of[j][..], 0.0);
            while let ([x, more_a @ ..], [y, more_b @ ..]) = (a, b) {
                match x.0.cmp(&y.0) {
                    Ordering::Less => a = more_a,
                    Ordering::Greater => b = more_b,
                    Ordering::Equal => {
                        both += x.1.min(y.1);
                        (a, b) = (more_a, more_b);
                    }
                }
            }
            let part = both / sum[i].min(sum[j]).max(1e-6);
            (like[i * n + j], like[j * n + i]) = (part, part);
        }
    }
    // For each word the first one of its group, and how many are in the group of each.
    let (mut group, mut size): (Vec<usize>, Vec<f32>) = (0..n).map(|i| (i, 1.0)).unzip();
    loop {
        let mut best = (ALIKE, 0, 0);
        for i in (0..n).filter(|i| size[*i] > 0.0) {
            for j in (i + 1..n).filter(|j| size[*j] > 0.0) {
                if like[i * n + j] > best.0 {
                    best = (like[i * n + j], i, j);
                }
            }
        }
        let (_, i, j) = best;
        if i == j {
            break;
        }
        for m in 0..n {
            let mean = (size[i] * like[i * n + m] + size[j] * like[j * n + m]) / (size[i] + size[j]);
            (like[i * n + m], like[m * n + i]) = (mean, mean);
        }
        size[i] += size[j];
        size[j] = 0.0;
        group.iter_mut().filter(|g| **g == j).for_each(|g| *g = i);
    }
    let mut firsts: Vec<usize> = Vec::new();
    let mut number = |g: usize| {
        firsts.iter().position(|f| *f == g).unwrap_or_else(|| {
            firsts.push(g);
            firsts.len() - 1
        }) as u8
    };
    group.into_iter().map(&mut number).collect()
}

#[cfg(test)]
mod tests {
    use super::super::shared::{fact, joined};
    use super::*;

    fn facts(all: &[(u64, u32)]) -> Vec<u64> {
        let mut all: Vec<u64> = all.iter().map(|(text, w)| fact(*text, *w, 0)).collect();
        all.sort_unstable();
        all
    }

    #[test]
    fn languages_count_and_not_dictionaries() {
        // 0 Umzug, 1 Schachzug, 2 Übersiedlung, 3 Bewegung, 4 a word that has nothing in common with them.
        let english = facts(&[(7, 0), (7, 1), (7, 3), (8, 2), (9, 4), (10, 4)]);
        let french = facts(&[(1, 0), (1, 2), (2, 1), (3, 3), (5, 4)]);
        let czech = facts(&[(4, 0), (4, 2), (6, 1), (6, 3), (3, 4)]);
        let source = |facts, to| Source { facts, weight: 1.0, to };
        let all = [source(&english[..], 0), source(&english[..], 0), source(&english[..], 0), source(&french[..], 1), source(&czech[..], 3)];
        let none = joined(6, vec![]);
        let same = find(6, &all, &none, &none, 2);
        let row = |same: &Same, w| same.of(w).iter().map(|x| (x.word, x.languages)).collect::<Vec<_>>();
        assert_eq!(row(&same, 0), [(2, 2), (1, 1), (3, 1)]);
        assert_eq!(row(&same, 1), [(3, 2), (0, 1)]);
        assert!(same.of(4).is_empty() && same.of(5).is_empty());
        assert_eq!(same.len(), 3 + 2 + 1 + 2);
        // "Move" is another meaning than the one that the French and the Czechs know.
        assert_eq!(same.of(0).iter().map(|x| x.sense).collect::<Vec<_>>(), [0, 1, 1]);
        // What a dictionary calls so stands higher, what one calls the opposite is not there.
        let same = find(6, &all, &joined(6, vec![3, 5]), &joined(6, vec![2]), 1);
        assert_eq!(row(&same, 0), [(3, 1), (5, 0), (1, 1)]);
        assert_eq!(same.of(0).iter().map(|x| x.named).collect::<Vec<_>>(), [true, true, false]);
        assert_eq!(row(&same, 5), [(0, 0)]);
    }

    #[test]
    fn meanings_part() {
        let of = [vec![(1, 5.0), (2, 4.0)], vec![(7, 5.0), (8, 1.0)], vec![(2, 6.0)], vec![(1, 1.0), (7, 5.0)], vec![]];
        assert_eq!(senses(&of), [0, 1, 0, 1, 2]);
        assert!(senses(&[]).is_empty());
    }
}
