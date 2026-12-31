//! All that is known of two words once the first look has been taken: what the dictionaries say of them, the ways between them, what their
//! families have in common, who speaks for them, who else has the letters that they share, and what is stated of their origins.

use super::{
    families::{self, Families, Kindred, Mates, Sums},
    family::Map,
    laws::{Laws, Taken},
    origins::{self, Origins, Told},
    shared::{self as net, done, Hints, Item, Kins, Rows, Tongue, Voice, Ways},
    stretch::{self, Stretches},
};

/// What the trees get: [`net::NAMES`], [`net::WAYS`], [`families::NAMES`] of close families and of wide ones, [`families::MATED`], two numbers of
/// silence, [`stretch::NAMES`] and [`origins::NAMES`].
pub const NUMBERS: usize = net::NUMBERS + net::WAYS.len() + 2 * families::NAMES.len() + families::MATED.len() + 2 + stretch::NAMES.len() + origins::NAMES.len();
pub fn names() -> Vec<String> {
    let mut names: Vec<String> = net::NAMES.iter().chain(&net::WAYS).chain(&families::NAMES).map(|n| n.to_string()).collect();
    names.extend(families::NAMES.iter().map(|n| format!("{n}.1")));
    names.extend(families::MATED.iter().chain(&["silent", "fsilent"]).chain(&stretch::NAMES).chain(&origins::NAMES).map(|n| n.to_string()));
    names
}
/// What the trees for origins get: what the others think of two words, as the logarithm of the odds, and [`origins::NAMES`].
pub fn with_origins(odds: f32, x: &[f32; NUMBERS]) -> [f32; 1 + origins::NAMES.len()] {
    let mut out = [odds; 1 + origins::NAMES.len()];
    out[1..].copy_from_slice(&x[NUMBERS - origins::NAMES.len()..]);
    out
}
fn place(name: &str, of: &[&str]) -> usize {
    of.iter().position(|n| *n == name).unwrap()
}

/// A dictionary: what it says, its weight, the number of the language that it leads to, and which texts are akin in that one.
pub type Source<'a> = (&'a Voice, f32, usize, Vec<&'a Kins>);

/// What all rows of a language teach before two words are laid side by side.
pub struct Learned {
    laws: Laws,
    /// Close families, and those that hold together by what is believed alone.
    kindred: [Kindred; 2],
    stretches: Option<Stretches>,
    origins: Origins,
}
impl Learned {
    /// `rows` have to be marked.
    pub fn new(t: &Tongue, rows: &Rows, all: &[Source], told: Told, threads: usize) -> Learned {
        let laws = Laws::learn(t, rows, threads);
        let kindred = [("tested", 1.0), ("wide", 1000.0)].map(|(name, tested)| {
            let f = Families::find(t, rows, net::knob("fleast", 0.35), net::knob("dear", 0.45), net::knob(name, tested), threads);
            done(&format!("{} families", f.len()));
            Kindred::new(t, rows, f, all, threads)
        });
        done("it is known what families have in common");
        let origins = Origins::new(t, told, [&kindred[0].families, &kindred[1].families], threads);
        Learned { laws, kindred, stretches: None, origins }
    }
    /// Whether a dictionary states origins.
    pub fn states(&self) -> bool {
        !self.origins.is_empty()
    }
    /// Looks who else has the letters that some pairs share. `pairs`: those of the i-th of `n` parts.
    pub fn share(&mut self, t: &Tongue, pairs: &(dyn Fn(usize) -> Vec<(u32, u32)> + Sync), n: usize, threads: usize) {
        self.stretches = Some(Stretches::new(t, &self.kindred[0].families, pairs, n, threads));
        done("it is known who else has which letters");
    }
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
        Sides { one: Mates::new(n), two: Mates::new(n), sums, ways: Map::default(), origin: origins::Side::default(), own: self.l.laws.take(&[]), taken: (0..KEPT).map(|_| None).collect() }
    }
    /// Turns to a word that others are laid beside. `wanted`: these.
    pub fn turn(&self, s: &mut Sides<'a>, w: u32, wanted: impl Fn(u32) -> bool) {
        s.own = self.l.laws.take(self.t.words.get(w as usize));
        s.one.turn(self.rows, w);
        self.l.kindred.iter().zip(&mut s.sums).for_each(|(k, sums)| k.turn(self.rows, sums, w));
        self.l.origins.turn(&mut s.origin, w);
        self.t.ways(w, self.rows, &mut s.ways, wanted);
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
        let close = self.l.kindred[0].numbers(self.rows, &mut s.sums[0], c, &shared);
        put(&close);
        put(&self.l.kindred[1].numbers(self.rows, &mut s.sums[1], c, &shared));
        put(&s.one.numbers(&s.two, &shared, t, self.rows));
        // How surprising it is that nothing is told, if words that differ like this mostly have something in common.
        let [r1, r2, none, fnone] = self.at;
        let quiet = -(1.0 - item.x[r1].max(item.x[r2]).min(0.97)).ln();
        put(&[quiet * item.x[none].max(0.0), quiet * close[fnone].max(0.0)]);
        put(&self.l.stretches.as_ref().map_or([0.0; 9], |s| s.numbers(t, w, c)));
        put(&self.l.origins.numbers(&mut s.origin, c));
        out
    }
}
