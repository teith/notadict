//! Roots that stand apart in their words, as those of Arabic and Hebrew do: كتب, كاتب, مكتوب, مكتبة. Each of these is three letters of a
//! root in a pattern that many other words have too. The list of words alone shows which roots and which patterns there are: both are as
//! usual as the words that they explain best (expectation and maximization; that the two lists explain each other is an idea of Khaliq
//! and Carroll, 2013). It also shows whether a language has such roots at all: there the letters inside of a root change from word to word,
//! and elsewhere they are a part of it. So nothing here has to know which language it is.

use super::{
    family::{mix, Map, Words, BASE},
    shared::fill,
};

/// Letters of a root, and how many others may stand between two of them.
const ROOT: usize = 3;
const GAP: usize = 2;
const LONGEST: usize = 14;
/// So many words show whether there are such roots, and so many what they are: those that most dictionaries have.
const SOME: usize = 12_000;
const MANY: usize = 60_000;
/// With fewer words chance has too much to say.
const FEW: usize = 3_000;
/// This part of the words has to have a usual pattern and a root that others have with other letters inside. Of 40 languages Arabic,
/// Hebrew, Persian and Urdu have 16 to 29 %, Vietnamese 12, Tamil 6, and those of Europe 5 or less.
const PART: f32 = 0.14;
/// A pattern is usual with so many words.
const USUAL: f32 = 5.0;
const ROUNDS: usize = 10;
/// How much speaks for no root at all, among 30,000 words.
const NONE: f32 = 10.0;
/// The least part of a word that counts, and how likely two words are akin that surely have one root.
const LEAST: f32 = 0.1;
const SURE: f32 = 0.97;

/// Every way to take a word apart: the root and the pattern as hashes, and the letters inside of the root.
fn ways(w: &[u16], mut f: impl FnMut(u64, u64, u64)) {
    let n = w.len();
    if !(ROOT..=LONGEST).contains(&n) {
        return;
    }
    let mut part = [0u64; LONGEST];
    let (mut up, mut all) = (1u64, 0u64);
    for (p, l) in part.iter_mut().zip(w) {
        *p = up.wrapping_mul(*l as u64 + 1);
        all = all.wrapping_add(*p);
        up = up.wrapping_mul(BASE);
    }
    all = all.wrapping_add(up);
    for a in 0..n - 2 {
        for b in a + 1..(a + 2 + GAP).min(n - 1) {
            for c in b + 1..(b + 2 + GAP).min(n) {
                let packed = |of: &[u16]| of.iter().fold(0, |all, l| all << 16 | *l as u64);
                let inside = packed(&w[a + 1..b]) << 32 | packed(&w[b + 1..c]);
                f(mix(packed(&[w[a], w[b], w[c]])), mix(all.wrapping_sub(part[a]).wrapping_sub(part[b]).wrapping_sub(part[c])), inside);
            }
        }
    }
}

/// How often the roots and the usual patterns are met, and how much speaks for none.
struct Model {
    roots: Map<f32>,
    patterns: Map<f32>,
    none: f32,
    /// See [`PART`].
    apart: f32,
}
impl Model {
    fn learn(words: &Words, some: &[u32]) -> Model {
        // Most patterns are met once, so they are counted without their names first.
        const PLACES: usize = 1 << 21;
        let mut met = vec![0u8; PLACES];
        let place = |p: u64| p as usize % PLACES;
        for w in some {
            ways(words.get(*w as usize), |_, p, _| met[place(p)] = met[place(p)].saturating_add(1));
        }
        let (mut roots, mut patterns): (Map<u32>, Map<u32>) = Default::default();
        let (mut all, mut ends) = (Vec::new(), Vec::with_capacity(some.len()));
        for w in some {
            ways(words.get(*w as usize), |r, p, inside| {
                if met[place(p)] as f32 >= USUAL {
                    let (r, p) = ((roots.len() as u32, r), (patterns.len() as u32, p));
                    all.push((*roots.entry(r.1).or_insert(r.0), *patterns.entry(p.1).or_insert(p.0), inside));
                }
            });
            ends.push(all.len());
        }
        drop(met);
        let n = some.len() as f32;
        let none = NONE * (n / 30_000.0).powi(2);
        let (mut root, mut pattern) = (vec![1.0f32; roots.len()], vec![1.0f32; patterns.len()]);
        let mut usual: Vec<(u32, u64, f32)> = Vec::new();
        for round in 0..ROUNDS {
            let (mut next, mut other) = (vec![1e-6f32; root.len()], vec![1e-6f32; pattern.len()]);
            let mut from = 0;
            for to in &ends {
                let of = &all[from..*to];
                from = *to;
                let much = |x: &(u32, u32, u64)| root[x.0 as usize] * pattern[x.1 as usize];
                let sum = none + of.iter().map(much).sum::<f32>();
                for x in of {
                    let part = much(x) / sum;
                    next[x.0 as usize] += part;
                    other[x.1 as usize] += part;
                    if round == ROUNDS - 1 && pattern[x.1 as usize] >= USUAL.max(n / 1000.0) {
                        usual.push((x.0, x.2, part));
                    }
                }
            }
            (root, pattern) = (next, other);
        }
        // How likely another word of the same root has other letters inside.
        usual.sort_unstable_by_key(|x| (x.0, x.1));
        let much = |of: &[(u32, u64, f32)]| of.iter().map(|x| x.2).sum::<f32>();
        let apart = usual.chunk_by(|a, b| a.0 == b.0).map(|of| much(of) - of.chunk_by(|a, b| a.1 == b.1).map(|x| much(x).powi(2)).sum::<f32>() / much(of).max(1e-6)).sum::<f32>() / n;
        let roots = roots.into_iter().map(|(r, i)| (r, root[i as usize])).collect();
        let patterns = patterns.into_iter().map(|(p, i)| (p, pattern[i as usize])).filter(|p| p.1 >= USUAL).collect();
        Model { roots, patterns, none, apart }
    }
    /// The likeliest roots of a word, and how likely they are.
    fn of(&self, w: &[u16]) -> [(u64, f32); 2] {
        let mut all: Vec<(u64, f32)> = Vec::new();
        let mut sum = self.none;
        ways(w, |r, p, _| {
            if let Some(p) = self.patterns.get(&p) {
                let much = p * self.roots.get(&r).copied().unwrap_or(0.0).max(0.5);
                sum += much;
                match all.iter_mut().find(|x| x.0 == r) {
                    Some(x) => x.1 += much,
                    None => all.push((r, much)),
                }
            }
        });
        all.iter_mut().for_each(|x| x.1 /= sum);
        all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        std::array::from_fn(|i| all.get(i).copied().filter(|x| x.1 >= LEAST).unwrap_or_default())
    }
}

/// The roots of the words of a language that has such roots.
pub struct Radicals {
    /// Of each word the numbers of its roots, and how likely they are.
    of: Vec<[(u32, f32); 2]>,
    /// The words of each root, one root behind the other.
    at: Vec<u32>,
    words: Vec<u32>,
}
impl Radicals {
    /// `known`: how many dictionaries have each word.
    pub fn find(words: &Words, known: &[u8], threads: usize) -> (f32, Option<Radicals>) {
        let some = usual(words, known, SOME);
        if some.len() < FEW {
            return (0.0, None);
        }
        let mut model = Model::learn(words, &some);
        let apart = model.apart;
        if apart < PART {
            return (apart, None);
        }
        if words.len() > SOME {
            model = Model::learn(words, &usual(words, known, MANY));
        }
        let found = fill(threads, words.len(), |w| model.of(words.get(w)));
        let mut names: Vec<u64> = found.iter().flatten().filter(|x| x.1 > 0.0).map(|x| x.0).collect();
        names.sort_unstable();
        names.dedup();
        let of = fill(threads, words.len(), |w| found[w].map(|(r, p)| if p > 0.0 { (names.binary_search(&r).unwrap() as u32, p) } else { (0, 0.0) }));
        let mut all: Vec<(u32, u32)> = of.iter().enumerate().flat_map(|(w, r)| r.iter().filter(|x| x.1 > 0.0).map(move |x| (x.0, w as u32))).collect();
        all.sort_unstable();
        let mut at = vec![0u32; names.len() + 1];
        all.iter().for_each(|x| at[x.0 as usize + 1] += 1);
        (0..names.len()).for_each(|i| at[i + 1] += at[i]);
        (apart, Some(Radicals { of, at, words: all.into_iter().map(|x| x.1).collect() }))
    }
    pub fn len(&self) -> usize {
        self.at.len() - 1
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// How likely two words are akin because they have one root.
    pub fn part(&self, a: u32, b: u32) -> f32 {
        let (a, b) = (&self.of[a as usize], &self.of[b as usize]);
        SURE * a.iter().flat_map(|x| b.iter().filter(move |y| y.0 == x.0).map(move |y| x.1 * y.1)).sum::<f32>().min(1.0)
    }
    /// Words that may have one root with this one, some of them twice.
    pub fn with(&self, w: u32) -> impl Iterator<Item = u32> + '_ {
        let roots = self.of[w as usize].iter().filter(|x| x.1 > 0.0);
        roots.flat_map(|x| &self.words[self.at[x.0 as usize] as usize..self.at[x.0 as usize + 1] as usize]).copied().filter(move |c| *c != w)
    }
}
/// So many words, first those that most dictionaries have, and any of them where many have as many.
fn usual(words: &Words, known: &[u8], most: usize) -> Vec<u32> {
    let mut all: Vec<u32> = (0..words.len() as u32).filter(|w| (ROOT..=LONGEST).contains(&words.get(*w as usize).len())).collect();
    if all.len() > most {
        all.select_nth_unstable_by_key(most, |w| (std::cmp::Reverse(known[*w as usize]), w.wrapping_mul(0x9e37_79b9)));
        all.truncate(most);
        all.sort_unstable();
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const CONSONANTS: [char; 20] = ['b', 'c', 'd', 'f', 'g', 'h', 'k', 'l', 'm', 'n', 'p', 'q', 'r', 's', 't', 'v', 'w', 'x', 'z', 'j'];
    /// Words that some hundred roots make with these patterns. The letters of a root stand where a figure is: vowels for 3 and 4.
    fn made(patterns: &[&str]) -> Words {
        let mut n = 7u64;
        let mut next = move |of: usize| {
            n = mix(n + 1);
            n as usize % of
        };
        let mut all = BTreeSet::new();
        for _ in 0..700 {
            let root: Vec<char> = (0..5).map(|i| if i < 3 { CONSONANTS[next(20)] } else { ['a', 'e', 'i', 'o', 'u'][next(5)] }).collect();
            for p in patterns.iter().filter(|_| next(4) > 0) {
                all.insert(p.chars().map(|c| c.to_digit(10).map_or(c, |d| root[d as usize])).collect::<String>().encode_utf16().collect::<Vec<u16>>());
            }
        }
        let mut words = Words::default();
        all.iter().for_each(|w| _ = words.push(w));
        words
    }

    #[test]
    fn roots_with_letters_inside_are_found() {
        let words = made(&["012", "0a12", "01a2", "ma012", "ma01u2", "0i1a2", "ta01i2", "a012", "ya012", "01u2"]);
        let known = vec![1; words.len()];
        let (apart, found) = Radicals::find(&words, &known, 2);
        let r = found.expect("there are some");
        let id = |w: &str| {
            let w: Vec<u16> = w.encode_utf16().collect();
            (0..words.len()).find(|i| words.get(*i) == w).map(|i| i as u32)
        };
        // Words of one root know each other, whatever stands between its letters.
        let (mut right, mut all) = (0, 0);
        for w in 0..words.len() as u32 {
            let text = String::from_utf16_lossy(words.get(w as usize));
            if let Some(root) = text.strip_prefix("ma").filter(|x| x.len() == 4 && x.chars().nth(2) == Some('u')).map(|x| x.replace('u', "")) {
                for other in [format!("ma{root}"), format!("ya{root}")].iter().filter_map(|o| id(o)) {
                    all += 1;
                    right += (r.part(w, other) > 0.6 && r.with(w).any(|c| c == other)) as usize;
                }
            }
        }
        assert!(apart > 0.3 && all > 300 && right * 10 >= all * 9, "{apart} {right} of {all}");
    }

    #[test]
    fn roots_with_vowels_of_their_own_do_not_stand_apart() {
        let words = made(&["03142", "03142en", "03142ung", "ver03142", "03142er", "ge03142t", "un03142", "03142lich"]);
        let (apart, found) = Radicals::find(&words, &vec![1; words.len()], 2);
        assert!(words.len() > FEW && found.is_none(), "{} words, {apart}", words.len());
    }
}
