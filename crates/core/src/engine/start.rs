//! What is done before the interface asks for it, so that neither a start nor a word from
//! another app waits for dictionaries.

use super::*;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// What was found the last time, so that a start does not open every dictionary just to learn its name.
#[derive(Serialize, Deserialize)]
struct Catalogue {
    /// Another version may read names in another way.
    version: String,
    dicts: Vec<Info>,
    spellers: Vec<(String, (u64, u64))>,
}
const CATALOGUE: &str = "catalogue.json";
const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " 1");

/// How the interface asked the last time: most likely it asks the same way about the next word.
#[derive(Serialize, Deserialize, Default, Clone)]
struct Habits {
    /// The dictionaries of a search, or null.
    dicts: Value,
    /// What articles should look like, the last one first, and which dictionaries it was for.
    looks: Vec<(String, Vec<String>)>,
}
const HABITS: &str = "habits.json";
/// Dictionaries may have looks of their own, and there are two themes.
const LOOKS: usize = 8;

/// An answer that is made once, whoever comes first: the one who asks or the one who has guessed the question.
type Answer<T> = Arc<OnceLock<T>>;
type Page = Arc<Vec<u8>>;

#[derive(Default)]
pub(super) struct Start {
    /// The catalogue as it was written last.
    written: Mutex<Vec<u8>>,
    /// The dictionaries are from the catalogue of another version and have to be opened anew.
    outdated: AtomicBool,
    habits: Mutex<Option<Habits>>,
    expected: Mutex<Option<Expected>>,
}
struct Expected {
    since: Instant,
    word: String,
    dicts: Value,
    found: Option<Answer<std::result::Result<Value, String>>>,
    /// By dictionary, word and look.
    pages: Vec<([String; 3], Answer<Page>)>,
}
enum Job<'a> {
    Speller(&'a Speller),
    Words(&'a Live),
}
/// After that much time the word is another story: dictionaries may have changed.
const FRESH: Duration = Duration::from_secs(20);
/// How many articles are made in advance: as many as the interface loads at once.
const FIRST: usize = 3;

impl Start {
    /// Prepared answers are not true any more.
    pub fn forget(&self) {
        *self.expected() = None;
    }
    fn expected(&self) -> std::sync::MutexGuard<'_, Option<Expected>> {
        let mut e = self.expected.lock().unwrap_or_else(|e| e.into_inner());
        if e.as_ref().is_some_and(|e| e.since.elapsed() > FRESH) {
            *e = None;
        }
        e
    }
}

impl Engine {
    /// Gets everything ready for a word. For hosts to call on a thread of their own while the
    /// interface is still loading.
    pub fn wake(&self) {
        let _ = self.refresh(true);
        self.warm();
    }

    /// The same when the word is known: another app has sent it.
    pub fn expect(&self, word: &str, origin: &str) {
        let habits = self.habits();
        let found = Answer::default();
        *self.start.expected() = Some(Expected { since: Instant::now(), word: word.into(), dicts: habits.dicts.clone(), found: Some(found.clone()), pages: vec![] });
        self.wake();
        let args = json!({ "dicts": habits.dicts });
        let Ok(found) = found.get_or_init(|| self.lookup(word, &self.chosen(&args)).map_err(|e| e.to_string())) else { return };
        let text = |v: &Value| v.as_str().unwrap_or("").to_string();
        let mut pages = Vec::new();
        for d in found["dicts"].as_array().into_iter().flatten().take(FIRST) {
            let id = text(&d["id"]);
            let Some(look) = habits.looks.iter().find(|l| l.1.contains(&id)).or(habits.looks.first()) else { break };
            let words: Vec<_> = d["words"].as_array().into_iter().flatten().map(text).collect();
            pages.push(([id, words.join("\n"), look.0.clone()], Answer::default()));
        }
        match &mut *self.start.expected() {
            Some(e) if e.word == word => e.pages = pages.clone(),
            _ => return,
        }
        each(pages, |([id, word, look], page)| {
            page.get_or_init(|| self.served_page(&id, &word, &look, origin));
        });
    }

    /// Reads what the first search would otherwise wait for.
    pub(super) fn warm(&self) {
        let spellers = self.spellers.read().unwrap().clone();
        let active = self.active();
        // The longest work comes first. An index that cannot be read says so when it is asked.
        let jobs = spellers.iter().map(|s| Job::Speller(s)).chain(active.iter().map(|d| Job::Words(&d.1))).collect();
        each(jobs, |job| match job {
            Job::Speller(s) => _ = self.morph(s),
            Job::Words(live) => _ = live.words.warm(),
        });
    }

    // ---- the catalogue

    /// Takes dictionaries from the catalogue. False when there is none.
    pub(super) fn recall(&self) -> bool {
        let Some(data) = self.store.get(CATALOGUE).and_then(|s| io::read_all(&*s).ok()) else { return false };
        let Ok(c) = serde_json::from_slice::<Catalogue>(&data) else { return false };
        *self.start.written.lock().unwrap() = data;
        self.start.outdated.store(c.version != VERSION, Relaxed);
        *self.spellers.write().unwrap() = c.spellers.into_iter().map(|(path, sizes)| Speller::new(path, sizes)).collect();
        let slot = |mut info: Info| {
            let live = if info.state == State::Ready { self.open_indexed(&mut info, None) } else { None };
            Slot { info, live }
        };
        let slots: Vec<_> = c.dicts.into_iter().map(slot).collect();
        let known = !slots.is_empty();
        *self.slots.write().unwrap() = slots;
        self.apply_settings();
        known
    }

    /// Whether what `recall` has found came from another version. Asked once: then they are opened.
    pub(super) fn outdated(&self) -> bool {
        self.start.outdated.swap(false, Relaxed)
    }

    pub(super) fn save_catalogue(&self) {
        let dicts = self.slots.read().unwrap().iter().map(|s| s.info.clone()).collect();
        let spellers = self.spellers.read().unwrap().iter().map(|s| (s.path.clone(), s.sizes)).collect();
        let data = serde_json::to_vec(&Catalogue { version: VERSION.into(), dicts, spellers }).unwrap();
        let mut written = self.start.written.lock().unwrap_or_else(|e| e.into_inner());
        if *written != data && self.store.put(CATALOGUE, &data).is_ok() {
            *written = data;
        }
    }

    // ---- questions that are known in advance

    fn habits(&self) -> Habits {
        let read = || self.store.get(HABITS).and_then(|s| serde_json::from_slice(&io::read_all(&*s).ok()?).ok()).unwrap_or_default();
        self.start.habits.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(read).clone()
    }
    /// `change` tells whether it has changed anything.
    fn learn(&self, change: impl FnOnce(&mut Habits) -> bool) {
        // Nobody calls `expect` in a browser.
        if cfg!(target_family = "wasm") {
            return;
        }
        self.habits();
        let mut habits = self.start.habits.lock().unwrap_or_else(|e| e.into_inner());
        let Some(h) = &mut *habits else { return };
        if change(h) {
            let _ = self.store.put(HABITS, &serde_json::to_vec(h).unwrap());
        }
    }

    pub(super) fn lookup_expected(&self, word: &str, args: &Value) -> Result<Value> {
        let dicts = &args["dicts"];
        let ready = match &mut *self.start.expected() {
            Some(e) if e.word == word && e.dicts == *dicts => e.found.take(),
            _ => None,
        };
        self.learn(|h| h.dicts != *dicts && { h.dicts = dicts.clone(); true });
        match ready {
            Some(found) => found.get_or_init(|| self.lookup(word, &self.chosen(args)).map_err(|e| e.to_string())).clone().or_else(bad),
            None => self.lookup(word, &self.chosen(args)),
        }
    }

    pub(super) fn page_expected(&self, id: &str, word: &str, look: &str, origin: &str) -> Page {
        let ready = self.start.expected().as_mut().and_then(|e| {
            let i = e.pages.iter().position(|p| p.0 == [id, word, look])?;
            Some(e.pages.remove(i).1)
        });
        let page = match ready {
            Some(page) => page.get_or_init(|| self.served_page(id, word, look, origin)).clone(),
            None => self.served_page(id, word, look, origin),
        };
        self.learn(|h| {
            if h.looks.first().is_some_and(|l| l.0 == look && l.1.iter().any(|x| x == id)) {
                return false;
            }
            let mut mine = h.looks.iter().position(|l| l.0 == look).map_or((look.to_string(), vec![]), |i| h.looks.remove(i));
            let known = mine.1.iter().any(|x| x == id);
            if !known {
                h.looks.iter_mut().for_each(|l| l.1.retain(|x| x != id));
                mine.1.push(id.into());
            }
            h.looks.insert(0, mine);
            h.looks.truncate(LOOKS);
            !known
        });
        page
    }
}
