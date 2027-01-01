//! The best known words of two families settle whether all the others are akin.
//!
//! Dictionaries tell a lot of "machen" and hardly anything of "kurzmachen": two of them have it, and none says what it means elsewhere. So nothing
//! speaks against "Machete" and "kurzmachen", which have most letters in common, while a good deal speaks against "Machete" and "machen". But
//! "kurzmachen" is made of "machen", so the one cannot be more likely than the other. Whoever wants to know whether two families are akin looks at
//! those words of theirs that are known best.
//!
//! [`Heads::numbers`] are what trees get to know of it. See docs/SHARED.md for what that is worth and what was tried and left out.

use super::{
    shared::{lists, likely, share, step, Trees},
    web::Web,
};
use std::{
    ops::Range,
    sync::atomic::{AtomicU8, Ordering::Relaxed},
};

/// From here on a relative surely belongs to the family of a word.
const SURE: f32 = 0.9;
/// So many words speak for a family, and so many of the best known relatives of a word are looked through for them.
const MANY: usize = 4;
const KEPT: usize = 24;
/// "Arbeitswelt" goes with "Welt" in one piece and with "Arbeit" in the other. Where it is asked whether it is akin to "Weltbild" only those of its
/// relatives speak that have so much of the piece in question.
const OVER: f32 = 0.5;
/// So many blocks of the file are read at once.
const BLOCKS: usize = 1024;
/// The logarithm of the odds of a word and itself.
const WHOLE: f32 = 6.0;

/// What the trees get, all but the ones that say so as the logarithm of the odds that two words are akin: the two themselves | the better known one and
/// the best known word of the other family | the best known one of its own family and the lesser known word | the best known ones of both | how
/// surely each of these belongs to its word, and how much better known it is, as a logarithm | all words that speak for the two families, each with each,
/// in the mean and the best.
///
/// How many dictionaries have a word is not among them, nor how many relatives it has. Trees that know it are worse in languages that they have
/// not seen.
pub const NAMES: [&str; NUMBERS] = ["p", "lesser", "better", "heads", "slesser", "sbetter", "rlesser", "rbetter", "mean", "best"];
pub const NUMBERS: usize = 10;

/// All rows of a web, and which words are known best.
pub struct Heads {
    at: Vec<u32>,
    word: Vec<u32>,
    steps: Vec<u8>,
    /// Which piece of the word each relative goes with: where it begins and how long it is.
    pieces: Vec<[u8; 2]>,
    /// How many dictionaries have each word.
    books: Vec<u8>,
    /// Places of the sure relatives of each word, the best known ones first.
    first: Vec<u32>,
    near: Vec<u32>,
    /// How likely two words are when that is settled.
    now: Vec<AtomicU8>,
}
/// Room for one thread.
pub type Room = [Vec<u32>; 2];
fn odds(p: f32) -> f32 {
    if p >= 1.0 { WHOLE } else { (p / (1.0 - p)).ln() }
}
/// How long a piece is that two pieces have in common.
fn over(a: [u8; 2], b: [u8; 2]) -> u16 {
    let end = |x: [u8; 2]| x[0] as u16 + x[1] as u16;
    end(a).min(end(b)).saturating_sub(a[0].max(b[0]) as u16)
}
impl Heads {
    pub fn read(web: &Web, threads: usize) -> Option<Heads> {
        let books = web.known(threads)?;
        // All of these are large, so they get no more room than they need, and only a few blocks at a time wait to be put into them.
        let (words, all) = (books.len(), web.pairs(threads)?);
        let mut h = Heads { at: Vec::with_capacity(words + 1), word: Vec::with_capacity(all), steps: Vec::with_capacity(all), pieces: Vec::with_capacity(all), books, first: vec![], near: vec![], now: vec![] };
        h.at.push(0);
        for from in (0..web.blocks()).step_by(BLOCKS) {
            for p in web.some_parts(from..(from + BLOCKS).min(web.blocks()), threads, |part| part)? {
                let before = h.word.len() as u32;
                h.at.extend(p.ends.iter().map(|e| before + e));
                h.word.extend(p.all.iter().map(|x| x.0));
                h.steps.extend(p.all.iter().map(|x| x.1));
                h.pieces.extend(p.pieces);
            }
        }
        let (first, near) = lists(threads, h.books.len(), Vec::<u32>::new, |all, w, out| {
            all.clear();
            all.extend(h.places(w as u32).filter(|i| likely(h.steps[*i]) >= SURE).map(|i| i as u32));
            let word = |i: u32| h.word[i as usize] as usize;
            all.sort_unstable_by(|a, b| h.books[word(*b)].cmp(&h.books[word(*a)]).then(h.steps[*b as usize].cmp(&h.steps[*a as usize])).then(a.cmp(b)));
            out.extend(all.iter().take(KEPT));
        });
        (h.first, h.near) = (first, near);
        h.now = h.steps.iter().map(|s| AtomicU8::new(*s)).collect();
        Some(h)
    }
    fn places(&self, w: u32) -> Range<usize> {
        self.at[w as usize] as usize..self.at[w as usize + 1] as usize
    }
    fn place(&self, a: u32, b: u32) -> Option<usize> {
        let own = self.places(a);
        self.word[own.clone()].binary_search(&b).ok().map(|i| own.start + i)
    }
    /// How likely two words are akin, or nothing if nobody has looked at them together: what the web does not have need not be unlikely.
    fn found(&self, a: u32, b: u32) -> Option<f32> {
        if a == b {
            return Some(1.0);
        }
        self.place(a, b).or_else(|| self.place(b, a)).map(|i| likely(self.steps[i]))
    }
    fn known(&self, w: u32) -> f32 {
        (self.books[w as usize] as f32).max(1.0)
    }
    /// The best known words of the family of `w`, as far as they go with the piece that it has in common with the other one, and are nearer to it than to
    /// that. It is one of them itself where nothing better is known.
    fn family(&self, w: u32, other: u32, out: &mut Vec<u32>) {
        out.clear();
        let piece = self.place(w, other).map(|i| self.pieces[i]);
        let mut own = false;
        for i in &self.near[self.first[w as usize] as usize..self.first[w as usize + 1] as usize] {
            let (i, m) = (*i as usize, self.word[*i as usize]);
            if !own && self.books[m as usize] <= self.books[w as usize] {
                own = true;
                out.push(w);
            }
            let goes = || piece.is_none_or(|p| over(self.pieces[i], p) as f32 >= OVER * p[1] as f32);
            let nearer = || self.found(m, other).unwrap_or(0.0) < likely(self.steps[i]);
            if m != other && goes() && nearer() {
                out.push(m);
            }
            if out.len() >= MANY {
                break;
            }
        }
        if !own {
            out.push(w);
        }
        out.truncate(MANY);
    }
    /// The words that speak for the families of two words.
    pub fn families(&self, w: u32, c: u32) -> [Vec<u32>; 2] {
        let mut room = Room::default();
        self.family(w, c, &mut room[0]);
        self.family(c, w, &mut room[1]);
        room
    }
    /// What is known of two words, or nothing if nobody else speaks for them. `p`: how likely they are akin by themselves.
    pub fn numbers(&self, w: u32, c: u32, p: f32, room: &mut Room) -> Option<[f32; NUMBERS]> {
        // The one that is known better first.
        let (a, b) = if (self.books[w as usize], c) >= (self.books[c as usize], w) { (w, c) } else { (c, w) };
        let [one, two] = room;
        self.family(a, b, one);
        self.family(b, a, two);
        let own = odds(p);
        let (first, second) = (one[0], two[0]);
        let [lesser, better, heads] = [(a, second), (first, b), (first, second)].map(|(x, y)| Some((x, y)).filter(|p| *p != (a, b)).and_then(|_| self.found(x, y)).map(odds));
        let (mut sum, mut all, mut best) = (0.0, 0.0, f32::MIN);
        for i in &*one {
            for j in two.iter().filter(|j| (*i, **j) != (a, b)) {
                let Some(o) = self.found(*i, *j).map(odds) else { continue };
                let weight = self.known(*i) * self.known(*j);
                (sum, all, best) = (sum + weight * o, all + weight, best.max(o));
            }
        }
        if all == 0.0 && lesser.or(better).or(heads).is_none() {
            return None;
        }
        let (mean, best) = if all > 0.0 { (sum / all, best) } else { (own, own) };
        let whole = |x: u32, y: u32| self.found(x, y).map_or(WHOLE, odds);
        let more = |x: u32, than: u32| (self.known(x) / self.known(than)).ln();
        Some([own, lesser.unwrap_or(own), better.unwrap_or(own), heads.or(lesser).or(better).unwrap_or(own), whole(b, second), whole(a, first), more(second, b), more(first, a), mean, best])
    }
    /// Settles it for the relatives of some words. What two words have in their rows together is done for both when the first of them has its turn, so the
    /// words have to be gone through in their order.
    pub fn settle(&self, words: Range<usize>, trees: &Trees, threads: usize) {
        share(threads, words.len(), 64, Room::default, |room, i| {
            let w = (words.start + i) as u32;
            for i in self.places(w) {
                let c = self.word[i];
                let other = self.place(c, w);
                if c < w && other.is_some() {
                    continue;
                }
                if let Some(x) = self.numbers(w, c, likely(self.steps[i]), room) {
                    let now = step(1.0 / (1.0 + (-x[0] - trees.odds(&x)).exp()));
                    self.now[i].store(now, Relaxed);
                    let _ = other.map(|i| self.now[i].store(now, Relaxed));
                }
            }
        });
    }
    /// How likely two words are akin as it is settled.
    pub fn settled(&self, w: u32, c: u32) -> Option<f32> {
        self.place(w, c).map(|i| likely(self.now[i].load(Relaxed)))
    }
    /// How many relatives all words have together.
    pub fn len(&self) -> usize {
        self.word.len()
    }
    pub fn is_empty(&self) -> bool {
        self.word.is_empty()
    }
    /// How much memory it takes.
    pub fn bytes(&self) -> usize {
        4 * (self.at.len() + self.first.len() + self.near.len() + self.word.len()) + 4 * self.word.len() + self.books.len()
    }
}

#[cfg(test)]
mod tests {
    use super::super::web::small_known;
    use super::*;

    /// Four words of one family and one that only looks like them.
    fn web() -> Web {
        let names = [("aufmachen", 9), ("kurzmachen", 2), ("machen", 18), ("macher", 17), ("machete", 10)];
        let akin = |a, b| (a, b, 0.99);
        small_known(&names, &[akin("aufmachen", "machen"), akin("kurzmachen", "machen"), akin("aufmachen", "kurzmachen"), akin("machen", "macher"), ("kurzmachen", "machete", 0.95), ("machen", "machete", 0.3), ("macher", "machete", 0.3)])
    }

    #[test]
    fn the_best_known_words_speak_for_a_family() {
        let web = web();
        let heads = Heads::read(&web, 2).unwrap();
        let id = |w: &str| web.number(w).unwrap();
        let named = |of: Vec<u32>| of.into_iter().map(|w| web.word(w).unwrap()).collect::<Vec<_>>();
        let [one, other] = heads.families(id("kurzmachen"), id("machete")).map(named);
        assert_eq!((one, other), (["machen", "aufmachen", "kurzmachen"].map(String::from).to_vec(), vec!["machete".to_string()]));
        let x = heads.numbers(id("kurzmachen"), id("machete"), 0.95, &mut Room::default()).unwrap();
        // The same from the other side, and what the trees get says that the main word is hardly akin.
        assert_eq!(Some(x), heads.numbers(id("machete"), id("kurzmachen"), 0.95, &mut Room::default()));
        let of = |name: &str| x[NAMES.iter().position(|n| *n == name).unwrap()];
        assert!((of("p") - odds(0.95)).abs() < 1e-6 && (of("lesser") - odds(0.3)).abs() < 0.1 && of("heads") == of("lesser") && of("mean") == of("lesser"), "{x:?}");
        assert!((of("rlesser") - 9f32.ln()).abs() < 1e-6 && of("rbetter") == 0.0 && of("slesser") > 4.0 && of("sbetter") == WHOLE);
        // Of two words that are known best themselves nobody else says anything if they were never seen together with others.
        let alone = small_known(&[("abc", 3), ("abd", 2)], &[("abc", "abd", 0.9)]);
        assert_eq!(Heads::read(&alone, 1).unwrap().numbers(0, 1, 0.9, &mut Room::default()), None);
    }

    #[test]
    fn what_they_say_is_settled_for_both() {
        let web = web();
        // One tree: less likely where the mean is low.
        let trees = Trees::read("0 1 3 8 0 1 2 0 -1 0 0 0 -4 -1 0 0 0 0").unwrap();
        let id = |w: &str| web.number(w).unwrap();
        for threads in [1, 3] {
            let heads = Heads::read(&web, threads).unwrap();
            heads.settle(0..web.len(), &trees, threads);
            let now = |a: &str, b: &str| heads.settled(id(a), id(b)).unwrap();
            assert!(now("kurzmachen", "machete") < 0.35 && now("kurzmachen", "machete") == now("machete", "kurzmachen"));
            assert!([("machen", "macher"), ("macher", "machen"), ("aufmachen", "kurzmachen")].iter().all(|(a, b)| now(a, b) > 0.98));
            assert_eq!((heads.settled(id("aufmachen"), id("machete")), heads.len(), web.pairs(threads)), (None, 14, Some(14)));
        }
    }
}
