//! Words of one root as all dictionaries together show them, made of the files that each dictionary
//! has already. No article is read. See [`net`] and docs/SHARED.md. The app goes through it in [`steps`], and
//! [`answer`] is what it shows, [`reasons`] why. [`Engine::web`] does the same at once, for experiments.

use super::*;
use crate::fold_marks;
use crate::related::{
    deep::{self, Deep, Learned},
    families::Families,
    forms::{self, NONE},
    laws::Laws,
    nest::Changes,
    origins::{self, Reader, Texts, Told},
    same::{self, Same},
    says::Says,
    shared::{self as net, done, fact, fill, gather, share, text_of, Hint, Item, Keys, Kins, Masks, Pairs, Rows, Tongue, Trees, Voice},
    stems,
    twins::{self, Goes, Marks, Spelled, Twins},
    web::{self, Turned, Web},
};
use std::{
    collections::{BTreeSet, HashSet},
    fmt::Write as _,
    ops::Range,
    path::Path,
    time::Instant,
};

mod abroad;
mod answer;
mod compare;
mod elsewhere;
mod grades;
mod nests;
mod reasons;
mod settle;
mod sounds;
mod stated;
mod steps;
mod tongues;
mod translated;
mod verdicts;
mod whole;
mod why;

pub(super) use answer::names_of_meanings;
pub(super) use steps::State;
pub(in crate::engine) use verdicts::Verdict;

/// Dictionaries that say what others say count for less, and from here on not at all.
const COUNTS: f32 = 0.3;
/// From here on a list has a word.
const LAST: f32 = 0.2;
/// Relatives of a word that a look keeps. With 80 the files are a tenth smaller, but roots with hundreds of compounds lose
/// right ones.
const KEEP: f32 = 1000.0;
/// Relatives of a word, and how likely they are, that other languages are told of when a web is there.
const TOLD: usize = 16;
const LIKELY: f32 = 0.3;
/// How the names of languages begin that nobody can tell. The rest is the dictionary that has the most words of it.
const OWN: &str = "x-";
/// What it takes to find out which headwords are forms, in bytes for each entry of a dictionary.
const ENTRY: u64 = 150;
/// A dictionary with more entries than that has every form that can be made, millions of which nobody else has.
const ENDLESS: usize = 1 << 21;
/// A word that a dictionary only leads to the article of another one is a form of it if no more dictionaries have it than
/// this part of those that have the other.
const LED: f32 = 0.35;
/// A language of which dictionaries write a larger part than that with hyphens at the ends writes words so: the verbs of Swahili, which
/// never stand without a beginning, or the roots of Sanskrit.
const STEMS: f32 = 0.05;

/// A dictionary, the languages it is of, and how much is given for what it says.
#[derive(Clone)]
struct Of {
    info: Info,
    live: Arc<Live>,
    from: String,
    to: String,
    weight: f32,
    /// For trials: its articles stand with other words, so many entries away.
    shift: u32,
    /// It does not say itself what language it is of.
    told: bool,
    /// The entries that are of that language, if not all are.
    only: Option<Arc<Vec<u64>>>,
    /// Which headings of its articles name languages, where these have told of which entries that is so. 0 for all others.
    level: u8,
    /// Entries of it that have nothing but a link to another one, and that.
    links: Arc<Vec<(u32, u32)>>,
}
/// What a dictionary says of the words of a language; `own`: it is one of that language, not one that leads there.
struct Voiced {
    voice: Voice,
    weight: f32,
    to: String,
    /// The number of that language.
    number: u16,
    own: bool,
    stated: Vec<u64>,
    named: Named,
}
/// Pairs of words that a dictionary calls synonyms, and those that it calls opposites.
type Named = [Vec<u64>; 2];
/// All that the articles of a dictionary say of words.
#[derive(Default)]
struct Heard {
    facts: Vec<u64>,
    /// The same of words inside of longer texts.
    inside: Vec<u64>,
    /// Pairs of words that they state, with the kinds that [`net::FORM`] and the others are, once each.
    stated: Vec<u64>,
    named: Named,
    /// How words are written where a text stands with them, if only marks tell several apart.
    twins: Vec<(u64, u8)>,
}
/// A word that is asked for: as it was given, without marks, and these if they matter.
type Wanted = (String, String, Option<Marks>);
/// The words of one dictionary.
#[derive(Default)]
struct Single {
    words: Words,
    /// The words with "ß", once each: their letters and how they are written.
    sharp: Vec<(Vec<u16>, String)>,
    /// The entries that are parts of words, see [`is_affix`]; `words` has them only if the language writes words so.
    affixes: Vec<(u32, Vec<u16>)>,
}
impl Single {
    /// With words that have another place in the order.
    fn with(&mut self, late: Vec<Vec<u16>>) {
        if !late.is_empty() {
            let mut more = Words::default();
            once(late).iter().for_each(|w| _ = more.push(w));
            self.words = net::merge(&[std::mem::take(&mut self.words), more]);
        }
    }
}
struct Ready {
    tongue: Tongue,
    all: Vec<Voiced>,
    twins: twins::Heard,
    /// How many dictionaries call two words synonyms, and how many call them opposites.
    named: [Pairs<u8>; 2],
    /// How forms are made.
    rules: Vec<forms::Rule>,
}
/// What the file of a language has of what its dictionaries say, beside its rows. Once this is known they are not needed any more.
struct Rest {
    same: Same,
    rules: Vec<forms::Rule>,
    goes: Goes,
}
/// Fills a file that somebody else has opened.
type Fill<'a> = &'a mut dyn FnMut(&mut dyn Draft) -> Result<()>;
/// Relatives in a language by the texts that stand for its words in dictionaries: as translations, and as relations.
struct Akin {
    said: Kins,
    named: Kins,
}

/// What other languages can learn from each, by their codes.
type Akins = HashMap<String, Akin>;

/// 37 bits of the key of a text, as the files have them.
fn text(space: Space, fold: &str) -> u64 {
    ties::key(space, fold) >> 27
}
fn pair(a: u32, b: u32) -> u64 {
    (a.min(b) as u64) << 32 | a.max(b) as u64
}

/// The keys of the words of a phrase, as far as `inner` has them.
fn parts<'a>(phrase: &'a str, inner: &'a [u64]) -> impl Iterator<Item = u64> + 'a {
    let word = move |w: &&str| !inner.is_empty() && w.len() < phrase.len() && w.chars().count() >= SHORT && w.chars().all(char::is_alphabetic);
    phrase.split(' ').filter(word).map(|w| text(Space::Said, w)).filter(move |k| inner.binary_search(k).is_ok())
}

/// What is known of each of a few things that take long.
fn each<T: Send>(threads: usize, n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let mut all = gather(share(threads, n, 1, Vec::new, |out, i| out.push((i, f(i)))));
    all.sort_by_key(|x| x.0);
    all.into_iter().map(|x| x.1).collect()
}
fn once<T: Ord>(mut all: Vec<T>) -> Vec<T> {
    all.sort_unstable();
    all.dedup();
    all
}

/// A folded headword without the number that tells it from another one: "bank 2" as for the rest of the engine, and "umziehen (1)" too,
/// which has a name of its own there.
fn bare(fold: &str) -> &str {
    let number = |n: &str| (1..=2).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit());
    let word = fold.strip_suffix(')').and_then(|f| f.rsplit_once('(')).filter(|(_, n)| number(n)).map(|(word, _)| word.trim_end());
    word.filter(|w| !w.is_empty()).unwrap_or_else(|| super::bare(fold))
}
/// Whether a headword is a part of words as dictionaries write these: "-ung", "auto-", "Haupt…". It is akin to all that have it, and through it
/// "archidiocèse" would be to "archichancelier".
fn is_affix(word: &str) -> bool {
    const HYPHENS: [char; 11] = ['-', '\u{2010}', '\u{2011}', '\u{2012}', '–', '—', '－', '…', '~', '〜', '～'];
    let word = word.trim();
    // Without the number that tells it from another one: "auto- 2", "auto-²", but not "F-16".
    let number = |n: &str| n.trim_matches(['(', ')']).bytes().all(|b| b.is_ascii_digit());
    let word = word.rsplit_once(char::is_whitespace).filter(|(_, n)| number(n)).map_or_else(|| word.trim_end_matches(|c: char| !c.is_ascii() && c.is_numeric()), |(w, _)| w.trim_end());
    (word.starts_with(HYPHENS) || word.ends_with(HYPHENS) || word.starts_with("...") || word.ends_with("...")) && word.contains(char::is_alphabetic)
}
/// The letters of a headword as the web of a language has them, if it may be a word of that. `fold`: the same word folded.
fn headword(lang: &str, word: &str, fold: &str) -> Option<Vec<u16>> {
    net::letters(bare(&net::headword(lang, word, fold))).filter(|w| net::fits(lang, w) && !net::is_page(word) && !net::is_joined(word))
}

impl Engine {
    /// The words of a dictionary in order. `every`: those too whose entries only lead to others.
    fn single(&self, d: &Of, every: bool) -> Option<Single> {
        let open = self.open_files(&d.info, &d.live)?;
        let index = d.live.words();
        let mut out = Single::default();
        // Those that have another place in the order: "ß" is "ss", and the syllables of Korean come behind the signs of Chinese.
        let mut late: Vec<Vec<u16>> = Vec::new();
        index.walk(0, |n, e| {
            if !(d.has(n) && (every || open.roots.mains.has(n) && !d.leads(n))) {
                return true;
            }
            if let Some(w) = headword(&d.from, e.word, e.fold) {
                if is_affix(e.word) {
                    out.affixes.push((n, w));
                } else if e.fold.contains('ß') {
                    late.push(w.clone());
                    out.sharp.push((w, bare(e.fold).to_string()));
                } else if out.words.is_empty() || out.words.get(out.words.len() - 1) < &w[..] {
                    out.words.push(&w);
                } else if out.words.get(out.words.len() - 1) > &w[..] {
                    late.push(w);
                }
            }
            true
        }).ok()?;
        out.sharp = once(out.sharp);
        out.with(late);
        Some(out)
    }
    /// The entries of a dictionary whose words are among those of its language: `f` gets the number of each, the entry, and its word.
    /// `of`: which entries are asked for.
    fn entries(&self, d: &Of, t: &Tongue, of: impl Fn(u32) -> bool, mut f: impl FnMut(u32, &crate::index::Seen, u32)) {
        // What a file that cannot be read further has told so far is right.
        let _ = d.live.words().walk(0, |n, e| {
            if of(n) && d.has(n) {
                headword(&d.from, e.word, e.fold).and_then(|w| t.by_hash(net::hashed(&w))).into_iter().for_each(|w| f(n, &e, w));
            }
            true
        });
    }
    /// All that a dictionary says, whichever files it has: the key of a text as [`text`] makes it, an entry, its note.
    /// Words inside of longer texts come without a note, those of `inner` only, and only where the texts are kept.
    fn heard(&self, d: &Of, inner: &[u64], f: &mut dyn FnMut(u64, u32, Option<u16>)) -> Option<()> {
        if let Some(file) = self.store.get(&Self::cache_name(&d.info, "says")) {
            let says = Says::open(file).ok()?;
            let mut w = says.walk();
            while w.step().ok()? {
                let key = ties::key_of(w.text.iter().copied()) >> 27;
                w.of.iter().for_each(|(entry, note)| f(key, *entry, Some(*note)));
                if w.text[0] == Space::Said as u8 {
                    for key in parts(std::str::from_utf8(&w.text[1..]).ok()?, inner) {
                        w.of.iter().for_each(|(entry, _)| f(key, *entry, None));
                    }
                }
            }
            return Some(());
        }
        for part in Arc::into_inner(self.open_files(&d.info, &d.live)?)?.ties? {
            part.all(|key, entry, note| f(key >> 1, entry, Some(note))).ok()?;
        }
        Some(())
    }
    /// All that its articles say of the words. `spelled`: how they are written, and the number
    /// of the language of the texts, `named`: the keys of words that stand in relations.
    fn own_facts(&self, d: &Of, t: &Tongue, spelled: Option<(&Spelled, u16)>, named: &Keys, inner: &[u64]) -> Heard {
        let mut h = Heard::default();
        // Few entries of an endless list of forms have something to say.
        let n = d.live.words().count as usize;
        let mut speak = vec![if n < ENDLESS { u64::MAX } else { 0 }; n.div_ceil(64)];
        if n >= ENDLESS {
            self.heard(d, inner, &mut |_, entry, _| speak.get_mut(entry as usize / 64).into_iter().for_each(|s| *s |= 1 << (entry % 64)));
        }
        let mut ids = vec![NONE; n];
        self.entries(d, t, |n| forms::has(&speak, n), |n, _, w| ids[n as usize] = w);
        drop(speak);
        let nearer = net::knob("near", 0.0) > 0.0;
        self.heard(d, inner, &mut |text, entry, note| {
            let entry = entry + d.shift;
            let Some(&id) = ids.get(entry as usize).filter(|i| **i != NONE) else { return };
            if let Some((ways, (list, to))) = t.twins.several(id).zip(spelled) {
                let marks = list.marked.binary_search_by_key(&entry, |x| x.0).map_or(0, |i| list.marked[i].2);
                h.twins.extend(ways.iter().position(|w| *w == marks).map(|i| (fact(text, id, to), 1u8 << i)));
            }
            let Some(note) = note else { return h.inside.push(fact(text, id, 0)) };
            let note = note & 31;
            h.facts.push(fact(text, id, note));
            if let Some(other) = named.get(text).filter(|o| *o != id) {
                let kind = match note as u8 {
                    FORM => net::FORM,
                    n if near(n) => net::EXPLAINS,
                    n if n == Kind::Family as u8 => net::FAMILY,
                    n if n <= Kind::Whole as u8 => net::MEANING,
                    _ => net::OTHER,
                };
                h.stated.push(pair(id, other) << 5 | kind as u64);
                let close = nearer && note as u8 == Kind::Near as u8;
                if let Some(i) = [Kind::Syn, Kind::Ant].iter().position(|k| *k as u8 == note as u8).or(close.then_some(0)) {
                    h.named[i].push(pair(id, other));
                }
            }
        });
        h.named = h.named.map(once);
        h.stated = once(h.stated);
        h
    }
    /// The same of a dictionary that leads to the language: the words are its translations, the texts its headwords.
    fn turned_facts(&self, d: &Of, said: &Keys, inner: &[u64]) -> Option<(Vec<u64>, Vec<u64>)> {
        let mut found: Vec<u64> = Vec::new();
        self.heard(d, &[], &mut |text, entry, note| {
            if let Some(id) = said.get(text).filter(|_| d.has(entry)) {
                found.push(fact((entry + d.shift) as u64, id, note.unwrap_or(0) & 31));
            }
        })?;
        found.sort_unstable();
        let numbers: Vec<u32> = found.chunk_by(|a, b| text_of(*a) == text_of(*b)).map(|r| text_of(r[0]) as u32).collect();
        let mut texts = vec![(0u64, vec![]); numbers.len()];
        d.live.words().these(&numbers, |i, e| texts[i] = (text(Space::Said, bare(e.fold)), parts(bare(e.fold), inner).collect())).ok()?;
        let low = |f: u64| f & ((1 << 27) - 1);
        let (mut facts, mut inside) = (Vec::with_capacity(found.len()), Vec::new());
        for (run, (whole, parts)) in found.chunk_by(|a, b| text_of(*a) == text_of(*b)).zip(texts) {
            facts.extend(run.iter().map(|f| whole << 27 | low(*f)));
            parts.iter().for_each(|t| inside.extend(run.iter().map(|f| t << 27 | low(*f))));
        }
        Some((facts, inside))
    }

    /// Words of a language that only marks tell apart, and how each dictionary writes its words.
    fn twins(&self, own: &[&Of], t: &Tongue, threads: usize) -> (Twins, Vec<Spelled>) {
        let lists = each(threads, own.len(), |i| {
            let mut list = Spelled { marked: vec![], plain: vec![0; t.words.len().div_ceil(64)] };
            let Some(open) = self.open_files(&own[i].info, &own[i].live) else { return list };
            self.entries(own[i], t, |n| open.roots.mains.has(n), |n, e, w| match twins::marks(e.word, t.words.get(w as usize)) {
                Some(m) if m != 0 => list.marked.push((n, w, m)),
                _ => list.plain[w as usize / 64] |= 1 << (w % 64),
            });
            list
        });
        (Twins::find(t.words.len(), &lists), lists)
    }

    /// Everything that is known of a language without the others. `akin`: what these will tell, to know what to look for,
    /// `marks`: whether to look at those too.
    fn prepare(&self, dicts: &[Of], lang: &str, akin: &Akins, marks: bool, threads: usize) -> Option<Ready> {
        let mut of: Vec<Of> = dicts.iter().filter(|d| d.from == lang || d.to == lang).cloned().collect();
        let mut own: Vec<usize> = (0..of.len()).filter(|i| of[*i].from == lang).collect();
        own.sort_by_key(|i| std::cmp::Reverse(of[*i].live.words().count));
        let mut read: Vec<(usize, Single)> = gather(share(threads, own.len(), 1, Vec::new, |out, i| out.extend(self.single(&of[own[i]], false).map(|l| (own[i], l)))));
        read.sort_by_key(|l| (std::cmp::Reverse(of[l.0].live.words().count), l.0));
        let (words, parts) = read.iter().fold((0, 0), |n, l| (n.0 + l.1.words.len(), n.1 + l.1.affixes.len()));
        for (i, l) in &mut read {
            let affixes = std::mem::take(&mut l.affixes);
            if parts as f32 > STEMS * (words + parts) as f32 {
                l.with(affixes.into_iter().map(|a| a.1).collect());
            } else {
                of[*i].leave_out(affixes.iter().map(|a| a.0));
            }
        }
        let own: Vec<&Of> = read.iter().map(|l| &of[l.0]).collect();
        let (mut lists, mut sharp) = (Vec::new(), Vec::new());
        for (_, l) in read {
            lists.push(l.words);
            sharp.extend(l.sharp);
        }
        done(&format!("{lang}: {} lists are read, {words} entries and {parts} parts of words", own.len()));
        let mut words = net::merge(&lists);
        let sets = forms::sets(&words, &lists, threads);
        drop(lists);
        let mut known: Vec<u8> = fill(threads, words.len(), |w| sets.iter().filter(|s| forms::has(s, w as u32)).count().min(255) as u8);
        // There is no end of words in lists of names.
        let mut least = 2;
        while words.len() >= net::WORDS {
            let (mut fewer, mut their) = (Words::default(), Vec::new());
            (0..words.len()).filter(|i| known[*i] >= least).for_each(|i| {
                fewer.push(words.get(i));
                their.push(known[i]);
            });
            (words, known) = (fewer, their);
            least += 1;
        }
        if words.len() < 300 {
            return None;
        }
        let mut t = Tongue::new(words, known, sets.len(), threads);
        drop(sets);
        let n = t.words.len();
        t.sharp = once(sharp).into_iter().filter_map(|(w, written)| Some((t.find(&w)?, written))).collect();
        done(&format!("{lang}: {n} words are joined, {} are written in another way too", t.sharp.len()));
        let keys = |space: Space| {
            let more: Vec<(u64, u32)> = t.sharp.iter().map(|(w, written)| (text(space, written), *w)).collect();
            Keys::new(&t.keys(|word| text(space, word), threads), &more)
        };
        let (said, named) = (keys(Space::Said), keys(Space::Named));
        let mut spelled = vec![];
        let mut rules = vec![];
        if marks && net::knob("twins", 1.0) > 0.0 {
            (t.twins, spelled) = self.twins(&own, &t, threads);
            done(&format!("{lang}: {} words are several that only marks tell apart", t.twins.len()));
        }
        if marks {
            let led: Vec<(u32, u32)> = each(threads, own.len(), |i| self.led(own[i], &t)).into_iter().flatten().flatten().collect();
            t.forms = stems::links(n, &led);
            done(&format!("{lang}: {} words are led to others", t.forms.len()));
            (t.main, rules) = self.forms(&of, lang, &t, threads);
        }
        let tongues: Vec<&str> = dicts.iter().flat_map(|d| [&d.from[..], &d.to[..]]).collect::<BTreeSet<_>>().into_iter().collect();
        let tongue = |l: &str| tongues.binary_search(&l).map_or(0, |i| i as u16);
        let turned: Vec<&Of> = of.iter().filter(|d| d.to == lang && d.from != lang).collect();
        let work = own.len() + turned.len();
        let parts = share(threads, work, 1, || (vec![], vec![], vec![]), |(all, stated, stands), i| {
            let d = i.checked_sub(own.len()).map_or_else(|| own[i], |j| turned[j]);
            let inner = akin.get(if i < own.len() { &d.to[..] } else { &d.from[..] }).map_or(&[][..], |a| &a.said.texts[..]);
            let h = if i < own.len() {
                self.own_facts(d, &t, spelled.get(i).map(|s| (s, tongue(&d.to))), &named, inner)
            } else {
                let (facts, inside) = self.turned_facts(d, &said, inner).unwrap_or_default();
                Heard { facts, inside, ..Default::default() }
            };
            stands.push(h.twins);
            let voice = Voice::new(h.facts, h.inside, n);
            // A handful of facts tells nothing of how rare they are.
            if voice.facts.len() >= 50 {
                let (to, own) = if i < own.len() { (d.to.clone(), true) } else { (d.from.clone(), false) };
                all.push((i, Voiced { voice, weight: d.weight, number: tongue(&to), to, own, stated: h.stated, named: h.named }));
            } else {
                stated.push(h.stated);
            }
        });
        drop((said, named, spelled));
        let (mut all, mut stated, mut stands) = (vec![], vec![], vec![]);
        for (a, s, w) in parts {
            all.extend(a);
            stated.extend(s);
            stands.extend(w);
        }
        let heard = twins::Heard::new(gather(stands));
        if !t.twins.is_empty() {
            t.twins.join(&heard);
            done(&format!("{lang}: {} of them mean something else each", t.twins.len()));
        }
        all.sort_by_key(|a: &(usize, Voiced)| a.0);
        let mut all: Vec<Voiced> = all.into_iter().map(|a| a.1).collect();
        done(&format!("{lang}: {} sources with {} facts", all.len(), all.iter().map(|a| a.voice.facts.len()).sum::<usize>()));

        let names: Vec<String> = all.iter().map(|a| a.to.clone()).collect::<BTreeSet<_>>().into_iter().collect();
        let sketches: Vec<(usize, Vec<u64>)> = all.iter().map(|a| (names.binary_search(&a.to).unwrap(), a.voice.sketch())).collect();
        if net::knob("copies", 1.0) > 0.0 {
            net::weigh(&sketches).into_iter().zip(&mut all).for_each(|(w, a)| a.weight = a.weight.min(w));
        }
        let named = [0, 1].map(|i| net::joined(n, all.iter_mut().filter(|a| a.weight >= COUNTS).flat_map(|a| std::mem::take(&mut a.named[i])).collect()));
        stated.extend(all.iter_mut().map(|a| (a.weight, std::mem::take(&mut a.stated))).filter(|a| a.0 >= COUNTS).map(|a| a.1));
        // Trial: no more than so many of them, the largest, and rather those that lead to another language than to one that is there.
        let most = net::knob("sources", 0.0) as usize;
        if most > 0 && all.len() > most {
            let mut by: Vec<(u16, f32, usize)> = all.iter().enumerate().map(|(i, a)| (a.number, a.weight * a.voice.facts.len() as f32, i)).collect();
            by.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
            let mut worth: Vec<(f32, usize)> = by.chunk_by(|a, b| a.0 == b.0).flat_map(|r| r.iter().enumerate().map(|(n, x)| (x.1 / (n + 1) as f32, x.2))).collect();
            worth.sort_by(|a, b| b.0.total_cmp(&a.0));
            worth[most..].iter().for_each(|x| all[x.1].weight = 0.0);
        }
        let told: Vec<(f32, &[u64])> = all.iter().filter(|a| a.weight >= COUNTS).map(|a| (a.weight, &a.voice.seen[..])).collect();
        t.masks = Masks::new(n, &told);
        drop(told);
        let links = share(threads, all.len(), 1, Vec::new, |out, i| {
            if all[i].weight >= COUNTS {
                out.extend(all[i].voice.links());
            }
        });
        t.links = net::joined(n, gather(links));
        let mut stated = gather(stated);
        stated.sort_unstable();
        t.stated = Pairs::new(n, || stated.chunk_by(|a, b| a >> 5 == b >> 5).map(|r| ((r[0] >> 37) as u32, (r[0] >> 5) as u32, net::Stated::new(r.iter().map(|x| (x & 31) as u8)))));
        drop(stated);
        done(&format!("{lang}: {} linked pairs, {} stated ones", t.links.len(), t.stated.len()));
        t.learn(threads);
        done(&format!("{lang}: {} rules", t.turns.len()));
        Some(Ready { tongue: t, all, twins: heard, named, rules })
    }
    /// Headwords of a dictionary that only lead to the article of another word, with that word, by their numbers: "resells" and
    /// "resold" are there for the sake of "resell".
    fn led(&self, d: &Of, t: &Tongue) -> Option<Vec<(u32, u32)>> {
        let open = self.open_files(&d.info, &d.live)?;
        let id = |e: &crate::index::Seen| headword(&d.from, e.word, e.fold).and_then(|w| t.by_hash(net::hashed(&w)));
        let mut out = Vec::new();
        // Pages of wikis that are nothing but a link.
        let ends = once(d.links.iter().filter(|l| d.has(l.0)).flat_map(|l| [l.0, l.1]).collect());
        if !ends.is_empty() {
            let mut ids = vec![NONE; ends.len()];
            d.live.words().walk(0, |n, e| {
                ends.binary_search(&n).into_iter().for_each(|i| ids[i] = id(&e).unwrap_or(NONE));
                true
            }).ok()?;
            let id = |n: u32| ends.binary_search(&n).map_or(NONE, |i| ids[i]);
            out.extend(d.links.iter().map(|l| (id(l.0), id(l.1))).filter(|l| l.0 != NONE && l.1 != NONE && l.0 != l.1));
        }
        let (mut others, mut mains) = (Vec::new(), Vec::new());
        d.live.words().walk(0, |n, e| {
            if d.has(n) && !open.roots.mains.has(n) {
                others.extend(id(&e).map(|w| (e.loc, w)));
            }
            true
        }).ok()?;
        others.sort_unstable();
        if !others.is_empty() {
            d.live.words().walk(0, |n, e| {
                if d.has(n) && open.roots.mains.has(n) && others.binary_search_by_key(&e.loc, |o| o.0).is_ok() {
                    mains.push((e.loc, id(&e).unwrap_or(NONE)));
                }
                true
            }).ok()?;
        }
        mains.sort_unstable();
        mains.dedup();
        for run in others.chunk_by(|a, b| a.0 == b.0) {
            let mut of = mains[mains.partition_point(|m| m.0 < run[0].0)..].iter().take_while(|m| m.0 == run[0].0);
            if let (Some((_, main)), None) = (of.next(), of.next()) {
                out.extend(run.iter().filter(|o| *main != NONE && o.1 != *main).map(|o| (o.1, *main)));
            }
        }
        Some(once(out))
    }
    /// Which words are forms of which others, and how forms are made, as all headwords of the dictionaries show it: most
    /// forms have no article of their own, and are not among the words.
    fn forms(&self, dicts: &[Of], lang: &str, t: &Tongue, threads: usize) -> (Vec<u32>, Vec<forms::Rule>) {
        let n = t.words.len();
        if net::knob("forms", 1.0) == 0.0 {
            return (vec![NONE; n], vec![]);
        }
        let mut own: Vec<&Of> = dicts.iter().filter(|d| d.from == lang).collect();
        own.sort_by_key(|d| d.live.words().count);
        // Nearly all of an endless list are words that nobody else has, so without memory for it that is left out. On a phone it would also
        // take minutes.
        let mut room = self.spare().map_or(u64::MAX, |r| (r / ENTRY).min(3 * ENDLESS as u64));
        let some = own.iter().take_while(|d| {
            let n = d.live.words().count as u64;
            let fits = n <= room;
            room = room.saturating_sub(n);
            fits
        }).count();
        // What sets forms apart is that others lack them.
        let lists: Vec<Words> = if some < 2 { vec![] } else { each(threads, some, |i| self.single(own[i], true).map(|l| l.words)).into_iter().flatten().collect() };
        let every = net::merge(&lists);
        let sets = forms::sets(&every, &lists, threads);
        drop(lists);
        let count = |of: &[u32]| of.iter().filter(|m| **m != NONE).count();
        let (mut of, rules) = match forms::find(&every, &sets, threads) {
            Some(found) => {
                let of = fill(threads, n, |w| {
                    let main = every.find(t.words.get(w)).map_or(NONE, |i| found.of[i]);
                    if main == NONE { NONE } else { t.find(every.get(main as usize)).unwrap_or(NONE) }
                });
                done(&format!(
                    "{lang}: {} of {} headwords are forms, {} of the {n} words with articles too, {} of {} dictionaries list them, {} rules",
                    count(&found.of), every.len(), count(&of), found.full, sets.len(), found.rules.len()
                ));
                (of, found.rules)
            }
            None => (vec![NONE; n], vec![]),
        };
        // What some dictionaries only lead to another word is a form of that, if few others have an article of its own.
        let known = |w: u32| t.known[w as usize];
        for w in (0..n as u32).filter(|w| of[*w as usize] == NONE).collect::<Vec<_>>() {
            let main = t.forms.of(w).filter(|(c, l)| l.from[(w > *c) as usize]).map(|x| x.0).max_by_key(|c| known(*c));
            if let Some(main) = main.filter(|main| known(w) as f32 <= LED * known(*main) as f32) {
                of[w as usize] = main;
            }
        }
        // To the last one, if a word is a form of a form.
        for w in 0..n {
            for _ in 0..3 {
                let next = if of[w] == NONE { NONE } else { of[of[w] as usize] };
                if next != NONE && next as usize != w {
                    of[w] = next;
                }
            }
        }
        done(&format!("{lang}: {} of the {n} words are forms", count(&of)));
        (of, rules)
    }

    /// What other languages can learn from this one, before its web is there.
    fn akin(&self, r: &Ready, threads: usize) -> Akin {
        let t = &r.tongue;
        let mut used = vec![0u64; t.words.len().div_ceil(64)];
        r.all.iter().filter(|a| a.weight >= COUNTS).for_each(|a| used.iter_mut().zip(&a.voice.seen).for_each(|(u, s)| *u |= s));
        self.by_texts(t, t.kins(&used, threads), threads)
    }
    /// The same from the web.
    fn akin_of(&self, t: &Tongue, rows: &Rows, threads: usize) -> Akin {
        let mut all = gather(share(threads, t.words.len(), 1024, Vec::new, |out, w| {
            let w = w as u32;
            out.extend(rows.of(w).take(TOLD).take_while(|x| x.1 >= LIKELY).map(|(c, p)| (w.min(c), w.max(c), p)));
        }));
        all.sort_unstable_by_key(|x| (x.0, x.1));
        all.dedup_by_key(|x| (x.0, x.1));
        self.by_texts(t, all, threads)
    }
    fn by_texts(&self, t: &Tongue, kins: Vec<(u32, u32, f32)>, threads: usize) -> Akin {
        let by = |space: Space| {
            let keys = t.keys(|word| text(space, word), threads);
            let mut all: Vec<(u64, u64, f32)> = kins.iter().map(|(a, b, p)| (keys[*a as usize], keys[*b as usize], *p)).filter(|k| k.0 != 0 && k.1 != 0).collect();
            // All ways to write a word are akin to what it is akin to, and to each other.
            let mut more: HashMap<u32, Vec<u64>> = HashMap::new();
            t.sharp.iter().for_each(|(w, written)| more.entry(*w).or_default().push(text(space, written)));
            if !more.is_empty() {
                let none = Vec::new();
                for (a, b, p) in &kins {
                    let (x, y) = (more.get(a).unwrap_or(&none), more.get(b).unwrap_or(&none));
                    let (one, other) = (keys[*a as usize], keys[*b as usize]);
                    all.extend(x.iter().map(|x| (*x, other, *p)));
                    all.extend(y.iter().flat_map(|y| x.iter().chain([&one]).map(move |x| (*x, *y, *p))));
                }
                for (w, ways) in &more {
                    let ways: Vec<u64> = ways.iter().copied().chain([keys[*w as usize]]).collect();
                    all.extend((1..ways.len()).flat_map(|i| ways[..i].iter().map(move |x| (*x, i))).map(|(x, i)| (x, ways[i], 1.0)));
                }
            }
            Kins::new(all)
        };
        Akin { said: by(Space::Said), named: by(Space::Named) }
    }

    /// Makes the webs of some languages. `dicts`: `{ id, from, to, weight }` for all that are there. Writes for each
    /// language what is known of the pairs with the words that are asked for, or their lists where there are models.
    pub(in crate::engine) fn web(&self, args: &Value) -> Result<Value> {
        // Lists may call a language "eng", and the app calls it "en" when it tells one by itself. Files get the names of the lists.
        let mut called = HashMap::new();
        let mut name = |v: &Value| {
            let given = v.as_str().unwrap_or("");
            let own = own_code(given);
            if own != given {
                called.entry(own.to_string()).or_insert_with(|| given.to_string());
            }
            own.to_string()
        };
        let mut dicts: Vec<Of> = args["dicts"].as_array().into_iter().flatten().filter_map(|d| {
            let (info, live) = self.live(d["id"].as_str()?).ok()?;
            let complete = info.words < MOST && self.complete(&info);
            let (from, to) = (name(&d["from"]), name(&d["to"]));
            complete.then(|| Of { info, live, told: from.is_empty(), from, to, weight: d["weight"].as_f64().unwrap_or(1.0) as f32, shift: d["shift"].as_u64().unwrap_or(0) as u32, only: None, level: 0, links: Default::default() })
        }).filter(|d| d.weight > 0.0).collect();
        let threads = args["threads"].as_u64().unwrap_or(4) as usize;
        let wanted: Vec<String> = args["langs"].as_array().into_iter().flatten().map(name).collect();
        let wanted: Vec<&str> = wanted.iter().map(|l| &l[..]).collect();
        let out = Out { dir: Path::new(args["out"].as_str().unwrap_or(".")), called: &called };
        let models = |lang: &str, n: usize| {
            let dir = Path::new(args["models"].as_str()?);
            [out.name(lang), "all"].iter().find_map(|l| std::fs::read_to_string(dir.join(format!("{l}.{n}.txt"))).ok()).and_then(|t| Trees::read(&t))
        };
        let words = args["asked"].as_str().map_or(Ok(String::new()), std::fs::read_to_string)?;
        self.look_for_languages(&dicts, threads);
        self.tell_languages(&mut dicts, threads);
        if let Some(asked) = args["who"].as_str() {
            who(&dicts, asked, threads);
            return Ok(Value::Null);
        }
        let langs: BTreeSet<&str> = dicts.iter().map(|d| &d.from[..]).filter(|l| !l.is_empty()).collect();
        done(&format!("{} dictionaries of {} languages", dicts.len(), langs.len()));
        // Which words there are to ask for.
        if args["list"] == true {
            for lang in wanted {
                let Some(r) = self.prepare(&dicts, lang, &Akins::new(), false, threads) else { continue };
                std::fs::write(out.file(lang, "words"), listed(&r.tongue))?;
            }
            return Ok(Value::Null);
        }
        // What readers with a few dictionaries get, each such set in a folder of its own.
        if let Some(sets) = args["few"].as_str() {
            let all: Vec<(&str, &str)> = wanted.iter().flat_map(|l| sets.split(',').map(move |s| (*l, s))).collect();
            let made = each(threads, all.len(), |i| {
                let (lang, set) = all[i];
                let some = few(&dicts, lang, set);
                if some.is_empty() {
                    return Ok(None);
                }
                let (dir, akin) = (out.dir.join(set), self.akins(&some, 1));
                std::fs::create_dir_all(&dir)?;
                self.trial(&some, lang, &akin, &words, &|n| models(lang, n), &Out { dir: &dir, ..out }, 1).map(|told| told.map(|told| json!({ "set": set, "made": told })))
            });
            return Ok(json!(made.into_iter().collect::<Result<Vec<_>>>()?));
        }

        let mut akin = self.akins(&dicts, threads);
        done("== first round");
        // Webs are better teachers than what was guessed at first.
        for _ in 1..args["rounds"].as_u64().unwrap_or(1) {
            let mut next = Akins::new();
            for lang in langs.iter().filter(|l| akin.contains_key(**l)) {
                let Some(r) = self.prepare(&dicts, lang, &akin, false, threads) else { continue };
                if let (_, Some(rows)) = self.weave(&r, lang, &akin, [1, 2, 3, 4, 5, 6].map(|n| models(*lang, n)), &[], None, threads)? {
                    next.insert(lang.to_string(), self.akin_of(&r.tongue, &rows, threads));
                }
            }
            akin = next;
            done("== next round");
        }
        let mut told = Vec::new();
        for lang in wanted.into_iter().filter(|l| akin.contains_key(*l)) {
            told.extend(self.trial(&dicts, lang, &akin, &words, &|n| models(lang, n), &out, threads)?);
        }
        Ok(json!(told))
    }
    /// What the languages of these dictionaries can tell each other before there are webs.
    fn akins(&self, dicts: &[Of], threads: usize) -> Akins {
        let langs: BTreeSet<&str> = dicts.iter().map(|d| &d.from[..]).filter(|l| !l.is_empty()).collect();
        langs.into_iter().filter_map(|lang| {
            let r = self.prepare(dicts, lang, &Akins::new(), false, threads)?;
            let a = self.akin(&r, threads);
            done(&format!("{lang}: {} pairs for others", a.said.len()));
            Some((lang.to_string(), a))
        }).collect()
    }
    /// The web of one language, or its sheet, for the words that are asked for in lines of a language, a word and perhaps another one.
    #[allow(clippy::too_many_arguments)]
    fn trial(&self, dicts: &[Of], lang: &str, akin: &Akins, words: &str, models: &dyn Fn(usize) -> Option<Trees>, out: &Out, threads: usize) -> Result<Option<Value>> {
        // What dictionaries state of origins is read once for all trials.
        let stated = net::knob("origins", 0.0) > 0.0;
        for d in dicts.iter().filter(|d| d.from == lang && stated && self.is_unread(d)) {
            let Ok(Some(mut book)) = self.begin_book(d) else { continue };
            while self.read_book(d, &mut book, threads).unwrap_or(false) {}
        }
        let Some(mut r) = self.prepare(dicts, lang, akin, true, threads) else { return Ok(None) };
        if stated && net::knob("signs", 1.0) > 0.0 {
            self.tell_signs(dicts, lang, &mut r.tongue, threads);
        }
        // A word behind "=" is meant as it is written.
        let asked: BTreeSet<Wanted> = words.lines().filter_map(|l| l.split_once('\t')).filter(|l| own_code(l.0) == lang).filter_map(|l| {
            let word = l.1.split('\t').next()?;
            let written = word.strip_prefix('=');
            let of = net::letters(&net::headword(lang, word, &written.map_or_else(|| word.to_string(), fold_marks)))?;
            let bare = String::from_utf16_lossy(&of);
            Some((written.unwrap_or(&bare).to_string(), bare.clone(), written.map(|w| twins::marks(w, &of).unwrap_or(0))))
        }).collect();
        let asked: Vec<Wanted> = asked.into_iter().collect();
        // Where a second word stands beside one only this pair is written.
        let id = |w: &str| net::letters(&net::headword(lang, w, &fold_marks(w))).and_then(|w| r.tongue.find(&w));
        let (mut only, mut some) = (HashSet::new(), false);
        for l in words.lines().map(|l| l.split('\t').collect::<Vec<_>>()).filter(|l| own_code(l[0]) == lang && l.len() > 1) {
            some |= l.len() > 2;
            only.extend(id(l[1]).and_then(|a| l.get(2).map_or(Some(pair(a, a)), |b| Some(pair(a, id(b)?)))));
        }
        if !some {
            only.clear();
        } else if only.is_empty() {
            return Ok(None);
        }
        let made = self.weave(&r, lang, akin, [1, 2, 3, 4, 5, 6].map(models), &asked, Some((dicts, out, &only)), threads)?.0;
        Ok(Some(json!({ "lang": lang, "words": r.tongue.words.len(), "sources": r.all.len(), "made": made })))
    }

    /// What the sources say of pairs with some words of a language.
    fn told_of(&self, r: &Ready, lang: &str, akin: &Akins, among: &Range<u32>, threads: usize) -> Pairs<net::Told> {
        let names = names_of(r);
        let sources: Vec<(f32, usize)> = r.all.iter().map(|a| (a.weight, names.binary_search(&&a.to[..]).unwrap())).collect();
        let hints: Vec<Hint> = gather(share(threads, r.all.len(), 1, Vec::new, |out, i| {
            let a = &r.all[i];
            if a.weight < COUNTS {
                return;
            }
            let mut of: Vec<&Kins> = akin.get(&a.to[..]).map(|k| &k.said).into_iter().collect();
            if a.own {
                of.extend(akin.get(lang).map(|k| &k.named));
            }
            out.extend(net::hints(&r.tongue, &a.voice, i, &of, among));
        }));
        done(&format!("{lang}: {} hints", hints.len()));
        let told = net::told(r.tongue.words.len(), hints, &sources, threads);
        done(&format!("{lang}: {} pairs told of", told.len()));
        told
    }
    /// None if there is too little memory for it.
    fn rest(&self, r: &Ready, lang: &str, akin: &Akins, rows: &Rows, threads: usize) -> Option<Rest> {
        let (t, names) = (&r.tongue, names_of(r));
        let says = |a: &&Voiced| a.weight >= COUNTS && a.to != lang && !a.to.is_empty();
        let voices: Vec<same::Source> = r.all.iter().filter(says).map(|a| same::Source { facts: &a.voice.facts, weight: a.weight, to: names.binary_search(&&a.to[..]).unwrap() }).collect();
        let same = same::find(t.words.len(), &voices, &r.named[0], &r.named[1], threads);
        done(&format!("{lang}: {} words of the same meaning out of {} sources", same.len(), voices.len()));
        drop(voices);
        if self.tight() {
            return None;
        }
        let goes = goes(r, lang, rows, &same, akin, threads);
        done(&format!("{lang}: it is known with which of them their relatives go"));
        Some(Rest { same, rules: r.rules.clone(), goes })
    }
    /// The file with the web of a language: what the last look has found, with everything that is not looked for in pairs. `last`: the trees that weigh what
    /// is `told` of origins when a list is asked for. `put` opens it where it is kept. Answers whether there was enough memory.
    #[allow(clippy::too_many_arguments)]
    fn file(&self, t: &Tongue, lang: &str, rows: &Rows, rest: &Rest, mut told: Told, last: &Trees, threads: usize, put: &dyn Fn(Fill) -> Result<()>) -> Result<bool> {
        let sources = told.sources(t, threads);
        done(&format!("{lang}: its words come from {} words of others", sources.len()));
        let laws = Laws::learn(t, rows, threads);
        done(&format!("{lang}: how its roots change is learned"));
        if self.tight() {
            return Ok(false);
        }
        let turned = Turned::find(t, rows, told, last, threads);
        done(&format!("{lang}: origins speak for or against {:?} families and pairs of them", turned.len()));
        if self.tight() {
            return Ok(false);
        }
        let changes = Changes::learn(t, rows, threads);
        done(&format!("{lang}: {} changes stand between words that are surely akin", changes.len()));
        put(&mut |out| web::save(t, rows, &rest.same, (&t.main, &rest.rules), (&laws, &changes), &rest.goes, &turned, &sources, threads, out))?;
        done(&format!("{lang}: its file is written"));
        Ok(true)
    }

    /// Both looks at all words of a language. Without `to`, all dictionaries and a folder, nothing is written.
    #[allow(clippy::too_many_arguments)]
    fn weave(&self, r: &Ready, lang: &str, akin: &Akins, [one, two, three, four, five, six]: [Option<Trees>; 6], asked: &[Wanted], to: Option<(&[Of], &Out, &HashSet<u64>)>, threads: usize) -> Result<(Value, Option<Rows>)> {
        let (t, n) = (&r.tongue, r.tongue.words.len());
        let ids: BTreeSet<u32> = asked.iter().filter_map(|w| t.find(&w.1.encode_utf16().collect::<Vec<_>>())).collect();
        // A pair with a word asked for may be found by the other one.
        type Seen = (Vec<u64>, Vec<(u64, Item)>);
        let (mut pairs, mut seen, mut told) = (Vec::new(), Vec::new(), Pairs::default());
        // Some words at a time, where memory is short.
        let parts = net::knob("parts", 1.0).max(1.0) as usize;
        for i in 0..parts {
            let among = (n * i / parts) as u32..(n * (i + 1) / parts) as u32;
            told = self.told_of(r, lang, akin, &among, threads);
            let found = share(threads, among.len(), 64, Seen::default, |(pairs, sheet), w| {
                let w = among.start + w as u32;
                t.look(w, &told, |_| true, &mut |item| {
                    let p = one.as_ref().map(|m| t.guard(w, item.word, m.part(&item.x).max(t.rooted(w, item.word))));
                    if let Some(p) = p.filter(|p| *p >= net::AKIN) {
                        pairs.push(Rows::pack(w, item.word, p, item.hints));
                    }
                    if ids.contains(&w) || ids.contains(&item.word) {
                        sheet.push((pair(w, item.word), item));
                    }
                });
            });
            for (p, s) in found {
                pairs.push(trimmed(p));
                seen.push(s);
            }
        }
        let mut sheet: HashMap<u64, Item> = HashMap::new();
        for (key, item) in seen.into_iter().flatten() {
            // The one that knows more of the letters.
            if sheet.get(&key).is_none_or(|s| s.x[1] < item.x[1]) {
                sheet.insert(key, item);
            }
        }
        let mut first = Rows::new(t, gather(pairs), net::knob("keep", KEEP) as usize, threads);
        if one.is_some() && to.is_some() {
            first.mark(t, threads);
        }
        done(&format!("{lang}: {} relatives after the first look", first.len()));
        let books = to.filter(|_| one.is_some() && net::knob("origins", 0.0) > 0.0).map_or(&[][..], |t| t.0);
        let trust = if books.is_empty() || net::knob("trust", 1.0) == 0.0 { Default::default() } else { self.trust(books, lang, t, &first, threads) };
        if let Some(trees) = four.filter(|_| parts == 1 && net::knob("again", 1.0) > 0.0) {
            let learned = learned(t, &first, &sources(r, lang, akin), self.told_by(books, lang, t, &trust), threads);
            let pairs = again(t, &first, &learned, &told, [&trees, five.as_ref().unwrap_or(&Trees::own()[4])], &(0..n as u32), threads);
            drop((learned, std::mem::take(&mut first)));
            first = Rows::new(t, gather(pairs), net::knob("keep", KEEP) as usize, threads);
            first.mark(t, threads);
            done(&format!("{lang}: {} relatives after another one", first.len()));
        }
        if net::knob("chains", 0.0) > 0.0 {
            // How many pairs only third words lead to.
            let steps = [net::NEW, 0.35, 0.45, 0.55, 0.65, 0.75];
            let [Families { of, .. }, _] = Families::both(t, &first, threads);
            let found = share(threads, n, 256, || ([[0usize; 6]; 2], Default::default()), |(counts, ways), w| {
                let w = w as u32;
                t.ways(w, &first, ways, |_| true);
                for (c, e) in ways.iter() {
                    let c = *c as u32;
                    if !first.of(w).any(|x| x.0 == c) {
                        let same = (of[w as usize] == of[c as usize]) as usize;
                        steps.iter().enumerate().filter(|s| e.best() >= *s.1).for_each(|s| counts[same][s.0] += 1);
                    }
                }
            });
            let sum = |k: usize| (0..6).map(|i| found.iter().map(|f| f.0[k][i]).sum::<usize>().to_string()).collect::<Vec<_>>().join(" ");
            done(&format!("{lang}: pairs through third words with a way of at least {steps:?}: {} in one family, {} in two; {} in the rows", sum(1), sum(0), first.len()));
        }
        if let Some((_, out, _)) = to.filter(|_| net::knob("families", 0.0) > 0.0) {
            for (name, f) in ["families", "wide"].iter().zip(Families::both(t, &first, threads)) {
                done(&format!("{lang}: {} {name} of {n} words, the largest of {}", f.len(), (0..f.len()).map(|i| f.words(i as u32).len()).max().unwrap_or(0)));
                std::fs::write(out.file(lang, name), (0..n).fold(String::new(), |all, w| all + &t.text(w as u32) + "\t" + &f.of[w].to_string() + "\n"))?;
            }
        }
        if let Some((_, out, _)) = to.filter(|_| net::knob("rows", 0.0) > 0.0) {
            let least = net::knob("rows", 0.0);
            let lines = share(threads, n, 1024, String::new, |s, w| {
                rows_of(&first, w as u32, least).for_each(|(c, p)| _ = writeln!(s, "{}\t{}\t{p:.3}", t.text(w as u32), t.text(c)));
            });
            std::fs::write(out.file(lang, "rows"), lines.concat())?;
        }
        if one.is_none() || two.is_none() {
            if let Some((_, out, only)) = to.filter(|_| parts == 1) {
                let learned = one.is_some().then(|| Learned::new(t, &first, &sources(r, lang, akin), self.told_by(books, lang, t, &trust), threads));
                sheets(t, lang, &told, &first, learned, sheet, &ids.iter().copied().collect::<Vec<_>>(), only, out, threads)?;
                done(&format!("{lang}: its sheet is written"));
            }
            return Ok((json!({ "first": first.len() }), None));
        }
        drop(told);

        // The second one, through a third word, is taken when a word is asked for.
        let two = two.unwrap();
        let Some((dicts, out, _)) = to else { return Ok((Value::Null, Some(first))) };
        let own = Trees::own();
        let path = out.file(lang, "web");
        if let Some(rest) = self.rest(r, lang, akin, &first, threads) {
            self.file(t, lang, &first, &rest, self.told_by(books, lang, t, &trust), six.as_ref().unwrap_or(&own[5]), threads, &|fill| fill(&mut std::fs::File::create(&path)?))?;
        }
        // To see what the lists lack.
        std::fs::write(out.file(lang, "words"), listed(t))?;
        let web = Web::open(Arc::new(std::fs::File::open(&path)?))?;
        let (mut lines, mut apart, mut took) = (String::new(), String::new(), Vec::new());
        let written = |word: &str, ways: &[Marks]| ways.iter().map(|m| twins::written(word, *m)).collect::<Vec<_>>().join("|");
        // Pairs to be explained.
        let id = |word: &str| t.find(&word.encode_utf16().collect::<Vec<_>>());
        let (why, mut pairs) = (net::knob("why", 0.0) > 0.0, Vec::new());
        for (shown, w, marks) in asked {
            let since = Instant::now();
            let Some(row) = web.near(w, *marks, &two, three.as_ref(), LAST) else { continue };
            took.push(since.elapsed().as_secs_f32() * 1e3);
            if let Some(w) = id(w).filter(|_| why && marks.is_none()) {
                pairs.extend(row.iter().filter(|r| r.likely >= 0.5).filter_map(|r| Some((w, id(&r.word)?))).take(why::SHOWN));
            }
            for r in row {
                if marks.is_some() {
                    let _ = writeln!(apart, "{shown}\tfamily\t{}\t{}\t{:.4}", net::plain_text(&r.word), written(&r.word, &r.ways), r.likely);
                    continue;
                }
                let _ = write!(lines, "{}\t{}\t{:.4}\t{:.4}", net::plain_text(w), net::plain_text(&r.word), r.likely, r.place);
                r.x[1..].iter().for_each(|x| _ = write!(lines, "\t{x:.4}"));
                lines.push('\n');
            }
        }
        std::fs::write(out.file(lang, "top.tsv"), lines)?;
        let [rows, texts] = *web.read.lock().unwrap();
        let times = |mut took: Vec<f32>| {
            took.sort_by(f32::total_cmp);
            let part = |p: usize| took.get((took.len() * p / 100).min(took.len().saturating_sub(1))).copied().unwrap_or(0.0);
            format!("{} questions, half of them within {:.2} ms, 95 of 100 within {:.2} ms", took.len(), part(50), part(95))
        };
        let n = took.len().max(1);
        done(&format!("{lang}: {}, {} blocks of rows and {} of texts for each", times(took), rows / n, texts / n));
        let (mut lines, mut took) = (String::new(), Vec::new());
        for (shown, w, marks) in asked {
            let since = Instant::now();
            let row = web.same(w, *marks).unwrap_or_default();
            took.push(since.elapsed().as_secs_f32() * 1e3);
            if let Some(w) = id(w).filter(|_| why && marks.is_none()) {
                pairs.extend(row.iter().filter_map(|o| Some((w, id(&o.word)?))).take(why::SHOWN));
            }
            for o in row {
                let _ = match marks {
                    Some(_) => writeln!(apart, "{shown}\tsame\t{}\t{}\t{}", net::plain_text(&o.word), written(&o.word, &o.ways), o.languages),
                    None => writeln!(lines, "{}\t{}\t{}\t{}\t{}", net::plain_text(w), net::plain_text(&o.word), o.languages, o.named as u8, o.sense),
                };
            }
        }
        std::fs::write(out.file(lang, "same.tsv"), lines)?;
        std::fs::write(out.file(lang, "twins.tsv"), apart)?;
        done(&format!("{lang}: {} for words of the same meaning", times(took)));
        if why {
            let pairs = once(pairs);
            std::fs::write(out.file(lang, "why.tsv"), self.reasons(r, lang, akin, dicts, &pairs, threads))?;
            done(&format!("{lang}: {} pairs are explained", pairs.len()));
        }
        Ok((json!({ "first": first.len() }), Some(first)))
    }
}

/// All words, one in a line.
/// Where a trial writes its files, and what these call a language.
#[derive(Clone, Copy)]
struct Out<'a> {
    dir: &'a Path,
    called: &'a HashMap<String, String>,
}
impl Out<'_> {
    fn name<'l>(&'l self, lang: &'l str) -> &'l str {
        self.called.get(lang).map_or(lang, |l| l)
    }
    fn file(&self, lang: &str, what: &str) -> std::path::PathBuf {
        self.dir.join(format!("{}.{what}", self.name(lang)))
    }
}
/// What the app calls a language: "en" for "eng".
fn own_code(lang: &str) -> &str {
    Some(crate::lang::code(lang)).filter(|c| !c.is_empty()).unwrap_or(lang)
}
fn listed(t: &Tongue) -> String {
    (0..t.words.len() as u32).fold(String::new(), |all, w| all + &t.text(w) + "\n")
}
/// Some dictionaries that have words of a language or lead to it. `set`: how many, and a letter by which others are picked, "10b"; "m" for one that
/// explains the words in their own language. None if there are not more than that.
fn few(dicts: &[Of], lang: &str, set: &str) -> Vec<Of> {
    let many: usize = set.trim_end_matches(|c: char| c.is_alphabetic()).parse().unwrap_or(1);
    let alone = set.starts_with('m');
    let mut all: Vec<&Of> = dicts.iter().filter(|d| d.from == lang && (!alone || d.to == lang) || d.to == lang && !alone).collect();
    if all.len() <= many && !alone {
        return vec![];
    }
    all.sort_by_key(|d| ties::key(Space::Said, &format!("{set} {lang} {}", d.info.id)));
    // Somebody has to have the words.
    if let Some(i) = all.iter().position(|d| d.from == lang) {
        all.swap(0, i);
    }
    all.into_iter().take(many).cloned().map(|d| Of { weight: 1.0, ..d }).collect()
}
/// Relatives of a word that come behind it in the list.
fn rows_of(rows: &Rows, w: u32, least: f32) -> impl Iterator<Item = (u32, f32)> + '_ {
    rows.of(w).take_while(move |x| x.1 >= least).filter(move |x| x.0 > w)
}
/// The languages that the sources lead to, in order.
fn names_of(r: &Ready) -> Vec<&str> {
    r.all.iter().map(|a| &a.to[..]).collect::<BTreeSet<_>>().into_iter().collect()
}

/// Tells which dictionaries have some folded words, what languages these are taken for, and which of them have none.
fn who(dicts: &[Of], asked: &str, threads: usize) {
    let asked: BTreeSet<&str> = asked.split(',').collect();
    let all = each(threads, dicts.len(), |i| {
        let mut found = BTreeSet::new();
        let _ = dicts[i].live.words().walk(0, |n, e| {
            if let Some(w) = letters(bare(e.fold)).filter(|_| dicts[i].has(n)).and_then(|w| asked.get(&String::from_utf16_lossy(&w)[..])) {
                found.insert(*w);
            }
            true
        });
        found
    });
    for (d, found) in dicts.iter().zip(all) {
        if !found.is_empty() || d.from.is_empty() {
            let some: Vec<&str> = found.into_iter().collect();
            done(&format!("  who: {} | {} entries, {} to {}, {:.2} | {}", d.info.meta.name, d.live.words().count, d.from, d.to, d.weight, some.join(" ")));
        }
    }
}

/// With which of the words that only marks tell apart each of their relatives goes.
fn goes(r: &Ready, lang: &str, rows: &Rows, same: &Same, akin: &Akins, threads: usize) -> Goes {
    let t = &r.tongue;
    let near = |w: u32| once(rows.of(w).map(|x| x.0).chain(same.of(w).iter().map(|o| o.word)).collect::<Vec<u32>>());
    let wanted: HashSet<u64> = t.twins.all().flat_map(|w| near(w).into_iter().map(move |c| twins::pair(w, c))).collect();
    let votes = share(threads, r.all.len(), 1, Vec::new, |out, i| {
        let a = &r.all[i];
        if a.weight >= COUNTS && !t.twins.is_empty() {
            let of: Vec<&Kins> = akin.get(&a.to[..]).map(|k| &k.said).into_iter().chain(akin.get(lang).filter(|_| a.own).map(|k| &k.named)).collect();
            out.extend(twins::votes(&t.twins, &r.twins, a.number, &a.voice, &of, &wanted));
        }
    });
    Goes::new(&t.words, &t.twins, near, gather(votes))
}

/// What the relatives that a look has found teach.
fn learned(t: &Tongue, rows: &Rows, all: &[deep::Source], told: Told, threads: usize) -> Learned {
    let mut learned = Learned::new(t, rows, all, told, threads);
    learned.share(t, rows, threads);
    learned
}
/// Another look at these relatives of some words, now that it is known what families have in common, and at others that forms and third words lead to. All
/// that it judges stays there, also what it refuses. The second trees are for what is stated of origins.
fn again(t: &Tongue, rows: &Rows, learned: &Learned, told: &Pairs<net::Told>, [four, five]: [&Trees; 2], among: &Range<u32>, threads: usize) -> Vec<Vec<u64>> {
    let deep = Deep::new(t, rows, learned);
    let stated = learned.states();
    let found = share(threads, among.len(), 64, || (Vec::new(), deep.sides(), Vec::<u32>::new(), Vec::<u32>::new()), |(pairs, sides, row, due), w| {
        let w = among.start + w as u32;
        row.clear();
        row.extend(rows.all(w).map(|x| x.0));
        if row.is_empty() && t.forms.of(w).next().is_none() || t.is_form(w) {
            return;
        }
        row.sort_unstable();
        // Each pair once: the others have their turn with the other word.
        due.clear();
        due.extend(row.iter().filter(|c| rows.due(w, **c) && !t.is_form(**c)));
        let there = |c: u32| due.binary_search(&c).is_ok();
        deep.turn(sides, w, there, true);
        let new = deep.new_ones(sides, w, |c| t.is_form(c) || row.binary_search(&c).is_ok());
        let mut judge = |item: Item| {
            let x = deep.numbers(sides, w, &item);
            let mut odds = four.odds(&x);
            if stated {
                odds = five.odds(&origins::beside(odds, deep::stated(&x)));
            }
            // That one root stands apart in both the trees do not know.
            let p = t.guard(w, item.word, 1.0 - (1.0 - 1.0 / (1.0 + (-odds).exp())) * (1.0 - t.rooted(w, item.word)));
            // Who has found them does not matter any more.
            pairs.push(Rows::pack(w.min(item.word), w.max(item.word), p, item.hints));
        };
        t.look(w, told, there, &mut judge);
        new.into_iter().for_each(|c| judge(t.judge(w, c, told)));
    });
    found.into_iter().map(|f| trimmed(f.0)).collect()
}
/// Without room for more: such lists wait for others.
fn trimmed(mut pairs: Vec<u64>) -> Vec<u64> {
    pairs.shrink_to_fit();
    pairs
}
/// What each dictionary says of a language, with what its texts are akin to.
fn sources<'a>(r: &'a Ready, lang: &str, akin: &'a Akins) -> Vec<deep::Source<'a>> {
    let names = names_of(r);
    r.all.iter().filter(|a| a.weight >= COUNTS).map(|a| {
        let of = akin.get(&a.to[..]).map(|k| &k.said).into_iter().chain(akin.get(lang).filter(|_| a.own).map(|k| &k.named)).collect();
        (&a.voice, a.weight, names.binary_search(&&a.to[..]).unwrap(), of)
    }).collect()
}
/// What the trees learn from: a line for each pair of a word asked for, with numbers beside it. `only`: these pairs alone, if there are any, and
/// all of a word that stands there as a pair with itself.
#[allow(clippy::too_many_arguments)]
fn sheets(t: &Tongue, lang: &str, told: &Pairs<net::Told>, rows: &Rows, mut learned: Option<Learned>, sheet: HashMap<u64, Item>, asked: &[u32], only: &HashSet<u64>, out: &Out, threads: usize) -> Result<()> {
    // Only which pairs there are.
    let bare = net::knob("bare", 0.0) > 0.0;
    let mut by: HashMap<u32, Vec<u32>> = HashMap::new();
    for key in sheet.keys() {
        let (a, b) = ((key >> 32) as u32, *key as u32);
        by.entry(a).or_default().push(b);
        by.entry(b).or_default().push(a);
    }
    // Another look leaves mere forms out.
    let another = learned.is_some();
    let out_of_it = |w: u32| another && t.is_form(w);
    let wanted = |w: u32, c: u32| !out_of_it(w) && !out_of_it(c) && (only.is_empty() || only.contains(&pair(w, w)) || only.contains(&pair(w, c)));
    let deep = learned.as_ref().map(|l| Deep::new(t, rows, l));
    // The pairs come first, for what they share has to be known.
    let mut found = share(threads, asked.len(), 1, || (vec![], deep.as_ref().map(Deep::sides)), |(parts, sides), i| {
        let w = asked[i];
        let mut all: Vec<(u32, f32, f32)> = by.get(&w).into_iter().flatten().copied().filter(|c| wanted(w, *c)).map(|c| (c, 0.0, 0.0)).collect();
        if let Some((d, s)) = deep.as_ref().zip(sides.as_mut()) {
            d.turn(s, w, |c| wanted(w, c), false);
            all.extend(d.ways(s).filter(|x| x.1 > net::UNSEEN || x.2 >= net::NEW));
            // More than one tells that forms have led there, and more than two that origins have joined them.
            all.extend(d.stems(s).filter(|x| wanted(w, x.0)).map(|(c, p)| (c, d.likely(s, c), 1.0 + p)));
            all.extend(d.joined(w).filter(|x| wanted(w, x.0)).map(|(c, p)| (c, d.likely(s, c), 3.0 + p)));
        }
        all.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(b.2.total_cmp(&a.2)));
        all.dedup_by_key(|x| x.0);
        parts.push((i, all));
    }).into_iter().flat_map(|p| p.0).collect::<Vec<_>>();
    found.sort_by_key(|p| p.0);
    if let Some(l) = learned.as_mut().filter(|_| !bare) {
        l.share_some(t, &|i| found[i].1.iter().map(|c| (asked[found[i].0], c.0)).collect(), found.len(), threads);
    }
    let deep = learned.as_ref().map(|l| Deep::new(t, rows, l));
    let parts = share(threads, found.len(), 1, || (Vec::new(), deep.as_ref().map(Deep::sides)), |(parts, sides), i| {
        let (at, all) = &found[i];
        let w = asked[*at];
        let (mut lines, mut numbers) = (String::new(), Vec::<u8>::new());
        if let Some((d, s)) = deep.as_ref().zip(sides.as_mut()).filter(|_| !bare) {
            d.turn(s, w, |c| all.binary_search_by_key(&c, |x| x.0).is_ok(), false);
        }
        for (c, p, best) in all.iter().copied() {
            if bare {
                let _ = writeln!(lines, "{}\t{}\t{p:.3}\t{best:.3}", t.text(w), t.text(c));
                continue;
            }
            let new;
            let item = match sheet.get(&pair(w, c)) {
                // It may have been seen from the other side.
                Some(i) => &Item { word: c, from: i.from, x: i.x, hints: i.hints },
                None => {
                    new = t.judge(w, c, told);
                    &new
                }
            };
            let _ = writeln!(lines, "{}\t{}\t{}", t.text(w), t.text(c), item.from);
            let mut put = |x: &[f32]| x.iter().for_each(|x| numbers.extend(x.to_le_bytes()));
            match deep.as_ref().zip(sides.as_mut()) {
                Some((d, s)) => put(&d.numbers(s, w, item)),
                None => put(&item.x),
            }
        }
        parts.push((i, lines, numbers));
    });
    let parts: Vec<Vec<_>> = parts.into_iter().map(|p| p.0).collect();
    let mut parts: Vec<(usize, String, Vec<u8>)> = parts.into_iter().flatten().collect();
    parts.sort_by_key(|p| p.0);
    std::fs::write(out.file(lang, "tsv"), parts.iter().map(|p| &p.1[..]).collect::<String>())?;
    if bare {
        return Ok(());
    }
    std::fs::write(out.file(lang, "x"), parts.iter().map(|p| &p.2[..]).collect::<Vec<_>>().concat())?;
    let names = if deep.is_some() { deep::names() } else { net::NAMES.iter().map(|n| n.to_string()).collect() };
    Ok(std::fs::write(out.dir.join("names"), names.join("\n") + "\n")?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Gerochen" is nothing but a form of "riechen", and has the stem of "Geruch".
    #[test]
    fn forms_lead_to_relatives_and_have_none() {
        let names = ["gerochen", "geruch", "riechen", "riecher"];
        let (mut t, rows) = web::small_rows(&names.map(|w| (w, 3)), &[("gerochen", "geruch", 0.4), ("riechen", "riecher", 0.97)]);
        // Whatever is looked at is sure.
        let sure = Trees::read("0 1 1 -1 0 0 0 9").unwrap();
        let none = Pairs::new(names.len(), || [].into_iter());
        let pairs = |t: &Tongue| {
            let learned = learned(t, &rows, &[], Told::default(), 1);
            let found = Rows::new(t, again(t, &rows, &learned, &none, [&sure; 2], &(0..4), 2).concat(), 10, 1);
            let mut all: Vec<[&str; 2]> = (0..4).flat_map(|w| found.all(w).filter(|x| x.0 > w).map(|x| [w, x.0].map(|w| names[w as usize])).collect::<Vec<_>>()).collect();
            all.sort_unstable();
            all
        };
        assert_eq!(pairs(&t), [["gerochen", "geruch"], ["riechen", "riecher"]]);
        t.forms = stems::links(names.len(), &[(0, 2)]);
        t.main = vec![2, forms::NONE, forms::NONE, forms::NONE];
        assert_eq!(pairs(&t), [["geruch", "riechen"], ["riechen", "riecher"]]);
    }

    #[test]
    fn two_words_under_one_headword_are_none() {
        let of = |word: &str| headword("da", word, &crate::fold(word)).map(|w| String::from_utf16_lossy(&w));
        assert_eq!(["flyvemaskine", "fly;flyvemaskine", "забывАть\\забЫть", "Bruger:fly"].map(of), [Some("flyvemaskine".to_string()), None, None, None]);
    }

    #[test]
    fn parts_of_words_are_told_by_their_hyphens() {
        for word in ["-ung", "auto-", " ge- ", "Haupt…", "...logie", "auto- 2", "auto- (2)", "auto-²", "-ка", "〜的", "人〜", "–heit"] {
            assert!(is_affix(word), "{word}");
        }
        for word in ["F-16", "so ... as", "Auto", "well-known", "-", "...", "- 2", "2-", "e-mail", "ß", "", "x²"] {
            assert!(!is_affix(word), "{word}");
        }
    }
}
