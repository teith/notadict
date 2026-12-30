//! What is done before the interface asks for it, so that neither a start nor a word from
//! another app waits for dictionaries.

use super::*;
use crate::crew::side_by_side;
use crate::index::{put_str, put_var, Parser};
use std::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering::Relaxed},
};

/// What was found the last time, so that a start does not open every dictionary just to learn its name.
#[derive(Serialize, Deserialize)]
struct Catalogue {
    /// Another version may read names in another way.
    version: String,
    dicts: Vec<Info>,
    spellers: Vec<(String, (u64, u64))>,
}
const CATALOGUE: &str = "catalogue.json";
const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " 2");

/// How the indexes of all dictionaries begin and end, those of a kind in one file. With hundreds of dictionaries a start
/// would wait for a disk that goes from one to the next.
#[derive(Default)]
pub(super) struct Outlines([OnceLock<Places>; KINDS.len()]);
/// The indexes that a search for words goes through. A word that is found needs only the first ones.
const KINDS: [&str; 2] = ["words", "inner"];
/// A file and what is where in it, by the beginning of the names of an index.
type Places = (Arc<Vec<u8>>, HashMap<String, Range<usize>>);

impl Outlines {
    fn name(kind: &str) -> String {
        format!("outlines.{kind}")
    }
    fn all(&self, store: &dyn Store, kind: &str) -> Option<&Places> {
        let read = || {
            let data = io::read_all(&*store.get(&Self::name(kind))?).ok()?;
            let mut places = HashMap::new();
            let mut p = Parser(&data);
            while !p.0.is_empty() {
                let (own, len) = (p.str().ok()?.to_string(), p.var().ok()? as usize);
                let from = data.len() - p.0.len();
                p.0 = p.0.get(len..)?;
                places.insert(own, from..from + len);
            }
            Some((Arc::new(data), places))
        };
        let mine = &self.0[KINDS.iter().position(|k| *k == kind)?];
        Some(mine.get_or_init(|| read().unwrap_or_default()))
    }
    fn has(&self, store: &dyn Store, kind: &str, own: &str) -> bool {
        self.all(store, kind).is_some_and(|a| a.1.contains_key(own))
    }
    pub fn recall(&self, store: &dyn Store, kind: &str, own: &str, file: &Source) -> Option<Index> {
        let (data, places) = self.all(store, kind)?;
        Index::recall(file.clone(), data, places.get(own)?.clone()).ok()
    }
}

/// How the interface asked the last time: most likely it asks the same way about the next word.
#[derive(Serialize, Deserialize, Default, Clone)]
struct Habits {
    /// The dictionaries of a search, or null.
    dicts: Value,
    /// What articles should look like, the last one first, and which dictionaries it was for.
    looks: Vec<(String, Vec<String>)>,
    /// `limit` and `deep` of a search for words.
    #[serde(default)]
    guesses: Option<(usize, u64)>,
}
const HABITS: &str = "habits.json";
/// Dictionaries may have looks of their own, and there are two themes.
const LOOKS: usize = 8;

/// An answer that is made once, whoever comes first: the one who asks or the one who has guessed the question.
type Answer<T> = Arc<OnceLock<T>>;
type Page = Arc<Vec<u8>>;
type Found = Answer<std::result::Result<Value, String>>;

#[derive(Default)]
pub(super) struct Start {
    /// The catalogue as it was written last.
    written: Mutex<Vec<u8>>,
    /// The dictionaries are from the catalogue of another version and have to be opened anew.
    outdated: AtomicBool,
    /// As they are in their file.
    outlines: Mutex<Arc<Outlines>>,
    habits: Mutex<Option<Habits>>,
    expected: Mutex<Option<Expected>>,
    /// The last expected word, when no dictionary has it.
    missing: Mutex<Option<String>>,
}
struct Expected {
    since: Instant,
    word: String,
    dicts: Value,
    found: Option<Found>,
    /// Similar words when there is no such word, and how many of them.
    guess: Option<((usize, u64), Found)>,
    /// By dictionary, word and look. Missing until it is known where the word is.
    pages: Option<Vec<([String; 3], Answer<Page>)>>,
    /// All that is seen first, see `first`.
    whole: Answer<Value>,
}
enum Job<'a> {
    Speller(&'a Speller),
    Words(&'a Live),
}
/// After that much time the word is another story: dictionaries may have changed.
const FRESH: Duration = Duration::from_secs(20);
/// How many articles are made in advance: as many as the interface loads at once.
const FIRST: usize = 3;
/// So many dictionaries that the reader has put in front are opened before a word needs them. Hardly any word has its
/// first articles in others, and to open hundreds takes seconds.
const FAVOURITES: usize = 8;
/// How many dictionaries of a word may be seen in the first frame, and how much their pictures
/// may weigh together.
const SEEN: usize = 8;
const ICONS: usize = 128 << 10;
/// So many letters fill a small window, together with the names of dictionaries, each of which
/// takes the place of so many. A longer page than that is asked for by its address.
const LETTERS: usize = 700;
const NAME: usize = 100;
const LONG: usize = 256 << 10;

/// Longer texts are not looked up but laid out word by word, see `take` in App.svelte.
fn is_word(text: &str) -> bool {
    !text.is_empty() && text.encode_utf16().count() <= 80 && text.split_whitespace().count() <= 8
}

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
        if self.slots.read().unwrap().is_empty() {
            let _ = self.refresh(true, false);
        }
        self.warm();
    }

    /// Makes the threads that help with many dictionaries. For hosts to call on one that nobody waits for.
    pub fn gather(&self) {
        if self.spellers.read().unwrap().len() + self.active().len() > 2 {
            crate::crew::gather();
        }
    }

    /// Gets ready for the next words. For hosts to call when nobody waits for anything, soon after the first page.
    pub fn tidy(&self) {
        // To open a file Android may have to begin a process of its own, which takes longer than all the rest of a word,
        // and a phone with little memory ends it soon again. What is open stays open.
        for (_, live) in self.chosen(&json!({ "dicts": self.habits().dicts })).iter().take(FAVOURITES) {
            let _ = live.dict();
        }
        self.find_places();
        self.fit();
    }

    /// The same as `wake` when the word is known: another app has sent it.
    pub fn expect(&self, word: &str, origin: &str) {
        if !is_word(word) {
            return self.wake();
        }
        let habits = self.habits();
        let found = Answer::default();
        *self.start.missing.lock().unwrap() = None;
        // Whoever has typed the word may still ask for similar ones.
        let guess = self.start.expected().take().filter(|e| e.word == word).and_then(|e| e.guess);
        *self.start.expected() = Some(Expected { since: Instant::now(), word: word.into(), dicts: habits.dicts.clone(), found: Some(found.clone()), guess, pages: None, whole: Answer::default() });
        self.wake();
        let dicts = self.chosen(&json!({ "dicts": habits.dicts }));
        let Ok(found) = found.get_or_init(|| self.lookup(word, &dicts).map_err(|e| e.to_string())) else { return };
        if found["dicts"].as_array().is_some_and(Vec::is_empty) {
            *self.start.missing.lock().unwrap() = Some(word.into());
            let Some(how) = habits.guesses else { return };
            let guess = match &mut *self.start.expected() {
                Some(e) if e.word == word => e.guess.get_or_insert_with(|| (how, Answer::default())).1.clone(),
                _ => return,
            };
            _ = guess.get_or_init(|| self.suggest(word, how.0, how.1, &dicts).map_err(|e| e.to_string()));
            return;
        }
        // Whoever asks for one of them sooner makes it without waiting for this. To open a dictionary takes the
        // system longer than everything else, so that is done with all of them at the same time.
        side_by_side(self.opening(word, found), |([id, word, look], page)| _ = page.get_or_init(|| self.served_page(&id, &word, &look, origin)));
        self.whole(word, origin);
    }

    /// The same for a word that somebody is typing, as far as it has come.
    pub fn guess(&self, query: &str) {
        let habits = self.habits();
        let guess = habits.guesses.map(|how| (how, Answer::default()));
        *self.start.expected() = Some(Expected { since: Instant::now(), word: query.into(), dicts: habits.dicts.clone(), found: None, guess: guess.clone(), pages: None, whole: Answer::default() });
        self.wake();
        let Some((how, guess)) = guess else { return };
        // Letters come faster than a slow phone finds the first ones.
        if self.start.expected().as_ref().is_some_and(|e| e.word == query) {
            _ = guess.get_or_init(|| self.suggest(query, how.0, how.1, &self.chosen(&json!({ "dicts": habits.dicts }))).map_err(|e| e.to_string()));
        }
    }

    /// Whether it is known by now that no dictionary has the word that was expected. For hosts that
    /// show something before there is an interface.
    pub fn missing(&self, word: &str) -> bool {
        self.start.missing.lock().unwrap().as_deref() == Some(word)
    }

    /// The articles that the interface asks for first, as it is going to do that.
    fn opening(&self, word: &str, found: &Value) -> Vec<([String; 3], Answer<Page>)> {
        let habits = self.habits();
        let text = |v: &Value| v.as_str().unwrap_or("").to_string();
        let page = |d: &Value| {
            let id = text(&d["id"]);
            let look = habits.looks.iter().find(|l| l.1.contains(&id)).or(habits.looks.first())?.0.clone();
            let words: Vec<_> = d["words"].as_array().into_iter().flatten().map(text).collect();
            Some(([id, words.join("\n"), look], Answer::default()))
        };
        match &mut *self.start.expected() {
            Some(e) if e.word == word => e.pages.get_or_insert_with(|| found["dicts"].as_array().into_iter().flatten().take(FIRST).filter_map(page).collect()).clone(),
            _ => vec![],
        }
    }

    /// What the interface would ask for before its first frame, for hosts to put into the page: the
    /// dictionaries, what every article begins with, and what was found when another app has sent a
    /// word, with the rest of as many articles as will be seen. To ask for them takes longer than to
    /// make them.
    pub fn first(&self, word: Option<&str>, origin: &str) -> Value {
        let Ok(dicts) = self.refresh(true, false) else { return json!({}) };
        let mut first = json!({ "dicts": dicts, "blank": render::blank(origin) });
        let found = word.filter(|w| is_word(w)).map(|w| self.whole(w, origin)).filter(|f| !f.is_null());
        if let Some(found) = found {
            first["found"] = found;
        }
        first
    }

    /// Whether `first` has nothing to do but to put together what is there. Otherwise it may take long.
    pub fn prompt(&self, word: Option<&str>) -> bool {
        let there = |w| self.start.expected().as_ref().is_some_and(|e| e.word == w && e.whole.get().is_some());
        !self.slots.read().unwrap().is_empty() && word.filter(|w| is_word(w)).is_none_or(there)
    }

    /// Null when nothing could be asked.
    fn whole(&self, word: &str, origin: &str) -> Value {
        let ready = self.start.expected().as_ref().filter(|e| e.word == word).map(|e| e.whole.clone()).unwrap_or_default();
        ready.get_or_init(|| self.make_whole(word, origin)).clone()
    }
    fn make_whole(&self, word: &str, origin: &str) -> Value {
        let args = json!({ "dicts": self.habits().dicts });
        // Whoever does not wait for the end of this will ask for the same.
        let Ok(answer) = self.answer(word, &args, |found| found.clone()) else { return Value::Null };
        let mut room = ICONS;
        let ids: Vec<_> = answer["dicts"].as_array().into_iter().flatten().filter_map(|d| d["id"].as_str()).take(SEEN).collect();
        let icons: serde_json::Map<_, _> = ids
            .into_iter()
            .filter_map(|id| Some((id.to_string(), self.icon(id).ok()?)))
            .filter(|(_, icon)| {
                let size = icon["data"].as_str().map_or(0, str::len);
                let fits = size <= room;
                room -= if fits { size } else { 0 };
                fits
            })
            .collect();
        let blank = render::blank(origin);
        let mut pages = serde_json::Map::new();
        let mut seen = 0;
        for ([id, word, look], page) in self.opening(word, &answer) {
            let page = page.get_or_init(|| self.served_page(&id, &word, &look, origin));
            let Some(page) = page.strip_prefix(blank.as_bytes()).filter(|p| p.len() < LONG) else { break };
            let page = String::from_utf8_lossy(page);
            seen += NAME + render::letters(&page);
            pages.insert([id, word, look].join("\n"), page.into());
            if seen > LETTERS {
                break;
            }
        }
        json!({ "word": word, "dicts": args["dicts"], "answer": answer, "icons": icons, "pages": pages })
    }

    /// Reads what the first search would otherwise wait for.
    pub(super) fn warm(&self) {
        let spellers = self.spellers.read().unwrap().clone();
        let active = self.active();
        // The longest work comes first. An index that cannot be read says so when it is asked.
        let jobs = spellers.iter().map(|s| Job::Speller(s)).chain(active.iter().map(|d| Job::Words(&d.1))).collect();
        each(jobs, |job| match job {
            Job::Speller(s) => _ = self.morph(s),
            // The file itself takes no longer than the search in it.
            Job::Words(live) => match &live.outlines {
                Some(o) if o.has(&*self.store, "words", &live.own) => {}
                _ => _ = live.words().warm(),
            },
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
        let outlines = Arc::new(Outlines::default());
        *self.start.outlines.lock().unwrap() = outlines.clone();
        let slot = |info: Info| {
            let live = (info.state == State::Ready).then(|| Arc::new(self.live_as(&info, Some(outlines.clone()))));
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
        // Two dictionaries may be ready at once, and whoever comes last has to know of both.
        let mut written = self.start.written.lock().unwrap_or_else(|e| e.into_inner());
        let dicts = self.slots.read().unwrap().iter().map(|s| s.info.clone()).collect();
        let spellers = self.spellers.read().unwrap().iter().map(|s| (s.path.clone(), s.sizes)).collect();
        let data = serde_json::to_vec(&Catalogue { version: VERSION.into(), dicts, spellers }).unwrap();
        if *written != data && self.store.put(CATALOGUE, &data).is_ok() {
            *written = data;
        }
    }

    /// For the next start. Nobody waits for it.
    pub(super) fn save_outlines(&self) {
        // Whoever makes an index calls `drop_outlines` and has not come to the end yet.
        let now = self.works.now();
        if !now.is_empty() {
            return;
        }
        let lives: Vec<_> = self.slots.read().unwrap().iter().filter_map(|s| s.live.clone()).collect();
        let saved = self.start.outlines.lock().unwrap().clone();
        for kind in KINDS {
            let same = saved.all(&*self.store, kind).is_some_and(|a| a.1.len() == lives.len() && lives.iter().all(|l| a.1.contains_key(&l.own)));
            if same {
                continue;
            }
            let mut out = Vec::new();
            for live in &lives {
                let index = if kind == "words" { live.words().outline().ok() } else { live.inner().and_then(|i| i.outline().ok()) };
                let outline = index.unwrap_or_default();
                put_str(&mut out, &live.own);
                put_var(&mut out, outline.len() as u64);
                out.extend(outline);
            }
            let _ = self.store.put(&Outlines::name(kind), &out);
            *self.start.outlines.lock().unwrap() = Arc::default();
        }
    }
    /// To be called before an index becomes another one under the same name.
    pub(super) fn drop_outlines(&self) {
        self.drop_outlines_of(&KINDS);
    }
    pub(super) fn drop_outlines_of(&self, kinds: &[&str]) {
        kinds.iter().for_each(|kind| self.store.remove(&Outlines::name(kind)));
        *self.start.outlines.lock().unwrap() = Arc::default();
    }

    /// How deep into phrases the reader searches, by the last question.
    pub(super) fn deep(&self) -> u8 {
        // A browser keeps no habits.
        let asked = if cfg!(target_family = "wasm") { DEEPEST as u64 } else { self.habits().guesses.map_or(1, |g| g.1) };
        asked.min(DEEPEST as u64) as u8
    }
    pub(super) fn go_deep(&self, deep: u64) {
        self.learn(|h| {
            let how = (h.guesses.map_or(50, |g| g.0), deep);
            h.guesses != Some(how) && { h.guesses = Some(how); true }
        });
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
        self.learn(|h| h.dicts != *dicts && { h.dicts = dicts.clone(); true });
        self.answer(word, args, Option::take)
    }
    fn answer(&self, word: &str, args: &Value, get: impl FnOnce(&mut Option<Found>) -> Option<Found>) -> Result<Value> {
        let ready = match &mut *self.start.expected() {
            Some(e) if e.word == word && e.dicts == args["dicts"] && args["first"].is_null() => get(&mut e.found),
            _ => None,
        };
        match ready {
            Some(found) => found.get_or_init(|| self.lookup(word, &self.chosen(args)).map_err(|e| e.to_string())).clone().or_else(bad),
            None => self.lookup(word, &self.chosen(args)),
        }
    }

    pub(super) fn suggest_expected(&self, query: &str, args: &Value) -> Result<Value> {
        let how = (args["limit"].as_u64().unwrap_or(50) as usize, args["deep"].as_u64().unwrap_or(1));
        self.learn(|h| h.guesses != Some(how) && { h.guesses = Some(how); true });
        let ready = match &*self.start.expected() {
            Some(e) if e.word == query && e.dicts == args["dicts"] => e.guess.clone().filter(|g| g.0 == how),
            _ => None,
        };
        let make = || self.suggest(query, how.0, how.1, &self.chosen(args));
        match ready {
            Some((_, guess)) => guess.get_or_init(|| make().map_err(|e| e.to_string())).clone().or_else(bad),
            None => make(),
        }
    }

    pub(super) fn page_expected(&self, id: &str, word: &str, look: &str, origin: &str) -> Page {
        let ready = self.start.expected().as_mut().and_then(|e| {
            let pages = e.pages.as_mut()?;
            let i = pages.iter().position(|p| p.0 == [id, word, look])?;
            Some(pages.remove(i).1)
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
