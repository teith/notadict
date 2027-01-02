//! All that is known of two words once the first look has been taken: what the dictionaries say of them, the ways between them, what their
//! families have in common, who speaks for them, who else has the letters that they share, and what is stated of their origins.

use super::{
    families::{self, Families, Kindred, Mates, Sums},
    family::Map,
    laws::{Laws, Taken},
    origins::{self, Origins, Told},
    shared::{self as net, done, fill, Hints, Item, Kins, Rows, Tongue, Voice, Ways},
    stems::{self, Said, Stems},
    stretch::{self, Stretches},
};
use std::cmp::Reverse;

/// What the trees get: [`net::NAMES`], [`net::WAYS`], [`families::NAMES`] of close families and of wide ones, [`families::MATED`], two numbers of
/// silence, [`stretch::NAMES`], [`net::SIZE`], [`stems::NAMES`] and [`origins::NAMES`].
pub const NUMBERS: usize = net::NUMBERS + net::WAYS.len() + 2 * families::NAMES.len() + families::MATED.len() + 2 + stretch::NAMES.len() + net::SIZE.len() + stems::NAMES.len() + origins::NAMES.len();
pub fn names() -> Vec<String> {
    let mut names: Vec<String> = net::NAMES.iter().chain(&net::WAYS).chain(&families::NAMES).map(|n| n.to_string()).collect();
    names.extend(families::NAMES.iter().map(|n| format!("{n}.1")));
    names.extend(families::MATED.iter().chain(&["silent", "fsilent"]).chain(&stretch::NAMES).chain(&net::SIZE).chain(&stems::NAMES).chain(&origins::NAMES).map(|n| n.to_string()));
    names
}
/// Those that say something of origins.
pub fn stated(x: &[f32; NUMBERS]) -> &[f32] {
    &x[NUMBERS - origins::NAMES.len()..]
}
fn place(name: &str, of: &[&str]) -> usize {
    of.iter().position(|n| *n == name).unwrap()
}

/// A dictionary: what it says, its weight, the number of the language that it leads to, and which texts are akin in that one.
pub type Source<'a> = (&'a Voice, f32, usize, Vec<&'a Kins>);

/// Pairs that only third words lead to are judged as well if the best way is at least so good: a question knows far less of them. Those of the words that
/// are known best come first, for they are asked for most and lead to the others, as long as there is room: for so many more relatives, or for such a part
/// of those that are there.
const LED: f32 = 0.35;
const ROOM: f32 = 2e6;
const MORE: usize = 4;
/// Which words these are.
fn led(t: &Tongue, rows: &Rows, mut room: usize, threads: usize) -> Vec<bool> {
    const SOME: usize = 4096;
    let mut all: Vec<u32> = (0..t.words.len() as u32).filter(|w| !t.is_form(*w) && rows.of(*w).next().is_some()).collect();
    all.sort_by_cached_key(|w| (Reverse(t.known[*w as usize]), Reverse(rows.of(*w).count())));
    let mut out = vec![false; t.words.len()];
    for some in all.chunks(SOME) {
        let many = fill(threads, some.len(), |i| {
            let mut ways = Map::default();
            t.ways(some[i], rows, &mut ways, |_| true);
            rows.all(some[i]).for_each(|x| _ = ways.remove(&(x.0 as u64)));
            far(&ways).filter(|c| !t.is_form(*c)).count()
        });
        for (w, n) in some.iter().zip(many) {
            let Some(left) = room.checked_sub(n) else { return out };
            (out[*w as usize], room) = (true, left);
        }
    }
    out
}

/// What all rows of a language teach before two words are laid side by side.
pub struct Learned {
    laws: Laws,
    /// Close families, and those that hold together by what is believed alone.
    kindred: [Kindred; 2],
    stretches: Option<Stretches>,
    stems: Stems,
    origins: Origins,
    /// Those whose ways through third words are followed, see [`LED`].
    led: Vec<bool>,
}
impl Learned {
    /// `rows` have to be marked.
    pub fn new(t: &Tongue, rows: &Rows, all: &[Source], told: Told, threads: usize) -> Learned {
        let laws = Laws::learn(t, rows, threads);
        let kindred = Families::both(t, rows, threads).map(|f| Kindred::new(t, rows, f, all, threads));
        done("it is known what families have in common");
        let origins = Origins::new(t, told, [&kindred[0].families, &kindred[1].families], threads);
        done(&format!("{} pairs of words are joined by origins", origins.many_joined()));
        let stems = if net::knob("stems", 1.0) > 0.0 { Stems::new(t, rows, &laws, threads) } else { Stems::default() };
        Learned { laws, kindred, stretches: None, stems, origins, led: vec![] }
    }
    /// What forms say of a word and others.
    pub fn stems(&self, t: &Tongue, rows: &Rows, w: u32, out: &mut Map<Said>) {
        self.stems.about(t, rows, w, out);
    }
    /// Whether a dictionary states origins.
    pub fn states(&self) -> bool {
        !self.origins.is_empty()
    }
    /// Looks who else has the letters that the words of each pair share that another look will judge: of those in the rows, and of those that forms and third
    /// words lead to.
    pub fn share(&mut self, t: &Tongue, rows: &Rows, threads: usize) {
        self.led = led(t, rows, (net::knob("room", ROOM) as usize).max(rows.len() / MORE), threads);
        done(&format!("{} words lead to others through third ones", self.led.iter().filter(|l| **l).count()));
        let (stems, led, origins) = (std::mem::take(&mut self.stems), std::mem::take(&mut self.led), std::mem::take(&mut self.origins));
        self.share_some(t, &|w| {
            let (w, mut said, mut ways) = (w as u32, Map::default(), Map::default());
            if t.is_form(w) {
                return vec![];
            }
            stems.about(t, rows, w, &mut said);
            t.ways(w, rows, &mut ways, |c| c > w && (led[w as usize] || led[c as usize]));
            let found = said.keys().map(|c| *c as u32).chain(far(&ways)).chain(origins.joined(w).map(|x| x.0));
            let mut all: Vec<u32> = rows.all(w).map(|x| x.0).chain(found).filter(|c| *c > w && !t.is_form(*c)).collect();
            all.sort_unstable();
            all.dedup();
            all.into_iter().map(|c| (w, c)).collect()
        }, t.words.len(), threads);
        (self.stems, self.led, self.origins) = (stems, led, origins);
    }
    /// The same of some pairs. `pairs`: those of the i-th of `n` parts.
    pub fn share_some(&mut self, t: &Tongue, pairs: &(dyn Fn(usize) -> Vec<(u32, u32)> + Sync), n: usize, threads: usize) {
        self.stretches = Some(Stretches::new(t, &self.kindred[0].families, pairs, n, threads));
        done("it is known who else has which letters");
    }
}

/// The words that these ways are good enough for.
fn far(ways: &Map<Ways>) -> impl Iterator<Item = u32> + '_ {
    ways.iter().filter(|(_, e)| e.best() >= LED).map(|(c, _)| *c as u32)
}

/// The language, its rows and what is learned from these.
pub struct Deep<'a> {
    t: &'a Tongue,
    rows: &'a Rows,
    l: &'a Learned,
    /// Places of some numbers.
    at: [usize; 4],
}
/// So many words that others were laid beside stay as they were taken apart: the next words have mostly the same relatives.
const KEPT: usize = 4096;
/// Two words that are laid side by side, one of them beside many others.
pub struct Sides<'a> {
    one: Mates,
    two: Mates,
    sums: [Sums; 2],
    ways: Map<Ways>,
    origin: origins::Side,
    said: Map<Said>,
    own: Taken<'a>,
    taken: Vec<Option<(u32, Taken<'a>)>>,
}
impl<'a> Deep<'a> {
    pub fn new(t: &'a Tongue, rows: &'a Rows, l: &'a Learned) -> Deep<'a> {
        Deep { t, rows, l, at: [place("r1", &net::NAMES), place("r2", &net::NAMES), place("none_of", &net::NAMES), place("fnone", &families::NAMES)] }
    }
    pub fn sides(&self) -> Sides<'a> {
        let n = self.t.words.len();
        let sums = [self.l.kindred[0].sums(), self.l.kindred[1].sums()];
        Sides { one: Mates::new(n), two: Mates::new(n), sums, ways: Map::default(), origin: origins::Side::default(), said: Map::default(), own: self.l.laws.take(&[]), taken: (0..KEPT).map(|_| None).collect() }
    }
    /// Turns to a word that others are laid beside. `wanted`: these, and `new`: those as well that no look has found, see [`Deep::new_ones`].
    pub fn turn(&self, s: &mut Sides<'a>, w: u32, wanted: impl Fn(u32) -> bool, new: bool) {
        s.own = self.l.laws.take(self.t.words.get(w as usize));
        s.one.turn(self.rows, w);
        self.l.kindred.iter().zip(&mut s.sums).for_each(|(k, sums)| k.turn(self.rows, sums, w));
        self.l.origins.turn(&mut s.origin, w);
        self.l.stems(self.t, self.rows, w, &mut s.said);
        let (said, led, joined) = (&s.said, &self.l.led, self.l.origins.joined(w).map(|x| x.0).collect::<Vec<_>>());
        self.t.ways(w, self.rows, &mut s.ways, |c| wanted(c) || new && (said.contains_key(&(c as u64)) || c > w && (led[w as usize] || led[c as usize] || joined.binary_search(&c).is_ok())));
    }
    /// How likely the word that is turned to was akin to another one.
    pub fn likely(&self, s: &Sides, c: u32) -> f32 {
        s.one.find(self.rows, c).map_or(net::UNSEEN, |f| f.0)
    }
    /// The words that forms lead to: how likely the best pair of them is.
    pub fn stems<'s>(&'s self, s: &'s Sides) -> impl Iterator<Item = (u32, f32)> + 's {
        s.said.iter().map(|(c, s)| (*c as u32, s.best))
    }
    /// The words that are to be judged though no look has found the two: forms lead there, or third words do, or a dictionary names the one where it states
    /// the origin of the other. `there`: those that one has found.
    pub fn new_ones(&self, s: &Sides, w: u32, there: impl Fn(u32) -> bool) -> Vec<u32> {
        // From the other one of two words the same forms lead back, but where its row had no room for them.
        let forms = s.said.keys().map(|c| *c as u32).filter(|c| *c > w || self.rows.full(*c));
        let mut all: Vec<u32> = forms.chain(far(&s.ways).filter(|c| *c > w)).chain(self.joined(w).map(|x| x.0).filter(|c| *c > w)).filter(|c| !there(*c)).collect();
        all.sort_unstable();
        all.dedup();
        all
    }
    /// The words that origins lead to, see [`Origins::joined`].
    pub fn joined(&self, w: u32) -> impl Iterator<Item = (u32, f32)> + '_ {
        self.l.origins.joined(w)
    }
    /// The words that there are ways to: how likely each was by itself, and the best way.
    pub fn ways<'s>(&'s self, s: &'s Sides) -> impl Iterator<Item = (u32, f32, f32)> + 's {
        s.ways.iter().map(|(c, e)| (*c as u32, s.one.find(self.rows, *c as u32).map_or(net::UNSEEN, |f| f.0), e.best))
    }
    /// `w`: the word that is turned to, `item`: what the first look has seen of another one.
    pub fn numbers(&self, s: &mut Sides<'a>, w: u32, item: &Item) -> [f32; NUMBERS] {
        let (t, c) = (self.t, item.word);
        s.two.turn(self.rows, c);
        let shared = s.one.shared(&s.two, t, self.rows);
        let mut out = [0f32; NUMBERS];
        let mut end = 0;
        let mut put = |x: &[f32]| {
            out[end..end + x.len()].copy_from_slice(x);
            end += x.len();
        };
        put(&item.x);
        // Those that no list has are not believed in.
        let believed = if shared.p > 0.0 { (shared.p, item.hints) } else { (net::UNSEEN, Hints::default()) };
        let kept = &mut s.taken[c as usize % KEPT];
        if kept.as_ref().is_none_or(|k| k.0 != c) {
            *kept = Some((c, self.l.laws.take(t.words.get(c as usize))));
        }
        let other = &kept.as_ref().unwrap().1;
        put(&t.way(&s.own, other, believed.0, believed.1, s.ways.get(&(c as u64)).copied().unwrap_or_default(), &self.l.laws));
        let turned = self.l.stems.laws(&self.l.laws, (w, &s.own), (c, other), |w| self.l.laws.take(t.words.get(w as usize)));
        let close = self.l.kindred[0].numbers(self.rows, &mut s.sums[0], c, &shared);
        put(&close);
        put(&self.l.kindred[1].numbers(self.rows, &mut s.sums[1], c, &shared));
        put(&s.one.numbers(&s.two, &shared, t, self.rows));
        // How surprising it is that nothing is told, if words that differ like this mostly have something in common.
        let [r1, r2, none, fnone] = self.at;
        let quiet = -(1.0 - item.x[r1].max(item.x[r2]).min(0.97)).ln();
        put(&[quiet * item.x[none].max(0.0), quiet * close[fnone].max(0.0)]);
        let stretches = self.l.stretches.as_ref();
        put(&stretches.map_or([0.0; 9], |s| s.numbers(t, w, c)));
        put(&t.size());
        let said = s.said.get(&(c as u64));
        put(&self.l.stems.numbers(t, said, w, c));
        put(&said.filter(|s| s.leads()).zip(stretches).map_or([0.0; 3], |(x, s)| {
            let [a, b] = x.pair(w, c);
            let n = s.numbers(t, a, b);
            [n[0], n[4], n[6]]
        }));
        put(&turned);
        put(&[t.forms.get(w, c).filter(|_| !self.l.stems.is_empty()).map_or(0.0, |l| l.books.min(12) as f32)]);
        put(&self.l.origins.numbers(&mut s.origin, c));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::web::small_rows;
    use super::*;

    #[test]
    fn the_best_known_words_are_followed_first() {
        // Two families. "zug" leads to "abziehen" and that to nothing new, "bau" to "anbauen", and a third word of each lies between.
        let names = [("abzug", 3), ("abziehen", 5), ("anbau", 2), ("anbauen", 2), ("bau", 7), ("tür", 9), ("zug", 9)];
        let mut names = names.to_vec();
        names.sort_by_key(|n| n.0.encode_utf16().collect::<Vec<_>>());
        let (t, rows) = small_rows(&names, &[("zug", "abzug", 0.95), ("abzug", "abziehen", 0.9), ("bau", "anbau", 0.95), ("anbau", "anbauen", 0.3), ("bau", "abzug", 0.02)]);
        let id = |w: &str| t.find(&w.encode_utf16().collect::<Vec<_>>()).unwrap();
        let of = |room: usize| {
            let led = led(&t, &rows, room, 2);
            names.iter().map(|n| n.0).filter(|w| led[id(w) as usize]).collect::<Vec<_>>()
        };
        // Who has no relatives leads nowhere, and where the best way is a weak one nobody follows it.
        assert_eq!(of(100), ["abziehen", "abzug", "anbau", "anbauen", "bau", "zug"]);
        // There is room for one more: the way from "zug" to "abziehen", and "bau" needs none.
        assert_eq!((of(1), of(0)), (vec!["bau", "zug"], vec![]));
    }
}
