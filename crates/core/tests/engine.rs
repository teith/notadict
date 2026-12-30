//! Whole path from files to a page, the way the app uses it.

use dict_core::{Engine, Error, Index, IndexBuilder, Look, ReadAt, Result, Source, Store, Vfs};
use serde_json::{json, Value};
use std::{collections::HashMap, path::PathBuf, sync::{atomic::{AtomicUsize, Ordering::SeqCst}, Arc, Barrier, Mutex}};

struct Fixtures;
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}
impl Vfs for Fixtures {
    fn list(&self, _: Look) -> Vec<(String, u64)> {
        let mut out = vec![];
        for dir in ["lsd", "mdx"] {
            for e in std::fs::read_dir(root().join(dir)).unwrap().flatten() {
                out.push((format!("{dir}/{}", e.file_name().to_string_lossy()), e.metadata().unwrap().len()));
            }
        }
        out
    }
    fn open(&self, path: &str) -> Result<Source> {
        Ok(Arc::new(std::fs::File::open(root().join(path)).map_err(Error::Io)?))
    }
}
/// A file that counts how many times it was read.
struct Read(Source, Arc<AtomicUsize>);
impl ReadAt for Read {
    fn len(&self) -> u64 {
        self.0.len()
    }
    fn read_at(&self, pos: u64, buf: &mut [u8]) -> std::io::Result<()> {
        self.1.fetch_add(1, SeqCst);
        self.0.read_at(pos, buf)
    }
}
/// Our own files, and how many times they were read.
#[derive(Default)]
struct Mem(Mutex<HashMap<String, Vec<u8>>>, Arc<AtomicUsize>);
impl Store for Mem {
    fn get(&self, name: &str) -> Option<Source> {
        let data = self.0.lock().unwrap().get(name)?.clone();
        Some(Arc::new(Read(Arc::new(data), self.1.clone())))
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

/// Files that can be deleted, and whether all folders can be read.
struct Shelf(Mutex<Vec<(String, u64)>>, std::sync::atomic::AtomicBool);
impl Vfs for Shelf {
    fn list(&self, _: Look) -> Vec<(String, u64)> {
        self.0.lock().unwrap().clone()
    }
    fn open(&self, path: &str) -> Result<Source> {
        Fixtures.open(path)
    }
    fn whole(&self) -> bool {
        self.1.load(SeqCst)
    }
}

#[test]
fn what_was_made_for_deleted_files_is_cleared_away() {
    let store = Arc::new(Mem::default());
    let mut files = Fixtures.list(Look::All);
    files.retain(|f| f.0.starts_with("mdx/plain.") || f.0.starts_with("mdx/utf16."));
    let shelf = Arc::new(Shelf(Mutex::new(files), true.into()));
    let e = Engine::new(shelf.clone(), store.clone());
    let look = |e: &Engine| e.call("refresh", &json!({})).unwrap();
    let mut ids = HashMap::new();
    for d in look(&e).as_array().unwrap() {
        assert_eq!(e.call("index", &json!({ "id": d["id"] })).unwrap()["state"], "ready");
        e.call("index_text", &json!({ "id": d["id"] })).unwrap();
        ids.insert(d["path"].as_str().unwrap().to_string(), d["id"].as_str().unwrap().to_string());
    }
    let (stays, goes) = (&ids["mdx/plain.mdx"], &ids["mdx/utf16.mdx"]);
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    for (id, url) in [(stays, "https://a"), (goes, "https://b")] {
        e.call("keep_picture", &json!({ "id": id, "url": url, "data": png })).unwrap();
    }
    // Of a dictionary that an older version has left behind, and of the one that stays before it was replaced.
    let old = ["0123456789abcdef-1f.words".to_string(), "0123456789abcdef-1f-2.morph".into(), "0123456789abcdef-1f.inner.tmp".into(), format!("{stays}-1.words")];
    let others = ["cover-day", "files.json", "sort0.tmp", "0123456789abcdef.other", "abc-1.words"];
    old.iter().map(|n| &**n).chain(others).for_each(|n| store.put(n, b"x").unwrap());
    let of = |id: &str| store.names().iter().filter(|n| n.starts_with(id)).count();
    let pictures = || store.names().iter().filter(|n| n.ends_with(".picture")).count();
    let before = of(stays);
    assert!(of(goes) >= 4 && pictures() == 2);

    let made = || store.names().iter().filter(|n| n.contains('-')).count();

    // A card is out.
    shelf.0.lock().unwrap().retain(|f| f.0.contains("plain"));
    shelf.1.store(false, SeqCst);
    let (all, gone) = (made(), of(goes));
    assert_eq!(look(&e).as_array().unwrap().len(), 1);
    assert_eq!((made(), pictures()), (all, 2));

    // Now everything is read, but that dictionary may come back within a month.
    shelf.1.store(true, SeqCst);
    look(&e);
    assert_eq!((made(), of(goes), pictures()), (all - old.len(), gone, 2));
    store.put("away.json", json!({ goes: 1 }).to_string().as_bytes()).unwrap();
    old.iter().for_each(|n| store.put(n, b"x").unwrap());

    // After another start nobody remembers the dictionary, only its files are there.
    let e = Engine::new(shelf.clone(), store.clone());
    e.call("refresh", &json!({ "quick": true })).unwrap();
    assert_eq!(made(), all);
    look(&e);
    assert_eq!((of(goes), of(stays), pictures()), (0, before - 1, 1));
    assert!(old.iter().all(|n| store.get(n).is_none()) && others.iter().all(|n| store.get(n).is_some()));
    assert_eq!(e.call("dicts", &Value::Null).unwrap()[0]["state"], "ready");
    assert!(html(&e, stays, "WORD0001").contains("article 1"));
}

fn engine(store: Arc<Mem>) -> (Engine, HashMap<String, String>) {
    let e = Engine::new(Arc::new(Fixtures), store);
    let mut ids = HashMap::new();
    for d in e.call("refresh", &Value::Null).unwrap().as_array().unwrap() {
        if d["state"] == "new" {
            let r = e.call("index", &json!({ "id": d["id"] })).unwrap();
            assert_eq!(r["state"], "ready", "{r}");
        }
        ids.insert(d["path"].as_str().unwrap().to_string(), d["id"].as_str().unwrap().to_string());
    }
    (e, ids)
}
fn html(e: &Engine, id: &str, word: &str) -> String {
    let page = e.call("article", &json!({ "id": id, "word": word })).unwrap();
    page["html"].as_str().unwrap().split_once("%\">").unwrap().1.to_string()
}

#[test]
fn every_mdict_flavour_reads_the_same() {
    let (e, ids) = engine(Default::default());
    for name in ["plain", "encrypted", "utf16", "old_lzo"] {
        let id = &ids[&format!("mdx/{name}.mdx")];
        for i in [0, 1, 1499, 2998, 2999] {
            let h = html(&e, id, &format!("WORD{i:04}"));
            assert!(h.contains(&format!("<b>article {i}</b> {}<", "text ".repeat(i % 50))), "{name} {i}: {h}");
        }
        assert!(html(&e, id, "кот").contains(">cat<"), "{name}");
        assert!(!html(&e, id, "loop").contains("LINK"), "{name}");
        if name != "utf16" {
            // Both spellings lead to one article with embedded files.
            let h = html(&e, id, "naive");
            assert_eq!(h.matches("<article").count(), 1, "{h}");
            assert_eq!(h.matches("data:image/png;base64,iVBORyBmYWtl").count(), 2, "{name}: {h}");
            let m = e.call("media", &json!({ "id": id, "name": "sound://uk/c.mp3" })).unwrap();
            assert_eq!((m["mime"].as_str(), m["data"].as_str()), (Some("audio/mpeg"), Some("SUQzIGZha2U=")));
        }
    }
}

#[test]
fn styles_of_an_mdd_lead_to_its_files() {
    let (e, ids) = engine(Default::default());
    let id = &ids["mdx/plain.mdx"];
    let get = |path: &str| e.serve("http://x", path).map(|(mime, data)| (mime, String::from_utf8_lossy(&data).into_owned()));
    let page = get(&format!("/page/{id}/naive?")).unwrap().1;
    // Complete, for an article that comes together with its word has no address to begin from.
    assert!(page.contains(&format!("href=\"http://x/file/{id}/n/s.css\"")) && !page.contains("\"/file/"), "{page}");
    for letter in ["n", "d", "l", "o"] {
        let picture = format!("/file/{id}/{letter}/img/dot.png");
        assert_eq!(get(&format!("/file/{id}/{letter}/s.css")).unwrap(), ("text/css", format!("b{{background:url({picture})}}")));
        assert!(get(&picture).unwrap().1.ends_with("PNG fake"));
    }
}

#[test]
fn a_style_sheet_named_like_the_mdx_needs_no_link() {
    let mdx = include_bytes!("fixtures/mdx/plain.mdx").to_vec();
    let css = |color: &str| format!("b{{color:{color}}}").into_bytes();
    let files = vec![
        ("d/A b#1.mdx", mdx.clone(), None),
        ("d/a B#1.CSS", css("red"), None),
        // Articles of this one ask for it themselves.
        ("e/s.mdx", mdx.clone(), None),
        ("e/s.css", css("lime"), None),
        ("f/c.mdx", mdx, None),
        ("f/other.css", css("blue"), None),
    ];
    let e = Engine::new(Arc::new(Dated(files)), Arc::new(Mem::default()));
    let id = |path: &str| {
        let all = e.call("refresh", &Value::Null).unwrap();
        let id = all.as_array().unwrap().iter().find(|d| d["path"] == path).unwrap()["id"].as_str().unwrap().to_string();
        e.call("index", &json!({ "id": id })).unwrap();
        id
    };
    let (a, s, c) = (id("d/A b#1.mdx"), id("e/s.mdx"), id("f/c.mdx"));
    assert_eq!(html(&e, &a, "WORD0001").matches("color:red").count(), 1);
    assert_eq!(html(&e, &s, "naive").matches("color:lime").count(), 1);
    assert!(!html(&e, &c, "WORD0001").contains("color:blue"));
    let page = e.serve("http://x", &format!("/page/{a}/WORD0001?")).unwrap().1;
    let page = String::from_utf8_lossy(&page);
    let href = page.split("rel=\"stylesheet\" href=\"http://x").nth(1).unwrap().split('"').next().unwrap();
    assert_eq!(e.serve("http://x", href).unwrap().1.as_slice(), b"b{color:red}");
}

/// Files in memory, with the times of their changes.
struct Dated(Vec<(&'static str, Vec<u8>, Option<i64>)>);
impl Vfs for Dated {
    fn list(&self, _: Look) -> Vec<(String, u64)> {
        self.0.iter().map(|f| (f.0.into(), f.1.len() as u64)).collect()
    }
    fn open(&self, path: &str) -> Result<Source> {
        Ok(Arc::new(self.0.iter().find(|f| f.0 == path).ok_or(Error::Io(std::io::ErrorKind::NotFound.into()))?.1.clone()))
    }
    fn changed(&self, path: &str) -> Option<i64> {
        self.0.iter().find(|f| f.0 == path)?.2
    }
}

#[test]
fn what_dictionaries_tell_about_themselves() {
    let dsl = |name: &str| format!("#NAME \"{name}\"\n\nword\n text\n").into_bytes();
    let files = vec![
        ("d/a.dsl", dsl("A"), Some(5)),
        ("d/a.ann", "#LANGUAGE \"English\"\nAbout A\n#LANGUAGE \"Russian\"\nОб A\n".into(), None),
        ("d/b.dsl", dsl("B"), None),
        ("d/c.lsd", b"broken".to_vec(), Some(7)),
        ("d/e.gls", b"### Glossary title:E\n### Description:About E\n### Glossary section:\n\nword\ntext\n".to_vec(), Some(9)),
    ];
    let e = Engine::new(Arc::new(Dated(files)), Arc::new(Mem::default()));
    let all = e.call("refresh", &Value::Null).unwrap();
    let id = |path: &str| all.as_array().unwrap().iter().find(|d| d["path"] == path).unwrap()["id"].clone();
    let about = |path: &str, lang: &str| e.call("about", &json!({ "id": id(path), "lang": lang })).unwrap();
    // Nothing is indexed yet.
    assert_eq!((about("d/a.dsl", "ru"), about("d/a.dsl", "zh-Hans")), (json!("Об A"), json!("About A")));
    assert_eq!((about("d/b.dsl", "ru"), about("d/c.lsd", "ru")), (Value::Null, Value::Null));
    assert_eq!(about("d/e.gls", "ru"), "About E");
    e.call("index", &json!({ "id": id("d/e.gls") })).unwrap();
    assert_eq!(about("d/e.gls", "ru"), "About E");
    let dates = e.call("dates", &json!({ "ids": [id("d/a.dsl"), id("d/b.dsl"), id("d/c.lsd"), "gone"] })).unwrap();
    assert_eq!(dates, json!({ id("d/a.dsl").as_str().unwrap(): 5, id("d/c.lsd").as_str().unwrap(): 7 }));
}

/// An archive with one empty file.
fn archive(name: &str) -> Vec<u8> {
    let short = |n: usize| (n as u16).to_le_bytes();
    let long = |n: usize| (n as u32).to_le_bytes();
    let first = [&b"PK\x03\x04"[..], &[0; 22], &short(name.len()), &[0; 2], name.as_bytes()].concat();
    let list = [&b"PK\x01\x02"[..], &[0; 24], &short(name.len()), &[0; 16], name.as_bytes()].concat();
    let end = [&b"PK\x05\x06"[..], &[0; 8], &long(list.len()), &long(first.len()), &[0; 2]].concat();
    [first, list, end].concat()
}

#[test]
fn dictionaries_with_recordings() {
    let mdx = |name: &str| std::fs::read(root().join("mdx").join(name)).unwrap();
    let dsl = || b"#NAME \"x\"\n\nword\n text\n".to_vec();
    // A picture inside of it, and the same under the name of a recording.
    let lsd = std::fs::read(root().join("lsd/overlay_x5.lsd")).unwrap();
    let wide = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
    let mut loud = lsd.clone();
    let at = lsd.windows(20).position(|w| w == wide("image1.bmp")).unwrap();
    loud[at..at + 20].copy_from_slice(&wide("image1.wav"));
    let mut files: Vec<(&str, Vec<u8>)> = vec![
        ("l/loud.lsd", loud),
        ("l/quiet.lsd", lsd),
        // Inside of its own file, once it is indexed, and one without such a file.
        ("m/plain.mdx", mdx("plain.mdx")),
        ("m/plain.mdd", mdx("plain.mdd")),
        ("m/none.mdx", mdx("plain.mdx")),
        // In a folder and in an archive of its own.
        ("d/a.dsl", dsl()),
        ("d/A.dsl.files/x/one.WAV", vec![]),
        ("d/b.dsl", dsl()),
        ("d/b.dsl.files.zip", archive("One.mp3")),
        ("d/c.dsl", dsl()),
        ("d/c.dsl.files.zip", archive("one.png")),
        // Nobody can tell whose it is.
        ("d/stray.mp3", vec![]),
        // The only one in its folder, but not what lies next to the one below it.
        ("one/e.dsl", dsl()),
        ("one/below/f.dsl", dsl()),
        ("one/below/sounds/x.ogg", vec![]),
        ("one/picture.png", vec![]),
    ];
    let bank: Vec<_> = (0..10).map(|i| format!("bank/{i}.mp3")).collect();
    files.extend(bank.iter().map(|p| (&*p.clone().leak(), vec![])));
    let reads = Arc::new(AtomicUsize::new(0));
    struct Counted(Dated, Arc<AtomicUsize>);
    impl Vfs for Counted {
        fn list(&self, how: Look) -> Vec<(String, u64)> {
            self.0.list(how)
        }
        fn open(&self, path: &str) -> Result<Source> {
            self.1.fetch_add(1, SeqCst);
            self.0.open(path)
        }
    }
    let store = Arc::new(Mem::default());
    let start = || Engine::new(Arc::new(Counted(Dated(files.iter().map(|f| (f.0, f.1.clone(), None)).collect()), reads.clone())), store.clone());
    let e = start();
    let all = e.call("refresh", &Value::Null).unwrap();
    let with_sounds = |e: &Engine| {
        let ids = e.call("with_sounds", &Value::Null).unwrap();
        let path = |id: &Value| all.as_array().unwrap().iter().find(|d| d["id"] == *id).unwrap()["path"].as_str().unwrap().to_string();
        let mut out: Vec<_> = ids.as_array().unwrap().iter().map(path).collect();
        out.sort();
        out
    };
    // What is inside of files is not known yet.
    let beside = ["bank/", "d/a.dsl", "d/b.dsl", "one/below/f.dsl"];
    assert_eq!(with_sounds(&e).iter().filter(|p| *p != "bank/").collect::<Vec<_>>(), beside[1..].iter().collect::<Vec<_>>());
    for d in all.as_array().unwrap() {
        assert_eq!(e.call("index", &json!({ "id": d["id"] })).unwrap()["state"], "ready");
    }
    let every = [&beside[..3], &["l/loud.lsd", "m/plain.mdx"], &beside[3..]].concat();
    assert_eq!(with_sounds(&e), every);

    // Another start does not look into files again.
    let e = start();
    e.call("refresh", &Value::Null).unwrap();
    let before = reads.load(SeqCst);
    assert_eq!(with_sounds(&e), every);
    assert_eq!(reads.load(SeqCst), before);
}

#[test]
fn recordings_next_to_a_dictionary() {
    let dsl = || b"#NAME \"x\"\n\nword\n [s]one.wav[/s]\n".to_vec();
    let dz = || {
        let mut out = flate2::write::GzEncoder::new(Vec::new(), Default::default());
        std::io::Write::write_all(&mut out, &dsl()).unwrap();
        out.finish().unwrap()
    };
    let files = vec![
        ("a.dsl.dz", dz()),
        ("a.dsl.files.zip", archive("One.wav")),
        // GoldenDict takes these names too.
        ("b.dsl.dz", dz()),
        ("b.dsl.dz.files.zip", archive("One.wav")),
        ("c.dsl", dsl()),
        ("c.dsl.dz.files/one.wav", b"x".to_vec()),
        ("none.dsl", dsl()),
        ("cut.dsl", dsl()),
        ("cut.dsl.files.zip", b"PK\x03\x04 the rest was not copied".to_vec()),
    ];
    let e = Engine::new(Arc::new(Dated(files.into_iter().map(|f| (f.0, f.1, None)).collect())), Arc::new(Mem::default()));
    let all = e.call("refresh", &Value::Null).unwrap();
    assert_eq!(all.as_array().unwrap().len(), 5);
    for d in all.as_array().unwrap() {
        assert_eq!(e.call("index", &json!({ "id": d["id"] })).unwrap()["state"], "ready");
        let m = e.call("media", &json!({ "id": d["id"], "name": "one.wav" }));
        match d["path"].as_str().unwrap() {
            "none.dsl" => assert_eq!(m.unwrap(), json!({ "lost": "one.wav" })),
            "cut.dsl" => assert!(m.unwrap_err().to_string().contains("ZIP")),
            path => assert_eq!(m.unwrap()["mime"], "audio/wav", "{path}"),
        }
    }
}

#[test]
fn search_order_and_settings() {
    let store = Arc::new(Mem::default());
    let (e, ids) = engine(store.clone());
    let s = e.call("suggest", &json!({ "query": "word00", "limit": 5 })).unwrap();
    assert_eq!(s["words"][0], json!({ "word": "word0000", "dicts": 4, "inner": false }));
    assert_eq!(s["words"].as_array().unwrap().len(), 5);

    // Inflected and unknown words.
    // No Hunspell dictionary here: the base form is offered, not opened.
    assert_eq!(e.call("lookup", &json!({ "word": "colours" })).unwrap()["dicts"], json!([]));
    assert_eq!(e.call("suggest", &json!({ "query": "colours" })).unwrap()["words"][0]["word"], "colour");
    let s = e.call("suggest", &json!({ "query": "colourz" })).unwrap();
    assert_eq!((s["similar"].as_bool(), s["words"][0]["word"].as_str()), (Some(true), Some("colour")));
    assert!(e.call("lookup", &json!({ "word": "zzz" })).unwrap()["dicts"].as_array().unwrap().is_empty());

    // The arrangement survives a restart, and nothing is indexed again.
    let (last, off) = (&ids["mdx/utf16.mdx"], &ids["mdx/plain.mdx"]);
    e.call("arrange", &json!({ "order": [last], "off": [off] })).unwrap();
    let e = Engine::new(Arc::new(Fixtures), store);
    let all = e.call("refresh", &Value::Null).unwrap();
    assert!(all.as_array().unwrap().iter().all(|d| d["state"] == "ready"));
    let found = e.call("lookup", &json!({ "word": "word0001" })).unwrap();
    let found: Vec<_> = found["dicts"].as_array().unwrap().iter().map(|d| d["id"].as_str().unwrap()).collect();
    assert_eq!(found.len(), 3);
    assert_eq!(found[0], last);
    assert!(!found.contains(&off.as_str()));
}

/// A backup may be loaded into an empty app, and its dictionaries are found only then.
#[test]
fn the_arrangement_from_a_backup_waits_for_its_dictionaries() {
    let (e, ids) = engine(Default::default());
    let (first, off) = (&ids["mdx/utf16.mdx"], &ids["mdx/plain.mdx"]);
    let list = |v: &Value| v.as_array().unwrap().iter().map(|d| (d["id"].as_str().unwrap().to_string(), d["enabled"].as_bool().unwrap())).collect::<Vec<_>>();
    let mut order: Vec<_> = list(&e.call("dicts", &Value::Null).unwrap()).into_iter().map(|d| d.0).filter(|id| id != first).collect();
    order.reverse();
    order.insert(0, first.clone());
    e.call("arrange", &json!({ "order": order, "off": [off] })).unwrap();
    e.call("languages", &json!({ "id": first, "from": "de", "to": "fr" })).unwrap();
    e.call("rename", &json!({ "id": first, "name": "Mine" })).unwrap();
    let saved = e.call("settings", &Value::Null).unwrap();
    let wanted: Vec<_> = order.iter().map(|id| (id.clone(), id != off)).collect();

    let e = Engine::new(Arc::new(Fixtures), Arc::new(Mem::default()));
    assert!(e.call("restore", &json!({ "order": 1 })).is_err());
    assert_eq!(e.call("restore", &saved).unwrap(), json!([]));
    // Nothing is lost when the reader arranges what is there meanwhile.
    e.call("arrange", &json!({ "order": [], "off": [] })).unwrap();
    let all = e.call("refresh", &Value::Null).unwrap();
    assert_eq!(list(&all), wanted);
    assert_eq!((&all[0]["from"], &all[0]["to"], &all[0]["name"]), (&json!("de"), &json!("fr"), &json!("Mine")));

    // And into an app that has them already.
    let (e, _) = engine(Default::default());
    let all = e.call("restore", &saved).unwrap();
    assert_eq!(list(&all), wanted);
    assert_eq!(all[0]["from"], "de");
}

#[test]
fn a_dictionary_with_another_name() {
    let store = Arc::new(Mem::default());
    let (e, ids) = engine(store.clone());
    let id = &ids["mdx/plain.mdx"];
    let names = |all: Value| {
        let d = all.as_array().unwrap().iter().find(|d| d["id"] == **id).unwrap().clone();
        (d["name"].as_str().unwrap().to_string(), d["title"].clone())
    };
    let found = |e: &Engine| {
        let r = e.call("lookup", &json!({ "word": "word0001", "dicts": [id] })).unwrap();
        r["dicts"][0]["name"].as_str().unwrap().to_string()
    };
    let rename = |e: &Engine, name: &str| names(e.call("rename", &json!({ "id": id, "name": name })).unwrap());
    let own = names(e.call("dicts", &Value::Null).unwrap()).0;
    assert_eq!(found(&e), own);
    assert_eq!(rename(&e, "  My \n one "), ("My one".into(), json!(own)));
    assert_eq!(found(&e), "My one");
    // The second name does not take the first one for the dictionary's own.
    assert_eq!(rename(&e, "Other"), ("Other".into(), json!(own)));
    e.call("index", &json!({ "id": id, "again": true })).unwrap();
    assert_eq!(names(e.call("dicts", &Value::Null).unwrap()), ("Other".into(), json!(own)));

    // It stays after a start, from the catalogue and from the files.
    let e = Engine::new(Arc::new(Fixtures), store);
    for quick in [true, false] {
        assert_eq!(names(e.call("refresh", &json!({ "quick": quick })).unwrap()), ("Other".into(), json!(own)));
    }
    assert_eq!(found(&e), "Other");
    assert_eq!(rename(&e, " "), (own.clone(), Value::Null));
    assert_eq!(rename(&e, &own), (own.clone(), Value::Null));
    assert_eq!(found(&e), own);
    assert!(e.call("rename", &json!({ "id": "nothing", "name": "x" })).is_err());
}

#[test]
fn a_lingvo_dictionary_from_file_to_page() {
    let (e, ids) = engine(Default::default());
    let h = html(&e, &ids["lsd/overlay_x5.lsd"], "abc");
    assert!(h.contains("abcd <img src=\"data:image/bmp;base64,Qk0"), "{}", &h[..200]);
    let s = e.call("suggest", &json!({ "query": "bipolar affective" })).unwrap();
    assert_eq!(s["words"][0]["word"], "bipolar affective disorder");
}

struct Texts(Vec<(&'static str, &'static str)>);
impl Vfs for Texts {
    fn list(&self, _: Look) -> Vec<(String, u64)> {
        self.0.iter().map(|f| (f.0.into(), f.1.len() as u64)).collect()
    }
    fn open(&self, path: &str) -> Result<Source> {
        let f = self.0.iter().find(|f| f.0 == path).ok_or(Error::Io(std::io::ErrorKind::NotFound.into()))?;
        Ok(Arc::new(f.1.as_bytes().to_vec()))
    }
}

#[test]
fn languages_phrases_typos_and_forms() {
    let files = vec![
        ("d/enru.dsl", "#NAME \"One (En-Ru)\"\n#INDEX_LANGUAGE \"English\"\n#CONTENTS_LANGUAGE \"Russian\"\n\ndog\n\tсобака\nhot dog\n\tхот-дог\nin the dog house\n\tв немилости\ncats\n\tмюзикл\n"),
        ("d/enru_abrv.dsl", "#NAME \"a\"\n\nn\n\tnoun\n"),
        ("d/enru.dsl.files/a.png", "x"),
        ("d/enru2.dsl", "#NAME \"Two En-Ru\"\n\ncat\n\tкошка\n"),
        ("d/Rus-Eng.dsl", "#NAME \"Three\"\n\nсобака\n\tdog\n"),
        ("ru.aff", "SET UTF-8\nSFX K Y 1\nSFX K а и [гкх]а\n"),
        ("ru.dic", "1\nсобака/K\n"),
        ("en.aff", "SET UTF-8\nSFX S Y 1\nSFX S 0 s .\n"),
        ("en.dic", "1\ncat/S\n"),
    ];
    let store = Arc::new(Mem::default());
    let e = Engine::new(Arc::new(Texts(files)), store);
    let call = |m: &str, a: Value| e.call(m, &a).unwrap();
    let mut ids = HashMap::new();
    for d in call("refresh", json!({})).as_array().unwrap() {
        let d = call("index", json!({ "id": d["id"] }));
        ids.insert(d["path"].as_str().unwrap().to_string(), d["id"].clone());
    }
    let all = call("dicts", json!({}));
    let langs: Vec<_> = all.as_array().unwrap().iter().map(|d| (d["from"].as_str().unwrap(), d["to"].as_str().unwrap())).collect();
    assert_eq!(langs, [("ru", "en"), ("en", "ru"), ("en", "ru")]);

    let words = |a: Value| -> Vec<String> {
        call("suggest", a)["words"].as_array().unwrap().iter().map(|w| format!("{}{}", if w["inner"] == true { "+" } else { "" }, w["word"].as_str().unwrap())).collect()
    };
    call("fit", json!({ "deep": 2 }));
    assert_eq!(words(json!({ "query": "dog", "deep": 0 })), ["dog"]);
    assert_eq!(words(json!({ "query": "dog", "deep": 1 })), ["dog", "+hot dog"]);
    assert_eq!(words(json!({ "query": "dog", "deep": 2 })), ["dog", "+hot dog", "+in the dog house"]);
    assert_eq!(words(json!({ "query": "dgo" })), ["dog"]);
    assert_eq!(words(json!({ "query": "собкаа", "deep": 0 })), ["собака"]);
    assert_eq!(words(json!({ "query": "сабако" })), ["собака"]);

    // The wrong layout, another alphabet, patterns.
    assert_eq!(words(json!({ "query": "cj,f" })), ["собака"]);
    assert_eq!(words(json!({ "query": "soba" })), ["собака"]);
    assert_eq!(words(json!({ "query": "*dog*" })), ["dog", "hot dog", "in the dog house"]);
    assert_eq!(words(json!({ "query": "?at" })), ["cat"]);
    assert_eq!(words(json!({ "query": "dog?" })), ["dog", "+hot dog"]);

    // Only in the chosen dictionaries, in the order they were chosen.
    let (one, two) = (&ids["d/enru.dsl"], &ids["d/enru2.dsl"]);
    let within = |w: &str, d: Value| -> Vec<Value> { call("lookup", json!({ "word": w, "dicts": d }))["dicts"].as_array().unwrap().iter().map(|d| d["id"].clone()).collect() };
    assert_eq!(within("собака", json!([one, two])), Vec::<Value>::new());
    assert_eq!(within("cats", json!([one, two])), [one.clone(), two.clone()]);
    assert_eq!(within("cats", json!([two, one, "gone"])), [two.clone(), one.clone()]);

    // One more in front of them, whether it was chosen or not.
    let r = call("lookup", json!({ "word": "cats", "dicts": [one], "first": two }));
    assert_eq!(r["dicts"].as_array().unwrap().iter().map(|d| &d["id"]).collect::<Vec<_>>(), [two, one]);

    // A phrase falls into the longest pieces that are known.
    let r = call("lookup", json!({ "word": "Big cats, in the dog house!" }));
    let parts: Vec<_> = r["parts"].as_array().unwrap().iter().map(|p| (p["text"].as_str().unwrap(), p["word"].as_str())).collect();
    assert_eq!(parts, [("Big", None), ("cats", Some("cats")), ("in the dog house", Some("in the dog house"))]);

    let list = |filter: &str, from: u64, limit: u64| {
        let r = call("headwords", json!({ "id": one, "filter": filter, "from": from, "limit": limit }));
        (r["words"].as_array().unwrap().iter().map(|w| w.as_str().unwrap().to_string()).collect::<Vec<_>>(), r["next"].as_u64())
    };
    assert_eq!(list("", 0, 3), (vec!["cats".into(), "dog".into(), "hot dog".into()], Some(3)));
    assert_eq!(list("", 3, 3), (vec!["in the dog house".into()], None));
    assert_eq!(list("Dog", 0, 9).0, ["dog", "hot dog", "in the dog house"]);
    assert_eq!(list("*s", 0, 9).0, ["cats"]);

    let around = |args: Value| {
        let r = call("neighbours", args);
        (r["words"].clone(), r["at"].as_u64(), r["found"] == true, r["next"].as_u64(), r["count"].as_u64())
    };
    assert_eq!(around(json!({ "id": one, "word": "Dog", "limit": 2 })), (json!([[0, "cats"], [1, "dog"]]), Some(1), true, Some(2), Some(4)));
    assert_eq!(around(json!({ "id": one, "word": "zebra", "limit": 2 })), (json!([[2, "hot dog"], [3, "in the dog house"]]), Some(3), false, None, Some(4)));
    assert_eq!(around(json!({ "id": one, "from": 3 })), (json!([[3, "in the dog house"]]), None, false, None, Some(4)));

    // "cats" is a word in one dictionary and a form in the other.
    let r = call("lookup", json!({ "word": "cats" }));
    let got: Vec<_> = r["dicts"].as_array().unwrap().iter().map(|d| d["words"].clone()).collect();
    assert_eq!((got, r["word"].as_str()), (vec![json!(["cats"]), json!(["cat"])], Some("cats")));
    assert_eq!(r["bases"], json!([{ "word": "cat", "form": "en" }]));
    let r = call("lookup", json!({ "word": "собаки" }));
    assert_eq!((&r["word"], &r["bases"]), (&json!("собака"), &json!([{ "word": "собака", "form": "ru" }])));
    // Without a dictionary of forms nothing is guessed, only offered as similar.
    assert_eq!(call("lookup", json!({ "word": "doggest" }))["dicts"], json!([]));
    assert_eq!(words(json!({ "query": "doggest" })), ["dog"]);
    assert_eq!(call("morphology", json!({}))[0], json!({ "path": "en.aff", "words": 1 }));

    // The text of articles, once it is indexed.
    let texts = |q: &str, from: Value| call("texts", json!({ "query": q, "from": from, "limit": 1 }));
    assert_eq!(texts("собака", Value::Null)["missing"].as_array().unwrap().len(), 3);
    for id in ids.values() {
        assert_eq!(call("index_text", json!({ "id": id })), json!({ "done": 1 }));
    }
    let r = texts("ХОТ дог", Value::Null);
    assert_eq!((&r["hits"][0]["word"], &r["hits"][0]["text"], &r["missing"]), (&json!("hot dog"), &json!(["hot dog ", "хот", "-", "дог", ""]), &json!([])));
    let r = texts("dog", Value::Null);
    assert_eq!(r["hits"][0]["word"], "собака");
    let r = texts("dog", r["next"].clone());
    assert_eq!((r["hits"][0]["word"].as_str(), r["next"].is_null()), (Some("dog"), false));
    assert_eq!(call("forget_text", json!({ "id": one }))[1]["texts"], false);
    assert_eq!(texts("хот", Value::Null)["hits"], json!([]));
    // For all of them, and nothing else goes with it.
    let room = call("room", json!({}));
    assert!(["words", "texts"].iter().all(|k| room[k].as_u64() > Some(0)), "{room}");
    let left = call("clear", json!({ "kind": "texts" }));
    assert_eq!((&left["words"], &left["related"], &left["texts"]), (&room["words"], &room["related"], &json!(0)));
    assert!(call("dicts", json!({})).as_array().unwrap().iter().all(|d| d["texts"] == false));
    assert_eq!(texts("dog", Value::Null)["missing"].as_array().unwrap().len(), 3);
    assert!(e.call("clear", &json!({ "kind": "words" })).is_err());

    // Own languages can be replaced and come back.
    call("languages", json!({ "id": one, "from": "de", "to": "" }));
    let get = || call("dicts", json!({})).as_array().unwrap().iter().find(|d| d["id"] == *one).unwrap().clone();
    assert_eq!((get()["from"].as_str(), get()["own"].clone()), (Some("de"), json!(["en", "ru"])));
    call("refresh", json!({}));
    assert_eq!(get()["from"], "de");
    call("languages", json!({ "id": one }));
    assert_eq!((get()["from"].as_str(), get()["own"].clone()), (Some("en"), Value::Null));

    assert_eq!(call("files", json!({ "id": one })), json!(["d/enru.dsl", "d/enru.dsl.files/a.png", "d/enru_abrv.dsl"]));
}

#[test]
fn a_broken_dictionary_is_not_indexed_at_every_start() {
    let store = Arc::new(Mem::default());
    let mut files = vec![
        ("a.dsl", "#NAME \"A\"\n\ncat\n\tкошка\n"),
        ("lacks files.ifo", "StarDict's dict ifo file\nversion=2.4.2\nbookname=B\nwordcount=1\nidxfilesize=12\nsametypesequence=m\n"),
        ("no articles.xdxf", "<xdxf lang_from=\"ENG\" lang_to=\"RUS\"><full_name>C</full_name></xdxf>"),
    ];
    // Opens the app; `again` is what its button does.
    let open = |files: &[(&'static str, &'static str)], again: bool| {
        let e = Engine::new(Arc::new(Texts(files.to_vec())), store.clone());
        e.call("refresh", &json!({ "quick": true })).unwrap();
        let all = e.call("refresh", &json!({ "again": again })).unwrap().as_array().unwrap().clone();
        let states = all.iter().map(|d| d["state"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        (e, all, states)
    };
    let index = |e: &Engine, d: &Value| e.call("index", &json!({ "id": d["id"] })).unwrap();
    // What is new waits for as long as the reader likes.
    assert_eq!(open(&files, false).2, ["new", "error", "new"]);
    let (e, all, states) = open(&files, false);
    assert_eq!(states, ["new", "error", "new"]);
    assert_eq!((index(&e, &all[0])["state"].clone(), index(&e, &all[2])["state"].clone()), (json!("ready"), json!("error")));
    let (_, all, states) = open(&files, false);
    assert_eq!(states, ["ready", "error", "error"]);
    assert_eq!(all[2]["error"], "damaged file: no articles");
    // Files that it lacked have come.
    files.extend([("lacks files.idx", "word\0\0\0\0\0\0\0\0\u{4}"), ("lacks files.dict", "text")]);
    let (e, all, states) = open(&files, false);
    assert_eq!(states, ["ready", "new", "error"]);
    assert_eq!(index(&e, &all[1])["state"], "ready");
    assert_eq!(open(&files, false).2, ["ready", "ready", "error"]);
    assert_eq!(open(&files, true).2, ["ready", "ready", "new"]);
}

/// Counts how many times files of the user are listed, opened and read.
#[derive(Clone)]
struct Watched(Arc<Texts>, Arc<AtomicUsize>);
impl Vfs for Watched {
    fn list(&self, how: Look) -> Vec<(String, u64)> {
        self.1.fetch_add(1, SeqCst);
        self.0.list(how)
    }
    fn open(&self, path: &str) -> Result<Source> {
        self.1.fetch_add(1, SeqCst);
        Ok(Arc::new(Read(self.0.open(path)?, self.1.clone())))
    }
}
/// Two dictionaries, already indexed, and forms of words.
fn watched() -> (Watched, Arc<Mem>, Value) {
    let files = Texts(vec![
        ("a.dsl", "#NAME \"A (En-Ru)\"\n\ncat\n\t[p]n[/p] кошка\n"),
        ("a_abrv.dsl", "#NAME \"a\"\n\nn\n\tnoun\n"),
        ("b.dsl", "#NAME \"B\"\n\ncats\n\tмюзикл\n"),
        ("en.aff", "SET UTF-8\nSFX S Y 1\nSFX S 0 s .\n"),
        ("en.dic", "1\ncat/S\n"),
    ]);
    let (files, store) = (Watched(Arc::new(files), Default::default()), Arc::new(Mem::default()));
    let e = Engine::new(Arc::new(files.clone()), store.clone());
    for d in e.call("refresh", &Value::Null).unwrap().as_array().unwrap() {
        assert_eq!(e.call("index", &json!({ "id": d["id"] })).unwrap()["state"], "ready");
    }
    let dicts = e.call("dicts", &Value::Null).unwrap();
    (files, store, dicts)
}

#[test]
fn a_start_leaves_dictionaries_alone() {
    let (files, store, dicts) = watched();
    // The answer and how much of the files it took.
    let ask = |e: &Engine, m: &str, a: Value| {
        let before = files.1.load(SeqCst);
        (e.call(m, &a).unwrap(), files.1.load(SeqCst) - before)
    };
    let start = || Engine::new(Arc::new(files.clone()), store.clone());
    let (cats, text) = (json!({ "word": "cats" }), json!({ "id": dicts[0]["id"], "word": "cat" }));
    let e = start();
    e.call("refresh", &Value::Null).unwrap();
    let found = e.call("lookup", &cats).unwrap();
    assert_eq!((found["dicts"].as_array().unwrap().len(), &found["bases"][0]["word"]), (2, &json!("cat")));

    // What is known is enough to find a word. Only an article needs the file.
    let e = start();
    assert_eq!(ask(&e, "refresh", json!({ "quick": true })), (dicts.clone(), 0));
    assert_eq!(ask(&e, "warm", json!({})).1, 0);
    assert_eq!(ask(&e, "lookup", cats.clone()), (found.clone(), 0));
    assert_eq!(ask(&e, "icon", json!({ "id": dicts[0]["id"] })), (Value::Null, 0));
    let (article, looked) = ask(&e, "text", text);
    assert!(article.as_str().unwrap().contains("кошка") && looked > 0);
    // One look at the folder does not open what is there already.
    assert_eq!(ask(&e, "refresh", json!({})), (dicts.clone(), 1));
    assert_eq!(ask(&e, "lookup", cats), (found, 0));
    // The search field is touched before anything is typed.
    let read = store.1.load(SeqCst);
    assert_eq!(ask(&e, "suggest", json!({ "query": "" })).0, json!({ "words": [], "similar": false }));
    assert_eq!(store.1.load(SeqCst), read);

    // An index that is lost is made again.
    let gone = dicts[1]["id"].as_str().unwrap();
    store.0.lock().unwrap().retain(|name, _| !name.starts_with(gone));
    let e = start();
    let states = |v: Value| v.as_array().unwrap().iter().map(|d| d["state"].clone()).collect::<Vec<_>>();
    // That is not known before the first look, and until then the others are searched.
    assert_eq!(states(ask(&e, "refresh", json!({ "quick": true })).0), ["ready", "ready"]);
    assert_eq!(ask(&e, "lookup", json!({ "word": "cat" })).0["dicts"].as_array().unwrap().len(), 1);
    assert_eq!(states(ask(&e, "refresh", json!({})).0), ["ready", "new"]);
    ask(&e, "index", json!({ "id": gone }));
    assert_eq!(ask(&start(), "refresh", json!({ "quick": true })), (dicts, 0));
}

/// Finds a file without going through all of them, and counts how many times they were listed.
struct Finds(Arc<Texts>, AtomicUsize);
impl Vfs for Finds {
    fn list(&self, how: Look) -> Vec<(String, u64)> {
        self.1.fetch_add(1, SeqCst);
        self.0.list(how)
    }
    fn find(&self, path: &str) -> Option<Option<(String, u64)>> {
        Some(self.0.list(Look::Known).into_iter().find(|f| f.0.to_lowercase() == path.to_lowercase()))
    }
    fn open(&self, path: &str) -> Result<Source> {
        self.0.open(path)
    }
}
#[test]
fn an_article_needs_no_list_of_all_files() {
    // The other files are named in another case.
    let texts = vec![("D/One.dsl", "#NAME \"One\"\n\ncat\n\t[p]n[/p] кошка [s]cat.png[/s]\n"), ("D/ONE_abrv.dsl", "#NAME \"a\"\n\nn\n\tnoun\n"), ("D/One.dsl.files/Cat.PNG", "picture")];
    let (texts, store) = (Arc::new(Texts(texts)), Arc::new(Mem::default()));
    let start = |finds: bool| {
        let files = Arc::new(Finds(texts.clone(), AtomicUsize::new(0)));
        (if finds { Engine::new(files.clone(), store.clone()) } else { Engine::new(texts.clone(), store.clone()) }, files)
    };
    let article = |e: &Engine, id: &Value| e.call("article", &json!({ "id": id, "word": "cat" })).unwrap()["html"].as_str().unwrap().to_string();
    let (e, files) = start(true);
    let id = e.call("refresh", &Value::Null).unwrap()[0]["id"].clone();
    e.call("index", &json!({ "id": id })).unwrap();
    let html = article(&e, &id);
    assert!(html.contains("noun") && html.contains("data:image/png"), "{html}");
    assert_eq!(files.1.load(SeqCst), 1);

    let (e, files) = start(true);
    e.wake();
    assert_eq!((article(&e, &id), files.1.load(SeqCst)), (html.clone(), 0));
    // The files that belong to a dictionary are only in the list.
    let all = json!(["D/One.dsl", "D/ONE_abrv.dsl", "D/One.dsl.files/Cat.PNG"]);
    assert_eq!(e.call("files", &json!({ "id": id })).unwrap(), all);
    // Others find the same.
    let (e, _) = start(false);
    e.wake();
    assert_eq!((article(&e, &id), e.call("files", &json!({ "id": id })).unwrap()), (html, all));
}

/// The index of words inside phrases goes as deep as the reader searches, and older files are made over without the
/// dictionary.
#[test]
fn phrases_go_as_deep_as_the_reader() {
    let text = "#NAME \"P\"\n#INDEX_LANGUAGE \"English\"\n#CONTENTS_LANGUAGE \"Russian\"\n\nThe Hot dog\n\tа\nin the big dog house\n\tб\n";
    let files = Arc::new(Texts(vec![("p.dsl", text)]));
    let store = Arc::new(Mem::default());
    let start = || {
        let e = Engine::new(files.clone(), store.clone());
        e.call("refresh", &json!({})).unwrap();
        e
    };
    let ask = |e: &Engine, deep: u64| -> Vec<String> {
        let r = e.call("suggest", &json!({ "query": "dog", "limit": 9, "deep": deep })).unwrap();
        r["words"].as_array().unwrap().iter().filter(|w| w["inner"] == true).map(|w| w["word"].as_str().unwrap().into()).collect()
    };
    let e = start();
    let id = e.call("dicts", &json!({})).unwrap()[0]["id"].clone();
    e.call("index", &json!({ "id": id })).unwrap();
    let name = store.names().into_iter().find(|n| n.ends_with(".inner")).unwrap();
    let file = || store.0.lock().unwrap()[&name].clone();
    assert_eq!(Index::open(Arc::new(file())).unwrap().deep, Some(1));
    assert_eq!(ask(&e, 1), Vec::<String>::new());
    let one = file();
    e.call("fit", &json!({ "deep": 3 })).unwrap();
    assert_eq!(ask(&e, 3), ["The Hot dog", "in the big dog house"]);
    let three = file();
    // As versions up to 0.8.2 have left it. It answers as it is, and the next start makes it over.
    let mut old = IndexBuilder::default();
    for (word, all) in [("The Hot dog", "hot dog|dog"), ("in the big dog house", "the big dog house|big dog house|dog house|house")] {
        all.split('|').zip(1..).for_each(|(tail, n)| old.add_as(tail, word, (n, 0)));
    }
    let old = old.build();
    for (deep, wanted, found) in [(3, &three, 2), (1, &one, 0)] {
        store.put(&name, &old).unwrap();
        store.remove("outlines.inner");
        let e = start();
        assert_eq!(ask(&e, deep).len(), found);
        e.tidy();
        assert_eq!((&file() == wanted, ask(&e, deep).len()), (true, found), "{deep}");
        // There is nothing more to do, and a new start reads what is there now.
        let before = store.1.load(SeqCst);
        e.tidy();
        assert_eq!(store.1.load(SeqCst), before);
        let e = Engine::new(files.clone(), store.clone());
        e.wake();
        assert_eq!(ask(&e, deep).len(), found);
    }
    // A damaged one is made anew.
    store.put(&name, &old[..old.len() / 2]).unwrap();
    store.remove("outlines.inner");
    start().tidy();
    assert!(file() == one);
}

#[test]
fn a_start_reads_the_outlines_of_all_indexes_at_once() {
    let (files, store, dicts) = watched();
    let start = || Engine::new(Arc::new(files.clone()), store.clone());
    // What a new process finds, and how much it reads for that.
    let ask = |e: Engine| {
        let before = store.1.load(SeqCst);
        e.wake();
        let found = ["lookup", "suggest"].map(|m| e.call(m, &json!({ "word": "cats", "query": "ca", "limit": 9, "deep": 1 })).unwrap());
        (found, store.1.load(SeqCst) - before)
    };
    let kinds = ["outlines.words", "outlines.inner"];
    let saved = || kinds.map(|name| store.0.lock().unwrap().get(name).cloned().unwrap_or_default());
    // They are not there until somebody has looked at the folders.
    assert!(saved().iter().all(Vec::is_empty));
    let (found, reads) = ask(start());
    start().call("refresh", &json!({})).unwrap();
    let outlines = saved();
    let (again, fewer) = ask(start());
    assert_eq!(again, found);
    assert!(fewer < reads, "{fewer} {reads}");
    // It can do without them.
    let put = |files: &[Vec<u8>]| kinds.iter().zip(files).for_each(|(name, data)| store.put(name, data).unwrap());
    let [words, inner] = &outlines;
    for bad in [[words[..words.len() / 2].to_vec(), inner[..inner.len() - 1].to_vec()], [inner.clone(), words.clone()], [b"nonsense".to_vec(), vec![]]] {
        put(&bad);
        assert_eq!(ask(start()).0, found);
    }
    // Another index under the same name.
    put(&outlines);
    let mut texts = files.0 .0.clone();
    texts[0].1 = "#NAME \"A (En-Ru)\"\n\ncow\n\t[p]n[/p] кошка\n";
    let files = Arc::new(Texts(texts));
    let e = Engine::new(files.clone(), store.clone());
    e.call("refresh", &json!({})).unwrap();
    e.call("index", &json!({ "id": dicts[0]["id"], "again": true })).unwrap();
    assert!(saved().iter().all(Vec::is_empty));
    e.call("refresh", &json!({})).unwrap();
    assert_ne!(saved(), outlines);
    let e = Engine::new(files, store.clone());
    e.wake();
    let has = |word: &str| e.call("lookup", &json!({ "word": word })).unwrap()["dicts"].as_array().unwrap().iter().any(|d| d["id"] == dicts[0]["id"]);
    assert!(has("cow") && !has("cat"));
}

/// Takes a while to read what was found the last time.
struct Sleepy(Arc<Mem>);
impl Store for Sleepy {
    fn get(&self, name: &str) -> Option<Source> {
        if name == "catalogue.json" {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        self.0.get(name)
    }
    fn put(&self, name: &str, data: &[u8]) -> Result<()> {
        self.0.put(name, data)
    }
    fn remove(&self, name: &str) {
        self.0.remove(name)
    }
}
#[test]
fn two_who_ask_at_the_start_leave_dictionaries_alone() {
    let (files, store, dicts) = watched();
    let e = Engine::new(Arc::new(files.clone()), Arc::new(Sleepy(store)));
    let before = files.1.load(SeqCst);
    std::thread::scope(|s| {
        let both = [(); 2].map(|_| s.spawn(|| e.call("refresh", &json!({ "quick": true })).unwrap()));
        both.into_iter().for_each(|one| assert_eq!(one.join().unwrap(), dicts));
    });
    assert_eq!(files.1.load(SeqCst), before);
}

/// One more file comes, and whoever opens it has to wait for something.
struct Late(AtomicUsize, Barrier);
impl Late {
    const NAME: &str = "mdx/utf16.mdx";
}
impl Vfs for Late {
    fn list(&self, how: Look) -> Vec<(String, u64)> {
        Fixtures.list(how).into_iter().filter(|f| self.0.load(SeqCst) > 0 || f.0 != Self::NAME).collect()
    }
    fn open(&self, path: &str) -> Result<Source> {
        if path == Self::NAME && self.0.swap(2, SeqCst) == 1 {
            self.1.wait();
            self.1.wait();
        }
        Fixtures.open(path)
    }
}
#[test]
fn a_look_at_the_files_knows_of_indexes_made_meanwhile() {
    let files = Arc::new(Late(AtomicUsize::new(0), Barrier::new(2)));
    let e = Engine::new(files.clone(), Arc::new(Mem::default()));
    let ids: Vec<Value> = e.call("refresh", &Value::Null).unwrap().as_array().unwrap().iter().map(|d| d["id"].clone()).collect();
    files.0.store(1, SeqCst);
    std::thread::scope(|s| {
        s.spawn(|| e.call("refresh", &Value::Null).unwrap());
        files.1.wait();
        let one = s.spawn(|| e.call("index", &json!({ "id": ids[0] })).unwrap());
        // It may be over by now, or wait for the other one.
        for _ in 0..10 {
            if one.is_finished() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        files.1.wait();
    });
    let states: Vec<_> = e.call("dicts", &Value::Null).unwrap().as_array().unwrap().iter().map(|d| (d["id"] == ids[0], d["state"] == "ready")).collect();
    assert_eq!(states.len(), ids.len() + 1);
    assert!(states.iter().all(|(indexed, ready)| indexed == ready));
}

#[test]
fn dictionaries_are_indexed_several_at_a_time() {
    let one_by_one = Arc::new(Mem::default());
    engine(one_by_one.clone());
    let together = Arc::new(Mem::default());
    let e = Engine::new(Arc::new(Fixtures), together.clone());
    let ids: Vec<Value> = e.call("refresh", &Value::Null).unwrap().as_array().unwrap().iter().map(|d| d["id"].clone()).collect();
    // Four who all want the same, and one of the dictionaries has gone.
    std::thread::scope(|s| {
        for i in 0..4 {
            let (e, mut ids) = (&e, ids.clone());
            s.spawn(move || {
                let part = ids.len() / 4;
                ids.rotate_left(i * part);
                ids.insert(i, json!("gone"));
                let done = e.call("index_all", &json!({ "ids": ids })).unwrap();
                let done: Vec<_> = done.as_array().unwrap().iter().map(|d| (&d["id"], &d["state"])).collect();
                let ready = json!("ready");
                assert_eq!(done, ids.iter().filter(|id| *id != "gone").map(|id| (id, &ready)).collect::<Vec<_>>());
            });
        }
    });
    let files = |store: &Mem| store.0.lock().unwrap().iter().map(|(name, data)| (name.clone(), data.clone())).collect::<std::collections::BTreeMap<_, _>>();
    let (a, b) = (files(&one_by_one), files(&together));
    assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>());
    a.keys().for_each(|name| assert!(a[name] == b[name], "{name}"));
}

#[test]
fn a_word_from_another_app_is_ready_when_asked_for() {
    let (files, store, dicts) = watched();
    let id = dicts[0]["id"].as_str().unwrap();
    let counted = |f: &mut dyn FnMut()| {
        let before = files.1.load(SeqCst);
        f();
        files.1.load(SeqCst) - before
    };
    let page = |e: &Engine| e.serve("http://x", &format!("/page/{id}/cat?%7B%22dark%22%3Atrue%7D")).unwrap().1;
    let lookup = |e: &Engine, word: &str| e.call("lookup", &json!({ "word": word, "dicts": [id] })).unwrap();
    // The app learns how it is asked.
    let e = Engine::new(Arc::new(files.clone()), store.clone());
    e.call("refresh", &Value::Null).unwrap();
    let (found, article) = (lookup(&e, "cats"), page(&e));
    assert_eq!(found["dicts"][0]["words"], json!(["cat"]));

    let e = Engine::new(Arc::new(files.clone()), store.clone());
    assert!(!e.prompt(None));
    e.expect("cats", "http://x");
    assert_eq!(counted(&mut || assert_eq!((lookup(&e, "cats"), page(&e)), (found.clone(), article.clone()))), 0);
    // Such an answer is good for one time.
    assert!(counted(&mut || assert_eq!((lookup(&e, "cats"), page(&e)), (found.clone(), article.clone()))) > 0);
    assert_eq!(lookup(&e, "dog")["dicts"], json!([]));
    // It may go into the page itself, with the pictures of the dictionaries.
    e.expect("cats", "http://x");
    assert!(!e.missing("cats"));
    let reads = (files.1.load(SeqCst), store.1.load(SeqCst));
    assert!(e.prompt(None) && e.prompt(Some("cats")) && !e.prompt(Some("dog")));
    let first = e.first(Some("cats"), "http://x");
    assert_eq!((files.1.load(SeqCst), store.1.load(SeqCst)), reads);
    assert_eq!(first["dicts"], dicts);
    let (blank, key) = (first["blank"].as_str().unwrap(), format!("{id}\ncat\n{{\"dark\":true}}"));
    let pages = json!({ key: std::str::from_utf8(&article).unwrap().strip_prefix(blank).unwrap() });
    assert_eq!(first["found"], json!({ "word": "cats", "dicts": [id], "answer": found, "icons": { id: null }, "pages": pages }));
    assert_eq!(counted(&mut || assert_eq!(page(&e), article)), 0);
    // When there is no such word, those like it are ready instead.
    let like = json!({ "query": "cst", "limit": 9, "deep": 1, "dicts": [id] });
    let guess = e.call("suggest", &like).unwrap();
    assert_eq!((&guess["similar"], &guess["words"][0]["word"]), (&json!(true), &json!("cat")));
    e.expect("cst", "http://x");
    assert!(e.missing("cst") && !e.missing("cats"));
    let read = store.1.load(SeqCst);
    assert_eq!(e.call("suggest", &like).unwrap(), guess);
    assert_eq!(store.1.load(SeqCst), read);
    // So they are while somebody types, and still when that is sent off.
    let reads = |ready: bool| {
        let before = store.1.load(SeqCst);
        assert_eq!(e.call("suggest", &like).unwrap(), guess);
        assert_eq!(store.1.load(SeqCst) == before, ready);
    };
    e.expect("cats", "http://x");
    reads(false);
    e.guess("cs");
    e.guess("cst");
    reads(true);
    e.expect("cst", "http://x");
    reads(true);
    // Without a word, or with a text to be read, there is nothing to find.
    let read = "a long text ".repeat(9);
    e.expect(&read, "http://x");
    let nothing = json!({ "dicts": dicts, "blank": blank });
    assert_eq!((e.first(None, "http://x"), e.first(Some(&read), "http://x")), (nothing.clone(), nothing));
    // And not after a change of settings.
    e.expect("cats", "http://x");
    e.call("arrange", &json!({ "order": [], "off": [id] })).unwrap();
    assert_eq!(lookup(&e, "cats")["dicts"], json!([]));
    // Unless the word comes from the list of that very dictionary.
    let listed = e.call("lookup", &json!({ "word": "cats", "first": id })).unwrap();
    assert_eq!(listed["dicts"][0]["id"], json!(id));
}

#[test]
fn a_card_has_the_word_and_then_its_base_forms() {
    let files = vec![
        ("both.dsl", "#NAME \"Both\"\n\ngo\n\tидти\nwent\n\tпрошедшее\n"),
        ("base.dsl", "#NAME \"Base\"\n\ngo\n\tходить\n"),
        ("en_US.aff", "SET UTF-8\n"),
        ("en_US.dic", "3\ngo\nwent\nwent st:go\n"),
    ];
    let e = Engine::new(Arc::new(Texts(files)), Arc::new(Mem::default()));
    let call = |m: &str, a: Value| e.call(m, &a).unwrap();
    for d in call("refresh", json!({})).as_array().unwrap() {
        call("index", json!({ "id": d["id"] }));
    }
    let r = call("lookup", json!({ "word": "went" }));
    let mut cards: Vec<_> = r["dicts"].as_array().unwrap().iter().map(|d| (d["name"].as_str().unwrap(), d["words"].clone())).collect();
    cards.sort_by_key(|c| c.0);
    assert_eq!(cards, [("Base", json!(["go"])), ("Both", json!(["went", "go"]))]);
    assert_eq!((&r["word"], &r["bases"]), (&json!("went"), &json!([{ "word": "go", "form": "en_US" }])));
    let both = r["dicts"].as_array().unwrap().iter().find(|d| d["name"] == "Both").unwrap();
    for (method, field) in [("text", ""), ("article", "/html")] {
        let page = call(method, json!({ "id": both["id"], "word": "went\ngo", "look": {} }));
        let page = page.pointer(field).unwrap().as_str().unwrap();
        let (own, base) = (page.find("прошедшее"), page.find("идти"));
        assert!(own.is_some() && own < base, "{page}");
    }
}

#[test]
fn a_word_without_the_marks_comes_after_the_base_form() {
    let files = vec![
        ("both.dsl", "#NAME \"Both\"\n\nFahrt\n\tride\nfahren\n\tdrive\nschon\n\talready\n"),
        ("de.aff", "SET UTF-8\n"),
        ("de.dic", "3\nFahrt\nfahren\nfährt st:fahren\n"),
    ];
    let e = Engine::new(Arc::new(Texts(files)), Arc::new(Mem::default()));
    let call = |m: &str, a: Value| e.call(m, &a).unwrap();
    for d in call("refresh", json!({})).as_array().unwrap() {
        call("index", json!({ "id": d["id"] }));
    }
    // Whoever types no marks may mean either of them, and without a base form the other word is all there is.
    for (asked, words) in [("fährt", json!(["fahren", "fährt"])), ("fahrt", json!(["fahrt", "fahren"])), ("Fahrt", json!(["Fahrt", "fahren"])), ("schön", json!(["schön"]))] {
        assert_eq!(call("lookup", json!({ "word": asked }))["dicts"][0]["words"], words, "{asked}");
    }
}

#[test]
fn a_dictionary_tells_what_a_word_may_be() {
    let files = vec![
        ("de.dsl", "#NAME \"De\"\n\nMacht\n\tpower\nMachen\n\tmaking\nmachen\n\tto make\nEssen\n\tmeal\nessen\n\tto eat\nset\n\ta\nSET\n\tb\nFahrt\n\tride\nfahren\n\tdrive\nMacht…\n\tan ending\nacht\n\teight\nachten\n\tto respect\nächten\n\tto ban\n"),
        ("de.aff", "SET UTF-8\n"),
        ("de.dic", "5\nMacht\nmachen\nmacht st:machen\nfährt st:fahren\nacht st:achten\n"),
    ];
    let e = Engine::new(Arc::new(Texts(files)), Arc::new(Mem::default()));
    let call = |m: &str, a: Value| e.call(m, &a).unwrap();
    for d in call("refresh", json!({})).as_array().unwrap() {
        call("index", json!({ "id": d["id"] }));
    }
    for (asked, names) in [
        ("macht", json!(["machen", "Macht"])),
        // The start of a sentence, or a noun, and then "Essens" is of "Essen" before "essen".
        ("Macht", json!(["Macht", "machen", "Machen"])),
        ("Essen", json!(["Essen", "essen"])),
        ("essen", json!(["essen", "Essen"])),
        ("fährt", json!(["fahren", "Fahrt"])),
        ("acht", Value::Null),
        ("machen", json!(["machen", "Machen"])),
        // `words` say it all.
        ("set", Value::Null),
        ("SET", json!(["SET", "set"])),
    ] {
        assert_eq!(call("lookup", json!({ "word": asked }))["dicts"][0]["names"], names, "{asked}");
    }
}

#[test]
fn phrases_are_found_by_the_base_forms_of_their_words() {
    let files = vec![
        ("a.dsl", "#NAME \"A\"\n\ntake out\n\tвынимать\nlook out\n\tосторожно\nlet the cat out of the bag\n\tпроболтаться\ncat\n\tкошка\n"),
        ("en_US.aff", "SET UTF-8\nSFX S Y 1\nSFX S 0 s .\nSFX G Y 1\nSFX G 0 ting t\n"),
        ("en_US.dic", "5\ntake/S\ntook st:take\ncat/S\nlet/G\nbag/S\n"),
    ];
    let e = Engine::new(Arc::new(Texts(files)), Arc::new(Mem::default()));
    let call = |m: &str, a: Value| e.call(m, &a).unwrap();
    for d in call("refresh", json!({})).as_array().unwrap() {
        call("index", json!({ "id": d["id"] }));
    }
    for (form, base) in [("Took out", "take out"), ("takes  out,", "take out"), ("letting the cats out of the bags", "let the cat out of the bag")] {
        let r = call("lookup", json!({ "word": form }));
        assert_eq!((&r["word"], &r["dicts"][0]["words"]), (&json!(base), &json!([base])), "{form}");
        assert_eq!(r["bases"], json!([{ "word": base, "form": "en_US" }]));
    }
    // The list of words offers it before words that only look alike.
    assert_eq!(call("suggest", json!({ "query": "Took out" }))["words"][0]["word"], "take out");
    // And inside a longer text.
    let r = call("lookup", json!({ "word": "She took out two cats" }));
    let parts: Vec<_> = r["parts"].as_array().unwrap().iter().map(|p| (p["text"].as_str().unwrap(), p["word"].as_str())).collect();
    assert_eq!(parts, [("She", None), ("took out", Some("take out")), ("two", None), ("cats", Some("cat"))]);
}

struct Raw(HashMap<&'static str, Vec<u8>>);
impl Vfs for Raw {
    fn list(&self, _: Look) -> Vec<(String, u64)> {
        self.0.iter().map(|(n, d)| (n.to_string(), d.len() as u64)).collect()
    }
    fn open(&self, path: &str) -> Result<Source> {
        Ok(Arc::new(self.0[path].clone()))
    }
}

#[test]
fn a_phrase_is_found_page_by_page() {
    let mut file = String::from("#NAME \"A\"\n\n");
    // They lie in another order than that of the words, and most that have both words do not have the phrase.
    for i in (0..3000).map(|i| i * 7919 % 3000) {
        let text = if i % 7 == 0 { "a [b]small[/b] house" } else if i % 2 == 0 { "a house so small" } else { "nothing" };
        file += &format!("word{i:04}\n\t{text}\n");
    }
    let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    std::io::Write::write_all(&mut packed, file.as_bytes()).unwrap();
    let files = HashMap::from([("a.dsl", file.into_bytes()), ("b.dsl.dz", packed.finish().unwrap())]);
    let e = Engine::new(Arc::new(Raw(files)), Arc::new(Mem::default()));
    let call = |m: &str, a: Value| e.call(m, &a).unwrap();
    let mut wanted = Vec::new();
    for d in call("refresh", json!({})).as_array().unwrap() {
        assert_eq!(call("index", json!({ "id": d["id"] }))["words"], 3000);
        while call("index_text", json!({ "id": d["id"] }))["done"] != 1 {}
        wanted.extend((0..3000).step_by(7).map(|i| (d["id"].clone(), json!(format!("word{i:04}")))));
    }
    for limit in [1, 7, 40, 10_000] {
        let (mut found, mut next) = (vec![], Value::Null);
        loop {
            let r = call("texts", json!({ "query": "\"Small house\"", "limit": limit, "from": next }));
            let hits = r["hits"].as_array().unwrap();
            assert!(hits.len() <= limit && hits.iter().all(|h| h["text"][1] == "small house"));
            found.extend(hits.iter().map(|h| (h["id"].clone(), h["word"].clone())));
            next = r["next"].clone();
            if next.is_null() {
                break;
            }
        }
        assert!(found == wanted, "{limit}: {} of {}", found.len(), wanted.len());
    }
}

#[test]
fn icons_sounds_and_stray_indexes() {
    let spx = std::fs::read(root().join("sound/tone.spx")).unwrap();
    let e = Engine::new(
        Arc::new(Raw(HashMap::from([
            ("a.dsl", "#NAME \"A\"\n\ncat\n\t[s]cat.spx[/s]\n".into()),
            ("A.BMP", b"BM picture".to_vec()),
            ("cat.spx", spx),
            ("b.dsl", "#NAME \"B\"\n\ncat\n\tb\n".into()),
            (".git/x.index", b"DIRC".to_vec()),
            ("c.index", b"cat\tA\tD\n".to_vec()),
            ("c.dict", b"cat".to_vec()),
            ("b.webp", b"RIFF1234WEBPVP8 ".to_vec()),
            ("D/dict.xdxf", "<xdxf lang_from=\"ENG\" lang_to=\"ENG\" format=\"visual\"><full_name>D</full_name><ar><k>cat</k>d</ar></xdxf>".into()),
            ("D/icon16.png", b"\x89PNG picture".to_vec()),
        ]))),
        Arc::new(Mem::default()),
    );
    let call = |m: &str, a: Value| e.call(m, &a).unwrap();
    let mut ids = HashMap::new();
    for d in call("refresh", json!({})).as_array().unwrap() {
        let d = call("index", json!({ "id": d["id"] }));
        assert_eq!(d["state"], "ready", "{d}");
        ids.insert(d["path"].as_str().unwrap().to_string(), d["id"].clone());
    }
    assert_eq!(ids.len(), 4);
    assert_eq!(call("icon", json!({ "id": ids["a.dsl"] }))["mime"], "image/bmp");
    assert_eq!(call("icon", json!({ "id": ids["b.dsl"] }))["mime"], "image/webp");
    assert_eq!(call("icon", json!({ "id": ids["D/dict.xdxf"] }))["mime"], "image/png");
    assert_eq!(call("icon", json!({ "id": ids["c.index"] })), Value::Null);
    assert_eq!(call("media", json!({ "id": ids["a.dsl"], "name": "cat.spx" }))["mime"], "audio/wav");
}

/// A Slob file without compression, with one article.
fn slob(word: &str, html: &str) -> Vec<u8> {
    let long = |s: &str| [&(s.len() as u32).to_be_bytes()[..], s.as_bytes()].concat();
    let short = |s: &str| [&(s.len() as u16).to_be_bytes()[..], s.as_bytes()].concat();
    let tiny = |s: &str| [&[s.len() as u8][..], s.as_bytes()].concat();
    let list = |item: Vec<u8>| [&1u32.to_be_bytes()[..], &0u64.to_be_bytes(), &item].concat();
    let keys = list([short(word), vec![0; 6], tiny("")].concat());
    let item = [&0u32.to_be_bytes()[..], &long(html)].concat();
    let bins = list([&1u32.to_be_bytes()[..], &[0], &(item.len() as u32).to_be_bytes(), &item].concat());
    let head = [b"!-1SLOB\x1f".to_vec(), vec![0; 16], tiny("utf-8"), tiny(""), vec![0, 1], short("text/html"), 1u32.to_be_bytes().to_vec()].concat();
    let bins_at = head.len() + 16 + keys.len();
    [head, (bins_at as u64).to_be_bytes().to_vec(), ((bins_at + bins.len()) as u64).to_be_bytes().to_vec(), keys, bins].concat()
}

#[test]
fn pictures_from_sites_are_kept() {
    struct One(Vec<u8>);
    impl Vfs for One {
        fn list(&self, _: Look) -> Vec<(String, u64)> {
            vec![("wiki.slob".into(), self.0.len() as u64)]
        }
        fn open(&self, _: &str) -> Result<Source> {
            Ok(Arc::new(self.0.clone()))
        }
    }
    let file = slob("cat", "<img src=\"//u.org/a.png\"><img src=\"http://u.org/b\"><audio><source src=\"//u.org/c.mp3\"></audio>");
    let store = Arc::new(Mem::default());
    let start = || {
        let e = Engine::new(Arc::new(One(file.clone())), store.clone());
        let d = e.call("refresh", &json!({})).unwrap()[0]["id"].clone();
        e.call("index", &json!({ "id": d })).unwrap();
        (e, d)
    };
    let (e, id) = start();
    let missing = |e: &Engine| e.call("pictures", &json!({ "id": id, "word": "cat" })).unwrap();
    assert_eq!(missing(&e), json!(["https://u.org/a.png", "https://u.org/b"]));
    let keep = |url: &str, data: &str| e.call("keep_picture", &json!({ "id": id, "url": url, "data": data }));
    keep("https://u.org/a.png", "iVBORw0KGgo=").unwrap();
    // "<html>": a page about an error instead of a picture.
    assert!(keep("https://u.org/b", "PGh0bWw+").is_err());

    let sound = |url: &str| e.call("far_sound", &json!({ "id": id, "word": "cat", "url": url }));
    assert_eq!(sound("https://u.org/c.mp3").unwrap(), Value::Null);
    keep("https://u.org/c.mp3", "SUQzBAAA").unwrap();
    assert_eq!(sound("https://u.org/c.mp3").unwrap(), json!({ "mime": "audio/mpeg", "data": "SUQzBAAA" }));
    assert!(sound("https://u.org/other.mp3").is_err());

    // They are there after a restart, without the network.
    let (e, _) = start();
    assert_eq!(missing(&e), json!(["https://u.org/b"]));
    let id = id.as_str().unwrap();
    assert!(html(&e, id, "cat").contains("<img src=\"data:image/png;base64,iVBORw0KGgo=\"><img src=\"data:image/svg+xml,"));
    let page = String::from_utf8(e.serve("http://x", &format!("/page/{id}/cat")).unwrap().1.to_vec()).unwrap();
    let address = page.split("<img src=\"").nth(1).unwrap().split('"').next().unwrap();
    let address = address.strip_prefix("http://x").unwrap();
    assert!(address.starts_with("/picture/"), "{address}");
    assert_eq!(e.serve("http://x", address).unwrap().0, "image/png");
    assert!(e.serve("http://x", "/picture/n/../settings").is_none());

    // A drawing from a site gets light in the dark theme, unless that is turned off.
    let drawing = "https://upload.wikimedia.org/d.svg";
    e.call("keep_picture", &json!({ "id": id, "url": drawing, "data": "PHN2Zz48cGF0aC8+PC9zdmc+" })).unwrap();
    let shown = |pictures: bool| {
        let look = json!({ "dark": true, "pictures": pictures });
        let at = e.call("picture_address", &json!({ "url": drawing, "look": look, "served": true })).unwrap();
        String::from_utf8(e.serve("http://x", at.as_str().unwrap()).unwrap().1.to_vec()).unwrap()
    };
    assert_eq!(shown(false), "<svg><path/></svg>");
    assert_ne!(shown(true), "<svg><path/></svg>");

    e.call("forget", &json!({ "id": id })).unwrap();
    assert!(e.serve("http://x", address).is_none());
    assert!(!store.0.lock().unwrap().keys().any(|k| k.ends_with(".picture")));
}

/// A Babylon file is packed as a whole, and an article may stand at its end.
#[test]
fn a_packed_file_is_not_unpacked_for_one_article() {
    struct One(Vec<u8>, Arc<AtomicUsize>, &'static str);
    impl Vfs for One {
        fn list(&self, _: Look) -> Vec<(String, u64)> {
            vec![(self.2.into(), self.0.len() as u64)]
        }
        fn open(&self, _: &str) -> Result<Source> {
            Ok(Arc::new(Read(Arc::new(self.0.clone()), self.1.clone())))
        }
    }
    let mut noise = 1u32;
    let mut text = |len: usize| -> Vec<u8> {
        let mut letter = || { noise = noise.wrapping_mul(1664525).wrapping_add(1013904223); b'a' + (noise >> 24) as u8 % 26 };
        (0..len).map(|_| letter()).collect()
    };
    // The picture of the dictionary and its encoding come before the articles.
    let mut data = b"\x13\0\x0c\0\x0bBM picture\x73\0\x1aB".to_vec();
    for i in 0..120u32 {
        let (word, text) = (format!("word{i}"), text(50_000));
        let entry = [&[word.len() as u8], word.as_bytes(), &50_000u16.to_be_bytes(), &text].concat();
        data.push(1 << 4 | 1);
        data.extend((entry.len() as u16).to_be_bytes());
        data.extend(entry);
    }
    let mut z = flate2::write::GzEncoder::new(b"\x12\x34\0\x02\0\x06".to_vec(), flate2::Compression::fast());
    std::io::Write::write_all(&mut z, &data).unwrap();
    let (file, reads) = (z.finish().unwrap(), Arc::new(AtomicUsize::new(0)));

    let store = Arc::new(Mem::default());
    let new = || Engine::new(Arc::new(One(file.clone(), reads.clone(), "a.bgl")), store.clone());
    let places = || store.0.lock().unwrap().keys().find(|k| k.ends_with(".gzip")).cloned();
    let read = |e: &Engine, word: &str| {
        let id = e.call("refresh", &json!({ "quick": true })).unwrap()[0]["id"].as_str().unwrap().to_string();
        let before = reads.load(SeqCst);
        let html = html(e, &id, word);
        assert!(html.contains(&format!("<h3>{word}</h3>")) && html.len() > 50_000, "{word}");
        reads.load(SeqCst) - before
    };
    let e = new();
    let id = e.call("refresh", &Value::Null).unwrap()[0]["id"].clone();
    assert_eq!(e.call("index", &json!({ "id": id })).unwrap()["words"], 120);
    assert_eq!(e.call("icon", &json!({ "id": id })).unwrap()["mime"], "image/bmp");
    let kept = places().unwrap();

    // The next run knows where to begin.
    let (e, all) = (new(), file.len() / (64 << 10));
    let few = read(&e, "word119");
    assert!(few < all / 2, "{few} reads of {all}");
    assert!(read(&e, "word0") < 5);

    // An older version did not write that down: the article is there all the same, and it is made up for.
    store.remove(&kept);
    let e = new();
    assert!(read(&e, "word119") > all * 3 / 4);
    assert!(places().is_none());
    e.tidy();
    let made = store.0.lock().unwrap()[&kept].clone();
    assert!(read(&e, "word2") < all / 2);
    // The same for a dictionary that nobody has used yet, and nothing is done twice.
    store.remove(&kept);
    let e = new();
    e.call("refresh", &json!({ "quick": true })).unwrap();
    e.tidy();
    assert_eq!(store.0.lock().unwrap()[&kept], made);
    let before = reads.load(SeqCst);
    e.tidy();
    assert_eq!(reads.load(SeqCst), before);

    e.call("forget", &json!({ "id": id })).unwrap();
    assert!(places().is_none());

    // To open a Lingvo file in a plain gzip takes all of it, so that is enough.
    let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    std::io::Write::write_all(&mut z, format!("#NAME \"D\"\n\nend\n\tlast {}", String::from_utf8(text(3_000_000)).unwrap()).as_bytes()).unwrap();
    let file = z.finish().unwrap();
    let new = || Engine::new(Arc::new(One(file.clone(), reads.clone(), "a.dsl.dz")), store.clone());
    let e = new();
    let id = e.call("refresh", &Value::Null).unwrap()[0]["id"].as_str().unwrap().to_string();
    assert_eq!(e.call("index", &json!({ "id": id })).unwrap()["state"], "ready");
    store.remove(&places().unwrap());
    let e = new();
    e.call("refresh", &json!({ "quick": true })).unwrap();
    assert!(html(&e, &id, "end").contains("last ") && places().is_some());
}

#[test]
fn an_article_opens_only_what_it_needs() {
    /// Remembers what was opened. One of the files may be out of reach.
    struct Files(Vec<(&'static str, Vec<u8>)>, Arc<Mutex<Vec<String>>>, &'static str);
    impl Vfs for Files {
        fn list(&self, _: Look) -> Vec<(String, u64)> {
            self.0.iter().map(|(name, data)| (name.to_string(), data.len() as u64)).collect()
        }
        fn open(&self, path: &str) -> Result<Source> {
            self.1.lock().unwrap().push(path.into());
            match self.0.iter().find(|f| f.0 == path && path != self.2) {
                Some(f) => Ok(Arc::new(f.1.clone())),
                None => Err(Error::Io(std::io::ErrorKind::PermissionDenied.into())),
            }
        }
    }
    let mdict = |name| std::fs::read(root().join("mdx").join(name)).unwrap();
    let all = vec![
        ("plain.mdd", mdict("plain.mdd")),
        ("plain.mdx", mdict("plain.mdx")),
        ("s.dict", b"text".to_vec()),
        ("s.idx", b"word\0\0\0\0\0\0\0\0\x04".to_vec()),
        ("s.ifo", b"StarDict's dict ifo file\nversion=2.4.2\nbookname=S\nwordcount=1\nidxfilesize=13\nsametypesequence=m\n".to_vec()),
        ("s.syn", b"wort\0\0\0\0\0".to_vec()),
    ];
    let store = Arc::new(Mem::default());
    let start = |lost| {
        let opened = Arc::new(Mutex::new(vec![]));
        (Engine::new(Arc::new(Files(all.clone(), opened.clone(), lost)), store.clone()), opened)
    };
    let ids = |e: &Engine, how: Value| {
        let all = e.call("refresh", &how).unwrap();
        ["plain.mdx", "s.ifo"].map(|path| all.as_array().unwrap().iter().find(|d| d["path"] == path).unwrap()["id"].as_str().unwrap().to_string())
    };
    let index = |e: &Engine, id: &str| {
        let d = e.call("index", &json!({ "id": id })).unwrap();
        (d["state"].as_str().unwrap().to_string(), d["words"].clone())
    };

    // A list of words that cannot be read is an error, not an empty dictionary.
    let (e, _) = start("s.idx");
    assert_eq!(index(&e, &ids(&e, json!({}))[1]).0, "error");
    let (e, _) = start("");
    let [m, s] = ids(&e, json!({ "again": true }));
    assert_eq!(index(&e, &s), ("ready".into(), json!(2)));
    assert_eq!(index(&e, &m).0, "ready");
    // The main file of the second one only tells about the others.
    let bodies: Vec<_> = e.call("dicts", &json!({})).unwrap().as_array().unwrap().iter().map(|d| (d["path"].clone(), d["body"].clone())).collect();
    assert_eq!(bodies, [(json!("plain.mdx"), json!(mdict("plain.mdx").len())), (json!("s.ifo"), json!(4))]);

    for lost in ["", "s.idx"] {
        let (e, opened) = start(lost);
        let taken = || std::mem::take(&mut *opened.lock().unwrap());
        ids(&e, json!({ "quick": true }));
        assert!(taken().is_empty());
        assert!(html(&e, &s, "wort").contains("text"));
        assert_eq!(taken(), ["s.ifo", "s.dict"]);
        assert!(html(&e, &m, "WORD0001").contains("article 1<"));
        assert_eq!(taken(), ["plain.mdx"]);
        assert!(e.call("media", &json!({ "id": m, "name": "sound://uk/c.mp3" })).is_ok());
        assert_eq!(taken(), ["plain.mdd"]);

        // Later the next words find them open.
        let (e, opened) = start(lost);
        ids(&e, json!({ "quick": true }));
        e.tidy();
        let taken = || std::mem::take(&mut *opened.lock().unwrap());
        assert_eq!(taken(), ["plain.mdx", "s.ifo", "s.dict"]);
        html(&e, &s, "wort");
        html(&e, &m, "WORD0001");
        e.tidy();
        assert!(taken().is_empty());
    }
}
