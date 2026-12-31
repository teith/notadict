//! Of which languages the dictionaries are. Some do not say it, some name one language and have two in one list, and some
//! have many. Their words tell it, as others know most of them. See docs/SHARED.md.

use super::*;
use crate::common;
use crate::related::parted::{self, apart, sides, Heads, Looks};

/// To tell a language one word of so many is enough, and so many of them make a language known.
const PART: u64 = 16;
const SOME: usize = 100;
/// A dictionary that has so much of its headwords as translations in its own articles may go both ways.
const BOTH: f32 = 0.2;
/// Less than this part of its words is no side of its own.
const SIDE: f32 = 0.15;
/// So much of the words of each side the letters have to tell from those of the other, and so much if others speak against it.
const APART: [f32; 2] = [0.75, 0.97];
/// A word is of one language alone if so many times more dictionaries of that have it, or so many times a greater part of them, and
/// neither speaks for another. Where there are few they count less.
const ALONE: f32 = 3.0;
const FEW: usize = 3;
/// Where a language has so many dictionaries a word is known if two have it.
const MANY: usize = 8;
/// A dictionary of many languages has at least this part of the usual words of one, or this part of its words is of it, and more if
/// its own language is known.
const HOLDS: [f32; 2] = [0.1, 0.25];
/// One that names its language and has guests in its list has [`SOME`] of them that are of another language alone, as far as others tell. Where nobody
/// else has its language, words that two languages share look like that too, but letters do not tell these apart: so much of its own words and of
/// the guests they have to put where they belong. A word that looks no more like the others than this stays with its own ones too.
const GUESTS: [f32; 2] = [0.8, 0.97];
const LEANS: f32 = -1.0;
/// Words by which letters are learned, of each side, and words that are looked at in one go.
const SAMPLE: usize = 1 << 15;
const AT_ONCE: usize = 1 << 20;
/// With more words a dictionary is not looked at as a whole: that takes 60 bytes for each.
const LARGE: usize = 3_000_000;
/// Two languages have at least this part of the words of a dictionary that goes both ways, and one that does not say its language
/// has at least this part of its words from the one that it gets.
const TWO: f32 = 0.85;
const HEARD: f32 = 0.3;
/// Where no dictionary of a language is there, its words are those that others translate to. This part of them is among the headwords of a
/// dictionary of it, for the rest are phrases, and of no other language are half as many.
const SPOKEN: f32 = 0.3;
/// Two dictionaries whose language nobody tells are of the same one if the lesser has this part of its words from the larger.
const SAME: f32 = 0.3;
/// So many headwords and so many articles are looked at to see what language they are of, and so much of each article.
const LOOKED: [u32; 2] = [400, 200];
const BEGINS: usize = 2000;
/// A dictionary explains words of a language in itself if so much of the words that it does that with are headwords.
const EXPLAINS: f32 = 0.5;
/// With fewer words a dictionary of an unknown language gets no web.
const LEAST: u32 = 1000;

/// What words others know: a key, the language, and how many dictionaries have it.
struct Known {
    words: Vec<(u64, u16, u16)>,
    /// How many dictionaries a language has, and how many words.
    many: Vec<usize>,
    sizes: Vec<usize>,
}
impl Known {
    fn new(names: &[String], of: &[(String, &[u64])]) -> Known {
        let (mut all, mut many) = (Vec::new(), vec![0usize; names.len()]);
        for (lang, keys) in of.iter().filter(|o| !o.1.is_empty()) {
            let Ok(l) = names.binary_search(lang) else { continue };
            many[l] += 1;
            all.extend(keys.iter().map(|k| (*k, l as u16)));
        }
        all.sort_unstable();
        let words: Vec<(u64, u16, u16)> = all.chunk_by(|a, b| a == b).map(|r| (r[0].0, r[0].1, r.len().min(65535) as u16)).collect();
        let mut sizes = vec![0; names.len()];
        words.iter().for_each(|w| sizes[w.1 as usize] += 1);
        Known { words, many, sizes }
    }
    /// The language that a word is of alone, and how many dictionaries have it there. `of`: the languages that have it, `own`: the one
    /// of the dictionary that asks, which is counted among them.
    fn alone(&self, of: &[(u64, u16, u16)], own: Option<usize>) -> Option<(usize, usize)> {
        // How many dictionaries have it and which part of them, in the language with the most and at most in the others.
        let (mut best, mut others) = ((0, 0.0f32, 0), (0, 0.0f32));
        for (_, l, n) in of {
            let me = (own == Some(*l as usize)) as usize;
            let (l, n) = (*l as usize, *n as usize - me);
            let now = (n, n as f32 / (self.many[l] - me + FEW) as f32, l);
            let less = if (now.0, now.1) > (best.0, best.1) { std::mem::replace(&mut best, now) } else { now };
            others = (others.0.max(less.0), others.1.max(less.1));
        }
        let (n, part, l) = best;
        let clear = n as f32 >= ALONE * others.0 as f32 || part >= ALONE * others.1;
        (n > 0 && part >= others.1 && clear).then_some((l, n))
    }
    /// How many of the words are known of each language, and how many are of that alone. `own`: what a dictionary has itself
    /// says nothing of it.
    fn votes(&self, keys: &[u64], own: Option<usize>) -> Vec<[usize; 2]> {
        let mut votes = vec![[0; 2]; self.sizes.len()];
        for k in keys {
            let from = self.words.partition_point(|x| x.0 < *k);
            let of = &self.words[from..from + self.words[from..].iter().take_while(|x| x.0 == *k).count()];
            of.iter().filter(|x| x.2 > (own == Some(x.1 as usize)) as u16).for_each(|x| votes[x.1 as usize][0] += 1);
            if let Some((l, _)) = self.alone(of, own) {
                votes[l][1] += 1;
            }
        }
        votes
    }
    /// The words that are of each language alone and that three of its dictionaries have, or all where there are fewer.
    fn usual(&self) -> Vec<Vec<u64>> {
        let mut all = vec![Vec::new(); self.many.len()];
        for of in self.words.chunk_by(|a, b| a.0 == b.0) {
            if let Some((l, _)) = self.alone(of, None).filter(|(l, n)| *n >= self.many[*l].min(3)) {
                all[l].push(of[0].0);
            }
        }
        all
    }
}
/// The one with the most votes, these, and those of the next one.
fn best(votes: &[[usize; 2]], but: Option<usize>, kind: usize) -> Option<(usize, usize, usize)> {
    let mut all: Vec<(usize, usize)> = votes.iter().enumerate().filter(|v| Some(v.0) != but).map(|(l, v)| (v[kind], l)).collect();
    all.sort_unstable_by(|a, b| b.cmp(a));
    let (n, l) = *all.first().filter(|b| b.0 > 0)?;
    Some((l, n, all.get(1).map_or(0, |b| b.0)))
}
/// How many words are of one language alone.
fn all_of(votes: &[[usize; 2]]) -> usize {
    votes.iter().map(|v| v[1]).sum()
}
/// How many keys two sorted lists have in common.
fn shared(one: &[u64], two: &[u64]) -> usize {
    let (mut i, mut j, mut n) = (0, 0, 0);
    while i < one.len() && j < two.len() {
        let (a, b) = (one[i], two[j]);
        n += (a == b) as usize;
        i += (a <= b) as usize;
        j += (b <= a) as usize;
    }
    n
}
/// All words of a language, sorted: the key of each, and in the last byte how many dictionaries have it.
struct Full {
    words: Vec<u64>,
    many: usize,
}
impl Full {
    fn along(&self) -> Along<'_> {
        Along { rest: &self.words, many: self.many }
    }
}
/// Runs along them.
struct Along<'a> {
    rest: &'a [u64],
    many: usize,
}
impl Along<'_> {
    fn count(&mut self, key: u64) -> usize {
        self.rest = &self.rest[self.rest.iter().position(|k| k >> 8 >= key).unwrap_or(self.rest.len())..];
        self.rest.first().filter(|k| **k >> 8 == key).map_or(0, |k| (k & 255) as usize)
    }
    fn part(&mut self, key: u64) -> f32 {
        self.count(key) as f32 / (self.many + FEW) as f32
    }
}
/// How much the dictionaries of two languages say that a word is of the first one, from 1 to -1 for the second one. A few of
/// many may have it by chance.
fn side(one: &mut Along, two: &mut Along, key: u64) -> f32 {
    let (a, b) = (one.part(key), two.part(key));
    (((a - ALONE * b).max(0.0) - (b - ALONE * a).max(0.0)) * 10.0).clamp(-1.0, 1.0)
}
/// The key of a headword as others know it.
pub(super) fn key(fold: &str) -> Option<u64> {
    letters(bare(fold)).map(|_| text(Space::Said, bare(fold)))
}
fn mask(n: usize, of: impl Iterator<Item = usize>) -> Option<Arc<Vec<u64>>> {
    let mut bits = vec![0u64; n.div_ceil(64)];
    of.for_each(|i| bits[i / 64] |= 1 << (i % 64));
    Some(Arc::new(bits))
}
impl Of {
    /// A dictionary with the languages that it names itself.
    pub(super) fn new(info: Info, live: Arc<Live>) -> Of {
        let (from, to) = (info.meta.from.clone(), info.meta.to.clone());
        Of { told: from.is_empty(), info, live, from, to, weight: 1.0, shift: 0, only: None, level: 0, links: Default::default() }
    }
    /// Whether an entry is of the language that this one is taken for.
    pub(super) fn has(&self, entry: u32) -> bool {
        self.only.as_ref().is_none_or(|o| forms::has(o, entry))
    }
    /// Whether an entry has nothing but a link to another one.
    pub(super) fn leads(&self, entry: u32) -> bool {
        !self.links.is_empty() && self.links.binary_search_by_key(&entry, |l| l.0).is_ok()
    }
    /// How much of the dictionary that is.
    pub(super) fn part_of(&self) -> f64 {
        self.only.as_ref().map_or(1.0, |o| o.iter().map(|b| b.count_ones() as f64).sum::<f64>() / self.live.words().count.max(1) as f64)
    }
    /// The same dictionary, or the entries of it that are of one language.
    pub(super) fn part(&self, from: &str, to: &str, only: Option<Arc<Vec<u64>>>) -> Of {
        Of { info: self.info.clone(), live: self.live.clone(), from: from.into(), to: to.into(), weight: self.weight, shift: self.shift, told: false, only, level: 0, links: Default::default() }
    }
}

/// All languages that dictionaries name.
fn names(dicts: &[Of]) -> Vec<String> {
    dicts.iter().flat_map(|d| [&d.from, &d.to]).filter(|l| !l.is_empty()).cloned().collect::<BTreeSet<_>>().into_iter().collect()
}
/// What the words of the dictionaries of one language show, and those of parts of others (`more`).
fn known_of(names: &[String], dicts: &[Of], words: &[Vec<u64>], both: &[bool], more: &[(String, Vec<u64>)]) -> Known {
    let whole = dicts.iter().zip(words).zip(both).filter(|d| !d.1 && !d.0.0.from.is_empty() && d.0.0.only.is_none()).map(|((d, w), _)| (d.from.clone(), &w[..]));
    Known::new(names, &whole.chain(more.iter().map(|m| (m.0.clone(), &m.1[..]))).collect::<Vec<_>>())
}

impl Engine {
    /// Tells the languages of dictionaries that do not say them, and makes several of those that have several. With the
    /// knob `languages` all are looked at, to see how often it is right.
    pub(super) fn tell_languages(&self, dicts: &mut Vec<Of>, threads: usize) {
        let all = net::knob("languages", 0.0) > 0.0;
        // Those that say of each word what language it is of know the most.
        let sure = self.by_sections(dicts, PART);
        self.by_common_words(dicts, false, all, threads);
        let words: Vec<Vec<u64>> = each(threads, dicts.len(), |i| {
            let mut keys = Vec::new();
            if dicts[i].only.is_some() {
                return keys;
            }
            let read = dicts[i].live.words().walk(0, |_, e| {
                keys.extend(key(e.fold).filter(|k| k % PART == 0));
                true
            });
            if read.is_ok() { once(keys) } else { Vec::new() }
        });
        // What their articles say, but not of those that explain a language in itself.
        let said: Vec<Vec<u64>> = each(threads, dicts.len(), |i| {
            let mut keys = Vec::new();
            if dicts[i].only.is_none() && (all || dicts[i].from.is_empty() || dicts[i].from != dicts[i].to) {
                let _ = self.heard(&dicts[i], &[], &mut |text, _, note| keys.extend(note.filter(|_| text % PART == 0).map(|_| text)));
            }
            once(keys)
        });
        let least = net::knob("both", BOTH);
        let mut both: Vec<bool> = (0..dicts.len()).map(|i| {
            let differ = dicts[i].from != dicts[i].to || dicts[i].from.is_empty();
            differ && words[i].len() >= 20 && shared(&words[i], &said[i]) as f32 >= least * words[i].len() as f32
        }).collect();
        done(&format!("{} dictionaries have their own headwords among their translations", both.iter().filter(|b| **b).count()));
        self.names_of(dicts, &words, &said, &mut both, &sure, all, threads);
        // Others may know that too, where the articles do not show it. `guessed`: nothing but that tells what it translates to.
        let mut guessed = vec![false; dicts.len()];
        if least < 1.0 {
            let names = names(dicts);
            let known = known_of(&names, dicts, &words, &both, &sure);
            let second = each(threads, dicts.len(), |i| {
                let own = names.iter().position(|n| *n == dicts[i].from).filter(|_| !both[i] && words[i].len() >= 20)?;
                let votes = known.votes(&words[i], Some(own));
                let (l, n, _) = best(&votes, Some(own), 1)?;
                let least = if names[l] == dicts[i].to { SIDE } else { HOLDS[1] };
                let all = all_of(&votes) as f32;
                let two = n >= 20 && n as f32 >= least * all && (n + votes[own][1]) as f32 >= TWO * all;
                (two && (dicts[i].to.is_empty() || names[l] == dicts[i].to)).then_some(l)
            });
            let more = second.iter().flatten().count();
            for (i, l) in second.into_iter().enumerate().filter_map(|(i, l)| Some((i, l?))) {
                guessed[i] = dicts[i].to.is_empty();
                dicts[i].to.clone_from(&names[l]);
                both[i] = true;
            }
            done(&format!("{more} more have words that others know in both languages"));
        }

        // Those that go both ways become two.
        let two: Vec<usize> = (0..dicts.len()).filter(|i| both[*i] && !dicts[*i].from.is_empty() && !dicts[*i].to.is_empty() && dicts[*i].from != dicts[*i].to).collect();
        let langs: BTreeSet<&str> = two.iter().flat_map(|i| [&dicts[*i].from[..], &dicts[*i].to[..]]).collect();
        let known: HashMap<&str, Full> = langs.into_iter().map(|l| (l, self.known(&dicts[..], &both, l, threads))).collect();
        let some = threads.clamp(1, 3);
        let parted = each(some, two.len(), |j| self.parted(&dicts[two[j]], guessed[two[j]], &known, (threads / some).max(1)));
        drop(known);
        let mut more = sure;
        for (i, parts) in two.into_iter().zip(parted) {
            both[i] = false;
            let mut parts = parts.into_iter().flatten();
            let Some((one, keys)) = parts.next() else { continue };
            more.push((one.from.clone(), keys));
            dicts[i] = one;
            for (other, keys) in parts {
                more.push((other.from.clone(), keys));
                dicts.push(other);
            }
        }
        // Now more words are known.
        both.resize(dicts.len(), false);
        let (mut words, mut said) = (words, said);
        words.resize(dicts.len(), vec![]);
        said.resize(dicts.len(), vec![]);
        self.names_of(dicts, &words, &said, &mut both, &more, false, threads);
        self.many(dicts, &words, &both, &more, threads);
        self.by_common_words(dicts, true, all, threads);
        self.unnamed(dicts, threads);
    }
    /// What the commonest words of languages tell of those that do not say it, see [`common`]: of their headwords, or of their `articles`.
    fn by_common_words(&self, dicts: &mut [Of], articles: bool, all: bool, threads: usize) {
        let lang = |d: &Of| if articles { d.to.clone() } else { d.from.clone() };
        let open: Vec<usize> = (0..dicts.len()).filter(|i| all || lang(&dicts[*i]).is_empty()).collect();
        let told = each(threads, open.len(), |i| {
            let (live, words) = (&dicts[open[i]].live, dicts[open[i]].live.words());
            let some = |n: u32| {
                let n = n.min(words.count);
                (0..n).filter_map(move |k| words.get((k as u64 * words.count as u64 / n as u64) as u32).ok()?)
            };
            let has = |w: &str| words.some(w, 1).is_ok_and(|found| !found.is_empty());
            if !articles {
                let some: Vec<String> = some(LOOKED[0]).map(|e| e.word).collect();
                match common::of_heads(&some.iter().map(|w| &w[..]).collect::<Vec<_>>(), has) {
                    common::Heads::One(told) => return Some(told),
                    // Its articles tell only who reads it.
                    common::Heads::Many => return None,
                    common::Heads::Nothing => (),
                }
            }
            let dict = live.dict().ok()?;
            let texts: Vec<String> = some(LOOKED[1]).filter_map(|e| match dict.article(&e.word, e.loc) {
                Ok(Article::Html(html)) => Some(crate::text::plain(&html).chars().take(BEGINS).collect()),
                _ => None,
            }).collect();
            let texts: Vec<&str> = texts.iter().map(|t| &t[..]).collect();
            // "The" is no headword of WordNet, but the words that explain others are.
            common::of_texts(&texts).filter(|_| articles || common::part_of(&texts, has) >= EXPLAINS)
        });
        let [mut found, mut left, mut right, mut wrong] = [0; 4];
        for (i, told) in open.into_iter().zip(told) {
            let l = lang(&dicts[i]);
            match told {
                Some(t) if l.is_empty() => {
                    *(if articles { &mut dicts[i].to } else { &mut dicts[i].from }) = t.into();
                    found += 1;
                }
                Some(t) if l == t => right += 1,
                Some(t) => {
                    done(&format!("  {l}, but {t} by its words: {}", dicts[i].info.meta.name));
                    wrong += 1;
                }
                None => left += 1,
            }
        }
        let of = if articles { "articles" } else { "headwords" };
        done(&format!("languages of the {of} by common words: {found} are told, {left} stay open, of those that were known {right} are right and {wrong} wrong"));
    }
    /// A web needs no name of its language: what nobody can tell gets one of its own. Dictionaries that have many words in common share it.
    fn unnamed(&self, dicts: &mut [Of], threads: usize) {
        let open: Vec<usize> = (0..dicts.len()).filter(|i| dicts[*i].from.is_empty() && dicts[*i].live.words().count >= LEAST).collect();
        let words = each(threads, open.len(), |i| {
            let mut keys = Vec::new();
            let _ = dicts[open[i]].live.words().walk(0, |_, e| {
                keys.extend(key(e.fold).filter(|k| k % PART == 0));
                true
            });
            once(keys)
        });
        let mut by: Vec<usize> = (0..open.len()).collect();
        by.sort_by_key(|i| std::cmp::Reverse(words[*i].len()));
        let mut first: Vec<usize> = Vec::new();
        for i in by {
            let keys = &words[i];
            let like = first.iter().copied().find(|f| shared(keys, &words[*f]) as f32 >= SAME * keys.len() as f32);
            if like.is_none() {
                first.push(i);
            }
            dicts[open[i]].from = like.map_or_else(|| format!("{OWN}{}", dicts[open[i]].info.id), |f| dicts[open[f]].from.clone());
        }
        done(&format!("{} dictionaries of unknown languages have webs of their own", open.len()));
    }

    /// Puts down the languages that were not known, as long as some are found. `more`: words of parts of dictionaries.
    #[allow(clippy::too_many_arguments)]
    fn names_of(&self, dicts: &mut [Of], words: &[Vec<u64>], said: &[Vec<u64>], both: &mut [bool], more: &[(String, Vec<u64>)], all: bool, threads: usize) {
        let names = names(dicts);
        let number = |lang: &str| names.iter().position(|n| n == lang);
        let [mut found, mut right, mut wrong] = [0; 3];
        loop {
            let known = known_of(&names, dicts, words, both, more);
            // What others translate to, in languages that no dictionary explains.
            let mut spoken: Vec<Vec<u64>> = vec![vec![]; names.len()];
            if dicts.iter().any(|d| d.from.is_empty()) {
                for (d, said) in dicts.iter().zip(said).filter(|d| !d.0.to.is_empty()) {
                    number(&d.to).filter(|l| known.many[*l] == 0).into_iter().for_each(|l| spoken[l].extend(said));
                }
                spoken.iter_mut().for_each(|s| *s = once(std::mem::take(s)));
            }
            let told: Vec<Option<(usize, Option<usize>)>> = each(threads, dicts.len(), |i| {
                let (d, keys) = (&dicts[i], &words[i]);
                if keys.len() < 20 || !(all || d.from.is_empty()) {
                    return None;
                }
                let votes = known.votes(keys, number(&d.from).filter(|_| !both[i]));
                let (one, n, _) = best(&votes, None, 1).unwrap_or_default();
                if both[i] {
                    // The two that most of its words are of alone.
                    let (two, m, _) = best(&votes, Some(one), 1)?;
                    let told = m as f32 >= SIDE * all_of(&votes) as f32 && n >= 10;
                    return Some((one, Some(two))).filter(|_| told);
                }
                // Most of the words that are of one language alone are of this one. Encyclopedias have names, mostly of several words.
                let next = best(&votes, Some(one), 1).map_or(0, |b| b.1);
                let single = 5 * keys.len() * PART as usize >= 2 * d.live.words().count as usize;
                if n >= 20 && n >= 3 * next && single && votes[one][0] as f32 >= HEARD * keys.len() as f32 {
                    return Some((one, None));
                }
                // Half of its words are known, or it has half of all that are known of a language with few dictionaries.
                let (first, found, next) = best(&votes, None, 0).unwrap_or_default();
                let enough = found * 2 >= keys.len().max(1) || known.sizes.get(first).is_some_and(|s| *s >= SOME) && found * 2 >= known.sizes[first] && found >= 2 * next;
                if enough {
                    return Some((first, None));
                }
                let mut heard: Vec<(f32, usize)> = spoken.iter().map(|s| if s.len() < SOME { 0.0 } else { shared(keys, s) as f32 / s.len() as f32 }).zip(0..).collect();
                heard.sort_by(|a, b| b.0.total_cmp(&a.0));
                let sure = heard.first().is_some_and(|h| h.0 >= SPOKEN && heard.get(1).is_none_or(|n| n.0 * 2.0 < h.0));
                sure.then(|| (heard[0].1, None))
            });
            let before = found;
            for ((d, told), both) in dicts.iter_mut().zip(told).zip(&mut *both) {
                match told {
                    Some((one, two)) if d.from.is_empty() => {
                        let (one, two) = if two.is_some_and(|_| names[one] == d.to) { (two.unwrap(), Some(one)) } else { (one, two) };
                        d.from.clone_from(&names[one]);
                        if let Some(two) = two.filter(|_| d.to.is_empty()) {
                            d.to.clone_from(&names[two]);
                        }
                        found += 1;
                    }
                    Some((one, two)) => *(if names[one] == d.from || two.is_some_and(|t| names[t] == d.from) { &mut right } else { &mut wrong }) += 1,
                    // Only its own words in its own language.
                    None if d.from.is_empty() && *both => (*both, found) = (false, found + 1),
                    None => (),
                }
            }
            if found == before {
                break;
            }
            [right, wrong] = [0; 2];
        }
        let open = dicts.iter().filter(|d| d.from.is_empty()).count();
        done(&format!("languages of the words: {found} are told, {open} stay open, of those that were known {right} are right and {wrong} wrong"));
        let known = known_of(&names, dicts, words, both, more);
        let told = each(threads, dicts.len(), |i| {
            let d = &dicts[i];
            if !(all || d.to.is_empty()) {
                return None;
            }
            let (votes, own) = (known.votes(&said[i], None), number(&d.from));
            let other = best(&votes, own, 1).filter(|(_, n, next)| *n >= 10 && *n as f32 >= net::knob("lead", 2.0) * *next as f32);
            let Some(own) = own else { return other.map(|o| o.0) };
            // Many explain in the language of the headwords what they translate.
            let (least, all) = (if both[i] { 0.2 } else { SIDE }, all_of(&votes) as f32);
            other.filter(|o| o.1 as f32 >= least * all).map(|o| o.0).or_else(|| (both[i] || votes[own][1] >= 10 && votes[own][1] as f32 >= 0.5 * all).then_some(own))
        });
        let [mut found, mut right, mut wrong] = [0; 3];
        for ((d, told), both) in dicts.iter_mut().zip(told).zip(both) {
            match told {
                Some(l) if d.to.is_empty() => {
                    d.to.clone_from(&names[l]);
                    *both &= d.from != d.to;
                    found += 1;
                }
                Some(l) => *(if names[l] == d.to { &mut right } else { &mut wrong }) += 1,
                None => (),
            }
        }
        let open = dicts.iter().filter(|d| d.to.is_empty()).count();
        done(&format!("languages of the articles: {found} are told, {open} stay open, of those that were known {right} are right and {wrong} wrong"));
    }

    fn known(&self, dicts: &[Of], both: &[bool], lang: &str, threads: usize) -> Full {
        let own: Vec<&Of> = dicts.iter().zip(both).filter(|(d, both)| !**both && d.from == lang).map(|d| d.0).collect();
        let mut all = gather(share(threads, own.len(), 1, Vec::new, |out, i| {
            let mut keys = Vec::new();
            let _ = own[i].live.words().walk(0, |n, e| {
                keys.extend(key(e.fold).filter(|_| own[i].has(n)));
                true
            });
            out.extend(once(keys));
        }));
        all.sort_unstable();
        // The keys have 37 bits.
        Full { words: all.chunk_by(|a, b| a == b).map(|r| r[0] << 8 | r.len().min(255) as u64).collect(), many: own.len() }
    }

    /// The two halves of a dictionary that goes both ways, each with a part of the keys of its words, or the whole of it
    /// without them if it does not. `guess`: it does not say what it translates to.
    fn parted(&self, d: &Of, guess: bool, known: &HashMap<&str, Full>, threads: usize) -> Option<Vec<(Of, Vec<u64>)>> {
        let n = d.live.words().count as usize;
        let whole = |from: &str, to: &str| Some(vec![(d.part(from, if guess { "" } else { to }, None), vec![])]);
        if n > LARGE {
            return whole(&d.from, &d.to);
        }
        let (mut heads, mut keys, mut words) = (Heads::default(), Vec::with_capacity(n), Vec::with_capacity(n));
        d.live.words().walk(0, |i, e| {
            let fold = bare(e.fold);
            heads.push(fold);
            keys.push((text(Space::Said, fold), i));
            words.extend(key(e.fold).filter(|k| k % PART == 0).map(|k| (k, i)));
            true
        }).ok()?;
        let mut texts: Vec<(u64, u32)> = Vec::new();
        self.heard(d, &[], &mut |text, entry, note| texts.extend(note.filter(|_| (entry as usize) < n).map(|_| (text, entry))))?;
        let texts = once(texts);
        let mut by = keys.clone();
        by.sort_unstable();
        let [one, two] = [&d.from, &d.to].map(|l| &known[&l[..]]);
        // What others know of the word itself, and of what its article says.
        let (mut own, mut around, mut links) = (vec![0f32; n], vec![0f32; n], Vec::new());
        let (mut a, mut b) = (one.along(), two.along());
        by.iter().for_each(|(k, i)| own[*i as usize] = 2.0 * side(&mut a, &mut b, *k));
        let (mut a, mut b, mut rest) = (one.along(), two.along(), &by[..]);
        for (k, i) in &texts {
            around[*i as usize] -= side(&mut a, &mut b, *k);
            rest = &rest[rest.iter().position(|h| h.0 >= *k).unwrap_or(rest.len())..];
            links.extend(rest.iter().take_while(|h| h.0 == *k).take(4).filter(|h| keys[h.1 as usize].0 != keys[*i as usize].0).map(|h| (*i, h.1)));
        }
        drop((texts, by));
        let others = own.clone();
        own.iter_mut().zip(around).for_each(|(o, a)| *o += a.clamp(-2.0, 2.0));
        let z = sides(&heads, &own, &links, threads);
        let many = [1.0, -1.0].map(|s| z.iter().filter(|z| **z * s >= 1.0).count());
        let all = (many[0] + many[1]).max(1);
        // What others know of the words of a side must not speak against it, unless letters are very sure: of some languages others know
        // hardly anything.
        let votes = [1.0, -1.0].map(|s| z.iter().zip(&others).filter(|(z, _)| **z * s >= 1.0).map(|(_, o)| o * s).sum::<f32>());
        let apart = apart(&heads, &z);
        let least = |i: usize| (many[i] as f32) < SIDE * all as f32;
        let sure = |least: f32| apart.iter().all(|a| *a >= least);
        let against = |i: usize| -votes[i] / many[i].max(1) as f32;
        let two = !least(0) && !least(1) && sure(APART[0]) && [0, 1].iter().all(|i| against(*i) <= 0.0 || against(*i) < 0.1 && sure(APART[1]));
        // Where nobody else knows words of its language, all that others know is of the other one.
        let turned = least(0) && votes[1] > 0.0 && !one.words.is_empty() && !guess;
        done(&format!(
            "  both ways: {} | {n} entries, {} to {}: {:.3} and {:.3} of them, votes {:.0} and {:.0}, letters {:.2} and {:.2}, {} links, {}",
            d.info.meta.name, d.from, d.to, many[0] as f32 / n as f32, many[1] as f32 / n as f32, votes[0], votes[1], apart[0], apart[1], links.len(),
            if two { "two" } else if turned { "turned round" } else { "whole" }
        ));
        if !two {
            return if turned { whole(&d.to, &d.from) } else { whole(&d.from, &d.to) };
        }
        let half = |from: &str, to: &str, s: f32| {
            let mine = |i: usize| z[i] * s >= 1.0;
            (d.part(from, to, mask(n, (0..n).filter(|i| mine(*i)))), once(words.iter().filter(|w| mine(w.1 as usize)).map(|w| w.0).collect()))
        };
        Some(vec![half(&d.from, &d.to, 1.0), half(&d.to, &d.from, -1.0)])
    }

    /// Dictionaries of many languages speak for each of those of which they have enough, with the words that others know. So does one that names its
    /// language and has guests: a dictionary of Pali has an index of English words in the same list.
    fn many(&self, dicts: &mut Vec<Of>, words: &[Vec<u64>], both: &[bool], more: &[(String, Vec<u64>)], threads: usize) {
        let names = names(dicts);
        let known = known_of(&names, dicts, words, both, more);
        let usual = known.usual();
        let joins: Vec<(usize, Vec<usize>)> = (0..dicts.len()).filter(|i| dicts[*i].only.is_none()).map(|i| {
            let d = &dicts[i];
            let votes = names.iter().position(|n| *n == d.from).filter(|_| !d.told).map(|own| known.votes(&words[i], Some(own)));
            let least = HOLDS[!d.from.is_empty() as usize];
            let of = |l: &usize| match &votes {
                Some(votes) => votes[*l][1] >= SOME,
                None => {
                    let found = shared(&words[i], &usual[*l]);
                    usual[*l].len() >= SOME && found >= 20 && found as f32 >= least * usual[*l].len().min(words[i].len()) as f32
                }
            };
            (i, (0..names.len()).filter(|l| names[*l] != d.from).filter(of).collect())
        }).filter(|j: &(usize, Vec<usize>)| !j.1.is_empty()).collect();
        drop((usual, known));
        let langs: BTreeSet<usize> = joins.iter().flat_map(|j| j.1.iter().copied().chain(names.iter().position(|n| *n == dicts[j.0].from))).collect();
        let full: HashMap<usize, Full> = langs.into_iter().map(|l| (l, self.known(&dicts[..], both, &names[l], threads))).collect();
        let parts = each(threads.clamp(1, 3), joins.len(), |j| {
            let (i, of) = &joins[j];
            let (d, own) = (&dicts[*i], names.iter().position(|n| *n == dicts[*i].from));
            let n = d.live.words().count as usize;
            // The words that others know of each language, its own at the end.
            let all: Vec<usize> = of.iter().copied().chain(own).collect();
            let mut found = vec![vec![0u64; n.div_ceil(64)]; all.len()];
            let mut look = |some: &mut Vec<(u64, u32)>| {
                some.sort_unstable();
                for (l, found) in all.iter().zip(&mut found) {
                    // It is one of those of its own language itself.
                    let me = (Some(*l) == own) as usize;
                    let (least, mut known) = (me + (full[l].many - me >= MANY) as usize, full[l].along());
                    some.iter().filter(|k| known.count(k.0) > least).for_each(|(_, i)| found[*i as usize / 64] |= 1 << (i % 64));
                }
                some.clear();
            };
            let mut some = Vec::new();
            let _ = d.live.words().walk(0, |n, e| {
                some.extend(key(e.fold).map(|k| (k, n)));
                if some.len() >= AT_ONCE {
                    look(&mut some);
                }
                true
            });
            look(&mut some);
            drop(some);
            let mine = own.and_then(|_| found.pop());
            let all: Vec<Guests> = of.iter().zip(found).map(|(lang, words)| Guests { lang: *lang, words }).collect();
            // From the language of its articles it goes back.
            let part = |g: Guests| d.part(&names[g.lang], if names[g.lang] == d.to && !d.from.is_empty() { &d.from } else { &d.to }, Some(Arc::new(g.words)));
            let Some(mine) = mine else {
                // Encyclopedias have names of all sorts.
                let any: usize = (0..n.div_ceil(64)).map(|i| all.iter().fold(0, |a, g| a | g.words[i]).count_ones() as usize).sum();
                return if any < n / 10 { vec![d.part("", &d.to, None)] } else { all.into_iter().map(part).collect() };
            };
            let (guests, left) = guests(d, all, &mine, &names);
            if guests.is_empty() {
                return vec![d.part(&d.from, &d.to, None)];
            }
            let mut parts: Vec<Of> = guests.into_iter().map(part).collect();
            parts.push(d.part(&d.from, &d.to, Some(Arc::new(left))));
            parts
        });
        let gone: Vec<usize> = joins.iter().map(|j| j.0).collect();
        let mut i = 0;
        dicts.retain(|_| (gone.binary_search(&i).is_err(), i += 1).0);
        dicts.extend(parts.into_iter().flatten());
    }
}

/// Words of another language in the list of a dictionary: which entries others know for them.
struct Guests {
    lang: usize,
    words: Vec<u64>,
}
/// Which of them letters tell from the rest of the list, and the entries that stay with the language of the dictionary: those that are no guests or that
/// others know as its own (`mine`), and those that look as if they were of both.
fn guests(d: &Of, mut all: Vec<Guests>, mine: &[u64], names: &[String]) -> (Vec<Guests>, Vec<u64>) {
    let stays = |of: &[Guests]| mine.iter().enumerate().map(|(i, m)| !of.iter().fold(0, |a, g| a | g.words[i]) | m).collect::<Vec<u64>>();
    let count = |bits: &mut dyn Iterator<Item = u64>| bits.map(|b| b.count_ones() as usize).sum::<usize>();
    let left = stays(&all);
    // Some words of each of them, and some that stay.
    let last = all.len();
    let every: Vec<usize> = all.iter().map(|g| count(&mut g.words.iter().zip(&left).map(|(a, b)| a & !b))).chain([count(&mut left.iter().copied())]).map(|n| n / SAMPLE + 1).collect();
    let (mut some, mut seen) = (vec![Vec::new(); last + 1], vec![0; last + 1]);
    let _ = d.live.words().walk(0, |i, e| {
        let of = |k: &usize| if *k == last { forms::has(&left, i) } else { !forms::has(&left, i) && forms::has(&all[*k].words, i) };
        for k in (0..=last).filter(of) {
            seen[k] += 1;
            if seen[k] % every[k] == 0 {
                some[k].push(bare(e.fold).to_string());
            }
        }
        true
    });
    let beside = |of: &[usize]| {
        let (mut heads, mut z) = (Heads::default(), Vec::new());
        for (k, side) in of.iter().map(|k| (*k, -2.0)).chain([(last, 2.0)]) {
            some[k].iter().for_each(|w| heads.push(w));
            z.resize(heads.len(), side);
        }
        (heads, z)
    };
    let told: Vec<[f32; 2]> = (0..last).map(|k| {
        let (heads, z) = beside(&[k]);
        parted::apart(&heads, &z)
    }).collect();
    let sure = |k: &usize| d.told || told[*k].iter().zip(GUESTS).all(|(a, least)| *a >= least);
    let real: Vec<usize> = (0..last).filter(sure).collect();
    let list = (0..last).map(|k| format!("{}{} {} by {:.2} and {:.2}", if real.contains(&k) { "+" } else { "-" }, names[all[k].lang], count(&mut all[k].words.iter().copied()), told[k][0], told[k][1]));
    done(&format!("  many: {} | {} entries, {} to {}: {}", d.info.meta.name, d.live.words().count, d.from, d.to, list.collect::<Vec<_>>().join(", ")));
    let (heads, z) = beside(&real);
    let mut k = 0;
    all.retain(|_| (real.contains(&k), k += 1).0);
    let mut left = stays(&all);
    if let Some(looks) = Looks::new(&heads, &z).filter(|_| !all.is_empty()) {
        let _ = d.live.words().walk(0, |i, e| {
            if !forms::has(&left, i) && looks.of(bare(e.fold)) >= LEANS {
                left[i as usize / 64] |= 1 << (i % 64);
            }
            true
        });
    }
    (all, left)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "ban" is a word of both, though more dictionaries of the one have it; one of many may have "nguoi" by chance.
    #[test]
    fn words_of_one_language_alone() {
        let names = ["eng", "vie"].map(String::from);
        let [ban, nguoi, house, none] = [1u64, 2, 3, 4];
        let lists: [(&str, usize, &[u64]); 4] = [("eng", 4, &[ban, house]), ("eng", 6, &[house]), ("eng", 1, &[nguoi]), ("vie", 3, &[ban, nguoi])];
        let of: Vec<(String, &[u64])> = lists.iter().flat_map(|l| (0..l.1).map(|_| (l.0.to_string(), l.2))).collect();
        let known = Known::new(&names, &of);
        assert_eq!(known.votes(&[ban, nguoi, house, none], None), [[3, 1], [2, 1]]);
        assert_eq!(known.usual(), [vec![house], vec![nguoi]]);
        assert_eq!(best(&known.votes(&[house, nguoi, ban], Some(0)), None, 1), Some((1, 1, 1)));
        let (one, two) = (Full { words: vec![ban << 8 | 10, house << 8 | 10], many: 11 }, Full { words: vec![ban << 8 | 3, nguoi << 8 | 3], many: 3 });
        let (mut a, mut b) = (one.along(), two.along());
        assert_eq!([ban, nguoi, house, none].map(|k| side(&mut a, &mut b, k)), [0.0, -1.0, 1.0, 0.0]);
    }
}
