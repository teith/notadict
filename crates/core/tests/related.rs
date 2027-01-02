//! Words close to a word, from files of small dictionaries to groups on the screen.

use dict_core::{Engine, Error, Look, ReadAt, Result, Source, Store, Vfs};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::{atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}, Arc, Mutex},
};

/// Files and caches in memory.
#[derive(Default)]
struct Mem(Mutex<HashMap<String, Vec<u8>>>);
impl Vfs for Mem {
    fn list(&self, _: Look) -> Vec<(String, u64)> {
        self.0.lock().unwrap().iter().map(|(name, data)| (name.clone(), data.len() as u64)).collect()
    }
    fn open(&self, path: &str) -> Result<Source> {
        self.get(path).ok_or_else(|| Error::Io(std::io::ErrorKind::NotFound.into()))
    }
}
impl Store for Mem {
    fn get(&self, name: &str) -> Option<Source> {
        Some(Arc::new(self.0.lock().unwrap().get(name)?.clone()))
    }
    fn put(&self, name: &str, data: &[u8]) -> Result<()> {
        self.0.lock().unwrap().insert(name.into(), data.into());
        Ok(())
    }
    fn remove(&self, name: &str) {
        self.0.lock().unwrap().remove(name);
    }
    fn names(&self) -> Vec<String> {
        self.0.lock().unwrap().keys().cloned().collect()
    }
}

struct Book {
    engine: Engine,
    id: String,
    files: Arc<Mem>,
    store: Arc<Mem>,
}
impl Book {
    fn new(file: &str, text: &str) -> Book {
        Self::of_files(&[(file, text.as_bytes())])
    }
    fn of_files(all: &[(&str, &[u8])]) -> Book {
        let files = Mem::default();
        all.iter().for_each(|(name, data)| files.put(name, data).unwrap());
        let (files, store) = (Arc::new(files), Arc::new(Mem::default()));
        let engine = Engine::new(files.clone(), store.clone());
        let id = engine.call("refresh", &Value::Null).unwrap()[0]["id"].as_str().unwrap().to_string();
        let r = engine.call("index", &json!({ "id": id })).unwrap();
        assert_eq!(r["state"], "ready", "{r}");
        Book { engine, id, files, store }
    }
    /// The app is closed and started again.
    fn again(mut self) -> Book {
        self.engine = Engine::new(self.files.clone(), self.store.clone());
        self.engine.call("refresh", &Value::Null).unwrap();
        self
    }
    /// Makes the files and answers how many steps it took.
    fn ready(self) -> Book {
        let mut last = 0.0;
        for _ in 0..100 {
            let r = self.engine.call("relate", &json!({ "id": self.id })).unwrap();
            if r["stage"] == "ready" {
                return self;
            }
            let done = r["done"].as_f64().unwrap() + (r["stage"] == "read") as u8 as f64;
            assert!(done >= last, "{r} after {last}");
            last = done;
        }
        panic!("there is no end to it");
    }
    fn ask(&self, word: &str) -> Value {
        self.engine.call("related", &json!({ "id": self.id, "word": word })).unwrap()
    }
    /// "syn: glad, merry; same: [радостный] joyful"
    fn of(&self, word: &str) -> String {
        let groups = self.ask(word);
        let part = |p: &Value| {
            let words: Vec<_> = p["words"].as_array().unwrap().iter().map(|w| w.as_str().unwrap()).collect();
            let by = p["by"].as_str().unwrap();
            if by.is_empty() { words.join(", ") } else { format!("[{by}] {}", words.join(", ")) }
        };
        let group = |g: &Value| format!("{}: {}", g["kind"].as_str().unwrap(), g["parts"].as_array().unwrap().iter().map(part).collect::<Vec<_>>().join(" "));
        groups["groups"].as_array().unwrap().iter().map(group).collect::<Vec<_>>().join("; ")
    }
}

fn dsl(from: &str, to: &str, body: &str) -> String {
    format!("#NAME \"Little\"\n#INDEX_LANGUAGE \"{from}\"\n#CONTENTS_LANGUAGE \"{to}\"\n\n{body}")
}

#[test]
fn words_with_the_same_translation() {
    let body = "happy\n\t[p]adj[/p]\n\t[m1]1) счастливый, довольный[/m]\n\t[m1]2) удачный[/m]\n\t[m2][ex]happy end — счастливый конец[/ex][/m]\n\
                glad\n\t[p]adj[/p]\n\t[m1]довольный; радостный[/m]\n\
                lucky\n\t[p]adj[/p]\n\t[m1]счастливый; удачный[/m]\n\
                fortunately\n\t[p]adv[/p]\n\t[m1]счастливый[/m]\n\
                town\n\t[m1]город в долгом путешествии на север, Украина[/m]\n\
                river\n\t[m1]река в долгом путешествии на север, Украина[/m]\n";
    let b = Book::new("en-ru.dsl", &dsl("English", "Russian", body));
    // Nothing is known of other articles yet.
    let first = b.ask("happy");
    assert_eq!((&first["word"], &first["roots"], &first["ties"]), (&json!("happy"), &json!(false), &json!(false)));
    let b = b.ready();
    assert_eq!((&b.ask("HAPPY")["word"], &b.ask("happy")["ties"]), (&json!("happy"), &json!(true)));
    // An adverb is not close to an adjective.
    assert_eq!(b.of("happy"), "same: [счастливый] lucky [довольный] glad");
    assert_eq!(b.of("glad"), "same: [довольный] happy");
    assert_eq!(b.of("town"), "");
    assert_eq!(b.ask("nobody")["word"], Value::Null);
}

#[test]
fn relations_that_are_stated_go_both_ways() {
    let body = "glad\n\t[p]adj[/p]\n\t[m1]Feeling joy.[/m]\n\t[m1][b]Syn:[/b] [ref]joyful[/ref], merry[/m]\n\t[m1][b]Ant:[/b] sad[/m]\n\
                joyful\n\t[m1]Full of joy.[/m]\n\
                merry\n\t[m1]See [ref]cheerful[/ref].[/m]\n\
                cheerful\n\t[m1]In good spirits.[/m]\n\
                sad\n\t[m1]Feeling sorrow.[/m]\n\
                merriest\n\t[m1]The same as merry.[/m]\n";
    let b = Book::new("en.dsl", &dsl("English", "English", body));
    // The article says so itself: no files are needed for it.
    assert_eq!(b.of("glad"), "syn: joyful, merry; ant: sad");
    assert_eq!(b.of("joyful"), "");
    let b = b.ready();
    assert_eq!(b.of("glad"), "syn: joyful, merry; ant: sad");
    assert_eq!(b.of("joyful"), "syn: glad");
    assert_eq!(b.of("sad"), "ant: glad");
    assert_eq!(b.of("merry"), "syn: glad, merriest; family: merriest; see: cheerful");
    assert_eq!(b.of("cheerful"), "see: merry");
}

#[test]
fn definitions_of_one_word() {
    let mut body = String::from(
        "glad\n\t[p]adj.[/p]\n\t[m1]Merry; full of joy; cheerful.[/m]\n\
         merry\n\t[p]adj.[/p]\n\t[m1]In good spirits.[/m]\n\
         cheerful\n\t[p]adj.[/p]\n\t[m1]Of good cheer. --Merry.[/m]\n\
         gaily\n\t[p]adv.[/p]\n\t[m1]Merry.[/m]\n\
         familiarly\n\t[p]adj.[/p]\n\t[m1]As friends do.[/m]\n",
    );
    // A mark that begins many articles is not what they are about.
    for w in ["bag", "bed", "box", "cup", "hat", "map", "pen"] {
        body += &format!("{w}\n\t[p]adj.[/p]\n\t[m1]1. Familiarly. A thing that people often have at home.[/m]\n");
    }
    let b = Book::new("en.dsl", &dsl("English", "English", &body)).ready();
    assert_eq!(b.of("glad"), "near: Merry, Cheerful".to_lowercase());
    assert_eq!(b.of("merry"), "near: glad");
    assert_eq!(b.of("cheerful"), "near: glad");
    assert_eq!(b.of("familiarly"), "");
    assert_eq!(b.of("bag"), "");
}

#[test]
fn xdxf_with_types_of_references_and_subjects() {
    let ar = |k: &str, def: &str| format!("<ar><k>{k}</k><def>{def}</def></ar>\n");
    let text = format!(
        "<?xml version=\"1.0\"?>\n<xdxf lang_from=\"ENG\" lang_to=\"ENG\" format=\"logical\" revision=\"034\"><meta_info><full_title>Little</full_title></meta_info><lexicon>\n{}{}{}{}{}{}</lexicon></xdxf>",
        ar(
            "car",
            "<deftext>A road vehicle.</deftext><categ>Transport</categ><sr><kref type=\"syn\">motorcar</kref><kref type=\"hpr\">vehicle</kref><kref type=\"mer\">wheel</kref><kref type=\"phr\">to drive a car</kref><kref type=\"rel\">road</kref></sr>"
        ),
        ar("motorcar", "<deftext>It has a motor.</deftext><categ>Transport</categ>"),
        ar("vehicle", "<deftext>A thing to go by.</deftext><categ>Transport</categ>"),
        ar("wheel", "<deftext>It turns round.</deftext>"),
        ar("to drive a car", "<deftext>To sit at the wheel.</deftext>"),
        ar("road", "<deftext>A way between towns.</deftext>"),
    );
    let b = Book::new("little.xdxf", &text).ready();
    assert_eq!(b.of("car"), "syn: motorcar; near: road; broader: vehicle; part: wheel; family: motorcar; phrase: to drive a car; topic: [Transport] motorcar, vehicle");
    assert_eq!(b.of("vehicle"), "narrower: car; topic: [Transport] car, motorcar");
    assert_eq!(b.of("wheel"), "whole: car");
}

#[test]
fn babylon_sources_and_headwords_of_one_article() {
    let text = "### Glossary title:Little\n### Source language:Russian\n### Target language:Russian\n### Glossary section:\n\n\
                радость\n<b>сущ.</b> Чувство удовольствия.<br><i>Син.:</i> веселье, счастье\n\n\
                веселье|весёлость\nСм. <a href=\"bword://радость\">радость</a>\n\n\
                счастье\nПолное довольство.\n";
    let b = Book::new("little.gls", text).ready();
    assert_eq!(b.of("радость"), "syn: веселье, счастье");
    assert_eq!(b.of("весёлость"), "card: веселье; see: радость");
    assert_eq!(b.of("счастье"), "syn: радость");
}

#[test]
fn files_go_with_their_dictionary() {
    let b = Book::new("en-ru.dsl", &dsl("English", "Russian", "glad\n\tрадостный\nmerry\n\tрадостный\n")).ready();
    let files = |b: &Book| b.store.0.lock().unwrap().keys().filter(|k| k.contains(".kin") || k.contains(".ties")).count();
    assert_eq!((b.of("glad").as_str(), files(&b)), ("same: [радостный] merry", 3));
    // Asked again, there is nothing to do.
    assert_eq!(b.engine.call("relate", &json!({ "id": b.id })).unwrap()["stage"], "ready");
    // All of it can go apart from the words, and be made again.
    let room = b.engine.call("clear", &json!({ "kind": "related" })).unwrap();
    assert_eq!((files(&b), &room["related"], room["words"].as_u64() > Some(0)), (0, &json!(0), true));
    let b = b.ready();
    assert_eq!((b.of("glad").as_str(), files(&b)), ("same: [радостный] merry", 3));
    b.engine.call("forget", &json!({ "id": b.id })).unwrap();
    assert_eq!(files(&b), 0);
}

/// The search goes one word deep into phrases, but these are all of them.
#[test]
fn phrases_with_the_word_far_inside() {
    let b = Book::new("en-ru.dsl", &dsl("English", "Russian", "water\n\tвода\na drop of water\n\tкапля\nbe in deep and very cold water\n\tбеда\nhot water\n\tкипяток\n"));
    let size = |b: &Book| b.store.0.lock().unwrap().iter().find(|f| f.0.ends_with(".inner") && !f.0.contains("outlines")).unwrap().1.len();
    let short = size(&b);
    let b = b.ready();
    let all = "phrase: hot water, a drop of water, be in deep and very cold water";
    assert_eq!(b.of("water"), all);
    assert!(size(&b) > short);
    // It stays so after a start, whatever the setting is, and goes back when nobody needs it.
    b.engine.call("fit", &json!({ "deep": 1 })).unwrap();
    assert_eq!(b.of("water"), all);
    b.engine.call("clear", &json!({ "kind": "related" })).unwrap();
    b.engine.call("fit", &json!({ "deep": 1 })).unwrap();
    assert_eq!(size(&b), short);
}

/// Words of a dictionary that takes a while to read, and its text. Three words after each
/// other have the same translations.
fn long() -> (Vec<String>, String) {
    let letters = |of: &str, n: usize| {
        let of: Vec<char> = of.chars().collect();
        (0..4).map(|k| of[n / of.len().pow(k) % of.len()]).collect::<String>()
    };
    let said = |n: usize| letters("абвгдежзклмнопрстуфхцчш", n);
    let line = |n: usize| format!("\t[m1][trn]{}, {}[/trn][/m]\n\t[m2][ex]An example that is only there to be read, and nothing is found in it.[/ex][/m]\n", said(n * 2), said(n * 2 + 1));
    let words: Vec<String> = (0..1500).map(|i| letters("abcdefghjklm", i)).collect();
    let card = |(i, word): (usize, &String)| format!("{word}\n{}", (0..14).map(|k| line(i / 3 * 14 + k)).collect::<String>());
    let text = words.iter().enumerate().map(card).collect::<String>();
    (words, dsl("English", "Russian", &text))
}

/// Closed again and again in the middle of its work, the app goes on from there each time,
/// and the files are the same as after one go.
#[test]
fn reading_goes_on_after_a_stop() {
    let (words, text) = long();
    let mut b = Book::new("en-ru.dsl", &text);
    let (mut last, mut stops) = (0.0, 0);
    loop {
        let r = b.engine.call("relate", &json!({ "id": b.id })).unwrap();
        if r["stage"] == "ready" {
            break;
        }
        let done = r["done"].as_f64().unwrap();
        if r["stage"] == "read" {
            assert!(done > last || last == 0.0, "{done} after {last}");
            last = done;
            b.engine.call("relate", &json!({ "keep": true })).unwrap();
            b = b.again();
            stops += 1;
        }
    }
    let files = |b: &Book| b.store.0.lock().unwrap().iter().filter_map(|(k, v)| Some((k.split_once(".ties")?.1.to_string(), v.to_vec()))).collect::<Vec<_>>();
    let (mut these, mut others) = (files(&b), files(&Book::new("en-ru.dsl", &text).ready()));
    these.sort();
    others.sort();
    assert!(stops > 3 && these == others, "{stops} stops, files {:?}", these.iter().map(|f| &f.0).collect::<Vec<_>>());
    for i in (0..1500).step_by(3 * 37) {
        let answer = b.ask(&words[i + 1]);
        let mut near: Vec<&str> = answer["groups"].as_array().unwrap().iter().filter(|g| g["kind"] == "same").flat_map(|g| g["parts"].as_array().unwrap()).flat_map(|p| p["words"].as_array().unwrap()).map(|w| w.as_str().unwrap()).collect();
        near.sort();
        let mut others = [&words[i], &words[i + 2]];
        others.sort();
        assert_eq!(near, others);
    }
}

/// While nobody waits for any of them, dictionaries get their files one after another.
#[test]
fn dictionaries_are_read_ahead() {
    let little = dsl("English", "Russian", "glad\n\tрадостный\nmerry\n\tрадостный\n");
    let (words, text) = long();
    let b = Book::of_files(&[("a.dsl", little.as_bytes()), ("b.dsl", little.as_bytes()), ("c.dsl", text.as_bytes()), ("d.dsl", little.as_bytes())]);
    let call = |method: &str, args: Value| b.engine.call(method, &args).unwrap();
    let ids: Vec<Value> = call("dicts", json!({})).as_array().unwrap().iter().map(|d| d["id"].clone()).collect();
    let [one, two, large, off] = &ids[..] else { panic!("{ids:?}") };
    let done = |id: &Value| call("related", json!({ "id": id, "word": "glad" }))["ties"] == true;
    // One has no index of words yet, and another is not used.
    call("index", json!({ "id": large }));
    call("index", json!({ "id": off }));
    call("arrange", json!({ "order": [large, two, one, off], "off": [off] }));

    // Somebody looked at a dictionary and went on to two others. What was read of it is kept.
    let step = |id: &Value| call("relate", json!({ "id": id }))["done"].as_f64().unwrap();
    while call("relate", json!({ "id": large }))["stage"] == "list" {}
    let mut read = 0.0;
    while read < 0.4 {
        read = step(large);
    }
    call("index", json!({ "id": two }));
    step(one);
    step(two);
    assert!(step(large) > read);

    // First those that were begun, then the others in the order of the reader.
    let ahead = || {
        let mut order: Vec<Value> = Vec::new();
        for _ in 0..200 {
            let r = call("relate", json!({}));
            let Some(id) = r.get("id") else {
                assert_eq!(r, json!({ "stage": "ready", "done": 1 }));
                return order;
            };
            if order.last() != Some(id) {
                order.push(id.clone());
            }
        }
        panic!("there is no end to it");
    };
    assert_eq!(ahead(), [large, two, one].map(Value::clone));
    assert!([large, two, one].iter().all(|id| done(id)) && !done(off));
    assert!(ahead().is_empty());
    assert_eq!(call("related_ready", json!({})), json!([large, two, one]));
    let same = &call("related", json!({ "id": large, "word": words[1] }))["groups"][0];
    assert_eq!((&same["kind"], same["parts"][0]["words"].as_array().unwrap().len()), (&json!("same"), 2));
    // Used again, it gets its files too. A new index takes them away.
    call("arrange", json!({ "order": ids, "off": [] }));
    assert_eq!(ahead(), [off.clone()]);
    call("index", json!({ "id": one, "again": true }));
    assert!(!done(one));
    assert_eq!(ahead(), [one.clone()]);
}

/// A dictionary with which the app goes down before anything of it is kept, again and again.
#[test]
fn it_does_not_begin_for_ever() {
    let mut b = Book::new("en-ru.dsl", &dsl("English", "Russian", "glad\n\tрадостный\nmerry\n\tрадостный\n"));
    let step = |b: &Book| b.engine.call("relate", &json!({})).unwrap()["stage"].clone();
    for _ in 0..5 {
        assert_eq!(step(&b), "list");
        b = b.again();
    }
    assert_eq!(step(&b), "ready");
    assert_eq!(b.ask("glad")["ties"], false);
    // Somebody looks at it.
    let b = b.ready();
    assert_eq!(b.of("glad"), "same: [радостный] merry");
    assert!(b.store.0.lock().unwrap().keys().all(|k| !k.ends_with(".tries")));
}

/// Files on a card that somebody takes out while they are read.
struct Card(Mem, Arc<AtomicBool>);
struct Sheet(Source, Arc<AtomicBool>);
impl ReadAt for Sheet {
    fn len(&self) -> u64 {
        self.0.len()
    }
    fn read_at(&self, pos: u64, buf: &mut [u8]) -> std::io::Result<()> {
        if self.1.load(Relaxed) { Err(std::io::ErrorKind::NotConnected.into()) } else { self.0.read_at(pos, buf) }
    }
}
impl Vfs for Card {
    fn list(&self, how: Look) -> Vec<(String, u64)> {
        self.0.list(how)
    }
    fn open(&self, path: &str) -> Result<Source> {
        if self.1.load(Relaxed) { Err(Error::Io(std::io::ErrorKind::NotConnected.into())) } else { Ok(Arc::new(Sheet(self.0.open(path)?, self.1.clone()))) }
    }
}
#[test]
fn a_card_that_goes_and_comes_back() {
    let (words, text) = long();
    let (files, out) = (Mem::default(), Arc::new(AtomicBool::new(false)));
    files.put("en-ru.dsl", text.as_bytes()).unwrap();
    let engine = Engine::new(Arc::new(Card(files, out.clone())), Arc::new(Mem::default()));
    let id = engine.call("refresh", &Value::Null).unwrap()[0]["id"].clone();
    engine.call("index", &json!({ "id": id })).unwrap();
    let step = || engine.call("relate", &json!({}));
    while step().unwrap()["stage"] == "list" {}
    step().unwrap();
    out.store(true, Relaxed);
    assert_eq!(step().unwrap(), json!({ "id": id, "stage": "failed", "done": 0.0 }));
    // It does not try for ever, unless somebody asks for this dictionary.
    assert_eq!(step().unwrap(), json!({ "stage": "ready", "done": 1 }));
    assert!((0..3).any(|_| engine.call("relate", &json!({ "id": id })).is_err()));
    out.store(false, Relaxed);
    while engine.call("relate", &json!({ "id": id })).unwrap()["stage"] != "ready" {}
    let same = &engine.call("related", &json!({ "id": id, "word": words[1] })).unwrap()["groups"][0];
    assert_eq!((&same["kind"], same["parts"][0]["words"].as_array().unwrap().len()), (&json!("same"), 2));
}

/// Words, their articles in HTML and their forms.
fn stardict(name: &str, words: &[(String, String, Vec<&str>)]) -> Book {
    let files = stardict_files(name, words);
    Book::of_files(&files.iter().map(|f| (f.0, &f.1[..])).collect::<Vec<_>>())
}
fn stardict_files(name: &str, words: &[(String, String, Vec<&str>)]) -> Vec<(&'static str, Vec<u8>)> {
    let (mut idx, mut dict, mut syn) = (Vec::new(), Vec::new(), Vec::new());
    for (n, (word, text, forms)) in words.iter().enumerate() {
        let line = |file: &mut Vec<u8>, word: &str, numbers: &[usize]| {
            file.extend(word.bytes().chain([0]));
            numbers.iter().for_each(|n| file.extend((*n as u32).to_be_bytes()));
        };
        line(&mut idx, word, &[dict.len(), text.len()]);
        forms.iter().for_each(|f| line(&mut syn, f, &[n]));
        dict.extend(text.bytes());
    }
    // A file that was not copied to its end.
    dict.truncate(dict.len() - if name.starts_with("Cut") { 5 } else { 0 });
    let ifo = format!("StarDict's dict ifo file\nversion=2.4.2\nbookname={name}\nsametypesequence=h\n");
    let mut files = vec![("d.ifo", ifo.into_bytes()), ("d.idx", idx), ("d.dict", dict), ("d.syn", syn)];
    files.retain(|f| !f.1.is_empty());
    files
}

/// An article that cannot be read takes nothing from the others.
#[test]
fn a_damaged_article() {
    let mut words: Vec<(String, String, Vec<&str>)> = (0..300).map(|i| (format!("word{i}"), format!("<i>n</i> A thing with the number {i}."), vec![])).collect();
    let text = |s: &str| s.to_string();
    words.push((text("glad"), text("<i>adj</i> Feeling joy.<br><b>Syn:</b> merry, joyful"), vec![]));
    words.push((text("merry"), text("<i>adj</i> In good spirits."), vec![]));
    words.push((text("gladden"), text("<i>v</i> To make somebody glad."), vec![]));
    let book = stardict("Cut", &words).ready();
    assert_eq!((book.of("glad").as_str(), book.of("merry").as_str()), ("syn: merry", "syn: glad"));
    assert!(book.engine.call("related", &json!({ "id": book.id, "word": "gladden" })).is_err());
}

/// A page with words on one subject, in groups, and links to it from their articles.
#[test]
fn subjects_with_pages() {
    let names = ["glad", "happy", "jolly", "merry", "sad", "sorrow", "tears", "unhappy"];
    let item = |(i, w): (usize, &&str)| format!("<li data-hw=\"{w}\" data-{}_t=\"b2\"> <a href=\"entry://{w}\">{w}</a><span class=\"pos\">word</span></li>", if i < 4 { "good_mood" } else { "sadness" });
    let page = format!("<ul class=\"top-g\">{}</ul>", names.iter().enumerate().map(item).collect::<String>());
    let topic = "<span class=\"topic-g\"><span class=\"prefix\">Topics </span><a class=\"Ref\" href=\"entry://@topic_feelings?level=b2\"><span class=\"topic\"><span class=\"topic_name\">Feelings</span><span class=\"topic_cefr\">b2</span></span></a></span>";
    let mut words = vec![("@topic_feelings".to_string(), page, vec![])];
    words.extend(names.map(|w| (w.to_string(), format!("<p>A word about how people feel.</p>{topic}"), vec![])));
    let book = stardict("Little", &words).ready();
    assert_eq!(book.of("merry"), "topic: [Feelings: good mood] glad, happy, jolly");
    assert_eq!(book.of("tears"), "topic: [Feelings: sadness] sad, sorrow, unhappy");
}

/// Pages of a wiktionary: marks inside lists, and paragraphs about the origin of a word.
#[test]
fn senses_with_synonyms_and_the_origin_after_them() {
    let senses = |all: &[(&str, &str)]| {
        let of = |(sense, syn): &(&str, &str)| format!("<li>{sense}</li>{}", if syn.is_empty() { String::new() } else { format!("<ol style=\"list-style-type:lower-alpha\"><li><i>син.:</i> {syn}</li></ol>") });
        format!("<p><b>Значение</b></p><ol>{}</ol>", all.iter().map(of).collect::<String>())
    };
    let words: Vec<(String, String, Vec<&str>)> = [
        ("дом", senses(&[("здание, в котором живут", "жилище; <i>разг.</i>: хата"), ("семья", "")]) + "<p>Происходит от праслав. *domъ, русск. дом, укр. дім</p>"),
        ("бездомник", senses(&[("тот, у кого нет жилья", "")]) + "<p>Происходит от прил. бездомный, из без- + дом, далее от праслав.</p>"),
        ("домашний", senses(&[("связанный, соотносящийся по значению с существительным дом; семейный", "")])),
        ("семья", senses(&[("те, кто живёт вместе", "")]) + "<p>Из праслав., дом, хата</p>"),
        ("жилище", senses(&[("место, где живут", "")])),
        ("хата", senses(&[("дом", "")])),
        ("разг", senses(&[("помета", "")])),
    ].map(|(w, text)| (w.to_string(), text, vec![])).into();
    let book = stardict("Little ru-ru", &words).ready();
    assert_eq!(book.of("дом"), "syn: жилище, хата; near: семья; family: домашний");
    assert_eq!(book.of("жилище"), "syn: дом");
    assert_eq!(book.of("хата"), "syn: дом");
    assert_eq!(book.of("бездомник"), "");
    assert_eq!(book.of("семья"), "near: дом");
}

/// Wikis have a page for each form of a word, with nothing but a link to the word.
#[test]
fn pages_of_forms() {
    let bold = |s: &str| format!("<p style=\"margin-bottom:-0.5em; font-weight:bold;\">{s}:</p>");
    let main = |word: &str, sense: &str, syn: &str| {
        let syn = if syn.is_empty() { String::new() } else { bold("Synonyme") + &format!("<dl><dd>[1] <i>veraltet:</i> <a href=\"{syn}\">{syn}</a></dd></dl>") };
        format!("<h2>{word} (Deutsch)</h2><h3><a href=\"http://x/Hilfe:Wortart#Substantiv\">Substantiv</a></h3>{}<dl><dd>[1] {sense}</dd></dl>{syn}{}", bold("Bedeutungen"), bold("Ähnliche Wörter (Deutsch)") + "<dl><dd><a href=\"Turm\">Turm</a></dd></dl>")
    };
    let form = |word: &str, what: &str, of: &str| {
        let link = format!("<b><a href=\"{of}\">{of}</a></b>");
        format!(
            "<h2>{word} (Deutsch)</h2><h3>Deklinierte Form</h3>{}<ul><li>{what} Singular des Substantivs {link}</li></ul><table><tr><td><b>{word}</b> ist eine flektierte Form von {link}.<br>\
             Alle weiteren Informationen findest du im Haupteintrag {link}.<br>Bitte nimm Ergänzungen deshalb auch nur dort vor.</td></tr></table>",
            bold("Grammatische Merkmale")
        )
    };
    let names = "Baum Berg Bild Buch Dach Dorf Fels Garten Hand Haus Herd Kind Kleid Korb Land Licht Mund Nest Pferd Ring Schiff Stein Tisch Turm Wald Zaun";
    let mut words = Vec::new();
    for (i, w) in names.split(' ').enumerate() {
        let syn = if w == "Haus" { "Dach" } else { "" };
        words.push((w.to_string(), main(w, &format!("ein Ding mit der Nummer {i}, das es sonst nicht gibt"), syn), vec![]));
        for (end, what) in [("es", "Genitiv"), ("e", "Dativ"), ("er", "Nominativ")] {
            words.push((format!("{w}{end}"), form(&format!("{w}{end}"), what, w), vec![]));
        }
    }
    // Not a letter of it says whose form it is.
    words.push(("ging".into(), form("ging", "Genitiv", "Haus"), vec![]));
    // It has other marks, and nothing else tells it from the word itself.
    words.push(("Bäum".into(), form("Bäum", "Nominativ", "Baum"), vec![]));
    // Phrases have pages for their forms too.
    words.push(("altes Haus".into(), main("altes Haus", "ein Ausdruck für einen Freund", ""), vec![]));
    words.push(("altem Haus".into(), form("altem Haus", "Dativ", "altes Haus"), vec![]));
    // Wikis have pages that are no words.
    words.push(("Vorlage:altes Haus".into(), "<p>Diese Vorlage zeigt das alte Haus.</p>".into(), vec![]));
    // Many lines that say the same, and a short article with such a link.
    let lines = form("Zaunen", "Dativ", "Zaun").replace("<ul>", &format!("<ul>{}", "<li>Dativ Singular des Substantivs <b><a href=\"Zaun\">Zaun</a></b></li>".repeat(30)));
    words.push(("Zaunen".into(), lines, vec![]));
    words.push(("Turmbau".into(), "<h2>Turmbau (Deutsch)</h2><h3>Substantiv</h3>Errichtung eines hohen schmalen Gebäudes, gemacht des Substantivs <a href=\"Turm\">Turm</a>".into(), vec![]));
    let book = stardict("Little de-de", &words).ready();
    assert_eq!((book.of("Haus").as_str(), book.of("Dach").as_str()), ("syn: Dach; phrase: altes Haus", "syn: Haus"));
    assert_eq!(book.of("Hauses"), "card: Haus; syn: Dach; phrase: altes Haus");
    assert_eq!(book.of("ging"), "card: Haus; syn: Dach; phrase: altes Haus");
    assert_eq!((book.of("Baum").as_str(), book.of("Baumes").as_str(), book.of("Bäum").as_str()), ("", "card: Baum", "card: Baum"));
    assert_eq!((book.of("Zaunen").as_str(), book.of("Turmbau").as_str()), ("card: Zaun", "link: Turm"));
}

/// StarDict keeps other forms of its words in a file of their own.
#[test]
fn a_form_of_a_word_has_what_the_word_has() {
    let mut words: Vec<(String, String, Vec<&str>)> = [
        ("go", "<i>v</i> идти", vec!["goes", "going", "gone", "went"]),
        ("saw", "<i>n</i> пила", vec!["saws"]),
        ("see", "<i>v</i> видеть", vec!["saw", "seen", "sees"]),
        ("spot", "<i>v</i> видеть", vec!["spotted"]),
        ("walk", "<i>v</i> идти", vec!["walked", "walks"]),
    ].map(|(w, text, forms)| (w.into(), text.into(), forms)).into();
    // Every verb has forms with "have", and some have them with "be", which has an article too.
    words.push(("be".into(), "<i>v</i> быть".into(), vec!["is"]));
    words.extend((0..200).map(|i| (format!("verb{i:03}"), format!("<i>v</i> глагол {i}"), if i < 10 { vec!["be", "have"] } else { vec!["have"] })));
    let book = stardict("Little", &words);
    // Before anything is made: only what the article says.
    assert_eq!(book.ask("went")["word"], "went");
    let book = book.ready();
    assert_eq!(book.of("go"), "same: [идти] walk");
    assert_eq!(book.ask("went")["word"], "go");
    assert_eq!(book.of("went"), "card: go; same: [идти] walk");
    assert_eq!(book.of("saw"), "card: see");
    assert_eq!(book.of("seen"), "card: see; same: [видеть] spot");
    assert_eq!((book.of("have").as_str(), book.of("be").as_str(), book.of("is").as_str()), ("", "", "card: be"));
}

/// Some forms have an article of their own.
#[test]
fn forms_with_articles() {
    let mut words = vec![
        ("schön", "<i>Adj.</i> gut anzusehen, von angenehmer Art<p><b>Synonyme:</b> hübsch</p>", vec!["schöne"]),
        ("hübsch", "<i>Adj.</i> von angenehmem Äußeren", vec![]),
        // Greater words come first, lesser ones last.
        ("schönen", "<i>V.</i> klären", vec!["schön"]),
        ("ging", "<i>V.</i> von gehen", vec![]),
        ("gehen", "<i>V.</i> sich auf den Füßen fortbewegen, einen Schritt nach dem anderen tun", vec!["ging"]),
        // An ending is no word.
        ("gut", "<i>Adj.</i> von hoher Güte, ohne Fehler", vec![]),
        ("gut-", "<i>Präfix</i> eine lange Erklärung eines Präfixes, länger als alles andere hier", vec!["gut"]),
        // Marks tell words from each other.
        ("schon", "<i>Adv.</i> früher als gedacht", vec![]),
        ("wenn schon, denn schon", "ganz oder gar nicht", vec![]),
        ("bitte schön", "als Antwort auf einen Dank", vec![]),
        ("Mutter", "<i>S.</i> Frau, die Kinder hat<p><b>Synonyme:</b> Mama</p>", vec!["Mütter"]),
        ("Mama", "<i>S.</i> die eigene Mutter<p><b>Synonyme:</b> Mutter</p>", vec![]),
        // So does a large letter.
        ("mutter", "<i>V.</i> leise reden<p><b>Synonyme:</b> raunen</p>", vec![]),
        ("raunen", "<i>V.</i> nicht laut reden<p><b>Synonyme:</b> mutter</p>", vec![]),
        ("murmeln", "<i>V.</i> undeutlich reden<p><b>Synonyme:</b> mutter</p>", vec![]),
        ("bemuttern", "<i>V.</i> umsorgen, als ob man eine Mutter ihrer Kinder wäre", vec!["mütter"]),
    ];
    // Verbs that teach an ending, and participles with an article that says nothing else.
    let verbs: Vec<String> = "lachen machen wachen kochen suchen fluchen tauchen rauchen brauchen reichen streichen weichen bleichen gleichen fischen mischen wischen löschen zischen lauschen".split(' ').map(String::from).collect();
    let ends: Vec<String> = verbs.iter().map(|v| format!("{v}d")).collect();
    let tells: Vec<String> = verbs.iter().map(|v| format!("<i>Partizip</i> von {v}")).collect();
    for (i, v) in verbs.iter().enumerate() {
        words.push((v, "<i>V.</i> etwas tun, das man mit einem Verb dieser Art sagt", vec![&ends[i]]));
        words.push((&ends[i], &tells[i], vec![]));
    }
    let words: Vec<(String, String, Vec<&str>)> = words.into_iter().map(|(w, html, forms)| (w.into(), html.into(), forms)).collect();
    let book = stardict("Little de-de", &words).ready();
    assert_eq!(book.of("schön"), "syn: hübsch; phrase: bitte schön; card: schöne, schönen");
    assert_eq!(book.of("ging"), "card: gehen");
    assert_eq!(book.of("gut"), "");
    assert_eq!(book.of("Mütter"), "card: Mutter; syn: Mama");
    assert_eq!((book.of("Mutter").as_str(), book.of("mutter").as_str()), ("syn: Mama", "syn: raunen, murmeln"));
    assert_eq!(book.of("mütter"), "card: bemuttern");
    assert_eq!(book.of("schon"), "phrase: wenn schon, denn schon");
    // "Partizip von lachen" makes it a form, and no relative.
    assert_eq!(book.of("lachen"), "card: lachend");
}

/// A list with small letters only: the articles know how words are written.
#[test]
fn small_letters() {
    let of = |word: &str, html: &str| (word.to_string(), format!("<div>{html}</div>"), vec![]);
    let words = [
        of("dasein", "Dasein /n/<br>existence<br>Synonym: Sein"),
        of("der sinn des lebens", "der Sinn des Lebens<br>meaning of life"),
        of("dvd-spieler", "DVD-Spieler<br>DVD player"),
        of("existieren", "existieren /v/<br>to exist<br>Synonym: sein"),
        of("haus", "Haus /n/<br>house"),
        of("heim", "Heim /n/<br>house"),
        of("leben", "Leben /n/<br>life<br>Synonym: Dasein"),
        of("leben", "leben /v/<br>to live<br>Synonym: existieren"),
        of("sein", "Sein /n/<br>being"),
        of("sein", "sein /v/<br>to be"),
        of("sinn", "Sinn /n/<br>meaning"),
        of("spieler", "Spieler /n/<br>player"),
    ];
    let book = stardict("Little de-en", &words).ready();
    // The article says "Sein" or "sein".
    assert_eq!(book.of("dasein"), "syn: Sein, Leben; family: Sein");
    assert_eq!(book.of("existieren"), "syn: sein, leben");
    // The entry that names this one does, too.
    assert_eq!(book.of("haus"), "same: [house] Heim");
    assert_eq!(book.of("sinn"), "phrase: der Sinn des Lebens");
    assert_eq!(book.of("spieler"), "phrase: DVD-Spieler");
    // The word that was asked for is told as it is written too, unless it is two of them.
    assert_eq!(["haus", "existieren", "leben"].map(|w| book.ask(w)["word"].clone()), ["Haus", "existieren", "leben"]);
}

/// Headwords of one article, and phrases that have articles of their own.
#[test]
fn words_of_one_article() {
    let of = |word: &str, html: &str, forms: &[&'static str]| (word.to_string(), format!("<div>{html}</div>"), forms.to_vec());
    let words = [
        of("launch", "launch /v/<br>starten", &[]),
        of("launch sites", "launch sites /n/<br>Startplätze", &[]),
        of("launchpads", "launch-pads /n/<br>Startplätze", &[]),
        of("site", "site /n/<br>Standort", &[]),
        of("sites", "site /n/<br>Standort", &[]),
    ];
    let book = stardict("Little en-de", &words).ready();
    // "Launch" begins two of the articles, but they are about the launch sites and pads.
    assert_eq!(book.of("launch sites"), "same: [Startplätze] launchpads");
    assert_eq!(book.of("launchpads"), "same: [Startplätze] launch sites");
    assert_eq!(book.of("sites"), "family: site; phrase: launch sites");

    // "Cliché, ée" is "cliché" once more.
    let mut words = vec![of("cliché", "cliché, ée<br>worn out", &["cliché, ée", "clichés"])];
    words.extend(["jeune", "neuf", "usé", "vieux"].map(|w| of(w, w, &[])));
    assert_eq!(stardict("Little fr-en", &words).ready().of("cliché"), "card: clichés");

    // Where that is the headword, others still write the word alone.
    let words = [
        of("ogival, ale", "ogival, ale<br>gothique.<br>ogival", &["ogival"]),
        of("cylindro-ogival", "en cylindre, ogival", &[]),
        of("gothique", "très ancien ; ogival", &[]),
        of("neuf, euve.2", "neuf, euve<br>Synonymes : neuf, nouveau", &["neuf.2"]),
        of("neuf.1", "huit et un", &["neuf"]),
        of("nouveau", "Synonymes : neuf", &[]),
    ];
    let book = stardict("Little fr-fr", &words).ready();
    assert_eq!(book.of("ogival, ale"), "near: gothique; phrase: cylindro-ogival");
    assert_eq!(book.of("neuf, euve.2"), "syn: nouveau");
    assert_eq!(book.of("neuf"), "card: neuf.1; syn: nouveau");
}

/// Files of dictd: headwords and the article that they lead to.
fn dictd(articles: &[(&[&str], &str)]) -> Book {
    let digits = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let number = |n: usize| [n >> 12, n >> 6, n].map(|d| digits[d % 64] as char).iter().collect::<String>();
    let (mut index, mut text) = (Vec::new(), String::new());
    for (words, article) in articles {
        index.extend(words.iter().map(|w| format!("{w}\t{}\t{}\n", number(text.len()), number(article.len()))));
        text += article;
    }
    index.sort();
    Book::of_files(&[("d.index", index.concat().as_bytes()), ("d.dict", text.as_bytes())]).ready()
}

/// "▪ I. can … ▪ II. can …": the number of its first part is not the word that an article is about.
#[test]
fn articles_of_two_parts() {
    let part = |n: &str, text: &str| format!("\t[m0][b][c darkmagenta]▪ [u]{n}[/u][/c][/b][/m]\n{text}");
    let topic = |of: &str| format!("\t[m3][c darkslategray][u]Thesaurus[/u][sup]+[/sup]:[/c] <<↑{of}>>[/m]\n");
    let verb = "\t[m1][b]can[/b] [c]verb[/c][/m]\n\t[m2]to know how to do a thing[/m]\n";
    let noun = "\t[m1][b]can[/b] [c]noun[/c][/m]\n\t[m2]a closed box of thin metal[/m]\n";
    let can = part("I.", &format!("{verb}{}", topic("Abilities"))) + &part("II.", &format!("{noun}{}", topic("Boxes")));
    let one = |word: &str, of: &str| format!("{word}\n\t[m1][b]{word}[/b] [c]noun[/c][/m]\n\t[m2]what the word {word} says of itself[/m]\n{}", topic(of));
    let boxes = ["crate", "carton", "casket", "trunk"];
    let body = format!("can\n{can}{}{}I\n\t[m1][b]I[/b] [c]pronoun[/c][/m]\n\t[m2]the person who speaks[/m]\n", boxes.map(|w| one(w, "Boxes")).concat(), one("talent", "Abilities"));
    let b = Book::new("en.dsl", &dsl("English", "English", &body)).ready();
    assert_eq!(b.of("crate"), "topic: [Boxes] can, carton, casket, trunk");
    assert_eq!(b.of("can"), "topic: [Abilities] talent [Boxes] carton, casket, crate, trunk");
}

/// "Marsh hawk" has some lines of its own in the article "marsh". In some files it leads to that
/// article, in others it has a copy of it.
#[test]
fn phrases_in_the_article_of_their_word() {
    let marsh = "Marsh, n. A tract of soft wet land; a swamp.\n\n   {Marsh hawk}. (Zool.)\n   (a) A bird of prey. Called also {hen harrier}, and {mouse hawk}.\n\n   {Marsh fever}, ague.\n";
    let others = [
        ("Ague", "Ague, n. An illness that comes back.\n"),
        ("Hawk", "Hawk, n. A bird of prey.\n"),
        ("Hen harrier", "Hen harrier, n. (Zool.) See {Harrier}.\n"),
        ("Mouse hawk", "Mouse hawk, n. See {Hawk}.\n"),
        ("Swamp", "Swamp, n. Wet land.\n"),
    ];
    let words = ["Marsh", "Marsh fever", "Marsh hawk"];
    let mut articles: Vec<(&[&str], &str)> = vec![(&words, marsh)];
    articles.extend(others.iter().map(|(word, text)| (std::slice::from_ref(word), *text)));
    let leads = dictd(&articles);

    let ar = |word: &str, text: &str| format!("<ar><k>{word}</k>\n{}</ar>\n", text.replace('{', "<kref>").replace('}', "</kref>"));
    let copies: String = words.iter().map(|w| ar(w, marsh)).chain(others.iter().map(|(w, text)| ar(w, text))).collect();
    let copies = Book::new("w.xdxf", &format!("<?xml version=\"1.0\"?>\n<xdxf lang_from=\"ENG\" lang_to=\"ENG\" format=\"visual\"><full_name>Little</full_name>\n{copies}</xdxf>")).ready();
    // Nothing tells that the first file is in one language.
    assert_eq!(leads.of("Marsh hawk"), "syn: Hen harrier, Mouse hawk; same: [A bird of prey] Hawk; card: Marsh, Marsh fever");
    assert_eq!(copies.of("Marsh hawk"), "syn: Hen harrier, Mouse hawk; card: Marsh");
    assert_eq!(copies.of("Marsh fever"), "near: Ague; card: Marsh");
    for b in [leads, copies] {
        assert_eq!(b.of("Marsh"), "phrase: Marsh hawk, Marsh fever; link: Hen harrier, Mouse hawk");
        assert_eq!(b.of("Mouse hawk"), "syn: Marsh hawk; see: Hawk");
    }
}

/// A dictionary that explains words in their own language: what speaks for words of one root,
/// and what stands in two articles by chance.
#[test]
fn words_of_one_root() {
    // Nobody speaks this language: all that is known of it comes from its words.
    let made = |n: usize, parts: usize, of: &str| {
        let of: Vec<&str> = of.split(' ').collect();
        let mut x = n as u64 + 1;
        let mut next = || {
            x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
            x ^= x >> 29;
            of[(x >> 20) as usize % of.len()]
        };
        (0..parts).map(|_| next()).collect::<String>()
    };
    let stem = |n: usize| made(n, 1, "bar den gol kim lut mer nos pil rug sat tev vod zan fip hul") + &made(n + 500, 1, "ba de fi go hu ki lu me no pi ru sa te vo za");
    let mut words: Vec<String> = Vec::new();
    for n in 0..200 {
        words.push(stem(n));
        words.extend((n % 4 != 3).then(|| format!("un{}", stem(n))));
        words.extend((n % 3 == 0).then(|| format!("{}er", stem(n))));
        words.extend((n % 40 == 7).then(|| format!("{}ik", stem(n))));
    }
    words.sort();
    words.dedup();
    let article = |(i, w): (usize, &String)| {
        let more = match w.trim_end_matches("ik") {
            s if s == stem(47) => ". --Milton.".to_string(),
            s if s == stem(127) || i % 8 == 0 => ", etc.".to_string(),
            s if s == stem(87) && s != w => format!(" {s}"),
            _ => String::new(),
        };
        let text = |n: usize| made(3 * i + n, 4, "ba ke li mo nu ra se ti vo zu");
        format!("{w}\n\t[m1]{} {} {}{more}[/m]\n", text(0), text(1), text(2))
    };
    let book = Book::new("en.dsl", &dsl("English", "English", &words.iter().enumerate().map(article).collect::<String>())).ready();
    let of = |n: usize| book.of(&stem(n));
    // Nothing speaks for "unvodza", but so many words have "un" before another word.
    assert_eq!((of(0).as_str(), of(2).as_str()), ("family: unvodza, vodzaer", "family: unsatno"));
    // Few words end with "ik", so an article has to have the other word.
    assert_eq!(of(87), "family: rugvoik, unrugvo, rugvoer");
    assert_eq!(of(167), "");
    // The same name under a citation or a word of many articles says nothing.
    assert_eq!((of(47).as_str(), of(127).as_str()), ("", "family: unfiphu, fiphuer"));
}

/// A list with all forms of all words, and a Hunspell dictionary that knows them.
#[test]
fn forms_are_no_words_of_one_root() {
    let some = |n: usize, of: &str| of.split(' ').nth(n % of.split(' ').count()).unwrap().to_string();
    let stem = |n: usize| some(n, "bar den gol kim lut mer nos pil rug sat tev") + &some(n / 11, "vod zan fip hul gor kas led mig");
    let book = |forms: &[&str], spelled: bool| {
        let mut words: Vec<(String, String)> = Vec::new();
        for n in 0..88 {
            words.push((stem(n), stem(n)));
            words.extend(forms.iter().map(|f| (stem(n) + f, stem(n))));
            words.extend((n % 2 == 0).then(|| (stem(n) + "ik", stem(n))));
        }
        words.sort();
        let list = words.iter().map(|(w, of)| format!("{w}\n\t[m1]{of}[/m]\n")).collect::<String>();
        let dic = (0..88).map(|n| format!("{}/A\n", stem(n))).collect::<String>();
        let (dsl, dic) = (dsl("English", "German", &list), format!("88\n{dic}"));
        // "Ik" is no form, but this dictionary makes it like one.
        let aff = "SET UTF-8\nSFX A Y 5\nSFX A 0 om .\nSFX A 0 ami .\nSFX A 0 ov .\nSFX A 0 u .\nSFX A 0 ik .\n";
        let files: &[(&str, &[u8])] = &[("a.dsl", dsl.as_bytes()), ("en.aff", aff.as_bytes()), ("en.dic", dic.as_bytes())];
        Book::of_files(if spelled { files } else { &files[..1] }).ready()
    };
    let family = |b: &Book, w: &str| b.of(w).split("; ").find(|g| g.starts_with("family: ")).unwrap_or("").to_string();
    let forms = ["om", "ami", "ov", "u"];
    let (plain, spelled) = (book(&forms, false), book(&forms, true));
    assert!(family(&plain, "barvod").contains("barvodami"), "{}", family(&plain, "barvod"));
    // The forms are gone, and one that is read has the word itself.
    assert!(!family(&spelled, "barvod").contains("barvodami"), "{}", family(&spelled, "barvod"));
    assert_eq!(family(&spelled, "barvodami"), "family: barvod");
    // A list without them loses nothing.
    assert_eq!(family(&book(&[], true), "barvod"), "family: barvodik");
}

/// "Fand" has an article of its own, and only the file with forms knows that it is "finden".
#[test]
fn an_irregular_form_has_the_family_of_its_word() {
    let words = ["fand", "finden", "Finder", "erfinden", "Montag", "Montage", "getäuscht", "tauschen", "Gefahren", "fahren", "gar", "gären", "ging", "gehen"];
    let articles: String = words.iter().map(|w| format!("{w}\n\t[m1]{}[/m]\n", if w.contains("find") || w.contains("Find") { "finden" } else { "-" })).collect();
    // The dictionary does not name its language, and neither do the files.
    let text = dsl("", "", &articles);
    let dic = "9\nfand st:finden\nMontage st:Montag\ngetauscht st:tauschen\ngefahren st:fahren\ngar st:garen\nging st:gehen\nfinden\nFinder\nfahren\n";
    let book = |files: &[(&str, &str)]| {
        let all: Vec<(&str, &[u8])> = [("a.dsl", text.as_bytes())].into_iter().chain(files.iter().map(|f| (f.0, f.1.as_bytes()))).collect();
        Book::of_files(&all).ready()
    };
    let family = |b: &Book, w: &str| b.of(w).split("; ").find(|g| g.starts_with("family: ")).unwrap_or("").to_string();
    let other = [("a1.aff", "SET UTF-8\n"), ("a1.dic", "3\nfound st:find\nfand st:gehen\nhouse\n")];
    let own = [("b1.aff", "SET UTF-8\n"), ("b1.dic", dic)];
    let german = book(&[other, own].concat());
    assert!(family(&german, "fand").starts_with("family: [finden] finden"), "{}", family(&german, "fand"));
    assert_eq!(family(&german, "ging"), "family: [gehen] gehen");
    // What letters can tell is left to them.
    assert!(!family(&german, "Montage").contains("[Montag]"));
    // Marks and capitals make other words: the file has "getauscht", "gefahren" and "garen".
    for w in ["getäuscht", "Gefahren", "gar"] {
        assert_eq!(family(&german, w), "", "{w}");
    }
    assert_eq!(family(&book(&[]), "fand"), "");
}

/// "Find" and "found": many words differ in a vowel only, so the articles decide.
#[test]
fn another_vowel_in_the_root() {
    let article = |w: &str, lines: &[&str]| format!("{w}\n{}", lines.iter().map(|l| format!("\t[m1]{l}[/m]\n")).collect::<String>());
    let german = Book::new("de.dsl", &dsl("German", "German", &[
        article("befinden", &["für etwas halten, feststellen", "[b]Befund[/b], was jemand festgestellt hat"]),
        article("Befund", &["Ergebnis einer Prüfung"]),
        article("Befand", &["ein Fluss in Afrika"]),
        article("Befundbuch", &["Heft für Ergebnisse"]),
    ].concat())).ready();
    let family = |book: &Book, w: &str| book.of(w).split("; ").find(|g| g.starts_with("family: ")).unwrap_or("").to_string();
    // A line of the article begins with the word, and it goes both ways.
    assert_eq!(family(&german, "befinden"), "family: Befund");
    assert!(family(&german, "Befund").starts_with("family: befinden"), "{}", family(&german, "Befund"));

    let english = Book::new("de-en.dsl", &dsl("German", "English", &[
        article("Fund", &["discovery"]),
        article("finden", &["discover"]),
        article("Fonds", &["fund"]),
        article("sang", &["past tense of [i]singen[/i]"]),
        article("singen", &["chant"]),
        article("sengen", &["scorch"]),
        article("Hölle", &["hell"]),
        article("Halle", &["hall"]),
        article("hell", &["bright"]),
    ].concat())).ready();
    // Their translations are alike, or one names the other. "Fund" in English is another word.
    assert_eq!(family(&english, "Fund"), "family: finden");
    assert_eq!(family(&english, "singen"), "family: sang");
    assert_eq!(family(&english, "Hölle"), "");
}

/// What is shown at the one word is shown at the other, and before the compounds, which can be many.
#[test]
fn another_vowel_from_both_ends() {
    let one = |w: &str, text: &str| format!("{w}\n\t[m1]{text}[/m]\n");
    let mut all: Vec<String> = [
        ("Bruch", "break"), ("brechen", "to break"), ("Griff", "grip; grasp"), ("greifen", "to grasp"),
        ("Geburt", "childbirth"), ("Gebaren", "behaviour"), ("gebären", "to give birth, childbirth"),
        ("verschliffen", "polished"), ("verschleifen", "to polish"),
    ].map(|(w, text)| one(w, text)).into();
    all.extend([("Ab", "demolition"), ("Auf", "departure"), ("Aus", "eruption"), ("Ein", "burglary"), ("Um", "upheaval"), ("Stein", "quarry")]
        .map(|(start, text)| one(&format!("{start}bruch"), text)));
    let b = Book::new("de-en.dsl", &dsl("German", "English", &all.concat())).ready();
    let family = |w: &str| -> Vec<String> {
        let of = b.of(w);
        let group = of.split("; ").find_map(|g| g.strip_prefix("family: ")).unwrap_or("");
        group.split(", ").map(String::from).collect()
    };
    assert_eq!(family("Bruch")[0], "brechen");
    for (a, b) in [("brechen", "Bruch"), ("Griff", "greifen"), ("Geburt", "gebären"), ("verschliffen", "verschleifen")] {
        assert!(family(a).contains(&b.to_string()), "{a}: {:?}", family(a));
        assert!(family(b).contains(&a.to_string()), "{b}: {:?}", family(b));
    }
}

/// "Befinden" and "Befund" have nothing in common in Russian, but "finden" and "Fund" have. And words with
/// other beginnings stand under the word that all of them have.
#[test]
fn other_beginnings_of_one_word() {
    let article = |w: &str, text: &str| format!("{w}\n\t[m1]{text}[/m]\n");
    let mut all: Vec<String> = Vec::new();
    // What the dictionary is to learn its beginnings from.
    for root in "stellen halten fahren nehmen zahlen suchen lassen treten schreiben legen handeln kleiden steigen dienen reisen werben".split(' ') {
        all.extend(["", "be", "er", "auf", "vor", "ab"].iter().map(|start| article(&format!("{start}{root}"), "-")));
    }
    all.extend([
        ("finden", "находить, отыскивать"), ("Fund", "находка"), ("erfinden", "изобретать; от finden"), ("auffinden", "разыскать; от finden"),
        ("vorfinden", "заставать"), ("abfinden", "удовлетворять"), ("befinden", "считать, признавать; от finden"), ("Befund", "состояние; данные осмотра"),
        // A pair that nothing speaks for.
        ("binden", "вязать"), ("Bund", "союз"), ("abbinden", "отвязывать"), ("Abbund", "сборка"),
    ].map(|(w, text)| article(w, text)));
    let b = Book::new("de-ru.dsl", &dsl("German", "Russian", &all.concat())).ready();
    let family = |w: &str| b.of(w).split("; ").find(|g| g.starts_with("family: ")).unwrap_or("").to_string();
    let befinden = family("befinden");
    let (own, finden) = befinden.split_once(" [finden] ").unwrap_or_else(|| panic!("{befinden}"));
    assert!(own.contains("finden") && own.contains("Befund"), "{befinden}");
    for w in ["erfinden", "auffinden", "vorfinden"] {
        assert!(finden.contains(w), "{w}: {befinden}");
    }
    assert!(family("Befund").contains("befinden"), "{}", family("Befund"));
    assert!(!family("abbinden").contains("Abbund"), "{}", family("abbinden"));
    // The word itself has them without a name.
    assert!(!family("finden").contains('['), "{}", family("finden"));
}

/// A small German dictionary with "befinden" and the words of `more`, and with hardly any but regular verbs.
fn with_befinden(more: &[(&str, &str)]) -> String {
    let article = |w: &str, text: &str| format!("{w}\n\t[m1]{text}[/m]\n");
    let mut all: Vec<String> = Vec::new();
    for (i, root) in "stellen halten fahren nehmen zahlen suchen lassen treten schreiben legen handeln kleiden steigen dienen reisen werben".split(' ').enumerate() {
        all.extend(["", "be", "er", "auf", "vor", "ab"].iter().map(|start| article(&format!("{start}{root}"), &format!("Wort{start} {i}"))));
    }
    all.extend([
        ("Fund", "das, was man entdeckt"), ("fingern", "mit den Fingern arbeiten"), ("Feind", "jemand, der hasst"),
        ("befinden", "für etwas halten, sich aufhalten"), ("Befund", "was ein Arzt befinden kann"),
        ("befingern", "was in der Nähe zu befinden ist, mit den Fingern berühren"), ("befeinden", "sich in Feindschaft befinden"), ("befenden", "jemanden angreifen"),
    ].iter().chain(more).map(|(w, text)| article(w, text)));
    dsl("German", "German", &all.concat())
}

/// "Befinden" is a usual word in explanations: those of "befingern" and "befeinden" have it, and neither is of its root.
#[test]
fn a_word_in_passing_is_no_root() {
    let finden = ("finden", "entdecken, antreffen");
    // "Feinden" is a form, and a word of the list as "finden" is.
    for more in [&[finden][..], &[finden, ("Feinden", "Dativ Plural von Feind")]] {
        let b = Book::new("de.dsl", &with_befinden(more)).ready();
        let family = |w: &str| b.of(w).split("; ").find(|g| g.starts_with("family: ")).unwrap_or("").to_string();
        let befinden = family("befinden");
        assert!(befinden.contains("Befund"), "{befinden}");
        assert!(!befinden.contains("befingern") && !befinden.contains("befeinden") && !befinden.contains("befenden"), "{befinden}");
        assert!(!family("befingern").contains("befinden") && !family("befeinden").contains("befinden"), "{} {}", family("befingern"), family("befeinden"));
    }
}

/// Without "finden" a dictionary cannot tell that "befeinden" is of another root, but the others can.
#[test]
fn most_dictionaries_know_better() {
    let family = |others: usize| {
        let files = Mem::default();
        files.put("wrong.dsl", with_befinden(&[]).as_bytes()).unwrap();
        (0..others).for_each(|i| files.put(&format!("right{i}.dsl"), with_befinden(&[("finden", "entdecken, antreffen")]).as_bytes()).unwrap());
        let engine = Engine::new(Arc::new(files), Arc::new(Mem::default()));
        let call = |method: &str, args: Value| engine.call(method, &args).unwrap();
        let ids: Vec<Value> = call("refresh", Value::Null).as_array().unwrap().iter().map(|d| d["id"].clone()).collect();
        for id in &ids {
            call("index", json!({ "id": id }));
            while call("relate", json!({ "id": id }))["stage"] != "ready" {}
        }
        let r = call("related_all", json!({ "of": ids.iter().map(|id| json!({ "id": id, "word": "befinden" })).collect::<Vec<_>>() }));
        r["groups"].as_array().unwrap().iter().find(|g| g["kind"] == "family").unwrap()["parts"].to_string()
    };
    assert!(family(1).contains("befeinden"));
    let all = family(12);
    assert!(all.contains("Befund") && !all.contains("befeinden"), "{all}");
}

/// A dictionary of phrases has "Befund" far down in a table, and one of etymology has pages of its grammar
/// and its sources among the words.
#[test]
fn words_far_down_and_pages_that_are_no_words() {
    let article = |w: &str, lines: &[String]| format!("{w}\n{}", lines.iter().map(|l| format!("\t[m1]{l}[/m]\n")).collect::<String>());
    let one = |w: &str, text: &str| article(w, &[text.to_string()]);
    let mut all: Vec<String> = Vec::new();
    for root in "stellen halten fahren nehmen zahlen suchen lassen treten schreiben legen handeln kleiden steigen dienen reisen werben".split(' ') {
        all.extend(["", "be", "er", "auf", "vor", "ab"].iter().map(|start| one(&format!("{start}{root}"), "-")));
    }
    let rows: Vec<String> = (1..40).map(|n| format!("{n}.{} 4.3 {n}", if n == 30 { "Befund".into() } else { format!("Wort{}", (b'a' + (n % 26) as u8) as char) })).collect();
    all.push(article("befinden", &rows));
    all.extend(["finden", "Fund", "Befund"].map(|w| one(w, "-")));
    // Without a word in the table there is nothing that speaks for the pair.
    all.extend(["binden", "Bund", "abbinden", "Abbund"].map(|w| one(w, "-")));
    let b = Book::new("de.dsl", &dsl("German", "German", &all.concat())).ready();
    let group = |b: &Book, w: &str, kind: &str| b.of(w).split("; ").find(|g| g.starts_with(&format!("{kind}: "))).unwrap_or("").to_string();
    assert!(group(&b, "befinden", "family").contains("Befund"), "{}", b.of("befinden"));
    assert!(!group(&b, "abbinden", "family").contains("Abbund"), "{}", b.of("abbinden"));

    let b = Book::new("paul.dsl", &dsl("German", "German", &[
        one("leben", "existieren [ref]S132[/ref] [ref]Z8000[/ref] [ref]weben[/ref] [ref]INDEX | HELP[/ref] [ref]PAUL_0973[/ref] [ref]Tuch_2[/ref]"),
        one("weben", "ein Tuch machen"),
        one("Infinitiv, substantivierter", "[ref]leben[/ref]"),
        one("S001", "Anfang"), one("S132", "Medizin"), one("Z8000", "ein Prozessor"),
        one("INDEX | HELP", "Hilfe"), one("PAUL_0973", "Vorwort"), one("Tuch_2", "ein Stoff"),
    ].concat())).ready();
    let leben = b.of("leben");
    assert!(!leben.contains("Infinitiv") && !leben.contains("S132"), "{leben}");
    assert!(!leben.contains("INDEX") && !leben.contains("PAUL") && leben.contains("Tuch"), "{leben}");
    assert!(leben.contains("Z8000") && leben.contains("weben"), "{leben}");
    // Who reads such a page has what it leads to.
    assert!(b.of("Infinitiv, substantivierter").contains("leben"), "{}", b.of("Infinitiv, substantivierter"));
}

/// The lists of dictd leave out hyphens, and several of their words may have one article.
#[test]
fn headwords_of_dictd() {
    let b = dictd(&[
        (&["ash"], "ash /æʃ/ n\n  зола\n"),
        (&["ashbin"], "ash-bin /ˈæʃbɪn/ n\n  пепельница\n"),
        (&["ashtray"], "ash-tray /ˈæʃtreɪ/ n\n  пепельница\n"),
        (&["tray"], "tray /treɪ/ n\n  поднос\n"),
    ]);
    assert_eq!(b.of("ashtray"), "same: [пепельница] ashbin");

    // What stands between slashes is much longer than the words.
    let said = "/(en)tʃaɪniːz(ja)letə (en)tʃaɪniːz(ja)letə (en)tʃaɪniːz(ja)letə (en)tʃaɪniːz(ja)letə/";
    let words = "後口 あとくち aftertaste,後味 あとあじ aftertaste,水 みず water,火 ひ fire,山 やま mountain,川 かわ river,空 そら sky,木 き tree,石 いし stone,花 はな flower,鳥 とり bird,魚 さかな fish";
    let words: Vec<Vec<&str>> = words.split(',').map(|w| w.split(' ').collect()).collect();
    let texts: Vec<String> = words.iter().map(|w| format!("{} {said}, {} /ato/ (noun)\n1. {}\n", w[0], w[1], w[2])).collect();
    let b = dictd(&words.iter().zip(&texts).map(|(w, text)| (&w[..2], text.as_str())).collect::<Vec<_>>());
    assert_eq!(b.of("後口"), "same: [aftertaste] 後味; card: あとくち");
    assert_eq!(b.of("あとくち"), "same: [aftertaste] 後味; card: 後口");
}

/// Words that only a number tells from each other, and a word that leads to all of them.
#[test]
fn words_with_numbers() {
    let of = |word: &str, html: &str, forms: Vec<&'static str>| (word.to_string(), html.to_string(), forms);
    let words = [
        of("bank 1", "<i>n.</i> a place where money is kept<p><b>Synonyms:</b> depot</p>", vec!["bank"]),
        of("bank 2", "<i>n.</i> the land along a river<p><b>Synonyms:</b> shore 1</p>", vec!["bank"]),
        of("bank holiday", "<i>n.</i> a day when banks are closed", vec![]),
        of("depot", "<i>n.</i> a place where things are kept", vec![]),
        of("coast", "<i>n.</i> the land along a sea<p><b>Synonyms:</b> bank, march</p>", vec![]),
        of("march", "<i>v.</i> to walk as soldiers do", vec![]),
        of("march 17", "<i>n.</i> a day of spring", vec![]),
        of("march past", "<i>n.</i> a parade", vec![]),
        of("shore 1", "<i>n.</i> the land along a sea", vec!["shore"]),
        of("shore 2", "<i>v.</i> to hold up with a beam", vec!["shore"]),
    ];
    let book = stardict("Little en-en", &words).ready();
    assert_eq!(book.of("bank"), "card: bank 1, bank 2; syn: depot, shore, coast; phrase: bank holiday");
    assert_eq!(book.of("bank 1"), "syn: depot, coast; phrase: bank holiday");
    assert_eq!(book.of("bank 2"), "syn: shore, coast; phrase: bank holiday");
    assert_eq!(book.of("shore 1"), "syn: bank");
    assert_eq!(book.of("coast"), "syn: bank, march");
    // A day of March is not that verb.
    assert_eq!(book.of("march 17"), "");
}

#[test]
fn several_dictionaries_as_one() {
    let files = Mem::default();
    let text = |body: &str| dsl("English", "English", body);
    files.put("one.dsl", text("happy\n\t[p]Syn.[/p] <<glad>>, <<cheerful>>\nglad\n\tpleased\ncheerful\n\tmerry\nPolish\n\tof Poland\npolish\n\tto rub\n").as_bytes()).unwrap();
    files.put("two.dsl", text("Happy\n\t[p]Syn.[/p] <<Merry>>, <<Glad>>\nGlad\n\tpleased\nMerry\n\tcheerful\nZebra\n\tan animal\n").as_bytes()).unwrap();
    let engine = Engine::new(Arc::new(files), Arc::new(Mem::default()));
    let call = |method: &str, args: Value| engine.call(method, &args).unwrap();
    let ids: Vec<Value> = call("refresh", Value::Null).as_array().unwrap().iter().map(|d| d["id"].clone()).collect();
    ids.iter().for_each(|id| assert_eq!(call("index", json!({ "id": id }))["state"], "ready"));
    let of = json!([{ "id": ids[0], "word": "happy" }, { "id": ids[1], "word": "Happy" }, { "id": "gone", "word": "happy" }]);
    let syn = |r: &Value| r["groups"].as_array().unwrap().iter().find(|g| g["kind"] == "syn").unwrap()["parts"][0]["words"].clone();
    let r = call("related_all", json!({ "of": of }));
    // Both name "glad": it comes first, and once.
    assert_eq!((syn(&r), &r["left"], &r["word"]), (json!(["glad", "cheerful", "Merry"]), &json!(2), &json!("happy")));
    for id in &ids {
        while call("relate", json!({ "id": id }))["stage"] != "ready" {}
    }
    // What was opened before the files were there is not asked again.
    assert_eq!(call("related_all", json!({ "of": of }))["left"], 0);

    let leaf = |args: Value| {
        let mut args = args;
        args["ids"] = json!(ids);
        call("leaf", args)
    };
    let all = leaf(json!({ "from": 0, "limit": 50 }));
    assert_eq!(all, json!({ "words": [[0, "cheerful"], [1, "glad"], [3, "happy"], [5, "Merry"], [6, "polish"], [7, "Polish"], [8, "Zebra"]], "next": null, "at": null, "found": false, "count": 9 }));
    // Piece by piece it is the same list, in both directions and from any number.
    let rows = |r: &Value| r["words"].as_array().unwrap().clone();
    for limit in 1..5 {
        let (mut down, mut next) = (vec![], json!(0));
        while !next.is_null() {
            let r = leaf(json!({ "from": next, "limit": limit }));
            down.extend(rows(&r));
            next = r["next"].clone();
        }
        assert_eq!(json!(down), all["words"]);
        let mut up = rows(&leaf(json!({ "from": 8, "limit": limit })));
        while up[0][0] != 0 {
            let mut r = rows(&leaf(json!({ "to": up[0][0], "limit": limit })));
            r.extend(up);
            up = r;
        }
        assert_eq!(json!(up), all["words"]);
    }
    let r = leaf(json!({ "word": "polish", "limit": 4 }));
    assert_eq!((&r["at"], &r["found"], rows(&r).len()), (&json!(6), &json!(true), 4));
    let r = leaf(json!({ "word": "dog", "limit": 4 }));
    assert_eq!((&r["at"], &r["found"]), (&json!(1), &json!(false)));
    assert_eq!(leaf(json!({ "word": "zoo", "limit": 4 }))["at"], 8);
    for n in 0..9 {
        assert!(rows(&leaf(json!({ "middle": n, "limit": 2 }))).iter().any(|w| w[0].as_u64().unwrap() <= n && w[0].as_u64().unwrap() + 2 > n), "{n}");
    }
}

#[test]
fn stress_makes_no_other_word() {
    let files = Mem::default();
    let text = |body: &str| dsl("Russian", "Russian", body);
    files.put("one.dsl", text("вода\n\t[p]син.[/p] <<влага>>\nвлага\n\tвода\nещё\n\tснова\n").as_bytes()).unwrap();
    files.put("two.dsl", text("вода\u{301}\n\t[p]син.[/p] <<вла\u{301}га>>\nвла\u{301}га\n\tвода\nеще\n\tснова\n").as_bytes()).unwrap();
    let engine = Engine::new(Arc::new(files), Arc::new(Mem::default()));
    let call = |method: &str, args: Value| engine.call(method, &args).unwrap();
    let ids: Vec<Value> = call("refresh", Value::Null).as_array().unwrap().iter().map(|d| d["id"].clone()).collect();
    ids.iter().for_each(|id| assert_eq!(call("index", json!({ "id": id }))["state"], "ready"));
    let list = call("leaf", json!({ "ids": ids, "word": "вода", "limit": 9 }));
    assert_eq!(list["words"].as_array().unwrap().len(), 3, "{list}");
    let r = call("related_all", json!({ "of": [{ "id": ids[0], "word": "вода" }, { "id": ids[1], "word": "вода" }] }));
    let syn = r["groups"].as_array().unwrap().iter().find(|g| g["kind"] == "syn").unwrap();
    assert_eq!(syn["parts"][0]["words"].as_array().unwrap().len(), 1, "{r}");
}

#[test]
fn forms_that_only_lists_of_forms_have() {
    // "Bald", "band" and so on up to "wust".
    let stems: Vec<String> = "bdfghklmnprsw".chars().flat_map(|a| "aeiou".chars().flat_map(move |b| ["ld", "nd", "rk", "st"].map(|c| format!("{a}{b}{c}")))).collect();
    let list = |endings: &[&str]| dsl("German", "German", &stems.iter().flat_map(|s| endings.iter().map(move |e| format!("{s}{e}\n\t{s}{e}\n"))).collect::<String>());
    let files = Mem::default();
    files.put("one.dsl", list(&["en", "ung"]).as_bytes()).unwrap();
    files.put("two.dsl", list(&["en", "ung", "bar"]).as_bytes()).unwrap();
    // This one lacks a derived word, and below a list with forms lacks one of them.
    files.put("three.dsl", list(&["en", "ung"]).replace("wendung\n\twendung\n", "").as_bytes()).unwrap();
    files.put("forms.dsl", list(&["en", "est", "et", "end", "endem", "ung"]).as_bytes()).unwrap();
    files.put("more.dsl", list(&["en", "est", "et", "end", "endem", "ung"]).replace("wendest\n\twendest\n", "").as_bytes()).unwrap();
    let engine = Engine::new(Arc::new(files), Arc::new(Mem::default()));
    let call = |method: &str, args: Value| engine.call(method, &args).unwrap();
    let dicts = call("refresh", Value::Null);
    let family = |names: &[&str]| {
        let of: Vec<Value> = dicts.as_array().unwrap().iter().filter(|d| names.iter().any(|n| d["path"].as_str().unwrap().contains(n))).map(|d| json!({ "id": d["id"], "word": "wenden" })).collect();
        assert_eq!(of.len(), names.len());
        for d in &of {
            call("index", json!({ "id": d["id"] }));
            while call("relate", json!({ "id": d["id"] }))["stage"] != "ready" {}
        }
        let r = call("related_all", json!({ "of": of }));
        let group = r["groups"].as_array().unwrap().iter().find(|g| g["kind"] == "family").cloned().unwrap_or_default();
        let mut words: Vec<String> = group["parts"].as_array().into_iter().flatten().flat_map(|p| p["words"].as_array().unwrap()).map(|w| w.as_str().unwrap().to_string()).collect();
        words.sort();
        words.join(" ")
    };
    assert_eq!(family(&["one", "two", "three", "forms", "more"]), "wendbar wendung");
    // Nothing to compare with.
    assert_eq!(family(&["forms", "more"]), "wendend wendendem wendest wendet wendung");
}

#[test]
fn cards() {
    let card = |b: &Book, word: &str| {
        let c = b.engine.call("card", &json!({ "word": word })).unwrap();
        (c["sound"].as_str().unwrap().to_string(), c["text"].as_str().unwrap().to_string(), c["whole"].as_bool().unwrap())
    };
    let some = |sound: &str, text: &str, whole| (sound.to_string(), text.to_string(), whole);
    let b = Book::new("a.dsl", &dsl("English", "Russian", "happy\n\t[ˈhæpɪ]\n\t1) счастливый, довольный\n\t[ex]happy man — счастливец[/ex]\n\t2) удачный\n"));
    assert_eq!(card(&b, "happy"), some("ˈhæpɪ", "счастливый, довольный, удачный", true));
    assert_eq!(card(&b, "sad"), some("", "", false));
    // Definitions are no translations.
    let b = Book::new("a.dsl", &dsl("English", "English", "happy\n\tglad, merry\n"));
    assert_eq!(card(&b, "happy"), some("", "glad, merry", false));
    // Nor is a menu a definition.
    let b = Book::new("a.dsl", &dsl("English", "English", "retrieve\n\tContents\n\tverb (1)\n\tmore… (1)\n\t[p]verb[/p]\n\tto find and bring back something\n\t[ex]We taught our dog to retrieve a ball.[/ex]\n"));
    assert_eq!(card(&b, "retrieve"), some("", "to find and bring back something", false));
    let strict = b.engine.call("card", &json!({ "word": "retrieve", "strict": true })).unwrap();
    assert_eq!(strict["text"], "to find and bring back something");
}

/// All dictionaries together: the webs are made in steps after everything else, only once, and what they add can be opened.
#[test]
fn one_web_of_all_dictionaries() {
    let roots: Vec<String> = "bl br fl gr kl kr pf schl schn schr st str tr w z".split(' ').flat_map(|a| ["acht", "eld", "ing", "ock", "und", "ehr"].map(|b| format!("{a}{b}"))).collect();
    let book = |n: usize, more: &str| {
        let mut all = String::new();
        for (i, root) in roots.iter().enumerate() {
            for (j, start) in ["", "be", "ver", "aus"].iter().enumerate() {
                all += &format!("{start}{root}en\n\t[m1]1) [trn]meaning{i}x{j}[/trn][/m]\n\t[m1]2) [trn]other{i}[/trn][/m]\n");
            }
            all += &format!("{root}ung\n\t[m1][trn]other{i}[/trn], [trn]thing{i}n{n}[/trn][/m]\n");
        }
        dsl("German", "English", &(all + more))
    };
    let files = Mem::default();
    files.put("a.dsl", book(0, "").as_bytes()).unwrap();
    files.put("b.dsl", book(1, "blachter\n\t[m1][trn]other0[/trn][/m]\n").as_bytes()).unwrap();
    let (files, store) = (Arc::new(files), Arc::new(Mem::default()));
    let engine = Engine::new(files.clone(), store.clone());
    let call = |engine: &Engine, method: &str, args: Value| engine.call(method, &args).unwrap();
    let ids: Vec<Value> = call(&engine, "refresh", Value::Null).as_array().unwrap().iter().map(|d| d["id"].clone()).collect();
    // Nothing is there to make one of.
    assert_eq!(call(&engine, "weave", json!({}))["stage"], "ready");
    for id in &ids {
        call(&engine, "index", json!({ "id": id }));
        while call(&engine, "relate", json!({ "id": id }))["stage"] != "ready" {}
    }
    let ask = |engine: &Engine, web: bool| call(engine, "related_all", json!({ "of": ids.iter().map(|id| json!({ "id": id, "word": "blachten" })).collect::<Vec<_>>(), "web": web }));
    // Without webs the list is what it was.
    let before = ask(&engine, false);
    assert_eq!(ask(&engine, true), before);
    let weave = |engine: &Engine| {
        let (mut steps, mut last) = (0, 0.0);
        loop {
            let step = call(engine, "weave", json!({}));
            if step["stage"] == "ready" {
                return steps;
            }
            assert_eq!(step["stage"], "web", "{step}");
            assert!(step["done"].as_f64().unwrap() >= last, "{step}");
            (steps, last) = (steps + 1, step["done"].as_f64().unwrap());
        }
    };
    assert!(weave(&engine) > 3);
    assert!(store.get("web-de.web").is_some());
    assert_eq!(weave(&engine), 0);
    assert_eq!(ask(&engine, false), before);
    let all = ask(&engine, true);
    let words = |all: &Value| all["groups"].as_array().unwrap().iter().flat_map(|g| g["parts"].as_array().unwrap()).flat_map(|p| p["words"].as_array().unwrap()).map(|w| w.as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert!(words(&all).iter().any(|w| w == "beblachten"), "{all}");
    for w in words(&all) {
        assert!(!call(&engine, "lookup", json!({ "word": w }))["dicts"].as_array().unwrap().is_empty(), "{w}");
    }
    // The reader knows better: what he has parted is in no list of the two, also after a start, and a backup has it.
    let judge = |engine: &Engine, other: &str, akin: Value| call(engine, "related_judge", json!({ "lang": "de", "word": "blachten", "other": other, "akin": akin }));
    let of = |word: &str| json!(ids.iter().map(|id| json!({ "id": id, "word": word })).collect::<Vec<_>>());
    judge(&engine, "beblachten", json!(false));
    let kept = call(&engine, "settings", Value::Null);
    assert_eq!(kept["akin"], json!([{ "lang": "de", "one": "blachten", "other": "beblachten", "akin": false }]));
    let engine = Engine::new(files.clone(), store.clone());
    call(&engine, "refresh", Value::Null);
    let parted = ask(&engine, true);
    assert_eq!((words(&parted).contains(&"beblachten".to_string()), &parted["langs"][0]["apart"]), (false, &json!(["beblachten"])), "{parted}");
    let why = call(&engine, "related_why", json!({ "of": of("blachten"), "words": ["beblachten", "verblachten"] }));
    assert_eq!([&why["beblachten"]["own"], &why["beblachten"]["likely"], &why["verblachten"]["own"]], [&json!(false), &json!(0.0), &Value::Null], "{why}");
    let other = call(&engine, "related_all", json!({ "of": of("beblachten"), "web": true }));
    assert_eq!((words(&other).contains(&"blachten".to_string()), &other["langs"][0]["apart"]), (false, &json!(["blachten"])), "{other}");
    // What he joins stands in the list with its whole family.
    judge(&engine, "grockten", json!(true));
    judge(&engine, "strocken", json!(true));
    let joined = ask(&engine, true);
    assert!(["strocken", "verstrocken"].iter().all(|w| words(&joined).contains(&w.to_string())) && joined["langs"][0]["akin"] == json!(["grockten", "strocken"]), "{joined}");
    // Taken back, all is as it was.
    ["beblachten", "grockten", "strocken"].iter().for_each(|w| _ = judge(&engine, w, Value::Null));
    assert_eq!((ask(&engine, true), &call(&engine, "settings", Value::Null)["akin"]), (all.clone(), &Value::Null));
    call(&engine, "restore", kept);
    assert_eq!(ask(&engine, true), parted);
    judge(&engine, "beblachten", Value::Null);
    assert!(engine.call("related_judge", &json!({ "lang": "de", "word": "blachten", "other": "blachten", "akin": true })).is_err());
    // They are there after a start, and a dictionary that is turned off or on again needs no others.
    let engine = Engine::new(files.clone(), store.clone());
    call(&engine, "refresh", Value::Null);
    assert_eq!(ask(&engine, true), all);
    for off in [vec![ids[1].clone()], vec![]] {
        call(&engine, "arrange", json!({ "order": ids, "off": off }));
        assert_eq!(weave(&engine), 0);
    }
    // Deleted, they are made anew, and the dictionaries stay prepared.
    call(&engine, "clear", json!({ "kind": "web" }));
    assert!(store.get("web-de.web").is_none() && ids.iter().all(|id| call(&engine, "relate", json!({ "id": id }))["stage"] == "ready"));
    assert_eq!(ask(&engine, true), before);
    assert!(weave(&engine) > 3);
    assert_eq!(ask(&engine, true), all);
    // A new one does.
    files.put("c.dsl", book(2, "").as_bytes()).unwrap();
    let id = call(&engine, "refresh", Value::Null).as_array().unwrap().iter().map(|d| d["id"].clone()).find(|id| !ids.contains(id)).unwrap();
    call(&engine, "index", json!({ "id": id }));
    while call(&engine, "relate", json!({ "id": id }))["stage"] != "ready" {}
    assert!(weave(&engine) > 3);
    // Whoever is stopped at the same place each time is left out some day.
    files.put("d.dsl", book(3, "").as_bytes()).unwrap();
    let mut left = 0;
    loop {
        let engine = Engine::new(files.clone(), store.clone());
        let id = call(&engine, "refresh", Value::Null).as_array().unwrap().iter().find(|d| d["path"] == "d.dsl").unwrap()["id"].clone();
        call(&engine, "index", json!({ "id": id }));
        while call(&engine, "relate", json!({ "id": id }))["stage"] != "ready" {}
        if call(&engine, "weave", json!({}))["lang"].is_null() {
            break;
        }
        left += 1;
        assert!(left < 9);
    }
    assert_eq!(left, 5);
}

/// A phone that tells how much memory it has left. With none told there is as much as anybody wants.
struct Phone(Mem, AtomicU64);
impl Store for Phone {
    fn get(&self, name: &str) -> Option<Source> {
        self.0.get(name)
    }
    fn put(&self, name: &str, data: &[u8]) -> Result<()> {
        self.0.put(name, data)
    }
    fn remove(&self, name: &str) {
        self.0.remove(name)
    }
    fn names(&self) -> Vec<String> {
        self.0.names()
    }
    fn free(&self) -> Option<u64> {
        Some(self.1.load(Relaxed)).filter(|n| *n > 0)
    }
    fn scratch(&self) -> std::io::Result<Arc<dyn dict_core::Scratch>> {
        Ok(Arc::new(tempfile::tempfile()?))
    }
}
/// Many roots with four beginnings and an ending, each word with a meaning of its own and one that the root has.
fn made_up(from: &str, starts: [&str; 4], ending: &str) -> String {
    let roots = "bl br d f fl g gr h k kl kr l m n p pf r s schl schn schr st str t tr w z".split(' ').flat_map(|a| "acht eld ing ock und ehr irb olf ust att".split(' ').map(move |b| format!("{a}{b}")));
    let words = roots.enumerate().flat_map(|(i, root)| starts.iter().enumerate().map(|(j, start)| format!("{start}{root}{ending}\n\t[m1]1) [trn]meaning{i}x{j}[/trn][/m]\n\t[m1]2) [trn]other{i}[/trn][/m]\n")).collect::<Vec<_>>());
    dsl(from, "English", &words.collect::<String>())
}
fn prepared(engine: &Engine) -> Vec<Value> {
    let ids: Vec<Value> = engine.call("refresh", &Value::Null).unwrap().as_array().unwrap().iter().map(|d| d["id"].clone()).collect();
    for id in &ids {
        engine.call("index", &json!({ "id": id })).unwrap();
        while engine.call("relate", &json!({ "id": id })).unwrap()["stage"] != "ready" {}
    }
    ids
}
fn all_of(engine: &Engine) -> Vec<Value> {
    engine.call("refresh", &Value::Null).unwrap().as_array().unwrap().clone()
}
fn woven(engine: &Engine) -> Value {
    loop {
        let step = engine.call("weave", &json!({})).unwrap();
        if step["stage"] != "web" {
            return step;
        }
    }
}

/// How the roots of a language change, as its dictionaries write them.
#[test]
fn changes_of_the_roots() {
    let roots: Vec<[String; 2]> = "bl br f fl gr kl kn kr m p pf s schl schn schr st str tr w z".split(' ').flat_map(|a| ["ck", "ld", "ng", "rt"].map(|b| [a.to_string(), b.to_string()])).collect();
    let book = |n: usize| {
        let mut all = String::new();
        for (i, [a, b]) in roots.iter().enumerate() {
            for (j, word) in [format!("{a}a{b}en"), format!("ver{a}a{b}en"), format!("{}ä{b}er", a[..1].to_uppercase() + &a[1..]), format!("{a}a{b}ung")].iter().enumerate() {
                all += &format!("{word}\n\t[m1]1) [trn]meaning{i}x{j}[/trn][/m]\n\t[m1]2) [trn]other{i}[/trn], [trn]thing{i}[/trn], [trn]n{n}x{i}[/trn][/m]\n");
            }
        }
        dsl("German", "English", &all)
    };
    let files = Mem::default();
    (0..3).for_each(|n| files.put(&format!("{n}.dsl"), book(n).as_bytes()).unwrap());
    let engine = Engine::new(Arc::new(files), Arc::new(Mem::default()));
    let ids = prepared(&engine);
    let grades = |args: Value| engine.call("related_grades", &args).unwrap();
    assert_eq!(grades(json!({ "lang": "de" })), json!([]));
    woven(&engine);
    let all = grades(json!({ "lang": "de" }));
    let of = |all: &Value| all.as_array().unwrap().iter().map(|c| (c["vowels"] == true, c["turn"][0].as_str().unwrap().to_string() + "~" + c["turn"][1].as_str().unwrap(), c["roots"].as_u64().unwrap())).collect::<Vec<_>>();
    assert_eq!(of(&all), [(true, "a~ä".to_string(), 80)]);
    let pairs: Vec<[&str; 2]> = all[0]["pairs"].as_array().unwrap().iter().map(|p| [0, 1].map(|i| p[i].as_str().unwrap())).collect();
    assert!(pairs.len() == 80 && pairs.iter().all(|[a, b]| a.contains('a') && b.starts_with(char::is_uppercase) && b.contains('ä')), "{pairs:?}");
    // As one dictionary writes them, and nothing out of those that are not asked.
    assert_eq!(grades(json!({ "lang": "de", "dicts": [ids[0]] })), all);
    assert_eq!(grades(json!({ "lang": "de", "dicts": ["none"] })), json!([]));
    assert_eq!(grades(json!({ "lang": "fr" })), json!([]));
    assert!(all[0]["sure"].as_u64().is_some_and(|n| n <= 80), "{}", all[0]["sure"]);
    // What the reader has parted shows nothing.
    engine.call("related_judge", &json!({ "lang": "de", "word": pairs[0][1], "other": pairs[0][0], "akin": false })).unwrap();
    assert_eq!(of(&grades(json!({ "lang": "de" })))[0].2, 79);
}

/// What answers to what in words of one origin of two languages, as dictionaries between them have it, or such as lead from both to a third one.
#[test]
fn letters_that_answer_to_each_other() {
    let same = "b bl br d dr f fl fr g gl gr h j k kl kn kr l m n r s sl st str w".split(' ').map(|a| [a, a]);
    let ends = "acht aght eld ield ing inge ock ocke und ound erm erme irb irve olf olve ust oust att atte".split(' ').collect::<Vec<_>>();
    let words: Vec<[String; 2]> = [["z", "t"], ["pf", "p"]].into_iter().chain(same).flat_map(|two| ends.chunks(2).map(move |end| [0, 1].map(|s| two[s].to_string() + end[s])).collect::<Vec<_>>()).collect();
    // Each of two dictionaries has every word and one that is made of it.
    let book = |n: usize, langs: [&str; 2], s: usize, by: &dyn Fn(usize) -> String| {
        let all = words.iter().enumerate().map(|(i, two)| format!("{0}\n\t[m1]{1}[/m]\n\t[m1]{1}{2}[/m]\n{0}lich\n\t[m1]{1}ly[/m]\n\t[m1]{1}[/m]\n", two[s], by(i), ["ing", "er", "ness", "or"][n])).collect::<String>();
        dsl(langs[0], langs[1], &all)
    };
    let [direct, third] = [0, 1].map(|_| Mem::default());
    for n in 0..2 {
        direct.put(&format!("de{n}.dsl"), book(n, ["German", "English"], 0, &|i| words[i][1].clone()).as_bytes()).unwrap();
        direct.put(&format!("en{n}.dsl"), book(n + 2, ["English", "German"], 1, &|i| words[i][0].clone()).as_bytes()).unwrap();
        // "llave" and "chiave" are both "ключ".
        let russian = |i: usize| "кртлсмнвзд".chars().nth(i % 10).unwrap().to_string() + ["ало", "ена", "иво", "оша"][i / 10 % 4] + ["м", "т", "р", "ск", "ж", "нь", "ль"][i / 40];
        third.put(&format!("de{n}.dsl"), book(n, ["German", "Russian"], 0, &russian).as_bytes()).unwrap();
        third.put(&format!("en{n}.dsl"), book(n + 2, ["English", "Russian"], 1, &russian).as_bytes()).unwrap();
    }
    for files in [direct, third] {
        let engine = Engine::new(Arc::new(files), Arc::new(Mem::default()));
        prepared(&engine);
        let sounds = |args: Value| engine.call("related_sounds", &args).unwrap();
        assert_eq!(sounds(json!({ "lang": "de", "other": "en" })), json!([]));
        woven(&engine);
        assert_eq!(engine.call("sound_langs", &json!({ "lang": "de" })).unwrap(), json!(["en"]));
        let all = sounds(json!({ "lang": "de", "other": "en" }));
        // What is before the vowel, if most of the ten roots show it.
        let before = |all: &Value| all.as_array().unwrap().iter().filter(|a| a["place"] == 0 && a["roots"].as_u64().unwrap() > 6).map(|a| format!("{}~{}", a["two"][0].as_str().unwrap(), a["two"][1].as_str().unwrap())).collect::<BTreeSet<_>>();
        assert_eq!(before(&all), ["pf~p", "z~t"].map(String::from).into());
        let z = all.as_array().unwrap().iter().find(|a| a["two"][0] == "z").unwrap();
        // A root counts once: "zing ~ tinge" or what is made of them.
        let starts = |p: &Value, a: &str, b: &str| p[0].as_str().unwrap().starts_with(a) && p[1].as_str().unwrap().starts_with(b);
        assert_eq!(z["pairs"].as_array().unwrap().iter().filter(|p| starts(p, "zing", "ting")).count(), 1, "{z}");
        assert!(z["sure"].as_u64() <= z["roots"].as_u64() && z["of"] == z["roots"] && z["usual"] == false, "{z}");
        // The other way round it is the same.
        assert_eq!(before(&sounds(json!({ "lang": "en", "other": "de" }))), ["p~pf", "t~z"].map(String::from).into());
        // Nothing out of dictionaries that are not asked, and nothing of a language without a web.
        assert_eq!(sounds(json!({ "lang": "de", "other": "en", "dicts": ["none"] })), json!([]));
        assert_eq!(sounds(json!({ "lang": "de", "other": "fr" })), json!([]));
        assert_eq!(engine.call("sound_langs", &json!({ "lang": "de", "dicts": ["none"] })).unwrap(), json!([]));
    }
}

/// A language that there is too little memory for keeps no other one from its web, and gets its own as soon as there is more.
#[test]
fn webs_within_the_memory() {
    let files = Mem::default();
    for name in ["a.dsl", "b.dsl"] {
        files.put(name, made_up("German", ["", "be", "ver", "aus"], "en").as_bytes()).unwrap();
        // These words are few.
        let latin = made_up("Latin", ["", "re", "con", "de"], "are");
        let [head, body] = [0, 1].map(|i| latin.split("\n\n").nth(i).unwrap());
        let some: String = body.split_inclusive("[/m]\n").take(800).collect();
        files.put(&name.replace('.', "-la."), format!("{head}\n\n{some}").as_bytes()).unwrap();
    }
    let store = Arc::new(Phone(Mem::default(), AtomicU64::new(0)));
    let engine = Engine::new(Arc::new(files), store.clone());
    prepared(&engine);
    let webs = || ["de", "la"].map(|l| store.get(&format!("web-{l}.web")).is_some());
    let rest = 400 << 20;
    store.1.store(rest, Relaxed);
    assert_eq!((&woven(&engine)["stage"], webs()), (&json!("later"), [false; 2]));
    // What each web takes comes to this.
    let rest = rest + (30 << 20);
    store.1.store(rest + (600 << 10), Relaxed);
    let some = woven(&engine);
    assert_eq!((&some["stage"], &some["short"], webs()), (&json!("ready"), &json!(["de"]), [false, true]));
    // As long as there is no more it is not even tried.
    assert_eq!(engine.call("weave", &json!({})).unwrap(), some);
    store.1.store(rest + (9 << 20), Relaxed);
    let all = woven(&engine);
    assert_eq!((&all["stage"], &all["short"], webs()), (&json!("ready"), &json!([]), [true; 2]));
}

/// Whenever memory gets short, the webs are made in the end. A dictionary that was just being read for origins is left out then.
#[test]
fn origins_within_the_memory() {
    let files = Mem::default();
    let german = made_up("German", ["", "be", "ver", "aus"], "en");
    files.put("a.dsl", german.as_bytes()).unwrap();
    files.put("own.dsl", german.replace("\"English\"", "\"German\"").replace("[trn]other", "[trn]ein Wort [aus Gor").replace("[/trn]", "um][/trn]").as_bytes()).unwrap();
    let files = Arc::new(files);
    let first = Arc::new(Phone(Mem::default(), AtomicU64::new(0)));
    prepared(&Engine::new(files.clone(), first.clone()));
    let all = 1 << 30;
    let mut without = vec![];
    for short in 0.. {
        let store = Arc::new(Phone(Mem(Mutex::new(first.0.0.lock().unwrap().clone())), AtomicU64::new(all)));
        let engine = Engine::new(files.clone(), store.clone());
        engine.call("refresh", &Value::Null).unwrap();
        let step = || engine.call("weave", &json!({})).unwrap()["stage"].as_str().unwrap().to_string();
        let over = (0..short).any(|_| step() == "ready");
        store.1.store(400 << 20, Relaxed);
        let told = step();
        store.1.store(all, Relaxed);
        // A language that was given up in the middle gets its web the next time.
        (0..2).for_each(|_| assert_eq!(woven(&engine)["stage"], "ready"));
        assert!(store.get("web-de.web").is_some(), "{short}: {told}");
        if !store.names().iter().any(|n| n.ends_with(".from") && store.get(n).unwrap().len() > 1000) {
            without.push(told);
        }
        if over {
            break;
        }
    }
    assert_eq!(without, ["web"]);
}

/// "House" and "hose" are in German dictionaries too, but whoever writes them small means the English ones.
#[test]
fn words_are_compared_in_the_language_they_are_written_in() {
    let roots: Vec<String> = "bl br fl gr kl kr pf schl schn schr st str tr w z".split(' ').flat_map(|a| ["acht", "eld", "ing", "ock", "und", "ehr"].map(|b| format!("{a}{b}"))).collect();
    let book = |from: &str, to: &str, words: [&str; 2], ends: [&str; 4]| {
        let all = roots.iter().enumerate().flat_map(|(i, r)| ends.map(|e| format!("{r}{e}\n\t[m1]1) [trn]other{i}[/trn][/m]\n\t[m1]2) [trn]thing{i}{e}[/trn][/m]\n")));
        dsl(from, to, &(all.collect::<String>() + &words.map(|w| format!("{w}\n\t[m1][trn]what {w} is[/trn][/m]\n")).concat()))
    };
    let files = Mem::default();
    files.put("a.dsl", book("English", "French", ["house", "hose"], ["er", "ing", "s", "ed"]).as_bytes()).unwrap();
    ["b.dsl", "c.dsl"].iter().for_each(|f| files.put(f, book("German", "French", ["House", "Hose"], ["en", "ung", "er", "te"]).as_bytes()).unwrap());
    let engine = Engine::new(Arc::new(files), Arc::new(Mem::default()));
    prepared(&engine);
    while engine.call("weave", &json!({})).unwrap()["stage"] != "ready" {}
    // Each dictionary's own way to write it, as the interface asks.
    let of = |word: &str| -> Vec<Value> {
        let found = engine.call("lookup", &json!({ "word": word })).unwrap();
        found["dicts"].as_array().unwrap().iter().map(|d| json!({ "id": d["id"], "word": d.get("names").unwrap_or(&d["words"])[0] })).collect()
    };
    let lang = |typed: &str| engine.call("related_two", &json!({ "of": of("house"), "with": of(typed), "typed": typed })).unwrap()["lang"].clone();
    assert_eq!([lang("hose"), lang("Hose")], ["en", "de"]);
}

/// The words of two languages, where each has one of the other for its only translation, and one meaning in common with others of its root.
fn two_languages() -> [String; 2] {
    let roots: Vec<String> = "bl br d f fl g gr k kl kr l m n p pl r s str t tr v".split(' ').flat_map(|a| "ac end ig ol um ast erc in".split(' ').map(move |b| format!("{a}{b}"))).collect();
    let all: Vec<[String; 2]> = roots.iter().flat_map(|r| ["", "re", "con", "des"].map(|s| [format!("{s}{r}ar"), format!("{s}{r}are")])).collect();
    [("Spanish", "Italian", 0), ("Italian", "Spanish", 1)].map(|(from, to, own)| {
        let words = all.iter().enumerate().map(|(i, w)| format!("{}\n\t[m1]1) [trn]{}[/trn][/m]\n\t[m1]2) [trn]of the root {}[/trn][/m]\n", w[own], w[1 - own], i / 4));
        dsl(from, to, &words.collect::<String>())
    })
}

/// When all webs are there each is laid beside the others, once. What single articles say is read for that if an older version has left it out.
#[test]
fn webs_beside_each_other() {
    let files = Arc::new(Mem::default());
    ["es.dsl", "it.dsl"].iter().zip(two_languages()).for_each(|(name, text)| files.put(name, text.as_bytes()).unwrap());
    let store = Arc::new(Phone(Mem::default(), AtomicU64::new(0)));
    let engine = Engine::new(files.clone(), store.clone());
    prepared(&engine);
    let read = |name: &str| {
        let file = store.get(name).unwrap();
        let mut all = vec![0; file.len() as usize];
        file.read_at(0, &mut all).unwrap();
        all
    };
    let named = |end: &str| store.names().into_iter().filter(|n| n.ends_with(end)).collect::<BTreeSet<_>>();
    let webs = ["web-es.web", "web-it.web"];
    // One bit in the head says that others were asked, and the next one that the best known words have settled the rest.
    let asked = || webs.map(|w| read(w)[8 + 4 * 12] & 6);
    let lone: Vec<(String, Vec<u8>)> = named(".lone").into_iter().map(|n| (n.clone(), read(&n))).collect();
    assert_eq!(lone.len(), 2);
    lone.iter().for_each(|(name, _)| store.remove(name));
    // Until the webs are made there is memory, and then there is not.
    let rest = 400 << 20;
    store.1.store(rest + (99 << 20), Relaxed);
    let notes = || serde_json::from_slice::<Value>(&read("webs.json")).unwrap();
    let mut last = 0.0;
    while named(".web").len() < 2 || notes()["at"][0] != "all webs" {
        let step = engine.call("weave", &json!({})).unwrap();
        assert!(step["stage"] == "web" && step["done"].as_f64().unwrap() >= last, "{step} after {last}");
        last = step["done"].as_f64().unwrap();
    }
    store.1.store(rest, Relaxed);
    assert_eq!((&woven(&engine)["stage"], asked(), named(".lone").len()), (&json!("ready"), [0; 2], 0));
    assert!(notes()["wants"].as_u64().unwrap() > 0 && notes()["beside"] == false);
    store.1.store(rest + (99 << 20), Relaxed);
    let before = webs.map(read);
    assert_eq!((&woven(&engine)["stage"], asked()), (&json!("ready"), [6; 2]));
    assert!(notes()["wants"] == 0 && notes()["beside"] == true);
    // One was read once more, and that gave the same as when it was prepared. The other one has nothing to add.
    let again = named(".lone");
    assert!(again.len() == 1 && lone.iter().filter(|l| again.contains(&l.0)).all(|(name, file)| read(name) == *file));
    let after = webs.map(read);
    assert!(before != after);
    assert_eq!((engine.call("weave", &json!({})).unwrap()["stage"].as_str(), webs.map(read)), (Some("ready"), after));
    // Two words that are akin, two that only look like it, and what became of them in the other language.
    let spanish = &all_of(&engine).into_iter().find(|d| d["from"] == "es").unwrap()["id"];
    let beside = |other: &str| {
        let [of, with] = ["blacar", other].map(|w| json!([{ "id": spanish, "word": w }]));
        engine.call("related_beside", &json!({ "of": of, "with": with, "lang": "es" })).unwrap()
    };
    let italian = |other: &str, akin: bool| json!([{ "lang": "it", "one": "blacare", "other": other, "akin": akin }]);
    assert_eq!([beside("reblacar"), beside("bracar")], [italian("reblacare", true), italian("bracare", false)]);
    // A new dictionary makes the web of its language new, and that one asks again.
    files.put("la.dsl", two_languages()[0].replace("Italian", "Latin").as_bytes()).unwrap();
    prepared(&engine);
    assert_eq!((&woven(&engine)["stage"], asked(), notes()["beside"].as_bool()), (&json!("ready"), [6; 2], Some(true)));
}

/// Of a dictionary that does not say its language and that no other one can tell it of a web is made too. It goes when one comes that knows.
#[test]
fn a_web_of_a_language_nobody_can_name() {
    let text = made_up("German", ["", "be", "ver", "aus"], "en");
    let files = Mem::default();
    files.put("a.dsl", text.replace("#INDEX_LANGUAGE \"German\"", "#INDEX_LANGUAGE \"\"").as_bytes()).unwrap();
    let (files, store) = (Arc::new(files), Arc::new(Mem::default()));
    let engine = Engine::new(files.clone(), store.clone());
    let ids = prepared(&engine);
    let webs = || store.names().into_iter().filter(|n| n.starts_with("web-")).collect::<Vec<_>>();
    let ask = || {
        let all = engine.call("related_all", &json!({ "of": [{ "id": ids[0], "word": "blachten" }], "web": true })).unwrap();
        all["groups"].as_array().unwrap().iter().filter(|g| g["kind"] == "family").flat_map(|g| g["parts"].as_array().unwrap()).flat_map(|p| p["words"].as_array().unwrap()).any(|w| w == "beblachten")
    };
    let step = woven(&engine);
    assert_eq!((&step["stage"], &step["short"]), (&json!("ready"), &json!([])));
    assert_eq!(webs(), [format!("web-x_{}.web", ids[0].as_str().unwrap())]);
    assert!(ask());
    files.put("b.dsl", text.as_bytes()).unwrap();
    prepared(&engine);
    woven(&engine);
    assert_eq!(webs(), ["web-de.web"]);
    assert!(ask());
}

/// The commonest words tell what language a dictionary is of that says it nowhere.
#[test]
fn a_language_told_by_its_commonest_words() {
    let common: String = "der die und in das den von zu mit sich des auf ist für nicht ein im eine als dem auch es an er hat aus bei sie wie nach".split(' ').map(|w| format!("{w}\n\t[m1][trn]small word[/trn][/m]\n")).collect();
    let files = Mem::default();
    files.put("a.dsl", (made_up("German", ["", "be", "ver", "aus"], "en") + &common).replace("#INDEX_LANGUAGE \"German\"", "#INDEX_LANGUAGE \"\"").as_bytes()).unwrap();
    let store = Arc::new(Mem::default());
    let engine = Engine::new(Arc::new(files), store.clone());
    prepared(&engine);
    woven(&engine);
    assert_eq!(store.names().into_iter().filter(|n| n.starts_with("web-")).collect::<Vec<_>>(), ["web-de.web"]);
}

/// A dictionary of Pali with an index of English in the same list: these words go to the web of English, where others know them. One other dictionary is
/// enough for that. If it is a small one letters tell the words that it lacks.
#[test]
fn guests_in_the_list_of_a_dictionary() {
    let guests: String = ["ing", "er", "ness"].iter().map(|end| made_up("English", ["", "over", "under", "out"], end).split_once("\n\n").unwrap().1.to_string()).collect();
    let english = dsl("English", "German", &guests);
    let roots = "kamm dhamm gacch pañc viññ citt sutt atth bhikkh nibbān ṭhān ñāṇ sīl samādh vedan saṅkhār magg phal loka rūp".split(' ').flat_map(|a| ["a", "ā", "i", "ī", "u", "ū", "e", "o"].map(|v| format!("{a}{v}")));
    let mut pali = String::new();
    for (i, root) in roots.enumerate() {
        for (j, start) in ["", "anu", "paṭi", "upa", "abhi"].iter().enumerate() {
            for (k, end) in ["ti", "ssa", "naṃ", "hi"].iter().enumerate() {
                pali += &format!("{start}{root}{end}\n\t[m1]1) [trn]sense{i}x{j}x{k}[/trn][/m]\n\t[m1]2) [trn]same{i}[/trn][/m]\n");
            }
        }
    }
    // Of the words that it has the little one lacks each seventh: "blachting", though not "blachter".
    let first: String = guests.split_inclusive("[/m]\n").collect::<Vec<_>>().chunks(2 * 4).map(|w| w[..2].concat()).collect();
    let less: String = first.split_inclusive("[/m]\n").collect::<Vec<_>>().chunks(2).enumerate().filter(|(i, _)| i % 7 > 0).map(|w| w.1.concat()).collect();
    let small = dsl("English", "German", &less);
    let [all, first] = [guests, first].map(|guests| dsl("Pali", "English", &(pali.clone() + &guests)));
    for (others, text, pali) in [(&["a.dsl", "b.dsl", "c.dsl"][..], &english, &all), (&["a.dsl"], &english, &all), (&["a.dsl"], &small, &first)] {
        let files = Mem::default();
        others.iter().for_each(|name| files.put(name, text.as_bytes()).unwrap());
        files.put("p.dsl", pali.as_bytes()).unwrap();
        let store = Arc::new(Mem::default());
        let engine = Engine::new(Arc::new(files), store.clone());
        let ids = prepared(&engine);
        woven(&engine);
        let mut webs: Vec<String> = store.names().into_iter().filter(|n| n.starts_with("web-")).collect();
        webs.sort();
        assert_eq!(webs, ["web-en.web", "web-pi.web"]);
        let of = |word: &str, ids: &[Value]| ids.iter().map(|id| json!({ "id": id, "word": word })).collect::<Vec<Value>>();
        let two = engine.call("related_two", &json!({ "of": of("blachter", &ids), "with": of("blachting", &ids), "typed": "blachting" })).unwrap();
        assert_eq!((&two["lang"], &two["langs"]), (&json!("en"), &json!(["en", "en"])), "{two}");
        let ask = |word: &str, ids: &[Value]| {
            let all = engine.call("related_all", &json!({ "of": of(word, ids), "web": true })).unwrap();
            // The sure ones, and those that are only possible, which stand apart where there are enough of the others.
            let parts = all["groups"].as_array().unwrap().iter().flat_map(|g| g["parts"].as_array().unwrap().iter().filter(move |p| g["kind"] == "family" || g["kind"] == "maybe" && p["by"] == "family"));
            parts.map(|p| p["words"].as_array().unwrap().iter().map(|w| w.as_str().unwrap().to_string()).collect::<BTreeSet<_>>()).collect::<Vec<_>>()
        };
        // As if only dictionaries of English were asked, but for words that the little one lacks.
        let whose = |path: &&str| all_of(&engine).iter().find(|d| d["path"] == *path).unwrap()["id"].clone();
        let [own, all] = [ask("blachter", &others.iter().map(whose).collect::<Vec<_>>()), ask("blachter", &ids)];
        assert!(own.iter().any(|p| p.contains("flachter")), "{own:?}");
        assert_eq!(own.len(), all.len());
        for (i, (own, all)) in own.iter().zip(&all).enumerate() {
            let known: BTreeSet<String> = all.iter().filter(|w| text.lines().any(|l| l == *w)).cloned().collect();
            // Words that only the list with the guests has take some of the ten places of possible ones.
            assert!(known == *own || i == 1 && all.len() == 10 && known.is_subset(own), "{own:?} {all:?}");
        }
        let pali = ask("dhammati", &ids);
        assert!(pali[0].contains("dhammassa") && !pali.iter().any(|p| p.contains("blachting")), "{pali:?}");
    }
}

/// English words in a list of Russian ones: the script tells them, though most of what the list has in Latin letters nobody else knows.
#[test]
fn guests_in_another_script() {
    let words = |text: String| text.split_once("\n\n").unwrap().1.to_string();
    let english = made_up("English", ["", "over", "under", "out"], "ing");
    let odd = words(made_up("English", ["qu", "xy", "jo", "ux"], "ix"));
    let russian: String = made_up("Russian", ["", "be", "sa", "na"], "at").split_inclusive('\n').map(|line| {
        let other = |c: char| c.is_ascii_lowercase().then(|| char::from_u32('а' as u32 + c as u32 - 'a' as u32).unwrap()).unwrap_or(c);
        if line.starts_with(['\t', '#']) { line.to_string() } else { line.chars().map(other).collect() }
    }).collect();
    let files = Mem::default();
    files.put("en.dsl", english.as_bytes()).unwrap();
    files.put("ru.dsl", russian.as_bytes()).unwrap();
    files.put("both.dsl", (russian + &words(english) + &odd).as_bytes()).unwrap();
    let store = Arc::new(Mem::default());
    let engine = Engine::new(Arc::new(files), store.clone());
    prepared(&engine);
    woven(&engine);
    let file = store.get("webs.json").unwrap();
    let mut notes = vec![0; file.len() as usize];
    file.read_at(0, &mut notes).unwrap();
    let notes: Value = serde_json::from_slice(&notes).unwrap();
    let id = |path: &str| all_of(&engine).iter().find(|d| d["path"] == path).unwrap()["id"].clone();
    let own = |lang: &str, path: &str| notes["langs"][lang]["own"].as_array().unwrap().contains(&id(path));
    assert!([("en", "en.dsl"), ("en", "both.dsl"), ("ru", "ru.dsl"), ("ru", "both.dsl")].iter().all(|(lang, path)| own(lang, path)), "{notes}");
}

/// "Blachten" is a word of two languages, and each has relatives of its own for it.
#[test]
fn a_word_of_several_languages() {
    let files = Mem::default();
    for name in ["a", "b"] {
        files.put(&format!("{name}-de.dsl"), made_up("German", ["", "be", "ver", "aus"], "en").as_bytes()).unwrap();
        files.put(&format!("{name}-da.dsl"), made_up("Danish", ["", "be", "for", "ud"], "en").as_bytes()).unwrap();
    }
    files.put("c-de.dsl", made_up("German", ["", "be", "ver", "aus"], "en").as_bytes()).unwrap();
    let engine = Engine::new(Arc::new(files), Arc::new(Mem::default()));
    prepared(&engine);
    woven(&engine);
    let all = |word: &str| {
        let found = engine.call("lookup", &json!({ "word": word })).unwrap();
        let of: Vec<Value> = found["dicts"].as_array().unwrap().iter().map(|d| json!({ "id": d["id"], "word": word })).collect();
        engine.call("related_all", &json!({ "of": of, "web": true })).unwrap()
    };
    let ask = |word: &str| {
        let all = all(word);
        let family = all["groups"].as_array().unwrap().iter().find(|g| g["kind"] == "family").unwrap();
        family["parts"].as_array().unwrap().iter().filter(|p| p["by"] == "").map(|p| {
            let words: BTreeSet<String> = p["words"].as_array().unwrap().iter().map(|w| w.as_str().unwrap().to_string()).filter(|w| w.ends_with("blachten")).collect();
            (p["lang"].as_str().unwrap_or("-").to_string(), words.into_iter().collect::<Vec<_>>().join(" "))
        }).collect::<Vec<_>>()
    };
    let of = |lang: &str, words: &str| (lang.to_string(), words.to_string());
    assert_eq!(all("blachten")["langs"], json!([{ "lang": "de", "word": "blachten" }, { "lang": "da", "word": "blachten" }]));
    assert_eq!(ask("blachten"), [of("de", "ausblachten beblachten verblachten"), of("da", "beblachten forblachten udblachten")]);
    assert_eq!(ask("verblachten"), [of("-", "ausblachten beblachten blachten")]);
}

/// Not how many dictionaries have a word tells of which languages it is, but how many of those that a language has: of Danish there is only one here.
#[test]
fn a_word_of_a_language_with_few_dictionaries() {
    let files = Mem::default();
    let german = made_up("German", ["", "be", "ver", "aus"], "en");
    files.put("a-de.dsl", german.as_bytes()).unwrap();
    files.put("a-da.dsl", made_up("Danish", ["", "be", "for", "ud"], "en").as_bytes()).unwrap();
    // Two lines of each word, and four words of each root.
    let some: String = german.split_inclusive("[/m]\n").take(8 * 10).collect();
    (0..11).for_each(|n| files.put(&format!("{n}-de.dsl"), some.as_bytes()).unwrap());
    let engine = Engine::new(Arc::new(files), Arc::new(Mem::default()));
    prepared(&engine);
    woven(&engine);
    let of = |word: &str| -> Vec<Value> {
        let found = engine.call("lookup", &json!({ "word": word })).unwrap();
        found["dicts"].as_array().unwrap().iter().map(|d| json!({ "id": d["id"], "word": word })).collect()
    };
    let langs = |word: &str| engine.call("related_all", &json!({ "of": of(word), "web": true })).unwrap()["langs"].clone();
    assert_eq!((of("blachten").len(), langs("blachten")), (13, json!([{ "lang": "de", "word": "blachten" }, { "lang": "da", "word": "blachten" }])));
    // One of twelve has this, and the only Danish one.
    let two = engine.call("related_two", &json!({ "of": of("wachten"), "with": of("bewachten") })).unwrap();
    assert_eq!((of("wachten").len(), &two["lang"]), (2, &json!("da")), "{two}");
}

/// A whole Wiktionary: words of all languages in one dictionary, and their articles say of which. Each language gets a web of its own out of it.
#[test]
fn one_dictionary_of_all_languages() {
    let roots: Vec<String> = "bl br d f fl g gr h k kl kr l m n p pf r s schl schn schr st str t tr w z".split(' ').flat_map(|a| "acht eld ing ock und ehr irb olf ust att".split(' ').map(move |b| format!("{a}{b}"))).collect();
    let mut pages: BTreeMap<String, String> = BTreeMap::new();
    let mut page = |word: String, lang: &str, text: String| *pages.entry(word.clone()).or_default() += &format!("<h2>{word} ({lang})</h2><h3>Verb</h3>{text}");
    let syns = |i: usize, j: usize, words: &str| if (i, j) == (0, 0) { format!("<p><b>Synonyme:</b> {}</p>", words.split(' ').map(|w| format!("<a href=\"{w}\">{w}</a>")).collect::<Vec<_>>().join(", ")) } else { String::new() };
    for (i, root) in roots.iter().enumerate() {
        for (j, start) in ["", "be", "ver", "aus"].iter().enumerate() {
            page(format!("{start}{root}en"), "Deutsch", format!("<ol><li>Bedeutung{i}x{j} und das ist es</li><li>Sinn{i}</li></ol>{}", syns(i, j, "vergrehren")));
        }
        for (j, start) in ["", "be", "for", "ud"].iter().enumerate() {
            page(format!("{start}{root}en"), "Dänisch", format!("<ol><li>etwas{i}x{j} und nicht mehr</li><li>Ding{i}</li></ol>{}", syns(i, j, "forgrehren udgrehren")));
        }
    }
    // Most words are of a language that has nothing of all this.
    let letters = |n: usize| (0..4).map(|k| char::from_u32('α' as u32 + (n / 24usize.pow(k) % 24) as u32).unwrap().to_string() + "ο").collect::<String>();
    (0..19_000).for_each(|n| page(letters(n), "Neugriechisch", format!("<ol><li>Nummer{n}</li></ol>")));
    let link = |word: &str| format!("<a href=\"{word}\">{word}</a>");
    pages.insert("blachtens".into(), link("blachten"));
    pages.insert("udblachtens".into(), link("udblachten"));
    let words: Vec<(String, String, Vec<&str>)> = pages.into_iter().map(|(word, html)| (word, html, vec![])).collect();
    let book = stardict("Little Wiktionary", &words).ready();
    woven(&book.engine);
    let made: BTreeSet<String> = book.store.names().into_iter().filter(|n| n.ends_with(".web")).collect();
    assert_eq!(made.into_iter().collect::<Vec<_>>(), ["web-da.web", "web-de.web", "web-el.web"]);
    let all = |word: &str| book.engine.call("related_all", &json!({ "of": [{ "id": book.id, "word": word }], "web": true })).unwrap();
    // Words with the same root, by languages.
    let ask = |word: &str| {
        let all = all(word);
        let parts = all["groups"].as_array().unwrap().iter().filter(|g| g["kind"] == "family").flat_map(|g| g["parts"].as_array().unwrap());
        let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for p in parts {
            let words = p["words"].as_array().unwrap().iter().map(|w| w.as_str().unwrap().to_string()).filter(|w| w.contains("blacht"));
            out.entry(p["lang"].as_str().unwrap_or("-").to_string()).or_default().extend(words);
        }
        out.into_iter().map(|(lang, words)| format!("{lang}: {}", words.into_iter().collect::<Vec<_>>().join(" "))).collect::<Vec<_>>()
    };
    assert_eq!(ask("blachten"), ["da: beblachten forblachten udblachten", "de: ausblachten beblachten verblachten"]);
    assert_eq!((ask("verblachten"), ask("udblachten")), (vec!["-: ausblachten beblachten blachten".to_string()], vec!["-: beblachten blachten forblachten".to_string()]));
    // Pages that only lead to a word have what that has.
    assert_eq!(ask("udblachtens"), ["-: beblachten blachten forblachten"]);
    // The article has synonyms of both languages.
    let syn = |word: &str| all(word)["groups"].as_array().unwrap().iter().filter(|g| g["kind"] == "syn").flat_map(|g| g["parts"].as_array().unwrap()).map(|p| format!("{} {}", p["lang"].as_str().unwrap_or("-"), p["words"])).collect::<Vec<_>>();
    assert_eq!(syn("blachten"), [r#"da ["forgrehren","udgrehren"]"#, r#"de ["vergrehren"]"#]);
}

/// "Beblachten (1)" and "beblachten (2)" are one word for the web, and it stands in the list once, as a dictionary has it.
#[test]
fn numbers_behind_words() {
    let roots: Vec<String> = "bl br fl gr kl kr pf schl schn schr st str tr w z".split(' ').flat_map(|a| ["acht", "eld", "ing", "ock", "und", "ehr"].map(|b| format!("{a}{b}"))).collect();
    let files = Mem::default();
    for name in ["a.dsl", "b.dsl"] {
        let mut all = String::new();
        for (i, root) in roots.iter().enumerate() {
            for (j, start) in ["", "be", "ver", "aus"].iter().enumerate() {
                let numbers: &[&str] = if (i, j) == (0, 1) { &[r" \(1\)", r" \(2\)"] } else { &[""] };
                let more = if (i, j) == (0, 0) { "\t[m1]Derived words: <<beblachten (1)>>, <<beblachten (2)>>, <<verblachten>>[/m]\n" } else { "" };
                numbers.iter().for_each(|n| all += &format!("{start}{root}en{n}\n\t[m1]1) [trn]meaning{i}x{j}[/trn][/m]\n\t[m1]2) [trn]other{i}[/trn][/m]\n{more}"));
            }
        }
        files.put(name, dsl("German", "English", &all).as_bytes()).unwrap();
    }
    let engine = Engine::new(Arc::new(files), Arc::new(Mem::default()));
    let call = |method: &str, args: Value| engine.call(method, &args).unwrap();
    let ids: Vec<Value> = call("refresh", Value::Null).as_array().unwrap().iter().map(|d| d["id"].clone()).collect();
    for id in &ids {
        call("index", json!({ "id": id }));
        while call("relate", json!({ "id": id }))["stage"] != "ready" {}
    }
    while call("weave", json!({}))["stage"] != "ready" {}
    let ask = |web: bool| {
        let all = call("related_all", json!({ "of": ids.iter().map(|id| json!({ "id": id, "word": "blachten" })).collect::<Vec<_>>(), "web": web }));
        all["groups"].as_array().unwrap().iter().flat_map(|g| g["parts"].as_array().unwrap()).flat_map(|p| p["words"].as_array().unwrap()).filter_map(|w| w.as_str().unwrap().strip_prefix("beblachten")).map(String::from).collect::<Vec<_>>()
    };
    assert_eq!((ask(false), ask(true)), (vec![" (1)".to_string(), " (2)".into()], vec![" (1)".to_string()]));
}

/// An article about a part of words is no word of the web, and joins none of those that have it. But some languages write their words so.
#[test]
fn parts_of_words() {
    let roots: Vec<String> = "bl br fl gr kl kr pf schl schn schr st str tr w z".split(' ').flat_map(|a| ["acht", "eld", "ing", "ock", "und", "ehr"].map(|b| format!("{a}{b}"))).collect();
    // The words of the list for "blachten" if that is written with `before`, and "blachtung" with `behind`.
    let shown = |before: &str, behind: &str| {
        let mut all = String::new();
        for (i, root) in roots.iter().enumerate() {
            for (j, start) in ["", "be", "ver", "aus"].iter().enumerate() {
                all += &format!("{before}{start}{root}en\n\t[m1]1) [trn]meaning{i}x{j}[/trn][/m]\n\t[m1]2) [trn]other{i}[/trn][/m]\n");
            }
            all += &format!("{root}ung{}\n\t[m1][trn]other{i}[/trn], [trn]thing{i}[/trn][/m]\n", if i == 0 { behind } else { "" });
        }
        let files = Mem::default();
        ["a.dsl", "b.dsl"].iter().for_each(|name| files.put(name, dsl("German", "English", &all).as_bytes()).unwrap());
        let engine = Engine::new(Arc::new(files), Arc::new(Mem::default()));
        let of: Vec<Value> = prepared(&engine).into_iter().map(|id| json!({ "id": id, "word": format!("{before}blachten") })).collect();
        assert_eq!(woven(&engine)["stage"], "ready");
        let all = engine.call("related_all", &json!({ "of": of, "web": true })).unwrap();
        all["groups"].as_array().unwrap().iter().flat_map(|g| g["parts"].as_array().unwrap()).flat_map(|p| p["words"].as_array().unwrap()).map(|w| w.as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    for (before, behind, there) in [("", "", true), ("", "-", false), ("-", "-", true)] {
        let words = shown(before, behind);
        let has = |word: String| words.contains(&word);
        assert!(has(format!("{before}beblachten")) && has(format!("blachtung{behind}")) == there, "{words:?}");
    }
}

/// The vowels of Hindi are marks, and folded words have none of them: "कामना" and "कमना" are one key in the files, but two words of the web.
#[test]
fn letters_that_are_written_as_marks() {
    let roots: Vec<String> = "क ग च ज त द न प ब म".split(' ').flat_map(|a| ["", "\u{93e}", "\u{93f}", "\u{94b}"].map(|v| format!("{a}{v}"))).flat_map(|a| ["ट", "ल", "श"].map(|b| format!("{a}{b}"))).collect();
    let files = Mem::default();
    for (n, name) in ["a.dsl", "b.dsl"].iter().enumerate() {
        let mut all = String::new();
        for (i, root) in roots.iter().enumerate() {
            for (j, start) in ["", "अनु", "प्रति", "उप"].iter().enumerate() {
                all += &format!("{start}{root}ना\n\t[m1]1) [trn]meaning{i}x{j}[/trn][/m]\n\t[m1]2) [trn]other{i}[/trn], [trn]thing{i}n{n}[/trn][/m]\n");
            }
        }
        files.put(name, dsl("Hindi", "English", &all).as_bytes()).unwrap();
    }
    let store = Arc::new(Mem::default());
    let engine = Engine::new(Arc::new(files), store.clone());
    let call = |method: &str, args: Value| engine.call(method, &args).unwrap();
    let ids: Vec<Value> = call("refresh", Value::Null).as_array().unwrap().iter().map(|d| d["id"].clone()).collect();
    for id in &ids {
        call("index", json!({ "id": id }));
        while call("relate", json!({ "id": id }))["stage"] != "ready" {}
    }
    while call("weave", json!({}))["stage"] != "ready" {}
    assert!(store.get("web-hi.web").is_some());
    let ask = |word: &str| {
        let all = call("related_all", json!({ "of": ids.iter().map(|id| json!({ "id": id, "word": word })).collect::<Vec<_>>(), "web": true }));
        let family = all["groups"].as_array().unwrap().iter().find(|g| g["kind"] == "family").unwrap().clone();
        family["parts"].as_array().unwrap().iter().flat_map(|p| p["words"].as_array().unwrap()).map(|w| w.as_str().unwrap().to_string()).collect::<BTreeSet<_>>()
    };
    for root in ["कटना", "काटना", "किटना", "कोटना"] {
        assert_eq!(ask(root), ["अनु", "प्रति", "उप"].map(|s| format!("{s}{root}")).into(), "{root}");
    }
}

/// A dictionary that says where words come from is read for the web of its language, once, and tells it to whoever asks.
#[test]
fn origins_are_read_once() {
    let roots: Vec<String> = "bl br fl gr kl kr pf schl schn schr st str tr w z".split(' ').flat_map(|a| ["acht", "eld", "ing", "ock", "und", "ehr"].map(|b| format!("{a}{b}"))).collect();
    let words = |make: &dyn Fn(usize, String) -> String| roots.iter().enumerate().flat_map(|(i, root)| ["", "be", "ver", "aus"].map(|start| (i, format!("{start}{root}en")))).map(|(i, w)| make(i, w)).collect::<String>();
    // Some sound alike, three at a time, and say so.
    let sounds: Vec<[String; 3]> = "olg erb umf irk alt onz emp usk ift arg olm ebs".split(' ').map(|b| ["qu", "kw", "cv"].map(|a| format!("{a}{b}en"))).collect();
    let files = Mem::default();
    let translated = |w: &String| format!("{w}\n\t[m1][trn]sound{w}[/trn], [trn]{w}ing[/trn][/m]\n");
    let all = words(&|i, w| format!("{w}\n\t[m1][trn]meaning{i}[/trn], [trn]over{w}[/trn][/m]\n")) + &sounds.iter().flatten().map(translated).collect::<String>();
    files.put("a.dsl", dsl("German", "English", &all).as_bytes()).unwrap();
    // Of the roots that end alike each has an origin of its own, and some articles name the word that theirs is made of. The names of places stand in articles that
    // have nothing to do with one another.
    let stated = |i: usize, w: &str, [of, note]: [&str; 2], root: &str| {
        let [a, b] = [30, 29].map(|n| w.bytes().fold(7, |h, b| (h * 31 + b as usize) % 10_007) % n).map(|n| format!("{}{}", (b'a' + n as u8 % 5) as char, (b'a' + n as u8 / 5) as char));
        format!("{w}\n\t[m1]ein Wort{of}, das {} mit sich bringt [aus Gor{}um]. Es steht hier und da, bei Qu{a}hausen und in Wy{b}dorf.{note}[/m]\n", ["Haus", "Baum", "Tisch"][i % 3], root.chars().rev().collect::<String>())
    };
    let notes = sounds.iter().enumerate().flat_map(|(i, three)| (0..3).map(move |k| (i, k, three))).map(|(i, k, three)| {
        let note = format!(" Mehr darüber weiß in der Gegend niemand. Homophon: {}, {}", three[(k + 1) % 3], three[(k + 2) % 3]);
        stated(i, &three[k], ["", &note], &three[k])
    });
    files.put("own.dsl", dsl("German", "German", &(words(&|i, w| stated(i, &w, [&if w.starts_with("aus") { format!(", zu {}en", roots[i]) } else { String::new() }, ""], &roots[i])) + &notes.collect::<String>())).as_bytes()).unwrap();
    let (files, store) = (Arc::new(files), Arc::new(Mem::default()));
    let engine = Engine::new(files.clone(), store.clone());
    let call = |method: &str, args: Value| engine.call(method, &args).unwrap();
    let ready = || {
        let all = call("refresh", Value::Null);
        for d in all.as_array().unwrap() {
            call("index", json!({ "id": d["id"] }));
            while call("relate", json!({ "id": d["id"] }))["stage"] != "ready" {}
        }
        let mut steps = 0;
        while call("weave", json!({}))["stage"] != "ready" {
            steps += 1;
        }
        (all.as_array().unwrap().iter().map(|d| d["id"].clone()).collect::<Vec<_>>(), steps)
    };
    let kept = || store.names().into_iter().filter(|n| n.ends_with(".from")).collect::<Vec<_>>();
    let (ids, steps) = ready();
    // Both are asked, but the one that translates has nothing to say.
    let own = call("refresh", Value::Null).as_array().unwrap().iter().find(|d| d["path"] == "own.dsl").unwrap()["id"].clone();
    let size = |store: &Mem| kept().into_iter().map(|n| (n.starts_with(own.as_str().unwrap()), store.get(&n).unwrap().len() > 1000)).collect::<BTreeSet<_>>();
    assert_eq!(size(&store), [(false, false), (true, true)].into());
    let files_then = kept();
    let of = |word: &str| json!(ids.iter().map(|id| json!({ "id": id, "word": word })).collect::<Vec<_>>());
    let why = call("related_why", json!({ "of": of("blachten"), "words": ["beblachten", "brachten"] }));
    assert_eq!(why["beblachten"]["from"], json!({ "in": own, "same": ["Gorthcalbum"], "one": [], "other": [] }), "{why}");
    assert_eq!(why["brachten"]["from"], json!({ "in": own, "same": [], "one": ["Gorthcalbum"], "other": ["Gorthcarbum"] }), "{why}");
    // What sounds like both is nothing that they come from.
    let sound = call("related_why", json!({ "of": of("quolgen"), "words": ["kwolgen"] }));
    assert_eq!(sound["kwolgen"]["from"], json!({ "in": own, "same": [], "one": ["Gorneglouqum"], "other": ["Gorneglowkum"] }), "{sound}");
    // The same words as a nest: each stands below the one that it is made of, and every other root of the language is made longer in that way too.
    let nest = call("related_nest", json!({ "lang": "de", "words": ["beblachten", "verblachten", "blachten", "ausblachten"] }));
    let made = |put: &str| json!({ "gone": "", "put": put, "end": false, "often": roots.len() });
    assert_eq!(nest, json!([
        { "word": "blachten", "deep": 0, "by": null }, { "word": "beblachten", "deep": 1, "by": made("be") },
        { "word": "verblachten", "deep": 1, "by": made("ver") }, { "word": "ausblachten", "deep": 1, "by": made("aus") },
    ]), "{nest}");
    assert_eq!(call("related_nest", json!({ "lang": "de", "words": ["quux", "blachten"] })), json!([]));
    assert_eq!(call("related_nest", json!({ "lang": "xx", "words": ["blachten"] })), json!([]));
    // Two words that somebody asks about: what has nothing to do with the other one has relatives of its own, and no translation in common.
    let two = |word: &str| call("related_two", json!({ "of": of("blachten"), "with": of(word) }));
    let apart = two("brachten");
    assert_eq!([&apart["lang"], &apart["langs"], &apart["same"], &apart["apart"], &apart["from"]], [&json!("de"), &json!(["de", "de"]), &json!(false), &json!(1), &why["brachten"]["from"]], "{apart}");
    for (own, root) in apart["kin"].as_array().unwrap().iter().zip(["blachten", "brachten"]) {
        let own = own.as_array().unwrap();
        assert!(!own.is_empty() && own.iter().all(|w| w.as_str().is_some_and(|w| w != root && w.ends_with(root))), "{apart}");
    }
    let akin = two("beblachten");
    assert!(akin["likely"].as_f64().is_some_and(|p| p >= 0.95) && akin["kin"].is_null() && akin["same"] == false, "{akin}");
    assert_eq!(two("blachten")["same"], true);
    assert_eq!(call("related_two", json!({ "of": of("blachten"), "with": [] })), Value::Null);
    // What has the same meaning need not have the same origin.
    assert_eq!(call("related_why", json!({ "of": of("blachten"), "words": ["brachten"], "meaning": true }))["brachten"]["from"], Value::Null);
    // Another dictionary needs a new web, and the old ones are not read again.
    files.put("b.dsl", dsl("German", "English", &words(&|i, w| format!("{w}\n\t[m1][trn]other{i}[/trn][/m]\n"))).as_bytes()).unwrap();
    let (_, again) = ready();
    assert!(again < steps && again > 3, "{again} {steps}");
    assert_eq!((kept().len(), files_then.iter().all(|f| kept().contains(f))), (3, true));
    call("clear", json!({ "kind": "web" }));
    assert_eq!((kept().len(), call("room", Value::Null)["web"].as_u64()), (0, Some(0)));
}

/// Words of other languages that are of the origin of a word: what dictionaries translate it by, if the letters go together, and what its own
/// articles name, with the name of the language before it.
#[test]
fn words_of_other_languages() {
    let filler: String = "bl br fl gr kl cr pf sl sm sn st str tr w".split(' ').flat_map(|a| ["ack", "eld", "ing", "ock", "und", "ear"].map(|b| format!("{a}{b}"))).flat_map(|root| ["", "be", "out", "over"].map(|s| format!("{s}{root}\n\t[m1][trn]thing of {root}[/trn], [trn]a {s}{root}[/trn][/m]\n"))).collect();
    let files = Mem::default();
    let own = "deer\n\t[m1]a wild animal with antlers (C. dama)[/m]\n\t[m1]akin to Dutch dier and Sw. & Dan. djur, German Tier, from Old English deor; the French say cerf, and a German word for it is Hirsch[/m]\n\
        tide\n\t[m1]the sea, twice a day; German Gezeiten[/m]\n\
        house\n\t[m1]a building[/m]\n\
        thing\n\t[m1]something[/m]\n\
        things\n\t[m1]what one has[/m]\n\
        mouse\n\t[m1]a small animal[/m]\n\
        dog\n\t[m1]an animal. Dutch: hond. German: Hund. Swedish: hund, dogg. Danish: hund[/m]\n\
        hand\n\t[m1]a part of the arm, akin to Scots hand and Old Norse hond[/m]\n\
        opera\n\t[m1]a play that is sung. Breton: opera[/m]\n\
        music\n\t[m1]sounds in time, such as Breton music and Italian music[/m]\n";
    files.put("en.dsl", dsl("English", "English", &format!("{filler}{own}")).as_bytes()).unwrap();
    // Nobody has a dictionary of Breton, and this one speaks English between the words.
    files.put("en-br.dsl", dsl("English", "Breton", &("house\n\t[m1][trn]ti, a house of stone ti maen[/trn][/m]\nhand\n\t[m1][trn]dorn; hand in hand dorn-ha-dorn[/trn][/m]\n".to_string() + &filler)).as_bytes()).unwrap();
    files.put("en-de.dsl", dsl("English", "German", &("house\n\t[m1][trn]Haus, Gebäude[/trn][/m]\ndeer\n\t[m1][trn]Hirsch[/trn][/m]\nthing\n\t[m1][trn]Ding, things[/trn][/m]\nmouse\n\t[m1][trn]Maus[/trn][/m]\n".to_string() + &filler)).as_bytes()).unwrap();
    for (file, lang, words) in [("de.dsl", "German", "Haus Tier Hirsch Gebäude Raum Ding Hund Gezeiten"), ("nl.dsl", "Dutch", "dier huis hond ding"), ("sv.dsl", "Swedish", "djur hus hund dogg ting"), ("da.dsl", "Danish", "dyr hus hund ting")] {
        let all: String = words.split(' ').map(|w| format!("{w}\n\t[m1][trn]{}[/trn][/m]\n", if w.starts_with("hus") || w == "huis" { "house" } else { "some thing" })).collect();
        files.put(file, dsl(lang, "English", &format!("{all}{}", filler.replace("thing of", &format!("{lang} for")).replace("\nbe", "\nge"))).as_bytes()).unwrap();
    }
    // The Dutch dictionaries know "huizen" as a form of "huis", and a dictionary into Dutch says nothing but that.
    let known: Vec<(String, String, Vec<&str>)> = ["dier", "ding", "hond", "huis"].iter().map(|w| (w.to_string(), format!("<i>n</i> {w} in Dutch"), if *w == "huis" { vec!["huizen"] } else { vec![] })).collect();
    stardict_files("Dutch-English Little", &known).iter().for_each(|(name, data)| files.put(&format!("nl/{name}"), data).unwrap());
    files.put("en-nl.dsl", dsl("English", "Dutch", &format!("house\n\t[m1][trn]huizen[/trn][/m]\n{filler}")).as_bytes()).unwrap();
    let engine = Engine::new(Arc::new(files), Arc::new(Mem::default()));
    let call = |method: &str, args: Value| engine.call(method, &args).unwrap();
    let dicts = call("refresh", Value::Null);
    for d in dicts.as_array().unwrap() {
        call("index", json!({ "id": d["id"] }));
        while call("relate", json!({ "id": d["id"] }))["stage"] != "ready" {}
    }
    while call("weave", json!({}))["stage"] != "ready" {}
    let ask = |word: &str| {
        let of: Vec<Value> = dicts.as_array().unwrap().iter().filter(|d| d["from"] == "en").map(|d| json!({ "id": d["id"], "word": word })).collect();
        let all = call("related_abroad", json!({ "of": of }));
        let en = all.as_array().unwrap().iter().find(|l| l["lang"] == "en").unwrap_or(&Value::Null)["words"].clone();
        en.as_array().into_iter().flatten().map(|w| format!("{} {} {} {}", w["word"].as_str().unwrap(), w["langs"], w["named"].as_array().unwrap().len(), w["open"])).collect::<BTreeSet<_>>()
    };
    let has = |all: &[&str]| all.iter().map(|w| w.to_string()).collect::<BTreeSet<_>>();
    // "djur" is no word of the Danish dictionary, and "C." is no language. Nobody has a dictionary of Old English, but the article knows it.
    assert_eq!(ask("deer"), has(&[r#"Tier ["de"] 1 true"#, r#"deor ["ang"] 1 false"#, r#"dier ["nl"] 1 true"#, r#"djur ["sv"] 1 true"#]));
    // In the Dutch, the Swedish and the Danish dictionary a single article says "house".
    assert_eq!(ask("house"), has(&[r#"Haus ["de"] 0 true"#, r#"huis ["nl"] 0 true"#, r#"hus ["da","sv"] 0 true"#]));
    // The German dictionary is far too small to say that there is no "Maus", but "things" is plainly English.
    assert_eq!([ask("mouse"), ask("thing")], [has(&[r#"Maus ["de"] 0 false"#]), has(&[r#"Ding ["de"] 0 true"#])]);
    // "Italian music" is English, but what stands behind a colon or beside words of other languages is not.
    assert_eq!([ask("hand"), ask("opera"), ask("music")], [has(&[r#"hand ["sco"] 1 true"#, r#"hond ["non"] 1 true"#]), has(&[r#"opera ["br"] 1 true"#]), has(&[])]);
    // These only mean the same, and a list of translations does not tell of origins.
    assert_eq!([ask("tide"), ask("dog")], [has(&[]), has(&[])]);
}

/// A name that two different numbers have would change both at once, and nobody would see it.
#[test]
fn each_knob_has_one_meaning() {
    let (mut folders, mut usual) = (vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))], BTreeMap::new());
    while let Some(folder) = folders.pop() {
        for path in std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()) {
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let text = std::fs::read(&path).unwrap();
            for knob in String::from_utf8_lossy(&text).split("knob(\"").skip(1) {
                let (name, rest) = knob.split_once("\",").unwrap();
                let value = rest.split(')').next().unwrap().trim();
                assert_eq!(usual.entry(name.to_string()).or_insert_with(|| value.to_string()), value, "{name} in {}", path.display());
            }
        }
    }
    assert!(usual.len() > 20);
}
