//! The webs of all languages as the app makes them: one step at a time, when no dictionary waits for files of its own.
//! First what each language can tell the others, then one web after another. Each is kept as soon as it is there. The
//! ones that are there already answer until then.

use super::*;
use super::elsewhere::{Elsewhere, With};
use super::settle::Settling;
use super::stated::{self, Book, Trust};
use super::whole::{self, Pages};
use crate::crew::cores;
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, VecDeque}, sync::atomic::AtomicBool};

/// What is known of the webs, as JSON.
const NOTES: &str = "webs.json";
/// Webs of another version are made anew. No dictionary has to be prepared again for that.
const VERSION: u32 = 12;
/// When the app has gone away so many times at the same piece of work, that is left out until something new comes.
const TRIES: u32 = 5;
/// So many words are looked at in one step, and so many where memory is short.
const SOME: [usize; 2] = [60_000, 20_000];
/// In bytes. The first one stays free, so that the system does not close the app, and with less than the second one memory is short. With
/// less than the third one a step that goes on is given up.
const FREE: [u64; 3] = [400 << 20, 1500 << 20, 200 << 20];
/// What a language takes at most while its web is made, in bytes: for each word, for each fact, and for each pair of words that
/// dictionaries link. Then the same where others only learn from it. Measured with 287 dictionaries, see docs/SHARED.md.
const TAKES: [[u64; 3]; 2] = [[750, 45, 0], [60, 20, 30]];
/// What a web takes however few words it has.
const LEAST: u64 = 30 << 20;
/// The same before it is read: for each word with an article, and for each byte of what a dictionary says.
const GUESS: [[u64; 2]; 2] = [[250, 8], [60, 4]];

/// So many dictionaries without the word are added to those that a language has.
const DOUBT: f32 = 3.0;
/// A language that nobody can name is most likely one of the others, so its claim is so much less.
const NAMELESS: f32 = 0.5;

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
struct Lang {
    /// The dictionaries that its web was made of, as their files are named.
    with: BTreeSet<String>,
    /// Ids of those that have words of the language.
    own: BTreeSet<String>,
    /// There is a web, not only too few words for one.
    made: bool,
    /// See [`doubted`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    doubted: BTreeMap<String, Vec<u8>>,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Notes {
    version: u32,
    /// Dictionaries that every web has which could have them.
    seen: BTreeSet<String>,
    langs: BTreeMap<String, Lang>,
    /// The piece of work that was begun last and how many times, and those that are left out.
    at: (String, u32),
    skip: BTreeSet<String>,
    /// How many times others were begun and the app went away in the middle of them.
    #[serde(default)]
    tries: BTreeMap<String, u32>,
    /// Languages that there was too little memory for, and how much they need.
    short: BTreeMap<String, u64>,
    /// All is done with the webs that are there, see [`Elsewhere`] and [`Settling`], or how much memory that needs if there was too little.
    #[serde(default)]
    beside: bool,
    #[serde(default)]
    wants: u64,
}
/// How much of a claim a language has to a word that `n` of its dictionaries have, `many` altogether. Not their number tells that: "pater" is in hundreds of
/// English dictionaries and in six Latin ones, but there are no more than thirteen of these. A single dictionary tells little, so some are added that lack it.
pub(super) fn claim(lang: &str, n: f32, many: usize) -> f32 {
    n / (many as f32 + DOUBT) * if lang.starts_with(OWN) { NAMELESS } else { 1.0 }
}
impl Notes {
    /// The languages with a web that a dictionary has words of.
    pub(super) fn of(&self, id: &str) -> Vec<&str> {
        self.langs.iter().filter(|l| l.1.made && l.1.own.contains(id)).map(|l| &l.0[..]).collect()
    }
    /// How many dictionaries have words of a language.
    pub(super) fn many(&self, lang: &str) -> usize {
        self.langs.get(lang).map_or(0, |l| l.own.len())
    }
    /// How many of these do.
    pub(super) fn among(&self, lang: &str, ids: &HashSet<String>) -> usize {
        self.langs.get(lang).map_or(0, |l| l.own.iter().filter(|id| ids.contains(*id)).count())
    }
    /// The languages whose dictionaries come to so much together, as `size` has each of them.
    pub(super) fn sum(&self, size: impl Fn(&str, &str) -> usize, least: usize) -> BTreeSet<String> {
        let enough = |(lang, l): &(&String, &Lang)| l.own.iter().scan(0, |sum, id| { *sum += size(lang, id); Some(*sum) }).any(|sum| sum >= least);
        self.langs.iter().filter(enough).map(|l| l.0.clone()).collect()
    }
    /// Which part of them these are.
    pub(super) fn share(&self, lang: &str, ids: &[&str]) -> f32 {
        self.langs.get(lang).map_or(0.0, |l| ids.iter().filter(|id| l.own.contains(**id)).count() as f32 / l.own.len().max(1) as f32)
    }
    /// The language that most of these dictionaries have words of.
    pub(super) fn main(&self, ids: &[&str]) -> Option<&str> {
        let many = |l: &Lang| ids.iter().filter(|id| l.own.contains(**id)).count();
        self.langs.iter().map(|(name, l)| (many(l), &name[..])).filter(|l| l.0 > 0).rev().max_by_key(|l| l.0).map(|l| l.1)
    }
    /// The kinds of places where a dictionary names words for other reasons than that they are akin.
    pub(super) fn doubted(&self, lang: &str, id: &str) -> &[u8] {
        self.langs.get(lang).and_then(|l| l.doubted.get(id)).map_or(&[], |d| d)
    }
    pub(super) fn has(&self, lang: &str, id: &str) -> bool {
        self.langs.get(lang).is_some_and(|l| l.own.contains(id))
    }
    /// The languages that have a web, in their order.
    pub(super) fn made(&self) -> Vec<String> {
        self.langs.iter().filter(|l| l.1.made).map(|l| l.0.clone()).collect()
    }
}
/// The language whose web is being made.
struct Now {
    lang: String,
    ready: Ready,
    /// How many pieces its words are looked through in, and how many of them are done.
    parts: usize,
    at: usize,
    pairs: Vec<Vec<u64>>,
    /// What the first look has found and what that teaches, when it is over.
    first: Option<(Rows, Learned)>,
    /// What it has told of the books that state origins.
    trust: Trust,
}
struct Work {
    /// All dictionaries that can be used. With others the work begins anew.
    names: BTreeSet<String>,
    dicts: Vec<Of>,
    /// Those that others are still to learn from, and those that need a web.
    first: VecDeque<String>,
    langs: VecDeque<String>,
    akin: Akins,
    now: Option<Now>,
    /// Dictionaries that may have words of all languages, by their places in the list, and the one whose headings are being read. When all of
    /// them are, the languages are told.
    heads: VecDeque<usize>,
    pages: Option<(usize, Pages)>,
    told: bool,
    /// Dictionaries that may state origins and are not read yet, by their places in the list, and the one that is being read.
    books: Vec<usize>,
    book: Option<(usize, Book)>,
    /// All webs beside each other when they are there, and then each with its best known words, whether that has begun, and how much work both seem
    /// to be.
    beside: Option<Box<Elsewhere>>,
    settling: Option<Box<Settling>>,
    begun: bool,
    last: [f64; 2],
    /// Pieces of work: how many are done, and all.
    done: f64,
    all: f64,
}
#[derive(Default)]
pub(in crate::engine) struct State {
    work: Mutex<Option<Box<Work>>>,
    /// Something was begun since the app has started.
    began: AtomicBool,
    open: Mutex<Option<Arc<Notes>>>,
    /// The ones asked last at the end.
    webs: Mutex<Vec<(String, Arc<Web>)>>,
    pub(super) whole: whole::Open,
}
/// Webs that stay open.
const OPEN: usize = 4;
/// How much work it is to read a dictionary, to lay a web beside others, and to go through it once more, where making one is 2.
const BOOK: f64 = 0.3;
const BESIDE: f64 = 0.5;
const SETTLE: f64 = 0.3;
/// Dictionaries are looked at one after another for so long in one step.
const STEP: std::time::Duration = std::time::Duration::from_secs(1);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
pub(super) fn name_of(lang: &str) -> String {
    let safe: String = lang.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    format!("web-{safe}.web")
}

impl Engine {
    pub(super) fn notes(&self) -> Arc<Notes> {
        let mut open = lock(&self.related.web.open);
        open.get_or_insert_with(|| {
            let kept = || serde_json::from_slice::<Notes>(&io::read_all(&*self.store.get(NOTES)?).ok()?).ok();
            Arc::new(kept().filter(|n| n.version == VERSION).unwrap_or_else(|| Notes { version: VERSION, ..Notes::default() }))
        }).clone()
    }
    fn note(&self, change: impl FnOnce(&mut Notes)) -> Result<()> {
        let mut notes = (*self.notes()).clone();
        change(&mut notes);
        self.store.put(NOTES, &serde_json::to_vec(&notes).unwrap())?;
        *lock(&self.related.web.open) = Some(Arc::new(notes));
        Ok(())
    }
    /// The web of a language, if it can be read.
    pub(super) fn web_of(&self, lang: &str) -> Option<Arc<Web>> {
        let mut webs = lock(&self.related.web.webs);
        let i = match webs.iter().position(|w| w.0 == lang) {
            Some(i) => i,
            None => {
                let web = Web::open(self.store.get(&name_of(lang))?).ok()?;
                webs.push((lang.to_string(), Arc::new(web)));
                webs.len() - 1
            }
        };
        let kept = webs.remove(i);
        webs.push(kept);
        if webs.len() > OPEN {
            webs.remove(0);
        }
        webs.last().map(|w| w.1.clone())
    }
    /// How much memory webs may take now. None where nobody has to care.
    pub(super) fn spare(&self) -> Option<u64> {
        self.store.free().map(|free| free.saturating_sub(FREE[0]))
    }
    /// Whether a step that takes much has to stop.
    pub(super) fn tight(&self) -> bool {
        self.store.free().is_some_and(|free| free < FREE[2])
    }
    fn web_files(&self) -> Vec<String> {
        self.store.names().into_iter().filter(|n| n.starts_with("web-") && n.ends_with(".web")).collect()
    }
    /// How many bytes all webs take.
    pub(in crate::engine) fn web_room(&self) -> u64 {
        self.web_files().into_iter().chain(self.files_for("web")).map(|name| self.store.size(&name)).sum()
    }
    /// Deletes all webs. They are made anew when they are wanted again.
    pub(in crate::engine) fn clear_web(&self) {
        // Whoever makes one right now ends that step first.
        let mut work = lock(&self.related.web.work);
        *work = None;
        lock(&self.related.web.webs).clear();
        self.related.web.whole.clear();
        *lock(&self.related.web.open) = None;
        self.store.remove(NOTES);
        self.web_files().iter().for_each(|name| self.store.remove(name));
        self.files_for("web").for_each(|name| self.store.remove(&name));
    }
    /// Whether a piece of work may begin. It is put down that it does: nothing else tells what has brought the app down.
    fn begins(&self, piece: &str) -> Result<bool> {
        // The one before it is over, unless that was before the app went away.
        let over = self.related.web.began.swap(true, Relaxed);
        self.note(|n| {
            let (last, times) = std::mem::take(&mut n.at);
            if over {
                n.tries.remove(&last);
            } else if times > 0 {
                n.tries.insert(last, times);
            }
            n.at = (piece.into(), n.tries.get(piece).map_or(1, |n| n + 1));
            if n.at.1 > TRIES {
                n.skip.insert(piece.into());
            }
        })?;
        Ok(!self.notes().skip.contains(piece))
    }

    /// Goes on with the webs of all languages. Answers how much is done, and of which language. The stage is "web", "ready" when
    /// there is nothing to do, or "later" when memory is short. `again`: what was left out gets another try.
    pub(in crate::engine) fn weave_step(&self, again: bool) -> Result<Value> {
        let mut work = lock(&self.related.web.work);
        if again && !self.notes().skip.is_empty() {
            self.note(|n| (n.skip, n.at, n.tries, n.seen, n.beside) = Default::default())?;
        }
        let active: Vec<(Info, Arc<Live>)> = self.active().into_iter().filter(|(info, _)| !is_bank(info) && info.words < MOST && self.complete(info)).collect();
        let names: BTreeSet<String> = active.iter().map(|(info, _)| Self::cache_name(info, "")).collect();
        if work.as_ref().is_some_and(|w| w.names != names) {
            *work = None;
        }
        let answer = |w: &Work| {
            let part = w.now.as_ref().map_or(0.0, |n| (n.at + 1 + (n.parts + 1) * n.first.is_some() as usize) as f64 / (2 * n.parts + 3) as f64)
                + w.book.as_ref().map_or(0.0, |(_, b)| BOOK * b.part())
                + w.pages.as_ref().map_or(0.0, |(_, p)| BOOK * p.part())
                + w.beside.as_ref().map_or(0.0, |b| w.last[0] * b.part())
                + w.settling.as_ref().map_or(0.0, |s| w.last[1] * s.part());
            let lang = w.now.as_ref().map(|n| &n.lang).or(w.first.front()).or(w.langs.front()).filter(|l| !l.starts_with(OWN));
            json!({ "stage": "web", "done": ((w.done + part) / w.all).min(0.99), "lang": lang })
        };
        let ready = || {
            let notes = self.notes();
            json!({ "stage": "ready", "done": 1, "short": notes.short.keys().chain(notes.skip.iter().filter(|s| notes.langs.contains_key(*s))).filter(|l| !l.starts_with(OWN)).collect::<BTreeSet<_>>() })
        };
        let later = || Ok(json!({ "stage": "later", "done": 0 }));
        let mut room = self.spare();
        if room == Some(0) {
            self.store.give_back();
            room = self.spare();
        }
        let Some(w) = &mut *work else {
            let notes = self.notes();
            let beside = notes.beside || notes.made().is_empty() || notes.wants > 0 && !fits(notes.wants, room);
            if names.is_subset(&notes.seen) && beside && !notes.short.values().any(|need| fits(*need, room)) {
                return Ok(ready());
            }
            if room == Some(0) {
                return later();
            }
            let new = self.weave_begin(active, names, room)?;
            let told = answer(&new);
            *work = Some(Box::new(new));
            return Ok(told);
        };
        if room == Some(0) || w.beside.as_ref().is_some_and(|b| !fits(b.takes()[1], room)) {
            if let Some(b) = w.beside.take() {
                // The webs are of use without that too, and each by itself takes less.
                let need = b.takes()[0];
                self.note(|n| (n.wants, n.at) = (need.max(n.wants / 2 * 3).max(1), Default::default()))?;
                drop(b);
                self.store.give_back();
                w.done += w.last[0];
                w.settling = self.settle_begin(self.notes().made()).map(Box::new);
                return Ok(answer(w));
            }
            if let Some(s) = w.settling.take() {
                self.note(|n| (n.wants, n.at) = (s.needs().max(n.wants / 2 * 3).max(1), Default::default()))?;
                drop(s);
                *work = None;
                self.store.give_back();
                return Ok(ready());
            }
            if w.book.take().is_some() {
                self.store.give_back();
                w.done += BOOK;
                return Ok(answer(w));
            }
            // One language less may be enough. The webs that are done stay.
            let Some(now) = w.now.take() else {
                *work = None;
                self.store.give_back();
                return later();
            };
            self.gives_up(w, &now.lang, takes(&now.ready, true))?;
            return Ok(answer(w));
        }
        match self.weave_on(w, room.is_some_and(|r| r + FREE[0] < FREE[1])) {
            Ok(true) => {
                let told = answer(w);
                Ok(told)
            }
            other => {
                // Everything is there, or it cannot go on.
                *work = None;
                self.store.give_back();
                other.map(|_| ready())
            }
        }
    }
    /// A language that there is too little memory for. An old web is better than none.
    fn gives_up(&self, w: &mut Work, lang: &str, need: u64) -> Result<()> {
        self.store.give_back();
        let (made, before) = (self.notes().langs.get(lang).is_some_and(|l| l.made), self.notes().short.get(lang).copied());
        self.woven(w, lang, made, None)?;
        // It was not enough for it the last time either.
        self.note(|n| _ = n.short.insert(lang.into(), need.max(before.unwrap_or(0) / 2 * 3)))?;
        w.done += 2.0;
        Ok(())
    }

    /// What is known of a language out of as many of its dictionaries as there is memory for, those first that have the most to say. An
    /// error is how much memory it needs, or 0 if there are too few words.
    fn as_fits(&self, dicts: &[Of], lang: &str, akin: &Akins, whole: bool, threads: usize) -> std::result::Result<Ready, u64> {
        let Some(room) = self.spare() else { return self.prepare(dicts, lang, akin, whole, threads).ok_or(0) };
        // The app has gone away in the middle of it: it took too much, or too long. With half of the room it takes less of both.
        let room = room >> self.notes().at.1.saturating_sub(1).min(8);
        let mut all: Vec<(u64, u64, &Of)> = dicts.iter().filter(|d| d.from == lang || d.to == lang).map(|d| {
            let size = |kind: &str| self.store.size(&Self::cache_name(&d.info, kind));
            let texts = Some(size("says")).filter(|s| *s > 0).unwrap_or_else(|| (0..).map(|i| size(&format!("ties{i}"))).take_while(|s| *s > 0).sum());
            let words = if d.from == lang { self.open_files(&d.info, &d.live).map_or(0, |o| o.count as u64) } else { 0 };
            // Of a dictionary of all languages only this part is of the language.
            let part = |n: u64| (n as f64 * d.part_of()) as u64;
            let (texts, words) = (part(texts), part(words));
            let [word, byte] = GUESS[!whole as usize];
            (texts, words * word + texts * byte, d)
        }).collect();
        all.sort_by_key(|a| std::cmp::Reverse(a.0));
        // The next one of the same other language has less to add.
        let mut many: HashMap<&str, u64> = HashMap::new();
        for (worth, _, d) in &mut all {
            let n = many.entry(if d.from == lang { &d.to } else { &d.from }).or_default();
            *n += 1;
            *worth /= *n;
        }
        all.sort_by_key(|a| std::cmp::Reverse(a.0));
        // How much more or less it takes than it seemed, and the most that has turned out to fit.
        let (mut more, mut best): (f64, Option<(u64, Vec<bool>)>) = (1.0, None);
        for last in [false, false, false, true] {
            let (mut rest, mut some) = (room as f64 / more, vec![false; all.len()]);
            // The words are those of its own dictionaries, so most of the room is for them.
            for (own, keep) in [(true, 0.3 * rest), (false, 0.0), (true, 0.0)] {
                for (a, there) in all.iter().zip(&mut some).filter(|(a, there)| !**there && (a.2.from == lang) == own) {
                    *there = a.1 as f64 <= rest - keep;
                    rest -= if *there { a.1 as f64 } else { 0.0 };
                }
            }
            if let Some(b) = best.take_if(|_| last) {
                some = b.1;
            }
            let again = best.as_ref().is_some_and(|b| b.1 == some);
            let of: Vec<Of> = all.iter().zip(&some).filter(|a| *a.1).map(|a| a.0.2.clone()).collect();
            let guess: u64 = all.iter().zip(&some).filter(|a| *a.1).map(|a| a.0.1).sum();
            if !of.iter().any(|d| d.from == lang) {
                break;
            }
            let Some(r) = self.prepare(&of, lang, akin, whole, threads) else {
                if of.len() == all.len() { return Err(0) } else { break }
            };
            let need = takes(&r, whole);
            done(&format!("{lang}: {} of {} dictionaries need {} MB, there are {}", of.len(), all.len(), need >> 20, room >> 20));
            if need <= room && (last || again || of.len() == all.len() || need * 2 >= room) {
                return Ok(r);
            }
            drop(r);
            self.store.give_back();
            if need <= room && best.as_ref().is_none_or(|b| need > b.0) {
                best = Some((need, some));
            }
            more = if need > room { 1.1 } else { 1.0 } * need as f64 / guess.max(1) as f64;
        }
        let least = all.iter().filter(|a| a.2.from == lang).map(|a| a.1).min().unwrap_or(0);
        Err(((least as f64 * more) as u64).max(room + 1))
    }

    fn weave_begin(&self, active: Vec<(Info, Arc<Live>)>, names: BTreeSet<String>, room: Option<u64>) -> Result<Work> {
        let dicts: Vec<Of> = active.into_iter().map(|(info, live)| Of::new(info, live)).collect();
        let heads: VecDeque<usize> = (0..dicts.len()).filter(|i| self.is_unseen(&dicts[*i])).collect();
        // Nobody knows yet how many webs it will be.
        let all = 1.0 + dicts.len() as f64 + heads.len() as f64;
        let mut work = Work { names, dicts, first: Default::default(), langs: Default::default(), akin: Akins::new(), now: None, heads, pages: None, told: false, books: vec![], book: None, beside: None, settling: None, begun: false, last: [0.0; 2], done: 0.0, all };
        if work.heads.is_empty() {
            self.weave_told(&mut work, room)?;
        }
        Ok(work)
    }
    /// Tells of which languages the dictionaries are and what there is to do.
    fn weave_told(&self, w: &mut Work, room: Option<u64>) -> Result<()> {
        w.told = true;
        let mut dicts = std::mem::take(&mut w.dicts);
        if !self.begins("languages")? {
            return Ok(());
        }
        self.tell_languages(&mut dicts, threads());
        let notes = self.notes();
        let mut need: Vec<(usize, String)> = Vec::new();
        let all: BTreeSet<&str> = dicts.iter().map(|d| &d.from[..]).filter(|l| !l.is_empty()).collect();
        for lang in all {
            let old = notes.langs.get(lang);
            // One that cannot be read is as good as none.
            let more = notes.short.get(lang).is_some_and(|need| fits(*need, room)) || old.is_some_and(|o| o.made) && self.web_file(lang).is_none();
            if more || !with(&dicts, lang).with.iter().all(|d| old.is_some_and(|o| o.with.contains(d))) {
                need.push((dicts.iter().filter(|d| d.from == lang).count(), lang.to_string()));
            }
        }
        // Those with the most to tell come first.
        need.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let langs: VecDeque<String> = need.into_iter().map(|n| n.1).collect();
        let near = |d: &Of| [(&d.from, &d.to), (&d.to, &d.from)].iter().any(|p| langs.contains(p.0) && !p.1.is_empty());
        let first: BTreeSet<&String> = dicts.iter().filter(|d| near(d)).flat_map(|d| [&d.from, &d.to]).filter(|l| dicts.iter().any(|d| d.from == **l)).collect();
        w.first = first.into_iter().filter(|l| !l.is_empty()).cloned().collect();
        w.books = (0..dicts.len()).filter(|i| langs.contains(&dicts[*i].from) && self.is_unread(&dicts[*i])).collect();
        // Not all of these will be read, but each one is gone through.
        let lone = dicts.iter().filter(|d| !d.from.is_empty() && !d.to.is_empty() && d.from != d.to && self.lone(&d.info).is_none()).count();
        let webs = notes.langs.keys().chain(&langs).collect::<BTreeSet<_>>().len() as f64;
        w.last = [BESIDE * webs + BOOK * lone as f64, SETTLE * webs];
        w.done += 1.0;
        w.all = w.done + w.first.len() as f64 + 2.0 * langs.len() as f64 + BOOK * w.books.len() as f64 + w.last.iter().sum::<f64>();
        (w.langs, w.dicts) = (langs, dicts);
        Ok(())
    }
    /// Looks for dictionaries of all languages and reads their headings, as long as there are some.
    fn weave_heads(&self, w: &mut Work, threads: usize) -> Result<()> {
        if let Some((i, pages)) = &mut w.pages {
            let more = self.read_pages(&w.dicts[*i], pages, threads);
            if !matches!(more, Ok(true)) {
                if more.is_err() {
                    self.is_ordinary(&w.dicts[*i])?;
                }
                (w.pages, w.done) = (None, w.done + BOOK);
            }
            return Ok(());
        }
        // Most are ordinary ones, and that is soon found.
        let since = Instant::now();
        while let Some(i) = w.heads.pop_front() {
            let d = &w.dicts[i];
            let pages = if self.begins(&whole::file_of(d))? { self.begin_pages(d).ok().flatten() } else { None };
            w.done += 1.0;
            match pages {
                Some(pages) => {
                    w.all += BOOK;
                    w.pages = Some((i, pages));
                    break;
                }
                None => self.is_ordinary(d)?,
            }
            if since.elapsed() >= STEP {
                break;
            }
        }
        Ok(())
    }

    /// Does the next piece and answers whether there was one.
    fn weave_on(&self, w: &mut Work, short: bool) -> Result<bool> {
        let threads = threads();
        if !w.told {
            if w.pages.is_none() && w.heads.is_empty() {
                self.weave_told(w, self.spare())?;
            } else {
                self.weave_heads(w, threads)?;
            }
            return Ok(true);
        }
        let [one, _, _, four, five, six, _, eight, nine, _] = Trees::own();
        if let Some(now) = &mut w.now {
            let (t, n) = (&now.ready.tongue, now.ready.tongue.words.len());
            if now.at < now.parts {
                let among = (n * now.at / now.parts) as u32..(n * (now.at + 1) / now.parts) as u32;
                let told = self.told_of(&now.ready, &now.lang, &w.akin, &among, threads);
                now.pairs.extend(match &now.first {
                    None => share(threads, among.len(), 64, Vec::new, |pairs, i| {
                        let i = among.start + i as u32;
                        t.look(i, &told, |_| true, &mut |item| {
                            let p = t.guard(i, item.word, one.part(&item.x).max(t.rooted(i, item.word)));
                            if p >= net::AKIN {
                                pairs.push(Rows::pack(i, item.word, p, item.hints));
                            }
                        });
                    }).into_iter().map(trimmed).collect(),
                    Some((rows, learned)) => again(t, rows, learned, &told, [four, five], &among, threads),
                });
                now.at += 1;
                return Ok(true);
            }
            // What the first look has found takes much room, and new rows and the file do as well.
            let over = now.first.take().is_some();
            let mut rows = Rows::new(t, gather(std::mem::take(&mut now.pairs)), net::knob("keep", KEEP) as usize, threads);
            rows.mark(t, threads);
            if !over {
                now.trust = self.trust(&w.dicts, &now.lang, t, &rows, threads);
                let learned = learned(t, &rows, &sources(&now.ready, &now.lang, &w.akin), self.told_by(&w.dicts, &now.lang, t, &now.trust), threads);
                (now.first, now.at) = (Some((rows, learned)), 0);
                return Ok(true);
            }
            let Some(Now { lang, ready, trust, .. }) = w.now.take() else { return Ok(true) };
            let need = takes(&ready, true);
            let rest = self.rest(&ready, &lang, &w.akin, &rows, threads);
            // All else goes now, and the room is needed.
            let tongue = ready.tongue;
            let there = match &rest {
                Some(rest) => {
                    let told = self.told_by(&w.dicts, &lang, &tongue, &trust);
                    self.file(&tongue, &lang, &rows, rest, told, six, threads, &|fill| self.store.write(&name_of(&lang), fill))?
                }
                None => false,
            };
            drop((tongue, rows, rest));
            if !there {
                self.gives_up(w, &lang, need)?;
                return Ok(true);
            }
            self.woven(w, &lang, true, Some(&trust))?;
            w.done += 2.0;
            self.store.give_back();
            return Ok(true);
        }
        if let Some(lang) = w.first.pop_front() {
            if self.begins(&format!("{lang} for others"))? {
                if let Ok(r) = self.as_fits(&w.dicts, &lang, &Akins::new(), false, threads) {
                    let akin = self.akin(&r, threads);
                    w.akin.insert(lang, akin);
                }
                self.store.give_back();
            }
            w.done += 1.0;
            return Ok(true);
        }
        // What its own dictionaries state of origins has to be read before a web is made.
        if let Some((i, book)) = &mut w.book {
            let more = self.read_book(&w.dicts[*i], book, threads);
            if !matches!(more, Ok(true)) {
                if more.is_err() {
                    self.leave_unread(&w.dicts[*i])?;
                }
                (w.book, w.done) = (None, w.done + BOOK);
            }
            return Ok(true);
        }
        if let Some(at) = w.langs.front().and_then(|lang| w.books.iter().position(|i| w.dicts[*i].from == *lang)) {
            let i = w.books.remove(at);
            let d = &w.dicts[i];
            let book = if self.begins(&stated::file_of(d))? { self.begin_book(d).ok() } else { None };
            match book {
                Some(Some(book)) => w.book = Some((i, book)),
                // Without the memory for it the web has to do without it.
                Some(None) => w.done += BOOK,
                None => {
                    self.leave_unread(d)?;
                    w.done += BOOK;
                }
            }
            return Ok(true);
        }
        if let Some(lang) = w.langs.pop_front() {
            let ready = if self.begins(&lang)? { self.as_fits(&w.dicts, &lang, &w.akin, true, threads) } else { Err(0) };
            match ready {
                Ok(mut ready) => {
                    self.tell_signs(&w.dicts, &lang, &mut ready.tongue, threads);
                    let parts = ready.tongue.words.len().div_ceil(SOME[short as usize]).clamp(1, 64);
                    w.now = Some(Now { lang, ready, parts, at: 0, pairs: vec![], first: None, trust: Trust::new() });
                }
                Err(need) if need > 0 => self.gives_up(w, &lang, need)?,
                Err(_) => {
                    // An old one is better than none.
                    let made = self.notes().skip.contains(&lang) && self.notes().langs.get(&lang).is_some_and(|l| l.made);
                    self.woven(w, &lang, made, None)?;
                    w.done += 2.0;
                }
            }
            return Ok(true);
        }
        if w.begun {
            let put = |lang: &str, file: &[u8]| {
                self.store.put(&name_of(lang), file)?;
                lock(&self.related.web.webs).retain(|w| w.0 != lang);
                Ok(())
            };
            let begins = |piece: &str| self.begins(piece);
            let (look, settle) = (With { trees: &|_| Some(eight), begins: &begins, put: &put, threads }, With { trees: &|_| Some(nine), begins: &begins, put: &put, threads });
            // When something is gone or damaged the webs that were made stay as they are.
            if let Some(b) = &mut w.beside {
                if !matches!(self.elsewhere_on(b, &w.dicts, &look), Ok(true)) {
                    w.beside = None;
                    w.done += w.last[0];
                    self.note(|n| (n.wants, n.at) = Default::default())?;
                    w.settling = self.settle_begin(self.notes().made()).map(Box::new);
                }
                return Ok(true);
            }
            if let Some(s) = &mut w.settling {
                if matches!(self.settle_on(s, &settle), Ok(true)) {
                    return Ok(true);
                }
            }
            let wants = w.settling.take().map_or(0, |s| s.wants);
            self.note(|n| {
                n.wants = n.wants.max(wants);
                (n.beside, n.at) = (n.wants == 0, Default::default());
            })?;
            return Ok(false);
        }
        // A language that all of its dictionaries have left, for now it is known which one they are of.
        let gone = |l: &Lang| !l.own.is_empty() && l.own.iter().all(|id| w.dicts.iter().any(|d| d.info.id == *id));
        let gone: Vec<String> = self.notes().langs.iter().filter(|(name, l)| w.dicts.iter().all(|d| d.from != **name) && gone(l)).map(|l| l.0.clone()).collect();
        gone.iter().for_each(|lang| self.store.remove(&name_of(lang)));
        let names = w.names.clone();
        self.note(|n| {
            gone.iter().for_each(|lang| _ = (n.langs.remove(lang), n.short.remove(lang)));
            n.seen.extend(names);
            n.at = Default::default();
        })?;
        w.begun = true;
        if !self.notes().beside {
            // The trees for this look are taught on webs without it.
            if net::knob("abroad", 1.0) > 0.0 && self.begins("all webs")? {
                w.beside = self.elsewhere_begin(self.notes().made(), &w.dicts).map(Box::new);
            }
            if w.beside.is_none() {
                w.done += w.last[0];
                w.settling = self.settle_begin(self.notes().made()).map(Box::new);
            }
        }
        Ok(true)
    }
    /// Puts down that a language is done. `trust`: what its dictionaries are worth, if the web is a new one.
    fn woven(&self, w: &Work, lang: &str, made: bool, trust: Option<&Trust>) -> Result<()> {
        self.note(|n| {
            let before = || n.langs.get(lang).map(|l| l.doubted.clone()).unwrap_or_default();
            let new = Lang { made, doubted: trust.map_or_else(before, stated::doubted), ..with(&w.dicts, lang) };
            let old = n.langs.insert(lang.into(), new.clone()).unwrap_or_default();
            // When one that was off meanwhile comes back, this web lacks it.
            old.with.difference(&new.with).for_each(|d| _ = n.seen.remove(d));
            n.short.remove(lang);
            n.at = Default::default();
            n.beside &= !made;
        })?;
        lock(&self.related.web.webs).retain(|w| w.0 != lang);
        Ok(())
    }
}

fn fits(need: u64, room: Option<u64>) -> bool {
    room.is_none_or(|r| need <= r)
}
/// What a language takes at most until its web is there, or, not `whole`, until others can learn from it.
fn takes(r: &Ready, whole: bool) -> u64 {
    let facts: usize = r.all.iter().map(|a| a.voice.facts.len()).sum();
    let each = [r.tongue.words.len(), facts, r.tongue.links.len()].into_iter().zip(TAKES[!whole as usize]).map(|(n, each)| n as u64 * each);
    each.sum::<u64>() + if whole { LEAST } else { 0 }
}
/// One core is left for the reader.
pub(super) fn threads() -> usize {
    cores().saturating_sub(1).clamp(1, 4)
}
/// Which dictionaries say something of a language.
fn with(dicts: &[Of], lang: &str) -> Lang {
    let some = |of: fn(&Of, &str) -> bool| dicts.iter().filter(move |d| of(d, lang));
    Lang {
        with: some(|d, l| d.from == l || d.to == l).map(|d| Engine::cache_name(&d.info, "")).collect(),
        own: some(|d, l| d.from == l).map(|d| d.info.id.clone()).collect(),
        ..Lang::default()
    }
}
