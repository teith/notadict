//! For experiments: dictionaries that go both ways, see docs/SHARED.md.
//!
//! The one list of a dictionary "German-Finnish-German" has the words of two languages, and nothing says which are which.
//! Other dictionaries know some of them. A word stands on the other side than its translations. And words of one language
//! look alike: which pieces of two and three letters are whose is learned from the words that are told already.

use super::shared::fill;
use std::ops::Range;

/// The headwords of a dictionary, each by its number.
#[derive(Default)]
pub struct Heads {
    text: String,
    ends: Vec<u32>,
}
impl Heads {
    pub fn push(&mut self, word: &str) {
        self.text.push_str(word);
        self.ends.push(self.text.len() as u32);
    }
    pub fn len(&self) -> usize {
        self.ends.len()
    }
    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }
    fn get(&self, i: usize) -> &str {
        let from = i.checked_sub(1).map_or(0, |j| self.ends[j] as usize);
        &self.text[Range { start: from, end: self.ends[i] as usize }]
    }
}

const ROUNDS: usize = 6;
/// So sure a word has to be of its side to speak for the letters of that, and so many of them each side needs.
const SPEAKS: f32 = 0.5;
const ENOUGH: usize = 20;
/// A piece that is not there counts as so many in the smaller side.
const UNSEEN: f32 = 0.3;
/// More than so much the letters never say of a side, and neighbours not more than so many of them.
const MOST: f32 = 3.0;

/// The pieces of a word, by numbers of 16 bits: two and three letters each, with its beginning and its end.
fn pieces(word: &str, f: &mut impl FnMut(usize)) {
    let mut put = |n: u32| f((n.wrapping_mul(0x9e37_79b1) >> 16) as usize);
    let (mut a, mut b) = (0u32, 1u32);
    for c in word.chars().map(|c| c as u32).chain([2]) {
        put(b << 8 ^ c);
        if a != 0 {
            put((a << 8 ^ b) << 8 ^ c | 1 << 31);
        }
        (a, b) = (b, c);
    }
}
/// How much each piece speaks for the first language. What neither side has says nothing, however much more there is of the one.
fn letters(heads: &Heads, z: &[f32]) -> Option<Vec<f32>> {
    let mut found = [vec![0f32; 1 << 16], vec![0f32; 1 << 16]];
    let mut many = [0usize; 2];
    for (i, z) in z.iter().enumerate().filter(|z| z.1.abs() > SPEAKS) {
        let side = (*z < 0.0) as usize;
        many[side] += 1;
        pieces(heads.get(i), &mut |p| found[side][p] += 1.0);
    }
    if many.iter().any(|n| *n < ENOUGH) {
        return None;
    }
    let all = [0, 1].map(|i| found[i].iter().sum::<f32>());
    let (least, [one, two]) = (UNSEEN / all[0].min(all[1]), found);
    Some(one.into_iter().zip(two).map(|(a, b)| ((a / all[0] + least) / (b / all[1] + least)).ln()).collect())
}

/// What the letters of a word say.
fn look(of: &[f32], word: &str) -> f32 {
    let (mut sum, mut n) = (0.0, 0f32);
    pieces(word, &mut |p| {
        sum += of[p];
        n += 1.0;
    });
    sum / n.max(1.0).sqrt()
}

/// On which side each headword is: more than 0 for the first language, less for the second, and the nearer to 0 the less
/// sure. `known`: what others say of each, `links`: headwords of which one stands in the article of the other.
pub fn sides(heads: &Heads, known: &[f32], links: &[(u32, u32)], threads: usize) -> Vec<f32> {
    let n = known.len();
    let mut many = vec![0f32; n];
    links.iter().for_each(|(a, b)| [a, b].iter().for_each(|i| many[**i as usize] += 1.0));
    let mut z = known.to_vec();
    if known.iter().all(|z| *z == 0.0) {
        return z;
    }
    for _ in 0..ROUNDS {
        let mut around = vec![0f32; n];
        for (a, b) in links.iter().map(|l| (l.0 as usize, l.1 as usize)) {
            around[a] -= z[b].tanh();
            around[b] -= z[a].tanh();
        }
        let of = letters(heads, &z);
        z = fill(threads, n, |i| {
            let near = around[i] / many[i].max(1.0) * many[i].min(MOST);
            known[i] + near + of.as_ref().map_or(0.0, |of| look(of, heads.get(i)).clamp(-MOST, MOST))
        });
    }
    z
}

/// What the letters of a word say of its side, where a few words of each are known.
pub struct Looks(Vec<f32>);
impl Looks {
    pub fn new(heads: &Heads, z: &[f32]) -> Option<Looks> {
        letters(heads, z).map(Looks)
    }
    /// More than 0 for the first side.
    pub fn of(&self, word: &str) -> f32 {
        look(&self.0, word)
    }
}

/// Whether the two sides are two languages: the part of the words of each that letters put there, as learned from the
/// other half of the words. Words of one language that were parted by mistake look alike.
pub fn apart(heads: &Heads, z: &[f32]) -> [f32; 2] {
    let half = |i: usize| heads.get(i).bytes().fold(7u32, |h, b| h.wrapping_mul(0x0100_0193) ^ b as u32).wrapping_mul(0x9e37_79b1) >> 31;
    let (mut right, mut all) = ([0f32; 2], [0f32; 2]);
    for part in [0, 1] {
        let from: Vec<f32> = z.iter().enumerate().map(|(i, z)| if half(i) == part { *z } else { 0.0 }).collect();
        let Some(of) = letters(heads, &from) else { return [0.0; 2] };
        for (i, z) in z.iter().enumerate().filter(|(i, z)| z.abs() >= 1.0 && half(*i) != part) {
            let side = (*z < 0.0) as usize;
            all[side] += 1.0;
            right[side] += (look(&of, heads.get(i)) * z > 0.0) as u8 as f32;
        }
    }
    [0, 1].map(|i| right[i] / all[i].max(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Words of two makes: others know a few, translations and letters tell the rest.
    #[test]
    fn a_dictionary_that_goes_both_ways_is_parted() {
        let one: Vec<String> = (0..60).map(|i| format!("{}ung", char::from(b'a' + i % 26).to_string() + ["br", "st", "schl"][i as usize / 26])).collect();
        let two: Vec<String> = (0..60).map(|i| format!("{}ainen", char::from(b'a' + i % 26).to_string() + ["kk", "ll", "yy"][i as usize / 26])).collect();
        let mut heads = Heads::default();
        one.iter().chain(&two).for_each(|w| heads.push(w));
        let links: Vec<(u32, u32)> = (0..60).filter(|i| i % 3 > 0).map(|i| (i, i + 60)).collect();
        let known: Vec<f32> = (0..120).map(|i| if i < 60 && i % 2 == 0 { 2.0 } else { 0.0 }).collect();
        let z = sides(&heads, &known, &links, 1);
        assert!(z[..60].iter().all(|z| *z >= 1.0), "{:?}", &z[..60]);
        assert!(z[60..].iter().all(|z| *z <= -1.0), "{:?}", &z[60..]);
        assert!(sides(&heads, &[0.0; 120], &links, 1).iter().all(|z| *z == 0.0));
        assert!(apart(&heads, &z).iter().all(|p| *p > 0.9));
        // Every other word of one language.
        let z: Vec<f32> = (0..120).map(|i| if i >= 60 { 0.0 } else if i % 2 == 0 { 2.0 } else { -2.0 }).collect();
        assert!(apart(&heads, &z).iter().any(|p| *p < 0.75));
    }
}
