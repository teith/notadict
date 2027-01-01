//! All that is known of two words once the first look has been taken: what the dictionaries say of them, the ways between them, what their
//! families have in common, who speaks for them, who else has the letters that they share, and what is stated of their origins.

use super::{
    families::{self, Families, Kindred, Mates, Sums},
    family::Map,
    laws::{Laws, Taken},
    origins::{self, Origins, Told},
    shared::{self as net, done, Hints, Item, Kins, Rows, Tongue, Voice, Ways},
    stems::{self, Said, Stems},
    stretch::{self, Stretches},
};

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

/// What all rows of a language teach before two words are laid side by side.
pub struct Learned {
    laws: Laws,
    /// Close families, and those that hold together by what is believed alone.
    kindred: [Kindred; 2],
    stretches: Option<Stretches>,
    stems: Stems,
    origins: Origins,
}
impl Learned {
    /// `rows` have to be marked.
    pub fn new(t: &Tongue, rows: &Rows, all: &[Source], told: Told, threads: usize) -> Learned {
        let laws = Laws::learn(t, rows, threads);
        let kindred = Families::both(t, rows, threads).map(|f| Kindred::new(t, rows, f, all, threads));
        done("it is known what families have in common");
        let origins = Origins::new(t, told, [&kindred[0].families, &kindred[1].families], threads);
        let stems = if net::knob("stems", 1.0) > 0.0 { Stems::new(t, rows, &laws, threads) } else { Stems::default() };
        Learned { laws, kindred, stretches: None, stems, origins }
    }
    /// What forms say of a word and others.
    pub fn stems(&self, t: &Tongue, rows: &Rows, w: u32, out: &mut Map<Said>) {
        self.stems.about(t, rows, w, out);
    }
    /// Whether a dictionary states origins.
    pub fn states(&self) -> bool {
        !self.origins.is_empty()
    }
    /// Looks who else has the letters that the words of each pair in the rows share, and of each that forms lead to.
    pub fn share(&mut self, t: &Tongue, rows: &Rows, threads: usize) {
        let stems = std::mem::take(&mut self.stems);
        self.share_some(t, &|w| {
            let (w, mut said) = (w as u32, Map::default());
            stems.about(t, rows, w, &mut said);
            let found = said.iter().filter(|s| s.1.found()).map(|s| *s.0 as u32);
            rows.all(w).map(|x| x.0).chain(found).filter(|c| *c > w).map(|c| (w, c)).collect()
        }, t.words.len(), threads);
        self.stems = stems;
    }
    /// The same of some pairs. `pairs`: those of the i-th of `n` parts.
    pub fn share_some(&mut self, t: &Tongue, pairs: &(dyn Fn(usize) -> Vec<(u32, u32)> + Sync), n: usize, threads: usize) {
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
    /// Turns to a word that others are laid beside. `wanted`: these, and `found`: those as well that only forms lead to.
    pub fn turn(&self, s: &mut Sides<'a>, w: u32, wanted: impl Fn(u32) -> bool, found: bool) {
        s.own = self.l.laws.take(self.t.words.get(w as usize));
        s.one.turn(self.rows, w);
        self.l.kindred.iter().zip(&mut s.sums).for_each(|(k, sums)| k.turn(self.rows, sums, w));
        self.l.origins.turn(&mut s.origin, w);
        self.l.stems(self.t, self.rows, w, &mut s.said);
        let said = &s.said;
        self.t.ways(w, self.rows, &mut s.ways, |c| wanted(c) || found && said.get(&(c as u64)).is_some_and(Said::found));
    }
    /// How likely the word that is turned to was akin to another one.
    pub fn likely(&self, s: &Sides, c: u32) -> f32 {
        s.one.find(self.rows, c).map_or(net::UNSEEN, |f| f.0)
    }
    /// The words that forms lead to: how likely the best pair of them is.
    pub fn stems<'s>(&'s self, s: &'s Sides) -> impl Iterator<Item = (u32, f32)> + 's {
        s.said.iter().filter(|s| s.1.found()).map(|(c, s)| (*c as u32, s.best))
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
        put(&said.zip(stretches).map_or([0.0; 3], |(x, s)| {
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
