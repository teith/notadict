//! What other forms of two words say of them: "riechen" and "Geruch" have little in common, "gerochen" and "Geruch" nearly everything.
//!
//! A verb has several stems, and derived words are often made of another one than the form that dictionaries give: Latin "actio" of "actum" and not
//! of "agere" (Aronoff, Morphology by Itself, 1994; Bonami, Boyé and Kerleroux on French, 2009). So linguists compare all of them, its principal parts.
//! Which forms a word has the dictionaries tell, where a headword leads to the article of another one. Nothing here belongs to a certain language.
//!
//! What a form is akin to is no proof: Spanish "barrió", he swept, has the letters of "barrio", a quarter, and its relatives. So it is told too
//! whether the form is a word of its own and whether that one means anything that the other means, and the trees weigh it all.

use super::{
    family::Map,
    laws::{Laws, Taken},
    shared::{share, Pairs, Rows, Tongue},
};

/// A dictionary leads from one of two words to the article of the other.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Link {
    /// How many do.
    pub books: u8,
    /// Whether they do so from the word that comes first in the list, and from the other one.
    pub from: [bool; 2],
}
/// `led`: from which words dictionaries lead to which others, each pair once for each of them.
pub fn links(words: usize, led: &[(u32, u32)]) -> Pairs<Link> {
    let mut all: Vec<u64> = led.iter().map(|(a, b)| (*a.min(b) as u64) << 33 | (*a.max(b) as u64) << 1 | (a > b) as u64).collect();
    all.sort_unstable();
    Pairs::new(words, || all.chunk_by(|a, b| a >> 1 == b >> 1).map(|r| {
        let from = [r[0] & 1 == 0, r[r.len() - 1] & 1 == 1];
        ((r[0] >> 33) as u32, (r[0] >> 1) as u32, Link { books: r.len().min(255) as u8, from })
    }))
}

/// From here on a form leads to what it is akin to, and from here on it counts as one of several that do.
const LIKELY: f32 = 0.3;
const SEVERAL: f32 = 0.5;
/// So many stems of a word are laid beside others.
const MANY: usize = 6;

/// What the trees get: how likely the best pair of a form and the other word is, how many such pairs there are; of this form how many dictionaries
/// lead from it, how well it is known beside its word as one of its own, how many have something to say of both, how many of these the same,
/// how likely both were akin by themselves, and whether it is the form or the word that it leads to; how long the stretch of letters is that it
/// shares, how many families have that, and how often words with it are linked; the best that [`Laws`] say of stems, for the vowels and the
/// consonants after them; and how many dictionaries lead from one of the two words to the other.
pub const NAMES: [&str; 14] = ["stem", "stems", "sbooks", "sown", "sboth", "ssaid", "sself", "sform", "slong", "shosts", "spower", "svowels", "scoda", "form"];

/// What the forms of two words say.
#[derive(Clone, Copy, Default, Debug)]
pub struct Said {
    pub best: f32,
    /// This form, and the word that it goes with.
    pub by: u32,
    of: u32,
    many: u8,
    /// The two are forms of one word themselves.
    own: bool,
}
impl Said {
    /// Whether a form is akin to the other one, and they are not just forms of one word.
    pub fn leads(&self) -> bool {
        self.best > 0.0
    }
    /// The form and the other one of two words, in their order.
    pub fn pair(&self, w: u32, c: u32) -> [u32; 2] {
        if self.of == w { [self.by, c] } else { [w, self.by] }
    }
}
#[derive(Default)]
pub struct Stems {
    /// How likely the words of each link are akin by themselves.
    likely: Pairs<f32>,
    /// Forms of each word with another root, one for each root.
    at: Vec<u32>,
    to: Vec<u32>,
}
impl Stems {
    pub fn new(t: &Tongue, rows: &Rows, laws: &Laws, threads: usize) -> Stems {
        let n = t.words.len();
        if t.forms.is_empty() {
            return Stems::default();
        }
        let mut found = share(threads, n, 256, || (Vec::new(), Vec::new()), |(likely, roots), w| {
            let w = w as u32;
            let mut all: Vec<(u32, Link)> = t.forms.of(w).collect();
            if all.is_empty() {
                return;
            }
            for (c, p) in rows.of(w) {
                if c > w && all.binary_search_by_key(&c, |x| x.0).is_ok() {
                    likely.push((w, c, p));
                }
            }
            all.sort_by_key(|x| (std::cmp::Reverse(x.1.books), std::cmp::Reverse(t.known[x.0 as usize]), x.0));
            let own = laws.take(t.words.get(w as usize));
            let (mut seen, mut some) = (Vec::new(), Vec::new());
            for (c, _) in all {
                if let Some(root) = laws.root(&laws.take(t.words.get(c as usize)), &own).filter(|r| !seen.contains(r)) {
                    seen.push(root);
                    some.push(c);
                    if some.len() == MANY {
                        break;
                    }
                }
            }
            if !some.is_empty() {
                roots.push((w, some));
            }
        });
        let mut likely: Vec<(u32, u32, f32)> = found.iter_mut().flat_map(|f| std::mem::take(&mut f.0)).collect();
        likely.sort_unstable_by_key(|x| (x.0, x.1));
        let mut roots: Vec<(u32, Vec<u32>)> = found.into_iter().flat_map(|f| f.1).collect();
        roots.sort_unstable_by_key(|x| x.0);
        let mut at = vec![0u32; n + 1];
        roots.iter().for_each(|r| at[r.0 as usize + 1] = r.1.len() as u32);
        (0..n).for_each(|i| at[i + 1] += at[i]);
        Stems { likely: Pairs::new(n, || likely.iter().copied()), at, to: roots.into_iter().flat_map(|r| r.1).collect() }
    }
    pub fn is_empty(&self) -> bool {
        self.at.is_empty()
    }
    fn roots(&self, w: u32) -> &[u32] {
        if self.is_empty() { &[] } else { &self.to[self.at[w as usize] as usize..self.at[w as usize + 1] as usize] }
    }
    /// What the forms of a word say of it and others, and what the forms of those do: all words that are worth to be looked at beside it.
    pub fn about(&self, t: &Tongue, rows: &Rows, w: u32, out: &mut Map<Said>) {
        out.clear();
        if self.is_empty() {
            return;
        }
        let known = |w: u32| t.known[w as usize];
        let mut add = |c: u32, p: f32, by: u32, of: u32| {
            let s = out.entry(c as u64).or_default();
            // Of those as likely the one that is no word of its own.
            if p > s.best || p == s.best && (known(by), by) < (known(s.by), s.by) {
                *s = Said { best: p, by, of, ..*s };
            }
            s.many = s.many.saturating_add((p >= SEVERAL) as u8);
        };
        for (x, _) in t.forms.of(w) {
            rows.of(x).take_while(|r| r.1 >= LIKELY).filter(|r| r.0 != w).for_each(|(c, p)| add(c, p, x, w));
        }
        for (x, p) in rows.of(w).take_while(|r| r.1 >= LIKELY) {
            t.forms.of(x).filter(|r| r.0 != w).for_each(|(c, _)| add(c, p, x, c));
        }
        t.forms.of(w).for_each(|(c, _)| out.entry(c as u64).or_default().own = true);
    }
    /// [`NAMES`] but for what stretches and laws say. `w` and `c`: the two words.
    pub fn numbers(&self, t: &Tongue, said: Option<&Said>, w: u32, c: u32) -> [f32; 8] {
        let Some(s) = said.filter(|s| s.leads()) else { return [0.0; 8] };
        let link = t.forms.get(s.by, s.of).unwrap_or_default();
        let known = |w: u32| t.known[w as usize] as f32;
        let both = t.masks.weight(s.by, s.of);
        debug_assert!(s.of == w || s.of == c);
        [
            s.best, s.many.min(10) as f32, link.books.min(12) as f32, (known(s.by) / known(s.of).max(1.0)).min(3.0), both.min(12.0), t.links.get(s.by, s.of).unwrap_or(0) as f32 / (both + 1.0),
            self.likely.get(s.by, s.of).unwrap_or(0.0), link.from[(s.by > s.of) as usize] as u8 as f32,
        ]
    }
    /// The best that [`Laws`] say of stems of one word beside the other. `x` and `y`: the two, `take`: takes a word apart.
    pub fn laws<'a>(&self, laws: &Laws, (w, x): (u32, &Taken<'a>), (c, y): (u32, &Taken<'a>), take: impl Fn(u32) -> Taken<'a>) -> [f32; 2] {
        let one = self.roots(w).iter().map(|s| laws.turned(&take(*s), y));
        let two = self.roots(c).iter().map(|s| laws.turned(x, &take(*s)));
        one.chain(two).max_by(|a, b| (a[0] * a[1]).total_cmp(&(b[0] * b[1])).then(a[0].total_cmp(&b[0]))).filter(|b| b[0] >= 0.0).unwrap_or([-1.0; 2])
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::{family::Words, shared::{Hints, Masks}},
        *,
    };

    /// "Barrió", he swept, is a form of "barrer" and written like "barrio", a quarter; "riechen" has the stem of "Geruch" in one of its forms.
    #[test]
    fn forms_tell_of_their_words() {
        let all = ["barrer", "barriada", "barrio", "gerochen", "geruch", "riechen", "riecher"];
        let [barrer, barriada, barrio, gerochen, geruch, riechen, riecher] = std::array::from_fn(|i| i as u32);
        let mut words = Words::default();
        all.iter().for_each(|w| _ = words.push(&w.encode_utf16().collect::<Vec<_>>()));
        let mut t = Tongue::new(words, vec![4, 2, 4, 1, 3, 6, 2], 8, 1);
        // Three dictionaries have articles of "barrio" and "barrer" and say nothing of both, two lead from "gerochen".
        t.masks = Masks::new(7, &[(1.0, &[0b101]), (1.0, &[0b101]), (1.0, &[0b101])]);
        t.forms = links(7, &[(barrio, barrer), (gerochen, riechen), (gerochen, riechen)]);
        assert_eq!(t.forms.get(riechen, gerochen), Some(Link { books: 2, from: [true, false] }));
        assert_eq!(t.forms.get(barrer, barrio), Some(Link { books: 1, from: [false, true] }));
        let pairs = [(gerochen, geruch, 0.9), (riechen, riecher, 0.97), (barriada, barrio, 0.97), (riechen, gerochen, 0.6)].map(|(a, b, p)| Rows::pack(a, b, p, Hints::default()));
        let rows = Rows::new(&t, pairs.to_vec(), 10, 1);
        let laws = Laws::default();
        let stems = Stems::new(&t, &rows, &laws, 1);
        let about = |w: u32| {
            let mut out = Map::default();
            stems.about(&t, &rows, w, &mut out);
            out
        };
        // From either side.
        for (w, c) in [(riechen, geruch), (geruch, riechen)] {
            let said = about(w)[&(c as u64)];
            assert!(said.leads() && said.pair(w, c) == if w == riechen { [gerochen, geruch] } else { [geruch, gerochen] }, "{said:?}");
            let [stem, stems, books, own, both, same, by_itself, form] = stems.numbers(&t, Some(&said), w, c);
            assert!((stem - 0.9).abs() < 0.03 && (by_itself - 0.6).abs() < 0.03, "{stem} {by_itself}");
            assert_eq!([stems, books, both, same, form], [1.0, 2.0, 0.0, 0.0, 1.0]);
            assert!((own - 1.0 / 6.0).abs() < 1e-6);
        }
        // This form is a word of its own, and the dictionaries that have both mean different things by them.
        let said = about(barrer)[&(barriada as u64)];
        let [_, _, books, own, both, same, by_itself, form] = stems.numbers(&t, Some(&said), barrer, barriada);
        assert_eq!([books, own, both, same, by_itself, form], [1.0, 1.0, 3.0, 0.0, 0.0, 1.0]);
        // A form and its word, and words that no form leads to.
        let said = about(riechen)[&(gerochen as u64)];
        assert!(!said.leads() && stems.numbers(&t, Some(&said), riechen, gerochen) == [0.0; 8]);
        assert!(about(riecher).get(&(geruch as u64)).is_none());
        assert_eq!(stems.numbers(&t, None, riecher, geruch), [0.0; 8]);
        // Where no dictionary leads anywhere nothing is said.
        t.forms = Pairs::default();
        let none = Stems::new(&t, &rows, &laws, 1);
        let mut out = Map::default();
        none.about(&t, &rows, riechen, &mut out);
        assert!(none.is_empty() && out.is_empty());
    }
}
