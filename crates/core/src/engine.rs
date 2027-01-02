use crate::{
    adapt::Adapt,
    bad,
    defs,
    crew::each,
    fold::{base_forms, fold, marks},
    formats::{self, resource_key, zip::Zip, Article, Dictionary, Meta, Sink},
    fulltext,
    guess::{edits, near, readings},
    index::{Entry, Index, IndexBuilder},
    io::{self, Draft, Scratch},
    lang,
    mask::Mask,
    morph::Morph,
    render, sound, text, Error, Result, Source,
};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, RwLock},
    time::{Duration, Instant},
};

mod alike;
mod leaf;
mod card;
mod packed;
mod phrases;
mod pictures;
mod related;
mod sounds;
mod start;
mod texts;

/// How much a list of files may cost.
#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    /// What was found the last time will do.
    Known,
    /// Folders that seem to be the same are not looked into.
    Changed,
    All,
}

/// The files the user gave us. Paths use `/` and are relative.
pub trait Vfs: Send + Sync {
    fn list(&self, how: Look) -> Vec<(String, u64)>;
    /// The path of a file as it really is, whatever the case of the letters in this one, and its size. None from those
    /// who cannot tell without going through the whole list, for then it is kept here.
    fn find(&self, _path: &str) -> Option<Option<(String, u64)>> {
        None
    }
    /// Like `open`, for what articles can do without: it may be opened when somebody reads it.
    fn later(&self, path: &str) -> Result<Source> {
        self.open(path)
    }
    fn open(&self, path: &str) -> Result<Source>;
    /// When a file was changed the last time, in milliseconds, if anybody knows.
    fn changed(&self, _path: &str) -> Option<i64> {
        None
    }
    /// Whether the last look saw everything there is, so that what is not in the list was deleted. False when a card is
    /// out, a folder could not be read, or one is no longer among the chosen ones.
    fn whole(&self) -> bool {
        false
    }
}

/// Our own files: indexes and settings.
pub trait Store: Send + Sync {
    fn get(&self, name: &str) -> Option<Source>;
    fn put(&self, name: &str, data: &[u8]) -> Result<()>;
    fn remove(&self, name: &str);
    /// The names of all files. Nothing is cleared away where nobody can tell them.
    fn names(&self) -> Vec<String> {
        vec![]
    }
    /// How large a file is.
    fn size(&self, name: &str) -> u64 {
        self.get(name).map_or(0, |file| file.len())
    }

    /// `put` for a file that is too large to be made in the memory first.
    fn write(&self, name: &str, fill: &mut dyn FnMut(&mut dyn Draft) -> Result<()>) -> Result<()> {
        let mut out = std::io::Cursor::new(Vec::new());
        fill(&mut out)?;
        self.put(name, &out.into_inner())
    }
    /// How many bytes of memory the system could give without closing anything. None where
    /// nobody has to care.
    fn free(&self) -> Option<u64> {
        None
    }
    /// Memory that was freed goes back to the system, which `free` does not see otherwise.
    fn give_back(&self) {}
    /// Asked for only when `free` tells of too little.
    fn scratch(&self) -> std::io::Result<Arc<dyn Scratch>> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

/// Lets formats find companions whatever the letter case of their names.
struct Files {
    vfs: Arc<dyn Vfs>,
    /// By their paths in lower case. Asked for when it is needed first: a start can do without.
    real: OnceLock<HashMap<String, (String, u64)>>,
}
impl Files {
    fn new(vfs: Arc<dyn Vfs>) -> Self {
        Files { vfs, real: OnceLock::new() }
    }
    fn known(vfs: Arc<dyn Vfs>, list: Vec<(String, u64)>) -> Self {
        Files { vfs, real: OnceLock::from(Self::by_name(list)) }
    }
    fn by_name(list: Vec<(String, u64)>) -> HashMap<String, (String, u64)> {
        list.into_iter().map(|f| (f.0.to_lowercase(), f)).collect()
    }
    fn real(&self) -> &HashMap<String, (String, u64)> {
        self.real.get_or_init(|| Self::by_name(self.vfs.list(Look::Known)))
    }
    fn real_path(&self, path: &str) -> Result<String> {
        let found = self.vfs.find(path).unwrap_or_else(|| self.real().get(&path.to_lowercase()).cloned());
        found.map(|f| f.0).ok_or(Error::Io(std::io::ErrorKind::NotFound.into()))
    }
}
impl Vfs for Files {
    fn list(&self, _: Look) -> Vec<(String, u64)> {
        self.real.get().map_or_else(|| self.vfs.list(Look::Known), |real| real.values().cloned().collect())
    }
    fn open(&self, path: &str) -> Result<Source> {
        self.vfs.open(&self.real_path(path)?)
    }
    fn later(&self, path: &str) -> Result<Source> {
        let (vfs, path) = (self.vfs.clone(), self.real_path(path)?);
        Ok(Arc::new(io::Later::new(move || vfs.open(&path))))
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
enum State {
    /// Needs indexing.
    New,
    Ready,
    Error,
}

#[derive(Serialize, Deserialize, Clone)]
struct Info {
    id: String,
    path: String,
    size: u64,
    /// The size of the files with its articles. The main one of some formats only tells about the others. 0 when that
    /// was not looked at yet.
    #[serde(default)]
    body: u64,
    #[serde(flatten)]
    meta: Meta,
    words: u32,
    /// What the dictionary itself says, when the user chose other languages.
    own: Option<(String, String)>,
    /// What the dictionary calls itself, when the user gave it another name.
    #[serde(default)]
    title: Option<String>,
    enabled: bool,
    state: State,
    error: String,
    /// The text of its articles can be searched.
    texts: bool,
    /// A file next to it that serves as its icon, and the size of that.
    picture: Option<(String, u64)>,
    /// Tells which files were next to it when it could not be read: others may help.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    failed: String,
}

impl Info {
    /// What the interface hears of it: whether there may be a picture instead of where that is.
    /// Most have none, and with hundreds of them the questions would add up.
    fn told(&self) -> Value {
        let mut all = json!(self);
        all["picture"] = json!(self.picture.is_some() || formats::may_have_icon(&self.path));
        all
    }
}

#[derive(Clone)]
struct Slot {
    info: Info,
    live: Option<Arc<Live>>,
}

/// So much memory the words of all dictionaries take that are indexed at the same time, unless one alone needs more
/// or there is plenty, see `share`.
const TOGETHER: usize = 64 << 20;
/// Whenever a dictionary has taken so much more, the others hear of it.
const PORTION: usize = 1 << 20;

/// Dictionaries whose indexes are being made, in the order they began, and how much memory each takes.
#[derive(Default)]
struct Works {
    now: Mutex<Vec<(String, usize)>>,
    over: Condvar,
}
impl Works {
    fn now(&self) -> MutexGuard<'_, Vec<(String, usize)>> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Several windows may want the same index, and then the second one finds it ready.
    fn begin(&self, id: &str) -> Work<'_> {
        let mut now = self.over.wait_while(self.now(), |now| now.iter().any(|w| w.0 == id)).unwrap_or_else(PoisonError::into_inner);
        now.push((id.into(), 0));
        Work { all: self, id: id.into(), told: 0 }
    }
}
struct Work<'a> {
    all: &'a Works,
    id: String,
    told: usize,
}
impl Work<'_> {
    /// When there is no room left, only the dictionary that began first goes on, and the others wait with what they
    /// have. How much that will be, no size of a file tells.
    fn takes(&mut self, memory: usize, free: impl Fn() -> Option<u64>) {
        if memory.abs_diff(self.told) < PORTION {
            return;
        }
        let less = memory < self.told;
        self.told = memory;
        let mut now = self.all.now();
        now.iter_mut().filter(|w| w.0 == self.id).for_each(|w| w.1 = memory);
        if less {
            // It has put its lists away, and there is room for others.
            self.all.over.notify_all();
        }
        let full = |all: usize| all > TOGETHER && free().is_some_and(|free| all > share(all, free));
        let _now = self.all.over.wait_while(now, |now| now[0].0 != self.id && full(now.iter().map(|w| w.1).sum()));
    }
}
impl Drop for Work<'_> {
    fn drop(&mut self) {
        self.all.now().retain(|w| w.0 != self.id);
        self.all.over.notify_all();
    }
}

#[cfg(test)]
#[test]
fn dictionaries_indexed_together_share_the_memory() {
    let (works, most) = (Works::default(), Mutex::new(0));
    // Some are small, some would fill the memory alone, and everybody comes twice.
    let size = |id: usize| if id % 3 == 0 { TOGETHER + 9 * PORTION } else { 4 * PORTION };
    std::thread::scope(|s| {
        for i in 0..24 {
            let (works, most) = (&works, &most);
            s.spawn(move || {
                let id = i % 12;
                let mut work = works.begin(&id.to_string());
                for memory in (0..=size(id)).step_by(PORTION / 2) {
                    work.takes(memory, || Some(0));
                    let now = works.now();
                    assert_eq!(now.iter().filter(|w| w.0 == work.id).count(), 1);
                    let others: usize = now[1..].iter().map(|w| w.1).sum();
                    let mut most = most.lock().unwrap();
                    *most = others.max(*most);
                }
            });
        }
    });
    assert!(works.now().is_empty());
    // Each may take one portion more than there is room for.
    assert!(most.into_inner().unwrap() <= TOGETHER + 24 * PORTION);

    // What the first one has put away is room for the next.
    let (mut first, mut next) = (works.begin("first"), works.begin("next"));
    first.takes(TOGETHER, || Some(0));
    first.takes(0, || Some(0));
    next.takes(TOGETHER, || Some(0));
    assert_eq!(works.now().iter().map(|w| w.1).collect::<Vec<_>>(), [0, TOGETHER]);
    // And where there is plenty, nobody waits at all.
    next.takes(3 * TOGETHER, || Some(6 * TOGETHER as u64));
    next.takes(30 * TOGETHER, || None);
}

/// A dictionary to search in. Words need only our own index of them. The rest is opened when it
/// is asked for: the files of the user are behind a slow door on Android, and there may be a
/// hundred of them, while a reader who has just come needs none.
struct Live {
    path: String,
    /// How our own files for it begin, see `cache_name`.
    own: String,
    store: Arc<dyn Store>,
    /// When it was there the last time already.
    outlines: Option<Arc<start::Outlines>>,
    files: Current,
    dict: OnceLock<Box<dyn Dictionary>>,
    opening: Mutex<()>,
    words: OnceLock<Option<Index>>,
    /// Another one takes its place when it goes deeper into phrases or less deep, see `fit`.
    inner: Mutex<Option<Option<Arc<Index>>>>,
    resources: OnceLock<Option<Index>>,
    texts: OnceLock<Option<Vec<fulltext::Part>>>,
    /// `name.dsl.files.zip` or `name.dsl.dz.files.zip` next to the dictionary, those that there are.
    zips: OnceLock<Vec<Result<Zip>>>,
    /// Folders to look for loose files in, most specific first.
    dirs: Vec<String>,
}
/// The files as they are now: every look at the folders puts a new list there.
type Current = Arc<RwLock<Arc<Files>>>;

#[derive(Serialize, Deserialize, Default)]
struct Settings {
    order: Vec<String>,
    off: HashSet<String>,
    /// Languages chosen by the user instead of the ones found.
    #[serde(default)]
    langs: HashMap<String, (String, String)>,
    /// Names given by the user instead of those the dictionaries have.
    #[serde(default)]
    names: HashMap<String, String>,
    /// Words that the reader calls akin, or not akin.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    akin: Vec<related::Verdict>,
}

/// A Hunspell dictionary among the user's files, read when first needed.
struct Speller {
    path: String,
    /// Of the rules and of the words. With others these are other files.
    sizes: (u64, u64),
    morph: OnceLock<Option<Morph>>,
}

pub struct Engine {
    vfs: Arc<dyn Vfs>,
    store: Arc<dyn Store>,
    files: Current,
    slots: RwLock<Vec<Slot>>,
    settings: Mutex<Settings>,
    spellers: RwLock<Vec<Arc<Speller>>>,
    start: start::Start,
    /// Several windows may look for dictionaries at once.
    looking: Mutex<()>,
    works: Works,
    /// Whoever makes indexes over to another depth, see `fit`.
    fitting: Mutex<()>,
    job: Mutex<Option<texts::Job>>,
    related: related::State,
    /// Files that `serve` gave last.
    served: Mutex<Vec<(String, Arc<Vec<u8>>)>>,
    /// Pictures that the reader has loaded from sites, the oldest first.
    pictures: Mutex<Vec<pictures::Kept>>,
    /// Whether there are recordings in files, as far as somebody has looked.
    sounds: OnceLock<Mutex<sounds::Known>>,
}

/// Words inside a phrase that can lead to it.
const DEEPEST: usize = 9;

/// So much memory an index may take always. Less would only make more parts to put together.
const LEAST: usize = 32 << 20;
/// Of the memory that is free or taken by the index already, one part of so many is for it. The
/// rest is for the page, for the file it reads and for the other apps.
const SHARE: u64 = 3;
/// A process of 32 bits has no more than 2 to 4 GB of addresses, whatever the phone has.
const MOST: u64 = if cfg!(target_pointer_width = "32") { 256 << 20 } else { u64::MAX };

/// How much indexes may take that have taken so much already, when the system could give so much more.
fn share(taken: usize, free: u64) -> usize {
    ((free + taken as u64) / SHARE).min(MOST) as usize
}

/// The lists of a dictionary while it is scanned. On a phone with enough memory they stay there
/// to the end; on another one they go to the disk in sorted parts.
struct Builders {
    words: IndexBuilder,
    inner: IndexBuilder,
    resources: IndexBuilder,
    has_resources: bool,
    /// How many words may stand before the one by which a phrase is found.
    deep: u8,
    store: Arc<dyn Store>,
    least: usize,
    /// At what size to look at the memory again: other apps want it too.
    look: usize,
}
impl Builders {
    fn new(store: Arc<dyn Store>, least: usize, deep: u8) -> Self {
        Builders { words: Default::default(), inner: Default::default(), resources: Default::default(), has_resources: false, deep, store, least, look: least }
    }

    fn make_room(&mut self) {
        let taken = [&self.words, &self.inner, &self.resources].map(IndexBuilder::taken).iter().sum::<usize>();
        if taken < self.look {
            return;
        }
        self.look = taken + self.least / 8;
        let Some(free) = self.store.free() else { return };
        if taken <= share(taken, free) {
            return;
        }
        let done = [&mut self.words, &mut self.inner, &mut self.resources].into_iter().try_for_each(|b| b.spill(|| self.store.scratch()));
        // Without room on the disk the memory is all there is.
        self.look = if done.is_ok() { self.least } else { usize::MAX };
    }
    /// A phrase is found by the words inside, too.
    fn phrase(&mut self, key: &str, word: &str) {
        let mut rest = key;
        for n in 1..=self.deep as u64 {
            let Some((_, tail)) = rest.split_once(' ') else { break };
            self.inner.add_as(tail, word, (n, 0));
            rest = tail;
        }
    }
}
impl Sink for Builders {
    fn word(&mut self, word: &str, loc: (u64, u64)) {
        let key = fold(word);
        self.words.add_as(&key, word, loc);
        self.phrase(&key, word);
        self.make_room();
    }
    fn resource(&mut self, path: &str, loc: (u64, u64)) {
        self.has_resources = true;
        self.resources.add_as(path, path, loc);
        self.make_room();
    }
}

/// Lists that others are made beside.
struct Shared<'a, 'b> {
    lists: Builders,
    work: &'a mut Work<'b>,
}
impl Shared<'_, '_> {
    fn grown(&mut self) {
        let lists = &self.lists;
        self.work.takes([&lists.words, &lists.inner, &lists.resources].iter().map(|l| l.taken()).sum(), || lists.store.free());
    }
}
impl Sink for Shared<'_, '_> {
    fn word(&mut self, word: &str, loc: (u64, u64)) {
        self.lists.word(word, loc);
        self.grown();
    }
    fn resource(&mut self, path: &str, loc: (u64, u64)) {
        self.lists.resource(path, loc);
        self.grown();
    }
}

/// A base form, folded, and the name of the Hunspell dictionary that knows it.
type Stem = (String, String);

/// The words of a text without the punctuation around them.
fn pieces(text: &str) -> Vec<&str> {
    text.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).filter(|w| !w.is_empty()).collect()
}

/// Phrases with some words in their base form ("took out" is "take out"): first those
/// where one word is changed, then two, and so on. Words come folded, with their stems.
fn phrase_stems(words: &[(String, Vec<Stem>)], limit: usize) -> Vec<Stem> {
    let mut out: Vec<Stem> = Vec::new();
    // The phrase so far, the first word that may still change, the dictionary of the first change.
    let mut queue = VecDeque::from([(words.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), 0, "")]);
    while let Some((phrase, from, by)) = queue.pop_front() {
        for (i, (_, stems)) in words.iter().enumerate().skip(from) {
            for (stem, name) in stems {
                if out.len() >= limit {
                    return out;
                }
                let mut next = phrase.clone();
                next[i] = stem;
                let by = if by.is_empty() { name } else { by };
                let text = next.join(" ");
                if !out.iter().any(|o| o.0 == text) {
                    out.push((text, by.to_string()));
                }
                queue.push_back((next, i + 1, by));
            }
        }
    }
    out
}

/// Recordings of words without articles.
fn is_bank(info: &Info) -> bool {
    formats::sounds::BANKS.contains(&info.meta.format.as_str())
}

/// FNV-1a. Ids must stay the same between runs and platforms.
fn hash(s: &str) -> String {
    let h = s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("{h:016x}")
}

/// Dictionaries that are out of reach, and since when, in seconds.
const AWAY: &str = "away.json";
const AWAY_FOR: u64 = 30 * 24 * 60 * 60;

/// What a file of a dictionary is for, by the end of its name: "words", without which it cannot be used, or one of the
/// things that are prepared apart. None for the small rest.
fn purpose(kind: &str) -> Option<&'static str> {
    match kind.trim_end_matches(|c: char| c.is_ascii_digit()) {
        "words" | "inner" | "files" => Some("words"),
        "kin" | "ties" | "tiesat" | "lone" | "tries" => Some("related"),
        "texts" | "text" | "list" => Some("texts"),
        "from" | "signs" | "langs" => Some("web"),
        _ => None,
    }
}

/// Whether a name begins as those of `cache_name` and `Speller::saved` do, up to the dot.
fn is_own(name: &str) -> bool {
    let mut parts = name.trim_end_matches('.').split('-');
    let hex = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_hexdigit());
    parts.next().is_some_and(|id| id.len() == 16 && hex(id)) && (1..=2).contains(&parts.clone().count()) && parts.all(hex)
}

impl Engine {
    pub fn new(vfs: Arc<dyn Vfs>, store: Arc<dyn Store>) -> Self {
        let settings = store
            .get("settings.json")
            .and_then(|s| io::read_all(&*s).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let pictures = Mutex::new(pictures::list(&*store));
        let files = Arc::new(RwLock::new(Arc::new(Files::new(vfs.clone()))));
        Engine {
            vfs,
            store,
            files,
            slots: RwLock::default(),
            settings: Mutex::new(settings),
            spellers: RwLock::default(),
            start: start::Start::default(),
            looking: Mutex::default(),
            works: Works::default(),
            fitting: Mutex::default(),
            job: Mutex::default(),
            related: Default::default(),
            served: Mutex::default(),
            pictures,
            sounds: OnceLock::new(),
        }
    }

    /// One entry point for every host. Errors come back as text for the user.
    pub fn call(&self, method: &str, args: &Value) -> std::result::Result<Value, String> {
        let s = |k: &str| args[k].as_str().unwrap_or("");
        let r = match method {
            "refresh" => self.refresh(args["quick"].as_bool().unwrap_or(false), args["again"].as_bool().unwrap_or(false)),
            "dicts" => Ok(self.dicts()),
            "index" => self.index(s("id"), args["again"].as_bool().unwrap_or(false)),
            // Those that have gone meanwhile are left out.
            "index_all" => Ok(args["ids"].as_array().into_iter().flatten().filter_map(|id| self.index(id.as_str()?, false).ok()).collect()),
            "arrange" => self.arrange(args),
            "settings" => Ok(json!(*self.settings.lock().unwrap())),
            "restore" => self.restore(args),
            "codes" => Ok(json!(lang::codes().collect::<Vec<_>>())),
            "morphology" => Ok(self.morphology()),
            // Loads what the first search would otherwise wait for.
            "warm" => {
                self.warm();
                Ok(Value::Null)
            }
            "forget" => {
                // Nobody waits for other work with the list of dictionaries in hand.
                let info = self.slots.read().unwrap().iter().find(|x| x.info.id == s("id")).map(|x| x.info.clone());
                if let Some(info) = info {
                    ["words", "inner", "files", "icon"].iter().for_each(|k| self.store.remove(&Self::cache_name(&info, k)));
                    self.drop_texts(&info);
                    self.drop_related(&info);
                    self.forget_sounds(&info);
                }
                self.drop_places(s("id"));
                self.drop_pictures(s("id"))
            }
            "files" => self.belongings(s("id")),
            "about" => self.about(s("id"), s("lang")),
            "dates" => Ok(self.dates(&args["ids"])),
            "with_sounds" => Ok(self.with_sounds()),
            "languages" => self.languages(s("id"), args),
            "rename" => self.rename(s("id"), s("name")),
            "suggest" => self.suggest_expected(s("query"), args),
            "lookup" => self.lookup_expected(s("word"), args),
            "texts" => self.texts(s("query"), &self.chosen(args), &args["from"], args["limit"].as_u64().unwrap_or(40) as usize),
            "index_text" => self.index_text(s("id"), args["again"].as_bool().unwrap_or(false)),
            "forget_text" => self.forget_text(s("id")),
            "fit" => {
                self.go_deep(args["deep"].as_u64().unwrap_or(1));
                self.fit();
                Ok(Value::Null)
            }
            "room" => Ok(self.room()),
            "clear" => self.clear(s("kind")),
            "text" => self.text(s("id"), s("word")),
            "gist" => self.gist(s("word"), &self.chosen(args), args["whole"].as_bool().unwrap_or(false)),
            "card" => self.card(s("word"), &self.chosen(args), args["strict"] == true),
            "headwords" => self.headwords(s("id"), s("filter"), args["from"].as_u64().unwrap_or(0) as u32, args["limit"].as_u64().unwrap_or(200) as usize),
            "neighbours" => self.neighbours(s("id"), args["word"].as_str(), args["from"].as_u64().unwrap_or(0) as u32, args["limit"].as_u64().unwrap_or(200) as usize),
            "leaf" => self.leaf(args),
            "related_all" => self.related_all(&args["of"], &self.among(args), args["web"] == true, args["reads"].as_str().unwrap_or("")),
            "related_why" => self.related_why(&args["of"], &self.among(args), &args["words"], args["meaning"] == true),
            "related_two" => self.related_two(&args["of"], &args["with"], &self.among(args), args["typed"].as_str()),
            "related_beside" => self.related_beside(&args["of"], &args["with"], s("lang")),
            "related_abroad" => self.related_abroad(&args["of"], &self.among(args)),
            "related_nest" => self.related_nest(s("lang"), &args["words"]),
            "related_grades" => self.related_grades(s("lang"), &self.among(args)),
            "related_sounds" => self.related_sounds(s("lang"), s("other"), &self.among(args)),
            "sound_langs" => self.sound_langs(s("lang"), &self.among(args)),
            "related_judge" => self.related_judge(s("lang"), s("word"), s("other"), args["akin"].as_bool()),
            "related" => self.related(s("id"), s("word")),
            "related_ready" => Ok(self.related_ready()),
            // For experiments.
            "dump" => self.dump(s("id"), s("path")),
            "dump_texts" => self.dump_texts(s("id"), s("path")),
            "web" => self.web(args),
            "elsewhere" => self.elsewhere(args),
            "sound_pairs" => self.sound_pairs([s("lang"), s("other")]),
            "translations" => self.translations(s("path"), args["most"].as_u64().unwrap_or(200_000) as usize, args["threads"].as_u64().unwrap_or(4) as usize),
            "weave" => self.weave_step(args["again"] == true),
            "said" => Ok(json!(related::SAID.lock().unwrap().replace(vec![]))),
            "relate" if args["keep"] == true => self.relate_later(),
            "relate" if args["id"].is_null() => self.relate_next(),
            "relate" => self.relate(s("id")),
            "article" => self.article(s("id"), s("word"), serde_json::from_value(args["look"].clone()).unwrap_or_default()),
            "media" => self.media(s("id"), s("name")),
            "icon" => self.icon(s("id")),
            "pictures" => self.pictures(s("id"), s("word")),
            "picture_address" => {
                let look = serde_json::from_value(args["look"].clone()).unwrap_or_default();
                Ok(json!(self.kept_address(s("url"), args["served"] == true, &look)))
            }
            "far_sound" => self.far_sound(s("id"), s("word"), s("url")),
            "keep_picture" => self.keep_picture(s("id"), s("url"), s("data")),
            _ => bad(format!("unknown method {method}")),
        };
        r.map_err(|e| e.to_string())
    }

    fn dicts(&self) -> Value {
        json!(self.slots.read().unwrap().iter().map(|s| s.info.told()).collect::<Vec<_>>())
    }

    /// Looks at the files again. With `quick` what is known is enough: from another window, or
    /// from the last time. Files that are the same are not opened. With `again` the reader has asked
    /// for it: nothing is left out, and what could not be read is tried once more.
    fn refresh(&self, quick: bool, again: bool) -> Result<Value> {
        if quick && !self.slots.read().unwrap().is_empty() {
            return Ok(self.dicts());
        }
        let _one = self.looking.lock().unwrap_or_else(|e| e.into_inner());
        // Somebody else may have recalled them meanwhile.
        let known = !self.slots.read().unwrap().is_empty() || self.recall();
        if quick && known {
            return Ok(self.dicts());
        }
        let list = self.vfs.list(match (quick, again) {
            (true, _) => Look::Known,
            (_, true) => Look::All,
            _ => Look::Changed,
        });
        let mut paths: Vec<_> = list.iter().filter(|f| formats::is_main_file(&f.0)).cloned().collect();
        paths.sort();
        let files = Arc::new(Files::known(self.vfs.clone(), list));
        // Many programs have files called `.index`.
        paths.retain(|f| match f.0.to_lowercase().strip_suffix(".index") {
            Some(base) => [".dict", ".dict.dz"].iter().any(|e| files.real().contains_key(&format!("{base}{e}"))),
            // And others have files called `CATALOG`.
            None if formats::is_book_list(&f.0) => {
                let dir = formats::stem(&f.0).to_lowercase();
                files.real().keys().any(|n| n.strip_prefix(&dir).is_some_and(formats::is_of_book))
            }
            None => true,
        });
        paths.extend(formats::sounds::folders(files.real().values(), &paths));
        self.meet_spellers(&files);
        // Whoever finds files without a list needs no other one after this.
        *self.files.write().unwrap() = if self.vfs.find("").is_some() { Arc::new(Files::new(self.vfs.clone())) } else { files.clone() };

        let old: HashMap<String, Slot> =
            // Copies: other windows go on searching meanwhile.
            if self.outdated() { HashMap::new() } else { self.slots.read().unwrap().iter().map(|s| (s.info.id.clone(), s.clone())).collect() };
        let slots = each(paths, |(path, size)| {
            let id = hash(&path);
            let picture = formats::icon_paths(&path).find_map(|p| files.real().get(&p)).cloned();
            let body = Self::body(&files, &path, size);
            let known = old.get(&id).filter(|s| {
                s.info.size == size
                    && match s.info.state {
                        State::Ready => s.live.as_ref().is_some_and(|l| l.is_there()),
                        State::New => !again,
                        // It took long to find that out, and it would again.
                        State::Error => !again && s.info.failed == Self::beside(&files, &path),
                    }
            });
            if let Some(slot) = known {
                return Slot { info: Info { picture, body, ..slot.info.clone() }, live: slot.live.clone() };
            }
            let mut info = Info {
                id,
                size,
                body,
                meta: Meta::default(),
                words: 0,
                own: None,
                title: None,
                enabled: true,
                state: State::New,
                error: String::new(),
                texts: false,
                picture,
                failed: String::new(),
                path,
            };
            let live = match self.open_dict(&files, &mut info) {
                Ok(dict) => self.open_indexed(&mut info, dict),
                Err(e) => {
                    Self::fail(&files, &mut info, e.to_string());
                    None
                }
            };
            Slot { info, live }
        });
        let before = std::mem::replace(&mut *self.slots.write().unwrap(), slots);
        self.served.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.start.forget();
        self.apply_settings();
        self.save_catalogue();
        self.save_outlines();
        // A browser has neither names nor a clock.
        if !quick && !cfg!(target_family = "wasm") {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs());
            self.sweep(before.into_iter().map(|s| s.info.id), now);
        }
        Ok(self.dicts())
    }

    /// Clears away what was made for files that are no longer there, or that are others now. `before` are the
    /// dictionaries of the last time.
    fn sweep(&self, before: impl Iterator<Item = String>, now: u64) {
        let whole = self.vfs.whole();
        let (mut ids, mut used) = (HashSet::new(), HashSet::new());
        for s in self.slots.read().unwrap().iter() {
            ids.insert(s.info.id.clone());
            used.insert(Self::cache_name(&s.info, ""));
        }
        // Those that are only out of reach may come back, and to index them again takes long.
        let known: BTreeMap<String, u64> = self.store.get(AWAY).and_then(|s| serde_json::from_slice(&io::read_all(&*s).ok()?).ok()).unwrap_or_default();
        let mut away = known.clone();
        if !whole {
            before.for_each(|id| _ = away.entry(id).or_insert(now));
        }
        // With a clock that was wrong they are kept too long rather than too short.
        away.retain(|id, since| !ids.contains(id) && now.saturating_sub(*since) < AWAY_FOR);
        if away != known && self.store.put(AWAY, &serde_json::to_vec(&away).unwrap()).is_err() || !whole {
            return;
        }
        used.extend(self.spellers.read().unwrap().iter().map(|s| s.saved().replace("morph", "")));
        for name in self.store.names() {
            let Some(own) = name.find('.').map(|n| &name[..=n]) else { continue };
            if is_own(own) && !used.contains(own) && !away.contains_key(&own[..16]) {
                self.store.remove(&name);
            }
        }
        ids.extend(away.into_keys());
        self.keep_pictures_of(&ids);
    }

    /// Hunspell dictionaries among the files. Those that are the same stay open.
    fn meet_spellers(&self, files: &Files) {
        let words = |rules: &str| files.real().get(&(rules.to_string() + ".dic")).map_or(0, |f| f.1);
        let speller = |(name, f): (&String, &(String, u64))| Some((f.0.clone(), (f.1, words(name.strip_suffix(".aff")?))));
        let mut found: Vec<_> = files.real().iter().filter_map(speller).collect();
        found.sort();
        let mut spellers = self.spellers.write().unwrap();
        let mut old = std::mem::take(&mut *spellers);
        for (path, sizes) in found {
            let same = old.iter().position(|s| s.path == path && s.sizes == sizes).map(|i| old.remove(i));
            spellers.push(same.unwrap_or_else(|| Speller::new(path, sizes)));
        }
        old.iter().for_each(|s| self.store.remove(&s.saved()));
    }

    fn morph<'a>(&self, speller: &'a Speller) -> Option<&'a Morph> {
        let open = || {
            let name = speller.saved();
            if let Some(m) = self.store.get(&name).and_then(|s| Morph::load(&io::read_all(&*s).ok()?).ok()) {
                return Some(m);
            }
            let files = self.files.read().unwrap().clone();
            let m = Morph::open(&*files, &speller.path).ok()?;
            // Without it the next start is slower, and that is all.
            let _ = self.store.put(&name, &m.save());
            Some(m)
        };
        speller.morph.get_or_init(open).as_ref()
    }

    /// How large the files with the articles are. Asked for by name: going through all files for each dictionary takes long.
    fn body(files: &Files, main: &str, size: u64) -> u64 {
        if formats::is_book_list(main) {
            let dir = formats::stem(main).to_lowercase();
            return files.real().iter().filter(|(name, _)| name.strip_prefix(&dir).is_some_and(formats::is_of_book)).map(|(_, f)| f.1).sum();
        }
        let main = main.to_lowercase();
        let of = |name: String| files.real().get(&name).map(|f| f.1);
        if let Some(base) = main.strip_suffix(".ifo").or(main.strip_suffix(".index")) {
            return [".dict", ".dict.dz"].iter().find_map(|e| of(format!("{base}{e}"))).unwrap_or(size);
        }
        if let Some(base) = main.strip_suffix(".zimaa") {
            let tails = (b'a'..=b'z').flat_map(|a| (b'a'..=b'z').map(move |b| [a, b].map(char::from)));
            return tails.map_while(|[a, b]| of(format!("{base}.zim{a}{b}"))).sum();
        }
        size
    }

    /// The files of a dictionary besides the main one.
    fn companions(files: &Files, main: &str) -> Vec<(String, u64)> {
        let stem = formats::stem(main).to_lowercase();
        let own = |(name, f): &(&String, &(String, u64))| f.0 != main && name.strip_prefix(&stem).is_some_and(|tail| formats::is_companion(main, tail));
        let mut all: Vec<_> = files.real().iter().filter(own).map(|(_, f)| f.clone()).collect();
        all.sort();
        all
    }

    fn beside(files: &Files, main: &str) -> String {
        hash(&json!(Self::companions(files, main)).to_string())
    }
    fn fail(files: &Files, info: &mut Info, error: String) {
        info.state = State::Error;
        info.error = error;
        info.failed = Self::beside(files, &info.path);
    }

    /// The files of all dictionaries that serve one purpose, those of dictionaries out of reach among them.
    fn files_for(&self, wanted: &str) -> impl Iterator<Item = String> {
        let is = |name: &String| name.split_once('.').is_some_and(|(own, kind)| is_own(own) && purpose(kind) == Some(wanted));
        self.store.names().into_iter().filter(is).collect::<Vec<_>>().into_iter()
    }

    /// How many bytes the files for each purpose take.
    fn room(&self) -> Value {
        let mut room: Value = ["words", "related", "texts"].iter().map(|kind| (kind.to_string(), json!(self.files_for(kind).map(|name| self.store.size(&name)).sum::<u64>()))).collect();
        room["web"] = json!(self.web_room());
        room
    }

    /// Deletes for all dictionaries what was prepared apart, and answers what is left as `room` does.
    fn clear(&self, kind: &str) -> Result<Value> {
        match kind {
            // What all of them know together is made of it.
            "related" => {
                self.clear_related();
                self.clear_web();
            }
            "web" => self.clear_web(),
            "texts" => self.clear_texts(),
            _ => return bad("nothing else can be cleared"),
        }
        Ok(self.room())
    }

    fn cache_name(info: &Info, kind: &str) -> String {
        format!("{}-{:x}.{kind}", info.id, info.size)
    }

    /// Opens the files of a dictionary and learns its name and languages.
    fn open_dict(&self, files: &Files, info: &mut Info) -> Result<Box<dyn Dictionary>> {
        let dict = match formats::open(files, &info.path) {
            Ok(d) => d,
            Err(e) => {
                info.meta.name = info.path.rsplit('/').next().unwrap_or("").to_string();
                return Err(e);
            }
        };
        info.meta = dict.meta().clone();
        let code = |s: &str| lang::code(s).to_string();
        (info.meta.from, info.meta.to) = (code(&info.meta.from), code(&info.meta.to));
        let (known, whole) = (!info.meta.from.is_empty() || !info.meta.to.is_empty(), !info.meta.from.is_empty() && !info.meta.to.is_empty());
        if !whole {
            let file = info.path.rsplit('/').next().unwrap_or("");
            // A name with one language tells less than a dictionary that names one itself.
            if let Some((from, to)) = lang::of_names(&info.meta.name, file).filter(|l| !known || !l.0.is_empty() && !l.1.is_empty()) {
                (info.meta.from, info.meta.to) = (from.into(), to.into());
            }
        }
        Ok(dict)
    }

    /// Opens the index of a dictionary when there is one.
    fn open_indexed(&self, info: &mut Info, dict: Box<dyn Dictionary>) -> Option<Arc<Live>> {
        info.state = State::New;
        let live = self.live_as(info, None);
        info.words = live.index(&live.words, "words")?.count;
        info.state = State::Ready;
        info.error.clear();
        info.failed.clear();
        info.texts = live.texts().is_some();
        live.opened(&*dict);
        let _ = live.dict.set(dict);
        Some(Arc::new(live))
    }
    /// Everything about it can wait.
    fn live_as(&self, info: &Info, outlines: Option<Arc<start::Outlines>>) -> Live {
        let dir = info.path.rsplit_once('/').map_or(String::new(), |d| format!("{}/", d.0));
        let mut dirs = formats::beside(&info.path).map(|b| format!("{b}.files/")).to_vec();
        dirs.extend([format!("{dir}res/"), dir]);
        Live {
            path: info.path.clone(),
            own: Self::cache_name(info, ""),
            store: self.store.clone(),
            outlines,
            files: self.files.clone(),
            dict: OnceLock::new(),
            opening: Mutex::default(),
            words: OnceLock::new(),
            inner: Mutex::default(),
            resources: OnceLock::new(),
            texts: OnceLock::new(),
            zips: OnceLock::new(),
            dirs,
        }
    }

    /// The same dictionary with its files opened anew, but for the index of phrases: what `outlines` knew of that one
    /// may be out of date.
    fn live_again(&self, info: &Info, old: &Live) -> Live {
        let live = self.live_as(info, old.outlines.clone());
        *live.inner.lock().unwrap_or_else(|e| e.into_inner()) = old.inner.lock().unwrap_or_else(|e| e.into_inner()).clone();
        live
    }

    /// Builds the index of one dictionary. Long: up to a minute on a phone.
    fn index(&self, id: &str, again: bool) -> Result<Value> {
        let mut work = self.works.begin(id);
        let Some(mut info) = self.slots.read().unwrap().iter().find(|s| s.info.id == id).map(|s| s.info.clone()) else {
            return bad("no such dictionary");
        };
        if info.state == State::Ready && !again {
            return Ok(info.told());
        }
        let files = self.files.read().unwrap().clone();
        let mut run = || -> Result<Option<Arc<Live>>> {
            let dict = self.open_dict(&files, &mut info)?;
            let mut b = Shared { lists: Builders::new(self.store.clone(), LEAST, self.deep_now()), work: &mut work };
            dict.scan(&mut b)?;
            let b = b.lists;
            // They refer to entries by their numbers.
            self.drop_texts(&info);
            self.drop_related(&info);
            self.drop_outlines();
            // Each is let go of before the next one is sorted.
            let save = |kind, list: IndexBuilder| self.store.write(&Self::cache_name(&info, kind), &mut |out| list.write(out));
            if b.has_resources {
                save("files", b.resources)?;
            }
            self.store.write(&Self::cache_name(&info, "inner"), &mut |out| b.inner.pack(out, b.deep))?;
            // Written last: its presence means the index is complete.
            save("words", b.words)?;
            Ok(self.open_indexed(&mut info, dict))
        };
        let live = match run() {
            Ok(Some(l)) => Some(l),
            other => {
                Self::fail(&files, &mut info, other.err().map_or("the index was not saved".into(), |e| e.to_string()));
                None
            }
        };
        let (chosen, name) = {
            let s = self.settings.lock().unwrap();
            (s.langs.get(id).cloned(), s.names.get(id).cloned())
        };
        info.title = name.map(|name| std::mem::replace(&mut info.meta.name, name));
        info.own = chosen.is_some().then(|| (info.meta.from.clone(), info.meta.to.clone()));
        if let Some(chosen) = chosen {
            (info.meta.from, info.meta.to) = chosen;
        }
        // Whoever looks at the files now puts back what was there when that began.
        let look = self.looking.lock().unwrap_or_else(|e| e.into_inner());
        let mut slots = self.slots.write().unwrap();
        if let Some(slot) = slots.iter_mut().find(|s| s.info.id == id) {
            info.enabled = slot.info.enabled;
            *slot = Slot { info: info.clone(), live };
        }
        drop((slots, look));
        self.forget_sounds(&info);
        self.save_catalogue();
        Ok(info.told())
    }

    /// What is known about a dictionary from itself or from an `.ann` file next to it, or null.
    fn about(&self, id: &str, reader: &str) -> Result<Value> {
        let Some(slot) = self.slots.read().unwrap().iter().find(|s| s.info.id == id).cloned() else { return bad("no such dictionary") };
        let files = self.files.read().unwrap().clone();
        let path = &slot.info.path;
        let beside = || {
            let file = files.open(&format!("{}.ann", formats::stem(path))).ok()?;
            formats::annotation(&io::read_all(&*file).ok()?, lang::code(reader))
        };
        let inside = || match &slot.live {
            Some(live) => live.dict().ok()?.about(),
            None => formats::open(&*files, path).ok()?.about(),
        };
        Ok(json!(beside().or_else(inside)))
    }

    /// When the main files of these dictionaries were changed, by their ids. The system is asked
    /// about each, and a list of dictionaries can do without that until it is sorted.
    fn dates(&self, ids: &Value) -> Value {
        let wanted: HashSet<&str> = ids.as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let all = self.slots.read().unwrap().iter().filter(|s| wanted.contains(&*s.info.id)).map(|s| (s.info.id.clone(), s.info.path.clone())).collect();
        let files = self.files.read().unwrap().clone();
        let dates = each(all, |(id, path): (String, String)| {
            // A folder with recordings is as old as its first one.
            let file = if path.ends_with('/') { files.real().values().map(|f| &f.0).filter(|f| f.starts_with(&path)).min() } else { Some(&path) };
            Some((id, json!(self.vfs.changed(file?)?)))
        });
        Value::Object(dates.into_iter().flatten().collect())
    }

    /// Every file of a dictionary, the main one first.
    fn belongings(&self, id: &str) -> Result<Value> {
        let slots = self.slots.read().unwrap();
        let Some(slot) = slots.iter().find(|s| s.info.id == id) else { return bad("no such dictionary") };
        let main = &slot.info.path;
        if main.ends_with('/') {
            let mut all = self.files.read().unwrap().list(Look::Known);
            all.retain(|f| f.0.starts_with(main.as_str()));
            return Ok(json!(all.into_iter().map(|f| f.0).collect::<Vec<_>>()));
        }
        let mut out = vec![main.clone()];
        out.extend(Self::companions(&self.files.read().unwrap(), main).into_iter().map(|f| f.0));
        Ok(json!(out))
    }

    /// Sets languages of a dictionary; without them goes back to its own.
    fn languages(&self, id: &str, args: &Value) -> Result<Value> {
        {
            let mut s = self.settings.lock().unwrap();
            match (args["from"].as_str(), args["to"].as_str()) {
                (Some(from), Some(to)) => s.langs.insert(id.into(), (from.into(), to.into())),
                _ => s.langs.remove(id),
            };
            self.store.put("settings.json", &serde_json::to_vec(&*s).unwrap())?;
        }
        self.start.forget();
        self.apply_settings();
        Ok(self.dicts())
    }

    /// Gives a dictionary another name, only here: its files stay as they are. Without one it goes back to its own.
    fn rename(&self, id: &str, name: &str) -> Result<Value> {
        let own = self.slots.read().unwrap().iter().find(|x| x.info.id == id).map(|x| x.info.title.as_ref().unwrap_or(&x.info.meta.name).clone());
        let Some(own) = own else { return bad("no such dictionary") };
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        {
            let mut s = self.settings.lock().unwrap();
            if name.is_empty() || name == own { s.names.remove(id) } else { s.names.insert(id.into(), name) };
            self.store.put("settings.json", &serde_json::to_vec(&*s).unwrap())?;
        }
        self.start.forget();
        self.apply_settings();
        Ok(self.dicts())
    }

    /// Dictionaries that are missing now, say from a backup that was loaded before their folder was chosen,
    /// keep their places after the others.
    fn arrange(&self, args: &Value) -> Result<Value> {
        let mut order: Vec<String> = serde_json::from_value(args["order"].clone()).or_else(|_| bad("order"))?;
        let mut off: HashSet<String> = serde_json::from_value(args["off"].clone()).or_else(|_| bad("off"))?;
        let mut known: HashSet<String> = self.slots.read().unwrap().iter().map(|s| s.info.id.clone()).collect();
        known.extend(order.iter().cloned());
        {
            let mut s = self.settings.lock().unwrap();
            order.extend(s.order.iter().filter(|id| !known.contains(*id)).cloned());
            off.extend(s.off.iter().filter(|id| !known.contains(*id)).cloned());
            (s.order, s.off) = (order, off);
            self.store.put("settings.json", &serde_json::to_vec(&*s).unwrap())?;
        }
        self.start.forget();
        self.apply_settings();
        Ok(self.dicts())
    }

    /// Puts what `settings` has told in place of the present ones. The dictionaries may come later.
    fn restore(&self, args: &Value) -> Result<Value> {
        let new: Settings = serde_json::from_value(args.clone()).or_else(|_| bad("settings"))?;
        self.store.put("settings.json", &serde_json::to_vec(&new).unwrap())?;
        *self.settings.lock().unwrap() = new;
        self.start.forget();
        self.apply_settings();
        Ok(self.dicts())
    }

    fn apply_settings(&self) {
        let s = self.settings.lock().unwrap();
        let place: HashMap<&str, usize> = s.order.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect();
        let mut slots = self.slots.write().unwrap();
        // New ones come last, and recordings after them.
        slots.sort_by_key(|x| (place.get(x.info.id.as_str()).copied().unwrap_or(usize::MAX), is_bank(&x.info)));
        for x in slots.iter_mut() {
            x.info.enabled = !s.off.contains(&x.info.id);
            if let Some((from, to)) = x.info.own.take() {
                (x.info.meta.from, x.info.meta.to) = (from, to);
            }
            if let Some(chosen) = s.langs.get(&x.info.id) {
                x.info.own = Some((x.info.meta.from.clone(), x.info.meta.to.clone()));
                (x.info.meta.from, x.info.meta.to) = chosen.clone();
            }
            if let Some(title) = x.info.title.take() {
                x.info.meta.name = title;
            }
            if let Some(name) = s.names.get(&x.info.id) {
                x.info.title = Some(std::mem::replace(&mut x.info.meta.name, name.clone()));
            }
        }
    }

    fn active(&self) -> Dicts {
        let slots = self.slots.read().unwrap();
        slots.iter().filter(|s| s.info.enabled).filter_map(|s| Some((s.info.clone(), s.live.clone()?))).collect()
    }

    /// Dictionaries to search in: those listed in `dicts`, in that order, or all; before them the one in `first`.
    fn chosen(&self, args: &Value) -> Dicts {
        let mut all = self.active();
        if let Some(ids) = args["dicts"].as_array() {
            let place: HashMap<&str, usize> = ids.iter().filter_map(Value::as_str).zip(0..).collect();
            all.retain(|d| place.contains_key(&d.0.id[..]));
            all.sort_by_key(|d| place[&d.0.id[..]]);
        }
        // The one whose list the word comes from, also when it is off or not among the others.
        if let Some(first) = args["first"].as_str().and_then(|id| self.live(id).ok()) {
            all.retain(|d| d.0.id != first.0.id);
            all.insert(0, first);
        }
        all
    }

    /// The ids of these.
    fn among(&self, args: &Value) -> HashSet<String> {
        self.chosen(args).into_iter().map(|d| d.0.id).collect()
    }

    /// Hunspell dictionaries and how many words each has: none when it cannot be read.
    fn morphology(&self) -> Value {
        let spellers = self.spellers.read().unwrap().clone();
        json!(spellers.iter().map(|s| json!({ "path": s.path, "words": self.morph(s).map_or(0, Morph::len) })).collect::<Vec<_>>())
    }

    /// Words or phrases this one is a form of, folded, each with the Hunspell dictionary that says so.
    fn stems(&self, text: &str) -> Vec<Stem> {
        let words = pieces(text);
        if words.len() < 2 {
            return self.word_stems(text);
        }
        if words.len() > 8 {
            return vec![];
        }
        let words: Vec<_> = words.iter().map(|w| (fold(w), self.word_stems(w))).collect();
        phrase_stems(&words, 32)
    }

    fn word_stems(&self, word: &str) -> Vec<Stem> {
        let spellers = self.spellers.read().unwrap().clone();
        let mut out: Vec<Stem> = Vec::new();
        for speller in &spellers {
            let Some(m) = self.morph(speller) else { continue };
            for s in m.stems(word).iter().map(|s| fold(s)) {
                if !out.iter().any(|o| o.0 == s) {
                    out.push((s, formats::stem(&speller.path).rsplit('/').next().unwrap_or("").to_string()));
                }
            }
        }
        out
    }

    fn suggest(&self, query: &str, limit: usize, deep: u64, dicts: &Dicts) -> Result<Value> {
        let key = fold(query);
        if let Some(mask) = Mask::new(query) {
            let found = collect(dicts, &mask.start, limit, Some(&mask))?;
            // A question mark may be just that.
            if !found.is_empty() || !query.trim_end().ends_with('?') {
                let list: Vec<_> = found.iter().take(limit).map(|((_, w), n)| json!({ "word": w, "dicts": n, "inner": false })).collect();
                return Ok(json!({ "words": list, "similar": false, "mask": true }));
            }
        }
        // Everything begins with nothing: all the words there are would be read, and none shown.
        if key.is_empty() {
            return Ok(json!({ "words": [], "similar": false }));
        }
        let words = collect(dicts, &key, limit, None)?;
        let mut inner = if deep > 0 { collect_inner(dicts, &key, limit, deep)? } else { vec![] };
        inner.retain(|w| !words.contains_key(&(fold(&w.0), w.0.clone())));
        let mut similar = false;
        let mut list = Vec::new();
        if words.is_empty() && inner.is_empty() {
            similar = true;
            list = self.similar(query, &key, dicts, limit.min(20))?;
        }
        let row = |word: &str, n: usize, inner: bool| json!({ "word": word, "dicts": n, "inner": inner });
        // Phrases always get some room, however many words begin with the query.
        let room = limit - inner.len().min(limit / 4);
        words.iter().take(room).for_each(|((_, w), n)| list.push(row(w, *n, false)));
        let left = limit.saturating_sub(list.len());
        inner.iter().take(left).for_each(|(w, n)| list.push(row(w, *n, true)));
        Ok(json!({ "words": list, "similar": similar }))
    }

    /// Guesses for a word that is not in any dictionary, best first.
    fn similar(&self, query: &str, key: &str, dicts: &Dicts, limit: usize) -> Result<Vec<Value>> {
        // The other keyboard layout or alphabet: words may go on after what is typed.
        let mut words = Vec::new();
        let list = |found: Found| found.into_iter().map(|((_, w), n)| (w, n));
        for found in each(readings(query), |r| collect(dicts, &fold(&r), limit, None)) {
            words.extend(list(found?));
        }

        // Words in the order of the forms, and how many dictionaries have them.
        let exact = |forms: Vec<String>| -> Result<Vec<(String, usize)>> {
            let mut found: BTreeMap<(usize, String), usize> = BTreeMap::new();
            for mine in written(dicts, &forms) {
                mine?.into_iter().for_each(|w| *found.entry(w).or_default() += 1);
            }
            Ok(found.into_iter().map(|((_, w), n)| (w, n)).collect())
        };
        let mut forms: Vec<String> = self.stems(query).into_iter().map(|s| s.0).collect();
        forms.extend(base_forms(query));
        words.extend(exact(forms)?);
        // A typing mistake.
        let mut typos = exact(edits(key))?;
        typos.sort_by_key(|w| std::cmp::Reverse(w.1));
        words.extend(typos);
        if words.is_empty() && key.chars().count() >= 5 {
            words = two_mistakes(dicts, key)?;
        }
        if words.is_empty() {
            // Without letters from the end, as many as it takes for something to match.
            let mut most = 0;
            for common in each(dicts.iter().collect(), |(_, live)| live.words().common(key)) {
                most = most.max(common?);
            }
            let short: String = key.char_indices().take_while(|(i, c)| i + c.len_utf8() <= most).map(|x| x.1).collect();
            if short.chars().count() > 1 {
                words = list(collect(dicts, &short, limit, None)?).collect();
            }
        }
        let mut seen = HashSet::new();
        words.retain(|w| seen.insert(w.0.clone()));
        Ok(words.into_iter().take(limit).map(|(w, n)| json!({ "word": w, "dicts": n, "inner": false })).collect())
    }

    /// Which dictionaries have the word or its base forms. `words` of each are what its
    /// card shows: the word itself first, then the forms that Hunspell dictionaries know. A word
    /// that only looks like it without its marks comes after those. `names`, where they differ from
    /// that, are its entries as the dictionary writes them, see [`names`].
    fn lookup(&self, word: &str, dicts: &Dicts) -> Result<Value> {
        let (key, its) = (fold(word), marks(word));
        let stems: Vec<_> = self.stems(word).into_iter().filter(|s| s.0 != key).collect();
        // The word itself, and after it the base forms.
        let forms: Vec<_> = std::iter::once(key).chain(stems.iter().map(|s| s.0.clone())).collect();
        let mut found = Vec::new();
        // The base form as it is written in the first dictionary that has it.
        let mut bases: Vec<Option<String>> = vec![None; stems.len()];
        for ((info, _), mine) in dicts.iter().zip(written(dicts, &forms)) {
            let mut mine = mine?;
            // "Fahrt" has the letters of "fährt", but is another word than the one that was asked for.
            let other = its != 0 && !mine.iter().any(|w| w.0 == 0 && marks(&w.1) == its);
            let names = names(word, other, &mine);
            // Of several entries with the same letters the first one.
            mine.dedup_by_key(|w| w.0);
            mine.sort_by_key(|w| (other && w.0 == 0, w.0));
            let mut words: Vec<String> = Vec::new();
            for (i, form) in mine {
                let Some(i) = i.checked_sub(1) else { words.push(word.into()); continue };
                bases[i].get_or_insert_with(|| form.clone());
                words.push(form);
            }
            if let Some(first) = words.first() {
                let mut one = json!({ "id": info.id, "name": info.meta.name, "format": info.meta.format, "word": first, "words": words });
                if names != words {
                    one["names"] = json!(names);
                }
                found.push(one);
            }
        }
        // The word itself when any dictionary has it.
        let shown = if found.iter().any(|f| f["word"] == word) { word } else { found.first().and_then(|f| f["word"].as_str()).unwrap_or(word) };
        let parts = if found.is_empty() { self.parts(word, dicts)? } else { vec![] };
        let bases: Vec<_> = stems.iter().zip(&bases).filter_map(|((_, by), base)| Some(json!({ "word": base.as_ref()?, "form": by }))).collect();
        Ok(json!({ "word": shown, "dicts": found, "parts": parts, "bases": bases }))
    }

    /// A phrase that is in no dictionary, cut into the longest pieces that are.
    fn parts(&self, phrase: &str, dicts: &Dicts) -> Result<Vec<Value>> {
        let words = pieces(phrase);
        if !(2..=40).contains(&words.len()) {
            return Ok(vec![]);
        }
        let stems: Vec<_> = words.iter().map(|w| (fold(w), self.word_stems(w))).collect();
        let forms = |at: usize, n: usize| -> Vec<String> {
            let itself = fold(&words[at..at + n].join(" "));
            // Fewer than for a whole query: this runs for every piece of a long text.
            let stems = phrase_stems(&stems[at..at + n], if n == 1 { usize::MAX } else { 6 });
            std::iter::once(itself).chain(stems.into_iter().map(|s| s.0)).collect()
        };
        // How long a piece can be that begins there.
        let longest = |at: usize| (words.len() - at).min(6);
        // As they are written in the first dictionary that has them. All at once, for there may be hundreds.
        let all: Vec<_> = (0..words.len()).flat_map(|at| (1..=longest(at)).map(move |n| (at, n))).flat_map(|(at, n)| forms(at, n)).collect();
        let mut has: HashMap<&str, String> = HashMap::new();
        for mine in written(dicts, &all) {
            mine?.into_iter().for_each(|(i, w)| _ = has.entry(&all[i]).or_insert(w));
        }
        let known = |at: usize, n: usize| {
            let forms = forms(at, n);
            let i = forms.iter().position(|f| has.contains_key(f.as_str()))?;
            Some(if i == 0 { words[at..at + n].join(" ") } else { has[forms[i].as_str()].clone() })
        };
        let mut out = Vec::new();
        let mut at = 0;
        while at < words.len() {
            let mut n = longest(at);
            let word = loop {
                let word = known(at, n);
                if word.is_some() || n == 1 {
                    break word;
                }
                n -= 1;
            };
            out.push(json!({ "text": words[at..at + n].join(" "), "word": word }));
            at += n;
        }
        Ok(out)
    }

    /// Articles of one dictionary without their markup. Several words are on lines of their own.
    fn text(&self, id: &str, word: &str) -> Result<Value> {
        let articles = self.live(id)?.1.articles(word)?;
        Ok(json!(text::plain(&articles.join("<br>"))))
    }

    /// The first article for a word as text, or how it begins.
    fn gist(&self, word: &str, dicts: &Dicts, whole: bool) -> Result<Value> {
        // A recording has nothing to read.
        let found = self.lookup(word, &dicts.iter().filter(|d| !is_bank(&d.0)).cloned().collect())?;
        let first = &found["dicts"][0];
        let (Some(id), Some(form)) = (first["id"].as_str(), first["word"].as_str()) else {
            return Ok(json!({ "text": "", "name": "" }));
        };
        let all: Vec<String> = self.live(id)?.1.articles(form)?.iter().map(|h| defs::without_menus(h)).collect();
        let all = all.join("\n");
        // The word itself is known already.
        let lines = all.split('\n').skip_while(|l| fold(l) == fold(form)).collect::<Vec<_>>();
        let text = if whole { lines.join("\n") } else { lines.join(" ").chars().take(200).collect() };
        Ok(json!({ "text": text, "name": first["name"] }))
    }

    /// Words of one dictionary in order, a piece at a time.
    fn headwords(&self, id: &str, filter: &str, from: u32, limit: usize) -> Result<Value> {
        let (_, live) = self.live(id)?;
        let (mask, key) = (Mask::new(filter), if filter.is_empty() { String::new() } else { fold(filter) });
        let mut words: Vec<String> = Vec::new();
        let mut next = None;
        live.words().having(mask.as_ref().map_or(&key, |m| &m.piece), from, |n, e| {
            if mask.as_ref().is_none_or(|m| m.fits(e.fold)) && words.last().is_none_or(|w| w != e.word) {
                if words.len() == limit {
                    next = Some(n);
                    return false;
                }
                words.push(e.word.into());
            }
            true
        })?;
        Ok(json!({ "words": words, "next": next }))
    }

    /// Words of one dictionary around a word, or from a number on. Every word comes with
    /// its number among all `count` entries, `at` is the number of the word itself, in
    /// whatever case it is written there, or of what stands in its place when it is not `found`.
    fn neighbours(&self, id: &str, word: Option<&str>, from: u32, limit: usize) -> Result<Value> {
        let (_, live) = self.live(id)?;
        let mut from = from;
        let (mut at, mut found) = (None, false);
        if let Some(word) = word {
            let key = fold(word);
            let first = live.words().position(&key)?;
            // Of words with the same letters the one in the same case: "Polish" and "polish".
            let mut same = None;
            live.words().walk(first, |n, e| {
                let fits = e.fold == key;
                found |= fits;
                if fits && e.word == word {
                    same = Some(n);
                }
                fits && same.is_none()
            })?;
            let n = same.unwrap_or(first.min(live.words().count.saturating_sub(1)));
            from = n.saturating_sub(limit as u32 / 2);
            at = Some(n);
        }
        let mut words: Vec<(u32, String)> = Vec::new();
        let mut next = None;
        live.words().walk(from, |n, e| {
            if words.last().is_some_and(|w| w.1 == e.word) {
                return true;
            }
            if words.len() == limit {
                next = Some(n);
                return false;
            }
            words.push((n, e.word.into()));
            true
        })?;
        Ok(json!({ "words": words, "next": next, "at": at, "found": found, "count": live.words().count }))
    }

    fn live(&self, id: &str) -> Result<(Info, Arc<Live>)> {
        let slots = self.slots.read().unwrap();
        match slots.iter().find(|s| s.info.id == id).and_then(|s| Some((s.info.clone(), s.live.clone()?))) {
            Some(x) => Ok(x),
            None => bad("the dictionary is not ready"),
        }
    }

    /// A complete page with all articles of one dictionary for a word, or for several on lines of their own.
    fn article(&self, id: &str, word: &str, look: render::Look) -> Result<Value> {
        let html = self.page(id, word, look, None)?;
        Ok(json!({ "html": html }))
    }

    /// With an origin, the page takes its files from there through `serve`.
    fn page(&self, id: &str, word: &str, look: render::Look, origin: Option<&str>) -> Result<String> {
        let (info, live) = self.live(id)?;
        let mut articles = live.articles(word)?;
        let files = self.files.read().unwrap().clone();
        if info.meta.format == "MDX" {
            live.add_own_style(&files, &mut articles);
        }
        let resolve = |name: &str| live.resource(&files, name);
        let from = match origin {
            // With the origin, for an article that comes together with its word is a page without an address.
            Some(origin) => render::Files::Served(origin, format!("{origin}/file/{id}/{}/", letter(&look))),
            None => render::Files::Embedded(&resolve),
        };
        let kept = |url: &str| Some(format!("{}{}", origin.unwrap_or_default(), self.kept_address(url, origin.is_some(), &look)?));
        Ok(render::page(&info.meta.format, &articles, &look, from, &kept))
    }

    /// Answers a web view that loads articles from an address of the app:
    /// `/page/<dictionary>/<word>?<look as JSON>`, `/file/<dictionary>/<colours>/<name>` and
    /// `/picture/<colours>/<its hash>` for those from sites.
    /// Then big pictures do not hold back the text, and a style sheet is read once.
    pub fn serve(&self, origin: &str, path: &str) -> Option<(&'static str, Arc<Vec<u8>>)> {
        if let Some((letter, name)) = path.strip_prefix("/picture/").and_then(|p| p.split_once('/')) {
            let (adapt, light, _) = adapt_of(letter);
            let (mime, data) = self.kept_picture(name, adapt, light)?;
            return Some((mime, Arc::new(data)));
        }
        let mut parts = path.trim_start_matches('/').splitn(3, '/');
        let (kind, id, rest) = (parts.next()?, parts.next()?, parts.next()?);
        if kind == "page" {
            let (word, look) = rest.split_once('?').unwrap_or((rest, ""));
            return Some(("text/html", self.page_expected(id, &render::url_decode(word), &render::url_decode(look), origin)));
        }
        let (letter, name) = rest.split_once('/').filter(|_| kind == "file")?;
        let name = render::url_decode(name.split(['?', '#']).next()?);
        let key = format!("{id}/{letter}/{name}");
        let mut kept = self.served.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = kept.iter().position(|k| k.0 == key) {
            let hit = kept.remove(i);
            kept.push(hit.clone());
            return Some((render::mime(&name), hit.1));
        }
        drop(kept);
        let live = self.live(id).ok()?.1;
        let files = self.files.read().unwrap().clone();
        // Style sheets name files next to themselves or in the root of the dictionary.
        let mut places = std::iter::successors(Some(name.as_str()), |n| Some(n.split_once('/')?.1));
        let found = places.find_map(|n| live.resource(&files, n))?;
        let (adapt, pictures, dark) = adapt_of(letter);
        let data = Arc::new(render::served(&name, found, adapt, pictures, dark, &format!("/file/{id}/{letter}/")));
        // Styles, scripts and icons come with every article; big pictures do not.
        if data.len() < 1 << 20 {
            let mut kept = self.served.lock().unwrap_or_else(|e| e.into_inner());
            kept.push((key, data.clone()));
            while kept.len() > 40 || kept.iter().map(|k| k.1.len()).sum::<usize>() > 4 << 20 {
                kept.remove(0);
            }
        }
        Some((render::mime(&name), data))
    }

    /// What `serve` gives for an article. `look` is JSON.
    fn served_page(&self, id: &str, word: &str, look: &str, origin: &str) -> Arc<Vec<u8>> {
        let page = self.page(id, word, serde_json::from_str(look).unwrap_or_default(), Some(origin));
        let html = page.unwrap_or_else(|e| format!("<!doctype html><script>parent.postMessage({{type:'failed',text:{}}},'*')</script>", json!(e.to_string())));
        Arc::new(html.into_bytes())
    }

    /// A recording or a film, or `lost` with its name when there is none.
    fn media(&self, id: &str, name: &str) -> Result<Value> {
        let (_, live) = self.live(id)?;
        let name = render::local_name(name).unwrap_or_default();
        let files = self.files.read().unwrap().clone();
        // Lingvo keeps recordings for all of its dictionaries in separate archives.
        let own = live.look_for(&files, &name);
        let data = match own {
            Ok(Some(data)) => data,
            own => {
                let mut sounds = self.active().into_iter().filter(|(i, l)| is_bank(i) && !Arc::ptr_eq(l, &live));
                match (sounds.find_map(|(_, l)| l.resource(&files, &name)), own) {
                    (Some(data), _) => data,
                    (None, Err(e)) => return Err(e),
                    (None, Ok(_)) => return Ok(json!({ "lost": name })),
                }
            }
        };
        let (mime, data) = match sound::speex_to_wav(&data).or_else(|| sound::adpcm_to_wav(&data)) {
            Some(wav) => ("audio/wav", wav),
            // An archive cuts its recordings out as .wav, whatever their names say.
            None if data.starts_with(b"RIFF") => ("audio/wav", data),
            // Films on discs have names without extensions.
            None if data.starts_with(&[0, 0, 1, 0xba]) || data.starts_with(&[0, 0, 1, 0xb3]) => ("video/mpeg", data),
            None => (render::mime(&name), data),
        };
        Ok(packed(mime, &data))
    }

    /// The picture of a dictionary: from a file next to it or from inside. It is kept, because
    /// a list of dictionaries should not open them all.
    fn icon(&self, id: &str) -> Result<Value> {
        let (info, live) = self.live(id)?;
        if info.picture.is_none() && !formats::may_have_icon(&info.path) {
            return Ok(Value::Null);
        }
        // Another picture has another name or size.
        let from = info.picture.as_ref().map_or("inside\n".into(), |p| format!("{} {}\n", p.1, p.0));
        let name = Self::cache_name(&info, "icon");
        let kept = self.store.get(&name).and_then(|s| io::read_all(&*s).ok()).and_then(|d| Some(d.strip_prefix(from.as_bytes())?.to_vec()));
        let data = match kept {
            Some(data) => data,
            None => {
                let files = self.files.read().unwrap().clone();
                let near = info.picture.and_then(|p| io::read_all(&*files.open(&p.0).ok()?).ok());
                let data = match near {
                    Some(data) => data,
                    None => live.dict()?.icon().unwrap_or_default(),
                };
                let _ = self.store.put(&name, &[from.as_bytes(), &data].concat());
                data
            }
        };
        let mime = match &data[..] {
            [0x89, b'P', b'N', b'G', ..] => "image/png",
            [b'B', b'M', ..] => "image/bmp",
            [0, 0, 1, 0, ..] => "image/x-icon",
            [0xff, 0xd8, ..] => "image/jpeg",
            [b'G', b'I', b'F', b'8', ..] => "image/gif",
            [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
            _ => return Ok(Value::Null),
        };
        Ok(packed(mime, &data))
    }
}

/// How files should look, in their address.
fn letter(look: &render::Look) -> &'static str {
    match look.adapt() {
        Adapt::No if look.dark => "o",
        Adapt::No => "n",
        Adapt::Dark if look.light_pictures() => "d",
        Adapt::Dark => "t",
        Adapt::Light => "l",
    }
}
fn adapt_of(letter: &str) -> (Adapt, bool, bool) {
    match letter {
        "d" => (Adapt::Dark, true, true),
        "t" => (Adapt::Dark, false, true),
        "l" => (Adapt::Light, false, false),
        _ => (Adapt::No, false, letter == "o"),
    }
}

fn packed(mime: &str, data: &[u8]) -> Value {
    json!({ "mime": mime, "data": base64::engine::general_purpose::STANDARD.encode(data) })
}

type Dicts = Vec<(Info, Arc<Live>)>;
type Found = BTreeMap<(String, String), usize>;

/// Which of some folded words each dictionary has: the number of the form, and how the word is written there.
fn written(dicts: &Dicts, forms: &[String]) -> Vec<Result<Vec<(usize, String)>>> {
    let mut order: Vec<usize> = (0..forms.len()).collect();
    order.sort_by_key(|i| &forms[*i]);
    let keys: Vec<&str> = order.iter().map(|i| forms[*i].as_str()).collect();
    each(dicts.iter().collect(), |(_, live)| {
        let mut mine: Vec<(usize, String)> = Vec::new();
        live.words().among(&keys, |at, e| {
            if mine.last().is_none_or(|w| w.0 != order[at] || w.1 != e.word) {
                mine.push((order[at], e.word.into()));
            }
        })?;
        Ok(mine)
    })
}

/// The entries among which a reader of `word` may choose, the likeliest first: "Essen" and "essen",
/// "machen" and "Macht" for "macht". `mine` as [`written`] has them, with the word itself at 0,
/// which with `other` only looks like it.
fn names(word: &str, other: bool, mine: &[(usize, String)]) -> Vec<String> {
    let large = |w: &str| w.chars().any(char::is_uppercase);
    let exact = mine.iter().any(|w| w.1 == word);
    let small = !large(word);
    let place = |(form, name): &(usize, String)| match form {
        0 if name == word => 0,
        // Who reads "macht" does not read "Macht", if there is a verb. Where all words begin with a
        // capital that says nothing.
        0 if !exact && (other || (small && large(name))) => 2,
        0 => 1,
        _ if small && large(name) => 3,
        _ => 1,
    };
    // Only capital letters may differ: "ächten" is not "achten", nor is "Macht…" another "Macht".
    let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
    let fits = |w: &&(usize, String)| {
        let own = || mine.iter().filter(|m| m.0 == w.0).map(|m| m.1.as_str());
        let as_asked = w.0 == 0 && own().any(|m| same(m, word));
        let like = if as_asked { word } else { own().next().unwrap_or(word) };
        // "Macht" may be "machen", but not "das Machen".
        let noun = w.0 > 0 && small && large(&w.1) && own().any(|m| same(m, like) && !large(m));
        w.1 == word || same(&w.1, like) && !shouted(&w.1) && !noun
    };
    let mut all: Vec<_> = mine.iter().filter(fits).collect();
    all.sort_by_key(|w| (place(w), w.0));
    let mut out: Vec<String> = Vec::new();
    for (_, name) in if all.is_empty() { mine.iter().collect() } else { all } {
        if !out.contains(name) {
            out.push(name.clone());
        }
    }
    out
}

/// "SET" beside "set": an abbreviation, not another word for the one that is read.
fn shouted(word: &str) -> bool {
    word.chars().filter(|c| c.is_alphabetic()).count() > 1 && !word.chars().any(char::is_lowercase) && word.chars().any(char::is_uppercase)
}

/// Words starting with `key` that fit and how many dictionaries have them. The map is
/// ordered by folded word, so exact matches come first.
fn collect(dicts: &Dicts, key: &str, limit: usize, mask: Option<&Mask>) -> Result<Found> {
    let all = each(dicts.iter().collect(), |(_, live)| -> Result<_> {
        let mut mine: Vec<(String, String)> = Vec::new();
        let mut take = |e: crate::index::Seen| {
            if mask.is_none_or(|m| m.fits(e.fold)) && mine.last().is_none_or(|w| w.0 != e.fold || w.1 != e.word) {
                mine.push((e.fold.into(), e.word.into()));
            }
            mine.len() < limit
        };
        match mask {
            Some(m) if key.is_empty() => live.words().having(&m.piece, 0, |_, e| take(e))?,
            _ => live.words().prefix(key, take)?,
        }
        Ok(mine)
    });
    let mut out = Found::new();
    for mine in all {
        mine?.into_iter().for_each(|w| *out.entry(w).or_default() += 1);
    }
    Ok(out)
}

/// Phrases with a word starting with `key` that has at most `deep` words before it.
fn collect_inner(dicts: &Dicts, key: &str, limit: usize, deep: u64) -> Result<Vec<(String, usize)>> {
    if key.chars().count() < 2 {
        return Ok(vec![]);
    }
    // By word: how well it fits (whole words first, then closer to the start), dictionaries.
    let mut out: BTreeMap<String, ((bool, u64), usize)> = BTreeMap::new();
    let all = each(dicts.iter().collect(), |(_, live)| -> Result<_> {
        let mut mine: BTreeMap<String, (bool, u64)> = BTreeMap::new();
        let Some(inner) = live.inner() else { return Ok(mine) };
        let mut looked = 0;
        inner.prefix(key, |e| {
            if e.loc.0 <= deep {
                let part = e.fold[key.len()..].chars().next().is_some_and(|c| c != ' ');
                let rank = (part, e.loc.0);
                mine.entry(e.word.into()).and_modify(|r| *r = rank.min(*r)).or_insert(rank);
            }
            looked += 1;
            mine.len() < limit && looked < 5000
        })?;
        Ok(mine)
    });
    for mine in all {
        for (w, rank) in mine? {
            let x = out.entry(w).or_insert((rank, 0));
            *x = (x.0.min(rank), x.1 + 1);
        }
    }
    let mut list: Vec<_> = out.into_iter().collect();
    list.sort_by_key(|w| w.1 .0);
    Ok(list.into_iter().map(|(w, (_, n))| (w, n)).collect())
}

/// Words two mistakes away that begin the same way.
fn two_mistakes(dicts: &Dicts, key: &str) -> Result<Vec<(String, usize)>> {
    let want: Vec<char> = key.chars().collect();
    let start = want[0].to_string();
    let all = each(dicts.iter().collect(), |(_, live)| -> Result<_> {
        let mut mine = HashSet::new();
        live.words().prefix(&start, |e| {
            if near(&want, e.fold) {
                mine.insert(e.word.to_string());
            }
            true
        })?;
        Ok(mine)
    });
    let mut found: BTreeMap<String, usize> = BTreeMap::new();
    for mine in all {
        mine?.into_iter().for_each(|w| *found.entry(w).or_default() += 1);
    }
    let mut out: Vec<_> = found.into_iter().collect();
    out.sort_by_key(|w| std::cmp::Reverse(w.1));
    Ok(out)
}

impl Speller {
    fn new(path: String, sizes: (u64, u64)) -> Arc<Self> {
        Arc::new(Speller { path, sizes, morph: OnceLock::new() })
    }
    /// The name of our own copy.
    fn saved(&self) -> String {
        format!("{}-{:x}-{:x}.morph", hash(&self.path), self.sizes.0, self.sizes.1)
    }
}

impl Live {
    fn dict(&self) -> Result<&dyn Dictionary> {
        if self.dict.get().is_none() {
            let _one = self.opening.lock().unwrap_or_else(|e| e.into_inner());
            if self.dict.get().is_none() {
                let files = self.files.read().unwrap().clone();
                // When it does not open, the next article tries again: a card may be back by then.
                let _ = self.dict.set(self.open(&files)?);
            }
        }
        Ok(&**self.dict.get().unwrap())
    }

    /// Fails when its file is out of reach, say with the card it was on.
    fn reach(&self) -> Result<()> {
        let files = self.files.read().unwrap().clone();
        let file = files.open(&self.path)?;
        io::read_vec(&*file, 0, file.len().min(1)).map(|_| ())
    }

    fn index<'a>(&self, cell: &'a OnceLock<Option<Index>>, kind: &str) -> Option<&'a Index> {
        cell.get_or_init(|| self.open_index(kind)).as_ref()
    }
    fn open_index(&self, kind: &str) -> Option<Index> {
        let file = self.store.get(&format!("{}{kind}", self.own))?;
        let known = self.outlines.as_ref().and_then(|o| o.recall(&*self.store, kind, &self.own, &file));
        known.or_else(|| Index::open(file).ok())
    }
    /// When its index is lost, there are none until somebody asks whether it is there.
    fn words(&self) -> &Index {
        static NONE: OnceLock<Index> = OnceLock::new();
        self.index(&self.words, "words").unwrap_or_else(|| NONE.get_or_init(Index::default))
    }
    fn is_there(&self) -> bool {
        self.index(&self.words, "words").is_some()
    }
    /// Phrases by their second, third and further words.
    fn inner(&self) -> Option<Arc<Index>> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(|| self.open_index("inner").map(Arc::new)).clone()
    }
    fn resources(&self) -> Option<&Index> {
        self.index(&self.resources, "files")
    }
    /// Words of articles, when the user asked for that.
    fn texts(&self) -> Option<&Vec<fulltext::Part>> {
        self.texts.get_or_init(|| texts::open(&*self.store, &self.own)).as_ref()
    }

    fn collect(
        &self,
        word: &str,
        redirected: bool,
        seen: &mut HashSet<(u64, u64)>,
        out: &mut Vec<String>,
        depth: u32,
    ) -> Result<()> {
        let mut entries: Vec<Entry> = self.words().exact(&fold(word))?;
        // "Polish" before "polish" when that is what was asked for.
        entries.sort_by_key(|e| e.word != word);
        if redirected && entries.first().is_some_and(|e| e.word == word) {
            entries.retain(|e| e.word == word);
        }
        entries.iter().try_for_each(|e| self.follow(e, seen, out, depth))
    }

    /// The article of an entry, or the one it leads to.
    fn follow(&self, e: &Entry, seen: &mut HashSet<(u64, u64)>, out: &mut Vec<String>, depth: u32) -> Result<()> {
        if !seen.insert(e.loc) {
            return Ok(());
        }
        match self.dict()?.article(&e.word, e.loc)? {
            Article::Html(h) => out.push(h),
            Article::Redirect(target) if depth < 8 => {
                let before = out.len();
                self.collect(&target, true, seen, out, depth + 1)?;
                // It may lead to a place in an article.
                if let Some((word, place)) = target.split_once('#').filter(|t| out.len() == before && !t.0.is_empty()) {
                    self.collect(word, true, seen, out, depth + 1)?;
                    if let Some(first) = out.get_mut(before) {
                        let mut mark = String::from("<i hidden data-notadict-place=\"");
                        formats::dsl::escape(&mut mark, place);
                        first.insert_str(0, &(mark + "\"></i>"));
                    }
                }
            }
            Article::Redirect(_) => {}
        }
        Ok(())
    }

    /// Articles for words on lines of their own.
    fn articles(&self, words: &str) -> Result<Vec<String>> {
        let (mut articles, mut seen) = (Vec::new(), HashSet::new());
        for word in words.lines() {
            self.collect(word, false, &mut seen, &mut articles, 0)?;
        }
        Ok(articles)
    }

    /// MDict loads `name.css` next to `name.mdx` by itself, so some articles do not mention it.
    /// It goes first: the styles that an article asks for win over it.
    fn add_own_style(&self, files: &Files, articles: &mut [String]) {
        let path = format!("{}.css", formats::stem(&self.path));
        let Some(first) = articles.first_mut().filter(|_| files.real_path(&path).is_ok()) else { return };
        let name = path.rsplit('/').next().unwrap_or(&path);
        let href = formats::dsl::url_encode(name);
        let html = first.to_lowercase();
        if ![name, &href].iter().any(|n| html.contains(&n.to_lowercase())) {
            first.insert_str(0, &format!("<link rel=\"stylesheet\" href=\"{href}\">"));
        }
    }

    fn resource(&self, files: &Files, name: &str) -> Option<Vec<u8>> {
        self.look_for(files, name).ok().flatten()
    }

    /// An error when the file is nowhere, but might be in what could not be read.
    fn look_for(&self, files: &Files, name: &str) -> Result<Option<Vec<u8>>> {
        let key = resource_key(name);
        if key.is_empty() {
            return Ok(None);
        }
        // Loose files win, so that users can override styles.
        for dir in &self.dirs {
            if let Ok(f) = files.open(&format!("{dir}{key}")) {
                return io::read_all(&*f).map(Some);
            }
        }
        let zips = || {
            let names = formats::beside(&self.path).map(|b| format!("{b}.files.zip"));
            names.iter().filter(|n| files.real_path(n).is_ok()).map(|n| Zip::open(files.open(n)?)).collect()
        };
        let mut trouble = None;
        for zip in self.zips.get_or_init(zips) {
            match zip.as_ref().map(|z| z.read(&key)) {
                Ok(Ok(Some(data))) => return Ok(Some(data)),
                Ok(Ok(None)) => {}
                Ok(Err(e)) => trouble = Some(e.to_string()),
                Err(e) => trouble = Some(e.to_string()),
            }
        }
        let dict = self.dict()?;
        match dict.resource(name) {
            Ok(Some(data)) => return Ok(Some(data)),
            Ok(None) => {}
            Err(e) => trouble = Some(e.to_string()),
        }
        let Some(e) = self.resources().and_then(|r| r.exact(&key).ok()?.into_iter().next()) else {
            return trouble.map_or(Ok(None), bad);
        };
        match (dict.path_of(e.loc), self.dirs.last()) {
            (Some(path), Some(dir)) => io::read_all(&*files.open(&format!("{dir}{path}"))?).map(Some),
            _ => dict.resource_at(e.loc).map(Some),
        }
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use std::path::PathBuf;

    pub struct DirVfs(pub PathBuf);
    impl DirVfs {
        pub fn fixtures() -> Self {
            DirVfs(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"))
        }
    }
    impl Vfs for DirVfs {
        fn list(&self, _: Look) -> Vec<(String, u64)> {
            vec![]
        }
        fn open(&self, path: &str) -> Result<Source> {
            Ok(Arc::new(std::fs::File::open(self.0.join(path))?))
        }
    }

    #[derive(Default)]
    pub struct Words(pub Vec<(String, (u64, u64))>);
    impl Sink for Words {
        fn word(&mut self, word: &str, loc: (u64, u64)) {
            self.0.push((word.into(), loc))
        }
        fn resource(&mut self, _: &str, _: (u64, u64)) {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    /// Has so much free memory, and counts the files it had to make for the rest.
    struct Phone(Option<u64>, AtomicUsize);
    impl Store for Phone {
        fn get(&self, _: &str) -> Option<Source> {
            None
        }
        fn put(&self, _: &str, _: &[u8]) -> Result<()> {
            Ok(())
        }
        fn remove(&self, _: &str) {}
        fn free(&self) -> Option<u64> {
            self.0
        }
        fn scratch(&self) -> std::io::Result<Arc<dyn Scratch>> {
            self.1.fetch_add(1, SeqCst);
            Ok(Arc::new(tempfile::tempfile()?))
        }
    }

    #[test]
    fn the_disk_helps_only_where_memory_is_short() {
        let index = |free: Option<u64>| {
            let phone = Arc::new(Phone(free, AtomicUsize::new(0)));
            let mut b = Builders::new(phone.clone(), 10_000, DEEPEST as u8);
            for i in 0..5000u64 {
                b.word(&format!("Word {} of {i}", i * 7919 % 5000), (i, 1));
                b.resource(&format!("{}.png", i * 7919 % 5000), (i, 1));
            }
            (phone.1.load(SeqCst), [b.words, b.inner, b.resources].map(IndexBuilder::build))
        };
        let (files, whole) = index(None);
        assert_eq!(files, 0);
        // One file for each list, however many parts go there.
        for (free, files) in [(1 << 30, 0), (100_000, 3), (0, 3)] {
            assert!(index(Some(free)) == (files, whole.clone()), "{free}");
        }
    }
}
