//! The webs of all languages as the app makes them: one step at a time, when no dictionary waits for files of its own.
//! First what each language can tell the others, then one web after another. Each is kept as soon as it is there. The
//! ones that are there already answer until then.

use super::*;
use super::stated::{self, Book};
use crate::crew::cores;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// What is known of the webs, as JSON.
const NOTES: &str = "webs.json";
/// Webs of another version are made anew. Nothing has to be read again for that.
const VERSION: u32 = 4;
/// When the app has gone away so many times at the same piece of work, that is left out until something new comes.
const TRIES: u32 = 5;
/// So many words are looked at in one step, and so many where memory is short.
const SOME: [usize; 2] = [60_000, 20_000];
/// In bytes. With less than the first one nothing is begun and what was begun is given up, so that the system does not close
/// the app, and with less than the second one memory is short.
const FREE: [u64; 2] = [400 << 20, 1500 << 20];

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
struct Lang {
    /// The dictionaries that its web was made of, as their files are named.
    with: BTreeSet<String>,
    /// Ids of those that have words of the language.
    own: BTreeSet<String>,
    /// There is a web, not only too few words for one.
    made: bool,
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
}
impl Notes {
    /// Languages with a web that some of these dictionaries have words of, with the most of them first, and how many.
    pub(super) fn langs_of(&self, ids: &[&str]) -> Vec<(&str, usize)> {
        let count = |l: &Lang| ids.iter().filter(|id| l.own.contains(**id)).count();
        let mut all: Vec<(&str, usize)> = self.langs.iter().filter(|l| l.1.made).map(|(name, l)| (&name[..], count(l))).filter(|l| l.1 > 0).collect();
        all.sort_by_key(|l| std::cmp::Reverse(l.1));
        all
    }
    pub(super) fn has(&self, lang: &str, id: &str) -> bool {
        self.langs.get(lang).is_some_and(|l| l.own.contains(id))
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
    /// Dictionaries that may state origins and are not read yet, by their places in the list, and the one that is being read.
    books: Vec<usize>,
    book: Option<(usize, Book)>,
    /// Pieces of work: how many are done, and all.
    done: f64,
    all: f64,
}
#[derive(Default)]
pub(in crate::engine) struct State {
    work: Mutex<Option<Box<Work>>>,
    open: Mutex<Option<Arc<Notes>>>,
    /// The ones asked last at the end.
    webs: Mutex<Vec<(String, Arc<Web>)>>,
}
/// Webs that stay open.
const OPEN: usize = 4;
/// How much work it is to read a dictionary, where a web is 2.
const BOOK: f64 = 0.3;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn name_of(lang: &str) -> String {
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
        *lock(&self.related.web.open) = None;
        self.store.remove(NOTES);
        self.web_files().iter().for_each(|name| self.store.remove(name));
        self.files_for("web").for_each(|name| self.store.remove(&name));
    }
    /// Whether a piece of work may begin. It is put down that it does: nothing else tells what has brought the app down.
    fn begins(&self, piece: &str) -> Result<bool> {
        self.note(|n| {
            n.at = if n.at.0 == piece { (piece.into(), n.at.1 + 1) } else { (piece.into(), 1) };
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
            self.note(|n| (n.skip, n.at, n.seen) = Default::default())?;
        }
        let active: Vec<(Info, Arc<Live>)> = self.active().into_iter().filter(|(info, _)| !is_bank(info) && info.words < MOST && self.complete(info)).collect();
        let names: BTreeSet<String> = active.iter().map(|(info, _)| Self::cache_name(info, "")).collect();
        if work.as_ref().is_some_and(|w| w.names != names) {
            *work = None;
        }
        let answer = |w: &Work| {
            let part = w.now.as_ref().map_or(0.0, |n| (n.at + 1 + (n.parts + 1) * n.first.is_some() as usize) as f64 / (2 * n.parts + 3) as f64)
                + w.book.as_ref().map_or(0.0, |(_, b)| BOOK * b.part());
            let lang = w.now.as_ref().map(|n| &n.lang).or(w.first.front()).or(w.langs.front());
            json!({ "stage": "web", "done": ((w.done + part) / w.all).min(0.99), "lang": lang })
        };
        let short = self.store.free().map(|free| FREE.map(|least| free < least));
        if short.is_some_and(|s| s[0]) && work.is_some() {
            // The webs that are done stay.
            *work = None;
            return Ok(json!({ "stage": "later", "done": 0 }));
        }
        let Some(w) = &mut *work else {
            if names.is_subset(&self.notes().seen) {
                return Ok(json!({ "stage": "ready", "done": 1 }));
            }
            if short.is_some_and(|s| s[0]) {
                return Ok(json!({ "stage": "later", "done": 0 }));
            }
            let new = self.weave_begin(active, names)?;
            let told = answer(&new);
            *work = Some(Box::new(new));
            return Ok(told);
        };
        match self.weave_on(w, short.is_some_and(|s| s[1])) {
            Ok(true) => {
                let told = answer(w);
                Ok(told)
            }
            other => {
                // Everything is there, or it cannot go on.
                *work = None;
                other.map(|_| json!({ "stage": "ready", "done": 1 }))
            }
        }
    }

    fn weave_begin(&self, active: Vec<(Info, Arc<Live>)>, names: BTreeSet<String>) -> Result<Work> {
        let of = |(info, live): (Info, Arc<Live>)| {
            let (from, to) = (info.meta.from.clone(), info.meta.to.clone());
            Of { told: from.is_empty(), info, live, from, to, weight: 1.0, shift: 0, only: None }
        };
        let mut dicts: Vec<Of> = active.into_iter().map(of).collect();
        let mut work = Work { names, dicts: vec![], first: Default::default(), langs: Default::default(), akin: Akins::new(), now: None, books: vec![], book: None, done: 0.0, all: 1.0 };
        if !self.begins("languages")? {
            return Ok(work);
        }
        self.tell_languages(&mut dicts, threads());
        let notes = self.notes();
        let mut need: Vec<(usize, String)> = Vec::new();
        let all: BTreeSet<&str> = dicts.iter().map(|d| &d.from[..]).filter(|l| !l.is_empty()).collect();
        for lang in all {
            let old = notes.langs.get(lang);
            if !with(&dicts, lang).with.iter().all(|d| old.is_some_and(|o| o.with.contains(d))) {
                need.push((dicts.iter().filter(|d| d.from == lang).count(), lang.to_string()));
            }
        }
        // Those with the most to tell come first.
        need.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let langs: VecDeque<String> = need.into_iter().map(|n| n.1).collect();
        let near = |d: &Of| [(&d.from, &d.to), (&d.to, &d.from)].iter().any(|p| langs.contains(p.0) && !p.1.is_empty());
        let first: BTreeSet<&String> = dicts.iter().filter(|d| near(d)).flat_map(|d| [&d.from, &d.to]).filter(|l| dicts.iter().any(|d| d.from == **l)).collect();
        work.first = first.into_iter().filter(|l| !l.is_empty()).cloned().collect();
        work.books = (0..dicts.len()).filter(|i| langs.contains(&dicts[*i].from) && self.is_unread(&dicts[*i])).collect();
        work.all = 1.0 + work.first.len() as f64 + 2.0 * langs.len() as f64 + BOOK * work.books.len() as f64;
        work.done = 1.0;
        (work.langs, work.dicts) = (langs, dicts);
        Ok(work)
    }

    /// Does the next piece and answers whether there was one.
    fn weave_on(&self, w: &mut Work, short: bool) -> Result<bool> {
        let threads = threads();
        let [one, _, _, four, five, six] = Trees::own();
        if let Some(now) = &mut w.now {
            let (t, n) = (&now.ready.tongue, now.ready.tongue.words.len());
            if now.at < now.parts {
                let among = (n * now.at / now.parts) as u32..(n * (now.at + 1) / now.parts) as u32;
                let told = self.told_of(&now.ready, &now.lang, &w.akin, &among, threads);
                now.pairs.extend(match &now.first {
                    None => share(threads, among.len(), 64, Vec::new, |pairs, i| {
                        let i = among.start + i as u32;
                        t.look(i, &told, |_| true, &mut |item| {
                            let p = one.part(&item.x).max(t.rooted(i, item.word));
                            if p >= FIRST {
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
            let mut rows = Rows::new(t, gather(std::mem::take(&mut now.pairs)), KEEP as usize, threads);
            rows.mark(t, threads);
            if !over {
                let learned = learned(t, &rows, &sources(&now.ready, &now.lang, &w.akin), self.told_by(&w.dicts, &now.lang, t), threads);
                (now.first, now.at) = (Some((rows, learned)), 0);
                return Ok(true);
            }
            let Some(now) = w.now.take() else { return Ok(true) };
            let told = self.told_by(&w.dicts, &now.lang, &now.ready.tongue);
            let file = self.file(&now.ready, &now.lang, &w.akin, &w.dicts, &rows, told, six, threads);
            self.store.put(&name_of(&now.lang), &file)?;
            self.woven(w, &now.lang, true)?;
            w.done += 2.0;
            return Ok(true);
        }
        if let Some(lang) = w.first.pop_front() {
            if self.begins(&format!("{lang} for others"))? {
                if let Some(r) = self.prepare(&w.dicts, &lang, &Akins::new(), false, threads) {
                    let akin = self.akin(&r, threads);
                    w.akin.insert(lang, akin);
                }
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
            let book = if self.begins(&Self::cache_name(&d.info, stated::KIND))? { self.begin_book(d).ok() } else { None };
            match book {
                Some(book) => w.book = Some((i, book)),
                None => {
                    self.leave_unread(d)?;
                    w.done += BOOK;
                }
            }
            return Ok(true);
        }
        if let Some(lang) = w.langs.pop_front() {
            let ready = if self.begins(&lang)? { self.prepare(&w.dicts, &lang, &w.akin, true, threads) } else { None };
            match ready {
                Some(ready) => {
                    let parts = ready.tongue.words.len().div_ceil(SOME[short as usize]).clamp(1, 64);
                    w.now = Some(Now { lang, ready, parts, at: 0, pairs: vec![], first: None });
                }
                None => {
                    // An old one is better than none.
                    let made = self.notes().skip.contains(&lang) && self.notes().langs.get(&lang).is_some_and(|l| l.made);
                    self.woven(w, &lang, made)?;
                    w.done += 2.0;
                }
            }
            return Ok(true);
        }
        let names = std::mem::take(&mut w.names);
        self.note(|n| {
            n.seen.extend(names);
            n.at = Default::default();
        })?;
        Ok(false)
    }
    /// Puts down that a language is done.
    fn woven(&self, w: &Work, lang: &str, made: bool) -> Result<()> {
        let new = Lang { made, ..with(&w.dicts, lang) };
        self.note(|n| {
            let old = n.langs.insert(lang.into(), new.clone()).unwrap_or_default();
            // When one that was off meanwhile comes back, this web lacks it.
            old.with.difference(&new.with).for_each(|d| _ = n.seen.remove(d));
            n.at = Default::default();
        })?;
        lock(&self.related.web.webs).retain(|w| w.0 != lang);
        Ok(())
    }
}

/// One core is left for the reader.
fn threads() -> usize {
    cores().saturating_sub(1).clamp(1, 4)
}
/// Which dictionaries say something of a language.
fn with(dicts: &[Of], lang: &str) -> Lang {
    let some = |of: fn(&Of, &str) -> bool| dicts.iter().filter(move |d| of(d, lang));
    Lang {
        with: some(|d, l| d.from == l || d.to == l).map(|d| Engine::cache_name(&d.info, "")).collect(),
        own: some(|d, l| d.from == l).map(|d| d.info.id.clone()).collect(),
        made: false,
    }
}
