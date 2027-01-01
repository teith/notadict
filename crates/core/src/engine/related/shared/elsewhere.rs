//! When the webs of all languages are there, each is laid beside the others: what these say of two words decides which of them only look alike,
//! see [`crate::related::elsewhere`]. A web is looked at only once: what comes out of it is its own answer from then on.
//!
//! Which words translate which stands in the files of the dictionaries, as far as several articles of one say the same word. What a single one
//! says older versions of the app have left out, for it tells nothing of which articles go together. But "absorber" is most often said by one alone,
//! and just such words are the same in many languages. So those dictionaries are read once more that have enough words of which nothing is known.

use super::*;
use crate::related::{
    abroad::Letters,
    elsewhere::{come, Abroad, From, Joined, Kept, Look, Order, Own, Room, Translated, NUMBERS},
    shared::UNSEEN,
    web::{Blocks, BY_LANGUAGES},
};
use std::{collections::VecDeque, io::Write};

/// Numbers of words by the keys of their texts, in eight bytes for each word and some more to find them.
#[derive(Default)]
struct Index {
    at: Vec<u32>,
    all: Vec<u64>,
    shift: u32,
}
/// Bits of the number of a word and of its key.
const ID: u32 = 27;
const KEY: u32 = 64 - ID;
impl Index {
    /// `all`: keys as [`text`] makes them, and the words.
    fn new(all: impl Iterator<Item = (u64, u32)>) -> Index {
        let mut all: Vec<u64> = all.filter(|k| k.0 != 0).map(|(key, id)| key << ID | id as u64).collect();
        all.sort_unstable();
        // Keys are thrown all over the place, so some eight of them begin alike.
        let shift = KEY - (all.len() / 8).max(1).ilog2();
        let mut at = vec![0u32; (1 << (KEY - shift)) + 1];
        all.iter().for_each(|x| at[(x >> ID >> shift) as usize + 1] += 1);
        (1..at.len()).for_each(|i| at[i] += at[i - 1]);
        Index { at, all, shift }
    }
    fn get(&self, key: u64) -> Option<u32> {
        let i = (key >> self.shift) as usize;
        let some = &self.all[self.at[i] as usize..self.at[i + 1] as usize];
        some.iter().find(|x| **x >> ID == key).map(|x| (x & ((1 << ID) - 1)) as u32)
    }
}

/// Pairs of words, each once, though many dictionaries have them.
#[derive(Default)]
struct Met {
    all: Vec<u64>,
    new: Vec<u64>,
}
impl Met {
    /// So many wait at least until they are sorted in.
    const SOME: usize = 1 << 20;
    fn add(&mut self, pairs: Vec<u64>) {
        self.new.extend(pairs);
        if self.new.len() >= Self::SOME.max(self.all.len() / 2) {
            self.settle();
        }
    }
    fn settle(&mut self) {
        self.all.append(&mut self.new);
        self.all.sort_unstable();
        self.all.dedup();
        self.new = Vec::new();
    }
}

/// One of so many words is looked at to tell what there is to learn from a dictionary. It is read if at least this part of its entries are words
/// that no dictionary read so far translates into that language.
const ONE_OF: u32 = 16;
const WORTH: f64 = 0.02;
/// A dictionary whose file lacks the words that a single article says.
struct Silent {
    /// Its place in the list, and the language that it leads to.
    place: usize,
    to: usize,
    entries: usize,
    /// Those of its headwords, one of [`ONE_OF`], of which nobody has said anything in that language when they were last looked at.
    words: Vec<u32>,
    /// Which part of the entries that would be.
    worth: f64,
}
/// Words, one of [`ONE_OF`], and languages that something is known of them in.
#[derive(Default)]
struct Known(HashSet<u64>);
impl Known {
    fn add(&mut self, word: u32, lang: usize) {
        if word % ONE_OF == 0 {
            self.0.insert((word as u64) << 32 | lang as u64);
        }
    }
    fn pairs(&mut self, order: &Order, pairs: &[u64]) {
        for p in pairs {
            let (x, y) = ((p >> 32) as u32, *p as u32);
            if x % ONE_OF == 0 || y % ONE_OF == 0 {
                self.add(x, order.lang(y));
                self.add(y, order.lang(x));
            }
        }
    }
    /// The dictionary that is the next one to be read. What is known of the others becomes less while some are read, never more.
    fn next(&self, all: &mut Vec<Silent>) -> Option<Silent> {
        loop {
            let i = (0..all.len()).max_by(|a, b| all[*a].worth.total_cmp(&all[*b].worth))?;
            let s = &mut all[i];
            s.words.retain(|w| !self.0.contains(&((*w as u64) << 32 | s.to as u64)));
            let worth = s.words.len() as f64 * ONE_OF as f64 / s.entries.max(1) as f64;
            if worth < WORTH || s.words.len() < 4 {
                all.swap_remove(i);
            } else if worth >= s.worth {
                return Some(all.swap_remove(i));
            } else {
                s.worth = worth;
            }
        }
    }
}

/// Where the work is. Everything is done one language, or a few dictionaries, after another.
pub(super) struct Elsewhere {
    langs: Vec<String>,
    /// Those that are still to be looked at, and how many there were.
    left: VecDeque<usize>,
    all: usize,
    /// How many bytes the web of each language has.
    sizes: Vec<u64>,
    words: Vec<Index>,
    many: Vec<usize>,
    /// How many dictionaries have each of their words, and how many there are of the language, until it is known what the words come from.
    heard: Vec<(Vec<u8>, f32)>,
    /// Dictionaries that translate from one of them into another, by their places in the list, and how many there were.
    books: VecDeque<usize>,
    of: usize,
    met: Met,
    order: Option<Order>,
    silent: Vec<Silent>,
    known: Known,
    settled: bool,
    pairs: u64,
    /// The one that is being read, and how many entries were read and are still to be read at most.
    reading: Option<(Silent, Reading)>,
    read: usize,
    unread: usize,
    /// What the words of each language come from, and a bit for each word of all languages that others come from.
    from: Vec<Arc<Vec<From>>>,
    sources: Vec<u64>,
    said: Option<Translated>,
    spelled: usize,
    abroad: Abroad,
    webs: Vec<Kept>,
    now: Option<(usize, Arc<Web>, Own, Joined, Vec<Blocks>, usize)>,
}
/// So many blocks of rows are written in one step.
const BLOCKS: usize = 4096;
/// What the work takes at most, in bytes: for each word of all webs and for each pair of words that translate each other. Then while a web is looked at:
/// for each word of all, for each pair, and for each byte of this web. Measured with 287 dictionaries, see docs/SHARED.md.
const TAKES: [u64; 2] = [20, 32];
const ASKS: [u64; 3] = [10, 14, 3];
impl Elsewhere {
    /// How much of it is done.
    pub(super) fn part(&self) -> f64 {
        let of = |n: usize, all: usize| n as f64 / all.max(1) as f64;
        let n = self.langs.len();
        0.05 * of(self.words.len(), n)
            + 0.25 * of(self.of - self.books.len(), self.of)
            + if self.said.is_some() { 0.4 } else { 0.4 * of(self.read, self.read + self.unread + 1) }
            + 0.1 * of(self.abroad.languages(), n)
            + 0.2 * of(self.all - self.left.len() - self.now.is_some() as usize, self.all)
    }
    /// How much memory it takes, as far as that is known by now, and how much more than it has already.
    pub(super) fn takes(&self) -> [u64; 2] {
        let words = self.many.iter().sum::<usize>() as u64;
        let largest = self.left.iter().map(|i| self.sizes[*i]).max().unwrap_or(0);
        let from = self.from.iter().map(|f| std::mem::size_of_val(&f[..]) as u64).sum::<u64>();
        let asks = |pairs: u64| ASKS[0] * words + ASKS[1] * pairs + ASKS[2] * largest + from;
        if self.said.is_some() {
            let next = self.left.front().filter(|_| self.now.is_none()).map_or(0, |i| ASKS[2] * self.sizes[*i]);
            return [asks(self.pairs), next];
        }
        let pairs = (self.met.all.len() + self.met.new.len()) as u64;
        let all = TAKES[0] * words + TAKES[1] * pairs + from;
        [all.max(asks(pairs)), all - 8 * (words + pairs) - from]
    }
}
/// What the work needs from outside: the trees for a language, whether a piece of work may begin, and what is to be done with a new web.
pub(super) struct With<'a> {
    pub trees: &'a dyn Fn(&str) -> Option<&'a Trees>,
    pub begins: &'a dyn Fn(&str) -> Result<bool>,
    pub put: &'a dyn Fn(&str, &[u8]) -> Result<()>,
    pub threads: usize,
}

impl Engine {
    pub(super) fn web_file(&self, lang: &str) -> Option<Web> {
        Web::open(self.store.get(&steps::name_of(lang))?).ok()
    }
    /// The words that a single article of a dictionary says, if they were written down.
    pub(super) fn lone(&self, info: &Info) -> Option<ties::Part> {
        ties::Part::open(self.store.get(&Self::cache_name(info, LONE))?).ok()
    }
    /// The languages that have a web, and those of them that the others have not been asked about yet. Nothing if there is nothing to ask. A web that cannot be
    /// read is no reason to leave the others alone.
    pub(super) fn elsewhere_begin(&self, langs: Vec<String>, dicts: &[Of]) -> Option<Elsewhere> {
        let (langs, by): (Vec<String>, Vec<u32>) = langs.into_iter().filter_map(|l| self.web_file(&l).map(|w| (l, w.by))).unzip();
        let left: VecDeque<usize> = (0..langs.len()).filter(|i| by[*i] & BY_LANGUAGES == 0).collect();
        let place = |l: &String| langs.binary_search(l).is_ok();
        let books: VecDeque<usize> = (0..dicts.len()).filter(|i| dicts[*i].from != dicts[*i].to && place(&dicts[*i].from) && place(&dicts[*i].to)).collect();
        let sizes = langs.iter().map(|l| self.store.size(&steps::name_of(l))).collect();
        (!left.is_empty() && !books.is_empty()).then(|| Elsewhere {
            langs, all: left.len(), left, sizes, pairs: 0, words: vec![], many: vec![], heard: vec![], of: books.len(), books, met: Met::default(), order: None, silent: vec![], known: Known::default(), settled: false, reading: None, read: 0, unread: 0,
            from: vec![], sources: vec![], said: None, spelled: 0, abroad: Abroad::default(), webs: vec![], now: None,
        })
    }
    /// Which words of two webs a dictionary translates by one another, as places in the order: the lesser one above 32 bits. `lone`: only by the words
    /// that a single article says. Then some of its headwords of which it has said nothing, and whether there may be more to learn from its articles.
    fn translates(&self, d: &Of, order: &Order, [from, to]: [(&Index, usize); 2], lone: bool) -> (Vec<u64>, Vec<u32>, bool) {
        let (own, other) = (order.of(from.1).start, order.of(to.1).start);
        let mut ids = vec![NONE; d.live.words().count as usize];
        // What a file that cannot be read further has told so far is right.
        let _ = d.live.words().walk(0, |n, e| {
            if d.has(n) {
                ids[n as usize] = headword(&d.from, e.word, e.fold).and_then(|w| from.0.get(text(Space::Said, &spelled_as_key(&w)))).unwrap_or(NONE);
            }
            true
        });
        let mut pairs = Vec::new();
        let mut add = |key: u64, entry: u32, note: u16| {
            let Some(x) = ids.get(entry as usize).filter(|x| **x != NONE && unspelled(note).0 & 3 != WEAK) else { return };
            if let Some(y) = to.0.get(key) {
                let (x, y) = (own + x, other + y);
                pairs.push((x.min(y) as u64) << 32 | x.max(y) as u64);
            }
        };
        let alone = self.lone(&d.info);
        if !lone {
            self.heard(d, &[], &mut |key, entry, note| note.into_iter().for_each(|n| add(key, entry, n)));
        }
        let _ = alone.as_ref().map(|p| p.all(|key, entry, note| add(key >> 1, entry, note)));
        let known: HashSet<u32> = pairs.iter().flat_map(|p| [(p >> 32) as u32, *p as u32]).filter(|x| x % ONE_OF == 0).collect();
        let silent = ids.iter().filter(|x| **x != NONE).map(|x| own + x).filter(|x| x % ONE_OF == 0 && !known.contains(x)).collect();
        // A large one has several files, and these have all of it.
        let more = alone.is_none() && self.open_files(&d.info, &d.live).is_some_and(|o| !o.roots.habits.own && o.ties.as_ref().is_some_and(|t| t.len() == 1));
        (once(pairs), once(silent), more)
    }
    /// Reads on in a dictionary, and answers whether there is more of it. In the end there is a file of what single articles say.
    fn reads_on(&self, d: &Of, r: &mut Reading) -> Result<bool> {
        if let Some(leads) = &mut r.leads {
            if leads.learn(&d.live, &r.open.roots)? {
                return Ok(true);
            }
        }
        r.read(&d.live)?;
        if r.at < r.docs.len() {
            return Ok(true);
        }
        if r.turn < r.turns.len() {
            r.next_turn(&d.live)?;
            return Ok(true);
        }
        self.store.put(&Self::cache_name(&d.info, LONE), &r.part.lone())?;
        Ok(false)
    }
    /// Does the next piece and answers whether there was one.
    pub(super) fn elsewhere_on(&self, e: &mut Elsewhere, dicts: &[Of], with: &With) -> Result<bool> {
        let (gone, threads) = (|| bad("a web is gone"), with.threads);
        if e.words.len() < e.langs.len() {
            let Some((words, mains, heard)) = self.web_file(&e.langs[e.words.len()]).and_then(|w| Some((w.words(threads)?, w.mains(threads)?, (w.known(threads)?, w.size[0])))) else { return gone() };
            let key = |word: &str| text(Space::Said, word);
            let keys = net::keys(&words, key, threads);
            // How a word is written where files have other keys than the web has words.
            let more: Vec<(u64, u32)> = gather(share(threads, words.len(), 4096, Vec::new, |out, i| {
                let w = words.get(i);
                let plain = net::plain(w);
                let marked = net::is_marked(w, &plain).then(|| key(&String::from_utf16_lossy(w)));
                let sharp = plain.match_indices("ss").map(|(at, _)| key(&[&plain[..at], "ß", &plain[at + 2..]].concat())).collect::<Vec<_>>();
                out.extend(marked.into_iter().chain(sharp).chain(tied(&plain).map(|t| key(&t))).map(|k| (k, i as u32)));
            }));
            // A word that is written so itself goes before another one that may be.
            let mut own: Vec<u64> = more.iter().map(|m| m.0).collect();
            own.sort_unstable();
            let own: HashSet<u64> = keys.iter().filter(|k| own.binary_search(k).is_ok()).copied().collect();
            let more = more.into_iter().filter(|m| !own.contains(&m.0));
            // A form speaks for its word: only that has relatives.
            e.words.push(Index::new(keys.iter().copied().zip(0..).chain(more).map(|(k, w)| (k, mains[w as usize]))));
            e.many.push(words.len());
            e.heard.push(heard);
            if e.words.len() == e.langs.len() {
                done(&format!("{} words of {} languages", e.many.iter().sum::<usize>(), e.langs.len()));
            }
            return Ok(true);
        }
        let order = e.order.get_or_insert_with(|| Order::new(e.many.iter().copied()));
        let place = |l: &String| e.langs.binary_search(l).unwrap_or(0);
        let ends = |d: &Of| [&d.from, &d.to].map(|l| (&e.words[place(l)], place(l)));
        if !e.books.is_empty() {
            let some: Vec<usize> = e.books.drain(..threads.max(1).min(e.books.len())).collect();
            let said = each(threads, some.len(), |i| self.translates(&dicts[some[i]], order, ends(&dicts[some[i]]), false));
            for (i, (pairs, words, more)) in some.into_iter().zip(said) {
                e.met.add(pairs);
                let (to, entries) = (place(&dicts[i].to), dicts[i].live.words().count as usize);
                if more {
                    e.silent.push(Silent { place: i, to, entries, words, worth: f64::MAX });
                } else {
                    // It has been asked, and another one is not asked again for its sake.
                    words.iter().for_each(|w| e.known.add(*w, to));
                }
            }
            return Ok(true);
        }
        if e.said.is_none() {
            if e.from.len() < e.langs.len() {
                let lang = e.from.len();
                let Some(web) = self.web_file(&e.langs[lang]) else { return gone() };
                let Some(mut sources) = web.sources() else { return gone() };
                drop(web);
                if net::knob("from", 1.0) == 0.0 {
                    sources.clear();
                }
                let mut all: Vec<From> = gather(share(threads, sources.len(), 256, Vec::new, |out, i| {
                    let ((name, of), own) = (&sources[i], order.of(lang).start);
                    let key = text(Space::Said, name);
                    let others = e.words.iter().enumerate().filter(|x| x.0 != lang);
                    // With the part of the dictionaries that have it.
                    let there = others.filter_map(|(other, index)| {
                        let (z, (known, all)) = (index.get(key)?, &e.heard[other]);
                        Some((order.of(other).start + z, (known[z as usize] as f32 + 0.5) / (all + 1.0)))
                    });
                    for (z, share) in there {
                        out.extend(of.iter().filter_map(|(w, sure)| Some((own + w, z, come(*sure, share)?))));
                    }
                }));
                all.sort_unstable_by_key(|f| (f.0, f.1, std::cmp::Reverse(f.2)));
                all.dedup_by_key(|f| (f.0, f.1));
                all.shrink_to_fit();
                if !sources.is_empty() {
                    done(&format!("{}: words come from {} words of others, {} times from one that is known there", e.langs[lang], sources.len(), all.len()));
                }
                e.sources.resize(order.len().div_ceil(64), 0);
                all.iter().for_each(|f| e.sources[f.1 as usize / 64] |= 1 << (f.1 % 64));
                e.from.push(Arc::new(all));
                return Ok(true);
            }
            if let Some((s, reading)) = &mut e.reading {
                let d = &dicts[s.place];
                if matches!(self.reads_on(d, reading), Ok(true)) {
                    return Ok(true);
                }
                // One that cannot be read has said nothing.
                let pairs = self.translates(d, order, ends(d), true).0;
                e.known.pairs(order, &pairs);
                s.words.iter().for_each(|w| e.known.add(*w, s.to));
                done(&format!("{}: {} pairs of words that single articles say, {:.0} % of its {} entries were unknown", d.info.meta.name, pairs.len(), 100.0 * s.worth, s.entries));
                e.read += s.entries;
                e.met.add(pairs);
                e.reading = None;
                return Ok(true);
            }
            if !e.settled {
                e.settled = true;
                e.met.settle();
                done(&format!("{} pairs of words are translations of one another", e.met.all.len()));
                e.known.pairs(order, &e.met.all);
            }
            let next = e.known.next(&mut e.silent);
            e.unread = e.silent.iter().map(|s| s.entries).sum();
            if let Some(s) = next {
                let d = &dicts[s.place];
                if (with.begins)(&Self::cache_name(&d.info, LONE))? {
                    e.reading = self.open_files(&d.info, &d.live).and_then(|open| Reading::new(&d.live, open).ok()).map(|r| (s, r));
                }
                return Ok(true);
            }
            e.met.settle();
            done(&format!("{} pairs of words are translations of one another, {} entries were read", e.met.all.len(), e.read));
            (e.known, e.words, e.heard) = (Known::default(), vec![], vec![]);
            e.words.resize_with(e.langs.len(), Index::default);
            (with.begins)("words of all languages")?;
            e.pairs = e.met.all.len() as u64;
            e.said = Some(Translated::new(order.len(), &std::mem::take(&mut e.met).all));
            return Ok(true);
        }
        let Some(said) = &mut e.said else { return Ok(false) };
        if e.spelled < e.langs.len() {
            let Some(words) = self.web_file(&e.langs[e.spelled]).and_then(|w| w.words(threads)) else { return gone() };
            let (from, table) = (order.of(e.spelled).start, Letters::own());
            said.spell(&fill(threads, words.len(), |i| if said.has(from + i as u32) { table.word(&net::plain(words.get(i))) } else { None }));
            e.spelled += 1;
            return Ok(true);
        }
        if e.abroad.languages() < e.langs.len() {
            let lang = e.abroad.languages();
            e.abroad.add(said.relatives(order, lang, &e.from[lang], threads));
            return Ok(true);
        }
        if e.webs.len() < e.langs.len() {
            let i = e.webs.len();
            if i == 0 {
                done(&format!("{} relatives in other languages", e.abroad.len()));
                *said = Translated::new(0, &[]);
            }
            let from = order.of(i).start;
            let named = |w: u32| e.sources[w as usize / 64] >> (w % 64) & 1 > 0;
            let Some(kept) = self.web_file(&e.langs[i]).and_then(|w| Kept::read(&w, threads, net::AKIN, |w| e.abroad.has(from + w) || named(from + w))) else { return gone() };
            e.webs.push(kept);
            if e.webs.len() == e.langs.len() {
                done(&format!("{} pairs of akin words that have relatives in other languages", e.webs.iter().map(Kept::len).sum::<usize>()));
            }
            return Ok(true);
        }
        let Some((lang, web, own, more, rows, at)) = &mut e.now else {
            let Some(lang) = e.left.pop_front() else { return Ok(false) };
            let name = &e.langs[lang];
            if (with.trees)(name).is_some() && (with.begins)(&format!("{name} beside others"))? {
                let Some(web) = self.web_file(name) else { return gone() };
                let Some(own) = Own::read(&web, threads) else { return gone() };
                let more = Joined::new(e.from[lang].clone(), lang, order, &e.webs, threads);
                e.now = Some((lang, Arc::new(web), own, more, vec![], 0));
            }
            return Ok(true);
        };
        let name = &e.langs[*lang];
        let Some(trees) = (with.trees)(name) else { return Ok(true) };
        let look = Look { order, abroad: &e.abroad, webs: &e.webs, lang: *lang, own };
        let some = *at..(*at + BLOCKS).min(web.blocks());
        *at = some.end;
        let Some(new) = web.again(some, threads, false, |w, out| more.of(w, out), Room::default, |room, w, c, p, hints| {
            Some(look.numbers(w, c, p, hints.said(), room).map_or(p, |x| 1.0 / (1.0 + (-x[0] - trees.odds(&x)).exp())))
        }) else { return gone() };
        rows.push(new);
        if *at == web.blocks() {
            // The new web takes as much room as all the rest.
            let (web, rows) = (web.clone(), std::mem::take(rows));
            e.now = None;
            (with.put)(name, &web.with(rows, BY_LANGUAGES)?)?;
            done(&format!("{name}: other languages are asked"));
        }
        Ok(true)
    }

    /// For research/shared/elsewhere: what other languages say of the words of the webs in the cache. `asked`: lines of a language and a word, of whose rows
    /// `out`.tsv gets the pairs and `out`.x the numbers, or how many words of each language there shall be, out of those that have relatives elsewhere;
    /// `trees`: lines of a language and a file, by which its web is written into the folder `to`. There may be several of all these, with commas between
    /// them.
    pub(in crate::engine) fn elsewhere(&self, args: &Value) -> Result<Value> {
        let threads = args["threads"].as_u64().unwrap_or(4) as usize;
        let mut dicts: Vec<Of> = self.active().into_iter().filter(|(info, _)| info.words < MOST && self.complete(info)).map(|(info, live)| Of::new(info, live)).collect();
        self.tell_languages(&mut dicts, threads);
        let langs = self.notes().made();
        let some = |name: &str| args[name].as_str().into_iter().flat_map(|s| s.split(',')).collect::<Vec<_>>();
        let Some(mut e) = self.elsewhere_begin(langs, &dicts) else { return bad("there is nothing to ask") };
        let left = std::mem::take(&mut e.left);
        while self.elsewhere_on(&mut e, &dicts, &With { trees: &|_| None, begins: &|_| Ok(true), put: &|_, _| Ok(()), threads })? {}
        for (asked, out) in some("asked").into_iter().zip(some("out")) {
            let some: Option<usize> = asked.parse().ok();
            let asked = if some.is_some() { String::new() } else { std::fs::read_to_string(asked)? };
            let (mut names, mut numbers) = (std::io::BufWriter::new(std::fs::File::create(format!("{out}.tsv"))?), std::io::BufWriter::new(std::fs::File::create(format!("{out}.x"))?));
            let mut of: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
            asked.lines().filter_map(|l| l.split_once('\t')).for_each(|(l, w)| of.entry(l).or_default().push(w.split('\t').next().unwrap_or_default()));
            let least = args["least"].as_f64().unwrap_or(0.0) as f32;
            for (i, lang) in e.langs.iter().enumerate() {
                let Some((web, order)) = self.web_file(lang).zip(e.order.as_ref()) else { continue };
                let asked: Vec<u32> = match some {
                    None => of.get(&lang[..]).into_iter().flatten().filter_map(|w| web.number(w)).collect(),
                    Some(n) => {
                        let all: Vec<u32> = (0..web.len() as u32).filter(|w| e.abroad.has(order.of(i).start + w)).collect();
                        (0..n.min(all.len())).map(|k| all[k * all.len() / n.min(all.len())]).collect()
                    }
                };
                let Some(own) = Own::read(&web, threads).filter(|_| !asked.is_empty()) else { continue };
                let look = Look { order, abroad: &e.abroad, webs: &e.webs, lang: i, own: &own };
                let more = Joined::new(e.from[i].clone(), i, order, &e.webs, threads);
                let parts = each(threads, asked.len(), |k| {
                    let (mut names, mut numbers, mut room) = (String::new(), Vec::new(), Room::default());
                    let (w, word) = (asked[k], web.word(asked[k]).unwrap_or_default());
                    let mut kin = web.kin_said(w).unwrap_or_default();
                    let mut new = Vec::new();
                    more.of(w, &mut new);
                    new.retain(|c| kin.binary_search_by_key(c, |k| k.0).is_err());
                    kin.extend(new.into_iter().map(|c| (c, UNSEEN, [0.0; 2])));
                    for (c, p, said) in kin.into_iter().filter(|r| r.1 >= least) {
                        let _ = writeln!(names, "{lang}\t{word}\t{}\t{p:.4}", web.word(c).unwrap_or_default());
                        let mut x = look.numbers(w, c, p, said, &mut room).unwrap_or([-1.0; NUMBERS]);
                        x[0] = (p / (1.0 - p)).ln();
                        x.iter().for_each(|x| numbers.extend(x.to_le_bytes()));
                    }
                    (names, numbers)
                });
                for (n, x) in parts {
                    names.write_all(n.as_bytes())?;
                    numbers.write_all(&x)?;
                }
            }
        }
        for (files, to) in some("trees").into_iter().zip(some("to")) {
            let mut trees: HashMap<String, Trees> = HashMap::new();
            for (lang, file) in std::fs::read_to_string(files)?.lines().filter_map(|l| l.split_once('\t')) {
                let Some(t) = Trees::read(&std::fs::read_to_string(file)?) else { return bad("no trees") };
                trees.insert(lang.into(), t);
            }
            e.left = left.iter().copied().filter(|i| trees.contains_key(&e.langs[*i])).collect();
            let put = |lang: &str, file: &[u8]| Ok(std::fs::write(Path::new(to).join(steps::name_of(lang)), file)?);
            while self.elsewhere_on(&mut e, &dicts, &With { trees: &|lang| trees.get(lang), begins: &|_| Ok(true), put: &put, threads })? {}
        }
        Ok(json!({ "languages": e.langs.len(), "abroad": e.abroad.len(), "kept": e.webs.iter().map(|w| w.len()).sum::<usize>(), "read": e.read }))
    }
}
/// What a word looks like to those who tie letters, or do not: cælum and caelum.
fn tied(plain: &str) -> Option<String> {
    let other = if plain.contains(['æ', 'œ']) { plain.replace('æ', "ae").replace('œ', "oe") } else { plain.replace("ae", "æ").replace("oe", "œ") };
    (other != plain).then_some(other)
}
/// A headword as the keys of the web's words have it: where one sign stands for three letters, once.
fn spelled_as_key(word: &[u16]) -> String {
    let plain = net::plain(word);
    if net::is_marked(word, &plain) { String::from_utf16_lossy(word) } else { plain }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_may_be_tied() {
        let of = ["cælum", "caelum", "œdema", "praecoepi", "mare"].map(tied);
        assert_eq!(of, [Some("caelum"), Some("cælum"), Some("oedema"), Some("præcœpi"), None].map(|t| t.map(String::from)));
    }
}
