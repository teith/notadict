//! The best known words of two families settle whether all the others are akin.
//!
//! Dictionaries tell a lot of "machen" and hardly anything of "kurzmachen": two of them have it, and none says what it means elsewhere. So nothing
//! speaks against "Machete" and "kurzmachen", which have most letters in common, while a good deal speaks against "Machete" and "machen". But
//! "kurzmachen" is made of "machen", so the one cannot be more likely than the other. Whoever wants to know whether two families are akin looks at
//! those words of theirs that are known best.
//!
//! Such a witness may know no more than that the letters go together, as "Docker" and "Dockendorf" do for "Dock" and "Dockendorf". So this is also where
//! it is settled how sure the web may be at all. It was taught where the origins of both words are known, and is right less often where they are not:
//! names, rare words and words made of others. The trees of this stage are taught by such pairs too, that somebody has judged.
//!
//! [`Heads::numbers`] are what trees get to know of it. See docs/SHARED.md for what that is worth and what was tried and left out.

use super::{
    shared::{lists, likely, share, step, Trees, AKIN, NEW},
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
/// A row may have been cut at so many relatives.
const FULL: usize = 1000;
/// The logarithm of the odds of a word and itself.
const WHOLE: f32 = 6.0;

/// What the trees get. First what others say, all but the ones that say so as the logarithm of the odds that two words are akin: the two themselves |
/// the better known one and the best known word of the other family | the best known one of its own family and the lesser known word | the best known
/// ones of both | how surely each of these belongs to its word, and how much better known it is, as a logarithm | all words that speak for the two
/// families, each with each, in the mean and the best | how many such pairs there are.
///
/// Then what the two are like themselves, the better known one first: how many speak for them and how usual the change between them is ([`Hints`]) | how
/// many letters go together and how many each has | how many words either was looked at together with, and how many of these surely are its relatives.
///
/// Last what dictionaries state: how surely the article of the one names the other, and how surely both come from a word that few others have | the most
/// of each among the other words that speak for the two families.
///
/// How many dictionaries have a word is not among them. Trees that know it are worse in languages that they have not seen.
///
/// [`Hints`]: super::shared::Hints
pub const NAMES: [&str; NUMBERS] =
    ["p", "lesser", "better", "heads", "slesser", "sbetter", "rlesser", "rbetter", "mean", "best", "others", "voice", "rule", "piece", "long1", "long2", "row1", "row2", "sure1", "sure2", "named", "shared", "fnamed", "fshared"];
pub const NUMBERS: usize = 24;
/// The lower bits of a byte have a [`step`], and the two above them one half of the [`Hints`] of a pair.
///
/// [`Hints`]: super::shared::Hints
const STEPS: u8 = 63;

/// All rows of a web, and which words are known best.
pub struct Heads {
    at: Vec<u32>,
    word: Vec<u32>,
    /// How likely each relative is, and above that how many speak for it.
    steps: Vec<u8>,
    /// Which piece of the word each relative goes with: where it begins and how long it is, and above these what dictionaries state of the two, see
    /// [`Hints`].
    ///
    /// [`Hints`]: super::shared::Hints
    pieces: Vec<[u8; 2]>,
    /// How many dictionaries have each word, and how many letters it has.
    sizes: Vec<[u8; 2]>,
    /// Places of the sure relatives of each word, the best known ones first.
    first: Vec<u32>,
    near: Vec<u32>,
    /// How likely two words are when that is settled, and above that how usual the change between them is.
    now: Vec<AtomicU8>,
}
/// Room for one thread.
pub type Room = [Vec<u32>; 2];
/// The relatives of one word that are asked for theirs: for each word of the list the step of how likely it is, or 0.
#[derive(Default)]
pub struct Close {
    of: Option<u32>,
    likely: Vec<u8>,
}
impl Close {
    fn at(&mut self, h: &Heads, w: u32) {
        if self.of == Some(w) {
            return;
        }
        self.likely.resize(h.sizes.len(), 0);
        if let Some(before) = self.of.replace(w) {
            h.places(before).for_each(|i| self.likely[h.word[i] as usize] = 0);
        }
        for i in h.places(w).filter(|i| h.now(*i) >= NEW) {
            self.likely[h.word[i] as usize] = h.now[i].load(Relaxed) & STEPS;
        }
    }
}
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
        let sizes = web.sizes(threads)?;
        // All of these are large, so they get no more room than they need, and only a few blocks at a time wait to be put into them.
        let (words, all) = (sizes.len(), web.pairs(threads)?);
        let mut h = Heads { at: Vec::with_capacity(words + 1), word: Vec::with_capacity(all), steps: Vec::with_capacity(all), pieces: Vec::with_capacity(all), sizes, first: vec![], near: vec![], now: Vec::with_capacity(all) };
        h.at.push(0);
        for from in (0..web.blocks()).step_by(BLOCKS) {
            for p in web.some_parts(from..(from + BLOCKS).min(web.blocks()), threads, |part| part)? {
                let before = h.word.len() as u32;
                h.at.extend(p.ends.iter().map(|e| before + e));
                h.word.extend(p.all.iter().map(|x| x.0));
                h.steps.extend(p.all.iter().zip(&p.hints).map(|(x, h)| x.1 | h << 6));
                h.now.extend(p.all.iter().zip(&p.hints).map(|(x, h)| AtomicU8::new(x.1 | h >> 2 << 6)));
                h.pieces.extend(p.pieces.iter().zip(&p.hints).map(|(x, h)| [x[0].min(STEPS) | (h >> 4) << 6, x[1].min(STEPS) | (h >> 6) << 6]));
            }
        }
        let (first, near) = lists(threads, h.sizes.len(), Vec::<u32>::new, |all, w, out| {
            all.clear();
            all.extend(h.places(w as u32).filter(|i| h.likely(*i) >= SURE).map(|i| i as u32));
            let (books, step) = (|i: u32| h.books(h.word[i as usize]), |i: u32| h.steps[i as usize] & STEPS);
            all.sort_unstable_by(|a, b| books(*b).cmp(&books(*a)).then(step(*b).cmp(&step(*a))).then(a.cmp(b)));
            out.extend(all.iter().take(KEPT));
        });
        (h.first, h.near) = (first, near);
        Some(h)
    }
    fn books(&self, w: u32) -> u8 {
        self.sizes[w as usize][0]
    }
    /// How likely the relative at a place is.
    fn likely(&self, place: usize) -> f32 {
        likely(self.steps[place] & STEPS)
    }
    fn piece(&self, place: usize) -> [u8; 2] {
        self.pieces[place].map(|x| x & STEPS)
    }
    fn places(&self, w: u32) -> Range<usize> {
        self.at[w as usize] as usize..self.at[w as usize + 1] as usize
    }
    fn sure(&self, w: u32) -> Range<usize> {
        self.first[w as usize] as usize..self.first[w as usize + 1] as usize
    }
    fn place(&self, a: u32, b: u32) -> Option<usize> {
        let own = self.places(a);
        self.word[own.clone()].binary_search(&b).ok().map(|i| own.start + i)
    }
    /// How likely two words are akin, or nothing if nobody has looked at them together: what the web does not have need not be unlikely.
    fn found(&self, a: u32, b: u32) -> Option<f32> {
        if a == b { Some(1.0) } else { self.pair(a, b).map(|(_, i)| self.likely(i)) }
    }
    /// What dictionaries state of a word and the relative at a place.
    fn said(&self, place: usize) -> [u8; 2] {
        self.pieces[place].map(|x| x >> 6)
    }
    fn known(&self, w: u32) -> f32 {
        (self.books(w) as f32).max(1.0)
    }
    /// The best known words of the family of `w`, as far as they go with the piece that it has in common with the other one, and are nearer to it than to
    /// that. It is one of them itself where nothing better is known.
    fn family(&self, w: u32, other: u32, out: &mut Vec<u32>) {
        out.clear();
        let piece = self.place(w, other).map(|i| self.piece(i));
        let mut own = false;
        for i in &self.near[self.sure(w)] {
            let (i, m) = (*i as usize, self.word[*i as usize]);
            if !own && self.books(m) <= self.books(w) {
                own = true;
                out.push(w);
            }
            let goes = || piece.is_none_or(|p| over(self.piece(i), p) as f32 >= OVER * p[1] as f32);
            let nearer = || self.found(m, other).unwrap_or(0.0) < self.likely(i);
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
    /// What is known of two words, one of which has the other at this place. What others would say stays as likely as the two are themselves where nobody does.
    pub fn numbers(&self, w: u32, place: usize, room: &mut Room) -> [f32; NUMBERS] {
        // The one that is known better first.
        let c = self.word[place];
        let (a, b) = if (self.books(w), c) >= (self.books(c), w) { (w, c) } else { (c, w) };
        let [one, two] = room;
        self.family(a, b, one);
        self.family(b, a, two);
        let own = odds(self.likely(place));
        let (first, second) = (one[0], two[0]);
        let [lesser, better, heads] = [(a, second), (first, b), (first, second)].map(|(x, y)| Some((x, y)).filter(|p| *p != (a, b)).and_then(|_| self.found(x, y)).map(odds));
        let (mut sum, mut all, mut best, mut others, mut said) = (0.0, 0.0, f32::MIN, 0.0, [0; 2]);
        for i in &*one {
            for j in two.iter().filter(|j| (*i, **j) != (a, b)) {
                let Some(o) = self.found(*i, *j).map(odds) else { continue };
                if let Some((_, place)) = self.pair(*i, *j) {
                    said = [0, 1].map(|k| said[k].max(self.said(place)[k]));
                }
                let weight = self.known(*i) * self.known(*j);
                (sum, all, best, others) = (sum + weight * o, all + weight, best.max(o), others + 1.0);
            }
        }
        let (mean, best) = if others > 0.0 { (sum / all, best) } else { (own, own) };
        let whole = |x: u32, y: u32| self.found(x, y).map_or(WHOLE, odds);
        let more = |x: u32, than: u32| (self.known(x) / self.known(than)).ln();
        let [voice, rule] = [self.steps[place], self.now[place].load(Relaxed)].map(|x| (x >> 6) as f32);
        let [long, rows, sure] = [[a, b].map(|x| self.sizes[x as usize][1] as f32), [a, b].map(|x| self.places(x).len() as f32), [a, b].map(|x| self.sure(x).len() as f32)];
        [
            own,
            lesser.unwrap_or(own),
            better.unwrap_or(own),
            heads.or(lesser).or(better).unwrap_or(own),
            whole(b, second),
            whole(a, first),
            more(second, b),
            more(first, a),
            mean,
            best,
            others,
            voice,
            rule,
            self.piece(place)[1] as f32,
            long[0],
            long[1],
            rows[0],
            rows[1],
            sure[0],
            sure[1],
            self.said(place)[0] as f32,
            self.said(place)[1] as f32,
            said[0] as f32,
            said[1] as f32,
        ]
    }
    /// The place of a relative in the row of a word, or the other way round.
    pub fn pair(&self, w: u32, c: u32) -> Option<(u32, usize)> {
        self.place(w, c).map(|i| (w, i)).or_else(|| self.place(c, w).map(|i| (c, i)))
    }
    /// The relatives of a word with their places.
    pub fn row(&self, w: u32) -> impl Iterator<Item = (u32, usize)> + '_ {
        self.places(w).map(|i| (self.word[i], i))
    }
    /// Settles it for the relatives of some words. What two words have in their rows together is done for both when the first of them has its turn, so the
    /// words have to be gone through in their order.
    pub fn settle(&self, words: Range<usize>, trees: &Trees, threads: usize) {
        share(threads, words.len(), 64, Room::default, |room, i| {
            let w = (words.start + i) as u32;
            for (c, i) in self.row(w) {
                let other = self.place(c, w);
                if c < w && other.is_some() {
                    continue;
                }
                let x = self.numbers(w, i, room);
                let now = step(1.0 / (1.0 + (-x[0] - trees.odds(&x)).exp()));
                for place in [Some(i), other].into_iter().flatten() {
                    self.now[place].store(self.now[place].load(Relaxed) & !STEPS | now, Relaxed);
                }
            }
        });
    }
    /// How likely the relative at a place is as it is settled.
    fn now(&self, place: usize) -> f32 {
        likely(self.now[place].load(Relaxed) & STEPS)
    }
    /// How likely two words are akin as it is settled.
    pub fn settled(&self, w: u32, c: u32) -> Option<f32> {
        self.place(w, c).map(|i| self.now(i))
    }
    /// The same when all rows are settled, or nothing if the row of `w` can do without the other one.
    ///
    /// A word that was refused stands there to say that it was looked at, or a question about `w` would come upon it through a third word that both are akin to
    /// and judge it knowing less. Most of them no third word leads to, and these only take room: a sixth to a quarter of all rows.
    pub fn kept(&self, w: u32, c: u32, near: &mut Close) -> Option<f32> {
        let p = self.settled(w, c)?;
        (p >= AKIN || self.met(w, c, near)).then_some(p)
    }
    /// Whether a third word leads from the one word to the other.
    fn met(&self, w: u32, c: u32, near: &mut Close) -> bool {
        near.at(self, w);
        let mine = |m: u32| Some(near.likely[m as usize]).filter(|step| *step > 0).map_or(0.0, likely);
        // A row that is full may lack the third word, and then that one may still have it.
        self.places(c).any(|i| mine(self.word[i]) * self.now(i) >= NEW)
            || self.places(c).len() >= FULL && self.places(w).any(|i| self.now(i) >= NEW && self.settled(self.word[i], c).is_some_and(|q| self.now(i) * q >= NEW))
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
        4 * (self.at.len() + self.first.len() + self.near.len() + self.word.len()) + 4 * self.word.len() + 2 * self.sizes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{shared::REFUSED, web::{small_known, small_said}};
    use super::*;

    /// Four words of one family and one that only looks like them.
    fn web() -> Web {
        stated(0)
    }
    /// The same where dictionaries state so much of each two.
    fn stated(said: u8) -> Web {
        let names = [("aufmachen", 9), ("kurzmachen", 2), ("machen", 18), ("macher", 17), ("machete", 10)];
        let akin = |a, b| (a, b, 0.99);
        small_said(&names, &[akin("aufmachen", "machen"), akin("kurzmachen", "machen"), akin("aufmachen", "kurzmachen"), akin("machen", "macher"), ("kurzmachen", "machete", 0.95), ("machen", "machete", 0.3), ("macher", "machete", 0.3)], said)
    }

    #[test]
    fn the_best_known_words_speak_for_a_family() {
        let web = web();
        let heads = Heads::read(&web, 2).unwrap();
        let id = |w: &str| web.number(w).unwrap();
        let named = |of: Vec<u32>| of.into_iter().map(|w| web.word(w).unwrap()).collect::<Vec<_>>();
        let [one, other] = heads.families(id("kurzmachen"), id("machete")).map(named);
        assert_eq!((one, other), (["machen", "aufmachen", "kurzmachen"].map(String::from).to_vec(), vec!["machete".to_string()]));
        let numbers = |h: &Heads, w: u32, c: u32| h.pair(w, c).map(|(w, place)| h.numbers(w, place, &mut Room::default())).unwrap();
        let x = numbers(&heads, id("kurzmachen"), id("machete"));
        // The same from the other side, and what the trees get says that the main word is hardly akin.
        assert_eq!(x, numbers(&heads, id("machete"), id("kurzmachen")));
        let of = |name: &str| x[NAMES.iter().position(|n| *n == name).unwrap()];
        let near = |a: f32, b: f32| (a - b).abs() < 0.1;
        assert!(near(of("p"), odds(0.95)) && near(of("lesser"), odds(0.3)) && of("heads") == of("lesser") && of("mean") == of("lesser"), "{x:?}");
        assert!((of("rlesser") - 9f32.ln()).abs() < 1e-6 && of("rbetter") == 0.0 && of("slesser") > 4.0 && of("sbetter") == WHOLE);
        // "Machete" is known better, and was looked at together with three words, of which the web believes in one. In the three of the other it believes.
        assert_eq!(["others", "long1", "long2", "row1", "row2", "sure1", "sure2"].map(of), [1.0, 7.0, 10.0, 3.0, 3.0, 1.0, 3.0]);
        // What dictionaries state of the two is told too, and nothing else is another for it.
        let y = numbers(&Heads::read(&stated(2 << 2 | 1), 2).unwrap(), id("kurzmachen"), id("machete"));
        assert!(x[..20] == y[..20] && x[20..] == [0.0; 4] && y[20..] == [1.0, 2.0, 1.0, 2.0], "{y:?}");
        // Of two words that are known best themselves nobody else says anything if they were never seen together with others.
        let alone = Heads::read(&small_known(&[("abc", 3), ("abd", 2)], &[("abc", "abd", 0.9)]), 1).unwrap();
        let x = numbers(&alone, 0, 1);
        assert!(x[1..4].iter().chain(&x[8..10]).all(|o| *o == x[0]) && x[10] == 0.0, "{x:?}");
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

    #[test]
    fn what_was_refused_is_kept_where_a_question_comes_upon_it() {
        // "Rates" leads from "rat" to "rate", and hardly to "ratio". Nothing leads to "rats", and nothing at all to "zoo".
        let names = ["rat", "rate", "rates", "ratio", "rats", "zoo"];
        let web = small_known(&names.map(|w| (w, 1)), &[("rat", "rates", 0.96), ("rate", "rates", 0.9), ("ratio", "rates", 0.2), ("rat", "rate", 0.02), ("rat", "ratio", 0.02), ("rat", "rats", 0.02), ("rats", "zoo", 0.4)]);
        let heads = Heads::read(&web, 1).unwrap();
        let id = |w: &str| web.number(w).unwrap();
        let mut near = Close::default();
        let mut kept = |w: &str| names.into_iter().filter(|c| heads.kept(id(w), id(c), &mut near).is_some()).collect::<Vec<_>>();
        assert_eq!(names.map(&mut kept), [vec!["rate", "rates"], vec!["rat", "rates"], vec!["rat", "rate", "ratio"], vec!["rates"], vec!["zoo"], vec!["rats"]]);
        // As the looks left them.
        assert_eq!((heads.kept(id("rat"), id("rate"), &mut Close::default()), web.pairs(1)), (Some(REFUSED), Some(14)));
    }
}
