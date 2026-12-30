//! Of which languages the dictionaries are. Some do not say it, some name one language and have two in one list, and some
//! have many. Their words tell it, as others know most of them. See docs/SHARED.md.

use super::*;
use crate::related::parted::{apart, sides, Heads};

/// To tell a language one word of so many is enough, and so many of them make a language known.
const PART: u64 = 16;
const SOME: usize = 100;
/// A dictionary that has so much of its headwords as translations in its own articles goes both ways.
const BOTH: f32 = 0.4;
/// Less than this part of its words is no side of its own.
const SIDE: f32 = 0.15;
/// So much of the words of each side the letters have to tell from those of the other.
const APART: f32 = 0.75;
/// Where a language has so many dictionaries a word is known if two have it.
const MANY: usize = 8;
/// A dictionary of many languages has at least this part of the usual words of one, or more if its own language is known.
const HOLDS: [f32; 2] = [0.1, 0.25];

/// What words others know: a key, the language, and how many dictionaries have it.
struct Known {
    words: Vec<(u64, u16, u16)>,
    /// How many dictionaries a language has, how many of them have to have a word, and how many such words there are.
    many: Vec<usize>,
    least: Vec<u16>,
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
        let least: Vec<u16> = many.iter().map(|n| 1 + (*n >= MANY) as u16).collect();
        let mut sizes = vec![0; names.len()];
        words.iter().filter(|w| w.2 >= least[w.1 as usize]).for_each(|w| sizes[w.1 as usize] += 1);
        Known { words, many, least, sizes }
    }
    /// How many of the words are known of each language, and how many of these of no other. `own`: what a dictionary has
    /// itself says nothing of it.
    fn votes(&self, keys: &[u64], own: Option<usize>) -> Vec<[usize; 2]> {
        let mut votes = vec![[0; 2]; self.sizes.len()];
        for k in keys {
            let from = self.words.partition_point(|x| x.0 < *k);
            let mut one = None;
            for (_, l, n) in self.words[from..].iter().take_while(|x| x.0 == *k) {
                let l = *l as usize;
                if *n >= self.least[l] + (own == Some(l)) as u16 {
                    votes[l][0] += 1;
                    one = if one.is_none() { Some(Some(l)) } else { Some(None) };
                }
            }
            if let Some(Some(l)) = one {
                votes[l][1] += 1;
            }
        }
        votes
    }
    /// The words of a language that three dictionaries have, or all where there are fewer.
    fn usual(&self, l: usize) -> impl Iterator<Item = u64> + '_ {
        let least = self.many[l].clamp(1, 3) as u16;
        self.words.iter().filter(move |w| w.1 as usize == l && w.2 >= least).map(|w| w.0)
    }
}
/// The one with the most votes, these, and those of the next one.
fn best(votes: &[[usize; 2]], but: Option<usize>, kind: usize) -> Option<(usize, usize, usize)> {
    let mut all: Vec<(usize, usize)> = votes.iter().enumerate().filter(|v| Some(v.0) != but).map(|(l, v)| (v[kind], l)).collect();
    all.sort_unstable_by(|a, b| b.cmp(a));
    let (n, l) = *all.first().filter(|b| b.0 > 0)?;
    Some((l, n, all.get(1).map_or(0, |b| b.0)))
}
/// Runs along a sorted list.
struct Along<'a>(&'a [u64]);
impl Along<'_> {
    fn has(&mut self, key: u64) -> bool {
        self.0 = &self.0[self.0.iter().position(|k| *k >= key).unwrap_or(self.0.len())..];
        self.0.first() == Some(&key)
    }
}
/// 1 if only the first one has it, -1 if only the second one has it.
fn side(one: &mut Along, two: &mut Along, key: u64) -> i32 {
    one.has(key) as i32 - two.has(key) as i32
}
/// The key of a headword as others know it.
fn key(fold: &str) -> Option<u64> {
    letters(bare(fold)).map(|_| text(Space::Said, bare(fold)))
}
fn mask(n: usize, of: impl Iterator<Item = usize>) -> Option<Arc<Vec<u64>>> {
    let mut bits = vec![0u64; n.div_ceil(64)];
    of.for_each(|i| bits[i / 64] |= 1 << (i % 64));
    Some(Arc::new(bits))
}
impl Of {
    /// Whether an entry is of the language that this one is taken for.
    pub(super) fn has(&self, entry: u32) -> bool {
        self.only.as_ref().is_none_or(|o| forms::has(o, entry))
    }
    /// The same dictionary, or the entries of it that are of one language.
    fn part(&self, from: &str, to: &str, only: Option<Arc<Vec<u64>>>) -> Of {
        Of { info: self.info.clone(), live: self.live.clone(), from: from.into(), to: to.into(), weight: self.weight, shift: self.shift, told: false, only }
    }
}

impl Engine {
    /// Tells the languages of dictionaries that do not say them, and makes several of those that have several. With the
    /// knob `languages` all are looked at, to see how often it is right.
    pub(super) fn tell_languages(&self, dicts: &mut Vec<Of>, threads: usize) {
        let all = net::knob("languages", 0.0) > 0.0;
        let words: Vec<Vec<u64>> = each(threads, dicts.len(), |i| {
            let mut keys = Vec::new();
            let read = dicts[i].live.words().walk(0, |_, e| {
                keys.extend(key(e.fold).filter(|k| k % PART == 0));
                true
            });
            if read.is_ok() { once(keys) } else { Vec::new() }
        });
        // What their articles say, but not of those that explain a language in itself.
        let said: Vec<Vec<u64>> = each(threads, dicts.len(), |i| {
            let mut keys = Vec::new();
            if all || dicts[i].from.is_empty() || dicts[i].from != dicts[i].to {
                let _ = self.heard(&dicts[i], &[], &mut |text, _, note| keys.extend(note.filter(|_| text % PART == 0).map(|_| text)));
            }
            once(keys)
        });
        let least = net::knob("both", BOTH);
        let mut both: Vec<bool> = (0..dicts.len()).map(|i| {
            let mut own = Along(&said[i]);
            let found = words[i].iter().filter(|k| own.has(**k)).count();
            words[i].len() >= 20 && found as f32 >= least * words[i].len() as f32 && (dicts[i].from != dicts[i].to || dicts[i].from.is_empty())
        }).collect();
        done(&format!("{} dictionaries have their own headwords among their translations", both.iter().filter(|b| **b).count()));
        self.names_of(dicts, &words, &said, &mut both, &[], all, threads);

        // Those that go both ways become two.
        let two: Vec<usize> = (0..dicts.len()).filter(|i| both[*i] && !dicts[*i].from.is_empty() && !dicts[*i].to.is_empty() && dicts[*i].from != dicts[*i].to).collect();
        let langs: BTreeSet<&str> = two.iter().flat_map(|i| [&dicts[*i].from[..], &dicts[*i].to[..]]).collect();
        let known: HashMap<&str, Vec<u64>> = langs.into_iter().map(|l| (l, self.known(&dicts[..], &both, l, threads))).collect();
        let some = threads.clamp(1, 3);
        let parted = each(some, two.len(), |j| self.part(&dicts[two[j]], &known, (threads / some).max(1)));
        drop(known);
        let mut more = Vec::new();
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
    }

    /// Puts down the languages that were not known, as long as some are found. `more`: words of parts of dictionaries.
    #[allow(clippy::too_many_arguments)]
    fn names_of(&self, dicts: &mut [Of], words: &[Vec<u64>], said: &[Vec<u64>], both: &mut [bool], more: &[(String, Vec<u64>)], all: bool, threads: usize) {
        let names: Vec<String> = dicts.iter().flat_map(|d| [&d.from, &d.to]).filter(|l| !l.is_empty()).cloned().collect::<BTreeSet<_>>().into_iter().collect();
        let of = |dicts: &[Of], both: &[bool]| {
            let whole = dicts.iter().zip(words).zip(both).filter(|d| !d.1 && !d.0.0.from.is_empty() && d.0.0.only.is_none()).map(|((d, w), _)| (d.from.clone(), &w[..]));
            Known::new(&names, &whole.chain(more.iter().map(|m| (m.0.clone(), &m.1[..]))).collect::<Vec<_>>())
        };
        let number = |lang: &str| names.iter().position(|n| n == lang);
        let [mut found, mut right, mut wrong] = [0; 3];
        loop {
            let known = of(&*dicts, &*both);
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
                    let told = m as f32 >= SIDE * votes.iter().map(|v| v[1]).sum::<usize>() as f32 && n >= 10;
                    return Some((one, Some(two))).filter(|_| told);
                }
                let (first, found, next) = best(&votes, None, 0)?;
                // Half of its words are known, or nearly so and they are of no other language, or it has half of all that are
                // known of a language with few dictionaries.
                let alone = one == first && votes[one][1] >= 3 * best(&votes, Some(one), 1).map_or(1, |b| b.1.max(1));
                let enough = found * 2 >= keys.len() || alone && found * 5 >= 2 * keys.len() || known.sizes[first] >= SOME && found * 2 >= known.sizes[first] && found >= 2 * next;
                enough.then_some((first, None))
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
        let known = of(&*dicts, &*both);
        let told = each(threads, dicts.len(), |i| {
            let d = &dicts[i];
            if !(all || d.to.is_empty()) {
                return None;
            }
            let votes = known.votes(&said[i], None);
            if let Some(own) = number(&d.from).filter(|_| both[i]) {
                let other = best(&votes, Some(own), 1).filter(|(_, n, next)| *n >= 10 && 10 * n >= 3 * votes[own][1] && 2 * n >= 3 * next);
                return Some(other.map_or(own, |o| o.0));
            }
            // Large lists have many words of other languages too, so a small lead is none.
            best(&votes, None, 0).filter(|(_, n, next)| *n >= 10 && *n as f32 >= net::knob("lead", 1.5) * *next as f32).map(|b| b.0)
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

    /// The keys of all words that are known of a language, in order.
    fn known(&self, dicts: &[Of], both: &[bool], lang: &str, threads: usize) -> Vec<u64> {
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
        let least = 1 + (own.len() >= MANY) as usize;
        all.chunk_by(|a, b| a == b).filter(|r| r.len() >= least).map(|r| r[0]).collect()
    }

    /// The two halves of a dictionary that goes both ways, each with a part of the keys of its words, or the whole of it
    /// without them if it does not.
    fn part(&self, d: &Of, known: &HashMap<&str, Vec<u64>>, threads: usize) -> Option<Vec<(Of, Vec<u64>)>> {
        let n = d.live.words().count as usize;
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
        let [one, two] = [&d.from, &d.to].map(|l| &known[&l[..]][..]);
        // What others know of the word itself, and of what its article says.
        let (mut own, mut around, mut links) = (vec![0f32; n], vec![0i32; n], Vec::new());
        let (mut a, mut b) = (Along(one), Along(two));
        by.iter().for_each(|(k, i)| own[*i as usize] = 2.0 * side(&mut a, &mut b, *k) as f32);
        let (mut a, mut b, mut rest) = (Along(one), Along(two), &by[..]);
        for (k, i) in &texts {
            around[*i as usize] -= side(&mut a, &mut b, *k);
            rest = &rest[rest.iter().position(|h| h.0 >= *k).unwrap_or(rest.len())..];
            links.extend(rest.iter().take_while(|h| h.0 == *k).take(4).filter(|h| keys[h.1 as usize].0 != keys[*i as usize].0).map(|h| (*i, h.1)));
        }
        drop((texts, by));
        let others = own.clone();
        own.iter_mut().zip(around).for_each(|(o, a)| *o += a.clamp(-2, 2) as f32);
        let z = sides(&heads, &own, &links, threads);
        let many = [1.0, -1.0].map(|s| z.iter().filter(|z| **z * s >= 1.0).count());
        let all = (many[0] + many[1]).max(1);
        // What others know of the words of a side must not speak against it.
        let votes = [1.0, -1.0].map(|s| z.iter().zip(&others).filter(|(z, _)| **z * s >= 1.0).map(|(_, o)| o * s).sum::<f32>());
        let apart = apart(&heads, &z);
        let least = |i: usize| (many[i] as f32) < SIDE * all as f32;
        let two = !least(0) && !least(1) && votes.iter().all(|v| *v >= 0.0) && apart.iter().all(|a| *a >= APART);
        let turned = least(0) && votes[1] > 0.0;
        done(&format!(
            "  both ways: {} | {n} entries, {} to {}: {:.3} and {:.3} of them, votes {} and {}, letters {:.2} and {:.2}, {} links, {}",
            d.info.meta.name, d.from, d.to, many[0] as f32 / n as f32, many[1] as f32 / n as f32, votes[0], votes[1], apart[0], apart[1], links.len(),
            if two { "two" } else if turned { "turned round" } else { "whole" }
        ));
        if !two {
            let (from, to) = if turned { (&d.to, &d.from) } else { (&d.from, &d.to) };
            return Some(vec![(d.part(from, to, None), vec![])]);
        }
        let half = |from: &str, to: &str, s: f32| {
            let mine = |i: usize| z[i] * s >= 1.0;
            (d.part(from, to, mask(n, (0..n).filter(|i| mine(*i)))), once(words.iter().filter(|w| mine(w.1 as usize)).map(|w| w.0).collect()))
        };
        Some(vec![half(&d.from, &d.to, 1.0), half(&d.to, &d.from, -1.0)])
    }

    /// Dictionaries of many languages speak for each of those of which they have enough, with the words that others know.
    fn many(&self, dicts: &mut Vec<Of>, words: &[Vec<u64>], both: &[bool], more: &[(String, Vec<u64>)], threads: usize) {
        let names: Vec<String> = dicts.iter().map(|d| &d.from).filter(|l| !l.is_empty()).cloned().collect::<BTreeSet<_>>().into_iter().collect();
        let whole = dicts.iter().zip(words).filter(|(d, _)| !d.from.is_empty() && d.only.is_none()).map(|(d, w)| (d.from.clone(), &w[..]));
        let known = Known::new(&names, &whole.chain(more.iter().map(|m| (m.0.clone(), &m.1[..]))).collect::<Vec<_>>());
        let usual: Vec<Vec<u64>> = (0..names.len()).map(|l| known.usual(l).collect()).collect();
        let joins: Vec<(usize, Vec<usize>)> = (0..dicts.len()).filter(|i| dicts[*i].told && dicts[*i].only.is_none()).map(|i| {
            let least = HOLDS[!dicts[i].from.is_empty() as usize];
            let of = |l: &usize| {
                let mut own = Along(&words[i]);
                let found = usual[*l].iter().filter(|k| own.has(**k)).count();
                names[*l] != dicts[i].from && usual[*l].len() >= SOME && found as f32 >= least * usual[*l].len() as f32
            };
            (i, (0..names.len()).filter(of).collect())
        }).filter(|j: &(usize, Vec<usize>)| !j.1.is_empty()).collect();
        let langs: BTreeSet<usize> = joins.iter().flat_map(|j| j.1.iter().copied().chain(names.iter().position(|n| *n == dicts[j.0].from))).collect();
        let full: HashMap<usize, Vec<u64>> = langs.into_iter().map(|l| (l, self.known(&dicts[..], both, &names[l], threads))).collect();
        let parts = each(threads.clamp(1, 3), joins.len(), |j| {
            let (i, of) = &joins[j];
            let (d, own) = (&dicts[*i], names.iter().position(|n| *n == dicts[*i].from));
            let mut keys = Vec::new();
            let _ = d.live.words().walk(0, |n, e| {
                keys.extend(key(e.fold).map(|k| (k, n)));
                true
            });
            keys.sort_unstable();
            let n = d.live.words().count as usize;
            let mut found: HashMap<usize, Vec<u32>> = HashMap::new();
            for l in of.iter().copied().chain(own) {
                let mut known = Along(&full[&l]);
                found.insert(l, keys.iter().filter(|k| known.has(k.0)).map(|k| k.1).collect());
            }
            done(&format!("  many: {} | {n} entries, {} to {}: {}", d.info.meta.name, d.from, d.to, of.iter().map(|l| format!("{} {}", names[*l], found[l].len())).collect::<Vec<_>>().join(", ")));
            let bits = |of: &[u32]| mask(n, of.iter().map(|i| *i as usize));
            let mut parts: Vec<Of> = of.iter().map(|l| d.part(&names[*l], &d.to, bits(&found[l]))).collect();
            // In its own language it keeps what no other one of them has.
            if let Some(own) = own {
                let mut left = vec![u64::MAX; n.div_ceil(64)];
                of.iter().flat_map(|l| &found[l]).for_each(|i| left[*i as usize / 64] &= !(1 << (i % 64)));
                found[&own].iter().for_each(|i| left[*i as usize / 64] |= 1 << (i % 64));
                parts.push(d.part(&names[own], &d.to, Some(Arc::new(left))));
            }
            parts
        });
        let gone: Vec<usize> = joins.iter().map(|j| j.0).collect();
        let mut i = 0;
        dicts.retain(|_| (gone.binary_search(&i).is_err(), i += 1).0);
        dicts.extend(parts.into_iter().flatten());
    }
}
