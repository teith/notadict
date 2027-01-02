//! What two words have in common as letters, and what others are like that have the same.
//!
//! "Interdire" and "interactif" share five letters, "connaissance" and "méconnaître" six. That says nothing by itself: the first five stand
//! before the roots of hundreds of families that mean nothing alike, the latter six belong to one. What begins or ends a word and has a
//! different company each time is no root, as Harris (1955) and Creutz and Lagus (2005) have it; here the company are families, and
//! whether words with such a stretch often have a text in common tells the rest.

use super::{
    families::Families,
    family::{mix, BASE},
    shared::{share, Tongue},
};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Stretches of so many letters are looked at.
const SHORT: usize = 3;
const LONG: usize = 16;

/// The longest stretch that two words have in common: where it begins in each and how long it is.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Common {
    pub at: [u8; 2],
    pub n: u8,
}
pub fn common(x: &[u16], y: &[u16]) -> Common {
    const MOST: usize = 40;
    let (x, y) = (&x[..x.len().min(MOST)], &y[..y.len().min(MOST)]);
    let mut row = [0u8; MOST + 1];
    let mut best = Common::default();
    for (i, a) in x.iter().enumerate() {
        let mut corner = 0;
        for (j, b) in y.iter().enumerate() {
            let n = if a == b { corner + 1 } else { 0 };
            corner = std::mem::replace(&mut row[j + 1], n);
            if n > best.n {
                best = Common { at: [i as u8 + 1 - n, j as u8 + 1 - n], n };
            }
        }
    }
    best
}
fn hashes(w: &[u16]) -> impl Iterator<Item = u64> + '_ {
    w.iter().scan(0u64, |h, c| {
        *h = mix(h.wrapping_add(*c as u64 + 1).wrapping_mul(BASE));
        Some(*h)
    })
}
fn key(x: &[u16]) -> Option<u64> {
    if (SHORT..=LONG).contains(&x.len()) { hashes(x).last() } else { None }
}

/// How many words and families have a stretch, how many of these begin and end with it, and how many pairs that have it in common are linked.
#[derive(Default)]
struct Counts([AtomicU32; 5]);
pub struct Stretches {
    keys: Vec<u64>,
    counts: Vec<Counts>,
}
pub const NAMES: [&str; 9] = ["long", "partless", "partmore", "havers", "hosts", "hosts_so", "power", "place", "alone"];
impl Stretches {
    /// `pairs`: those that will be asked for.
    pub fn new(t: &Tongue, families: &Families, pairs: &(dyn Fn(usize) -> Vec<(u32, u32)> + Sync), n: usize, threads: usize) -> Stretches {
        let word = |w: u32| t.words.get(w as usize);
        let of = |a: u32, b: u32| {
            let c = common(word(a), word(b));
            key(&word(a)[c.at[0] as usize..][..c.n as usize])
        };
        // Many pairs have the same stretch. The list of each thread is put in order whenever it has doubled, so it never gets much larger than that.
        let tidy = |keys: &mut Vec<u64>| {
            keys.sort_unstable();
            keys.dedup();
        };
        let parts = share(threads, n, 256, || (Vec::new(), 1 << 20), |(out, full): &mut (Vec<u64>, usize), i| {
            out.extend(pairs(i).into_iter().filter_map(|(a, b)| of(a, b)));
            if out.len() >= *full {
                tidy(out);
                *full = (2 * out.len()).max(1 << 20);
            }
        });
        let mut keys = Vec::new();
        for (mut part, _) in parts {
            keys.append(&mut part);
            tidy(&mut keys);
        }
        keys.shrink_to_fit();
        let counts: Vec<Counts> = keys.iter().map(|_| Counts::default()).collect();
        let index = Index::new(&keys);
        let find = |k: u64| index.get(&keys, k);
        share(threads, families.len(), 64, Vec::new, |found: &mut Vec<(u32, u8)>, f| {
            found.clear();
            for w in families.words(f as u32) {
                let x = word(*w);
                let from = found.len();
                for i in 0..x.len().saturating_sub(SHORT - 1) {
                    for (k, h) in hashes(&x[i..]).enumerate().take(LONG).skip(SHORT - 1) {
                        if let Some(s) = find(h) {
                            found.push((s as u32, (i == 0) as u8 | ((i + k + 1 == x.len()) as u8) << 1));
                        }
                    }
                }
                found[from..].sort_unstable();
                found[from..].chunk_by(|a, b| a.0 == b.0).for_each(|r| _ = counts[r[0].0 as usize].0[0].fetch_add(1, Relaxed));
            }
            found.sort_unstable();
            for run in found.chunk_by(|a, b| a.0 == b.0) {
                let (c, how) = (&counts[run[0].0 as usize].0, run.iter().fold(0, |h, x| h | x.1));
                c[1].fetch_add(1, Relaxed);
                c[2].fetch_add((how & 1) as u32, Relaxed);
                c[3].fetch_add((how >> 1) as u32, Relaxed);
            }
        });
        share(threads, t.words.len(), 256, || (), |_, a| {
            for (b, _) in t.links.of(a as u32).filter(|b| b.0 as usize > a) {
                if let Some(s) = of(a as u32, b).and_then(find) {
                    counts[s].0[4].fetch_add(1, Relaxed);
                }
            }
        });
        Stretches { keys, counts }
    }
    /// How long the stretch is, how large a part of either word, how many words and families have it, how many of these have it where the two
    /// have it, how often words with it are linked, where it is, and whether it is the whole of the lesser word.
    pub fn numbers(&self, t: &Tongue, a: u32, b: u32) -> [f32; 9] {
        let (x, y) = (t.words.get(a as usize), t.words.get(b as usize));
        let c = common(x, y);
        let n = c.n as usize;
        let parts = [n as f32 / x.len() as f32, n as f32 / y.len() as f32];
        let [first, last] = [c.at == [0, 0], c.at[0] as usize + n == x.len() && c.at[1] as usize + n == y.len()];
        let found = key(&x[c.at[0] as usize..][..n]).and_then(|k| self.keys.binary_search(&k).ok());
        let k = found.map_or([0; 5], |s| std::array::from_fn(|i| self.counts[s].0[i].load(Relaxed)));
        let [words, families, begins, ends, linked] = k.map(|x| x as f32);
        let own = t.links.get(a, b).is_some() as u8 as f32;
        let so = if first { begins } else if last { ends } else { families };
        let power = ((linked - own).max(0.0) + 0.3) / (words * (words - 1.0) / 2.0 + 3.0);
        [n as f32, parts[0].min(parts[1]), parts[0].max(parts[1]), words.ln_1p(), families.ln_1p(), so.ln_1p(), power.ln(), first as u8 as f32 - last as u8 as f32, (n == x.len().min(y.len())) as u8 as f32]
    }
}
/// Where to look in a list of keys in order, by their first bits.
struct Index {
    at: Vec<u32>,
    shift: u32,
}
impl Index {
    fn new(keys: &[u64]) -> Index {
        let bits = (usize::BITS - keys.len().leading_zeros()).clamp(4, 22);
        let mut at = vec![0u32; (1 << bits) + 1];
        keys.iter().for_each(|k| at[(k >> (64 - bits)) as usize + 1] += 1);
        (0..1 << bits).for_each(|i| at[i + 1] += at[i]);
        Index { at, shift: 64 - bits }
    }
    fn get(&self, keys: &[u64], k: u64) -> Option<usize> {
        let i = (k >> self.shift) as usize;
        let (from, to) = (self.at[i] as usize, self.at[i + 1] as usize);
        keys[from..to].iter().position(|x| *x == k).map(|p| from + p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longest_common_stretch() {
        let of = |a: &str, b: &str| {
            let w = |w: &str| w.encode_utf16().collect::<Vec<_>>();
            common(&w(a), &w(b))
        };
        assert_eq!(of("machete", "zumachen"), Common { at: [0, 2], n: 5 });
        assert_eq!(of("interdire", "interactif"), Common { at: [0, 0], n: 5 });
        assert_eq!(of("a", "b"), Common::default());
    }
}
