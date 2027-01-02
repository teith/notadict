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
    codes: Vec<(u16, u16)>,
    ways: [f64; 3],
    lost: Vec<f64>,
    /// How each goes with each.
    two: Vec<f64>,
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
        let mut codes: Vec<(u16, u16)> = codes.chunks_exact(2).enumerate().skip(1).map(|(i, c)| (u16::from_le_bytes([c[0], c[1]]), i as u16)).collect();
        codes.sort_unstable();
        let (lost, two) = rest.split_at_checked(many)?;
        let of = |x: u8| (x as i8 as f64 / STEP).exp();
        let two = |i: usize| two[i / many.max(1) * (i / many + 1) / 2 + i % many];
        (many > 0 && rest.len() == many + many * (many + 1) / 2).then(|| {
            let both = (0..many * many).map(|i| { let (a, b) = (i / many, i % many); of(two(a.max(b) * many + a.min(b))) });
            Letters { codes, ways, two: both.collect(), lost: lost.iter().map(|x| of(*x)).collect() }
        })
    }
    /// The numbers of the letters of a word, if that has any that stand for sounds, and neither one alone nor too many.
    pub fn word(&self, word: &str) -> Option<Vec<u16>> {
        let number = |c: u16| (!is_han(c) && !(0xd800..0xe000).contains(&c)).then(|| self.codes.binary_search_by_key(&c, |x| x.0).map_or(0, |i| self.codes[i].1));
        let all: Vec<u16> = word.encode_utf16().map(number).collect::<Option<_>>()?;
        (2..=LONG).contains(&all.len()).then_some(all)
    }
    /// How many times oftener than by chance two letters go together, by the numbers that [`Letters::word`] gives them.
    pub fn two(&self, a: u16, b: u16) -> f64 {
        self.two[a as usize * self.lost.len() + b as usize]
    }
    /// The logarithm of how many times likelier it is that two words are written like this if one has become both than if they have nothing to
    /// do with each other. All ways to lay one beside the other count: letters that go together, some that are lost, other endings.
    pub fn odds(&self, one: &str, other: &str) -> Option<f32> {
        Some(self.between(&self.word(one)?, &self.word(other)?))
    }
    /// The same of two words that [`Letters::word`] has read.
    pub fn between(&self, x: &[u16], y: &[u16]) -> f32 {
        self.lay(x, y, |_, _| ()).max(1e-300).ln() as f32
    }
    /// How many letters of the first word the other one goes with: "Flächenstaat" and "flat" have nothing to do with each other from the sixth on.
    pub fn reach(&self, x: &[u16], y: &[u16]) -> f32 {
        let mut all = 0.0;
        let odds = self.lay(x, y, |s, part| all += (s + 1) as f64 * part);
        (all / odds.max(1e-300)) as f32
    }
    /// Lays one word beside the other in all ways. `told`: gets the last letter of the first word that goes with one of the other, and how much
    /// of all those ways end there.
    #[inline(always)]
    fn lay(&self, x: &[u16], y: &[u16], mut told: impl FnMut(usize, f64)) -> f64 {
        let [open, more, tail] = self.ways;
        let (go, back) = (1.0 - 2.0 * open, 1.0 - more);
        let mut ends = [1.0 - tail; LONG + 1];
        (1..=LONG).for_each(|i| ends[i] = ends[i - 1] * tail);
        // What the last letters are: such that go together, one that only the one word has, or the other.
        let mut last = [[0.0f64; 3]; LONG + 1];
        last[0][0] = 1.0;
        for t in 1..=y.len() {
            last[t][2] = self.lost[y[t - 1] as usize] * (open * last[t - 1][0] + more * last[t - 1][2]);
        }
        let mut all = 0.0;
        for (s, a) in x.iter().enumerate() {
            let (lost, together) = (self.lost[*a as usize], &self.two[*a as usize * self.lost.len()..]);
            let end = ends[x.len() - s - 1];
            let mut before = last[0];
            last[0] = [0.0, lost * (open * before[0] + more * before[1]), 0.0];
            for (t, b) in y.iter().enumerate() {
                let up = last[t + 1];
                let both = together[*b as usize] * (go * before[0] + back * (before[1] + before[2]));
                let one = lost * (open * up[0] + more * up[1]);
                let other = self.lost[*b as usize] * (open * last[t][0] + more * last[t][2]);
                last[t + 1] = [both, one, other];
                before = up;
                let part = both * end * ends[y.len() - t - 1];
                all += part;
                told(s, part);
            }
        }
        all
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
