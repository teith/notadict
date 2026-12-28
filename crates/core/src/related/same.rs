//! For experiments: words of one meaning, as the translations of all dictionaries show them. See docs/SHARED.md.
//!
//! "Umzug" and "Schachzug" are both "move" in English, and one word nowhere else. "Umzug" and "Übersiedlung" are one in
//! French, Czech and Finnish too. The more languages do not tell two words apart, the closer their meanings are. How many
//! dictionaries say so matters less: those that lead to one language are all misled by the same word of it.

use super::shared::{gather, share, text_of, word_of, KIND};

/// A translation that more words have says nothing of them.
const CROWD: usize = 300;
/// So many are kept for a word.
const MOST: usize = 40;
/// How much a translation says by its place in the article. The last ones stand beside a longer phrase.
const PLACES: [f32; 4] = [1.0, 0.8, 0.6, 0.4];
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
struct Said {
    /// Where the texts of each word begin, and these.
    at: Vec<u32>,
    texts: Vec<u32>,
    /// Where the words of each text begin, and these, each with how sure it is.
    from: Vec<u32>,
    words: Vec<u32>,
    /// How rare each text is.
    rare: Vec<f32>,
}
impl Said {
    fn new(words: usize, sources: &[&Source]) -> Said {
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
        let (mut from, mut of, mut rare) = (vec![0u32], Vec::<u32>::new(), Vec::new());
        for text in all.chunk_by(|a, b| text_of(*a) == text_of(*b)) {
            let before = of.len();
            for same in text.chunk_by(|a, b| a >> KIND == b >> KIND) {
                let not = same.iter().map(|f| 1.0 - 0.9 * (f & LOW) as f32 / LOW as f32).product::<f32>();
                of.push(word_of(same[0]) << SURE | ((1.0 - not) * FULL).round() as u32);
            }
            let n = of.len() - before;
            if (2..=CROWD).contains(&n) {
                from.push(of.len() as u32);
                rare.push((heard / n as f32).ln());
            } else {
                of.truncate(before);
            }
        }
        drop(all);
        let mut at = vec![0u32; words + 1];
        of.iter().for_each(|w| at[(w >> SURE) as usize + 1] += 1);
        (0..words).for_each(|i| at[i + 1] += at[i]);
        let (mut next, mut texts) = (at.clone(), vec![0u32; of.len()]);
        for t in 0..rare.len() {
            for w in &of[from[t] as usize..from[t + 1] as usize] {
                let to = &mut next[(w >> SURE) as usize];
                texts[*to as usize] = t as u32;
                *to += 1;
            }
        }
        Said { at, texts, from, words: of, rare }
    }
    fn of(&self, text: usize) -> &[u32] {
        &self.words[self.from[text] as usize..self.from[text + 1] as usize]
    }
}

/// For each word the closest others, the best first, and how many languages do not tell the two apart.
#[derive(Default)]
pub struct Same {
    at: Vec<u32>,
    to: Vec<(u32, u8)>,
}
impl Same {
    pub fn of(&self, w: u32) -> &[(u32, u8)] {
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
    languages: Vec<u8>,
    last: Vec<u8>,
    seen: Vec<u32>,
    out: Vec<(u32, Vec<(u32, u8)>)>,
}

pub fn find(words: usize, sources: &[Source], threads: usize) -> Same {
    let languages = sources.iter().map(|s| s.to + 1).max().unwrap_or(0);
    let mut of: Vec<Vec<&Source>> = vec![vec![]; languages];
    sources.iter().for_each(|s| of[s.to].push(s));
    of.retain(|s| !s.is_empty());
    let mut said = gather(share(threads, of.len(), 1, Vec::new, |out, i| out.push((i, Said::new(words, &of[i])))));
    said.sort_by_key(|s| s.0);
    said.truncate(u8::MAX as usize - 1);
    let start = || Desk { says: vec![0.0; words], languages: vec![0; words], last: vec![0; words], seen: vec![], out: vec![] };
    let desks = share(threads, words, 256, start, |d, w| {
        for (l, (_, s)) in said.iter().enumerate() {
            let l = l as u8 + 1;
            for t in &s.texts[s.at[w] as usize..s.at[w + 1] as usize] {
                let group = s.of(*t as usize);
                let sure = |x: u32| x & ((1 << SURE) - 1);
                let own = group.iter().find(|x| (**x >> SURE) as usize == w).map_or(0, |x| sure(*x));
                for x in group {
                    let o = (x >> SURE) as usize;
                    if o == w {
                        continue;
                    }
                    if d.languages[o] == 0 {
                        d.seen.push(o as u32);
                    }
                    if d.last[o] != l {
                        d.last[o] = l;
                        d.languages[o] += 1;
                    }
                    d.says[o] += s.rare[*t as usize] * own.min(sure(*x)) as f32 / FULL;
                }
            }
        }
        if d.seen.is_empty() {
            return;
        }
        let (says, languages) = (&d.says, &d.languages);
        let better = |a: &u32, b: &u32| {
            let (a, b) = (*a as usize, *b as usize);
            languages[b].cmp(&languages[a]).then(says[b].total_cmp(&says[a])).then(a.cmp(&b))
        };
        let mut best = d.seen.clone();
        if best.len() > MOST {
            best.select_nth_unstable_by(MOST, better);
            best.truncate(MOST);
        }
        best.sort_unstable_by(better);
        d.out.push((w as u32, best.iter().map(|o| (*o, languages[*o as usize])).collect()));
        for o in d.seen.drain(..) {
            let o = o as usize;
            (d.says[o], d.languages[o], d.last[o]) = (0.0, 0, 0);
        }
    });
    let mut rows = gather(desks.into_iter().map(|d| d.out).collect());
    rows.sort_unstable_by_key(|r| r.0);
    let mut counts = rows.iter().map(|r| (r.0 as usize, r.1.len() as u32)).peekable();
    let mut all = Same { at: Vec::with_capacity(words + 1), to: Vec::with_capacity(rows.iter().map(|r| r.1.len()).sum()) };
    let mut n = 0;
    for w in 0..words {
        all.at.push(n);
        n += counts.next_if(|c| c.0 == w).map_or(0, |c| c.1);
    }
    all.at.push(n);
    rows.into_iter().for_each(|r| all.to.extend(r.1));
    all
}

#[cfg(test)]
mod tests {
    use super::super::shared::fact;
    use super::*;

    #[test]
    fn languages_count_and_not_dictionaries() {
        // 0 Umzug, 1 Schachzug, 2 Übersiedlung, 3 Bewegung, 4 a word that has nothing in common with them.
        let of = |all: &[(u64, u32)]| {
            let mut all: Vec<u64> = all.iter().map(|(text, w)| fact(*text, *w, 0)).collect();
            all.sort_unstable();
            all
        };
        let english = of(&[(7, 0), (7, 1), (7, 3), (8, 2), (9, 4), (10, 4)]);
        let french = of(&[(1, 0), (1, 2), (2, 1), (3, 3), (5, 4)]);
        let czech = of(&[(4, 0), (4, 2), (6, 1), (6, 3), (3, 4)]);
        let source = |facts, to| Source { facts, weight: 1.0, to };
        let all = [source(&english[..], 0), source(&english[..], 0), source(&english[..], 0), source(&french[..], 1), source(&czech[..], 3)];
        let same = find(6, &all, 2);
        assert_eq!(same.of(0).iter().map(|x| x.0).collect::<Vec<_>>(), [2, 1, 3]);
        assert_eq!(same.of(0).iter().map(|x| x.1).collect::<Vec<_>>(), [2, 1, 1]);
        assert_eq!(same.of(1).iter().map(|x| x.0).collect::<Vec<_>>(), [3, 0]);
        assert!(same.of(4).is_empty() && same.of(5).is_empty());
        assert_eq!(same.len(), 3 + 2 + 1 + 2);
    }
}
