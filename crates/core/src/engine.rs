use crate::{
    adapt::Adapt,
    bad,
    fold::{base_forms, fold},
    formats::{self, resource_key, Article, Dictionary, Meta, Sink},
    fulltext,
    guess::{distance, edits, readings},
    index::{Entry, Index, IndexBuilder},
    io, lang,
    mask::Mask,
    morph::Morph,
    render, sound, text, Error, Result, Source,
};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    sync::{Arc, Mutex, OnceLock, RwLock},
};

mod pictures;
mod related;
mod texts;

/// The files the user gave us. Paths use `/` and are relative.
pub trait Vfs: Send + Sync {
    /// With `quick` a remembered list will do, when looking again takes long.
    fn list(&self, quick: bool) -> Vec<(String, u64)>;
    fn open(&self, path: &str) -> Result<Source>;
}

/// Our own files: indexes and settings.
pub trait Store: Send + Sync {
    fn get(&self, name: &str) -> Option<Source>;
    fn put(&self, name: &str, data: &[u8]) -> Result<()>;
    fn remove(&self, name: &str);
}

/// Lets formats find companions whatever the letter case of their names.
struct Files {
    vfs: Arc<dyn Vfs>,
    real: HashMap<String, (String, u64)>,
}
impl Vfs for Files {
    fn list(&self, _: bool) -> Vec<(String, u64)> {
        self.real.values().cloned().collect()
    }
    fn open(&self, path: &str) -> Result<Source> {
        match self.real.get(&path.to_lowercase()) {
            Some(f) => self.vfs.open(&f.0),
            None => Err(Error::Io(std::io::ErrorKind::NotFound.into())),
        }
    }
}

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
enum State {
    /// Needs indexing.
    New,
    Ready,
    Error,
}

#[derive(Serialize, Clone)]
struct Info {
    id: String,
    path: String,
    size: u64,
    #[serde(flatten)]
    meta: Meta,
    words: u32,
    /// What the dictionary itself says, when the user chose other languages.
    own: Option<(String, String)>,
    enabled: bool,
    state: State,
    error: String,
    /// The text of its articles can be searched.
    texts: bool,
}

#[derive(Clone)]
struct Slot {
    info: Info,
    live: Option<Arc<Live>>,
}

struct Live {
    dict: Box<dyn Dictionary>,
    words: Index,
    /// Phrases by their second, third and further words.
    inner: Option<Index>,
    resources: Option<Index>,
    /// Words of articles, when the user asked for that.
    texts: Option<Vec<fulltext::Part>>,
    /// Folders to look for loose files in, most specific first.
    dirs: Vec<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct Settings {
    order: Vec<String>,
    off: HashSet<String>,
    /// Languages chosen by the user instead of the ones found.
    #[serde(default)]
    langs: HashMap<String, (String, String)>,
}

/// Hunspell dictionaries among the user's files, opened when first needed.
#[derive(Default)]
struct Morphs(Vec<(String, OnceLock<Option<Morph>>)>);

pub struct Engine {
    vfs: Arc<dyn Vfs>,
    store: Arc<dyn Store>,
    files: RwLock<Arc<Files>>,
    slots: RwLock<Vec<Slot>>,
    settings: Mutex<Settings>,
    morphs: RwLock<Arc<Morphs>>,
    /// Several windows may want the same index.
    indexing: Mutex<()>,
    job: Mutex<Option<texts::Job>>,
    related: related::State,
    /// Files that `serve` gave last.
    served: Mutex<Vec<(String, Arc<Vec<u8>>)>>,
    /// Pictures that the reader has loaded from sites, the oldest first.
    pictures: Mutex<Vec<pictures::Kept>>,
}

/// Words inside a phrase that can lead to it.
const DEEPEST: usize = 9;

struct Builders {
    words: IndexBuilder,
    inner: IndexBuilder,
    resources: IndexBuilder,
    has_resources: bool,
}
impl Sink for Builders {
    fn word(&mut self, word: &str, loc: (u64, u64)) {
        let key = fold(word);
        self.words.add_as(&key, word, loc);
        let mut rest = key.as_str();
        for n in 1..=DEEPEST as u64 {
            let Some((_, tail)) = rest.split_once(' ') else { break };
            self.inner.add_as(tail, word, (n, 0));
            rest = tail;
        }
    }
    fn resource(&mut self, path: &str, loc: (u64, u64)) {
        self.has_resources = true;
        self.resources.add_as(path, path, loc)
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

/// FNV-1a. Ids must stay the same between runs and platforms.
/// Recordings of words without articles.
fn is_bank(info: &Info) -> bool {
    formats::sounds::BANKS.contains(&info.meta.format.as_str())
}

fn hash(s: &str) -> String {
    let h = s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("{h:016x}")
}

impl Engine {
    pub fn new(vfs: Arc<dyn Vfs>, store: Arc<dyn Store>) -> Self {
        let settings = store
            .get("settings.json")
            .and_then(|s| io::read_all(&*s).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let pictures = Mutex::new(pictures::list(&*store));
        let files = Files { vfs: vfs.clone(), real: HashMap::new() };
        Engine { vfs, store, files: RwLock::new(Arc::new(files)), slots: RwLock::default(), settings: Mutex::new(settings), morphs: RwLock::default(), indexing: Mutex::default(), job: Mutex::default(), related: Default::default(), served: Mutex::default(), pictures }
    }

    /// One entry point for every host. Errors come back as text for the user.
    pub fn call(&self, method: &str, args: &Value) -> std::result::Result<Value, String> {
        let s = |k: &str| args[k].as_str().unwrap_or("");
        let r = match method {
            "refresh" => self.refresh(args["quick"].as_bool().unwrap_or(false)),
            "dicts" => Ok(self.dicts()),
            "index" => self.index(s("id"), args["again"].as_bool().unwrap_or(false)),
            "arrange" => self.arrange(args),
            "codes" => Ok(json!(lang::codes().collect::<Vec<_>>())),
            "morphology" => Ok(self.morphology()),
            // Loads what the first search would otherwise wait for.
            "warm" => {
                self.stems("");
                Ok(Value::Null)
            }
            "forget" => {
                // Nobody waits for other work with the list of dictionaries in hand.
                let info = self.slots.read().unwrap().iter().find(|x| x.info.id == s("id")).map(|x| x.info.clone());
                if let Some(info) = info {
                    ["words", "inner", "files"].iter().for_each(|k| self.store.remove(&Self::cache_name(&info, k)));
                    self.drop_texts(&info);
                    self.drop_related(&info);
                }
                self.drop_pictures(s("id"))
            }
            "files" => self.belongings(s("id")),
            "languages" => self.languages(s("id"), args),
            "suggest" => self.suggest(
                s("query"),
                args["limit"].as_u64().unwrap_or(50) as usize,
                args["deep"].as_u64().unwrap_or(1),
                &self.chosen(args),
            ),
            "lookup" => self.lookup(s("word"), &self.chosen(args)),
            "texts" => self.texts(s("query"), &self.chosen(args), &args["from"], args["limit"].as_u64().unwrap_or(40) as usize),
            "index_text" => self.index_text(s("id"), args["again"].as_bool().unwrap_or(false)),
            "forget_text" => self.forget_text(s("id")),
            "text" => self.text(s("id"), s("word")),
            "gist" => self.gist(s("word"), &self.chosen(args), args["whole"].as_bool().unwrap_or(false)),
            "headwords" => self.headwords(s("id"), s("filter"), args["from"].as_u64().unwrap_or(0) as u32, args["limit"].as_u64().unwrap_or(200) as usize),
            "neighbours" => self.neighbours(s("id"), args["word"].as_str(), args["from"].as_u64().unwrap_or(0) as u32, args["limit"].as_u64().unwrap_or(200) as usize),
            "related" => self.related(s("id"), s("word")),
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
        json!(self.slots.read().unwrap().iter().map(|s| &s.info).collect::<Vec<_>>())
    }

    /// Looks at the files again and opens every dictionary that has an index.
    fn refresh(&self, quick: bool) -> Result<Value> {
        let list = self.vfs.list(quick);
        let mut paths: Vec<_> = list.iter().filter(|f| formats::is_main_file(&f.0)).cloned().collect();
        paths.sort();
        let names: HashSet<String> = list.iter().map(|f| f.0.to_lowercase()).collect();
        // Many programs have files called `.index`.
        paths.retain(|f| match f.0.to_lowercase().strip_suffix(".index") {
            Some(base) => [".dict", ".dict.dz"].iter().any(|e| names.contains(&format!("{base}{e}"))),
            None => true,
        });
        paths.extend(formats::sounds::folders(&list, &paths));
        let mut affs: Vec<_> = list.iter().filter(|f| f.0.to_lowercase().ends_with(".aff")).map(|f| (f.0.clone(), OnceLock::new())).collect();
        affs.sort_by(|a, b| a.0.cmp(&b.0));
        *self.morphs.write().unwrap() = Arc::new(Morphs(affs));
        let real = list.into_iter().map(|f| (f.0.to_lowercase(), f)).collect();
        let files = Arc::new(Files { vfs: self.vfs.clone(), real });
        *self.files.write().unwrap() = files.clone();

        let mut old: HashMap<String, Slot> =
            // Copies: other windows go on searching meanwhile.
            self.slots.read().unwrap().iter().map(|s| (s.info.id.clone(), s.clone())).collect();
        let mut slots: Vec<Slot> = Vec::new();
        for (path, size) in paths {
            let id = hash(&path);
            if let Some(slot) = old.remove(&id).filter(|s| s.info.size == size && s.live.is_some()) {
                slots.push(slot);
                continue;
            }
            let mut info = Info {
                id,
                size,
                meta: Meta::default(),
                words: 0,
                own: None,
                enabled: true,
                state: State::New,
                error: String::new(),
                texts: false,
                path,
            };
            let live = match self.open_indexed(&files, &mut info) {
                Ok(live) => live,
                Err(e) => {
                    info.state = State::Error;
                    info.error = e.to_string();
                    None
                }
            };
            slots.push(Slot { info, live });
        }
        *self.slots.write().unwrap() = slots;
        self.served.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.apply_settings();
        Ok(self.dicts())
    }

    fn cache_name(info: &Info, kind: &str) -> String {
        format!("{}-{:x}.{kind}", info.id, info.size)
    }

    fn open_indexed(&self, files: &Files, info: &mut Info) -> Result<Option<Arc<Live>>> {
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
        if info.meta.from.is_empty() || info.meta.to.is_empty() {
            let file = info.path.rsplit('/').next().unwrap_or("");
            if let Some((from, to)) = lang::guess(&info.meta.name).or_else(|| lang::guess(file.split('.').next().unwrap_or(file))) {
                (info.meta.from, info.meta.to) = (from.into(), to.into());
            }
        }
        let Some(words) = self.store.get(&Self::cache_name(info, "words")).and_then(|s| Index::open(s).ok()) else {
            return Ok(None);
        };
        let more = |kind| self.store.get(&Self::cache_name(info, kind)).and_then(|s| Index::open(s).ok());
        let (inner, resources) = (more("inner"), more("files"));
        info.words = words.count;
        info.state = State::Ready;
        info.error.clear();
        let texts = self.open_texts(info);
        info.texts = texts.is_some();
        let dir = info.path.rsplit_once('/').map_or(String::new(), |d| format!("{}/", d.0));
        let stem = info.path.strip_suffix(".dz").unwrap_or(&info.path);
        let dirs = vec![format!("{stem}.files/"), format!("{dir}res/"), dir];
        Ok(Some(Arc::new(Live { dict, words, inner, resources, texts, dirs })))
    }

    /// Builds the index of one dictionary. Long: up to a minute on a phone.
    fn index(&self, id: &str, again: bool) -> Result<Value> {
        let _one = self.indexing.lock().unwrap_or_else(|e| e.into_inner());
        let Some(mut info) = self.slots.read().unwrap().iter().find(|s| s.info.id == id).map(|s| s.info.clone()) else {
            return bad("no such dictionary");
        };
        if info.state == State::Ready && !again {
            return Ok(json!(info));
        }
        let files = self.files.read().unwrap().clone();
        let mut run = || -> Result<Option<Arc<Live>>> {
            let dict = formats::open(&*files, &info.path)?;
            let mut b = Builders { words: Default::default(), inner: Default::default(), resources: Default::default(), has_resources: false };
            dict.scan(&mut b)?;
            // They refer to entries by their numbers.
            self.drop_texts(&info);
            self.drop_related(&info);
            if b.has_resources {
                self.store.put(&Self::cache_name(&info, "files"), &b.resources.build())?;
            }
            self.store.put(&Self::cache_name(&info, "inner"), &b.inner.build())?;
            // Written last: its presence means the index is complete.
            self.store.put(&Self::cache_name(&info, "words"), &b.words.build())?;
            self.open_indexed(&files, &mut info)
        };
        let live = match run() {
            Ok(Some(l)) => Some(l),
            other => {
                info.state = State::Error;
                info.error = other.err().map_or("the index was not saved".into(), |e| e.to_string());
                None
            }
        };
        let mut slots = self.slots.write().unwrap();
        if let Some(slot) = slots.iter_mut().find(|s| s.info.id == id) {
            info.enabled = slot.info.enabled;
            if let Some(chosen) = self.settings.lock().unwrap().langs.get(id) {
                info.own = Some((info.meta.from.clone(), info.meta.to.clone()));
                (info.meta.from, info.meta.to) = chosen.clone();
            }
            *slot = Slot { info: info.clone(), live };
        }
        Ok(json!(info))
    }

    /// Every file of a dictionary, the main one first.
    fn belongings(&self, id: &str) -> Result<Value> {
        let slots = self.slots.read().unwrap();
        let Some(slot) = slots.iter().find(|s| s.info.id == id) else { return bad("no such dictionary") };
        let main = &slot.info.path;
        if main.ends_with('/') {
            let mut all = self.files.read().unwrap().list(true);
            all.retain(|f| f.0.starts_with(main.as_str()));
            return Ok(json!(all.into_iter().map(|f| f.0).collect::<Vec<_>>()));
        }
        let stem = formats::stem(main).to_lowercase();
        let mut out = vec![main.clone()];
        let mut rest: Vec<_> = self.files.read().unwrap().real.values().map(|f| f.0.clone()).collect();
        rest.retain(|p| p != main && p.to_lowercase().strip_prefix(&stem).is_some_and(|tail| formats::is_companion(main, tail)));
        rest.sort();
        out.extend(rest);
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
        self.apply_settings();
        Ok(self.dicts())
    }

    fn arrange(&self, args: &Value) -> Result<Value> {
        {
            let mut s = self.settings.lock().unwrap();
            s.order = serde_json::from_value(args["order"].clone()).or_else(|_| bad("order"))?;
            s.off = serde_json::from_value(args["off"].clone()).or_else(|_| bad("off"))?;
            self.store.put("settings.json", &serde_json::to_vec(&*s).unwrap())?;
        }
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
        }
    }

    fn active(&self) -> Dicts {
        let slots = self.slots.read().unwrap();
        slots.iter().filter(|s| s.info.enabled).filter_map(|s| Some((s.info.clone(), s.live.clone()?))).collect()
    }

    /// Dictionaries to search in: those listed in `dicts`, in that order, or all.
    fn chosen(&self, args: &Value) -> Dicts {
        let mut all = self.active();
        if let Some(ids) = args["dicts"].as_array() {
            let place = |d: &(Info, Arc<Live>)| ids.iter().position(|id| *id == *d.0.id);
            all.retain(|d| place(d).is_some());
            all.sort_by_key(place);
        }
        all
    }

    /// Hunspell dictionaries and how many words each has: none when it cannot be read.
    fn morphology(&self) -> Value {
        let morphs = self.morphs.read().unwrap().clone();
        let files = self.files.read().unwrap().clone();
        let row = |(path, cell): &(String, OnceLock<Option<Morph>>)| {
            let words = cell.get_or_init(|| Morph::open(&*files, path).ok()).as_ref().map_or(0, Morph::len);
            json!({ "path": path, "words": words })
        };
        json!(morphs.0.iter().map(row).collect::<Vec<_>>())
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
        let morphs = self.morphs.read().unwrap().clone();
        let files = self.files.read().unwrap().clone();
        let mut out: Vec<Stem> = Vec::new();
        for (path, cell) in &morphs.0 {
            let Some(m) = cell.get_or_init(|| Morph::open(&*files, path).ok()) else { continue };
            for s in m.stems(word).iter().map(|s| fold(s)) {
                if !out.iter().any(|o| o.0 == s) {
                    out.push((s, formats::stem(path).rsplit('/').next().unwrap_or("").to_string()));
                }
            }
        }
        out
    }

    fn suggest(&self, query: &str, limit: usize, deep: u64, dicts: &Dicts) -> Result<Value> {
        let key = fold(query);
        if let Some(mask) = Mask::new(query) {
            let found = collect(dicts, &mask.start, limit, |e| mask.fits(&e.fold))?;
            // A question mark may be just that.
            if !found.is_empty() || !query.trim_end().ends_with('?') {
                let list: Vec<_> = found.iter().take(limit).map(|((_, w), n)| json!({ "word": w, "dicts": n, "inner": false })).collect();
                return Ok(json!({ "words": list, "similar": false, "mask": true }));
            }
        }
        let words = collect(dicts, &key, limit, |_| !key.is_empty())?;
        let mut inner = if deep > 0 { collect_inner(dicts, &key, limit, deep)? } else { vec![] };
        inner.retain(|w| !words.contains_key(&(fold(&w.0), w.0.clone())));
        let mut similar = false;
        let mut list = Vec::new();
        if words.is_empty() && inner.is_empty() && !key.is_empty() {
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
        for r in readings(query) {
            let found = collect(dicts, &fold(&r), limit, |_| true)?;
            words.extend(found.into_iter().map(|((_, w), n)| (w, n)));
        }

        let exact = |forms: Vec<String>| -> Result<Vec<(String, usize)>> {
            let mut out: Vec<(String, usize)> = Vec::new();
            for form in forms {
                let mut found: BTreeMap<String, usize> = BTreeMap::new();
                for d in dicts {
                    let words: HashSet<String> = d.1.words.exact(&form)?.into_iter().map(|e| e.word).collect();
                    words.into_iter().for_each(|w| *found.entry(w).or_default() += 1);
                }
                out.extend(found);
            }
            Ok(out)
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
        // Drop letters from the end until something matches.
        let mut short = key;
        while words.is_empty() && short.chars().count() > 2 {
            short = &short[..short.char_indices().next_back().unwrap().0];
            words = collect(dicts, short, limit, |_| true)?.into_iter().map(|((_, w), n)| (w, n)).collect();
        }
        let mut seen = HashSet::new();
        words.retain(|w| seen.insert(w.0.clone()));
        Ok(words.into_iter().take(limit).map(|(w, n)| json!({ "word": w, "dicts": n, "inner": false })).collect())
    }

    /// Which dictionaries have the word or its base forms. `words` of each are what its
    /// card shows: the word itself first, then the forms that Hunspell dictionaries know.
    fn lookup(&self, word: &str, dicts: &Dicts) -> Result<Value> {
        let key = fold(word);
        let stems: Vec<_> = self.stems(word).into_iter().filter(|s| s.0 != key).collect();
        let mut found = Vec::new();
        // The base form as it is written in the first dictionary that has it.
        let mut bases: Vec<Option<String>> = vec![None; stems.len()];
        for (info, live) in dicts {
            let mut words: Vec<String> = Vec::new();
            if live.words.exact(&key)?.into_iter().next().is_some() {
                words.push(word.to_string());
            }
            for ((stem, _), base) in stems.iter().zip(&mut bases) {
                if let Some(entry) = live.words.exact(stem)?.into_iter().next() {
                    base.get_or_insert_with(|| entry.word.clone());
                    words.push(entry.word);
                }
            }
            if let Some(first) = words.first() {
                found.push(json!({ "id": info.id, "name": info.meta.name, "format": info.meta.format, "word": first, "words": words }));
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
        let known = |at: usize, n: usize| -> Result<Option<String>> {
            let text = words[at..at + n].join(" ");
            let mut forms = vec![fold(&text)];
            // Fewer than for a whole query: this runs for every piece of a long text.
            forms.extend(phrase_stems(&stems[at..at + n], if n == 1 { usize::MAX } else { 6 }).into_iter().map(|s| s.0));
            for f in &forms {
                for (_, live) in dicts {
                    if let Some(e) = live.words.exact(f)?.into_iter().next() {
                        return Ok(Some(if *f == forms[0] { text } else { e.word }));
                    }
                }
            }
            Ok(None)
        };
        let mut out = Vec::new();
        let mut at = 0;
        while at < words.len() {
            let mut n = (words.len() - at).min(6);
            let word = loop {
                let word = known(at, n)?;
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
        let all = self.text(id, form)?;
        // The word itself is known already.
        let lines = all.as_str().unwrap_or("").split('\n').skip_while(|l| fold(l) == fold(form)).collect::<Vec<_>>();
        let text = if whole { lines.join("\n") } else { lines.join(" ").chars().take(200).collect() };
        Ok(json!({ "text": text, "name": first["name"] }))
    }

    /// Words of one dictionary in order, a piece at a time.
    fn headwords(&self, id: &str, filter: &str, from: u32, limit: usize) -> Result<Value> {
        let (_, live) = self.live(id)?;
        let (mask, key) = (Mask::new(filter), if filter.is_empty() { String::new() } else { fold(filter) });
        let mut words: Vec<String> = Vec::new();
        let mut next = None;
        live.words.walk(from, |n, e| {
            let fits = match &mask {
                Some(m) => m.fits(&e.fold),
                None => e.fold.contains(&key),
            };
            if fits && words.last() != Some(&e.word) {
                if words.len() == limit {
                    next = Some(n);
                    return false;
                }
                words.push(e.word);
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
            let first = live.words.position(&key)?;
            // Of words with the same letters the one in the same case: "Polish" and "polish".
            let mut same = None;
            live.words.walk(first, |n, e| {
                let fits = e.fold == key;
                found |= fits;
                if fits && e.word == word {
                    same = Some(n);
                }
                fits && same.is_none()
            })?;
            let n = same.unwrap_or(first.min(live.words.count.saturating_sub(1)));
            from = n.saturating_sub(limit as u32 / 2);
            at = Some(n);
        }
        let mut words: Vec<(u32, String)> = Vec::new();
        let mut next = None;
        live.words.walk(from, |n, e| {
            if words.last().is_some_and(|w| w.1 == e.word) {
                return true;
            }
            if words.len() == limit {
                next = Some(n);
                return false;
            }
            words.push((n, e.word));
            true
        })?;
        Ok(json!({ "words": words, "next": next, "at": at, "found": found, "count": live.words.count }))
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
        let articles = live.articles(word)?;
        let files = self.files.read().unwrap().clone();
        let resolve = |name: &str| live.resource(&files, name);
        let from = match origin {
            Some(origin) => render::Files::Served(origin, format!("/file/{id}/{}/", letter(&look))),
            None => render::Files::Embedded(&resolve),
        };
        let kept = |url: &str| self.kept_address(url, origin.is_some(), &look);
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
            let look = serde_json::from_str(&render::url_decode(look)).unwrap_or_default();
            let page = self.page(id, &render::url_decode(word), look, Some(origin));
            let html = page.unwrap_or_else(|e| format!("<!doctype html><script>parent.postMessage({{type:'failed',text:{}}},'*')</script>", json!(e.to_string())));
            return Some(("text/html", Arc::new(html.into_bytes())));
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
            while kept.len() > 40 {
                kept.remove(0);
            }
        }
        Some((render::mime(&name), data))
    }

    fn media(&self, id: &str, name: &str) -> Result<Value> {
        let (_, live) = self.live(id)?;
        let name = render::local_name(name).unwrap_or_default();
        let files = self.files.read().unwrap().clone();
        // Lingvo keeps recordings for all of its dictionaries in separate archives.
        let data = live.resource(&files, &name).or_else(|| {
            let sounds = self.active().into_iter().filter(|(i, l)| is_bank(i) && !Arc::ptr_eq(l, &live));
            sounds.into_iter().find_map(|(_, l)| l.resource(&files, &name))
        });
        let Some(data) = data else { return bad(format!("{name} is not in the dictionary")) };
        let (mime, data) = match sound::speex_to_wav(&data) {
            Some(wav) => ("audio/wav", wav),
            // An archive cuts its recordings out as .wav, whatever their names say.
            None if data.starts_with(b"RIFF") => ("audio/wav", data),
            None => (render::mime(&name), data),
        };
        Ok(packed(mime, &data))
    }

    /// The picture of a dictionary: from a file next to it or from inside.
    fn icon(&self, id: &str) -> Result<Value> {
        let (info, live) = self.live(id)?;
        let files = self.files.read().unwrap().clone();
        let stem = formats::stem(&info.path);
        let near = formats::ICONS.iter().find_map(|e| io::read_all(&*files.open(&format!("{stem}{e}")).ok()?).ok());
        let Some(data) = near.or_else(|| live.dict.icon()) else { return Ok(Value::Null) };
        let mime = match &data[..] {
            [0x89, b'P', b'N', b'G', ..] => "image/png",
            [b'B', b'M', ..] => "image/bmp",
            [0, 0, 1, 0, ..] => "image/x-icon",
            [0xff, 0xd8, ..] => "image/jpeg",
            [b'G', b'I', b'F', b'8', ..] => "image/gif",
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

/// Words starting with `key` that fit and how many dictionaries have them. The map is
/// ordered by folded word, so exact matches come first.
fn collect(dicts: &Dicts, key: &str, limit: usize, fits: impl Fn(&Entry) -> bool) -> Result<Found> {
    let mut out = Found::new();
    for (_, live) in dicts {
        let mut mine: HashSet<(String, String)> = HashSet::new();
        live.words.prefix(key, |e| {
            if fits(&e) {
                mine.insert((e.fold, e.word));
            }
            mine.len() < limit
        })?;
        for w in mine {
            *out.entry(w).or_default() += 1;
        }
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
    for (_, live) in dicts {
        let Some(inner) = &live.inner else { continue };
        let mut mine: BTreeMap<String, (bool, u64)> = BTreeMap::new();
        let mut looked = 0;
        inner.prefix(key, |e| {
            if e.loc.0 <= deep {
                let part = e.fold[key.len()..].chars().next().is_some_and(|c| c != ' ');
                let rank = (part, e.loc.0);
                mine.entry(e.word).and_modify(|r| *r = rank.min(*r)).or_insert(rank);
            }
            looked += 1;
            mine.len() < limit && looked < 5000
        })?;
        for (w, rank) in mine {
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
    let mut found: BTreeMap<String, usize> = BTreeMap::new();
    for (_, live) in dicts {
        let mut mine = HashSet::new();
        live.words.prefix(&start, |e| {
            if e.fold.chars().count().abs_diff(want.len()) <= 2 && distance(&want, &e.fold) <= 2 {
                mine.insert(e.word);
            }
            true
        })?;
        mine.into_iter().for_each(|w| *found.entry(w).or_default() += 1);
    }
    let mut out: Vec<_> = found.into_iter().collect();
    out.sort_by_key(|w| std::cmp::Reverse(w.1));
    Ok(out)
}

impl Live {
    fn collect(
        &self,
        word: &str,
        redirected: bool,
        seen: &mut HashSet<(u64, u64)>,
        out: &mut Vec<String>,
        depth: u32,
    ) -> Result<()> {
        let mut entries: Vec<Entry> = self.words.exact(&fold(word))?;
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
        match self.dict.article(&e.word, e.loc)? {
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

    fn resource(&self, files: &Files, name: &str) -> Option<Vec<u8>> {
        let key = resource_key(name);
        if key.is_empty() {
            return None;
        }
        // Loose files win, so that users can override styles.
        for dir in &self.dirs {
            if let Ok(f) = files.open(&format!("{dir}{key}")) {
                return io::read_all(&*f).ok();
            }
        }
        if let Ok(Some(data)) = self.dict.resource(name) {
            return Some(data);
        }
        let e = self.resources.as_ref()?.exact(&key).ok()?.into_iter().next()?;
        match (self.dict.path_of(e.loc), self.dirs.last()) {
            (Some(path), Some(dir)) => io::read_all(&*files.open(&format!("{dir}{path}")).ok()?).ok(),
            _ => self.dict.resource_at(e.loc).ok(),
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
        fn list(&self, _: bool) -> Vec<(String, u64)> {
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
