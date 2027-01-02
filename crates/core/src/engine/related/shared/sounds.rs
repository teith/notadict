//! Which letters of two languages answer to one another, for a table, out of what the reader's dictionaries translate: see [`crate::related::sounds`].
//!
//! Words of two languages mean the same if a dictionary translates the one by the other. Most readers have no dictionary between just these two, but several
//! that lead from both to a third language: "llave" and "chiave" are both "ключ".

use super::{abroad::AKIN, grades::Written, steps::threads, whole::Whole, *};
use crate::{crew, related::{abroad::Letters, shared::Trees, sounds::{self, Place, Taught, Two}, web::{with_marks, Best}}};

/// Only the best known words of a language are looked at, so many of them.
const BEST: usize = 20_000;
/// So many dictionaries between two languages are read, the largest ones, and so many third languages are gone through.
const BOOKS: usize = 6;
const THIRD: usize = 2;
/// What more words than that are translated by does not tell which of them belong together.
const SAME: usize = 12;
/// So many pairs are laid side by side.
const MOST: usize = 6000;
/// So many numbers tell how likely two words are of one origin, see [`numbers`].
const NUMBERS: usize = 11;
/// For words whose roots cannot be laid side by side.
const NO_ROOT: f32 = -30.0;
/// No other pair at all, and how far one that is there stays behind at most.
const NEVER: f32 = -99.0;
const FAR: f32 = 8.0;
/// From here on two words are surely of one origin.
const SURE: f32 = 0.95;
/// Relatives in a language count as one root from here on.
const ROOT: f32 = 0.9;
/// Languages whose words are written with signs and not with letters for their sounds.
const SIGNS: [&str; 2] = ["ja", "zh"];

/// A dictionary, as what it says of the words of `of` in the language `in_`.
struct Book<'a> {
    info: &'a Info,
    live: &'a Arc<Live>,
    of: String,
    in_: String,
    whole: Option<Arc<Whole>>,
}
/// The best known words of a language: how the lists of dictionaries may have them, in order, with their numbers, and the keys of what texts say.
struct Lexicon {
    web: Arc<Web>,
    best: Best,
    list: Vec<(String, u32)>,
    keys: HashMap<u64, u32>,
    codes: Vec<Option<Vec<u16>>>,
}
fn said(text: &str) -> u64 {
    ties::short(ties::key(Space::Said, text))
}

impl Engine {
    /// All books that translate, from either of their languages.
    fn books<'a>(&self, notes: &steps::Notes, dicts: &'a [(Info, Arc<Live>)]) -> Vec<Book<'a>> {
        let mut out: Vec<Book> = dicts.iter().flat_map(|(info, live)| {
            let whole = self.whole_of(info);
            notes.of(&info.id).into_iter().filter_map(|of| {
                let in_ = if info.meta.from == of || whole.is_some() { &info.meta.to } else { &info.meta.from };
                (!in_.is_empty() && in_ != of).then(|| Book { info, live, of: of.to_string(), in_: in_.clone(), whole: whole.clone() })
            }).collect::<Vec<_>>()
        }).collect();
        out.sort_by_key(|b| std::cmp::Reverse(b.size()));
        out
    }
    fn lexicon(&self, lang: &str) -> Option<Lexicon> {
        let web = self.web_of(lang)?;
        let best = web.best_words(BEST, threads())?;
        let (table, mut list, mut codes) = (Letters::own(), Vec::new(), Vec::new());
        for i in 0..best.len() {
            let word = net::plain_text(&String::from_utf16_lossy(best.letters(i)));
            codes.push(table.word(&word));
            // "ß" is "ss" in a web.
            list.extend(word.contains("ss").then(|| (word.replace("ss", "ß"), i as u32)));
            list.push((word, i as u32));
        }
        list.sort_unstable();
        let keys = list.iter().rev().map(|(w, i)| (said(w), *i)).collect();
        Some(Lexicon { web, best, list, keys, codes })
    }
    /// What a book has for words of a language: the keys of texts in the other one, each with a word.
    fn meant(&self, b: &Book, lang: &str, words: &Lexicon) -> Vec<(u64, u32)> {
        let Some(open) = self.open_related(b.info, b.live) else { return vec![] };
        let lone = self.lone(b.info);
        let all = |f: &mut dyn FnMut(u64, u32)| {
            for part in open.ties.as_deref().unwrap_or(&[]).iter().chain(&lone) {
                let _ = part.all(|key, entry, note| if unspelled(note).0 & 3 != WEAK { f(key, entry) });
            }
        };
        let of = |n: u32| b.whole.as_ref().is_none_or(|w| w.has(n, &b.of));
        let mut out: Vec<(u64, u32)> = Vec::new();
        if b.of == lang {
            let list: Vec<&str> = words.list.iter().map(|w| &w.0[..]).collect();
            let mut ids: HashMap<u32, u32> = HashMap::new();
            let _ = b.live.words().numbered(&list, |at, n, e| {
                if whole(e.word) && of(n) {
                    ids.insert(n, words.list[at].1);
                }
            });
            all(&mut |key, entry| out.extend(ids.get(&entry).map(|w| (key, *w))));
        } else {
            let mut found: Vec<(u32, u32)> = Vec::new();
            all(&mut |key, entry| found.extend(words.keys.get(&key).filter(|_| of(entry)).map(|w| (entry, *w))));
            found.sort_unstable();
            let numbers: Vec<u32> = found.chunk_by(|a, b| a.0 == b.0).map(|r| r[0].0).collect();
            let mut keys: Vec<u64> = vec![0; numbers.len()];
            let _ = b.live.words().these(&numbers, |i, e| keys[i] = if whole(e.word) { said(bare(e.fold)) } else { 0 });
            out.extend(found.chunk_by(|a, b| a.0 == b.0).zip(keys).filter(|(_, k)| *k != 0).flat_map(|(run, k)| run.iter().map(move |r| (k, r.1))));
        }
        once(out)
    }
    /// Words of both languages that mean the same: how alike their letters are, how many dictionaries have them for one another, and how many translations they
    /// have in common in other languages.
    fn of_one_meaning(&self, books: &[Book], langs: [&str; 2], words: [&Lexicon; 2]) -> Vec<Meant> {
        let between = |a: &str, b: &str| books.iter().filter(|x| x.of == a && x.in_ == b || x.of == b && x.in_ == a).take(BOOKS).collect::<Vec<&Book>>();
        let two = |a: u32, b: u32| (a as u64) << 32 | b as u64;
        let mut direct: Vec<u64> = crew::each(between(langs[0], langs[1]), |b| {
            self.meant(b, langs[0], words[0]).into_iter().filter_map(|(k, a)| Some(two(a, *words[1].keys.get(&k)?))).collect::<Vec<_>>()
        }).into_iter().flat_map(once).collect();
        let size = |all: &[&Book]| all.iter().map(|b| b.size()).sum::<usize>();
        let thirds: BTreeSet<&str> = books.iter().flat_map(|b| [&b.of[..], &b.in_[..]]).filter(|l| !langs.contains(l)).collect();
        let mut thirds: Vec<(usize, [Vec<&Book>; 2])> = thirds.into_iter().map(|c| langs.map(|l| between(l, c))).map(|b| (size(&b[0]).min(size(&b[1])), b)).filter(|b| b.0 > 0).collect();
        thirds.sort_by_key(|b| std::cmp::Reverse(b.0));
        thirds.truncate(THIRD);
        let mut third: Vec<u64> = Vec::new();
        for (_, by) in thirds {
            let [x, y] = [0, 1].map(|s| once(crew::each(by[s].to_vec(), |b| self.meant(b, langs[s], words[s])).concat()));
            let mut rest = &y[..];
            for same in x.chunk_by(|a, b| a.0 == b.0) {
                rest = &rest[rest.partition_point(|r| r.0 < same[0].0)..];
                let other = &rest[..rest.iter().take_while(|r| r.0 == same[0].0).count()];
                if same.len() <= SAME && other.len() <= SAME {
                    third.extend(same.iter().flat_map(|a| other.iter().map(move |b| two(a.1, b.1))));
                }
            }
        }
        direct.sort_unstable();
        third.sort_unstable();
        let table = Letters::own();
        let counted = |all: &[u64]| all.chunk_by(|a, b| a == b).map(|r| (r[0], r.len() as f32)).collect::<Vec<_>>();
        let mut all: Vec<(u64, [f32; 2])> = counted(&direct).into_iter().map(|(p, n)| (p, [n, 0.0])).chain(counted(&third).into_iter().map(|(p, n)| (p, [0.0, n]))).collect();
        all.sort_unstable_by_key(|p| p.0);
        all.dedup_by(|b, a| {
            let same = a.0 == b.0;
            if same {
                a.1 = [a.1[0] + b.1[0], a.1[1] + b.1[1]];
            }
            same
        });
        crew::each(all.chunks(4096).collect(), |some: &[(u64, [f32; 2])]| {
            some.iter().filter_map(|(p, n)| {
                let pair = [(p >> 32) as u32, *p as u32];
                Some(Meant { pair, odds: table.between(words[0].codes[pair[0] as usize].as_ref()?, words[1].codes[pair[1] as usize].as_ref()?), by: *n })
            }).collect::<Vec<_>>()
        }).concat()
    }
    /// Those of them that are most likely of one origin, the best known ones first, and how likely that is.
    fn of_one_origin(&self, books: &[Book], langs: [&str; 2], words: [&Lexicon; 2]) -> Vec<([u32; 2], f32)> {
        let all = self.of_one_meaning(books, langs, words);
        let trees = &Trees::own()[9];
        let likely = crew::each(numbers(&all, words).chunks(1024).collect(), |some: &[[f32; NUMBERS]]| some.iter().map(|x| trees.part(x)).collect::<Vec<_>>()).concat();
        surest(&all, &likely)
    }
    /// For research/shared/sounds: words of one meaning in two languages, and the numbers that the trees get.
    pub(in crate::engine) fn sound_pairs(&self, langs: [&str; 2]) -> Result<Value> {
        let (notes, dicts) = (self.notes(), self.active());
        let [Some(x), Some(y)] = langs.map(|l| self.lexicon(l)) else { return Ok(json!([])) };
        let words = [&x, &y];
        let all = self.of_one_meaning(&self.books(&notes, &dicts), langs, words);
        Ok(all.iter().zip(numbers(&all, words)).map(|(m, x)| {
            let [a, b] = m.letters(words).map(String::from_utf16_lossy);
            json!([a, b, x])
        }).collect())
    }
    /// The languages that [`Engine::related_sounds`] may be asked for, those with the most to say first.
    pub(in crate::engine) fn sound_langs(&self, lang: &str, among: &HashSet<String>) -> Result<Value> {
        let notes = self.notes();
        let dicts: Vec<(Info, Arc<Live>)> = self.active().into_iter().filter(|d| among.contains(&d.0.id)).collect();
        Ok(json!(beside(&self.books(&notes, &dicts), lang, &notes.made())))
    }
    /// What answers to what in the words of two languages that have one origin: the consonants before the vowel of a root, that vowel, the consonants after it,
    /// each with how many roots show it and two words of some of these.
    pub(in crate::engine) fn related_sounds(&self, lang: &str, other: &str, among: &HashSet<String>) -> Result<Value> {
        let notes = self.notes();
        let dicts: Vec<(Info, Arc<Live>)> = self.active().into_iter().filter(|d| among.contains(&d.0.id)).collect();
        let books = self.books(&notes, &dicts);
        let langs = [lang, other];
        let [Some(x), Some(y)] = langs.map(|l| self.lexicon(l)) else { return Ok(json!([])) };
        let words = [&x, &y];
        let pairs = self.of_one_origin(&books, langs, words);
        // No compounds and no words with a prefix: their roots stand farther behind.
        let around = [0, 1].map(|s| {
            let of: Vec<usize> = pairs.iter().map(|p| p.0[s] as usize).collect();
            words[s].web.around(&words[s].best, &of, ROOT, threads())
        });
        let keep: Vec<usize> = (0..pairs.len()).filter(|n| around.iter().all(|a| !a[*n].0)).take(MOST).collect();
        let written: [Vec<Option<Written>>; 2] = [0, 1].map(|s| {
            let all: Vec<String> = keep.iter().map(|n| String::from_utf16_lossy(words[s].best.letters(pairs[*n].0[s] as usize))).collect();
            self.written(langs[s], &all, among)
        });
        let letters = [0, 1].map(|s| {
            let plain: Vec<Vec<u16>> = keep.iter().map(|n| words[s].best.letters(pairs[*n].0[s] as usize).to_vec()).collect();
            let marks: Vec<Option<Marks>> = written[s].iter().map(|w| w.as_ref().map(|w| w.marks)).collect();
            with_marks(&plain, &marks).into_iter().zip(plain).collect::<Vec<_>>()
        });
        let mut place: [HashMap<usize, usize>; 2] = Default::default();
        let known: Vec<usize> = (0..keep.len()).filter(|i| letters.iter().all(|l| l[*i].0.is_some())).collect();
        for (i, n) in known.iter().enumerate() {
            (0..2).for_each(|s| { place[s].insert(pairs[keep[*n]].0[s] as usize, i); });
        }
        let all: Vec<Two> = known.iter().map(|i| {
            let n = keep[*i];
            Two {
                plain: [0, 1].map(|s| letters[s][*i].1.clone()),
                letters: [0, 1].map(|s| letters[s][*i].0.clone().unwrap_or_default()),
                kin: (0..2).flat_map(|s| around[s][n].1.iter().filter_map(|w| place[s].get(w).copied()).collect::<Vec<_>>()).collect(),
                sure: pairs[n].1 >= SURE,
            }
        }).collect();
        let text = |i: &usize| [0, 1].map(|s| written[s][known[*i]].as_ref().map(|w| &w.word[..]));
        Ok(sounds::answers(&all).iter().map(|a| json!({
            "place": match a.place { Place::Before => 0, Place::Vowel => 1, Place::After => 2 },
            "two": a.two, "usual": a.usual, "roots": a.roots, "of": a.of, "sure": a.sure, "pairs": a.pairs.iter().map(text).collect::<Vec<_>>(),
        })).collect())
    }
}
/// What is known of each pair of words of one meaning, for the trees.
///
/// What the letters of any two languages say finds some pairs of one origin, and these teach what the letters of just these two languages say. So there are:
/// 0 the former, 1 how many dictionaries have the words for one another, 2 how many translations they have in common, 3 the latter for the whole words, 4 for
/// their roots, 5 the length of the shorter one, 6 what each of its letters says on the average; 7 and 8 how far the best other pair with one of the two
/// words stays behind, 9 and 10 how many pairs each of them has, the lesser number first.
fn numbers(all: &[Meant], words: [&Lexicon; 2]) -> Vec<[f32; NUMBERS]> {
    let first: Vec<f32> = all.iter().map(|m| chance(m.first())).collect();
    let two = |p: &[u32; 2]| { let own = [0, 1].map(|s| words[s].best.letters(p[s] as usize).to_vec()); Two { plain: own.clone(), letters: own, ..Two::default() } };
    let taught = Taught::by(&surest(all, &first).iter().take(MOST).map(|p| two(&p.0)).collect::<Vec<_>>());
    let mut out: Vec<[f32; NUMBERS]> = crew::each(all.chunks(512).collect(), |some: &[Meant]| some.iter().map(|m| {
        let own = m.letters(words);
        let (sum, root) = taught.odds(own);
        let length = own[0].len().min(own[1].len()) as f32;
        [m.odds, m.by[0], m.by[1], sum, root.unwrap_or(NO_ROOT), length, sum / length.max(3.0), 0.0, 0.0, 0.0, 0.0]
    }).collect::<Vec<_>>()).concat();
    // The best two pairs of each word, and how many it has.
    let own: Vec<f32> = all.iter().zip(&out).map(|(m, x)| m.second(x)).collect();
    let mut of: [HashMap<u32, (f32, f32, f32)>; 2] = Default::default();
    for ((m, z), s) in all.iter().zip(&own).flat_map(|p| [(p, 0), (p, 1)]) {
        let best = of[s].entry(m.pair[s]).or_insert((NEVER, NEVER, 0.0));
        *best = if *z > best.0 { (*z, best.0, best.2 + 1.0) } else { (best.0, best.1.max(*z), best.2 + 1.0) };
    }
    for ((m, z), x) in all.iter().zip(&own).zip(&mut out) {
        let [a, b] = [0, 1].map(|s| of[s][&m.pair[s]]);
        let before = |b: (f32, f32, f32)| (z - if *z >= b.0 { b.1 } else { b.0 }).clamp(-FAR, FAR);
        x[7..].copy_from_slice(&[before(a).min(before(b)), before(a).max(before(b)), a.2.min(b.2), a.2.max(b.2)]);
    }
    out
}
/// The pairs that are likely of one origin, each word with that one which goes with it best, and the best known ones first.
fn surest(all: &[Meant], likely: &[f32]) -> Vec<([u32; 2], f32)> {
    let mut found: Vec<([u32; 2], f32)> = all.iter().zip(likely).filter(|m| *m.1 >= AKIN).map(|(m, p)| (m.pair, *p)).collect();
    let mut best: [HashMap<u32, f32>; 2] = Default::default();
    for ((p, likely), s) in found.iter().flat_map(|f| [(f, 0), (f, 1)]) {
        best[s].entry(p[s]).and_modify(|b| *b = b.max(*likely)).or_insert(*likely);
    }
    found.retain(|(p, likely)| (0..2).all(|s| best[s][&p[s]] <= *likely));
    found.sort_unstable_by_key(|(p, _)| (p[0] as u64 + p[1] as u64, *p));
    found.truncate(2 * MOST);
    found
}
/// Two words of one meaning, by their numbers.
#[derive(Clone)]
struct Meant {
    pair: [u32; 2],
    odds: f32,
    by: [f32; 2],
}
fn chance(logit: f32) -> f32 {
    1.0 / (1.0 + (-logit).exp())
}
impl Meant {
    /// The logarithm of the odds that they have one origin, as far as one sees it at the first look.
    fn first(&self) -> f32 {
        -1.33 + 0.39 * self.odds.min(11.0) + self.said([1.0, 0.1], [0.58, 0.48])
    }
    /// The same with what the letters of just these two languages say.
    fn second(&self, x: &[f32; NUMBERS]) -> f32 {
        let root = if x[4] == NO_ROOT { 0.5 } else { 0.09 * x[4].clamp(-9.0, 20.0) };
        -1.13 + 0.27 * x[0].min(11.0) + self.said([0.94, 0.05], [0.53, 0.42]) + 0.04 * x[3].clamp(-15.0, 25.0) + root - 0.12 * x[5] + 0.24 * x[6].clamp(-5.0, 8.0)
    }
    fn said(&self, direct: [f32; 2], third: [f32; 2]) -> f32 {
        let of = |n: f32, [one, more]: [f32; 2]| if n > 0.0 { one + more * n.ln() } else { 0.0 };
        of(self.by[0], direct) + of(self.by[1], third)
    }
    fn letters<'a>(&self, words: [&'a Lexicon; 2]) -> [&'a [u16]; 2] {
        [0, 1].map(|s| words[s].best.letters(self.pair[s] as usize))
    }
}
impl Book<'_> {
    fn size(&self) -> usize {
        self.whole.as_ref().map_or(self.info.words as usize, |w| w.size(&self.of))
    }
}
/// The languages that have words in common with one, as far as the books tell, those with the most books before the others.
fn beside(books: &[Book], lang: &str, made: &[String]) -> Vec<String> {
    let mut sizes: HashMap<[&str; 2], usize> = HashMap::new();
    for b in books {
        *sizes.entry(if b.of < b.in_ { [&b.of, &b.in_] } else { [&b.in_, &b.of] }).or_default() += b.size();
    }
    let size = |a: &str, b: &str| sizes.get(&if a < b { [a, b] } else { [b, a] }).copied().unwrap_or(0);
    let all: BTreeSet<&str> = sizes.keys().flatten().copied().collect();
    let of = |other: &str| size(lang, other) + all.iter().map(|c| size(lang, c).min(size(other, c))).max().unwrap_or(0) / 4;
    let mut out: Vec<(usize, &String)> = made.iter().filter(|l| *l != lang && ![lang, &l[..]].iter().any(|l| SIGNS.contains(l))).map(|l| (of(l), l)).filter(|l| l.0 > 0).collect();
    out.sort_by_key(|l| std::cmp::Reverse(l.0));
    out.into_iter().map(|l| l.1.clone()).collect()
}
