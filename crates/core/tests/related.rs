//! Words close to a word, from files of small dictionaries to groups on the screen.

use dict_core::{Engine, Error, Result, Source, Store, Vfs};
use serde_json::{json, Value};
use std::{collections::HashMap, sync::{Arc, Mutex}};

/// Files and caches in memory.
#[derive(Default)]
struct Mem(Mutex<HashMap<String, Vec<u8>>>);
impl Vfs for Mem {
    fn list(&self, _: bool) -> Vec<(String, u64)> {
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
}

struct Book {
    engine: Engine,
    id: String,
    store: Arc<Mem>,
}
impl Book {
    fn new(file: &str, text: &str) -> Book {
        Self::of_files(&[(file, text.as_bytes())])
    }
    fn of_files(all: &[(&str, &[u8])]) -> Book {
        let files = Mem::default();
        all.iter().for_each(|(name, data)| files.put(name, data).unwrap());
        let store = Arc::new(Mem::default());
        let engine = Engine::new(Arc::new(files), store.clone());
        let id = engine.call("refresh", &Value::Null).unwrap()[0]["id"].as_str().unwrap().to_string();
        let r = engine.call("index", &json!({ "id": id })).unwrap();
        assert_eq!(r["state"], "ready", "{r}");
        Book { engine, id, store }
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
    b.engine.call("forget", &json!({ "id": b.id })).unwrap();
    assert_eq!(files(&b), 0);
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
    // Every verb has forms with "have".
    words.extend((0..200).map(|i| (format!("verb{i:03}"), format!("<i>v</i> глагол {i}"), vec!["have"])));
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
    let ifo = "StarDict's dict ifo file\nversion=2.4.2\nbookname=Little\nsametypesequence=h\n";
    let book = Book::of_files(&[("d.ifo", ifo.as_bytes()), ("d.idx", &idx), ("d.dict", &dict), ("d.syn", &syn)]);
    // Before anything is made: only what the article says.
    assert_eq!(book.ask("went")["word"], "went");
    let book = book.ready();
    assert_eq!(book.of("go"), "same: [идти] walk");
    assert_eq!(book.ask("went")["word"], "go");
    assert_eq!(book.of("went"), "card: go; same: [идти] walk");
    assert_eq!(book.of("saw"), "card: see");
    assert_eq!(book.of("seen"), "card: see; same: [видеть] spot");
    assert_eq!(book.of("have"), "");
}
