//! Words that belong together with a word: what its article and other articles say of
//! them, words of one root, phrases. All of it in one dictionary, where every word shown
//! has an article.
//!
//! What the article itself says is there at once. The rest needs two files, made in steps:
//! `kin` from the list of headwords, `ties` from all articles. They are made for a dictionary
//! that somebody looks at, and after the index of words for the others, one by one.

use super::*;
use crate::crew::cores;
use crate::fold::{is_word, marks};
use crate::related::{
    self as rel,
    family::{self, letters, Headwords, Learner, Words, SHORT},
    roots::{self, Filter, Habits, Mains, Roots},
    says::{self, Says},
    ties::{self, Space},
    Custom, Facts, Kind, Manner, Pos,
};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

mod shared;

pub(super) use shared::Verdict;

/// For experiments: what is known of each pair of words that is looked at, as lines of a table.
pub(super) static SAID: Mutex<Option<Vec<String>>> = Mutex::new(None);

/// Headwords, and bytes of articles, that one call goes through.
const LIST: u32 = 100_000;
const STEP: usize = 1 << 20;
/// Entries that a file of ties can tell apart.
const MOST: u32 = 1 << 24;
/// Entries whose places are kept in memory together.
const TURN: u32 = 1_500_000;
/// No dictionary has so many single words, but lists of all forms do.
const SINGLE: usize = 2_000_000;
/// Headwords of one article. When there are more, they are not words close to each other.
const CARD: usize = 40;
/// Words of one kind. Nobody reads more of them.
const SHOWN: usize = 300;

/// A translation that more words have says little about any of them.
const COMMON: usize = 120;
/// Notes from this one on tell of definitions of one word: what part of speech the word
/// explained is, and what is around the definition. Kinds of relations are below.
const NEAR: u8 = 12;
/// The note of an article that only leads to another one.
const FORM: u8 = 31;

/// So many bytes of open dictionaries are kept for the next question, and always the last one.
const KEPT: usize = 24 << 20;

/// Longest article that is read, in bytes: some encyclopedias have books in them.
const LONG: usize = 400_000;

#[derive(Default)]
pub(super) struct State {
    /// Work that is under way, the one asked for last at the end. Two at most: each takes
    /// some memory, but going to another dictionary and back should not begin it anew.
    jobs: Mutex<Vec<Job>>,
    /// Dictionaries that were asked, the last one at the end, and how many times any was closed.
    open: Mutex<(Vec<(String, Arc<Open>)>, usize)>,
    /// Those that could not be read while nobody looked. After the next start they get another try.
    failed: Mutex<HashSet<String>>,
    /// What all of them know together.
    web: shared::State,
}

/// The Hunspell file for a list, and whether the list is full of forms by it.
#[derive(Clone)]
struct Spelled {
    speller: Arc<Speller>,
    full: bool,
}

struct Open {
    roots: Roots,
    ties: Option<Vec<ties::Part>>,
    /// Where the list has small letters only: how the article of each entry writes it. See
    /// [`capitals`].
    large: Vec<u8>,
    /// Main headwords, as far as the dictionary tells them from others.
    count: usize,
    /// The Hunspell files there were, and which of them knows the words of the list.
    speller: Mutex<Option<(Vec<String>, Option<Spelled>)>>,
}
impl Open {
    /// In bytes, about.
    fn memory(&self) -> usize {
        self.roots.memory() + self.large.len()
    }
    /// Whether the list is full of forms of words.
    fn forms(&self) -> bool {
        self.count * 3 <= self.roots.entries as usize * 2
    }
    /// Whether the file itself keeps headwords apart from their forms.
    fn told(&self) -> bool {
        self.roots.mains.told() && !self.roots.habits.leads
    }
}

struct Job {
    info: Info,
    /// Opened for this work alone, unless it was open: of a hundred dictionaries that are read
    /// one after another none has to stay in memory.
    live: Arc<Live>,
    stage: Stage,
}
enum Stage {
    /// `marks`: main headwords, when the dictionary tells which they are. When only its
    /// articles do, the list is gone through once more after them.
    List { at: u32, words: Words, filter: Filter, marks: Option<Vec<u64>>, mains: Mains, read: Option<Read> },
    Learn { learner: Box<Learner>, filter: Filter, mains: Mains, read: Option<Read> },
    Read(Reading),
}
type Place = (u64, u64);
/// How the name of the file ends that has the words which a single article of a dictionary says. The files of older versions lack them, and
/// they are read once more when somebody asks for them, see `elsewhere`.
const LONE: &str = "lone";

/// The reading of all articles.
struct Reading {
    open: Arc<Open>,
    /// Each turn takes the articles from one of these places on.
    turns: Vec<u64>,
    /// How many of them began.
    turn: usize,
    /// Places of the articles of a turn with the entries that lead there, in the order of the file.
    docs: Vec<(Place, u32)>,
    at: usize,
    part: ties::Builder,
    /// How many files are made.
    parts: usize,
    leads: Option<Leads>,
    /// See [`Open`], for a list with small letters only.
    large: Vec<u8>,
    /// Whether something was read that is not kept in a file yet.
    fresh: bool,
}

/// What some articles have told.
#[derive(Default)]
struct Told {
    notes: ties::Notes,
    /// See [`Open`], with the number of the entry.
    large: Vec<(u32, u8)>,
    /// Headwords that only lead to others.
    leads: Vec<u32>,
}

/// Does the same on several threads at once. One core is left for the reader.
fn together<R: Send>(f: impl Fn() -> R + Sync) -> Vec<R> {
    let many = cores().saturating_sub(1).clamp(1, 4);
    std::thread::scope(|s| {
        let others: Vec<_> = (1..many).map(|_| s.spawn(&f)).collect();
        let mut all = vec![f()];
        all.extend(others.into_iter().map(|t| t.join().unwrap()));
        all
    })
}

/// What the articles have told before the list is gone through once more: how many files of
/// ties there are, and what pages of forms look like.
struct Read {
    parts: usize,
    forms: Forms,
}

/// For a dictionary where many headwords only lead to others.
struct Leads {
    /// Headwords without those.
    mains: Mains,
    forms: Forms,
    /// Short pages with links, from which the forms are learned before all is read.
    pages: Vec<(String, Page)>,
    spots: Spots,
}
impl Leads {
    fn new(count: u32) -> Self {
        Leads { mains: Mains::all(count), forms: Forms::default(), pages: vec![], spots: Spots::new(count, 40, 25) }
    }

    /// Goes on learning and answers whether it did. The few articles that told that the
    /// dictionary has such pages do not have all kinds of them.
    fn learn(&mut self, live: &Live, roots: &Roots) -> Result<bool> {
        // Each of them may have to be unpacked by itself.
        const TOGETHER: u32 = 4;
        let from = self.spots.at;
        let mut read = 0;
        while read < STEP && self.spots.at < from + TOGETHER {
            let Some(docs) = self.spots.next(live, &roots.mains)? else { break };
            for e in docs {
                if let Ok(Article::Html(html)) = live.dict().and_then(|d| d.article(&e.word, e.loc)) {
                    read += html.len();
                    let facts = rel::read_with_words(short(&html), &e.word, roots.habits.custom(), LONGEST, &mut |w| roots.filter.maybe(&fold(w)));
                    self.pages.extend(Page::of(&e.word, &facts).map(|p| (e.fold, p)));
                }
            }
        }
        if self.spots.at == from {
            return Ok(false);
        }
        if self.spots.at == self.spots.runs {
            self.forms = Forms::learn(&std::mem::take(&mut self.pages));
        }
        Ok(true)
    }
}

impl Reading {
    /// Places of millions of entries take too much memory to be there all at once.
    fn new(live: &Live, open: Arc<Open>) -> Result<Reading> {
        const SOME: u32 = 64;
        let habits = &open.roots.habits;
        let many = live.words().count.div_ceil(TURN).max(1);
        let mut turns = vec![0];
        if many > 1 {
            let mut some = Vec::new();
            for i in 0..many * SOME {
                some.extend(live.words().get(live.words().count / (many * SOME) * i)?.map(|e| e.loc.0));
            }
            some.sort_unstable();
            turns.extend((1..many).filter_map(|i| some.get((i * SOME) as usize)));
            turns.dedup();
        }
        let leads = habits.leads.then(|| Leads::new(live.words().count));
        let large = if habits.small { vec![0; live.words().count as usize] } else { vec![] };
        Ok(Reading { open, turns, turn: 0, docs: vec![], at: 0, part: Default::default(), parts: 0, leads, large, fresh: false })
    }

    /// Goes to the beginning of the next turn.
    fn next_turn(&mut self, live: &Live) -> Result<()> {
        let (from, to) = (self.turns[self.turn], self.turns.get(self.turn + 1));
        self.docs.clear();
        live.words().places(|n, loc| {
            if loc.0 >= from && to.is_none_or(|to| loc.0 < *to) {
                self.docs.push((loc, n));
            }
        })?;
        self.docs.sort_unstable();
        self.at = 0;
        self.turn += 1;
        Ok(())
    }

    /// Reads the next articles, on several threads where there are any.
    fn read(&mut self, live: &Live) -> Result<()> {
        let (next, read) = (Mutex::new(self.at), AtomicUsize::new(0));
        let take = || {
            let mut next = next.lock().unwrap();
            let card = &self.docs[*next..];
            // Several headwords may lead to one article.
            let all = card.iter().take_while(|d| d.0 == card[0].0).count();
            *next += all;
            Some(&card[..all]).filter(|c| !c.is_empty())
        };
        let all = together(|| {
            let mut told = Told::default();
            while read.load(Relaxed) < STEP {
                let Some(card) = take() else { break };
                read.fetch_add(self.article(live, card, &mut told)?, Relaxed);
            }
            Ok(told)
        });
        // One that could not go on leaves all to be read again.
        let all = all.into_iter().collect::<Result<Vec<Told>>>()?;
        self.at = next.into_inner().unwrap();
        self.fresh = true;
        for told in all {
            self.part.take(told.notes);
            told.large.into_iter().for_each(|(n, x)| self.large[n as usize] = x);
            if let Some(leads) = &mut self.leads {
                told.leads.into_iter().for_each(|n| leads.mains.remove(n));
            }
        }
        Ok(())
    }

    /// Reads one article, the one that the entries `card` lead to. Answers how long it is.
    fn article(&self, live: &Live, card: &[(Place, u32)], told: &mut Told) -> Result<usize> {
        const LITTLE: usize = 200;
        let (roots, loc, all) = (&self.open.roots, card[0].0, card.len());
        let main = card.iter().find(|d| roots.mains.has(d.1));
        let Some(e) = live.words().get(main.unwrap_or(&card[0]).1)? else { return Ok(LITTLE) };
        match live.dict()?.article(&e.word, loc) {
            Ok(Article::Html(html)) => {
                let named = self.open.told();
                let main = if named { main.map(|d| (d.1, e.word.clone())) } else { main_word(live, card, &html)? };
                let (n, word) = main.clone().unwrap_or((card[0].1, e.word));
                if !self.large.is_empty() {
                    told.large.push((n, written_there(&html, &word).map_or(0, |there| capitals(&word, &there))));
                }
                let words = if self.leads.is_some() { LONGEST } else { 0 };
                let facts = rel::read_with_words(short(&html), &word, roots.habits.custom(), words, &mut |w| roots.filter.maybe(&fold(w)));
                if self.leads.as_ref().is_some_and(|l| l.forms.page(&word, &facts)) {
                    told.leads.extend(card.iter().map(|d| d.1));
                    return Ok(html.len() + LITTLE);
                }
                if all > 1 {
                    let sure = main.as_ref().map(|m| m.0);
                    let place = place(loc);
                    // Of a long list only the main one is of use.
                    for d in card.iter().filter(|d| all <= CARD || Some(d.1) == sure) {
                        told.notes.add(Space::Card, &place, d.1, (Some(d.1) == sure) as u16);
                    }
                }
                // Some files have a copy of an article for each form of its word. Who is close to
                // "faculty" need not be told of "faculties" too.
                let key = fold(&word);
                match facts.phrase(&key).filter(|_| !named && roots.habits.heads && !Begins::of(&html).first(&key)) {
                    Some(own) => note(&mut told.notes, roots, n, &word, &own),
                    None if !facts.form && (named || !roots.habits.heads || about(&html, &key)) => note(&mut told.notes, roots, n, &word, &facts),
                    None => {}
                }
                // Other phrases that lead to the same article.
                let phrases = if all > 1 { facts.phrases() } else { Default::default() };
                for (key, facts) in phrases.iter().filter(|(k, facts)| **k != key && !(facts.rels.is_empty() && facts.pieces.is_empty())) {
                    for (n, e) in live.words().some(key, SAME)?.into_iter().filter(|(_, e)| e.loc == loc) {
                        note(&mut told.notes, roots, n, &e.word, facts);
                    }
                }
                Ok(html.len() + LITTLE)
            }
            Ok(Article::Redirect(to)) => {
                // "Gave" is only a form of "give", but "give up" is not.
                let to = to.split('#').next().unwrap_or("");
                let key = fold(to);
                if self.leads.is_some() && (!bare(&e.fold).contains(' ') || key.contains(' ')) {
                    told.leads.extend(card.iter().map(|d| d.1));
                } else {
                    card.iter().for_each(|d| told.notes.add(Space::Named, &key, d.1, spelled(FORM, to)));
                }
                Ok(LITTLE)
            }
            // One damaged article is passed over. Without the card that the file is on all of
            // them would be, for good.
            Err(Error::Io(_)) => live.reach().map(|_| LITTLE),
            Err(_) => Ok(LITTLE),
        }
    }

    /// Where the reading is and what it has for the next file, for the time when the app is
    /// closed: a line of JSON and tables.
    fn save(&self) -> Vec<u8> {
        let (before, usual) = self.leads.as_ref().map(|l| (&l.forms.before, &l.forms.usual)).unzip();
        let head = json!({ "version": ties::VERSION, "parts": self.parts, "turn": self.turn, "at": self.at, "before": before, "usual": usual });
        let mut out = head.to_string().into_bytes();
        out.push(b'\n');
        out.extend(self.leads.as_ref().map(|l| l.mains.save()).unwrap_or_default());
        out.extend(&self.large);
        self.part.save(&mut out);
        out
    }
    /// Goes there. Answers `None` when this cannot be done, and all has to be read anew.
    fn load(mut self, live: &Live, file: &[u8]) -> Option<Reading> {
        let line = file.iter().position(|b| *b == b'\n')?;
        let head: Value = serde_json::from_slice(&file[..line]).ok()?;
        let mains = file.get(line + 1..line + 1 + self.leads.as_ref().map_or(0, |l| l.mains.save().len()))?;
        let (large, part) = file[line + 1 + mains.len()..].split_at_checked(self.large.len())?;
        let turn = head["turn"].as_u64()? as usize;
        if head["version"] != ties::VERSION || !(1..=self.turns.len()).contains(&turn) {
            return None;
        }
        self.part = ties::Builder::load(part)?;
        if let Some(leads) = &mut self.leads {
            leads.forms = Forms { before: serde_json::from_value(head["before"].clone()).ok()?, usual: serde_json::from_value(head["usual"].clone()).ok()? };
            (leads.mains, leads.spots.at) = (Mains::load(mains), leads.spots.runs);
        }
        (self.large, self.turn, self.parts) = (large.to_vec(), turn - 1, head["parts"].as_u64()? as usize);
        self.next_turn(live).ok()?;
        self.at = head["at"].as_u64()? as usize;
        (self.at <= self.docs.len()).then_some(self)
    }
}

/// Runs of neighbours all over the list. In a small one they would overlap.
struct Spots {
    at: u32,
    runs: u32,
    each: usize,
    count: u32,
    next: u32,
}
impl Spots {
    fn new(count: u32, runs: u32, each: usize) -> Self {
        Spots { at: 0, runs, each, count, next: 0 }
    }
    /// The next run: main headwords with articles of their own.
    fn next(&mut self, live: &Live, mains: &Mains) -> Result<Option<Vec<Entry>>> {
        if self.at == self.runs {
            return Ok(None);
        }
        self.at += 1;
        let from = (self.count as u64 * self.at as u64 / (self.runs as u64 + 1)) as u32;
        let mut docs: Vec<Entry> = Vec::new();
        live.words().walk(from.max(self.next), |n, e| {
            self.next = n + 1;
            if mains.has(n) && docs.iter().all(|d| d.loc != e.loc) {
                docs.push(e.own());
            }
            docs.len() < self.each && self.next - from < 5000
        })?;
        Ok(Some(docs))
    }
}

/// What the last file of a dictionary begins with. Of other versions nothing is of use.
fn made() -> String {
    format!("{}{} ", roots::VERSION, ties::VERSION)
}

impl Engine {
    fn open_related(&self, info: &Info, live: &Live) -> Option<Arc<Open>> {
        let name = Self::cache_name(info, "kin");
        let mut open = self.related.open.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = open.0.iter().position(|o| o.0 == name) {
            let kept = open.0.remove(i);
            open.0.push(kept.clone());
            return Some(kept.1);
        }
        // Several are opened at a time.
        let closed = open.1;
        drop(open);
        let now = self.open_files(info, live)?;
        let mut open = self.related.open.lock().unwrap_or_else(|e| e.into_inner());
        // Its files may have been made anew meanwhile.
        if open.1 == closed && open.0.iter().all(|o| o.0 != name) {
            open.0.push((name, now.clone()));
            let mut left = KEPT;
            let fits = |o: &&(String, Arc<Open>)| {
                let room = left > 0;
                left = left.saturating_sub(o.1.memory());
                room
            };
            let fit = open.0.iter().rev().take_while(fits).count();
            let gone = open.0.len() - fit;
            open.0.drain(..gone);
        }
        Some(now)
    }

    fn open_files(&self, info: &Info, live: &Live) -> Option<Arc<Open>> {
        let roots = Roots::open(self.store.get(&Self::cache_name(info, "kin"))?).ok().filter(|r| r.entries == live.words().count)?;
        let parts = || -> Option<(Vec<ties::Part>, Vec<u8>)> {
            let file = io::read_all(&*self.store.get(&Self::cache_name(info, "ties"))?).ok()?;
            let file = file.strip_prefix(made().as_bytes())?;
            let end = file.iter().position(|b| *b == b'\n')?;
            let n: usize = std::str::from_utf8(&file[..end]).ok()?.parse().ok()?;
            let parts: Option<_> = (0..n).map(|i| self.part(info, i)).collect();
            Some((parts?, file[end + 1..].to_vec()))
        };
        let count = if roots.mains.told() { roots.mains.count() } else { roots.entries as usize };
        let (ties, large) = parts().map_or((None, vec![]), |(ties, large)| (Some(ties), large));
        Some(Arc::new(Open { roots, ties, large, count, speller: Mutex::default() }))
    }

    /// Whether all files of a dictionary are there. It costs little to ask that of many.
    fn complete(&self, info: &Info) -> bool {
        let begins = || io::read_vec(&*self.store.get(&Self::cache_name(info, "ties"))?, 0, made().len() as u64).ok();
        begins().is_some_and(|b| b == made().as_bytes())
    }

    /// Ids of dictionaries that need no work any more.
    pub(super) fn related_ready(&self) -> Value {
        self.active().iter().filter(|(info, _)| is_bank(info) || info.words >= MOST || self.complete(info)).map(|(info, _)| info.id.as_str()).collect()
    }

    fn part(&self, info: &Info, i: usize) -> Option<ties::Part> {
        ties::Part::open(self.store.get(&Self::cache_name(info, &format!("ties{i}")))?).ok()
    }

    /// Words that this one is an irregular form of, as the reader's Hunspell files for its language
    /// name them ("fand st:finden"), where the family does not have them. Letters can tell nothing of
    /// those. Of regular ones they do, and rules alone would make "Montage" a form of "Montag".
    fn bases(&self, live: &Live, near: &Near) -> Result<Vec<String>> {
        const MOST: usize = 2;
        let Some(spelled) = near.open.filter(|_| letters(&near.key).is_some()).map(|o| self.speller_of(o, live)).transpose()?.flatten() else { return Ok(vec![]) };
        let Some(morph) = self.morph(&spelled.speller) else { return Ok(vec![]) };
        let large = |w: &str| w.starts_with(char::is_uppercase);
        let own: Vec<u16> = near.key.encode_utf16().collect();
        let mut out: Vec<String> = Vec::new();
        for (text, same) in morph.named_as(&near.shown) {
            let key = fold(text);
            let of: Vec<u16> = key.encode_utf16().collect();
            let irregular = family::common(&of, &own) * 3 < of.len() * 2;
            if irregular && !near.groups.seen[1].contains(&key) && !out.iter().any(|w| fold(w) == key) {
                // "Garen" is not "gären", and "Gefahren" are not "gefahren", but "Took" is where all
                // words have capitals.
                out.extend(near.word(text).filter(|w| w.to_lowercase() == text.to_lowercase() && (same || large(w))));
            }
        }
        out.truncate(MOST);
        Ok(out)
    }

    /// Some lists have "books", "book's" and all other forms as words of their own, and the words of
    /// one root would be lost among them. A form goes when the word that it is of is there.
    fn without_forms(&self, open: &Open, live: &Live, key: &str, list: &mut Vec<Group>) -> Result<()> {
        let Some(group) = list.iter_mut().find(|g| g.kind == "family") else { return Ok(()) };
        let Some(spelled) = self.speller_of(open, live)?.filter(|s| s.full) else { return Ok(()) };
        let Some(morph) = self.morph(&spelled.speller) else { return Ok(()) };
        let mut there: HashSet<String> = group.parts.iter().flat_map(|p| &p.1).map(|w| fold(w)).collect();
        there.insert(key.to_string());
        // Without the word itself one of its forms stands for it, and that may be the one being read.
        let mut told: HashSet<String> = forms_of(morph, key).into_iter().filter(|of| !there.contains(of)).collect();
        for (_, words) in &mut group.parts {
            words.retain(|w| {
                let of = forms_of(morph, w);
                if of.iter().any(|of| there.contains(of) || told.contains(of)) {
                    there.remove(&fold(w));
                    return false;
                }
                told.extend(of);
                true
            });
        }
        group.parts.retain(|p| !p.1.is_empty());
        list.retain(|g| !g.parts.is_empty());
        Ok(())
    }

    /// The Hunspell dictionary that has the words of the list. Few dictionaries name their language,
    /// and files with words can have any name.
    fn speller_of(&self, open: &Open, live: &Live) -> Result<Option<Spelled>> {
        /// Forms stand beside their words, so a few pieces of the list are enough.
        const PLACES: u32 = 12;
        const PIECE: usize = 40;
        /// So many of a hundred words have to be forms. In a Russian list full of them it is
        /// every second. German and English ones reach a third, but there the rules make
        /// "Verwirrung" and "kindness" too, which must not go.
        const PART: usize = 45;
        /// So many of a hundred have to be known. Rare words are not, nor names and most forms, so
        /// it may be few, but then the files for other languages know far less.
        const KNOWN: usize = 10;
        const FEW: usize = 3;
        const TIMES: usize = 3;
        let spellers = self.spellers.read().unwrap().clone();
        let names: Vec<String> = spellers.iter().map(|s| s.saved()).collect();
        let mut known = open.speller.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, speller)) = known.as_ref().filter(|k| k.0 == names) {
            return Ok(speller.clone());
        }
        let mut pieces: Vec<Vec<String>> = Vec::new();
        // Not in order: the first ones are from everywhere too.
        for i in (0..if spellers.is_empty() { 0 } else { PLACES }).map(|i| i * 5 % PLACES) {
            let mut piece = Vec::new();
            let from = (live.words().count as u64 * (2 * i as u64 + 1) / (2 * PLACES as u64)) as u32;
            let mut left = 4 * PIECE;
            live.words().walk(from, |_, e| {
                let word = e.own().word;
                if letters(&fold(&word)).is_some() && !piece.contains(&word) {
                    piece.push(word);
                }
                left -= 1;
                left > 0 && piece.len() < PIECE
            })?;
            pieces.push(piece);
        }
        let all: usize = pieces.iter().map(Vec::len).sum();
        let words = |morph: &Morph| pieces.iter().flatten().filter(|w| morph.knows(w)).count();
        let mut best: Vec<(usize, &Arc<Speller>)> = spellers.iter().filter_map(|s| Some((words(self.morph(s)?), s))).collect();
        best.sort_by_key(|s| std::cmp::Reverse(s.0));
        let next = best.get(1).map_or(0, |s| s.0);
        let enough = |n: usize| all > 0 && (n * 100 >= all * KNOWN || n * 100 >= all * FEW && n >= next * TIMES);
        let speller = best.first().filter(|s| enough(s.0)).map(|s| s.1.clone());
        let full = |morph: &Morph| {
            let (mut forms, mut seen) = (0, 0);
            for piece in &pieces {
                // Some languages have thousands of rules, and most lists are told apart soon.
                if seen >= 3 * PIECE && forms * 200 < seen * PART {
                    return false;
                }
                seen += piece.len();
                let there: HashSet<String> = piece.iter().map(|w| fold(w)).collect();
                forms += piece.iter().filter(|w| forms_of(morph, w).iter().any(|of| there.contains(of))).count();
            }
            forms * 100 >= all * PART
        };
        let speller = speller.map(|speller| Spelled { full: self.morph(&speller).is_some_and(full), speller });
        *known = Some((names, speller.clone()));
        Ok(speller)
    }

    /// Forgets everything about a dictionary that changes or goes away.
    pub(super) fn drop_related(&self, info: &Info) {
        self.related.jobs.lock().unwrap_or_else(|e| e.into_inner()).retain(|j| j.info.id != info.id);
        self.related.failed.lock().unwrap_or_else(|e| e.into_inner()).remove(&info.id);
        self.got_on(info);
        self.remove_related(info);
    }

    fn remove_related(&self, info: &Info) {
        self.close_related(info);
        ["kin", "ties", "tiesat", LONE, "from", "signs", "langs"].iter().for_each(|k| self.store.remove(&Self::cache_name(info, k)));
        for name in (0..).map(|i| Self::cache_name(info, &format!("ties{i}"))) {
            if self.store.get(&name).is_none() {
                break;
            }
            self.store.remove(&name);
        }
    }

    /// The same for all dictionaries.
    pub(super) fn clear_related(&self) {
        // Whoever reads for them right now ends that step first.
        let mut jobs = self.related.jobs.lock().unwrap_or_else(|e| e.into_inner());
        jobs.clear();
        self.related.failed.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.files_for("related").for_each(|name| self.store.remove(&name));
        let mut open = self.related.open.lock().unwrap_or_else(|e| e.into_inner());
        open.0.clear();
        open.1 += 1;
    }

    /// The next question opens its files anew.
    fn close_related(&self, info: &Info) {
        let name = Self::cache_name(info, "kin");
        let mut open = self.related.open.lock().unwrap_or_else(|e| e.into_inner());
        open.0.retain(|o| o.0 != name);
        open.1 += 1;
    }

    /// Goes on with the files of a dictionary: first the one that needs only its headwords,
    /// then the one that needs its articles. Answers how much of the stage is done.
    pub(super) fn relate(&self, id: &str) -> Result<Value> {
        let (info, live) = self.live(id)?;
        let (stage, done) = self.relate_step(&info, &live)?;
        if stage == "ready" {
            self.fit_related(&info, &live);
        }
        Ok(json!({ "stage": stage, "done": done }))
    }

    /// The app may be closed: what was read is put away.
    pub(super) fn relate_later(&self) -> Result<Value> {
        self.related.jobs.lock().unwrap_or_else(|e| e.into_inner()).iter_mut().try_for_each(|j| self.keep(j)).map(|_| Value::Null)
    }

    /// The same for whatever dictionary lacks its files, while nobody waits for any of them.
    /// Answers which one it was, or no `id` when nothing is left to do.
    pub(super) fn relate_next(&self) -> Result<Value> {
        /// Dictionaries larger than that take minutes. The others do not wait for them.
        const LARGE: u64 = 64 << 20;
        let state = &self.related;
        let begun: Vec<String> = state.jobs.lock().unwrap_or_else(|e| e.into_inner()).iter().rev().map(|j| j.info.id.clone()).collect();
        let mut failed = state.failed.lock().unwrap_or_else(|e| e.into_inner());
        let mut all = self.active();
        all.retain(|(info, _)| !is_bank(info) && !failed.contains(&info.id));
        // First what was begun, and the last one asked for before the other.
        all.sort_by_key(|(info, _)| (begun.iter().position(|id| *id == info.id).unwrap_or(begun.len()), info.size / LARGE));
        // The index of words is opened last: there may be hundreds of them, and most are done.
        let next = all.iter().find(|(info, live)| begun.contains(&info.id) || (!self.complete(info) && live.words().count < MOST && self.try_again(info)));
        let Some((info, live)) = next else { return Ok(json!({ "stage": "ready", "done": 1 })) };
        // It stays there when even the answer does not come.
        failed.insert(info.id.clone());
        drop(failed);
        let (stage, done) = match self.relate_step(info, live) {
            Ok(step) => {
                state.failed.lock().unwrap_or_else(|e| e.into_inner()).remove(&info.id);
                if step.0 == "ready" {
                    self.fit_related(info, live);
                }
                step
            }
            Err(_) => {
                state.jobs.lock().unwrap_or_else(|e| e.into_inner()).retain(|j| j.info.id != info.id);
                ("failed", 0.0)
            }
        };
        Ok(json!({ "id": info.id, "stage": stage, "done": done }))
    }

    /// Whether to begin with a dictionary that nobody asks for. When the app has gone away some
    /// times before anything of it was kept, it may be the dictionary that brings the app down,
    /// and doing the same at each start would be no good in any case.
    fn try_again(&self, info: &Info) -> bool {
        const TRIES: u32 = 5;
        // The next version of the app may do better.
        const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " ");
        let name = Self::cache_name(info, "tries");
        let was = || String::from_utf8(io::read_all(&*self.store.get(&name)?).ok()?).ok()?.strip_prefix(VERSION)?.parse::<u32>().ok();
        let tries = was().unwrap_or(0);
        tries < TRIES && self.store.put(&name, format!("{VERSION}{}", tries + 1).as_bytes()).is_ok()
    }
    /// Something of its work is kept.
    fn got_on(&self, info: &Info) {
        self.store.remove(&Self::cache_name(info, "tries"));
    }

    fn relate_step(&self, info: &Info, live: &Arc<Live>) -> Result<(&'static str, f64)> {
        let mut jobs = self.related.jobs.lock().unwrap_or_else(|e| e.into_inner());
        if live.words().count >= MOST {
            return Ok(("ready", 1.0));
        }
        let mut j = match jobs.iter().position(|j| j.info.id == info.id) {
            Some(i) => jobs.remove(i),
            None => {
                let info = info.clone();
                let live = if live.dict.get().is_none() { Arc::new(self.live_as(&info, live.outlines.clone())) } else { live.clone() };
                let stage = match self.open_files(&info, &live) {
                    Some(open) if open.ties.is_some() => return Ok(("ready", 1.0)),
                    Some(open) => {
                        let new = || Reading::new(&live, open.clone());
                        let kept = || io::read_all(&*self.store.get(&Self::cache_name(&info, "tiesat"))?).ok();
                        let there = |r: &Reading| (0..r.parts).all(|i| self.part(&info, i).is_some());
                        let old = kept().and_then(|file| new().ok()?.load(&live, &file)).filter(there);
                        Stage::Read(old.map_or_else(new, Ok)?)
                    }
                    None => {
                        self.remove_related(&info);
                        let mut marks = Vec::new();
                        let told = live.dict()?.mains(&mut |word, loc| marks.push(mark(word, loc)))?;
                        marks.sort_unstable();
                        let count = live.words().count as usize;
                        Stage::List { at: 0, words: Words::default(), filter: Filter::new(count), marks: told.then_some(marks), mains: Mains::new(if told { count } else { 0 }), read: None }
                    }
                };
                if jobs.len() > 1 {
                    // What it has read is of use when it goes on.
                    let _ = self.keep(&mut jobs.remove(0));
                }
                Job { info, live, stage }
            }
        };
        let answer = self.step(&mut j)?;
        if answer.0 != "ready" {
            jobs.push(j);
        }
        Ok(answer)
    }

    /// One step of the work: its stage, and how much of the stage is done.
    fn step(&self, j: &mut Job) -> Result<(&'static str, f64)> {
        let (info, live) = (&j.info, &*j.live);
        Ok(match &mut j.stage {
            Stage::List { at, words, filter, marks, mains, read } => {
                let end = *at + LIST;
                live.words().walk(*at, |n, e| {
                    if n == end {
                        return false;
                    }
                    filter.add(&e.fold);
                    let bare = bare(&e.fold);
                    if bare.len() < e.fold.len() {
                        filter.add(bare);
                        filter.add(&numbered(bare));
                    }
                    let main = marks.as_ref().map_or(mains.has(n), |m| m.binary_search(&mark(&e.word, e.loc)).is_ok());
                    if main && marks.is_some() {
                        mains.add(n);
                    }
                    if let Some(w) = letters(bare).filter(|_| main && words.len() < SINGLE) {
                        words.push(&w);
                    }
                    *at = n + 1;
                    true
                })?;
                let done = *at as f64 / live.words().count.max(1) as f64;
                if *at < end || live.words().count <= *at {
                    // So many words are forms, whatever the dictionary says of them.
                    let words = std::mem::take(words);
                    let words = if words.len() < SINGLE { words } else { Words::default() };
                    let mains = if mains.count() < live.words().count as usize { std::mem::take(mains) } else { Mains::default() };
                    let filter = std::mem::replace(filter, Filter::new(0));
                    let read = read.take();
                    let done = if read.is_some() { ("read", 1.0) } else { ("list", 0.5) };
                    j.stage = Stage::Learn { learner: Box::new(Learner::new(words)), filter, mains, read };
                    return Ok(done);
                }
                if read.is_some() { ("read", 1.0) } else { ("list", done / 2.0) }
            }
            Stage::Learn { learner, filter, mains, read } => {
                let mut done = 0.0;
                for _ in 0..8 {
                    done = learner.step();
                    if done >= 1.0 {
                        break;
                    }
                }
                if done >= 1.0 {
                    let learner = std::mem::replace(&mut **learner, Learner::new(Words::default()));
                    let (words, rules, order) = learner.finish();
                    let mut habits = habits(info, live, filter, mains)?;
                    if let Some(read) = read {
                        // Pages of forms are not among main words any more.
                        (habits.leads, habits.forms) = (true, std::mem::take(&mut read.forms.before));
                    }
                    // Without its articles nothing was learned.
                    live.reach()?;
                    let file = roots::build(&words, &order, &rules, filter, mains, &habits, live.words().count);
                    self.store.put(&Self::cache_name(info, "kin"), &file)?;
                    self.got_on(info);
                    if let Some(read) = read {
                        return self.finish(info, read.parts, &[]);
                    }
                    let Some(open) = self.open_files(info, live) else { return bad("the file of roots was not saved") };
                    j.stage = Stage::Read(Reading::new(live, open)?);
                    return Ok(("read", 0.0));
                }
                if read.is_some() { ("read", 1.0) } else { ("list", 0.5 + done / 2.0) }
            }
            Stage::Read(r) => {
                if let Some(leads) = &mut r.leads {
                    if leads.learn(live, &r.open.roots)? {
                        return Ok(("read", 0.0));
                    }
                }
                r.read(live)?;
                let end = r.at == r.docs.len() && r.turn == r.turns.len();
                if (end || r.part.full()) && !r.part.is_empty() {
                    self.put_part(info, r, end)?;
                }
                if end {
                    let Some(Leads { mains, forms, .. }) = r.leads.take() else { return self.finish(info, r.parts, &r.large) };
                    j.stage = Stage::List { at: 0, words: Words::default(), filter: Filter::new(live.words().count as usize), marks: None, mains, read: Some(Read { parts: r.parts, forms }) };
                    return Ok(("read", 1.0));
                }
                let done = r.turn.max(1) as f64 - 1.0 + r.at as f64 / r.docs.len().max(1) as f64;
                if r.at == r.docs.len() {
                    r.next_turn(live)?;
                }
                ("read", done / r.turns.len() as f64)
            }
        })
    }

    /// Puts what was read into a file, and beside it where the reading is.
    fn put_part(&self, info: &Info, r: &mut Reading, end: bool) -> Result<()> {
        let part = std::mem::take(&mut r.part);
        let whole = end && r.parts == 0 && ties::mode() == 0;
        if whole && !r.open.roots.habits.own {
            self.store.put(&Self::cache_name(info, LONE), &part.lone())?;
        }
        let (kind, file) = match ties::mode() {
            2 => ("says", part.says.build()),
            _ => ("ties", part.build(whole)),
        };
        self.store.put(&Self::cache_name(info, &format!("{kind}{}", r.parts)), &file)?;
        r.parts += 1;
        self.got_on(info);
        if end && r.leads.is_none() { Ok(()) } else { self.save(info, r) }
    }
    fn save(&self, info: &Info, r: &mut Reading) -> Result<()> {
        self.store.put(&Self::cache_name(info, "tiesat"), &r.save())?;
        r.fresh = false;
        self.got_on(info);
        Ok(())
    }
    /// Before the app is closed: the file is not full yet, but nothing should be read twice.
    fn keep(&self, j: &mut Job) -> Result<()> {
        match &mut j.stage {
            Stage::Read(r) if r.fresh => self.save(&j.info, r),
            _ => Ok(()),
        }
    }

    fn finish(&self, info: &Info, mut parts: usize, large: &[u8]) -> Result<(&'static str, f64)> {
        if ties::mode() == 2 {
            let part = |i: usize| Self::cache_name(info, &format!("says{i}"));
            let all = (0..parts).map(|i| self.store.get(&part(i)).map_or_else(|| bad("a part is gone"), Says::open)).collect::<Result<Vec<_>>>()?;
            self.store.put(&Self::cache_name(info, "says"), &says::join(&all)?)?;
            drop(all);
            (0..parts).for_each(|i| self.store.remove(&part(i)));
            parts = 0;
        }
        let mut file = format!("{}{parts}\n", made()).into_bytes();
        file.extend(large);
        self.store.put(&Self::cache_name(info, "ties"), &file)?;
        self.store.remove(&Self::cache_name(info, "tiesat"));
        self.got_on(info);
        self.close_related(info);
        Ok(("ready", 1.0))
    }

    /// For experiments: the list of headwords as a file, and what is known of the dictionary.
    pub(super) fn dump(&self, id: &str, path: &str) -> Result<Value> {
        use std::io::Write;
        let (info, live) = self.live(id)?;
        let Some(open) = self.open_related(&info, &live) else { return bad("its files are not made") };
        let mut out = flate2::write::GzEncoder::new(std::io::BufWriter::new(std::fs::File::create(path)?), flate2::Compression::fast());
        let mut cards: HashMap<Place, u32> = HashMap::new();
        let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
        live.words().walk(0, |n, e| {
            let next = cards.len() as u32;
            let card = *cards.entry(e.loc).or_insert(next);
            let written = match open.large.get(n as usize) {
                Some(&bits) if bits != 0 && bits != OTHERWISE => with_capitals(e.word, bits),
                _ => e.word.to_string(),
            };
            let _ = writeln!(out, "{n}\t{}\t{card}\t{}\t{}", open.roots.mains.has(n) as u8, clean(e.fold), clean(&written));
            true
        })?;
        out.finish()?.flush()?;
        let h = &open.roots.habits;
        let bytes = |kind: &str| self.store.get(&Self::cache_name(&info, kind)).map_or(0, |s| s.len());
        let ties: u64 = (0..).map(|i| bytes(&format!("ties{i}"))).take_while(|n| *n > 0).sum();
        Ok(json!({
            "path": info.path, "name": info.meta.name, "from": info.meta.from, "to": info.meta.to, "entries": live.words().count, "mains": open.count, "articles": cards.len(),
            "own": h.own, "told": h.told, "apart": h.apart, "prose": h.prose, "heads": h.heads, "small": h.small, "leads": h.leads, "capitals": h.capitals, "wrapped": h.wrapped,
            "usual": h.usual, "bytes": { "words": bytes("words"), "kin": bytes("kin"), "ties": ties }, "parts": open.ties.as_ref().map(|t| t.len()),
        }))
    }

    /// For experiments: the text of every article, a line for each: its first entry, the folded word, the text.
    pub(super) fn dump_texts(&self, id: &str, path: &str) -> Result<Value> {
        use std::io::Write;
        let (info, live) = self.live(id)?;
        let open = self.open_related(&info, &live);
        let mut all: Vec<(Place, u32)> = vec![];
        live.words().places(|n, loc| all.push((loc, n)))?;
        all.sort_unstable();
        let mut out = flate2::write::GzEncoder::new(std::io::BufWriter::new(std::fs::File::create(path)?), flate2::Compression::fast());
        let mut many = 0;
        for card in all.chunk_by(|a, b| a.0 == b.0) {
            let main = open.as_ref().and_then(|o| card.iter().find(|d| o.roots.mains.has(d.1))).unwrap_or(&card[0]).1;
            let Some(e) = live.words().get(main)? else { continue };
            if let Ok(Article::Html(html)) = live.dict()?.article(&e.word, card[0].0) {
                // Folded words and signs, with spaces between them.
                let (text, mut line) = (crate::text::plain(&html), String::new());
                let mut rest = &text[..];
                while let Some(c) = rest.chars().next() {
                    let word = |c: char| crate::fold::is_word(c) || unicode_normalization::char::is_combining_mark(c);
                    let end = if word(c) { rest.find(|c| !word(c)).unwrap_or(rest.len()) } else { c.len_utf8() };
                    let item = if word(c) { fold(&rest[..end]) } else if c == '\n' { "\u{b6}".into() } else { c.to_string() };
                    if !item.trim().is_empty() {
                        line.push(' ');
                        line += &item;
                    }
                    rest = &rest[end..];
                }
                let _ = writeln!(out, "{main}\t{}\t{}", bare(&e.fold), line.trim_start());
                many += 1;
            }
        }
        out.finish()?.flush()?;
        Ok(json!({ "articles": many }))
    }

    /// Words that belong together with a word, in groups. `roots` and `ties` tell which
    /// files were there: without them some groups are missing.
    pub(super) fn related(&self, id: &str, word: &str) -> Result<Value> {
        let (info, live) = self.live(id)?;
        let open = self.open_related(&info, &live);
        let ready = live.words().count >= MOST;
        let (shown, _, list) = self.near(&info, &live, open.as_deref(), word)?;
        let part = |(by, words): &(String, Vec<String>)| json!({ "by": by, "words": words });
        let groups: Vec<_> = list.iter().map(|g| json!({ "kind": g.kind, "parts": g.parts.iter().map(part).collect::<Vec<_>>() })).collect();
        Ok(json!({
            "word": shown,
            "groups": groups,
            "roots": ready || open.is_some(),
            "ties": ready || open.as_ref().is_some_and(|o| o.ties.is_some()),
        }))
    }

    /// The same for several dictionaries: how the first of them writes the word, and the first one of each language, all groups as
    /// one list, and how many dictionaries have files that are still to be made. `of` has pairs of an id and the word as that
    /// dictionary writes it. Beside the word of a language are those that the reader has called akin to it, and those that he has parted from it.
    /// With `web` they are asked together too, see [`shared`], and meanings are named in the language `reads`, if they can be. `among`: ids of all
    /// dictionaries that the reader searches in.
    pub(super) fn related_all(&self, of: &Value, among: &HashSet<String>, web: bool, reads: &str) -> Result<Value> {
        let of: Vec<_> = of.as_array().into_iter().flatten().filter_map(|d| Some((self.live(d["id"].as_str()?).ok()?, d["word"].as_str()?))).collect();
        let answers = each(of, |((info, live), word)| {
            let open = self.open_related(&info, &live);
            let ready = live.words().count >= MOST || is_bank(&info) || open.as_ref().is_some_and(|o| o.ties.is_some());
            // One damaged dictionary is no reason to show nothing of the others.
            let (shown, about, groups) = self.near(&info, &live, open.as_deref(), word).unwrap_or_default();
            (Asked { id: info.id, from: info.meta.from, to: info.meta.to, keys: [fold(word), about], shown, live, open, groups }, ready)
        });
        let left = answers.iter().filter(|a| !a.1).count();
        let answers: Vec<Asked> = answers.into_iter().map(|a| a.0).collect();
        let word = answers.iter().find_map(|a| a.shown.clone());
        // "Kind" is a word of several languages, and each has relatives and meanings of its own for it.
        let langs = if web { self.by_language(answers, among) } else { vec![(String::new(), answers)] };
        let several = langs.len() > 1;
        let there: Vec<String> = langs.iter().map(|l| l.0.clone()).collect();
        // "Gift" of a German dictionary beside "gift" of an English one.
        let ways: Vec<Value> = langs.iter().map(|(lang, all)| {
            let mut way = json!({ "lang": lang, "word": all.iter().find_map(|a| a.shown.as_ref()) });
            let said = if web { self.said_at(lang, all) } else { Default::default() };
            ["akin", "apart"].iter().zip(said).filter(|s| !s.1.is_empty()).for_each(|(name, words)| way[name] = json!(words));
            way
        }).collect();
        let mut parts: BTreeMap<usize, Vec<Value>> = BTreeMap::new();
        for (lang, mut answers) in langs {
            alike::without_forms(&mut answers);
            alike::without_outvoted(&mut answers);
            let names = if web { shared::names_of_meanings(&answers) } else { vec![] };
            let list = joined(answers.iter_mut().map(|a| std::mem::take(&mut a.groups)).collect());
            let list = if web { self.with_webs(&lang, &there, &answers, list, &names, reads) } else { list };
            for g in list {
                let part = |(by, words)| if several { json!({ "by": by, "lang": lang, "words": words }) } else { json!({ "by": by, "words": words }) };
                parts.entry(ORDER.iter().position(|k| *k == g.kind).unwrap_or(ORDER.len() - 1)).or_default().extend(g.parts.into_iter().map(part));
            }
        }
        let groups: Vec<_> = parts.into_iter().map(|(kind, parts)| json!({ "kind": ORDER[kind], "parts": parts })).collect();
        Ok(json!({ "word": word, "langs": ways, "groups": groups, "left": left }))
    }

    /// How the dictionary writes a word, if it has it, the folded word that its article is about, and groups of
    /// words near that one.
    fn near(&self, info: &Info, live: &Live, open: Option<&Open>, word: &str) -> Result<(Option<String>, String, Vec<Group>)> {
        let key = fold(word);
        let near_to = |key: String| Near::new(live, open, key);
        let mut near = near_to(key);
        let shown = near.find(info, word)?.map(|w| near.large(&w).unwrap_or(w));
        // "Fand" has an article, and says nothing of "finden". "Befinden" stands apart from "erfinden" without it.
        let mut bases = if shown.is_some() { self.bases(live, &near)? } else { vec![] };
        bases.extend(near.root.take().filter(|r| !bases.contains(r)));
        for base in bases {
            let mut of = near_to(fold(&base));
            of.find(info, &base)?;
            let family = of.groups.list.into_iter().filter(|g| g.kind == "family").flat_map(|g| g.parts).flat_map(|p| p.1);
            for w in std::iter::once(base.clone()).chain(family) {
                let key = fold(&w);
                if key != near.key {
                    near.groups.add("family", &base, w, key);
                }
            }
        }
        if near.open.is_some_and(|o| o.roots.habits.small) {
            let mut list = std::mem::take(&mut near.groups.list);
            let mut left = 60;
            for w in list.iter_mut().flat_map(|g| &mut g.parts).flat_map(|p| &mut p.1) {
                if let Some(there) = near.written_there(w, &mut left) {
                    *w = there;
                }
            }
            near.groups.list = list;
        }
        if let Some(open) = near.open {
            self.without_forms(open, live, &near.key, &mut near.groups.list)?;
        }
        Ok((shown, near.key, near.groups.list))
    }
}

/// What one of several dictionaries answers.
#[derive(Clone)]
pub(super) struct Asked {
    id: String,
    /// The languages of its words and of its translations.
    from: String,
    to: String,
    /// The folded word, and the one that its article is about: "befinden" for "befindet".
    keys: [String; 2],
    shown: Option<String>,
    live: Arc<Live>,
    open: Option<Arc<Open>>,
    groups: Vec<Group>,
}
impl Asked {
    pub(super) fn keys(&self) -> &[String] {
        &self.keys
    }
    pub(super) fn rules(&self) -> Option<&family::Rules> {
        self.open.as_ref().map(|o| &o.roots.rules)
    }
    /// Words of one root.
    pub(super) fn family(&self) -> impl Iterator<Item = &String> {
        self.groups.iter().filter(|g| g.kind == "family").flat_map(|g| &g.parts).flat_map(|p| &p.1)
    }
    /// Whether a folded word is one of its main words.
    pub(super) fn has(&self, key: &str) -> bool {
        let Some(open) = self.open.as_deref().filter(|o| o.roots.filter.maybe(key)) else { return false };
        self.live.words().some(key, SAME).is_ok_and(|found| found.iter().any(|e| open.roots.mains.has(e.0)))
    }
    pub(super) fn keep_in_family(&mut self, f: impl Fn(&str) -> bool) {
        for g in self.groups.iter_mut().filter(|g| g.kind == "family") {
            g.parts.iter_mut().for_each(|p| p.1.retain(|w| f(w)));
            g.parts.retain(|p| !p.1.is_empty());
        }
        self.groups.retain(|g| !g.parts.is_empty());
    }
}

/// Groups of several dictionaries as one list. A word stands in it once among those that are close by their meaning,
/// and once among those of one root, whatever case it has. First come words that more dictionaries name, or name early:
/// "brechen" stands at the head of the family of "Bruch" even if only one dictionary knows that, and "Knochenbruch" far down
/// in the lists of two.
fn joined(all: Vec<Vec<Group>>) -> Vec<Group> {
    /// How little the place in one dictionary counts beside the number of dictionaries.
    const PLACE: f32 = 10.0;
    /// A word with everything that was said of it.
    struct Word {
        /// How many dictionaries write it so.
        written: Vec<(String, usize)>,
        /// How many dictionaries put it there, by the place in [`ORDER`], and the first part it stood in.
        kinds: Vec<(usize, usize, String)>,
        /// The sum over dictionaries, more for a place near the beginning.
        weight: f32,
    }
    let mut words: Vec<Word> = Vec::new();
    let mut known: HashMap<(usize, String), usize> = HashMap::new();
    for list in all {
        // One dictionary counts once.
        let mut told = HashSet::new();
        for g in list {
            let Some(kind) = ORDER.iter().position(|k| *k == g.kind) else { continue };
            for (by, at, w) in g.parts.into_iter().flat_map(|(by, words)| words.into_iter().enumerate().map(move |(at, w)| (by.clone(), at, w))) {
                let i = *known.entry((set_of(g.kind), leaf::unstressed(&w).to_lowercase())).or_insert_with(|| {
                    words.push(Word { written: vec![], kinds: vec![], weight: 0.0 });
                    words.len() - 1
                });
                if !told.insert((i, kind)) {
                    continue;
                }
                words[i].weight += 1.0 / (PLACE + at as f32);
                match words[i].written.iter_mut().find(|x| x.0 == w) {
                    Some(x) => x.1 += 1,
                    None => words[i].written.push((w, 1)),
                }
                match words[i].kinds.iter_mut().find(|x| x.0 == kind) {
                    Some(x) => x.1 += 1,
                    None => words[i].kinds.push((kind, 1, by)),
                }
            }
        }
    }
    let weak = |kind: usize| matches!(ORDER[kind], "see" | "link" | "card");
    let mut out: Vec<Vec<(f32, String, String)>> = ORDER.iter().map(|_| vec![]).collect();
    let elsewhere = |w: &str| (1..3).any(|set| known.contains_key(&(set, leaf::unstressed(w).to_lowercase())));
    for w in words {
        // The kind that most name; that it is only mentioned counts when nobody says more.
        let Some((kind, times, by)) = w.kinds.into_iter().min_by_key(|(kind, times, _)| (weak(*kind), std::cmp::Reverse(*times), *kind)) else { continue };
        let Some((word, _)) = w.written.into_iter().rev().max_by_key(|x| x.1) else { continue };
        if !(weak(kind) && elsewhere(&word)) {
            out[kind].push((if ORDER[kind] == "family" { w.weight } else { times as f32 }, by, word));
        }
    }
    let mut list = Vec::new();
    for (kind, mut words) in ORDER.into_iter().zip(out).filter(|g| !g.1.is_empty()) {
        words.sort_by(|a, b| b.0.total_cmp(&a.0));
        words.truncate(SHOWN);
        let mut parts: Vec<(String, Vec<String>)> = Vec::new();
        for (_, by, word) in words {
            match parts.iter_mut().find(|p| p.0 == by) {
                Some(p) => p.1.push(word),
                None => parts.insert(if by.is_empty() { 0 } else { parts.len() }, (by, vec![word])),
            }
        }
        list.push(Group { kind, parts });
    }
    list
}

/// Looks at some articles all over the dictionary.
fn habits(info: &Info, live: &Live, filter: &Filter, mains: &Mains) -> Result<Habits> {
    // Pieces that are headwords, among all of one word.
    let (mut known, mut pieces, mut read) = (0, 0, 0);
    // Articles that say something, those that do it in another writing, those that name a
    // part of speech, those that begin with their word. How long articles are.
    let (mut said, mut apart, mut named, mut heads, mut counts) = (0, 0, 0, 0, Vec::new());
    let (mut words, mut linked): (HashMap<String, u32>, HashMap<String, u32>) = Default::default();
    let mut lines = rel::Lines::default();
    // Headwords with a large letter, articles that write their word as the list does and those
    // that write it with other letters.
    let (mut large, mut alike, mut other) = (0, 0, 0);
    let mut leads = 0;
    // Verbs, adjectives and adverbs, and those of them that begin with a capital.
    let (mut plain, mut capital) = (0, 0);
    // Lines that stand under the first one of a sense, and those that have far more headwords in
    // them than it has.
    let (mut under, mut told) = (0, 0);
    // Short articles with a link, which may be pages of forms.
    let mut pages: Vec<(String, Page)> = Vec::new();
    let mut spots = Spots::new(live.words().count, 12, 10);
    while let Some(docs) = spots.next(live, mains)? {
        for e in docs {
            let html = match live.dict().and_then(|d| d.article(&e.word, e.loc)) {
                Ok(Article::Html(html)) => html,
                Ok(Article::Redirect(_)) => {
                    leads += 1;
                    continue;
                }
                Err(_) => continue,
            };
            lines.add(short(&html), &e.word);
            let facts = rel::read_with_words(short(&html), &e.word, Custom { told: true, ..Custom::default() }, LONGEST, &mut |w| filter.maybe(&fold(w)));
            let mine = rel::writing(&e.word);
            for lines in facts.mixed.windows(2).filter(|l| !l[0].under && l[1].under) {
                let [(first, of), (known, all)] = [&lines[0], &lines[1]].map(|l| l.headwords(&e.fold, |w| filter.maybe(w)));
                under += (all > 0 && of > 0) as u32;
                told += (known * 100 >= all * 35 && known * of >= first * all * 2 && known > 0 && of > 0) as u32;
            }
            said += !facts.pieces.is_empty() as u32;
            named += !facts.pos.is_empty() as u32;
            counts.push(facts.count);
            heads += Begins::of(&html).first(&e.fold) as u32;
            large += e.word.contains(char::is_uppercase) as u32;
            if !facts.pos.is_empty() && facts.pos.iter().all(|p| (2..5).contains(&class(Some(*p)))) {
                plain += 1;
                capital += e.word.starts_with(char::is_uppercase) as u32;
            }
            match written_there(&html, &e.word) {
                Some(w) if w == e.word => alike += 1,
                Some(_) => other += 1,
                None => {}
            }
            apart += facts.pieces.iter().any(|p| rel::writing(&p.text) != mine) as u32;
            for p in facts.pieces.iter().filter(|p| !p.text.contains(' ')) {
                pieces += 1;
                known += filter.maybe(&fold(&p.text)) as u32;
            }
            let mine: HashSet<String> = fulltext::words(&text::plain(short(&html))).map(|w| w.0).filter(|w| w.chars().count() > 1 && w.chars().all(char::is_alphabetic)).collect();
            mine.into_iter().for_each(|w| *words.entry(w).or_default() += 1);
            let links: HashSet<String> = facts.links.iter().map(|l| fold(&l.word)).collect();
            links.into_iter().for_each(|w| *linked.entry(w).or_default() += 1);
            pages.extend(Page::of(&e.word, &facts).map(|p| (e.fold.clone(), p)));
            read += 1;
        }
    }
    // Words of one article in twenty: "the", "of", "adj".
    let mut usual: Vec<(u32, String)> = words.into_iter().filter(|w| w.1 >= 5 && w.1 * 20 >= read).map(|w| (w.1, w.0)).collect();
    usual.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    usual.truncate(100);
    let own = match (info.meta.from.as_str(), info.meta.to.as_str()) {
        // Not a word is said about the languages. A dictionary that explains words in their
        // own language has articles for "the" and "of" too, or has explanations of one word.
        ("", _) | (_, "") => {
            let top = &usual[..usual.len().min(30)];
            let there = top.iter().filter(|w| filter.maybe(&w.1)).count();
            (top.len() >= 15 && there * 100 >= top.len() * 72) || (pieces >= 20 && known * 10 >= pieces * 6)
        }
        (from, to) => from == to,
    };
    counts.sort_unstable();
    let usual: Vec<String> = usual.into_iter().map(|w| w.1).collect();
    let linked: Vec<String> = linked.into_iter().filter(|w| w.1 >= 8 && w.1 * 10 >= read).map(|w| w.0).collect();
    let forms = Forms::learn(&pages);
    let led = leads + pages.iter().filter(|(_, p)| p.links.iter().any(|l| forms.leads(l)) && forms.fits(p)).count() as u32;
    let leads = !mains.told() && led * 5 >= read + leads;
    Ok(Habits {
        own,
        wrapped: lines.wrapped(),
        cut: lines.cuts(),
        stuck: lines.stuck(),
        told: !own && under >= 10 && told * 2 >= under,
        apart: !own && said >= 10 && apart * 10 >= said * 6,
        prose: counts.get(counts.len() / 2).is_some_and(|n| *n > 20) && named * 5 < read,
        heads: heads * 10 >= read * 3,
        // Where all articles begin with a large letter it tells nothing.
        small: large == 0 && other >= 3 && other * 20 >= read && alike * 20 >= other,
        leads,
        capitals: if plain >= 5 { capital * 2 >= plain } else { large * 10 >= read * 9 },
        usual,
        linked,
        forms: if leads { forms.before } else { vec![] },
    })
}

/// A short article with links to other words.
struct Page {
    /// Its words, but for the word itself and those it leads to.
    words: HashSet<String>,
    links: Vec<Lead>,
}
/// A link to another word.
struct Lead {
    fold: String,
    /// What stands before it, folded.
    after: String,
    word: String,
}
/// Longest page of that kind, in words: some adjectives have a dozen lines with cases.
const LONGEST: usize = 300;

/// Links of the article of a word to others. "Mütter" may lead to "Mutter".
fn leads(word: &str, facts: &Facts) -> Vec<Lead> {
    let (own, its) = (fold(word), marks(word));
    let links = facts.links.iter().map(|l| Lead { fold: fold(&l.word), after: l.after.clone(), word: l.word.clone() });
    links.filter(|l| l.fold != own || marks(&l.word) != its).collect()
}

impl Page {
    fn of(word: &str, facts: &Facts) -> Option<Page> {
        Self::with(word, facts, |_| true)
    }
    /// The same, if one of its links is as is wanted.
    fn with(word: &str, facts: &Facts, wanted: impl Fn(&Lead) -> bool) -> Option<Page> {
        let links = if facts.count as usize <= LONGEST { leads(word, facts) } else { vec![] };
        if !links.iter().any(wanted) {
            return None;
        }
        let own = fold(word);
        let mut words: HashSet<String> = facts.words.iter().filter(|w| w.chars().count() > 1 && w.chars().all(char::is_alphabetic) && **w != own).cloned().collect();
        for l in &links {
            l.fold.split(' ').for_each(|w| _ = words.remove(w));
        }
        Some(Page { words, links })
    }
}

/// What pages have in common that only tell whose form their word is: "Plural of glad".
#[derive(Default)]
struct Forms {
    /// What stands before the links to main words.
    before: Vec<String>,
    /// All that such pages say otherwise.
    usual: HashSet<String>,
}
impl Forms {
    /// Learns it from short pages and their words.
    fn learn(pages: &[(String, Page)]) -> Forms {
        // Forms most often begin as their word does. After "plural of" even "men" is one of "man".
        let alike = |a: &str, b: &str| letters(a).zip(letters(b)).is_some_and(|(a, b)| family::common(&a, &b) >= SHORT.max(a.len().min(b.len()) / 2));
        let mut before: HashMap<&str, (u32, u32)> = HashMap::new();
        for (word, page) in pages {
            let mut here: HashMap<&str, bool> = HashMap::new();
            page.links.iter().filter(|l| !l.after.is_empty()).for_each(|l| *here.entry(&l.after).or_default() |= alike(&l.fold, word));
            for (after, alike) in here {
                let n = before.entry(after).or_default();
                *n = (n.0 + 1, n.1 + alike as u32);
            }
        }
        let least = |n: usize, part: usize| 3.max(n / part) as u32;
        let before = before.into_iter().filter(|(_, (all, alike))| *alike >= least(pages.len(), 200) && alike * 2 >= *all).map(|b| b.0.to_string()).collect();
        let mut forms = Forms { before, usual: HashSet::new() };
        // Some articles have such a link too, "made from the verb _glad_", but they say more.
        let mut such: Vec<&Page> = pages.iter().map(|p| &p.1).filter(|p| p.links.iter().any(|l| forms.leads(l))).collect();
        for part in [30, 100] {
            let mut words: HashMap<&str, u32> = HashMap::new();
            such.iter().flat_map(|p| &p.words).for_each(|w| *words.entry(w).or_default() += 1);
            forms.usual = words.into_iter().filter(|w| w.1 >= least(such.len(), part)).map(|w| w.0.to_string()).collect();
            such.retain(|p| forms.fits(p));
        }
        forms
    }
    /// Whether a link leads to a main word.
    fn leads(&self, link: &Lead) -> bool {
        self.before.contains(&link.after)
    }
    /// Whether a page with such a link says nothing that others do not say.
    fn fits(&self, page: &Page) -> bool {
        let known = page.words.iter().filter(|w| self.usual.contains(*w)).count();
        known > 0 && known * 10 >= page.words.len() * 8
    }
    fn page(&self, word: &str, facts: &Facts) -> bool {
        Page::with(word, facts, |l| self.leads(l)).is_some_and(|p| self.fits(&p))
    }
}

/// The text of the first bytes of an article, and whether that is all of it.
fn beginning(html: &str, most: usize) -> (String, bool) {
    let html = rel::sections::body(html);
    let mut end = html.len().min(most);
    while !html.is_char_boundary(end) {
        end -= 1;
    }
    // Not in the middle of a tag.
    let part = &html[..end];
    let part = part.rfind('<').filter(|at| !part[*at..].contains('>')).map_or(part, |at| &part[..at]);
    let all = end == html.len();
    (unsaid(&text::plain(part), all), all)
}
/// A text without the transcriptions between slashes: some files have one for every way to
/// write a word, and each is longer than the word.
fn unsaid(text: &str, all: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('/') {
        out.push_str(before);
        // Not in "sold by/at auction" and "ways / modes / kinds of".
        let begins = out.ends_with(char::is_whitespace) && !after.starts_with(' ');
        rest = match after.split_once('/') {
            Some((_, next)) if begins && !next.starts_with(is_word) => next,
            None if begins && !all => "",
            _ => {
                out.push('/');
                after
            }
        };
    }
    out + rest
}
/// Pages may have a lot of markup before the first word.
const FIRST: [usize; 3] = [160, 700, 6000];

/// The first words of an article, and whether the first one is only the number of its first part.
struct Begins(String, bool);
impl Begins {
    fn of(html: &str) -> Self {
        let (mut words, mut part) = (Vec::new(), false);
        for most in &FIRST[1..] {
            let (text, all) = beginning(html, *most);
            part = rel::first_part(&text).is_some();
            words = fulltext::words(&text).map(|w| w.0).take(20).collect();
            if all || words.len() > 12 {
                break;
            }
        }
        Begins(format!(" {} ", words.join(" ")), part)
    }
    fn word(&self) -> Option<&str> {
        self.0.split(' ').nth(1 + self.1 as usize)
    }
    /// Whether a folded headword comes first.
    fn first(&self, fold: &str) -> bool {
        let words = self.0.split(' ');
        spelt(words.clone(), fold) || (self.1 && spelt(words.skip(2), fold))
    }
}
/// Whether the first of these words are a folded headword. Some lists have "yellowbellied" for
/// "yellow-bellied".
fn spelt<'a>(mut words: impl Iterator<Item = &'a str>, fold: &str) -> bool {
    let mut letters = fold.chars().filter(|c| is_word(*c)).peekable();
    letters.peek().is_some() && loop {
        let Some(word) = words.next() else { break false };
        if word.chars().any(|c| letters.next() != Some(c)) {
            break false;
        }
        if letters.peek().is_none() {
            break true;
        }
    }
}
/// How an article that begins with its word writes it: "Haus" and "Mary's hand", where the
/// list has "haus" and "marys hand".
fn written_there(html: &str, word: &str) -> Option<String> {
    let (text, _) = beginning(html, FIRST[0]);
    let text = text.trim_start_matches(|c: char| !is_word(c) && !word.starts_with(c));
    let mut rest = text.chars();
    for a in word.chars() {
        let same = |b: &char| a == *b || a.to_lowercase().eq(b.to_lowercase());
        // Signs that the list has left out.
        rest.find(|b| same(b) || is_word(*b)).filter(same)?;
    }
    let rest = rest.as_str();
    (!rest.starts_with(is_word)).then(|| text[..text.len() - rest.len()].to_string())
}

/// Which words of a headword its article begins with a large letter: a bit for each of them,
/// or [`OTHERWISE`] when it is written in any other way.
fn capitals(word: &str, there: &str) -> u8 {
    if word.split(' ').count() != there.split(' ').count() {
        return OTHERWISE;
    }
    let differ = word.split(' ').zip(there.split(' ')).enumerate().filter(|(_, (a, b))| a != b);
    differ.fold(0, |bits, (i, (a, b))| if i < 7 && with_capitals(a, 1) == b { bits | 1 << i } else { OTHERWISE })
}
const OTHERWISE: u8 = 255;
fn with_capitals(word: &str, bits: u8) -> String {
    let large = |(i, part): (usize, &str)| {
        let mut letters = part.chars();
        let first = letters.next().filter(|_| i < 7 && bits >> i & 1 != 0);
        first.map_or(part.to_string(), |c| c.to_uppercase().chain(letters).collect())
    };
    word.split(' ').enumerate().map(large).collect::<Vec<_>>().join(" ")
}
/// "Somber, sombre", "destroy, destroyed": the article is about both, but not about a phrase
/// further on. Most articles begin with their word, so that a few letters are enough to tell.
fn about(html: &str, fold: &str) -> bool {
    // In languages without spaces every sign is a word.
    let many = if fold.starts_with(|c| c >= '\u{e00}') { 60 } else { 20 };
    for most in FIRST {
        let (text, all) = beginning(html, most);
        let words: Vec<String> = fulltext::words(&text).map(|w| w.0).take(many).collect();
        if (0..words.len()).any(|i| spelt(words[i..].iter().map(String::as_str), fold)) {
            return true;
        }
        if all || words.len() * 5 > many * 3 {
            break;
        }
    }
    false
}

/// The headword that an article of several ones begins with: "white", not "Abies concolor".
fn main_word(live: &Live, card: &[(Place, u32)], html: &str) -> Result<Option<(u32, String)>> {
    if card.len() == 1 {
        return Ok(None);
    }
    let begins = Begins::of(html);
    // Formats that know all words of an article put them above it.
    let above = html.split_once("<h3>").and_then(|h| Some(fold(&text::plain(h.1.split_once("</h3>")?.0))));
    let mut second = None;
    for (_, n) in card.iter().take(CARD) {
        let Some(e) = live.words().get(*n)? else { continue };
        if begins.first(&e.fold) {
            return Ok(Some((*n, e.word)));
        }
        if above.as_ref() == Some(&e.fold) {
            second.get_or_insert((*n, e.word));
        }
    }
    Ok(second)
}

/// A headword together with the place of its article.
fn mark(word: &str, loc: Place) -> u64 {
    let h = word.bytes().fold(loc.0 ^ loc.1.rotate_left(32), |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    (h ^ (h >> 32)).wrapping_mul(0xd6e8_feb8_6659_fd93)
}
/// The place of an article as a key for ties.
fn place(loc: Place) -> String {
    format!("{} {}", loc.0, loc.1)
}

/// As much of an article as is worth reading.
fn short(html: &str) -> &str {
    let mut end = html.len().min(LONG);
    while !html.is_char_boundary(end) {
        end -= 1;
    }
    &html[..end]
}

/// How a text is written, beside its letters: the marks over them, and whether the first one
/// is large.
type Spelling = (u8, bool);
fn spelling(text: &str) -> Spelling {
    (marks(text), text.starts_with(char::is_uppercase))
}
/// A note of five bits together with the spelling of the text.
fn spelled(note: u8, text: &str) -> u16 {
    let (marks, large) = spelling(text);
    note as u16 | (marks as u16) << 5 | (large as u16) << 9
}
fn unspelled(note: u16) -> (u8, Spelling) {
    (note as u8 & 31, ((note >> 5) as u8 & 15, note >> 9 != 0))
}

/// Writes down what an article says that is of use for other words.
fn note(notes: &mut ties::Notes, roots: &Roots, n: u32, word: &str, facts: &Facts) {
    // A long list of references is about the word itself, not about those in it.
    let see = facts.rels.iter().filter(|r| r.kind == Kind::See).count() <= 3;
    for r in &facts.rels {
        if r.kind != Kind::Phrase && (see || r.kind != Kind::See) {
            // "Us-" is not "us".
            let key = if whole(&r.word) { fold(&r.word) } else { affix(&fold(&r.word)) };
            notes.add(Space::Named, &key, n, spelled(r.kind as u8, &r.word));
        }
    }
    for t in &facts.topics {
        notes.add(Space::Topic, &fold(t), n, 0);
    }
    for m in explained(facts, word, roots) {
        notes.add(Space::Named, &m.key, n, spelled(NEAR + class(m.pos) * 3 + m.stands as u8, &m.text));
    }
    if !roots.habits.own {
        for (i, m) in facts.meanings(word, roots).into_iter().enumerate() {
            notes.add(Space::Said, &m.key, n, spelled(class(m.pos) << 2 | turn(i, m.weak), &m.text));
        }
    }
}
/// Short explanations in the language of the word, if the dictionary has them.
fn explained(facts: &Facts, word: &str, roots: &Roots) -> Vec<rel::Meaning> {
    match &roots.habits {
        h if h.own => facts.meanings(word, roots),
        h if h.told => facts.explained(word, roots),
        _ => vec![],
    }
}

/// Parts of speech in three bits; 0 is unknown.
fn class(pos: Option<Pos>) -> u8 {
    match pos {
        None => 0,
        Some(Pos::Noun | Pos::Name) => 1,
        Some(Pos::Verb) => 2,
        Some(Pos::Adjective) => 3,
        Some(Pos::Adverb) => 4,
        Some(_) => 5,
    }
}
/// The place of a translation among others in two bits: the first ones say more. The last
/// value is for what is next to a longer phrase.
fn turn(i: usize, weak: bool) -> u8 {
    match i {
        _ if weak => WEAK,
        0 => 0,
        1..=2 => 1,
        _ => 2,
    }
}
const WEAK: u8 = 3;
const PLACES: [f32; 4] = [1.0, 0.8, 0.5, 0.4];

/// Groups on the screen, in their order.
const ORDER: [&str; 15] = ["syn", "ant", "near", "same", "broader", "narrower", "part", "whole", "family", "maybe", "phrase", "topic", "card", "see", "link"];
fn name(kind: Kind) -> &'static str {
    match kind {
        Kind::Syn => "syn",
        Kind::Ant => "ant",
        Kind::Near | Kind::Pair => "near",
        Kind::Broader => "broader",
        Kind::Narrower => "narrower",
        Kind::Part => "part",
        Kind::Whole => "whole",
        Kind::Family => "family",
        Kind::Phrase => "phrase",
        Kind::Topic | Kind::Field => "topic",
        Kind::See => "see",
    }
}
/// Whether a note tells of a definition.
fn near(note: u8) -> bool {
    (NEAR..FORM).contains(&note)
}
fn stands(note: u8) -> u8 {
    (note - NEAR) % 3
}
/// Whether a word that stands alone in definitions is no explanation there but a mark:
/// "Familiarly." does so time and again, and then the article goes on. "Money." in a
/// dictionary of slang is all that is said.
fn a_mark(named: &[(u32, u8)]) -> bool {
    let count = |f: &dyn Fn(u8) -> bool| named.iter().filter(|n| near(n.1) && f(stands(n.1))).count();
    let (all, alone) = (count(&|_| true), count(&|s| s == rel::Stands::Alone as u8));
    all - count(&|s| s == rel::Stands::Only as u8) > COMMON || (alone >= 6 && alone * 5 >= all * 4)
}
/// Parts of speech that articles name.
fn classes(all: &[Facts]) -> HashSet<u8> {
    all.iter().flat_map(|f| &f.pos).map(|p| class(Some(*p))).filter(|c| *c != 5).collect()
}
/// An ending or a beginning has an article, but it is no word.
fn whole(word: &str) -> bool {
    !word.starts_with(['-', '‑', '–']) && !word.ends_with(['-', '‑', '–'])
}
/// What articles that name an ending or a beginning have for it.
fn affix(fold: &str) -> String {
    format!("{fold}-")
}
/// "Bank.2" and "bank (2)" are the word "bank".
fn unnumbered(fold: &str) -> &str {
    let bare = fold.trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ' ' | '(' | ')'));
    if bare.is_empty() { fold } else { bare }
}
/// "Bank 2" and "bank.2" without the number that tells one word from another that is written
/// the same. In "mp3" it is a part of the name.
fn bare(fold: &str) -> &str {
    if !fold.ends_with(|c: char| c.is_ascii_digit()) {
        return fold;
    }
    let bare = unnumbered(fold);
    let number = &fold[bare.len()..];
    let digits = number.bytes().filter(u8::is_ascii_digit).count();
    let glued = digits == number.len();
    let word = bare.chars().rev().take_while(|c| c.is_alphabetic()).take(SHORT).count() == SHORT;
    if word && digits <= if glued { 2 } else { 3 } { bare } else { fold }
}
/// What the filter has for a word that is in the list with numbers.
fn numbered(bare: &str) -> String {
    format!("{bare}#")
}

/// What a word is for the one that names it so.
fn turned(note: u8) -> &'static str {
    let kinds = [Kind::Syn, Kind::Ant, Kind::Near, Kind::Broader, Kind::Narrower, Kind::Part, Kind::Whole, Kind::Family, Kind::See, Kind::Field];
    match kinds.into_iter().find(|k| *k as u8 == note) {
        Some(Kind::Broader) => "narrower",
        Some(Kind::Narrower) => "broader",
        Some(Kind::Part) => "whole",
        Some(Kind::Whole) => "part",
        Some(k) => name(k),
        None if near(note) => "near",
        None => "card",
    }
}

#[derive(Clone)]
struct Group {
    kind: &'static str,
    /// Words by what they have in common, when that can be told.
    parts: Vec<(String, Vec<String>)>,
}
/// Which of the sets in [`Groups::seen`] a kind belongs to.
fn set_of(kind: &str) -> usize {
    match kind {
        "family" | "phrase" => 1,
        "topic" => 2,
        _ => 0,
    }
}
#[derive(Default)]
struct Groups {
    list: Vec<Group>,
    /// Folded words that are there already: by their meaning, by their form, in topics.
    /// What is said about the form of a word does not hide what is said about its meaning.
    seen: [HashSet<String>; 3],
}
impl Groups {
    fn add(&mut self, kind: &'static str, by: &str, word: String, key: String) {
        let set = set_of(kind);
        // The weakest groups have only what no other has.
        if matches!(kind, "see" | "link" | "card") && self.seen.iter().any(|s| s.contains(&key)) {
            return;
        }
        if !self.seen[set].insert(key) {
            return;
        }
        let place = |k: &str| ORDER.iter().position(|o| *o == k);
        let at = self.list.iter().position(|g| place(g.kind) >= place(kind)).unwrap_or(self.list.len());
        if self.list.get(at).is_none_or(|g| g.kind != kind) {
            self.list.insert(at, Group { kind, parts: vec![] });
        }
        let parts = &mut self.list[at].parts;
        match parts.iter_mut().find(|p| p.0 == by) {
            Some(p) if p.1.len() == SHOWN => {}
            Some(p) => p.1.push(word),
            // Those without a name would seem to belong to the name before them.
            None => parts.insert(if by.is_empty() { 0 } else { parts.len() }, (by.into(), vec![word])),
        }
    }
}

/// The words that this one is only a form of, folded. Rules of Hunspell make other words too:
/// "unhappy", and "Gewöhnung" of "gewöhnen", which its capital letter tells.
fn forms_of(morph: &Morph, word: &str) -> Vec<String> {
    let large = |w: &str| w.starts_with(char::is_uppercase);
    let key = fold(word);
    let Some(own) = letters(&key) else { return vec![] };
    let begins = |of: &str| letters(of).is_some_and(|of| family::common(&of, &own) >= SHORT.min(of.len()));
    morph.stems(word).iter().filter(|s| large(s) || !large(word)).map(|s| fold(s)).filter(|of| *of != key && begins(of)).collect()
}

/// Looks for words near one word.
struct Near<'a> {
    live: &'a Live,
    open: Option<&'a Open>,
    /// The word itself, folded and as it is written here, and the writing it is in.
    key: String,
    shown: String,
    writing: Option<u32>,
    /// Folded texts and how the headword is written, if it is one, and whether it is a main one.
    words: RefCell<HashMap<String, Option<(String, bool)>>>,
    beginnings: RefCell<HashMap<Vec<u16>, Rc<Words>>>,
    /// Where the list has small letters only: how the article writes a word, or the entry that
    /// names this one. "Sein" and "sein" are two words, and the list has "sein" for both.
    hints: HashMap<String, Hint>,
    /// Other forms of the word: they lead to the article that is open.
    forms: HashSet<String>,
    /// The word that this one has another beginning before: "finden" for "befinden".
    root: Option<String>,
    groups: Groups,
}
enum Hint {
    Text(String),
    Entry(u32),
}

/// Where a word leads.
#[derive(Default)]
struct Own {
    /// Articles about the word itself and their places.
    html: Vec<String>,
    places: Vec<Place>,
    /// Words that it is a form or another name of.
    of: Vec<String>,
    /// Words that have it in their articles.
    under: Vec<String>,
}
/// Articles of one word that are read, and entries with the same letters that are looked at.
const ARTICLES: usize = 24;
const SAME: usize = 64;

impl<'a> Near<'a> {
    fn new(live: &'a Live, open: Option<&'a Open>, key: String) -> Self {
        Near { live, open, writing: rel::writing(&key), key, shown: String::new(), words: RefCell::default(), beginnings: RefCell::default(), hints: HashMap::new(), forms: HashSet::new(), root: None, groups: Groups::default() }
    }
}
impl Near<'_> {
    /// Whether an entry is a main headword and not a form of another one.
    fn main(&self, n: u32) -> bool {
        self.open.is_none_or(|o| o.roots.mains.has(n))
    }

    /// Entries of a folded word with numbers: "bank 1", "bank 2".
    fn twins(&self, key: &str) -> Result<Vec<(u32, Entry)>> {
        let mut found = Vec::new();
        if self.open.is_none_or(|o| !o.roots.filter.maybe(&numbered(key))) {
            return Ok(found);
        }
        for start in [format!("{key} "), key.to_string()] {
            for i in 1..=9 {
                let before = found.len();
                self.live.words().those(&format!("{start}{i}"), |n, e| {
                    if bare(e.fold) == key {
                        found.push((n, e.own()));
                    }
                    found.len() < before + ARTICLES
                })?;
                if found.len() == before && i > 1 {
                    break;
                }
            }
        }
        Ok(found)
    }

    /// Whether so many articles have a translation that it says little about any of them. It may be a mark then: "v irr".
    fn usual(&self, translation: &str) -> Result<bool> {
        let mut many = 0;
        for part in self.ties() {
            many += part.find(ties::key(Space::Said, translation), COMMON)?.len();
        }
        Ok(many > COMMON)
    }

    /// The entries of a folded word. A dictionary may have it only with numbers, or "bank" may
    /// do nothing but lead to "bank 1" and "bank 2".
    fn entries_of(&self, key: &str) -> Result<Vec<(u32, Entry)>> {
        let mut found = self.live.words().some(key, SAME)?;
        if !found.iter().any(|e| self.main(e.0)) {
            found.extend(self.twins(key)?);
        }
        Ok(found)
    }

    /// A folded word without its number, if that is the same word: "bank" is not there, or
    /// leads to "bank 1". "March 17" is not "march".
    fn without_number(&self, key: &str) -> Result<Option<String>> {
        let word = bare(key);
        if word.len() == key.len() {
            return Ok(None);
        }
        let (mains, others): (Vec<_>, Vec<_>) = self.live.words().some(word, SAME)?.into_iter().partition(|e| self.main(e.0));
        let leads = |e: &Entry| matches!(self.live.dict().and_then(|d| d.article(&e.word, e.loc)), Ok(Article::Redirect(to)) if bare(&fold(&to)) == word);
        let same = mains.is_empty() || others.iter().take(3).any(|e| leads(&e.1)) || self.twins(word)?.iter().any(|t| mains.iter().any(|e| e.1.loc == t.1.loc));
        Ok(same.then(|| word.to_string()))
    }

    /// How a folded headword is written, best of all like the text, and whether it is a main one.
    fn look(&self, key: &str, text: Option<&str>) -> Option<(String, bool)> {
        if self.open.is_some_and(|o| !o.roots.filter.maybe(key)) {
            return None;
        }
        let fits = |w: &Option<(String, bool)>| w.as_ref().is_none_or(|w| text.is_none_or(|t| w.0 == t));
        if let Some(w) = self.words.borrow().get(key).filter(|w| fits(w)) {
            return w.clone();
        }
        let mut found = self.entries_of(key).unwrap_or_default();
        // A beginning of words is not the word with the same letters.
        found.retain(|e| text.is_none_or(whole) || !whole(&e.1.word));
        // "Grave" is not "-grave".
        let rank = |(n, e): &&(u32, Entry)| match () {
            _ if Some(&*e.word) == text => 0,
            _ if text.is_some_and(|t| e.word.eq_ignore_ascii_case(t)) => 1,
            _ if whole(&e.word) => 3 - self.main(*n) as u8,
            _ => 4,
        };
        let best = found.iter().min_by_key(rank).map(|e| (e.1.word.clone(), found.iter().any(|e| self.main(e.0))));
        self.words.borrow_mut().insert(key.into(), best.clone());
        best
    }

    /// A headword as the dictionary writes it.
    fn word(&self, text: &str) -> Option<String> {
        self.look(&fold(text), Some(text)).map(|w| w.0)
    }

    /// A headword as its own article writes it. `left`: how many articles may be read for it.
    fn written_there(&self, word: &str, left: &mut usize) -> Option<String> {
        let hint = self.hints.get(word);
        if let Some(Hint::Text(text)) = hint.filter(|h| matches!(h, Hint::Text(t) if t.to_lowercase() == word.to_lowercase())) {
            return Some(text.clone());
        }
        let mut own = self.live.words().some(&fold(word), SAME).ok()?;
        own.retain(|e| e.1.word == word);
        if let Some(Hint::Entry(n)) = hint {
            own.sort_by_key(|e| e.0 != *n);
        }
        // Most differ by the first letters alone.
        match own.first().and_then(|e| self.open?.large.get(e.0 as usize)) {
            Some(0) => return None,
            Some(&bits) if bits != OTHERWISE => return Some(with_capitals(word, bits)),
            _ => {}
        }
        own.iter().take(3).find_map(|(_, e)| {
            *left = left.checked_sub(1)?;
            match self.live.dict().and_then(|d| d.article(&e.word, e.loc)) {
                Ok(Article::Html(html)) => written_there(&html, word),
                _ => None,
            }
        })
    }

    /// The word that was asked for as its articles write it, where the list has small letters only and all
    /// of them begin with a large one: "macht" is a noun there, and "essen" may be both.
    fn large(&self, word: &str) -> Option<String> {
        let large = &self.open?.large;
        let own = self.live.words().some(&fold(word), SAME).ok()?;
        let mut bits = own.iter().filter(|e| e.1.word == word).map(|e| large.get(e.0 as usize).copied());
        let first = bits.next()?.filter(|b| ![0, OTHERWISE].contains(b))?;
        bits.all(|b| b == Some(first)).then(|| with_capitals(word, first))
    }

    /// Remembers what tells which of two words that differ by a capital letter is meant.
    fn hint(&mut self, word: &str, hint: impl FnOnce() -> Hint) {
        if self.open.is_some_and(|o| o.roots.habits.small) && !self.hints.contains_key(word) {
            self.hints.insert(word.into(), hint());
        }
    }

    /// Articles of a word, those about the word itself before those it is only a form for.
    /// This is for other words than the one somebody asks about: what cannot be read is not there.
    fn articles(&self, word: &str, most: usize) -> Result<Vec<String>> {
        let mut entries = self.live.words().some(&fold(word), SAME)?;
        entries.sort_by_key(|(n, e)| (!self.main(*n), e.word != word));
        let (mut out, mut seen) = (Vec::new(), HashSet::new());
        for (_, e) in entries.iter().take(most) {
            let _ = self.live.follow(e, &mut seen, &mut out, 0);
        }
        Ok(out)
    }

    /// Articles of the word that somebody asks about, and what it is only a form of.
    fn own(&self, word: &str) -> Result<Own> {
        let mut own = Own::default();
        // "Polish" is another word than "polish", and "fordern" than "fördern", if both are here.
        let (its, key) = (marks(word), fold(word));
        let capitals = self.open.is_some_and(|o| o.roots.habits.capitals);
        let large = word.starts_with(char::is_uppercase);
        let near = |(_, e): &(u32, Entry)| match () {
            _ if e.word == word => 0,
            _ if marks(&e.word) != its => 2,
            _ => (!capitals && e.word.starts_with(char::is_uppercase) != large) as u8,
        };
        // A list of all forms has the German "der" for each noun.
        let mut entries = self.live.words().some(&key, 5000)?;
        if entries.is_empty() {
            entries = self.entries_of(&key)?;
        }
        entries.sort_by_key(|e| (near(e), e.1.word != word));
        while let Some(first) = entries.first().map(near) {
            let rest = entries.split_off(entries.partition_point(|e| near(e) == first));
            self.entries(entries, &mut own)?;
            // "Mütter" are "Mutter", and that is another word.
            own.of.retain(|w| fold(w) != key || marks(w) != its);
            if !own.html.is_empty() || !own.of.is_empty() {
                break;
            }
            entries = rest;
        }
        let mut seen = HashSet::new();
        own.of.retain(|w| seen.insert((fold(w), marks(w))));
        Ok(own)
    }

    /// The articles of some entries of one word.
    fn entries(&self, entries: Vec<(u32, Entry)>, own: &mut Own) -> Result<()> {
        let (mains, others): (Vec<_>, Vec<_>) = entries.into_iter().partition(|e| self.main(e.0));
        let few = if others.len() <= COMMON { ARTICLES } else { 0 };
        let mut left = LONG * 2;
        let mut failed = None;
        for (main, (_, e)) in mains.into_iter().take(ARTICLES).map(|e| (true, e)).chain(others.into_iter().take(few).map(|e| (false, e))) {
            if !main {
                if let Some((main, _)) = self.card(e.loc)?.into_iter().find(|w| w.1) {
                    own.of.push(main);
                    continue;
                }
            }
            let article = match self.live.dict().and_then(|d| d.article(&e.word, e.loc)) {
                Ok(article) => article,
                Err(error) => {
                    failed = Some(error);
                    continue;
                }
            };
            match article {
                Article::Html(html) if main => {
                    if (own.html.is_empty() || html.len() <= left) && !own.places.contains(&e.loc) {
                        left = left.saturating_sub(html.len());
                        own.html.push(html);
                        own.places.push(e.loc);
                    }
                }
                // A page that only tells what it is a form of.
                Article::Html(html) => {
                    let before = self.open.map_or(&[][..], |o| &o.roots.habits.forms);
                    let links = leads(&e.word, &self.read(&html, &e.word)).into_iter().filter(|l| before.contains(&l.after));
                    own.of.extend(links.filter_map(|l| self.word(&l.word)));
                }
                Article::Redirect(to) => {
                    let main = self.word(&to).or_else(|| self.word(to.split('#').next()?));
                    // "Give up" leads to "give", but is not a form of it, as "give 1" is.
                    let phrase = bare(&e.fold).contains(' ') && !to.contains(' ');
                    if phrase { &mut own.under } else { &mut own.of }.extend(main);
                }
            }
        }
        failed.filter(|_| own.html.is_empty() && own.of.is_empty()).map_or(Ok(()), Err)
    }

    /// Headwords of an article, and whether each is the main one.
    fn card(&self, place: Place) -> Result<Vec<(String, bool)>> {
        let key = ties::key(Space::Card, &self::place(place));
        let mut out = Vec::new();
        for part in self.ties() {
            for (n, main) in part.find(key, CARD)? {
                out.extend(self.live.words().get(n)?.filter(|e| e.loc == place).map(|e| (e.word, main != 0)));
            }
        }
        Ok(out)
    }

    /// "S132" where "S001" is there too: pages of a source or an appendix. "Z8000" is a name.
    fn numbered(&self, word: &str) -> bool {
        let letters = word.len() - word.trim_start_matches(|c: char| c.is_ascii_uppercase()).len();
        let (code, number) = word.split_at(letters);
        (1..=3).contains(&letters) && (3..=5).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit())
            && (1..=3).any(|n| self.look(&fold(&format!("{code}{n:0len$}", len = number.len())), None).is_some())
    }

    /// Puts a word on the screen, unless it is the word itself, a sentence or not in the
    /// same writing: those are translations, abbreviations, marks of grammar.
    fn show(&mut self, kind: &'static str, by: &str, mut word: String) {
        // Pages that serve others are not words.
        if word.starts_with(['@', '↑']) || word.contains('=') || word.contains("&amp;") {
            return;
        }
        // "Infinitiv, substantivierter" is a page of a grammar that has a list of such words. "Kleene, Stephen" is a name.
        let turned = |w: &str| w.split_once(", ").is_some_and(|w| w.1.starts_with(char::is_lowercase)) && rel::without_end(w).is_none();
        if kind == "near" && turned(&word) && !turned(&self.shown) {
            return;
        }
        if kind != "topic" && self.numbered(&word) && !self.numbered(&self.shown) {
            return;
        }
        // "bank_2" is the second page of "bank".
        if let Some(bare) = word.trim_end_matches(|c: char| c.is_ascii_digit()).strip_suffix('_').filter(|b| b.len() + 1 < word.len()) {
            word = self.word(bare).unwrap_or(word);
        }
        // "ENCARTA_0973", "INDEX | HELP": how a dictionary calls its own pages.
        let page = |w: &str| w.contains('|') || w.rsplit_once('_').is_some_and(|w| w.1.len() > 1 && w.1.bytes().all(|b| b.is_ascii_digit()));
        if page(&word) && !page(&self.shown) {
            return;
        }
        let mut key = fold(&word);
        let bare = bare(&key);
        if bare.len() < key.len() {
            // "Bank 1" and "bank 2" are "bank", if that leads to them.
            let (its, all) = [key.as_str(), bare].map(|k| self.live.words().some(k, SAME).unwrap_or_default()).into();
            let leads = all.into_iter().filter(|(n, e)| !self.main(*n) || its.iter().any(|o| o.1.loc == e.loc));
            // "Sāta", not "sata", for "sāta 1".
            if let Some((_, e)) = leads.min_by_key(|(_, e)| spelling(&e.word) != spelling(&word)) {
                (key, word) = (e.fold, e.word);
            }
        }
        // An affix is close only to affixes, and a letter of an alphabet to short words.
        let mut letters = word.chars();
        let letter = letters.next().is_some_and(char::is_alphabetic) && letters.next().is_none() && word.to_lowercase() != word.to_uppercase();
        let mark = (letter && self.key.chars().count() > 2) || (rel::is_object(&key) && !rel::is_object(&self.key));
        let weak = matches!(kind, "see" | "card" | "link");
        let fits = !(weak && mark) && (whole(&word) || !whole(&self.shown));
        // Some lists have whole sentences, and articles refer to them.
        let long = match kind {
            "card" if !rel::in_phrase(&key, &self.key) => 3,
            "see" | "link" if !rel::in_phrase(&key, &self.key) => 5,
            _ => 7,
        };
        let itself = |key: &str| unnumbered(key) == unnumbered(&self.key);
        if fits && !self.forms.contains(&key) && !itself(&key) && !rel::without_end(&word).is_some_and(|w| itself(&fold(w))) && word.chars().count() <= 60 && word.split_whitespace().count() <= long && rel::writing(&key) == self.writing {
            self.groups.add(kind, by, word, key);
        }
    }

    /// Finds everything and answers how the word is written here.
    fn find(&mut self, info: &Info, word: &str) -> Result<Option<String>> {
        let Some(shown) = self.word(word) else { return Ok(None) };
        let mut own = self.own(word)?;
        self.shown = shown;
        // Other articles write the word without its number, or with it.
        let mut names = vec![self.key.clone()];
        if let Some(bare) = self.without_number(&self.key)? {
            self.key = bare;
        }
        if let Some(word) = rel::without_end(&self.shown) {
            names.push(std::mem::replace(&mut self.key, fold(word)));
        }
        // What belongs to a word belongs to its forms.
        let form = own.html.is_empty() && !own.of.is_empty();
        // "Have" stands among the forms of verbs, for all of them have forms with it.
        own.of.retain(|w| whole(w) || !whole(&self.shown));
        own.of.truncate(if form { CARD } else if own.of.len() > 4 { 0 } else { 4 });
        if let Some(main) = own.of.first().filter(|_| form) {
            self.writing = rel::writing(main);
        }
        if let ([main], true) = (&own.of[..], form) {
            let key = fold(main);
            // Who names "mütter" says nothing of "bemuttern".
            if bare(&key) != bare(&self.key) {
                names.clear();
            }
            (self.key, self.shown) = (key, main.clone());
            let main = self.own(main)?;
            (own.html, own.places) = (main.html, main.places);
        }
        // "Bank" may only lead to "bank 1" and "bank 2".
        let twins = !own.of.is_empty() && own.of.iter().all(|w| bare(&fold(w)) == self.key);
        let alone = !own.html.is_empty() || own.of.is_empty() || twins;
        if own.html.is_empty() {
            for w in own.of.iter().take(4) {
                let main = self.own(w)?;
                own.html.extend(main.html);
                own.places.extend(main.places.into_iter().filter(|_| twins));
            }
        }
        let (key, shown) = (self.key.clone(), self.shown.clone());
        names.push(key.clone());
        names.extend(own.of.iter().filter(|_| twins).map(|w| fold(w)));
        if !whole(&shown) {
            names.extend(names.clone().iter().map(|n| affix(n)));
        }
        names.sort();
        names.dedup();
        let own_language = match self.open {
            Some(o) => o.roots.habits.own,
            None => !info.meta.from.is_empty() && info.meta.from == info.meta.to,
        };
        // Headwords of the same articles.
        let told = self.open.is_some_and(|o| o.told());
        let mut card = Vec::new();
        for place in &own.places {
            card.extend(self.card(*place)?.into_iter().map(|w| w.0));
        }

        let articles = &own.html;
        let mut all: Vec<Facts> = articles.iter().map(|html| self.read(html, &shown)).collect();
        // "Cliché, ée" is "cliché" once more.
        let again = |long: &str, fold: &str| long.split_once(',').is_some_and(|(first, _)| self::fold(first) == fold);
        // Phrases lead to the article of their main word, and what it says is about that one.
        let heads = self.open.is_some_and(|o| o.roots.habits.heads);
        let mut first = Vec::new();
        for (html, facts) in articles.iter().zip(&mut all).filter(|_| !told && (heads || card.len() > 1)) {
            let begins = Begins::of(html);
            let main = card.iter().filter(|w| begins.first(&fold(w))).max_by_key(|w| w.len()).cloned();
            // Some files have a copy of the article for each of its words. One that begins with
            // "launch sites" is not about "launch".
            let main = main.or_else(|| self.word(begins.word()?).filter(|_| heads && !begins.first(&key)));
            let mut about_it = true;
            if let Some(main) = main.filter(|w| bare(&fold(w)) != key && !again(&shown, &fold(w))) {
                first.push(main);
                about_it = about(html, &key);
            }
            // "Marsh hawk" has some lines of its own there, also in the second part of a long
            // article that some files have cut.
            if let Some(own) = facts.phrase(&key).filter(|_| !begins.first(&key)) {
                *facts = own;
            } else if !about_it {
                *facts = Facts::default();
            }
        }
        let classes: HashSet<u8> = classes(&all);
        // "Building" is a form of "build", but has an article of its own as well.
        let forms: HashSet<String> = all.iter_mut().flat_map(|f| std::mem::take(&mut f.forms)).take(8).collect();
        for form in forms {
            if !self.articles(&form, 3)?.iter().any(|html| Begins::of(html).first(&form)) {
                self.forms.insert(form);
            }
        }

        // What the article says.
        let mut later: Vec<(&'static str, String)> = Vec::new();
        for facts in &all {
            for r in &facts.rels {
                let Some(w) = self.word(&r.word) else { continue };
                self.hint(&w, || Hint::Text(r.word.clone()));
                match r.kind {
                    Kind::See => later.push(("see", w)),
                    kind => self.show(name(kind), "", w),
                }
            }
            if let Some(open) = self.open {
                for m in explained(facts, word, &open.roots) {
                    if let Some(w) = self.word(&m.text).filter(|w| whole(w) && whole(&shown)) {
                        if !a_mark(&self.named(&m.key, |_| true)?) && self.fits(&w, &classes)? {
                            self.show("near", "", w);
                        }
                    }
                }
            }
        }
        for (page, name) in all.iter().flat_map(|f| &f.pages).take(6) {
            self.topic(page, name, &key)?;
        }
        let mut topics: Vec<&String> = all.iter().flat_map(|f| &f.topics).collect();
        topics.dedup();
        for t in topics {
            let mut same = Vec::new();
            for part in self.ties() {
                same.extend(part.find(ties::key(Space::Topic, &fold(t)), COMMON)?);
            }
            for (n, _) in same.iter().filter(|_| same.len() <= COMMON) {
                if let Some(e) = self.live.words().get(*n)? {
                    self.show("topic", t, e.word);
                }
            }
        }

        // What other articles say. A word with other marks is another word: "schon", "schön".
        let others = self.live.words().some(&key, SAME)?.into_iter().filter(|e| !own.places.contains(&e.1.loc)).map(|e| e.1.word);
        let (mine, others) = (spelling(&shown), others.collect::<Vec<_>>());
        // "Mutter" and "mutter" too, unless all words of the list begin with a large letter.
        let capitals = self.open.is_some_and(|o| o.roots.habits.capitals);
        let alike = |a: Spelling, b: Spelling| a.0 == b.0 && (capitals || a.1 == b.1);
        let theirs: Vec<Spelling> = others.iter().map(|w| spelling(w)).filter(|s| !alike(*s, mine)).collect();
        let others: Vec<String> = others.into_iter().filter(|w| !same_marks(w, &shown, false)).collect();
        let mut named = Vec::new();
        for name in &names {
            named.extend(self.named(name, |s| !theirs.iter().any(|t| alike(*t, s)))?);
        }
        let mark = a_mark(&named);
        let references = named.iter().filter(|n| n.1 == Kind::See as u8 || n.1 == FORM).count();
        named.retain(|(_, note)| match *note {
            note if near(note) => !mark && (note - NEAR < 3 || classes.is_empty() || classes.contains(&((note - NEAR) / 3))),
            // Hundreds of articles refer to it: it is not close to any of them.
            note => (note != Kind::See as u8 && note != FORM) || references <= COMMON,
        });
        // Definitions that consist of this word alone say more.
        named.sort_by_key(|(n, note)| (if near(*note) { NEAR + 2 - stands(*note) } else { *note }, *n));
        named.truncate(SHOWN);
        for (n, note) in named {
            // Its own phrases stand in the same article.
            let Some(e) = self.live.words().get(n)?.filter(|e| !near(note) || (whole(&e.word) && whole(&shown) && !own.places.contains(&e.loc))) else { continue };
            self.hint(&e.word, || Hint::Entry(n));
            match turned(note) {
                kind @ ("see" | "card") => later.push((kind, e.word)),
                // In a list of words made from "Abend" there may be "schön" too.
                "family" if !e.fold.split(' ').any(|w| rel::akin(w, &key)) => {}
                kind => self.show(kind, "", e.word),
            }
        }
        if !own_language {
            self.same(&all, &key, &own.places)?;
        }

        if alone {
            self.family(&key, &shown, own_language, &own, &all, &others)?;
        }
        self.phrases(&key, &others)?;
        later.into_iter().for_each(|(kind, w)| self.show(kind, "", w));

        // "Went" leads to "go", but "Haus" is a word by itself, though a form of "hausen" too.
        let size = articles.first().map_or(0, String::len);
        let mut less = Vec::new();
        if !form {
            let mut greater = Vec::new();
            for w in std::mem::take(&mut own.of) {
                let its = self.articles(&w, 1)?.first().map_or(0, String::len);
                if its > size { &mut greater } else { &mut less }.push(w);
            }
            own.of = greater;
        }
        // In a list of all forms they are its forms, and no words close to it.
        let few = card.len() <= CARD && !self.open.is_some_and(|o| o.forms());
        card.retain(|w| !again(w, &key));
        for w in first.into_iter().chain(own.under).chain(card.into_iter().filter(|_| few)).chain(less).filter(|w| w != word && !own.of.contains(w)) {
            self.show("card", "", w);
        }
        for inside in [false, true] {
            for l in all.iter().flat_map(|f| &f.links).filter(|l| l.inside == inside).take(SHOWN) {
                if let Some(w) = self.word(&l.word).filter(|w| !self.open.is_some_and(|o| o.roots.habits.linked.contains(&fold(w)))) {
                    self.show("link", "", w);
                }
            }
        }
        if !own.of.is_empty() {
            // The words it is a form of come before everything.
            let list = &mut self.groups.list;
            for g in list.iter_mut() {
                g.parts.iter_mut().for_each(|p| p.1.retain(|w| !own.of.contains(w)));
                g.parts.retain(|p| !p.1.is_empty());
            }
            list.retain(|g| !g.parts.is_empty());
            let mut card = list.iter().position(|g| g.kind == "card").map_or(Group { kind: "card", parts: vec![(String::new(), vec![])] }, |i| list.remove(i));
            card.parts[0].1.splice(0..0, own.of);
            list.insert(0, card);
        }
        Ok(Some(shown))
    }

    fn read(&self, html: &str, word: &str) -> Facts {
        rel::read(short(html), word, self.open.map_or_else(Custom::default, |o| o.roots.habits.custom()), &mut |w| self.word(w).is_some())
    }

    fn ties(&self) -> &[ties::Part] {
        self.open.and_then(|o| o.ties.as_deref()).unwrap_or(&[])
    }

    /// Articles that name a folded word written in a way that is wanted, with their notes.
    fn named(&self, key: &str, wanted: impl Fn(Spelling) -> bool) -> Result<Vec<(u32, u8)>> {
        let mut out = Vec::new();
        for part in self.ties() {
            let found = part.find(ties::key(Space::Named, key), 1000)?;
            out.extend(found.into_iter().map(|(n, note)| (n, unspelled(note))).filter(|(_, (_, s))| wanted(*s)).map(|(n, (note, _))| (n, note)));
        }
        Ok(out)
    }

    /// Whether a word may be of one of these parts of speech: a noun is not explained by an adverb.
    fn fits(&self, word: &str, of: &HashSet<u8>) -> Result<bool> {
        if of.is_empty() {
            return Ok(true);
        }
        let mut all = Vec::new();
        for html in self.articles(word, 4)? {
            // It stands near the beginning.
            let mut end = html.len().min(3000);
            while !html.is_char_boundary(end) {
                end -= 1;
            }
            all.push(rel::read(&html[..end], word, Custom::default(), &mut |_| false));
        }
        let its = classes(&all);
        Ok(its.is_empty() || !its.is_disjoint(of))
    }

    /// Words of a page that lists words on one subject.
    fn topic(&mut self, page: &str, name: &str, own: &str) -> Result<()> {
        let mut words = Vec::new();
        let mut name = name.to_string();
        let mut grouped = false;
        for html in self.articles(page, 4)? {
            if let Some((group, of)) = rel::listed(short(&html), own) {
                (name, words, grouped) = (format!("{name}: {group}"), of, true);
                break;
            }
            let facts = self.read(&html, page);
            // An article with links in its sentences is no list.
            if facts.link_lines * 2 >= facts.lines {
                words.extend(facts.links.into_iter().map(|l| l.word).chain(facts.rels.into_iter().map(|r| r.word)));
            }
        }
        if !grouped && words.iter().filter(|w| fold(w) != own).count() < 4 {
            self.show("see", "", page.to_string());
            return Ok(());
        }
        for w in words.iter().take(SHOWN) {
            if let Some(w) = self.word(w) {
                self.show("topic", &name, w);
            }
        }
        Ok(())
    }

    /// Words with the same translations.
    fn same(&mut self, all: &[Facts], own: &str, places: &[Place]) -> Result<()> {
        let Some(open) = self.open else { return Ok(()) };
        let mut pieces: Vec<rel::Meaning> = Vec::new();
        for m in all.iter().flat_map(|f| f.meanings(own, &open.roots)) {
            if !pieces.iter().any(|o| o.key == m.key) {
                pieces.push(m);
            }
        }
        // "Lock, stock and barrel" is not about a lock.
        let phrase = |fold: &str| fold.split(' ').count() > 2;
        // By word: the first translation it shares, how much all of them say together, and
        // whether one of them stands there by itself.
        let mut found: HashMap<u32, (usize, f32, bool)> = HashMap::new();
        for (i, m) in pieces.iter().enumerate().filter(|(_, m)| !(m.weak && phrase(own))).take(100) {
            let mut list = Vec::new();
            for part in self.ties() {
                list.extend(part.find(ties::key(Space::Said, &m.key), COMMON)?.into_iter().map(|(n, note)| (n, unspelled(note))));
            }
            if list.len() > COMMON {
                continue;
            }
            // "Already" and "beautiful" are "schon" and "schön" in German.
            let its = marks(&m.text);
            list.retain(|(_, (_, (marks, _)))| *marks == its);
            let rare = 1.0 / (1.0 + list.len() as f32).ln().max(0.7);
            for (n, (note, _)) in list {
                let (mine, other) = (class(m.pos), note >> 2);
                // "A town in Ukraine" and "a river in Ukraine" are not close.
                if (mine != 0 && other != 0 && mine != other) || (m.weak && note & 3 == WEAK) {
                    continue;
                }
                let says = rare * PLACES[turn(i, m.weak) as usize] * PLACES[(note & 3) as usize];
                let sum = found.entry(n).or_insert((i, 0.0, false));
                sum.1 += says;
                sum.2 |= note & 3 != WEAK;
            }
        }
        let mut rows: Vec<(usize, f32, u32, bool)> = found.iter().map(|(n, (i, says, sound))| (*i, *says, *n, *sound)).collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
        let (mut last, mut shown) = (usize::MAX, 0);
        for (i, _, n, sound) in rows {
            if i != last {
                (last, shown) = (i, 0);
            }
            if shown == 24 {
                continue;
            }
            if let Some(e) = self.live.words().get(n)?.filter(|e| e.fold != own && !places.contains(&e.loc) && (sound || !phrase(&e.fold))) {
                shown += 1;
                self.hint(&e.word, || Hint::Entry(n));
                self.show("same", &pieces[i].text, e.word);
            }
        }
        Ok(())
    }

    /// Words of one root. The headwords alone tell how likely two words are akin, and
    /// articles speak for the doubtful ones: one names the other word, or both have a
    /// translation with the same beginning.
    fn family(&mut self, key: &str, shown: &str, own_language: bool, own: &Own, all: &[Facts], others: &[String]) -> Result<()> {
        let (Some(open), Some(w)) = (self.open, letters(key)) else { return Ok(()) };
        /// How sure a word has to be when articles say nothing for it, and the least that
        /// they can help. Fitted on lists of derived words of twelve languages.
        const ALONE: f32 = 2.0;
        const LEAST: f32 = -2.0;
        /// How many words with another vowel are asked for, and how alike their translations have to
        /// be: for words of three consonants, and for longer ones or with a form of the other in the article.
        const VOWELS: usize = 24;
        const ALIKE: f32 = 1.9;
        const HELP: f32 = 1.4;
        const SHORTER: usize = 12;
        /// So many words with another vowel stand first in the list.
        const FIRST: usize = 3;
        /// Shorter words end others by chance.
        const ROOT: usize = 4;
        // With their help it may be less, but a small dictionary has not taught much.
        let taught = (open.count as f32 / 10_000.0).ln() / 6f32.ln();
        let enough = ALONE - 0.8 * taught.clamp(0.0, 1.0);
        // Two explanations seldom have a word in common, two translations often do: where nothing
        // speaks for a pair it means less in a dictionary of one language. And lists of derived
        // words seldom have "inconsiderable": words with another beginning are right more often
        // than the weights say, 93 of 100 from here on when read by eye.
        let alone = if own_language { 1.8 } else { ALONE };
        let back = |k: &family::Kin| family::common(&k.word, &w) < SHORT;
        let nothing = |k: &family::Kin| enough - if back(k) && !k.compound { 0.7 } else { alone };
        let habits = &open.roots.habits;
        let mut found = family::family(&open.roots.rules, self, &w, LEAST);
        found.sort_by(|a, b| b.sure.total_cmp(&a.sure));
        let mut mine = Speech::default();
        own.html.iter().zip(all).for_each(|(html, facts)| mine.add(html, facts, key, habits));
        let doubtful: Vec<String> = found.iter().filter(|k| k.sure < ALONE).map(|k| String::from_utf16_lossy(&k.word)).collect();
        let listened = SAID.lock().unwrap().is_some();
        let mut lines: Vec<(Vec<u16>, String)> = Vec::new();
        if listened {
            lines.extend(found.iter().filter(|k| k.sure >= ALONE).map(|k| (k.word.clone(), format!("{:?}\t{}\t{:.2}\t-\t-", k.way, k.compound as u8, k.sure))));
        }
        for (k, other) in found.iter_mut().filter(|k| k.sure < ALONE).zip(self.speeches(&doubtful, habits)?) {
            let named = other.names(&k.word, &w).max(mine.names(&w, &k.word)) - if k.compound { 0.5 } else { 0.0 };
            let said = mine.echoes(&other, family::common(&k.word, &w)) * if own_language { 0.6 } else { 1.0 };
            if listened {
                lines.push((k.word.clone(), format!("{:?}\t{}\t{:.2}\t{named:.2}\t{said:.2}", k.way, k.compound as u8, k.sure)));
            }
            let help = named.max(said) + 0.4 * named.min(said).max(0.0);
            k.sure += if help > 0.0 { help.max(nothing(k)) } else { nothing(k) };
        }
        found.retain(|k| k.sure >= enough);
        let rules = &open.roots.rules;
        let mut usual = family::usual(rules, self, &w, &mut found, enough);
        let beginning = |k: &family::Kin| w.len() > k.word.len() && w.ends_with(&k.word) && family::is_usual(rules, &w[..w.len() - k.word.len()], k.word.len(), 0.0);
        if !found.iter().any(|k| beginning(k)) {
            if let Some(word) = family::root(rules, self, &w, enough) {
                found.retain(|k| k.word != word);
                usual.insert(word.clone());
                found.push(family::Kin { word, sure: enough, way: family::Way::Before, compound: false });
            }
        }
        // "Befund" beside "befinden": here only the articles can tell.
        let mut turned = family::vowels(rules, self, &w);
        turned.retain(|k| !found.iter().any(|f| f.word == k.word));
        turned.dedup_by(|a, b| a.word == b.word);
        turned.truncate(VOWELS);
        let doubtful: Vec<String> = turned.iter().map(|k| String::from_utf16_lossy(&k.word)).collect();
        let one_root = |w: &[u16], mine: &Speech, k: &[u16], other: &Speech, short: f32| {
            let said = mine.echoes(other, family::common(k, w)) * if own_language { 0.6 } else { 1.0 };
            let near = || other.names(k, w).max(mine.names(w, k)) > 0.0;
            // "Hello" and "hell" are translations of "hallo" and "Hölle".
            let alike = match family::consonants(k).min(family::consonants(w)) {
                0..=2 => false,
                3 => said >= short || said >= HELP && near(),
                _ => said >= HELP,
            };
            // "Sich in Feindschaft befinden" explains "befeinden", and does not say where it comes from.
            alike || (other.has(w, own_language) || mine.has(k, own_language)) && !family::parted(rules, self, w, k)
        };
        let mut unsaid = Vec::new();
        for (mut k, other) in turned.into_iter().zip(self.speeches(&doubtful, habits)?) {
            k.sure = enough;
            if listened {
                let named = other.names(&k.word, &w).max(mine.names(&w, &k.word));
                let said = mine.echoes(&other, family::common(&k.word, &w)) * if own_language { 0.6 } else { 1.0 };
                lines.push((k.word.clone(), format!("{:?}\t{}\t-9\t{named:.2}\t{said:.2}", k.way, k.compound as u8)));
            }
            if one_root(&w, &mine, &k.word, &other, ALIKE) { &mut found } else { &mut unsaid }.push(k);
        }
        // "Состояние" and "данные осмотра" do not tell that they are of one root, but "finden" and "Fund" do.
        let shorter: Vec<(usize, [Vec<u16>; 2])> = unsaid.iter().enumerate()
            .flat_map(|(i, k)| family::without_beginning(rules, self, &w, &k.word).into_iter().map(move |p| (i, p))).take(SHORTER).collect();
        if !shorter.is_empty() {
            // Or "Befund" stands further down in the article, in a table or a remark at its end.
            let there: HashSet<Vec<u16>> = own.html.iter()
                .flat_map(|html| fulltext::words(&text::plain(short(html))).filter_map(|w| letters(&w.0)).collect::<Vec<_>>()).collect();
            let words: Vec<String> = shorter.iter().flat_map(|p| &p.1).map(|w| String::from_utf16_lossy(w)).collect();
            for ((i, [a, b]), said) in shorter.iter().zip(self.speeches(&words, habits)?.chunks(2)) {
                let k = &unsaid[*i];
                let inside = there.contains(&k.word) && (own_language || !mine.means.contains(&k.word)) && !family::parted(rules, self, &w, &k.word);
                // That both take the same beginning speaks for them too.
                if (inside || one_root(a, &said[0], b, &said[1], HELP)) && !found.iter().any(|f| f.word == k.word) {
                    found.push(k.clone());
                }
            }
        }
        // "Befingern" beside "befinden": nothing but letters speaks for it. That its explanation has "befindet" says nothing.
        let doubtful: Vec<Vec<u16>> = found.iter().filter(|k| matches!(k.way, family::Way::Turn | family::Way::Front) && (family::apart(rules, self, &w, &k.word) || family::parted(rules, self, &w, &k.word)))
            .map(|k| k.word.clone()).collect();
        let words: Vec<String> = doubtful.iter().map(|w| String::from_utf16_lossy(w)).collect();
        let apart: Vec<&Vec<u16>> = doubtful.iter().zip(self.speeches(&words, habits)?)
            .filter(|(k, other)| mine.echoes(other, family::common(k, &w)) <= 0.0).map(|(k, _)| k).collect();
        found.retain(|k| !apart.contains(&&k.word));
        // Compounds come after the words made of this one alone: there can be hundreds. "Brechen" stands before
        // "Abbruch" and "Ausbruch", and not where nobody looks.
        let first: Vec<Vec<u16>> = found.iter().filter(|k| k.way == family::Way::Vowel).take(FIRST).map(|k| k.word.clone()).collect();
        let place = |k: &family::Kin| (k.compound && k.word.len() > w.len(), first.iter().position(|f| *f == k.word).unwrap_or(FIRST));
        found.sort_by(|a, b| place(a).cmp(&place(b)).then(b.sure.total_cmp(&a.sure)));
        found.truncate(SHOWN);
        if let Some(all) = SAID.lock().unwrap().as_mut() {
            all.push(format!("#\t{}\t{key}\t{enough:.2}\t{}", self.live.path, own_language as u8));
            let kept: HashSet<&Vec<u16>> = found.iter().map(|k| &k.word).collect();
            all.extend(lines.iter().map(|(w, line)| format!("{}\t{line}\t{}", String::from_utf16_lossy(w), kept.contains(w) as u8)));
            let old: HashSet<&Vec<u16>> = lines.iter().map(|l| &l.0).collect();
            all.extend(found.iter().filter(|k| !old.contains(&k.word)).map(|k| format!("{}\tMore\t{}\t{:.2}\t-\t-\t1", String::from_utf16_lossy(&k.word), k.compound as u8, k.sure)));
        }
        let keys: Vec<String> = found.iter().map(|k| String::from_utf16_lossy(&k.word)).collect();
        let entries: Vec<Vec<(u32, Entry)>> = keys.iter().map(|k| self.entries_of(k).unwrap_or_default()).collect();
        let forms = self.only_forms(key, own, &keys, &entries)?;
        // Other words that differ from this one by marks alone. "Mütter" is a form of "Mutter".
        let mut others: Vec<&String> = others.iter().filter(|w| whole(w)).collect();
        let mut asked = false;
        for ((k, entries), _) in found.iter().zip(&entries).zip(forms).filter(|(_, form)| !form) {
            let back = back(k);
            let large = |w: &str| w.starts_with(char::is_uppercase);
            // "Rostand" and "stand", "Haltestellen" and "stellen". "Absehen" may have "absehen" beside it.
            let mut alike: Vec<(u32, Entry)>;
            let entries = if usual.contains(&k.word) {
                alike = entries.iter().filter(|e| large(&e.1.word) == large(shown)).cloned().collect();
                &alike
            } else if k.compound && back {
                // "Grün" may stand before "grün", which is in "tiefgrün".
                alike = entries.clone();
                alike.sort_by_key(|e| large(&e.1.word) != large(shown));
                &alike
            } else if k.way == family::Way::Vowel && entries.iter().any(|e| marks(&e.1.word) != marks(&entries[0].1.word)) {
                // "Gebären" beside "Geburt", and not "Gebaren".
                alike = self.nearest(entries, &mine, &w, k, habits);
                &alike
            } else {
                entries
            };
            let Some((word, same)) = self.written(entries, shown, back) else { continue };
            // The last part of a compound says what it is: "spezifisch" is not a kind of "Fisch".
            let (long, short) = if k.word.len() > w.len() { (word.as_str(), shown) } else { (shown, word.as_str()) };
            if k.compound && back && !large(long) && large(short) {
                continue;
            }
            let name = word.clone();
            // "Schonzeit" has nothing to do with "schön", but "häuslich" has with "Haus".
            if same || k.way == family::Way::Vowel {
                self.show("family", "", word);
            } else if !k.compound && k.sure >= ALONE {
                // "Förderlich" belongs to "fördern", where "fordern" is a word too.
                let theirs = |others: &[&String]| others.iter().any(|o| same_marks(&word, o, back));
                if theirs(&others) && !std::mem::replace(&mut asked, true) {
                    let mut of = Vec::new();
                    for o in &others {
                        of.push(self.own(o)?.of);
                    }
                    let mut of = of.into_iter();
                    others.retain(|_| of.next().is_none_or(|of| !of.iter().any(|w| w == shown)));
                }
                if !theirs(&others) {
                    self.show("family", "", word);
                }
            }
            // "Finden" in "befinden", and in "wiederfinden" too.
            let inside = !k.compound && k.word.len() >= ROOT && beginning(k);
            if inside && self.groups.seen[1].contains(&fold(&name)) && self.root.as_ref().is_none_or(|r| r.chars().count() > name.chars().count()) {
                self.root = Some(name);
            }
        }
        Ok(())
    }

    /// The entry of a folded word whose article has most in common with that of `w`.
    fn nearest(&self, entries: &[(u32, Entry)], mine: &Speech, w: &[u16], k: &family::Kin, habits: &Habits) -> Vec<(u32, Entry)> {
        const READ: usize = 4;
        let near = |e: &Entry| {
            let Ok(Article::Html(html)) = self.live.dict().and_then(|d| d.article(&e.word, e.loc)) else { return 0.0 };
            let mut other = Speech::default();
            other.add(&html, &rel::read(short(&html), &e.fold, Custom::default(), &mut |_| false), &e.fold, habits);
            mine.echoes(&other, family::common(&k.word, w)) + other.names(&k.word, w)
        };
        let best = entries.iter().filter(|e| self.main(e.0)).take(READ).map(|e| (near(&e.1), e)).reduce(|a, b| if b.0 > a.0 { b } else { a });
        best.map(|b| b.1.clone()).into_iter().collect()
    }

    /// What articles of folded words say, those of the first ones: reading is the slowest part
    /// of an answer.
    fn speeches(&self, words: &[String], habits: &Habits) -> Result<Vec<Speech>> {
        const ASKED: usize = 64;
        const PIECES: usize = 5;
        const BYTES: usize = 800_000;
        /// Words that are read before those that come after them, if unpacking is quick.
        const FIRST: usize = 24;
        let mut all: Vec<Speech> = words.iter().map(|_| Speech::default()).collect();
        let (mut places, mut pieces) = (Vec::new(), HashSet::new());
        let heavy = self.live.dict()?.heavy();
        for (i, w) in words.iter().enumerate().take(ASKED) {
            let mut entries = self.entries_of(w)?;
            entries.retain(|e| self.main(e.0));
            for (_, e) in entries.into_iter().take(ARTICLES) {
                // Where unpacking takes long, only words in the pieces that the first ones need.
                if !heavy || pieces.len() < PIECES || pieces.contains(&e.loc.0) {
                    pieces.insert(e.loc.0);
                    places.push((e.loc, i, e));
                }
            }
        }
        // Neighbours in the file are unpacked together.
        places.sort_by_key(|p| (if heavy { 0 } else { p.1 / FIRST }, p.0, p.1));
        let mut read = 0;
        for (_, i, e) in places {
            if read > BYTES {
                break;
            }
            let mut found = Vec::new();
            let _ = self.live.follow(&e, &mut HashSet::new(), &mut found, 0);
            for html in found.iter().take(4) {
                read += html.len();
                let facts = rel::read(short(html), &words[i], Custom::default(), &mut |_| false);
                all[i].add(html, &facts, &words[i], habits);
            }
        }
        Ok(all)
    }

    /// Which words of a family have an article that only says whose form they are: "adverbial
    /// participle of glow". The list of forms knows them too, as it knows "building", a word by itself.
    fn only_forms(&self, key: &str, own: &Own, keys: &[String], entries: &[Vec<(u32, Entry)>]) -> Result<Vec<bool>> {
        /// Articles that are read, and words at the beginning of one.
        const ASKED: usize = 24;
        const FIRST: usize = 12;
        let mut of: HashMap<Place, &str> = own.places.iter().map(|p| (*p, key)).collect();
        for (key, entries) in keys.iter().zip(entries) {
            entries.iter().filter(|e| self.main(e.0)).for_each(|e| _ = of.entry(e.1.loc).or_insert(key));
        }
        let mut asked = 0;
        let mut out = Vec::new();
        for (key, entries) in keys.iter().zip(entries) {
            let whose: Vec<&str> = entries.iter().filter(|e| !self.main(e.0)).filter_map(|e| of.get(&e.1.loc).copied()).filter(|w| w != key).collect();
            let mut only = false;
            if let (Some((_, e)), false, true) = (entries.iter().find(|e| self.main(e.0)), whose.is_empty(), asked < ASKED) {
                asked += 1;
                if let Ok(Article::Html(html)) = self.live.dict().and_then(|d| d.article(&e.word, e.loc)) {
                    only = rel::opening(short(&html), key, FIRST).iter().take(FIRST).any(|w| whose.contains(&w.as_str()));
                }
            }
            out.push(only);
        }
        Ok(out)
    }

    /// How a word is written, and whether what it shares with another one has the same marks there.
    fn written(&self, found: &[(u32, Entry)], other: &str, back: bool) -> Option<(String, bool)> {
        let mut whole = found.iter().filter(|e| self.main(e.0)).map(|e| &e.1).filter(|w| whole(&w.word)).peekable();
        let first = *whole.peek()?;
        let best = whole.find(|w| same_marks(&w.word, other, back));
        Some((best.unwrap_or(first).word.clone(), best.is_some()))
    }

    /// Headwords with the word in them.
    fn phrases(&mut self, key: &str, others: &[String]) -> Result<()> {
        if key.chars().count() < 2 {
            return Ok(());
        }
        // "Wenn schon, denn schon" is not about "schön": that is another word here.
        let marked = |phrase: &str| {
            let mut parts = phrase.split(|c: char| !is_word(c)).filter(|w| fold(w) == key).peekable();
            parts.peek().is_none() || parts.any(|w| others.iter().all(|o| !same_marks(o, w, false)))
        };
        let mut found: Vec<(String, String)> = Vec::new();
        let start = format!("{key} ");
        self.live.words().prefix(&start, |e| {
            found.push((e.fold.into(), e.word.into()));
            found.len() < 300
        })?;
        if let Some(inner) = self.live.inner() {
            let mut looked = 0;
            inner.prefix(key, |e| {
                looked += 1;
                if e.fold == key || e.fold.starts_with(&start) {
                    found.push((fold(e.word), e.word.into()));
                }
                looked < 5000 && found.len() < 600
            })?;
        }
        found.retain(|f| !rel::shared::is_page(&f.1));
        // "Voilé, ée" and "Bank, die" are words with their grammar.
        found.retain(|f| f.1.split_once(", ").is_none_or(|(_, end)| end.chars().filter(|c| c.is_alphabetic()).count() > 4 || end.contains(' ')));
        found.sort_by_cached_key(|f| (f.0.split(' ').count(), f.0.chars().count(), f.0.clone()));
        found.dedup_by(|a, b| a.0 == b.0);
        // "Kessem Vater" is a form of "kesser Vater".
        let told = self.open.is_some_and(|o| o.roots.mains.told());
        for (key, w) in found.into_iter().take(200) {
            if (!told || self.look(&key, None).is_some_and(|w| w.1)) && (others.is_empty() || marked(&w)) {
                self.show("phrase", "", w);
            }
        }
        Ok(())
    }
}

/// Translations and definitions of any kind, whatever the dictionary is.
struct Nothing;
impl Manner for Nothing {
    fn own(&self) -> bool {
        false
    }
    fn apart(&self) -> bool {
        false
    }
    fn prose(&self) -> bool {
        false
    }
    fn known(&self, _: &str) -> rel::Known {
        rel::Known::No
    }
}

/// Words at the beginning of an article that may speak for a word of the same root.
const WORDS: usize = 30;

/// What articles of a word can say of its root.
#[derive(Default)]
struct Speech {
    /// The first words of the text and their places in it.
    words: Vec<(Vec<u16>, usize)>,
    /// The longest words of translations.
    said: Vec<Vec<u16>>,
    /// All words of short translations.
    means: Vec<Vec<u16>>,
}
impl Speech {
    fn add(&mut self, html: &str, facts: &Facts, word: &str, habits: &Habits) {
        let usual = |w: &str| habits.usual.iter().any(|u| u == w);
        let words = rel::opening(html, word, WORDS).into_iter().enumerate().filter(|(_, w)| !usual(w));
        self.words.extend(words.filter_map(|(i, w)| Some((letters(&w)?, i))));
        self.words.extend(facts.below.iter().filter_map(|w| Some((letters(&fold(w))?, WORDS))));
        // "Etc." and "signifie" stand in articles of all words, and "--Shak." or "Bossuet" only
        // tell whose words were before.
        let tells = |m: &rel::Meaning| !(habits.own && m.weak && m.text.starts_with(char::is_uppercase));
        let longest = |m: rel::Meaning| {
            let (w, letters) = m.key.split(' ').filter_map(|w| Some((w, letters(w)?))).max_by_key(|w| w.1.len())?;
            (!usual(w)).then_some(letters)
        };
        let meanings: Vec<rel::Meaning> = facts.meanings(word, &Nothing).into_iter().filter(tells).take(8).collect();
        let short = meanings.iter().filter(|m| m.key.split(' ').count() < 3);
        self.means.extend(short.flat_map(|m| m.key.split(' ')).filter_map(letters));
        self.said.extend(meanings.into_iter().filter_map(longest));
    }

    /// How much it says for a word that a translation of it begins as one of this word does:
    /// "ужас" and "ужасный". Loanwords share a beginning by chance, and in the translation
    /// too: "апокопа" and "апокриф" have no more in common than the words themselves have.
    fn echoes(&self, other: &Speech, same: usize) -> f32 {
        let share = |x: &[u16], y: &[u16]| {
            let both = family::common(x, y);
            if both < 4 && both < x.len().max(y.len()) {
                return 0.0;
            }
            let part = 2.0 * both as f32 / (x.len() + y.len()) as f32;
            (6.0 * (part - 0.55) + if both > same { 0.8 } else { 0.0 }).min(2.0)
        };
        self.said.iter().flat_map(|x| other.said.iter().map(move |y| share(x, y))).fold(0.0, f32::max)
    }

    /// Whether the article begins with something about this word: "p. p. of sing". The "hell"
    /// that "Hölle" is translated with is a word of the other language, and not "hell".
    fn has(&self, other: &[u16], own_language: bool) -> bool {
        self.words.iter().any(|(w, _)| w == other) && (own_language || !self.means.iter().any(|w| w == other))
    }

    /// How much it says for the other word that the article of `of` has it, or has
    /// something nearer to it than `of` itself: a form of it.
    fn names(&self, of: &[u16], other: &[u16]) -> f32 {
        let same = family::common(of, other);
        let least = if same < SHORT { other.len() - 1 } else { other.len().saturating_sub(3).max(same.min(other.len() - 1) + 1) };
        let says = |(t, at): &(Vec<u16>, usize)| match () {
            _ if t == of => 0.0,
            _ if t == other => if *at < 12 { 3.2 } else { 2.4 },
            // Its own forms are not told from it by the letters they share.
            _ if family::common(t, of) > family::common(t, other) => 0.0,
            _ if family::common(t, other) >= least.max(SHORT) && t.len() <= other.len() + 2 => 1.4,
            _ => 0.0,
        };
        self.words.iter().map(says).fold(0.0, f32::max)
    }
}

/// Whether two words have the same marks over the letters they share: "Fähre" and "fahren"
/// do not. The dots of "ё" are often left out and tell nothing.
fn same_marks(a: &str, b: &str, back: bool) -> bool {
    let signs = |w: &str| -> Vec<char> {
        let w = w.chars().filter(|c| c.is_alphabetic()).flat_map(char::to_lowercase).map(|c| if c == 'ё' { 'е' } else { c });
        if back { w.rev().collect() } else { w.collect() }
    };
    let bare = |c: char| fold(c.encode_utf8(&mut [0; 4]));
    let (a, b) = (signs(a), signs(b));
    a.iter().zip(&b).find(|(a, b)| a != b).is_none_or(|(a, b)| bare(*a) != bare(*b))
}

impl Headwords for Near<'_> {
    fn beginning(&self, word: &[u16], f: &mut dyn FnMut(&[u16])) {
        /// Entries that are gone through.
        const CROWD: usize = 12_000;
        let mut n = SHORT.min(word.len());
        while n < word.len() && self.live.words().about(&String::from_utf16_lossy(&word[..n])).is_ok_and(|n| n > CROWD) {
            n += 1;
        }
        let with = &word[..n];
        let kept = self.beginnings.borrow().get(with).cloned();
        let list = kept.unwrap_or_else(|| {
            let mut words = Words::default();
            let _ = self.live.words().keys(&String::from_utf16_lossy(with), |n, k| {
                if let Some(w) = letters(bare(k)).filter(|_| self.main(n)) {
                    words.push(&w);
                }
            });
            let words = Rc::new(words);
            self.beginnings.borrow_mut().insert(with.to_vec(), words.clone());
            words
        });
        (0..list.len()).for_each(|i| f(list.get(i)));
    }
    fn under(&self, stem: &[u16], f: &mut dyn FnMut(&[u16])) {
        const CROWD: usize = 4000;
        let stem = String::from_utf16_lossy(stem);
        if self.live.words().about(&stem).is_ok_and(|n| n <= CROWD) {
            let _ = self.live.words().keys(&stem, |n, k| {
                if let Some(w) = letters(bare(k)).filter(|_| self.main(n)) {
                    f(&w);
                }
            });
        }
    }
    fn ending(&self, with: &[u16], most: usize, f: &mut dyn FnMut(&[u16])) -> usize {
        self.open.map_or(0, |o| o.roots.ending(with, most, f).unwrap_or(0))
    }
    fn has(&self, word: &[u16]) -> bool {
        self.look(&String::from_utf16_lossy(word), None).is_some_and(|w| w.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two dictionaries know the compounds of "Bruch", and only one of them says that "brechen" is of the same root.
    #[test]
    fn what_one_dictionary_names_early_stays_near_the_top() {
        let list = |kind: &'static str, words: &[&str]| vec![Group { kind, parts: vec![(String::new(), words.iter().map(|w| w.to_string()).collect())] }];
        let compounds = ["Abbruch", "Aufbruch", "Ausbruch", "Einbruch", "Umbruch", "Steinbruch", "Schiffbruch", "Ehebruch", "Wortbruch", "Rohrbruch", "Dammbruch", "Beinbruch"];
        let first = [&["brechen"], &compounds[..], &["Kniebruch"]].concat();
        let order = |kind: &'static str| joined(vec![list(kind, &first), list(kind, &compounds)]).remove(0).parts.remove(0).1;
        let family = order("family");
        assert!(family.iter().position(|w| w == "brechen").unwrap() < 12, "{family:?}");
        assert_eq!((&family[0][..], &family[13][..]), ("Abbruch", "Kniebruch"));
        // Among words of a like meaning only the number of dictionaries counts.
        assert_eq!(order("syn")[12], "brechen");
    }
}
