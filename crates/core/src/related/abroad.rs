//! How likely words of different languages have one origin, by their letters: "ten" and "zehn", "ναός" and "neos", "молоко" and "Milch".
//!
//! Each language and each script writes the same word in its own way, but it does so again and again: "z" stands where others have "t", "ρ"
//! where they have "r". Which letters go together like that, and which are often lost, `research/shared/abroad` has learned from pairs of words
//! that dictionaries translate by one another. Nobody told it a word about any language, nor which of these pairs are of one origin. One table
//! does for all languages, also for those it was not learned from: how many times oftener than by chance two letters stand beside each other.
//!
//! ```text
//! u32 letters | f32: how often a letter is lost, another one behind it, and one more of an ending | u16 letter* | i8 how it is lost*
//! | i8 how two go together*, for each letter with those before it and itself
//! ```
//!
//! All in steps of an eighth of the natural logarithm. The first letter stands for all that are not there.

use super::shared::is_han;
use std::{io::Read, sync::OnceLock};

/// Longer words are phrases.
const LONG: usize = 24;
const STEP: f64 = 8.0;

pub struct Letters {
    /// The letters in their order, with their numbers.
    codes: Vec<(u16, usize)>,
    ways: [f64; 3],
    lost: Vec<f64>,
    two: Vec<i8>,
}
impl Letters {
    pub fn own() -> &'static Letters {
        static OWN: OnceLock<Letters> = OnceLock::new();
        OWN.get_or_init(|| {
            let mut file = Vec::new();
            flate2::read::DeflateDecoder::new(&include_bytes!("trees/letters.z")[..]).read_to_end(&mut file).unwrap();
            Letters::read(&file).unwrap()
        })
    }
    pub fn read(file: &[u8]) -> Option<Letters> {
        let (many, rest) = file.split_first_chunk()?;
        let many = u32::from_le_bytes(*many) as usize;
        let (ways, rest) = rest.split_first_chunk::<12>()?;
        let ways = std::array::from_fn(|i| f32::from_le_bytes(ways[4 * i..4 * i + 4].try_into().unwrap()) as f64);
        let (codes, rest) = rest.split_at_checked(2 * many)?;
        let mut codes: Vec<(u16, usize)> = codes.chunks_exact(2).enumerate().skip(1).map(|(i, c)| (u16::from_le_bytes([c[0], c[1]]), i)).collect();
        codes.sort_unstable();
        let (lost, two) = rest.split_at_checked(many)?;
        let two: Vec<i8> = two.iter().map(|x| *x as i8).collect();
        (many > 0 && two.len() == many * (many + 1) / 2).then(|| Letters { codes, ways, lost: lost.iter().map(|x| (*x as i8 as f64 / STEP).exp()).collect(), two })
    }
    /// The numbers of the letters of a word, if that has any that stand for sounds, and neither one alone nor too many.
    fn word(&self, word: &str) -> Option<Vec<usize>> {
        let number = |c: u16| (!is_han(c) && !(0xd800..0xe000).contains(&c)).then(|| self.codes.binary_search_by_key(&c, |x| x.0).map_or(0, |i| self.codes[i].1));
        let all: Vec<usize> = word.encode_utf16().map(number).collect::<Option<_>>()?;
        (2..=LONG).contains(&all.len()).then_some(all)
    }
    fn together(&self, a: usize, b: usize) -> f64 {
        let (a, b) = (a.max(b), a.min(b));
        (self.two[a * (a + 1) / 2 + b] as f64 / STEP).exp()
    }
    /// The logarithm of how many times likelier it is that two words are written like this if one has become both than if they have nothing to
    /// do with each other. All ways to lay one beside the other count: letters that go together, some that are lost, other endings.
    pub fn odds(&self, one: &str, other: &str) -> Option<f32> {
        let (x, y) = (self.word(one)?, self.word(other)?);
        let [open, more, tail] = self.ways;
        let end = |left: usize| (1.0 - tail) * tail.powi(left as i32);
        // What the last letters are: such that go together, one that only the one word has, or the other.
        let mut last = vec![[0.0f64; 3]; y.len() + 1];
        let mut all = 0.0;
        for s in 0..=x.len() {
            let mut row = vec![[0.0; 3]; y.len() + 1];
            for t in 0..=y.len() {
                let both = match (s, t) {
                    (0, 0) => 1.0,
                    (0, _) | (_, 0) => 0.0,
                    _ => {
                        let [both, one, other] = last[t - 1];
                        self.together(x[s - 1], y[t - 1]) * ((1.0 - 2.0 * open) * both + (1.0 - more) * (one + other))
                    }
                };
                let one = if s > 0 { self.lost[x[s - 1]] * (open * last[t][0] + more * last[t][1]) } else { 0.0 };
                let other = if t > 0 { self.lost[y[t - 1]] * (open * row[t - 1][0] + more * row[t - 1][2]) } else { 0.0 };
                row[t] = [both, one, other];
                if s > 0 && t > 0 {
                    all += both * end(x.len() - s) * end(y.len() - t);
                }
            }
            last = row;
        }
        Some(all.max(1e-300).ln() as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_of_all_scripts_go_together() {
        let odds = |a: &str, b: &str| Letters::own().odds(a, b).unwrap();
        for (a, b) in [("house", "haus"), ("father", "vater"), ("milk", "молоко"), ("democracy", "δημοκρατια"), ("telephone", "телефон"), ("night", "nacht"), ("brother", "брат"), ("fish", "piscis")] {
            assert!(odds(a, b) > 2.0, "{a} {b} {}", odds(a, b));
            assert!((odds(a, b) - odds(b, a)).abs() < 1e-3);
        }
        // Words of one meaning that have nothing to do with each other, and one that is akin and does not look so.
        for (a, b) in [("house", "дом"), ("dog", "hund"), ("tree", "arbre"), ("milk", "leche"), ("ziehen", "ducere"), ("hundred", "centum")] {
            assert!(odds(a, b) < -2.0, "{a} {b} {}", odds(a, b));
        }
        assert_eq!(Letters::own().odds("a", "an"), None);
        assert_eq!(Letters::own().odds("电话", "電話"), None);
    }
}
