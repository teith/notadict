//! For experiments: words of one root as all dictionaries together show them, made of the files that each dictionary
//! has already. No article is read. See [`net`] and docs/SHARED.md.

use super::*;
use crate::related::{
    forms::{self, NONE},
    same::{self, Same},
    says::Says,
    shared::{self as net, done, fact, fill, gather, share, text_of, Far, Hint, Item, Keys, Kins, Masks, Pairs, Rows, Tongue, Trees, Voice},
    twins::{self, Goes, Marks, Spelled, Twins},
    web::{self, Web},
};
use std::{
    collections::{BTreeSet, HashSet},
    fmt::Write as _,
    path::Path,
    time::Instant,
};

mod why;

/// Dictionaries that say what others say count for less, and from here on not at all.
const COUNTS: f32 = 0.3;
/// From here on the first look believes in a pair, and a list has a word.
const FIRST: f32 = 0.2;
const LAST: f32 = 0.2;
/// Relatives of a word that the first look keeps. With 80 the files are a tenth smaller, but roots with hundreds of compounds lose
/// right ones.
const KEEP: f32 = 300.0;
/// Relatives of a word, and how likely they are, that other languages are told of when a web is there.
const TOLD: usize = 16;
const LIKELY: f32 = 0.3;
/// A word that a dictionary only leads to the article of another one is a form of it if no more dictionaries have it than
/// this part of those that have the other.
const LED: f32 = 0.35;
/// To tell a language one word of so many is enough, and so many of them make a language known.
const PART: u64 = 16;
const SOME: usize = 100;

/// A dictionary, the languages it is of, and how much is given for what it says.
struct Of {
    info: Info,
    live: Arc<Live>,
    from: String,
    to: String,
    weight: f32,
    /// For trials: its articles stand with other words, so many entries away.
    shift: u32,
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
type Asked = (String, String, Option<Marks>);
/// The words of one dictionary.
#[derive(Default)]
struct Single {
    words: Words,
    /// The hash of the word of each entry, 0 where it has none.
    hashes: Vec<u64>,
    /// The words with "ß", once each: their letters and how they are written.
    sharp: Vec<(Vec<u16>, String)>,
}
struct Ready {
    tongue: Tongue,
    all: Vec<Voiced>,
    twins: twins::Heard,
    /// How many dictionaries call two words synonyms, and how many call them opposites.
    named: [Pairs<u8>; 2],
}
/// Relatives in a language by the texts that stand for its words in dictionaries: as translations, and as relations.
struct Akin {
    said: Kins,
    named: Kins,
    /// All that `said` has, in order.
    texts: Vec<u64>,
}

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
/// The words of all dictionaries whose language is known, with its number, once for each dictionary.
fn by_language(dicts: &[Of], words: &[Vec<u64>], names: &[String]) -> Vec<(u64, u16)> {
    let mut all = Vec::new();
    for (d, keys) in dicts.iter().zip(words) {
        if let Ok(l) = names.binary_search(&d.from) {
            all.extend(keys.iter().map(|k| (*k, l as u16)));
        }
    }
    all.sort_unstable();
    all
}
/// The language that has the most of these words, how many, and how many the next one has. `own`: what a dictionary has
/// itself says nothing of it.
fn most(known: &[(u64, u16)], keys: &[u64], names: usize, own: Option<usize>) -> Option<(usize, [usize; 2])> {
    let mut found = vec![0usize; names];
    for k in keys {
        let from = known.partition_point(|x| x.0 < *k);
        let to = from + known[from..].partition_point(|x| x.0 == *k);
        for same in known[from..to].chunk_by(|a, b| a.1 == b.1) {
            let l = same[0].1 as usize;
            found[l] += (same.len() > (own == Some(l)) as usize) as usize;
        }
    }
    let best = (0..names).max_by_key(|l| found[*l])?;
    let next = (0..names).filter(|l| *l != best).map(|l| found[l]).max().unwrap_or(0);
    (found[best] > 0).then_some((best, [found[best], next]))
}
/// How many words are known of each language.
fn sizes(known: &[(u64, u16)], names: usize) -> Vec<usize> {
    let mut n = vec![0; names];
    known.chunk_by(|a, b| a == b).for_each(|same| n[same[0].1 as usize] += 1);
    n
}
/// Puts down the languages that were not known, and says how often it would have been right with the others. Tells how
/// many are new.
fn tell<'a>(of: &str, names: &[String], all: impl Iterator<Item = (&'a mut String, Option<usize>)>) -> usize {
    let [mut found, mut open, mut right, mut wrong] = [0; 4];
    for (lang, told) in all {
        match told {
            Some(l) if lang.is_empty() => {
                lang.clone_from(&names[l]);
                found += 1;
            }
            None if lang.is_empty() => open += 1,
            Some(l) if names[l] == *lang => right += 1,
            Some(_) => wrong += 1,
            None => (),
        }
    }
    done(&format!("languages of the {of}: {found} are told, {open} stay open, of those that were known {right} are right and {wrong} wrong"));
    found
}

impl Engine {
    /// The words of a dictionary in order. `every`: those too whose entries only lead to others.
    fn single(&self, d: &Of, every: bool) -> Option<Single> {
        let open = self.open_files(&d.info, &d.live)?;
        let index = d.live.words();
        let mut out = Single { hashes: vec![0u64; index.count as usize], ..Default::default() };
        index.walk(0, |n, e| {
            let fold = bare(e.fold);
            if let Some(w) = net::letters(fold) {
                out.hashes[n as usize] = net::hashed(&w);
                if every || open.roots.mains.has(n) {
                    // Others have another place in the order.
                    if fold.contains('ß') {
                        out.sharp.push((w, fold.to_string()));
                    } else if out.words.is_empty() || out.words.get(out.words.len() - 1) < &w[..] {
                        out.words.push(&w);
                    }
                }
            }
            true
        }).ok()?;
        if !out.sharp.is_empty() {
            out.sharp = once(out.sharp);
            let mut more = Words::default();
            out.sharp.iter().for_each(|w| _ = more.push(&w.0));
            out.words = net::merge(&[out.words, more]);
        }
        Some(out)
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
    /// All that its articles say of the words. `ids`: the word of each entry, `spelled`: how they are written, and the number
    /// of the language of the texts, `named`: the keys of words that stand in relations.
    fn own_facts(&self, d: &Of, t: &Tongue, ids: &[u32], spelled: Option<(&Spelled, u16)>, named: &Keys, inner: &[u64]) -> Heard {
        let mut h = Heard::default();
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
                if let Some(i) = [Kind::Syn, Kind::Ant].iter().position(|k| *k as u8 == note as u8) {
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
            if let Some(id) = said.get(text) {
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

    /// Tells the languages of dictionaries that do not say them, by the words that they share with the others: first of
    /// their headwords, then of what their articles say. With the knob `languages` all are looked at, to see how often
    /// it is right.
    fn tell_languages(&self, dicts: &mut [Of], threads: usize) {
        let all = net::knob("languages", 0.0) > 0.0;
        if !all && dicts.iter().all(|d| !d.from.is_empty() && !d.to.is_empty()) {
            return;
        }
        let words: Vec<Vec<u64>> = each(threads, dicts.len(), |i| {
            let mut keys = Vec::new();
            let read = dicts[i].live.words().walk(0, |_, e| {
                let word = letters(bare(e.fold)).map(|w| text(Space::Said, &String::from_utf16_lossy(&w)));
                keys.extend(word.filter(|k| k % PART == 0));
                true
            });
            if read.is_ok() { once(keys) } else { Vec::new() }
        });
        let names: Vec<String> = dicts.iter().map(|d| d.from.clone()).filter(|l| !l.is_empty()).collect::<BTreeSet<_>>().into_iter().collect();
        // Those that are told help to tell others.
        loop {
            let known = by_language(dicts, &words, &names);
            let sizes = sizes(&known, names.len());
            let told = each(threads, dicts.len(), |i| {
                let (from, keys) = (&dicts[i].from, &words[i]);
                if keys.len() < 20 || !(all || from.is_empty()) {
                    return None;
                }
                let (best, [found, next]) = most(&known, keys, names.len(), names.iter().position(|n| n == from))?;
                // Half of its words are known, or it has half of all that are known of a language with few dictionaries.
                let enough = found * 2 >= keys.len() || sizes[best] >= SOME && found * 2 >= sizes[best] && found >= 2 * next;
                if !enough && from.is_empty() {
                    done(&format!("  open: {} words, {} {:.2} of them and {:.2} of what is known, next {:.2}", keys.len() as u64 * PART, names[best], found as f32 / keys.len() as f32, found as f32 / sizes[best].max(1) as f32, next as f32 / keys.len() as f32));
                }
                enough.then_some(best)
            });
            if tell("words", &names, dicts.iter_mut().map(|d| &mut d.from).zip(told)) == 0 {
                break;
            }
        }
        let known = by_language(dicts, &words, &names);
        let told = each(threads, dicts.len(), |i| {
            let d = &dicts[i];
            if d.from.is_empty() || !(all || d.to.is_empty()) {
                return None;
            }
            let mut keys = Vec::new();
            self.heard(d, &[], &mut |text, _, note| {
                if note.is_some() && text % PART == 0 {
                    keys.push(text);
                }
            })?;
            // Large lists have many words of other languages too, so a small lead is none.
            most(&known, &once(keys), names.len(), None).filter(|(_, [found, next])| *found >= 10 && *found as f32 >= net::knob("lead", 1.5) * *next as f32).map(|m| m.0)
        });
        tell("articles", &names, dicts.iter_mut().map(|d| &mut d.to).zip(told));
    }

    /// Words of a language that only marks tell apart, and how each dictionary writes its words.
    fn twins(&self, own: &[&Of], t: &Tongue, ids: &[Vec<u32>], threads: usize) -> (Twins, Vec<Spelled>) {
        let lists = each(threads, own.len(), |i| {
            let mut list = Spelled { marked: vec![], plain: vec![0; t.words.len().div_ceil(64)] };
            let Some(open) = self.open_files(&own[i].info, &own[i].live) else { return list };
            // What a file that cannot be read further has told so far is right.
            let _ = own[i].live.words().walk(0, |n, e| {
                let w = ids[i][n as usize];
                if w != NONE && open.roots.mains.has(n) {
                    match twins::marks(e.word, t.words.get(w as usize)) {
                        Some(m) if m != 0 => list.marked.push((n, w, m)),
                        _ => list.plain[w as usize / 64] |= 1 << (w % 64),
                    }
                }
                true
            });
            list
        });
        (Twins::find(t.words.len(), &lists), lists)
    }

    /// Everything that is known of a language without the others. `akin`: what these will tell, to know what to look for,
    /// `marks`: whether to look at those too.
    fn prepare(&self, dicts: &[Of], lang: &str, akin: &HashMap<&str, Akin>, marks: bool, threads: usize) -> Option<Ready> {
        let mut own: Vec<&Of> = dicts.iter().filter(|d| d.from == lang).collect();
        own.sort_by_key(|d| std::cmp::Reverse(d.live.words().count));
        let mut read: Vec<(usize, Single)> = gather(share(threads, own.len(), 1, Vec::new, |out, i| out.extend(self.single(own[i], false).map(|l| (i, l)))));
        read.sort_by_key(|l| l.0);
        let own: Vec<&Of> = read.iter().map(|l| own[l.0]).collect();
        let (mut lists, mut hashes, mut sharp) = (Vec::new(), Vec::new(), Vec::new());
        for (_, l) in read {
            lists.push(l.words);
            hashes.push(l.hashes);
            sharp.extend(l.sharp);
        }
        done(&format!("{lang}: {} lists are read", own.len()));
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
            Keys::new(&fill(threads, n, |i| text(space, &t.text(i as u32))), &more)
        };
        let (said, named) = (keys(Space::Said), keys(Space::Named));
        let ids: Vec<Vec<u32>> = each(threads, own.len(), |i| hashes[i].iter().map(|h| if *h == 0 { NONE } else { t.by_hash(*h).unwrap_or(NONE) }).collect());
        drop(hashes);
        let mut spelled = vec![];
        if marks && net::knob("twins", 1.0) > 0.0 {
            (t.twins, spelled) = self.twins(&own, &t, &ids, threads);
            done(&format!("{lang}: {} words are several that only marks tell apart", t.twins.len()));
        }
        let tongues: Vec<&str> = dicts.iter().flat_map(|d| [&d.from[..], &d.to[..]]).collect::<BTreeSet<_>>().into_iter().collect();
        let tongue = |l: &str| tongues.binary_search(&l).map_or(0, |i| i as u16);
        let turned: Vec<&Of> = dicts.iter().filter(|d| d.to == lang && d.from != lang).collect();
        let work = own.len() + turned.len();
        let parts = share(threads, work, 1, || (vec![], vec![], vec![]), |(all, stated, stands), i| {
            let d = i.checked_sub(own.len()).map_or_else(|| own[i], |j| turned[j]);
            let inner = akin.get(if i < own.len() { &d.to[..] } else { &d.from[..] }).map_or(&[][..], |a| &a.texts[..]);
            let h = if i < own.len() {
                self.own_facts(d, &t, &ids[i], spelled.get(i).map(|s| (s, tongue(&d.to))), &named, inner)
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
        drop((said, named, ids, spelled));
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
        Some(Ready { tongue: t, all, twins: heard, named })
    }
    /// Headwords of a dictionary that only lead to the article of another word, with that word, by their numbers: "resells" and
    /// "resold" are there for the sake of "resell".
    fn led(&self, d: &Of, t: &Tongue) -> Option<Vec<(u32, u32)>> {
        let open = self.open_files(&d.info, &d.live)?;
        let id = |fold: &str| net::letters(bare(fold)).and_then(|w| t.by_hash(net::hashed(&w)));
        let (mut others, mut mains) = (Vec::new(), Vec::new());
        d.live.words().walk(0, |n, e| {
            if !open.roots.mains.has(n) {
                others.extend(id(e.fold).map(|w| (e.loc, w)));
            }
            true
        }).ok()?;
        if others.is_empty() {
            return None;
        }
        others.sort_unstable();
        d.live.words().walk(0, |n, e| {
            if open.roots.mains.has(n) && others.binary_search_by_key(&e.loc, |o| o.0).is_ok() {
                mains.push((e.loc, id(e.fold).unwrap_or(NONE)));
            }
            true
        }).ok()?;
        mains.sort_unstable();
        mains.dedup();
        let mut out = Vec::new();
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
        let own: Vec<&Of> = dicts.iter().filter(|d| d.from == lang).collect();
        let lists: Vec<Words> = each(threads, own.len(), |i| self.single(own[i], true).map(|l| l.words)).into_iter().flatten().collect();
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
        let most = net::knob("led", LED);
        let led = once(each(threads, own.len(), |i| self.led(own[i], t)).into_iter().flatten().flatten().collect());
        for run in led.chunk_by(|a, b| a.0 == b.0) {
            let known = |w: u32| t.known[w as usize];
            let (w, main) = *run.iter().max_by_key(|p| known(p.1)).unwrap();
            if of[w as usize] == NONE && known(w) as f32 <= most * known(main) as f32 {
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
        done(&format!("{lang}: {} words are led to others, {} of the {n} words are forms", led.len(), count(&of)));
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
            let keys = fill(threads, t.words.len(), |i| text(space, &t.text(i as u32)));
            let mut all: Kins = kins.iter().map(|(a, b, p)| (keys[*a as usize], keys[*b as usize], *p)).collect();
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
            all.iter_mut().for_each(|k| *k = (k.0.min(k.1), k.0.max(k.1), k.2));
            all.sort_unstable_by_key(|k| (k.0, k.1));
            all
        };
        let said = by(Space::Said);
        let mut texts: Vec<u64> = said.iter().flat_map(|k| [k.0, k.1]).collect();
        texts.sort_unstable();
        texts.dedup();
        Akin { said, named: by(Space::Named), texts }
    }

    /// Makes the webs of some languages. `dicts`: `{ id, from, to, weight }` for all that are there. Writes for each
    /// language what is known of the pairs with the words that are asked for, or their lists where there are models.
    pub(in crate::engine) fn web(&self, args: &Value) -> Result<Value> {
        let name = |v: &Value| v.as_str().unwrap_or("").to_string();
        let mut dicts: Vec<Of> = args["dicts"].as_array().into_iter().flatten().filter_map(|d| {
            let (info, live) = self.live(d["id"].as_str()?).ok()?;
            let complete = info.words < MOST && self.complete(&info);
            complete.then(|| Of { info, live, from: name(&d["from"]), to: name(&d["to"]), weight: d["weight"].as_f64().unwrap_or(1.0) as f32, shift: d["shift"].as_u64().unwrap_or(0) as u32 })
        }).filter(|d| d.weight > 0.0).collect();
        let threads = args["threads"].as_u64().unwrap_or(4) as usize;
        let out = Path::new(args["out"].as_str().unwrap_or("."));
        let wanted: Vec<&str> = args["langs"].as_array().into_iter().flatten().filter_map(|l| l.as_str()).collect();
        let models = |lang: &str, n: usize| {
            let dir = Path::new(args["models"].as_str()?);
            [lang, "all"].iter().find_map(|l| std::fs::read_to_string(dir.join(format!("{l}.{n}.txt"))).ok()).and_then(|t| Trees::read(&t))
        };
        let words = args["asked"].as_str().map_or(Ok(String::new()), std::fs::read_to_string)?;
        self.tell_languages(&mut dicts, threads);
        if let Some(asked) = args["who"].as_str() {
            who(&dicts, asked, threads);
            return Ok(Value::Null);
        }
        let langs: BTreeSet<&str> = dicts.iter().map(|d| &d.from[..]).filter(|l| !l.is_empty()).collect();
        done(&format!("{} dictionaries of {} languages", dicts.len(), langs.len()));

        let mut akin: HashMap<&str, Akin> = HashMap::new();
        for lang in &langs {
            if let Some(r) = self.prepare(&dicts, lang, &HashMap::new(), false, threads) {
                let a = self.akin(&r, threads);
                done(&format!("{lang}: {} pairs for others", a.said.len()));
                akin.insert(*lang, a);
            }
        }
        done("== first round");
        // Webs are better teachers than what was guessed at first.
        for _ in 1..args["rounds"].as_u64().unwrap_or(1) {
            let mut next = HashMap::new();
            for lang in langs.iter().filter(|l| akin.contains_key(*l)) {
                let Some(r) = self.prepare(&dicts, lang, &akin, false, threads) else { continue };
                if let (_, Some(rows)) = self.weave(&r, lang, &akin, [1, 2, 3].map(|n| models(*lang, n)), &[], None, threads)? {
                    next.insert(*lang, self.akin_of(&r.tongue, &rows, threads));
                }
            }
            akin = next;
            done("== next round");
        }
        let mut told = Vec::new();
        for lang in wanted.into_iter().filter(|l| akin.contains_key(l)) {
            let Some(r) = self.prepare(&dicts, lang, &akin, true, threads) else { continue };
            // A word behind "=" is meant as it is written.
            let asked: BTreeSet<Asked> = words.lines().filter_map(|l| l.split_once('\t')).filter(|l| l.0 == lang).filter_map(|l| {
                let word = l.1.split('\t').next()?;
                let written = word.strip_prefix('=');
                let of = net::letters(&written.map_or_else(|| word.to_string(), fold))?;
                let bare = String::from_utf16_lossy(&of);
                Some((written.unwrap_or(&bare).to_string(), bare.clone(), written.map(|w| twins::marks(w, &of).unwrap_or(0))))
            }).collect();
            let asked: Vec<Asked> = asked.into_iter().collect();
            let made = self.weave(&r, lang, &akin, [1, 2, 3].map(|n| models(lang, n)), &asked, Some((&dicts[..], out)), threads)?.0;
            told.push(json!({ "lang": lang, "words": r.tongue.words.len(), "sources": r.all.len(), "made": made }));
        }
        Ok(json!(told))
    }

    /// Both looks at all words of a language. Without `to`, all dictionaries and a folder, nothing is written.
    #[allow(clippy::too_many_arguments)]
    fn weave(&self, r: &Ready, lang: &str, akin: &HashMap<&str, Akin>, [one, two, three]: [Option<Trees>; 3], asked: &[Asked], to: Option<(&[Of], &Path)>, threads: usize) -> Result<(Value, Option<Rows>)> {
        let (t, n) = (&r.tongue, r.tongue.words.len());
        let ids: BTreeSet<u32> = asked.iter().filter_map(|w| t.find(&w.1.encode_utf16().collect::<Vec<_>>())).collect();
        let names: Vec<&str> = r.all.iter().map(|a| &a.to[..]).collect::<BTreeSet<_>>().into_iter().collect();
        let sources: Vec<(f32, usize)> = r.all.iter().map(|a| (a.weight, names.binary_search(&&a.to[..]).unwrap())).collect();
        // A pair with a word asked for may be found by the other one.
        type Seen = (Vec<u64>, Vec<(u64, Item)>);
        let (mut pairs, mut seen, mut told) = (Vec::new(), Vec::new(), Pairs::default());
        // Some words at a time, where memory is short.
        let parts = net::knob("parts", 1.0).max(1.0) as usize;
        let believed = net::knob("first", FIRST);
        for i in 0..parts {
            let among = (n * i / parts) as u32..(n * (i + 1) / parts) as u32;
            let hints: Vec<Hint> = gather(share(threads, r.all.len(), 1, Vec::new, |out, i| {
                let a = &r.all[i];
                if a.weight < COUNTS {
                    return;
                }
                let mut of: Vec<&Kins> = akin.get(&a.to[..]).map(|k| &k.said).into_iter().collect();
                if a.own {
                    of.extend(akin.get(lang).map(|k| &k.named));
                }
                out.extend(net::hints(t, &a.voice, i, &of, &among));
            }));
            done(&format!("{lang}: {} hints", hints.len()));
            told = net::told(t, hints, &sources, threads);
            done(&format!("{lang}: {} pairs told of", told.len()));
            let found = share(threads, among.len(), 64, Seen::default, |(pairs, sheet), w| {
                let w = among.start + w as u32;
                t.look(w, &told, &mut |item| {
                    let p = one.as_ref().map(|m| m.part(&item.x));
                    if let Some(p) = p.filter(|p| *p >= believed) {
                        pairs.push(Rows::pack(w, item.word, p));
                    }
                    if ids.contains(&w) || ids.contains(&item.word) {
                        sheet.push((pair(w, item.word), item));
                    }
                });
            });
            for (p, s) in found {
                pairs.push(p);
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
        if one.is_none() || two.is_none() {
            if let Some((_, out)) = to.filter(|_| parts == 1) {
                sheets(t, lang, &told, &first, one.is_some(), sheet, &ids.iter().copied().collect::<Vec<_>>(), out, threads)?;
            }
            return Ok((json!({ "first": first.len() }), None));
        }
        drop(told);

        // The second one, through a third word, is taken when a word is asked for.
        let two = two.unwrap();
        let Some((dicts, out)) = to else { return Ok((Value::Null, Some(first))) };
        let says = |a: &&Voiced| a.weight >= COUNTS && a.to != lang && !a.to.is_empty();
        let voices: Vec<same::Source> = r.all.iter().filter(says).map(|a| same::Source { facts: &a.voice.facts, weight: a.weight, to: names.binary_search(&&a.to[..]).unwrap() }).collect();
        let same = same::find(n, &voices, &r.named[0], &r.named[1], threads);
        done(&format!("{lang}: {} words of the same meaning out of {} sources", same.len(), voices.len()));
        let (forms, rules) = self.forms(dicts, lang, t, threads);
        let goes = goes(r, lang, &first, &same, akin, threads);
        done(&format!("{lang}: it is known with which of them their relatives go"));
        let file = web::save(t, &first, &same, (&forms, &rules), &goes);
        done(&format!("{lang}: a file of {} bytes", file.len()));
        std::fs::write(out.join(format!("{lang}.web")), &file)?;
        let web = Web::open(Arc::new(file))?;
        let (mut lines, mut apart, mut took, mut folded) = (String::new(), String::new(), Vec::new(), 0);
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
                folded += r.forms.len();
                if marks.is_some() {
                    let _ = writeln!(apart, "{shown}\tfamily\t{}\t{}\t{:.4}", r.word, written(&r.word, &r.ways), r.likely);
                    continue;
                }
                let _ = write!(lines, "{w}\t{}\t{:.4}\t{:.4}", r.word, r.likely, r.place);
                r.x[1..].iter().for_each(|x| _ = write!(lines, "\t{x:.4}"));
                lines.push('\n');
            }
        }
        std::fs::write(out.join(format!("{lang}.top.tsv")), lines)?;
        let [rows, texts] = *web.read.lock().unwrap();
        let times = |mut took: Vec<f32>| {
            took.sort_by(f32::total_cmp);
            let part = |p: usize| took.get((took.len() * p / 100).min(took.len().saturating_sub(1))).copied().unwrap_or(0.0);
            format!("{} questions, half of them within {:.2} ms, 95 of 100 within {:.2} ms", took.len(), part(50), part(95))
        };
        let n = took.len().max(1);
        done(&format!("{lang}: {}, {} blocks of rows and {} of texts for each, {folded} forms stand under their words", times(took), rows / n, texts / n));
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
                    Some(_) => writeln!(apart, "{shown}\tsame\t{}\t{}\t{}", o.word, written(&o.word, &o.ways), o.languages),
                    None => writeln!(lines, "{w}\t{}\t{}\t{}\t{}", o.word, o.languages, o.named as u8, o.sense),
                };
            }
        }
        std::fs::write(out.join(format!("{lang}.same.tsv")), lines)?;
        std::fs::write(out.join(format!("{lang}.twins.tsv")), apart)?;
        done(&format!("{lang}: {} for words of the same meaning", times(took)));
        if why {
            let pairs = once(pairs);
            std::fs::write(out.join(format!("{lang}.why.tsv")), self.reasons(r, lang, akin, dicts, &pairs, threads))?;
            done(&format!("{lang}: {} pairs are explained", pairs.len()));
        }
        Ok((json!({ "first": first.len() }), Some(first)))
    }
}

/// Tells which dictionaries have some folded words, what languages these are taken for, and which of them have none.
fn who(dicts: &[Of], asked: &str, threads: usize) {
    let asked: BTreeSet<&str> = asked.split(',').collect();
    let all = each(threads, dicts.len(), |i| {
        let mut found = BTreeSet::new();
        let _ = dicts[i].live.words().walk(0, |_, e| {
            if let Some(w) = letters(bare(e.fold)).and_then(|w| asked.get(&String::from_utf16_lossy(&w)[..])) {
                found.insert(*w);
            }
            true
        });
        found
    });
    for (d, found) in dicts.iter().zip(all) {
        if !found.is_empty() || d.from.is_empty() {
            let some: Vec<&str> = found.into_iter().collect();
            done(&format!("  who: {} | {} entries, {} to {}, {:.2} | {}", d.info.name, d.live.words().count, d.from, d.to, d.weight, some.join(" ")));
        }
    }
}

/// With which of the words that only marks tell apart each of their relatives goes.
fn goes(r: &Ready, lang: &str, rows: &Rows, same: &Same, akin: &HashMap<&str, Akin>, threads: usize) -> Goes {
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

/// What the trees learn from: a line for each pair of a word asked for, with numbers beside it.
#[allow(clippy::too_many_arguments)]
fn sheets(t: &Tongue, lang: &str, told: &Pairs<net::Told>, first: &Rows, ways: bool, sheet: HashMap<u64, Item>, asked: &[u32], out: &Path, threads: usize) -> Result<()> {
    /// Those that no list has are not believed in.
    const NOWHERE: [f32; 7] = [0.03, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let mut by: HashMap<u32, Vec<u32>> = HashMap::new();
    for key in sheet.keys() {
        let (a, b) = ((key >> 32) as u32, *key as u32);
        by.entry(a).or_default().push(b);
        by.entry(b).or_default().push(a);
    }
    let parts = share(threads, asked.len(), 1, || (vec![], Default::default()), |(parts, kept), i| {
        let w = asked[i];
        let mut far: HashMap<u32, [f32; 7]> = HashMap::new();
        if ways {
            t.further(w, first, kept, &mut |f: Far| _ = far.insert(f.word, f.x));
        }
        let mut all = by.get(&w).cloned().unwrap_or_default();
        all.extend(far.keys());
        all.sort_unstable();
        all.dedup();
        let (mut lines, mut numbers) = (String::new(), Vec::<u8>::new());
        for c in all {
            let new;
            let item = match sheet.get(&pair(w, c)) {
                Some(x) => x,
                None => {
                    new = t.judge(w, c, told);
                    &new
                }
            };
            let _ = writeln!(lines, "{}\t{}\t{}", t.text(w), t.text(c), item.from);
            item.x.iter().for_each(|x| numbers.extend(x.to_le_bytes()));
            if ways {
                far.get(&c).unwrap_or(&NOWHERE).iter().for_each(|x| numbers.extend(x.to_le_bytes()));
            }
        }
        parts.push((i, lines, numbers));
    });
    let mut parts: Vec<(usize, String, Vec<u8>)> = parts.into_iter().flat_map(|p| p.0).collect();
    parts.sort_by_key(|p| p.0);
    std::fs::write(out.join(format!("{lang}.tsv")), parts.iter().map(|p| &p.1[..]).collect::<String>())?;
    std::fs::write(out.join(format!("{lang}.x")), parts.iter().map(|p| &p.2[..]).collect::<Vec<_>>().concat())?;
    let names = net::NAMES.iter().chain(net::WAYS.iter().filter(|_| ways)).fold(String::new(), |all, n| all + n + "\n");
    Ok(std::fs::write(out.join("names"), names)?)
}
