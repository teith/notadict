//! All changes that the roots of a language have, for a reader who wants to see them side by side: "ie" and "u" in "fließen" and "Fluss", "h" and "g" in
//! "ziehen" and "Zug", each with the roots that show it. They are gathered out of the families of a web when somebody asks for them, and kept nowhere.
//!
//! A web has words without the marks over their letters, and "kochen" and "Küche" differ by more than "o" and "u". So this takes two steps: [`Web::grades`]
//! finds which words have a root in common, and where that stands in them, and [`Grades::table`] is told how the dictionaries write these words.

use super::*;
use crate::related::{family::mix, laws::{letter, Grade, Set, Taken}, twins::{self, Marks}};
use std::{cmp::Reverse, collections::{BTreeMap, BTreeSet}};
use unicode_normalization::UnicodeNormalization;

/// The words whose relatives are gone through are the best known ones of the language. Nothing else is taken for a relative than what is among
/// so many of these.
const BEST: usize = 6000;
const WIDE: usize = 60_000;
/// How likely a relative is that shows a change, and how likely a part of a word is one.
const SURE: f32 = 0.9;
const PART: f32 = 0.5;
/// What is this likely is shown before the others, which are only possible: read by eye, of pairs out of free dictionaries nine of ten were right here, and
/// three of four below.
const BEFORE: f32 = super::SURE;
/// So many roots make a change. So many changes of each kind are told, each with so many roots.
const ROOTS: usize = 3;
const MOST: usize = 40;
const SHOWN: usize = 300;
/// If the relatives of a word go on with so many different letters after the same vowel, and with so many of them usual endings begin, no root goes on there:
/// "bauen", "Bautrupp", "baulich", but not "γράφω", "γραπτός", "γράμμα".
const OPEN: usize = 3;
const ENDS: usize = 2;
/// Blocks of texts that are read at once.
const READ: usize = 4096;
/// A mark that hardly ever stands over two vowels of a word, in no more than one word of so many that have it, tells where the stress is.
const STRESS: usize = 50;

/// A change, as it is between words of `roots` roots.
#[derive(Debug, PartialEq)]
pub struct Change {
    /// Whether it is the vowel of the root that changes, or the consonants after it.
    pub vowels: bool,
    pub turn: [String; 2],
    pub roots: usize,
    /// Two words for each of some roots, by their numbers in [`Grades::words`]: first those that are surely akin, so many of them, the best known ones of
    /// either part before the others.
    pub pairs: Vec<[usize; 2]>,
    pub sure: usize,
}
/// Words of a language, the best known ones first, and which of them have a root in common.
#[derive(Default)]
pub struct Grades {
    /// Folded, as the web has them.
    pub words: Vec<String>,
    letters: Vec<Vec<u16>>,
    /// The family of each.
    families: Vec<u32>,
    pairs: Vec<Pair>,
}
/// The best known words of a language that are no forms, the best first.
pub struct Best(Vec<Known>);
impl Best {
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn letters(&self, i: usize) -> &[u16] {
        &self.0[i].4
    }
}
/// The places of two words, their root, and whether that is surely one.
type Pair = ([usize; 2], Grade, bool);
/// How well known a word is, the best first, its number, its family, and its letters.
type Known = (Reverse<[u32; 2]>, u64, u32, u32, Vec<u16>);

impl Web {
    /// The best known words that are no forms.
    fn best(&self, threads: usize) -> Option<Vec<Known>> {
        let mut all: Vec<Known> = Vec::new();
        for from in (0..self.blocks()).step_by(READ) {
            let new = in_order(threads, from..(from + READ).min(self.blocks()), |b| {
                // Of a word that is two, "Masse" and "Maße", nobody knows here which of them is meant.
                let words = self.texts(b)?.into_iter().zip((b * BLOCK) as u32..).filter(|(t, w)| t.main.is_none() && self.twins.get(*w).is_none());
                Some(words.map(|(t, w)| (Reverse(t.heard.map(f32::to_bits)), mix(w as u64), w, t.family, t.word.encode_utf16().collect::<Vec<u16>>())).filter(|k| k.4.len() > 1).collect::<Vec<_>>())
            })?;
            all.extend(new.into_iter().flatten());
            if all.len() > WIDE {
                all.select_nth_unstable(WIDE);
                all.truncate(WIDE);
            }
        }
        all.sort_unstable();
        Some(all)
    }
    /// The best known words that are no forms, `most` of them.
    pub fn best_words(&self, most: usize, threads: usize) -> Option<Best> {
        let mut all = self.best(threads)?;
        all.truncate(most);
        Some(Best(all))
    }
    /// For each of some of these words, by their places: whether it is another one with more in front, "Haustür" for "Tür", and which ones are akin to it,
    /// as far as `least`.
    pub fn around(&self, best: &Best, of: &[usize], least: f32, threads: usize) -> Vec<(bool, Vec<usize>)> {
        let place: HashMap<u32, usize> = best.0.iter().enumerate().map(|(i, k)| (k.2, i)).collect();
        let number: HashMap<&[u16], u32> = best.0.iter().map(|k| (&k.4[..], k.2)).collect();
        let mut blocks: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        of.iter().enumerate().for_each(|(n, i)| blocks.entry(best.0[*i].2 as usize / BLOCK).or_default().push(n));
        let blocks: Vec<(usize, Vec<usize>)> = blocks.into_iter().collect();
        let mut out = vec![(false, vec![]); of.len()];
        for (n, own) in gather(share(threads, blocks.len(), 4, Vec::new, |found, b| {
            let Some(data) = self.rows(blocks[b].0) else { return };
            for n in &blocks[b].1 {
                let word = &best.0[of[*n]];
                let row: HashMap<u32, f32> = self.row(&data, word.2).unwrap_or_default().iter().map(|r| (r.word, r.likely)).collect();
                let begun = (1..word.4.len().saturating_sub(1)).any(|cut| number.get(&word.4[cut..]).and_then(|w| row.get(w)).is_some_and(|p| *p >= PART));
                let mut akin: Vec<usize> = row.iter().filter(|r| *r.1 >= least).filter_map(|r| place.get(r.0).copied()).collect();
                akin.sort_unstable();
                found.push((*n, (begun, akin)));
            }
        })) {
            out[n] = own;
        }
        out
    }
    /// Which of the best known words have a root in common, and where it stands in them.
    pub fn grades(&self, threads: usize) -> Option<Grades> {
        let all = self.best(threads)?;
        let place: HashMap<u32, usize> = all.iter().enumerate().map(|(i, k)| (k.2, i)).collect();
        let number: HashMap<&[u16], u32> = all.iter().map(|k| (&k.4[..], k.2)).collect();
        let often = self.laws.often(all.iter().map(|k| &k.4[..]));
        // Words of one block are read at once.
        let mut best: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        all.iter().take(BEST).enumerate().for_each(|(i, k)| best.entry(k.2 as usize / BLOCK).or_default().push(i));
        let best: Vec<(usize, Vec<usize>)> = best.into_iter().collect();
        let mut pairs = gather(share(threads, best.len(), 4, Vec::new, |found, n| {
            let Some(data) = self.rows(best[n].0) else { return };
            for i in &best[n].1 {
                let row = self.row(&data, all[*i].2).unwrap_or_default();
                found.extend(self.grades_of(*i, &row, &all, (&place, &number), &often));
            }
        }));
        pairs.sort_unstable_by_key(|p: &Pair| p.0);
        // Only those that are in a pair.
        let used: BTreeSet<usize> = pairs.iter().flat_map(|p| p.0).collect();
        let at: HashMap<usize, usize> = used.iter().enumerate().map(|(n, i)| (*i, n)).collect();
        pairs.iter_mut().for_each(|p| p.0 = p.0.map(|i| at[&i]));
        let letters: Vec<Vec<u16>> = used.iter().map(|i| all[*i].4.clone()).collect();
        Some(Grades { words: letters.iter().map(|l| String::from_utf16_lossy(l)).collect(), families: used.iter().map(|i| all[*i].3).collect(), letters, pairs })
    }
    /// The roots that the word at the place `i` has in common with its relatives.
    fn grades_of(&self, i: usize, row: &[Relative], all: &[Known], (place, number): (&HashMap<u32, usize>, &HashMap<&[u16], u32>), often: &Set) -> Vec<Pair> {
        let of: HashMap<u32, f32> = row.iter().map(|r| (r.word, r.likely)).collect();
        let ours: Taken = self.laws.take(&all[i].4);
        let mut out: Vec<Pair> = row.iter().filter(|r| r.likely >= SURE).filter_map(|r| {
            let y = *place.get(&r.word)?;
            let akin = |part: &[u16]| number.get(part).map(|n| *n == all[i].2 || of.get(n).is_some_and(|p| *p >= PART));
            Some(([i, y], self.laws.grade(&ours, &self.laws.take(&all[y].4), often, akin)?, r.likely >= BEFORE))
        }).collect();
        let mut next: BTreeMap<&[u16], BTreeMap<u16, bool>> = BTreeMap::new();
        for (root, letters) in out.iter().filter_map(|g| g.1.parted.as_ref()) {
            let next = next.entry(root).or_default();
            letters.iter().for_each(|(c, ending)| *next.entry(*c).or_default() |= ending);
        }
        let open: BTreeSet<Vec<u16>> = next.into_iter().filter(|n| n.1.len() >= OPEN && n.1.values().filter(|ending| **ending).count() >= ENDS).map(|n| n.0.to_vec()).collect();
        // The other one is gone through too if it is among the best.
        out.retain(|(p, g, _)| (p[0] < p[1] || p[1] >= BEST) && !g.only && (g.same || g.parted.as_ref().is_none_or(|r| !open.contains(&r.0))));
        out
    }
    /// See [`Laws::ends_with`].
    pub fn is_ending(&self, rest: &[u16]) -> bool {
        self.laws.ends_with(rest)
    }
}

/// Without a mark of stress over the letter: "ό" as "ο".
fn without_stress(c: u16) -> u16 {
    let letter = char::from_u32(c as u32).unwrap_or(' ');
    let bare: String = letter.nfd().filter(|m| !is_stress(*m)).nfc().collect();
    bare.encode_utf16().next().unwrap_or(c)
}
/// The grave, the acute, the circumflex, and that of Greek.
fn is_stress(mark: char) -> bool {
    matches!(mark, '\u{300}' | '\u{301}' | '\u{302}' | '\u{342}')
}
fn has_stress(c: u16) -> bool {
    char::from_u32(c as u32).is_some_and(|c| c.nfd().any(is_stress))
}

/// Words as the dictionaries write them, as far as marks tell one letter from another and not where the stress is. `marks`: of each word, if any dictionary
/// has it.
pub fn with_marks(words: &[Vec<u16>], marks: &[Option<Marks>]) -> Vec<Option<Vec<u16>>> {
    // Whether such marks tell the stress and nothing else the words show themselves.
    let many = marks.iter().flatten().map(|m| twins::letters_of(*m).filter(|c| has_stress(c.1)).count()).fold([0, 0], |n, many| [n[0] + (many > 0) as usize, n[1] + (many > 1) as usize]);
    let stress = many[1] * STRESS <= many[0];
    words.iter().zip(marks).map(|(word, m)| m.map(|m| {
        let mut word = word.clone();
        twins::letters_of(m).filter(|(at, _)| *at < word.len()).collect::<Vec<_>>().into_iter().for_each(|(at, c)| word[at] = if stress { without_stress(c) } else { c });
        word
    })).collect()
}
impl Grades {
    /// The changes, those of the most roots first. `marks`: which letters of each word have marks, if any dictionary has it. `is_ending`: whether that may
    /// stand behind a root, see [`Web::is_ending`].
    pub fn table(&self, is_ending: impl Fn(&[u16]) -> bool, marks: &[Option<Marks>]) -> Vec<Change> {
        let letters = with_marks(&self.letters, marks);
        // "ß" stands for two letters.
        let text = |w: &[u16]| { let mut sharp = false; String::from_utf16_lossy(&w.iter().copied().filter(|c| !std::mem::replace(&mut sharp, *c == 'ß' as u16)).collect::<Vec<_>>()) };
        // What is there in the one word and in the other one of each pair: the vowel, the consonants.
        let parts: Vec<Option<[[String; 2]; 2]>> = self.pairs.iter().map(|(p, g, _)| {
            let [x, y] = p.map(|i| letters[i].as_ref());
            let two = [(x?, g.at[0]), (y?, g.at[1])];
            let before = g.begin.last().copied().unwrap_or(0);
            Some([two.map(|(w, at)| letter(&w[at[0]..at[1]], before)), two.map(|(w, at)| text(&w[at[1]..at[2]]))])
        }).collect();
        let mut count: HashMap<[String; 2], usize> = HashMap::new();
        for (_, after) in parts.iter().zip(&self.pairs).filter_map(|(p, pair)| Some((pair, &p.as_ref()?[1]))).filter(|(pair, after)| pair.1.after && after[0] != after[1]) {
            *count.entry(sorted(after.clone())).or_default() += 1;
        }
        // Consonants behind those of the root may belong to the ending: "чн" and "ый" in "вечный". That is so if without them nothing changes, or what
        // changes more often anyway.
        let of_root = |p: &[usize; 2], g: &Grade, after: &[String; 2]| {
            let mut best = (count.get(&sorted(after.clone())).copied().unwrap_or(0), after.clone());
            for (i, (w, at)) in p.iter().zip(g.at).enumerate() {
                let (all, written) = (&self.letters[*w], letters[*w].as_ref()?);
                for cut in (at[1] + 1..at[2]).filter(|c| all[*c] != all[*c - 1] && is_ending(&all[*c..])) {
                    let mut short = after.clone();
                    short[i] = text(&written[at[1]..cut]);
                    if short[0] == short[1] {
                        return None;
                    }
                    let many = count.get(&sorted(short.clone())).copied().unwrap_or(0);
                    if many > best.0 {
                        best = (many, short);
                    }
                }
            }
            Some(best.1)
        };
        // Pairs by their numbers, and whether the second word has the first of the two.
        let mut rows: BTreeMap<(bool, [String; 2]), Vec<(usize, bool)>> = BTreeMap::new();
        let mut put = |vowels: bool, turn: [String; 2], n: usize| {
            let second = turn[0] > turn[1];
            rows.entry((vowels, sorted(turn))).or_default().push((n, second));
        };
        for (n, ((p, g, _), parts)) in self.pairs.iter().zip(parts).enumerate() {
            let Some([vowels, after]) = parts else { continue };
            if vowels[0] != vowels[1] {
                put(true, vowels, n);
            }
            if let Some(after) = (g.after && after[0] != after[1]).then(|| of_root(p, g, &after)).flatten() {
                put(false, after, n);
            }
        }
        let mut out: Vec<Change> = rows.into_iter().filter_map(|((vowels, turn), pairs)| {
            let (pairs, sure) = self.roots(pairs, vowels);
            (pairs.len() >= ROOTS).then(|| Change { vowels, turn, roots: pairs.len(), pairs: pairs.into_iter().take(SHOWN).collect(), sure: sure.min(SHOWN) })
        }).collect();
        out.sort_by_key(|c| Reverse(c.roots));
        let mut left = [MOST; 2];
        out.retain(|c| { let n = &mut left[c.vowels as usize]; *n = n.saturating_sub(1); *n > 0 });
        out
    }
    /// Without the pairs that somebody knows better.
    pub fn retain(&mut self, keep: impl Fn(&str, &str) -> bool) {
        let words = &self.words;
        self.pairs.retain(|(p, ..)| keep(&words[p[0]], &words[p[1]]));
    }
    /// One pair for each root, and how many are sure: the one with the least around it. Words of one family have one root, and so have those that begin and
    /// end it alike.
    fn roots(&self, pairs: Vec<(usize, bool)>, vowels: bool) -> (Vec<[usize; 2]>, usize) {
        let mut of: Vec<usize> = (0..pairs.len()).collect();
        fn top(of: &mut [usize], mut i: usize) -> usize {
            while of[i] != i {
                of[i] = of[of[i]];
                i = of[i];
            }
            i
        }
        let mut first: HashMap<(u32, Vec<u16>), usize> = HashMap::new();
        for (n, (i, _)) in pairs.iter().enumerate() {
            let ([a, b], g, _) = &self.pairs[*i];
            let part = |w: usize, at: [usize; 3]| if vowels { &self.letters[w][at[1]..at[2]] } else { &self.letters[w][at[0]..at[1]] };
            let same = part(*a, g.at[0]).min(part(*b, g.at[1]));
            let root = (0, [&g.begin, &[0][..], same].concat());
            // 0: nothing is stated of its family.
            let families = [*a, *b].map(|w| self.families[w]).into_iter().filter(|f| *f > 0).map(|f| (f, vec![]));
            for key in families.chain([root]) {
                let other = *first.entry(key).or_insert(n);
                let (x, y) = (top(&mut of, other), top(&mut of, n));
                of[y] = x;
            }
        }
        let mut best: BTreeMap<usize, (bool, usize, usize, [usize; 2])> = BTreeMap::new();
        for (n, (i, second)) in pairs.iter().enumerate() {
            let (p, g, sure) = &self.pairs[*i];
            let new = (!sure, g.around, p[0] + p[1], if *second { [p[1], p[0]] } else { *p });
            best.entry(top(&mut of, n)).and_modify(|b| *b = (*b).min(new)).or_insert(new);
        }
        let mut all: Vec<(bool, usize, [usize; 2])> = best.into_values().map(|b| (b.0, b.2, b.3)).collect();
        all.sort_unstable();
        let sure = all.partition_point(|b| !b.0);
        (all.into_iter().map(|b| b.2).collect(), sure)
    }
}
fn sorted([a, b]: [String; 2]) -> [String; 2] {
    if a <= b { [a, b] } else { [b, a] }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pairs of these are only possible.
    const UNSURE: &[&str] = &["Schluss"];

    /// Words as dictionaries write them with what each pair has in common: the consonants before the vowel of the root, and then the vowels and the consonants
    /// after them.
    fn grades(pairs: &[(&str, &str, &str, [&str; 2], [&str; 2])], families: &[(&str, u32)]) -> (Grades, Vec<Option<Marks>>, Vec<String>) {
        let of = |w: &str| w.encode_utf16().collect::<Vec<u16>>();
        let mut written: Vec<String> = Vec::new();
        let mut number = |w: &str| written.iter().position(|o| o == w).unwrap_or_else(|| { written.push(w.to_string()); written.len() - 1 });
        let found: Vec<Pair> = pairs.iter().map(|(x, y, begin, one, two)| {
            let at = [(x, one), (y, two)].map(|(w, [vowel, after])| {
                let root = crate::fold(&format!("{begin}{vowel}{after}")).replace('ß', "ss");
                let from = crate::fold(w).replace('ß', "ss").find(&root).map(|i| crate::fold(w).replace('ß', "ss")[..i].chars().count()).unwrap() + begin.chars().count();
                let (vowel, after) = (vowel.chars().count(), after.replace('ß', "ss").chars().count());
                [from, from + vowel, from + vowel + after]
            });
            let grade = Grade { at, begin: of(begin), same: false, only: false, parted: None, after: true, around: x.len() + y.len() };
            ([number(x), number(y)], grade, !UNSURE.contains(x))
        }).collect();
        let folded: Vec<String> = written.iter().map(|w| crate::fold(w).replace('ß', "ss")).collect();
        let letters: Vec<Vec<u16>> = folded.iter().map(|w| of(w)).collect();
        let marks = written.iter().zip(&letters).map(|(w, l)| twins::marks(w, l)).collect();
        let families = written.iter().map(|w| families.iter().find(|f| f.0 == w).map_or(0, |f| f.1)).collect();
        (Grades { words: folded, letters, families, pairs: found }, marks, written)
    }
    fn show(of: &(Grades, Vec<Option<Marks>>, Vec<String>), is_ending: impl Fn(&[u16]) -> bool) -> Vec<String> {
        of.0.table(is_ending, &of.1).iter().map(|c| format!("{} {}: {}", c.turn.join("~"), c.roots, c.pairs.iter().map(|p| p.map(|i| &of.2[i][..]).join(" ")).collect::<Vec<_>>().join(", "))).collect()
    }

    /// Where usual endings begin after a vowel no root goes on.
    #[test]
    fn a_root_that_ends_with_its_vowel_shows_nothing() {
        use crate::related::{same, shared::joined, web::{save, small_rows}};
        let names = ["grafo", "gramma", "grapto", "poima", "poisi", "poitikos", "stima", "stisi"];
        let of = |names: &[&'static str]| names.iter().flat_map(|a| names.iter().filter(move |b| *b > a).map(move |b| (*a, *b, 0.97))).collect::<Vec<_>>();
        let (t, rows) = small_rows(&names.map(|w| (w, 1)), &[of(&names[..3]), of(&names[3..6]), of(&names[6..])].concat());
        let ends = ["", "a", "i", "ikos", "ma", "o", "si"].iter().map(|w| w.encode_utf16().collect()).collect();
        let none = || joined(names.len(), vec![]);
        let mut out = std::io::Cursor::new(Vec::new());
        let same = same::find(names.len(), &[], &none(), &none(), 1);
        save(&t, &rows, &same, (&vec![NONE; names.len()], &[]), (&Laws::with_ends(ends), &Changes::default()), &Goes::default(), &Turned::default(), &vec![], 1, &mut out).unwrap();
        let all = Web::open(std::sync::Arc::new(out.into_inner())).unwrap().grades(1).unwrap();
        let found: BTreeSet<[&str; 2]> = all.pairs.iter().map(|p| { let [a, b] = p.0.map(|i| &all.words[i][..]); [a.min(b), a.max(b)] }).collect();
        assert_eq!(found.into_iter().collect::<Vec<_>>(), [["grafo", "gramma"], ["grafo", "grapto"], ["gramma", "grapto"]]);
    }

    #[test]
    fn a_change_is_told_as_it_is_written() {
        let all = grades(&[
            ("Hof", "höflich", "h", ["o", "f"], ["ö", "f"]),
            ("Brot", "Brötchen", "br", ["o", "t"], ["ö", "t"]),
            ("hören", "horchen", "h", ["ö", "r"], ["o", "r"]),
            ("fließen", "Fluss", "fl", ["ie", "ß"], ["u", "ss"]),
            ("Schluss", "schließen", "schl", ["u", "ss"], ["ie", "ß"]),
            ("gießen", "Guss", "g", ["ie", "ß"], ["u", "ss"]),
            // Too few.
            ("ziehen", "Zug", "z", ["ie", "h"], ["u", "g"]),
            ("biegen", "Bogen", "b", ["ie", "g"], ["o", "g"]),
        ], &[]);
        // Each pair stands as the change does, whichever word was found first.
        assert_eq!(show(&all, |_| false), [
            "ie~u 4: fließen Fluss, gießen Guss, ziehen Zug, schließen Schluss",
            "ss~ß 3: Fluss fließen, Guss gießen, Schluss schließen",
            "o~ö 3: Hof höflich, Brot Brötchen, horchen hören",
        ]);
        // What is only possible stands at the end.
        assert_eq!(all.0.table(|_| false, &all.1).iter().map(|c| c.sure).collect::<Vec<_>>(), [3, 2, 3]);
        // And what the reader knows better is not there.
        let mut less = all;
        less.0.retain(|a, b| [a, b] != ["hof", "hoflich"]);
        assert_eq!(show(&less, |_| false).len(), 2);
    }

    #[test]
    fn a_root_counts_once() {
        let pairs = [
            ("finden", "Fund", "f", ["i", "nd"], ["u", "nd"]),
            // The same root with something before it, and a word of a family that another pair has too.
            ("erfinden", "Befund", "f", ["i", "nd"], ["u", "nd"]),
            ("binden", "Bund", "b", ["i", "nd"], ["u", "nd"]),
            ("Gebinde", "bündig", "b", ["i", "nd"], ["u", "nd"]),
            ("trinken", "Trunk", "tr", ["i", "nk"], ["u", "nk"]),
            ("sinken", "gesunken", "s", ["i", "nk"], ["u", "nk"]),
        ];
        let roots = |families: &[(&str, u32)]| grades(&pairs, families).0.table(|_| false, &grades(&pairs, families).1).iter().map(|c| c.roots).collect::<Vec<_>>();
        // Of most words nothing is known about their family, and that makes them no relatives.
        assert_eq!(roots(&[]), [4]);
        assert_eq!(roots(&[("Trunk", 7), ("sinken", 7)]), [3]);
        assert!(roots(&[("Trunk", 7), ("sinken", 7), ("finden", 7)]).is_empty());
    }

    #[test]
    fn marks_of_stress_are_no_change() {
        let greek = |more: &[(&'static str, &'static str, &'static str, [&'static str; 2], [&'static str; 2])]| {
            let all = [&[
                ("βρέχω", "βροχή", "βρ", ["ε", "χ"], ["ο", "χ"]),
                ("λέγω", "λόγος", "λ", ["ε", "γ"], ["ο", "γ"]),
                ("φέρω", "φορά", "φ", ["ε", "ρ"], ["ο", "ρ"]),
            ][..], more].concat();
            let all = grades(&all, &[]);
            show(&all, |_| false).into_iter().map(|l| l.split(':').next().unwrap().to_string()).collect::<Vec<_>>()
        };
        assert_eq!(greek(&[]), ["ε~ο 3"]);
        // Where words have several of them they are letters.
        assert_eq!(greek(&[("θέλημά", "θολή", "θ", ["ε", "λ"], ["ο", "λ"])]), ["έ~ο 3"]);
    }

    #[test]
    fn consonants_of_an_ending_are_cut_off() {
        let of = |w: &str| w.encode_utf16().collect::<Vec<u16>>();
        let all = grades(&[
            ("рука", "ручка", "р", ["у", "к"], ["у", "ч"]),
            ("река", "речка", "р", ["е", "к"], ["е", "ч"]),
            ("щека", "щёчка", "щ", ["е", "к"], ["е", "ч"]),
            ("бок", "бочка", "б", ["о", "к"], ["о", "ч"]),
            ("век", "вечный", "в", ["е", "к"], ["е", "чн"]),
            ("лук", "лучник", "л", ["у", "к"], ["у", "чн"]),
            ("сок", "сочный", "с", ["о", "к"], ["о", "чн"]),
            // Without the "н" nothing changes.
            ("мера", "мерный", "м", ["е", "р"], ["е", "рн"]),
            ("вера", "верный", "в", ["е", "р"], ["е", "рн"]),
            ("жир", "жирный", "ж", ["и", "р"], ["и", "рн"]),
        ], &[]);
        let ends = [of("ныи"), of("ник"), of("ный")];
        assert_eq!(show(&all, |w| ends.iter().any(|e| e == w)), ["к~ч 7: рука ручка, река речка, щека щёчка, бок бочка, век вечный, лук лучник, сок сочный"]);
        // If these are no endings, they belong to the root.
        assert_eq!(show(&all, |_| false).iter().map(|l| l.split(':').next().unwrap()).collect::<Vec<_>>(), ["к~ч 4", "к~чн 3", "р~рн 3"]);
    }
}
