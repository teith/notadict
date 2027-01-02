//! For experiments: which words are only forms of others, as the dictionaries themselves show it. See docs/SHARED.md.
//!
//! Dictionaries that list all forms have nearly every "-st" of a German verb, and the others have none: whether
//! "fliegst" is there depends on the dictionary. Whether "Fliegerei" is there depends on the word. So a change of the
//! end that the same few dictionaries know of all words, and hardly anybody else of any, makes forms and no words.
//! Nothing here is about any language, and where no dictionary lists forms, nothing is found.

use super::{
    family::{common, mix, sum, Words},
    shared::{fill, first, gather, share, Table},
};
use std::{
    cmp::Reverse,
    collections::HashMap,
    sync::{
        atomic::{AtomicU16, Ordering::Relaxed},
        Mutex,
    },
};

pub const NONE: u32 = u32::MAX;
/// Letters that go, and letters that come instead.
const LEFT: usize = 5;
const RIGHT: usize = 6;
/// So many letters before them may belong to a rule: "-en" is a verb after "Arbeit", but only a form after "-ung".
const TAIL: usize = 3;
/// So many common words are asked for what else begins like them.
const COMMON: usize = 5000;
/// Pairs that a rule needs, and one that has letters before the change.
const PAIRS: usize = 30;
const PAIRS_TAIL: usize = 60;
/// The part of the words that has to be in one of the dictionaries, and how much more than by chance they may differ in
/// how many have them.
const FULL: f32 = 0.8;
const SPREAD: f32 = 1.5;
/// How many of the dictionaries without forms may have such a word, all together, for each fifteen of them. Letters before
/// a change can make one of many words into one of forms, but where it is not by far one of words these are there by luck.
const OTHERS: f32 = 0.1;
const FAR: f32 = 5.0;
/// Forms come in tables: where one is, these are too.
const TABLE: usize = 3;
const MATES: usize = 12;
const TOGETHER: f32 = 0.85;
const FILLED: f32 = 0.6;

/// A change of the end that makes forms.
#[derive(Clone, Debug)]
pub struct Rule {
    pub from: Vec<u16>,
    pub to: Vec<u16>,
    pairs: usize,
    /// In how many of the dictionaries without forms such a word may be.
    most: f32,
    /// Changes that the same words have.
    mates: Vec<(Vec<u16>, Vec<u16>)>,
}
#[cfg(test)]
impl Rule {
    pub fn new(from: &str, to: &str) -> Rule {
        Rule { from: from.encode_utf16().collect(), to: to.encode_utf16().collect(), pairs: 1, most: 0.5, mates: vec![] }
    }
}
pub struct Forms {
    /// For each word the one that it is a form of, or [`NONE`].
    pub of: Vec<u32>,
    /// Those with the most words behind them first.
    pub rules: Vec<Rule>,
    /// How many dictionaries list all forms.
    pub full: usize,
}

/// A change with some of the letters before it, and its number.
fn changes<'a>(a: &'a [u16], b: &'a [u16]) -> impl Iterator<Item = (u64, &'a [u16], &'a [u16])> {
    let n = common(a, b);
    (0..=TAIL).map_while(move |c| {
        let more = if c > 0 { TAIL } else { 0 };
        let fits = n >= c + 2 && a.len() + c - n <= LEFT && b.len() + c - n <= RIGHT + more;
        fits.then(|| (&a[n - c..], &b[n - c..])).map(|(x, y)| (change(x, y), x, y))
    })
}
fn change(from: &[u16], to: &[u16]) -> u64 {
    mix(sum(from) ^ mix(sum(to)).rotate_left(1))
}
/// The words that begin like this one and are not much longer.
fn like<'a>(words: &'a Words, a: &'a [u16]) -> impl Iterator<Item = u32> + 'a {
    let stem = &a[..a.len().saturating_sub(LEFT).max(3)];
    let from = first(0, words.len(), |i| words.get(i) < stem);
    (from..words.len()).take_while(|i| words.get(*i).starts_with(stem)).filter(move |i| words.get(*i).len() <= a.len() + RIGHT && words.get(*i) != a).map(|i| i as u32)
}
/// Whether a dictionary has a word, see [`sets`].
pub fn has(list: &[u64], w: u32) -> bool {
    list[w as usize / 64] >> (w % 64) & 1 == 1
}

/// How much more the words differ in how many dictionaries have them than if each had them by its own part of them,
/// and these parts. One word of twenty is not counted: some forms are words of their own.
fn spread(words: &mut [u32], count: &[u16], lists: &[Vec<u64>]) -> (f32, Vec<f32>) {
    words.sort_unstable_by_key(|w| (count[*w as usize], *w));
    let words = &words[..words.len() - words.len().div_ceil(20)];
    let n = words.len() as f32;
    let part: Vec<f32> = lists.iter().map(|l| words.iter().filter(|w| has(l, **w)).count() as f32 / n).collect();
    let mean = |f: &dyn Fn(f32) -> f32| words.iter().map(|w| f(count[*w as usize] as f32)).sum::<f32>() / n;
    let m = mean(&|k| k);
    let var = mean(&|k| (k - m) * (k - m));
    // Words that no dictionary has are not seen: with them each part would be smaller.
    let nowhere = (0..40).fold(0.0f32, |none, _| part.iter().map(|r| 1.0 - r * (1.0 - none)).product());
    let seen = 1.0 - nowhere;
    let (all, own) = part.iter().map(|r| r * seen).fold((0.0, 0.0), |(s, v), p| (s + p, v + p * (1.0 - p)));
    let chance = (own + all * all) / seen - (all / seen) * (all / seen);
    ((var + 0.05) / (chance.max(0.0) + 0.05), part)
}

/// `lists`: the words that each dictionary has, as bits. Copies of one another have to be one list.
pub fn find(words: &Words, lists: &[Vec<u64>], threads: usize) -> Option<Forms> {
    let n = words.len();
    if n == 0 {
        return None;
    }
    let count: Vec<u16> = fill(threads, n, |w| lists.iter().filter(|l| has(l, w as u32)).count() as u16);
    let mut most = count.clone();
    let (_, least, _) = most.select_nth_unstable_by(COMMON.min(n / 8), |a, b| b.cmp(a));
    let least = (*least).max(2);
    let asked: Vec<u32> = (0..n as u32).filter(|w| count[*w as usize] >= least && words.get(*w as usize).len() >= 3).collect();
    let asked: Vec<u32> = asked.iter().step_by(asked.len().div_ceil(2 * COMMON).max(1)).copied().collect();

    // Most changes are seen a few times, and all of them would take much memory.
    const ROOM: u32 = 22;
    let often: Vec<AtomicU16> = (0..1 << ROOM).map(|_| AtomicU16::new(0)).collect();
    share(threads, asked.len(), 16, || (), |_, i| {
        let a = words.get(asked[i] as usize);
        for b in like(words, a) {
            changes(a, words.get(b as usize)).for_each(|c| _ = often[(c.0 >> (64 - ROOM)) as usize].fetch_add(1, Relaxed));
        }
    });
    let mut pairs: Vec<(u64, u32, u32)> = gather(share(threads, asked.len(), 16, Vec::new, |out, i| {
        let a = words.get(asked[i] as usize);
        for b in like(words, a) {
            let some = changes(a, words.get(b as usize)).filter(|c| often[(c.0 >> (64 - ROOM)) as usize].load(Relaxed) >= PAIRS as u16);
            out.extend(some.map(|c| (c.0, i as u32, b)));
        }
    }));
    drop(often);
    pairs.sort_unstable();
    let runs: Vec<&[(u64, u32, u32)]> = pairs.chunk_by(|a, b| a.0 == b.0).filter(|r| r.len() >= PAIRS).collect();
    let looked: Vec<(f32, Vec<f32>)> = fill(threads, runs.len(), |i| spread(&mut runs[i].iter().map(|p| p.2).collect::<Vec<_>>(), &count, lists));
    let by_key: HashMap<u64, usize> = runs.iter().enumerate().map(|(i, r)| (r[0].0, i)).collect();
    struct Change<'a> {
        from: &'a [u16],
        to: &'a [u16],
        /// Its number without the letters before it.
        bare: u64,
        pairs: usize,
        part: &'a [f32],
        of: Vec<u64>,
    }
    let mut all: Vec<Change> = gather(share(threads, runs.len(), 4, Vec::new, |out, i| {
        let (run, (spread, part)) = (runs[i], &looked[i]);
        let (key, a, b) = run[0];
        let some: Vec<_> = changes(words.get(asked[a as usize] as usize), words.get(b as usize)).collect();
        let Some((_, from, to)) = some.iter().find(|c| c.0 == key).copied() else { return };
        let bare = some[0].0;
        // Of two directions the one that common words take: "fliegen" has more to tell of "fliegt" than the other way round.
        let one_way = by_key.get(&change(to, from)).is_none_or(|back| runs[*back].len() * 2 < run.len());
        let enough = run.len() >= if key == bare { PAIRS } else { PAIRS_TAIL };
        if enough && one_way && *spread < SPREAD && part.iter().any(|r| *r >= FULL) {
            let mut of = vec![0u64; asked.len().div_ceil(64)];
            run.iter().for_each(|p| of[p.1 as usize / 64] |= 1 << (p.1 % 64));
            out.push(Change { from, to, bare, pairs: run.len(), part, of });
        }
    }));
    all.sort_unstable_by(|a, b| b.pairs.cmp(&a.pairs).then_with(|| (a.from, a.to).cmp(&(b.from, b.to))));
    all.truncate(4000);

    let mates: Vec<Vec<usize>> = fill(threads, all.len(), |i| {
        let own = &all[i];
        let together = |c: &Change| c.of.iter().zip(&own.of).map(|(a, b)| (a & b).count_ones()).sum::<u32>() as f32 / own.pairs as f32;
        let mut some: Vec<(usize, f32)> = all.iter().enumerate().filter(|(j, c)| *j != i && c.pairs as f32 >= TOGETHER * own.pairs as f32).map(|(j, c)| (j, together(c))).filter(|c| c.1 >= TOGETHER).collect();
        some.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        // The same change with more letters before it is no other form.
        let mut seen = vec![own.bare];
        some.into_iter().map(|c| c.0).filter(|j| {
            let new = !seen.contains(&all[*j].bare);
            seen.push(all[*j].bare);
            new
        }).take(MATES).collect()
    });
    let table = |i: &usize| mates[*i].len() >= TABLE;
    let (in_tables, of_all) = (0..all.len()).fold((0, 0), |(t, a), i| (t + if table(&i) { all[i].pairs } else { 0 }, a + all[i].pairs));
    // Where only a few changes come in tables, they are words of a kind and no forms: English "-able", "-ably", "-ability".
    if in_tables == 0 || (in_tables as f32) < 0.4 * of_all as f32 {
        return None;
    }
    let full: Vec<bool> = (0..lists.len()).map(|l| {
        let part: f32 = (0..all.len()).filter(table).map(|i| all[i].part[l] * all[i].pairs as f32).sum();
        part >= 0.5 * in_tables as f32
    }).collect();
    let without = full.iter().filter(|f| !**f).count();
    let others = OTHERS * (without as f32 / 15.0).max(1.0);
    let in_others = |part: &[f32]| part.iter().zip(&full).filter(|x| !*x.1).map(|x| *x.0).sum::<f32>();
    let rules: Vec<Rule> = all.iter().zip(&mates).filter_map(|(c, mates)| {
        let best = c.part.iter().zip(&full).filter(|x| *x.1).map(|x| *x.0).fold(0.0, f32::max);
        let rest = in_others(c.part);
        let of_bare = by_key.get(&c.bare).map_or(0.0, |i| in_others(&looked[*i].1));
        let mates = if mates.len() >= TABLE { mates.iter().map(|m| (all[*m].from.to_vec(), all[*m].to.to_vec())).collect() } else { vec![] };
        let sure = best >= FULL && rest <= others && !(others..FAR * others).contains(&of_bare);
        sure.then(|| Rule { from: c.from.to_vec(), to: c.to.to_vec(), pairs: c.pairs, most: rest + rest.sqrt() + 0.5, mates })
    }).collect();

    let mut by_end: HashMap<u64, Vec<usize>> = HashMap::new();
    rules.iter().enumerate().for_each(|(i, r)| by_end.entry(sum(&r.to)).or_default().push(i));
    let longest = rules.iter().map(|r| r.to.len()).max().unwrap_or(0);
    let mut table = Table::new(n);
    (0..n).for_each(|i| table.put(sum(words.get(i)), i as u32));
    let there = |word: &[u16]| table.get(sum(word)).filter(|i| words.get(*i as usize) == word);
    let rest: Vec<u16> = fill(threads, n, |w| lists.iter().zip(&full).filter(|(l, f)| !**f && has(l, w as u32)).count() as u16);
    let of: Vec<u32> = fill(threads, n, |i| {
        let w = words.get(i);
        let mut best: Option<(usize, u32)> = None;
        for l in 0..=longest.min(w.len().saturating_sub(2)) {
            let (stem, end) = w.split_at(w.len() - l);
            for r in by_end.get(&sum(end)).into_iter().flatten().map(|r| &rules[*r]).filter(|r| r.to == end) {
                if best.is_some_and(|b| r.pairs <= b.0) || rest[i] as f32 > r.most || stem.len() + r.from.len() < 3 {
                    continue;
                }
                let base = [stem, &r.from[..]].concat();
                let Some(a) = there(&base).filter(|a| *a != i as u32 && count[*a as usize] >= count[i] && rest[*a as usize] >= rest[i]) else { continue };
                let filled = r.mates.iter().filter(|(from, to)| base.strip_suffix(&from[..]).is_some_and(|s| there(&[s, &to[..]].concat()).is_some())).count();
                if filled as f32 >= FILLED * r.mates.len() as f32 {
                    best = Some((r.pairs, a));
                }
            }
        }
        best.map_or(NONE, |b| b.1)
    });
    // What they lead to has to be a word and no form.
    let last = |mut w: u32| {
        for _ in 0..16 {
            match of[w as usize] {
                NONE => return w,
                next => w = next,
            }
        }
        NONE
    };
    let of = fill(threads, n, |i| if of[i] == NONE { NONE } else { last(i as u32) });
    Some(Forms { of, rules, full: full.iter().filter(|f| **f).count() })
}

/// The words of dictionaries as bits, those with nearly the same words as one.
pub fn sets(words: &Words, lists: &[Words], threads: usize) -> Vec<Vec<u64>> {
    let all: Vec<Mutex<Vec<u64>>> = lists.iter().map(|_| Mutex::default()).collect();
    share(threads, lists.len(), 1, || (), |_, i| {
        let (list, mut set) = (&lists[i], vec![0u64; words.len().div_ceil(64)]);
        let mut at = 0;
        for w in (0..list.len()).map(|j| list.get(j)) {
            while at < words.len() && words.get(at) < w {
                at += 1;
            }
            if at < words.len() && words.get(at) == w {
                set[at / 64] |= 1 << (at % 64);
            }
        }
        *all[i].lock().unwrap() = set;
    });
    let mut all: Vec<Vec<u64>> = all.into_iter().map(|s| s.into_inner().unwrap()).collect();
    let size = |s: &[u64]| s.iter().map(|b| b.count_ones()).sum::<u32>();
    all.sort_by_cached_key(|s| Reverse(size(s)));
    let mut out: Vec<Vec<u64>> = Vec::new();
    for s in all {
        let same = |o: &&mut Vec<u64>| {
            let (both, any) = o.iter().zip(&s).fold((0, 0), |(b, a), (x, y)| (b + (x & y).count_ones(), a + (x | y).count_ones()));
            both as f32 >= 0.8 * any.max(1) as f32
        };
        match out.iter_mut().find(same) {
            Some(o) => o.iter_mut().zip(&s).for_each(|(x, y)| *x |= y),
            None => out.push(s),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two dictionaries list all forms, three do not. Some words have a derived one too, and that is in any of them.
    #[test]
    fn forms_are_what_only_some_dictionaries_have_of_all_words() {
        let stems: Vec<String> = "bdfgklmnprst".chars().flat_map(|a| "aeiou".chars().map(move |b| format!("{a}{b}{}{a}el", if b < 'i' { 'm' } else { 'r' }))).collect();
        let mut lists: Vec<Vec<String>> = vec![vec![]; 5];
        for (i, stem) in stems.iter().enumerate() {
            for (j, list) in lists.iter_mut().enumerate() {
                list.push(stem.clone());
                if j < 2 {
                    list.extend(["s", "st", "te", "tet", "ten"].map(|e| format!("{stem}{e}")));
                }
                // Common words have it in all dictionaries, others in one or in none.
                if i % 5 >= j || i % 5 == 4 {
                    list.push(format!("{stem}ung"));
                }
            }
        }
        let all: Vec<Words> = lists.iter_mut().map(|l| {
            let mut l: Vec<Vec<u16>> = l.iter().map(|w| w.encode_utf16().collect()).collect();
            l.sort();
            let mut words = Words::default();
            l.iter().for_each(|w| _ = words.push(w));
            words
        }).collect();
        let words = super::super::shared::merge(&all);
        // Two that have nearly the same words are one.
        assert_eq!(super::sets(&words, &all[..2], 2).len(), 1);
        let sets: Vec<Vec<u64>> = all.iter().flat_map(|l| super::sets(&words, std::slice::from_ref(l), 1)).collect();
        let f = find(&words, &sets, 2).unwrap();
        assert_eq!(f.full, 2);
        for (i, of) in f.of.iter().enumerate() {
            let w = String::from_utf16_lossy(words.get(i));
            let main = (*of != NONE).then(|| String::from_utf16_lossy(words.get(*of as usize)));
            let form = ["s", "st", "te", "tet", "ten"].iter().any(|e| w.ends_with(e));
            assert_eq!(main.is_some(), form, "{w}");
            assert!(main.is_none_or(|m| m.ends_with("el") && w.starts_with(&m)), "{w}");
        }
        // Without them nothing is a form.
        assert!(find(&words, &sets[2..], 1).is_none());
    }
}
