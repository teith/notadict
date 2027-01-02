//! Experiments on related words of all dictionaries together, see docs/SHARED.md:
//! `shared dump <folder> <cache> <out> [--part=<i>/<n>]`: makes the files of each dictionary anew and writes out all that it says;
//! `shared ask <folder> <cache> <words> <out> [--sets=<file>] [--plain] [--part=<i>/<n>]`: what the app answers now, for lines of a language and a
//! word; `plain`: only the common lists, not what each dictionary has by itself;
//! `shared letters <dump> <plan> <words> <out>`: what the letters alone tell of pairs of words in a joined list;
//! `shared prepare <folder> <cache> [--mode=<0|1|2>] [--part=<i>/<n>]`: makes the files of all dictionaries and tells what that costs: 0 as the app
//! does, 1 with texts that a single article has, 2 with the texts themselves;
//! `shared texts <folder> <cache> <out> <name>…`: the texts of all articles of some dictionaries;
//! `shared dicts <folder> <cache> [<out>]`: only the languages of the dictionaries, as `dump` writes them, for owndicts.py, or printed line by line;
//! `shared weave <folder> <cache> <word>…`: the webs as the app makes them, and its lists before and after.
//!
//! `shared web <folder> <cache> <dicts> <out> --langs=deu,fra [--asked=<words>] [--models=<folder>] [--rounds=<n>] [--threads=<n>] [--knobs=<name>:<number>,…] [--why]`:
//! one web of all dictionaries for each language, out of the files that they have. `dicts` has lines of a name, the language of its words, that
//! of its translations, two more columns and a weight, and for trials how many entries away its articles stand. Without models
//! it writes what these are learned from, with `why` what other languages say for the words in the lists, with `--who=<word>,…` only which
//! dictionaries have these words, and what languages all are taken for, with `--few=1a,1b,30a,…` a web for each language and each number of its
//! dictionaries, picked by the letter, in folders of these names (`m`: one dictionary that explains the words in their own language), and with
//! `--list=1` nothing but the words of each language;
//! `shared shown <folder> <cache> <words> <out>`: the words of one root that the app shows for lines of a language and a word, with the webs
//! of the cache: where each stands, `old` for the list without webs, at which place, and how likely the web calls it;
//! `shared abroad <folder> <cache> <words> <out> [--why]`: the words of one origin in other languages that the app shows for lines of a language and
//! a word, with the language of each, how likely it is, and how many dictionaries translate the one by the other and how many name it, with `why`
//! also which;
//! `shared stated <folder> <cache> <language> <word>…`: what each dictionary of the language states of the origins of these words;
//! `shared translations <folder> <cache> <out> [--most=<n>]`: words of different languages that dictionaries translate by one another, so many of
//! each two languages at most;
//! `shared elsewhere <folder> <cache> [--asked=<words> --out=<files>] [--trees=<file> --to=<folder>]`: what other languages say of the words in the webs of the
//! cache: of the rows of these words, lines of a language and a word, or so many of each language, the pairs in `<files>.tsv` and the numbers in
//! `<files>.x`; with lines of a language and a file of trees the webs once more, as these trees judge them;
//! `shared circles <cache> <words> <out>`: the lists of these words out of the webs alone, with all that the webs know of the words in each among each
//! other;
//! `shared two <folder> <cache> <word> <word>…`: what the app says of the first word beside each of the others;
//! `shared nest <folder> <cache> <shown> <made> <out> [--trees=<folder>] [--none=<odds>] [--some=<n>]`: the lists that `shown` has written as nests,
//! where each word stands below the one that it is made of: numbers to teach with, or with trees how often they are right. `made`: what
//! `research/shared/origins` says of these words;
//! `shared tongues <folder> <cache> <words> <out>`: for lines of a language and a word, which languages it may be of: for each how many dictionaries have
//! it, how many there are, and whether the web has it as a word (2), as a form of one (1) or not; then those that the app shows;
//! `shared pieces <words> <pairs> <out>`: what the pieces that a list of words is made of say of pairs;
//! `shared near <file of a web> <folder of models> <word>…`: the relatives of a word;
//! `shared words <file of a web>`: its words;
//! `shared believed <cache> <words> <out>`: all that the webs of the cache believe of these words, lines of a language and a word: each relative as a
//! question finds it and as it stands in the row, with what dictionaries state of the two and how many have it;
//! `shared row <file of a web> <word>…`: how many words these were laid beside, and how likely they are akin;
//! `shared sizes <file of a web>`: how many relatives the words have that few dictionaries know, and those that many do, and how many of their rows are long;
//! `shared paths <file of a web> <word> <word>…`: what the web believes of the first word and each of the others, and which words lead from the one to the
//! other;
//! `shared paronyms <cache> <pairs> <out> [--folds=<file>]`: what the webs of the cache make of pairs of words that look alike, see
//! `research/shared/paronyms`, with lines of a language and a file of trees in place of those of the app for what a third word leads to, and with
//! `--said=1` how surely dictionaries name the one in the article about the other, and one origin for both, before what the webs make of them;
//! `shared led <cache> <pairs> <out>`: for lines of a language and two words what they are forms of, and through which words the web comes from the one
//! to the other;
//! `shared heads <cache> [--asked=<n> --out=<files>] [--trees=<file> --to=<folder>] [--langs=<lang>,…]`: what the best known words of two families say of
//! them, numbers of the rows of so many words of each language, or the webs once more as trees judge them; `shared headsof <web> <word> <word>…` tells
//! it of single pairs;
//! `shared ways <cache> <words> <out>`: the numbers of all that the webs bring for these words through third words, see `research/shared/webs`;
//! `shared times <cache> <words>`: how long these questions take;
//! `shared lists <folder with webs> <words> <folder of models> <out>`: the lists of `web` once more, by other trees for the second step and the order.
//!
//! `OFF=<id>,…` in the environment switches these dictionaries off, as a reader does, and all others on. The cache keeps that.

use dict_core::{related::{self, family::{self, letters, Headwords, Learner, Words}, origins::Stated, pieces::Pieces, shared, ties, twins, web}, Engine, Error, Look, Result, Source, Store, Vfs};
use flate2::{write::GzEncoder, Compression};
use serde_json::{json, Value};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    collections::{HashMap, HashSet},
    fs::File,
    io::{BufRead, BufWriter, Read, Write},
    path::{Path, PathBuf},
    sync::{atomic::{AtomicUsize, Ordering}, Arc, Mutex, OnceLock},
    time::Instant,
};

struct Dir(PathBuf);
fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, u64)>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(m) = std::fs::metadata(e.path()) else { continue };
        if m.is_dir() {
            walk(root, &e.path(), out);
        } else {
            out.push((e.path().strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), m.len()));
        }
    }
}
impl Vfs for Dir {
    fn list(&self, _: Look) -> Vec<(String, u64)> {
        let mut out = vec![];
        walk(&self.0, &self.0, &mut out);
        out
    }
    fn open(&self, path: &str) -> Result<Source> {
        Ok(Arc::new(File::open(self.0.join(path)).map_err(Error::Io)?))
    }
}
impl Store for Dir {
    fn get(&self, name: &str) -> Option<Source> {
        Some(Arc::new(File::open(self.0.join(name)).ok()?))
    }
    fn put(&self, name: &str, data: &[u8]) -> Result<()> {
        Ok(std::fs::write(self.0.join(name), data)?)
    }
    fn remove(&self, name: &str) {
        let _ = std::fs::remove_file(self.0.join(name));
    }
    /// `FREE=900` makes a phone of it that has so many MB for us.
    fn free(&self) -> Option<u64> {
        let all = std::env::var("FREE").ok()?.parse::<u64>().ok()? << 20;
        Some(all.saturating_sub(NOW.load(Ordering::Relaxed) as u64))
    }
}

/// Counts the memory that is taken: how much there is now, and the most there was since the last look.
struct Counted;
static NOW: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let now = NOW.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        if now > MOST.load(Ordering::Relaxed) {
            MOST.fetch_max(now, Ordering::Relaxed);
        }
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        NOW.fetch_sub(l.size(), Ordering::Relaxed);
        System.dealloc(p, l)
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let now = NOW.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        MOST.fetch_max(now, Ordering::Relaxed);
        System.alloc_zeroed(l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        if size >= l.size() {
            let now = NOW.fetch_add(size - l.size(), Ordering::Relaxed) + size - l.size();
            MOST.fetch_max(now, Ordering::Relaxed);
        } else {
            NOW.fetch_sub(l.size() - size, Ordering::Relaxed);
        }
        System.realloc(p, l, size)
    }
}
#[global_allocator]
static MEMORY: Counted = Counted;

type Out = GzEncoder<BufWriter<File>>;
fn packed(path: &Path) -> Out {
    GzEncoder::new(BufWriter::new(File::create(path).unwrap()), Compression::fast())
}

/// What the pieces of the words in a list say of pairs, as numbers.
fn pieces(words: &str, pairs: &str, out: &str) {
    let of = |w: &str| w.encode_utf16().collect::<Vec<u16>>();
    let words: Vec<Vec<u16>> = std::fs::read_to_string(words).unwrap().lines().map(of).collect();
    let t = Instant::now();
    let p = Pieces::learn(&words.iter().map(|w| &w[..]).collect::<Vec<_>>());
    let learned = t.elapsed();
    let text = p.write();
    let mut z = GzEncoder::new(vec![], Compression::new(6));
    z.write_all(text.as_bytes()).unwrap();
    let (size, t) = (z.finish().unwrap().len(), Instant::now());
    let p = Pieces::read(&text).unwrap();
    let read = t.elapsed();
    let (mut to, t, mut n) = (BufWriter::new(File::create(out).unwrap()), Instant::now(), 0);
    for l in std::fs::read_to_string(pairs).unwrap().lines() {
        let (a, b) = l.split_once('\t').map(|(a, b)| (of(a), of(b))).unwrap();
        p.numbers(&p.word(&a), &p.word(&b)).iter().for_each(|x| to.write_all(&x.to_le_bytes()).unwrap());
        n += 1;
    }
    println!("{} words learned in {learned:.1?}, {size} bytes read in {read:.1?}, {n} pairs in {:.1?}", words.len(), t.elapsed());
}

/// The relatives of words with all that their webs know of these among each other: a line of the language, the word and how many follow, then for
/// each of them, the word itself first, its name, how likely it is, how likely it was by itself, how many dictionaries have it and how many speak of
/// it, and the others that are in its row, by their places.
/// Lines of a language and a file of trees, for trials that no trees shall know the language of.
fn folds_of(flag: &dyn Fn(&str) -> Option<String>) -> HashMap<String, shared::Trees> {
    flag("--folds").map_or_else(HashMap::new, |f| std::fs::read_to_string(f).unwrap().lines().filter_map(|l| l.split_once('\t')).map(|(l, f)| (l.to_string(), shared::Trees::read(&std::fs::read_to_string(f).unwrap()).unwrap())).collect())
}
fn circles(cache: &str, words: &str, out: &Path, flag: &dyn Fn(&str) -> Option<String>) {
    knobs(flag);
    let text = std::fs::read_to_string(words).unwrap();
    let mut asked: std::collections::BTreeMap<&str, Vec<&str>> = Default::default();
    text.lines().filter_map(|l| l.split_once('\t')).for_each(|(l, w)| asked.entry(l).or_default().push(w.split('\t').next().unwrap()));
    let least: f32 = flag("--least").map_or(0.3, |n| n.parse().unwrap());
    let models = flag("--models").map(|dir| shared::Trees::read(&std::fs::read_to_string(Path::new(&dir).join("all.2.txt")).unwrap()).unwrap());
    let folds = folds_of(flag);
    let own = shared::Trees::own();
    let mut to = BufWriter::new(File::create(out).unwrap());
    for (lang, words) in asked {
        let Ok(file) = File::open(format!("{cache}/web-{lang}.web")) else { continue };
        let web = web::Web::open(Arc::new(file)).unwrap();
        let next = AtomicUsize::new(0);
        let found: Mutex<Vec<(usize, String)>> = Mutex::default();
        std::thread::scope(|s| {
            for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
                s.spawn(|| loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(word) = words.get(i) else { break };
                    let key = key_of(lang, word);
                    let Some(row) = web.near(&key, None, folds.get(lang).or(models.as_ref()).unwrap_or(&own[1]), Some(&own[2]), least) else { continue };
                    let all: Vec<String> = std::iter::once(key.clone()).chain(row.iter().map(|r| r.word.clone())).collect();
                    let mut lines = format!("{lang}\t{word}\t{}\n", all.len());
                    for (j, (w, known)) in all.iter().zip(web.among(&all)).enumerate() {
                        let (p, before) = if j == 0 { (1.0, 1.0) } else { (row[j - 1].likely, row[j - 1].x[1]) };
                        let (heard, near) = known.unwrap_or_default();
                        let near: Vec<String> = near.iter().map(|(k, p)| format!("{k}:{p:.3}")).collect();
                        // How many relatives it has at all, those that are sure and those that are likely.
                        let kin = web.number(w).and_then(|n| web.kin(n)).unwrap_or_default();
                        let [sure, half] = [0.9, 0.5].map(|least| kin.iter().filter(|k| k.1 >= least).count());
                        lines += &format!("{w}\t{p:.4}\t{before:.4}\t{}\t{}\t{sure}\t{half}\t{}\n", heard[0], heard[1], near.join(" "));
                    }
                    found.lock().unwrap().push((i, lines));
                });
            }
        });
        let mut found = found.into_inner().unwrap();
        found.sort();
        found.iter().for_each(|f| to.write_all(f.1.as_bytes()).unwrap());
    }
}
fn main() {
    let (flags, rest): (Vec<String>, Vec<String>) = std::env::args().skip(1).partition(|a| a.starts_with("--"));
    let flag = |name: &str| flags.iter().find_map(|f| f.strip_prefix(name)).map(|v| v.trim_start_matches('=').to_string());
    let rest: Vec<&str> = rest.iter().map(|s| s.as_str()).collect();
    match rest[..] {
        ["dump", dir, cache, out] => dump(dir, cache, Path::new(out), part_of(flag("--part"))),
        ["ask", dir, cache, words, out] => ask(dir, cache, words, Path::new(out), flag("--sets"), flag("--plain").is_none(), part_of(flag("--part"))),
        ["prepare", dir, cache] => prepare(dir, cache, flag("--mode").map_or(0, |m| m.parse().unwrap()), part_of(flag("--part"))),
        // How well the letters of two words go together that stand in each line of the file.
        ["between", pairs] => {
            let table = dict_core::related::abroad::Letters::own();
            for l in std::fs::read_to_string(pairs).unwrap().lines() {
                let (a, b) = l.split_once('\t').unwrap();
                println!("{l}\t{:.3}", table.odds(&shared::plain_text(a), &shared::plain_text(b)).unwrap_or(-99.0));
            }
        }
        ["letters", dump, plan, words, out] => letters_of(Path::new(dump), plan, words, Path::new(out)),
        ["dicts", dir, cache, out] => dicts(dir, cache, Path::new(out)),
        ["texts", dir, cache, out, ..] => texts(dir, cache, Path::new(out), &rest[4..]),
        ["web", dir, cache, dicts, out] => web(dir, cache, dicts, out, &flag),
        ["near", file, models, ..] => near(file, models, &rest[3..]),
        // With how many dictionaries have each of them, in some steps.
        // How long the rows are of words that so many dictionaries have.
        ["sizes", file] => {
            let web = web::Web::open(Arc::new(File::open(file).unwrap())).unwrap();
            let known = web.known(4).unwrap();
            let rows: Vec<usize> = web.parts(4, |p| p.ends.iter().scan(0, |last, end| Some((*end - std::mem::replace(last, *end)) as usize)).collect::<Vec<_>>()).unwrap().concat();
            println!("{} words, {} relatives, {} MB\nbooks words relatives, of them in rows from 300, from 1000 | rows from 300, from 1000", known.len(), rows.iter().sum::<usize>(), web.bytes() >> 20);
            for (from, to) in [(0, 1), (2, 2), (3, 4), (5, 8), (9, 16), (17, 32), (33, 255)] {
                let of: Vec<usize> = known.iter().zip(&rows).filter(|(k, _)| (from..=to).contains(*k)).map(|x| *x.1).collect();
                let all = |least: usize| of.iter().filter(|n| **n >= least).sum::<usize>();
                println!("{from}-{to}: {} {} {} {} | {} {}", of.len(), all(0), all(300), all(1000), of.iter().filter(|n| **n >= 300).count(), of.iter().filter(|n| **n >= 1000).count());
            }
        }
        ["believed", cache, words, out] => believed(cache, words, Path::new(out), &flag),
        ["row", file, ..] => {
            let web = web::Web::open(Arc::new(File::open(file).unwrap())).unwrap();
            for word in &rest[2..] {
                let w = web.number(word).unwrap();
                let mut all = web.kin_said(w).unwrap();
                all.sort_by(|a, b| b.1.total_cmp(&a.1));
                let from = |p: f32| all.iter().filter(|r| r.1 >= p).count();
                println!("{word} ({} books): {} in the row, {} from .95, {} from .9, {} from .8, {} from .5, {} from .1", web.books(w).unwrap(), all.len(), from(0.95), from(0.9), from(0.8), from(0.5), from(0.1));
                let mut books: Vec<usize> = all.iter().map(|r| web.books(r.0).unwrap()).collect();
                books.sort_unstable();
                println!("    books of these: a tenth {}, half {}, nine tenths {}", books[books.len() / 10], books[books.len() / 2], books[books.len() * 9 / 10]);
                let some = |x: &[(u32, f32, [f32; 2])]| x.iter().map(|r| format!("{}({},{:.2})", web.word(r.0).unwrap(), web.books(r.0).unwrap(), r.1)).collect::<Vec<_>>().join(" ");
                println!("    first {}\n    last {}", some(&all[..all.len().min(12)]), some(&all[all.len().saturating_sub(25)..]));
            }
        }
        ["words", file] => {
            let web = web::Web::open(Arc::new(File::open(file).unwrap())).unwrap();
            let (words, known) = (web.words(4).unwrap(), web.known(4).unwrap());
            let mut out = BufWriter::new(std::io::stdout().lock());
            (0..words.len()).for_each(|i| writeln!(out, "{}\t{}", shared::plain_text(&String::from_utf16_lossy(words.get(i))), known[i]).unwrap());
        }
        ["paths", file, word, ..] => paths(file, word, &rest[3..]),
        // All changes of the roots of a language.
        ["grades", dir, cache, lang] => {
            let engine = engine(dir, cache);
            let since = std::time::Instant::now();
            call(&engine, "refresh", Value::Null);
            let all = call(&engine, "related_grades", json!({ "lang": lang }));
            eprintln!("{:?}", since.elapsed());
            for c in all.as_array().unwrap() {
                let text = |v: &Value| v.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect::<Vec<_>>();
                let pairs: Vec<String> = c["pairs"].as_array().unwrap().iter().map(|p| text(p).join("~")).collect();
                println!("{}\t{}\t{}\t{}", if c["vowels"] == true { "vowel" } else { "consonant" }, text(&c["turn"]).join(" ~ "), c["roots"], pairs.join(", "));
            }
        }
        // What answers to what in words of one origin of two languages, or which other languages have something to say.
        ["sounds", dir, cache, lang, ..] => {
            let engine = engine(dir, cache);
            call(&engine, "refresh", Value::Null);
            let since = std::time::Instant::now();
            let all = match rest.get(4) {
                Some(other) => call(&engine, "related_sounds", json!({ "lang": lang, "other": other })),
                None => call(&engine, "sound_langs", json!({ "lang": lang })),
            };
            eprintln!("{:?}", since.elapsed());
            let text = |v: &Value| v.as_str().unwrap_or("?").to_string();
            for a in all.as_array().unwrap() {
                let Some(place) = a["place"].as_u64() else { print!("{} ", text(a)); continue };
                let two = |v: &Value| v.as_array().unwrap().iter().map(text).map(|t| if t.is_empty() { "–".into() } else { t }).collect::<Vec<_>>();
                let pairs: Vec<String> = a["pairs"].as_array().unwrap().iter().map(|p| two(p).join("~")).collect();
                println!("{}\t{}\t{}/{}\t{}\t{}\t{}", ["before", "vowel", "after"][place as usize], two(&a["two"]).join(" ~ "), a["roots"], a["of"], a["sure"], pairs.join(", "), if a["usual"] == true { "usual" } else { "" });
            }
        }
        // Words of one meaning in two languages, for a judge, and what the trees get to know of them: of each two that are named, "de-en", or of each
        // language and those `near` others that it has the most in common with. Every so many of them, if there are more than `most`.
        ["sound-pairs", dir, cache, ..] => {
            let engine = engine(dir, cache);
            call(&engine, "refresh", Value::Null);
            let number = |name: &str, other: usize| flag(name).and_then(|n| n.parse().ok()).unwrap_or(other);
            let (most, near) = (number("--most", usize::MAX), number("--near", 6));
            let langs = |of: &str| call(&engine, "sound_langs", json!({ "lang": of })).as_array().unwrap().iter().map(|l| l.as_str().unwrap().to_string()).collect::<Vec<_>>();
            let named: std::collections::BTreeSet<(String, String)> = match &rest[3..] {
                [] => langs("en").into_iter().chain(["en".to_string()]).flat_map(|a| langs(&a).into_iter().take(near).map(move |b| if a < b { (a.clone(), b) } else { (b, a.clone()) })).collect(),
                named => named.iter().map(|two| two.split_once('-').unwrap()).map(|(a, b)| (a.to_string(), b.to_string())).collect(),
            };
            for (a, b) in named {
                let all = call(&engine, "sound_pairs", json!({ "lang": a, "other": b }));
                let all = all.as_array().unwrap();
                for p in all.iter().step_by(all.len().div_ceil(most).max(1)) {
                    let numbers: Vec<String> = p[2].as_array().unwrap().iter().map(|x| ((x.as_f64().unwrap() * 1000.0).round() / 1000.0).to_string()).collect();
                    println!("{a}\t{}\t{b}\t{}\t{}", p[0].as_str().unwrap(), p[1].as_str().unwrap(), numbers.join("\t"));
                }
                eprintln!("{a}-{b} {}", all.len());
            }
        }
        ["led", cache, pairs, out] => led(cache, pairs, out),
        ["times", cache, words] => {
            knobs(&flag);
            times(cache, words)
        }
        ["paronyms", cache, pairs, out] => paronyms(cache, pairs, Path::new(out), &flag),
        ["lists", webs, words, models, out] => lists(Path::new(webs), words, Path::new(models), Path::new(out)),
        ["weave", dir, cache, ..] => {
            knobs(&flag);
            weave(dir, cache, &rest[3..], true)
        }
        ["asked", dir, cache, ..] => weave(dir, cache, &rest[3..], false),
        ["shown", dir, cache, words, out] => shown(dir, cache, words, Path::new(out)),
        ["two", dir, cache, ..] => two(dir, cache, &rest[3..]),
        ["tongues", dir, cache, words, out] => tongues(dir, cache, words, Path::new(out)),
        ["abroad", dir, cache, words, out] => abroad(dir, cache, words, Path::new(out), &flag),
        ["stated", dir, cache, lang, ..] => stated(dir, cache, lang, &rest[4..]),
        ["translations", dir, cache, out] => {
            *shared::DONE.lock().unwrap() = Some(done);
            let e = engine(dir, cache);
            call(&e, "refresh", Value::Null);
            println!("{}", call(&e, "translations", json!({ "path": out, "most": flag("--most").map(|n| n.parse::<u64>().unwrap()) })));
        }
        ["elsewhere", dir, cache] => {
            knobs(&flag);
            *shared::DONE.lock().unwrap() = Some(done);
            let e = engine(dir, cache);
            call(&e, "refresh", Value::Null);
            let t = Instant::now();
            println!("{}", call(&e, "elsewhere", json!({ "asked": flag("--asked"), "out": flag("--out"), "least": flag("--least").map(|n| n.parse::<f64>().unwrap()), "trees": flag("--trees"), "to": flag("--to"), "threads": flag("--threads").map(|n| n.parse::<u64>().unwrap()) })));
            println!("{:.1?}, {} MB at most", t.elapsed(), MOST.load(Ordering::Relaxed) >> 20);
        }
        ["pieces", words, pairs, out] => pieces(words, pairs, out),
        ["heads", cache] => heads(cache, &flag),
        ["ways", cache, words, out] => {
            knobs(&flag);
            ways(cache, words, out, flag("--pairs").map(|f| judged(&f)).unwrap_or_default())
        }
        ["headsof", file, word, ..] => {
            let web = web::Web::open(Arc::new(File::open(file).unwrap())).unwrap();
            let heads = related::heads::Heads::read(&web, 4).unwrap();
            knobs(&flag);
            let w = web.number(word).unwrap();
            let trees = flag("--trees").map(|f| shared::Trees::read(&std::fs::read_to_string(f).unwrap()).unwrap());
            for o in &rest[3..] {
                let c = web.number(o).unwrap();
                let Some((a, place)) = heads.pair(w, c) else {
                    println!("{word} {o}: no look has laid them beside each other");
                    continue;
                };
                let x = heads.numbers(a, place, &mut Default::default());
                let p = 1.0 / (1.0 + (-x[0]).exp());
                let [one, two] = heads.families(w, c).map(|f| f.iter().map(|m| format!("{}({})", web.word(*m).unwrap(), web.books(*m).unwrap())).collect::<Vec<_>>().join(" "));
                println!("{word} {o}: {p:.3} -> {:.3} | {}\n    {one} | {two}", trees.as_ref().map_or(0.0, |t| 1.0 / (1.0 + (-x[0] - t.odds(&x)).exp())), related::heads::NAMES.iter().zip(x).map(|(n, x)| format!("{n} {x:.1}")).collect::<Vec<_>>().join(", "));
            }
        }
        ["circles", cache, words, out] => circles(cache, words, Path::new(out), &flag),
        ["nest", dir, cache, shown, made, out] => nest(dir, cache, shown, made, Path::new(out), &flag),
        ["dicts", dir, cache] => {
            let e = engine(dir, cache);
            for d in call(&e, "refresh", Value::Null).as_array().unwrap() {
                println!("{}\t{}\t{}\t{}\t{}", d["from"].as_str().unwrap_or(""), d["to"].as_str().unwrap_or(""), d["words"], d["name"].as_str().unwrap_or(""), d["path"].as_str().unwrap_or(""));
            }
        }
        _ => panic!("shared dump|ask|prepare|letters|texts|web|near|lists|weave|asked|shown|circles|two|abroad|elsewhere|translations|nest|pieces|dicts …"),
    }
}

/// Pairs that somebody has judged by eye, lines of a language, two words, and 1 if these are akin and 0 if not, for each language.
/// How the webs write a word: "ß" is "ss" there.
fn key_of(lang: &str, word: &str) -> String {
    shared::headword(lang, word, &dict_core::fold(word)).replace('ß', "ss")
}
fn judged(file: &str) -> std::collections::BTreeMap<String, Vec<[String; 3]>> {
    let mut all: std::collections::BTreeMap<String, Vec<[String; 3]>> = Default::default();
    for l in std::fs::read_to_string(file).unwrap().lines() {
        let r: Vec<&str> = l.split('\t').collect();
        all.entry(r[0].into()).or_default().push([r[1], r[2], r[3]].map(String::from));
    }
    all
}
/// What the best known words of two families say of them: numbers of the rows of so many words of each language, and of pairs that somebody has judged
/// by eye, or webs as trees judge them.
fn heads(cache: &str, flag: &dyn Fn(&str) -> Option<String>) {
    let threads = 4;
    knobs(flag);
    let trees: Option<HashMap<String, String>> = flag("--trees").map(|f| std::fs::read_to_string(f).unwrap().lines().filter_map(|l| l.split_once('\t')).map(|(l, f)| (l.into(), f.into())).collect());
    let mut langs: Vec<String> = std::fs::read_dir(cache).unwrap().flatten().filter_map(|f| Some(f.file_name().to_str()?.strip_prefix("web-")?.strip_suffix(".web")?.to_string())).collect();
    langs.sort_unstable();
    if let Some(only) = flag("--langs") {
        langs.retain(|l| only.split(',').any(|o| o == l));
    }
    let sheet = |o: String| [".tsv", ".x"].map(|end| BufWriter::new(File::create(o.clone() + end).unwrap()));
    let mut out = flag("--out").map(sheet);
    let (eye, mut seen) = (flag("--pairs").map(|f| judged(&f)).unwrap_or_default(), flag("--pairs").and_then(|_| flag("--out")).map(|o| sheet(o + ".eye")));
    let asked: usize = flag("--asked").map_or(3000, |n| n.parse().unwrap());
    // Pairs of words that everybody knows, which the others are not: of so many best known ones.
    let well: usize = flag("--well").map_or(0, |n| n.parse().unwrap());
    let mut both = flag("--out").filter(|_| well > 0).map(|o| sheet(o + ".well"));
    for lang in &langs {
        let t = Instant::now();
        let web = web::Web::open(Arc::new(File::open(Path::new(cache).join(format!("web-{lang}.web"))).unwrap())).unwrap();
        let heads = related::heads::Heads::read(&web, threads).unwrap();
        let mut room = Default::default();
        if let Some([names, numbers]) = &mut out {
            let books = web.known(threads).unwrap();
            let mut all: Vec<u32> = (0..web.len() as u32).collect();
            all.sort_by_key(|w| std::cmp::Reverse(books[*w as usize]));
            // Half of them are such as readers look up.
            let (often, rare) = all.split_at(all.len() / 8);
            let some = |of: &[u32], n: usize| (0..n.min(of.len())).map(|k| of[k * of.len() / n.min(of.len())]).collect::<Vec<_>>();
            let words = web.words(threads).unwrap();
            let name = |w: u32| shared::plain_text(&String::from_utf16_lossy(words.get(w as usize)));
            for w in [some(often, asked / 2), some(rare, asked - asked / 2)].concat() {
                for (c, place) in heads.row(w) {
                    writeln!(names, "{lang}\t{}\t{}", name(w), name(c)).unwrap();
                    heads.numbers(w, place, &mut room).iter().for_each(|x| numbers.write_all(&x.to_le_bytes()).unwrap());
                }
            }
            if let Some([names, numbers]) = &mut both {
                let best: std::collections::HashSet<u32> = all.iter().take(well).copied().collect();
                for w in all.iter().take(well) {
                    for (c, place) in heads.row(*w).filter(|x| best.contains(&x.0) && (x.0 > *w || heads.pair(x.0, *w).is_none_or(|p| p.0 != x.0))) {
                        writeln!(names, "{lang}\t{}\t{}", name(*w), name(c)).unwrap();
                        heads.numbers(*w, place, &mut room).iter().for_each(|x| numbers.write_all(&x.to_le_bytes()).unwrap());
                    }
                }
            }
        }
        if let Some([names, numbers]) = &mut seen {
            let key = |w: &str| web.number(&key_of(lang, w));
            for [a, b, akin] in eye.get(lang).into_iter().flatten() {
                let Some((w, place)) = key(a).zip(key(b)).and_then(|(a, b)| heads.pair(a, b)) else { continue };
                writeln!(names, "{lang}\t{a}\t{b}\t{akin}").unwrap();
                heads.numbers(w, place, &mut room).iter().for_each(|x| numbers.write_all(&x.to_le_bytes()).unwrap());
            }
        }
        let (many, at);
        if let Some(file) = trees.as_ref().and_then(|t| t.get(lang)) {
            let trees = shared::Trees::read(&std::fs::read_to_string(file).unwrap()).unwrap();
            heads.settle(0..web.len(), &trees, threads);
            let rows = web.again(0..web.blocks(), threads, true, |_, _| (), related::heads::Close::default, |near, w, c, _, _| heads.kept(w, c, near)).unwrap();
            (many, at) = (heads.len(), heads.bytes());
            // As the app does it.
            drop(heads);
            std::fs::write(Path::new(&flag("--to").unwrap()).join(format!("web-{lang}.web")), web.with(vec![rows], web.by | web::BY_FAMILIES).unwrap()).unwrap();
        } else {
            (many, at) = (heads.len(), heads.bytes());
        }
        println!("{lang}: {} words, {many} pairs, {:.1?}, {} MB, at most {} MB, the file {} MB", web.len(), t.elapsed(), at >> 20, MOST.load(Ordering::Relaxed) >> 20, web.bytes() >> 20);
    }
}
/// What the trees for third words get of the lists of these words: pairs in `out`.tsv, with what origins add to the odds and the best third word, and
/// numbers in `out`.x. In `out`.row.tsv are the words that the looks have laid beside them, and how likely each is.
fn ways(cache: &str, words: &str, out: &str, eye: std::collections::BTreeMap<String, Vec<[String; 3]>>) {
    let text = std::fs::read_to_string(words).unwrap();
    let mut asked: std::collections::BTreeMap<&str, Vec<&str>> = Default::default();
    text.lines().filter_map(|l| l.split_once('\t')).for_each(|(l, w)| asked.entry(l).or_default().push(w.split('\t').next().unwrap()));
    let own = shared::Trees::own();
    let [mut names, mut numbers, mut rows, mut seen, mut theirs] = ["tsv", "x", "row.tsv", "eye.tsv", "eye.x"].map(|end| BufWriter::new(File::create(format!("{out}.{end}")).unwrap()));
    let langs: std::collections::BTreeSet<&str> = asked.keys().copied().chain(eye.keys().map(|l| &l[..])).collect();
    for lang in langs {
        let Ok(file) = File::open(format!("{cache}/web-{lang}.web")) else { continue };
        let web = web::Web::open(Arc::new(file)).unwrap();
        let key = |word: &str| key_of(lang, word);
        // What only third words lead to, each with its numbers.
        let led = |key: &str, told: &mut dyn FnMut(&str, &[f32], f32, &str)| _ = web.near_told(key, None, &own[1], None, 0.3, &mut |c, way, by, through| told(c, way, by, through));
        for [a, b, akin] in eye.get(lang).into_iter().flatten() {
            let b = key(b);
            led(&key(a), &mut |c, way, by, _| {
                if c == b {
                    writeln!(seen, "{lang}\t{a}\t{b}\t{by:.3}\t{akin}").unwrap();
                    way.iter().for_each(|v| theirs.write_all(&v.to_le_bytes()).unwrap());
                }
            });
        }
        let words = asked.get(lang).map_or(&[][..], |w| w);
        let next = AtomicUsize::new(0);
        let found: Mutex<Vec<(usize, String, Vec<u8>, String)>> = Mutex::default();
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(word) = words.get(i) else { break };
                    let key = key(word);
                    // A form has the relatives of its word.
                    if web.is_form(&key) {
                        continue;
                    }
                    let (mut n, mut x) = (String::new(), Vec::new());
                    led(&key, &mut |c, way, by, through| {
                        n += &format!("{lang}\t{key}\t{c}\t{by:.3}\t{through}\n");
                        way.iter().for_each(|v| x.extend(v.to_le_bytes()));
                    });
                    let row = web.number(&key).and_then(|w| web.kin(w)).unwrap_or_default();
                    let judged = row.into_iter().filter(|r| r.1 >= 0.3).map(|(c, p)| format!("{lang}\t{key}\t{}\t{p:.4}\n", web.word(c).unwrap())).collect();
                    found.lock().unwrap().push((i, n, x, judged));
                });
            }
        });
        let mut found = found.into_inner().unwrap();
        found.sort_unstable_by_key(|f| f.0);
        for (_, n, x, judged) in found {
            names.write_all(n.as_bytes()).unwrap();
            numbers.write_all(&x).unwrap();
            rows.write_all(judged.as_bytes()).unwrap();
        }
    }
}
/// Work shared among several processes: every n-th, from the i-th.
fn part_of(flag: Option<String>) -> (usize, usize) {
    flag.as_deref().and_then(|p| p.split_once('/')).map_or((0, 1), |(i, n)| (i.parse().unwrap(), n.parse().unwrap()))
}

fn engine(dir: &str, cache: &str) -> Engine {
    std::fs::create_dir_all(cache).unwrap();
    let e = Engine::new(Arc::new(Dir(dir.into())), Arc::new(Dir(cache.into())));
    if let Ok(off) = std::env::var("OFF") {
        call(&e, "refresh", Value::Null);
        let order = call(&e, "settings", Value::Null)["order"].take();
        call(&e, "arrange", json!({ "order": order, "off": off.split(',').filter(|id| !id.is_empty()).collect::<Vec<_>>() }));
    }
    e
}
fn call(e: &Engine, method: &str, args: Value) -> Value {
    e.call(method, &args).unwrap_or_else(|e| json!({ "error": e.to_string() }))
}
/// Names of files for all dictionaries: the folder of one, with its file where the folder has several.
fn names_of(dicts: &Value) -> HashMap<String, String> {
    let split = |d: &Value| {
        let path = d["path"].as_str().unwrap().to_string();
        path.rsplit_once('/').map_or((String::new(), path.clone()), |(a, b)| (a.replace('/', "+"), b.to_string()))
    };
    let all = dicts.as_array().unwrap();
    let mut there: HashMap<String, usize> = HashMap::new();
    all.iter().for_each(|d| *there.entry(split(d).0).or_default() += 1);
    let name = |d: &Value| {
        let (folder, file) = split(d);
        if there[&folder] == 1 && !folder.is_empty() { folder } else { format!("{folder}+{file}") }
    };
    all.iter().map(|d| (d["id"].as_str().unwrap().to_string(), name(d))).collect()
}

/// One dictionary after another, so that whatever is heard belongs to the one whose turn it is.
fn dump(dir: &str, cache: &str, out: &Path, (i, n): (usize, usize)) {
    std::fs::create_dir_all(out).unwrap();
    let e = engine(dir, cache);
    let dicts = call(&e, "refresh", Value::Null);
    let names = names_of(&dicts);
    for d in dicts.as_array().unwrap().iter().skip(i).step_by(n) {
        let id = d["id"].as_str().unwrap();
        let name = &names[id];
        if out.join(format!("{name}.meta.json")).exists() {
            continue;
        }
        let t = Instant::now();
        let d = call(&e, "index", json!({ "id": id, "again": true }));
        let indexed = t.elapsed().as_secs_f64();
        if d["state"] != "ready" || d["words"].as_u64().unwrap_or(0) == 0 {
            println!("== {name}: {} {}", d["state"], d["error"]);
            continue;
        }
        let notes = Arc::new(Mutex::new(Some(packed(&out.join(format!("{name}.notes.gz"))))));
        struct Into(Arc<Mutex<Option<Out>>>);
        impl Write for Into {
            fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().as_mut().unwrap().write_all(data).map(|_| data.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        *ties::TOLD.lock().unwrap() = Some(Box::new(Into(notes.clone())));
        // Writing it all out takes time too, so this tells nothing of how long it takes in the app.
        ties::LISTEN.store(true, Ordering::Relaxed);
        let t = Instant::now();
        let end = loop {
            let step = call(&e, "relate", json!({ "id": id }));
            if step["stage"] != "list" && step["stage"] != "read" {
                break step;
            }
        };
        let took = t.elapsed().as_secs_f64();
        ties::LISTEN.store(false, Ordering::Relaxed);
        *ties::TOLD.lock().unwrap() = None;
        notes.lock().unwrap().take().unwrap().finish().unwrap().flush().unwrap();
        let mut meta = call(&e, "dump", json!({ "id": id, "path": out.join(format!("{name}.heads.gz")) }));
        (meta["id"], meta["indexed"], meta["read"], meta["end"]) = (json!(id), json!(indexed), json!(took), end);
        std::fs::write(out.join(format!("{name}.meta.json")), serde_json::to_vec_pretty(&meta).unwrap()).unwrap();
        println!("== {name}: {} entries, {} main, index {indexed:.2} s, read {took:.2} s {}", meta["entries"], meta["mains"], meta["error"]);
    }
}

/// Makes the files of all dictionaries one after another, as the app does.
fn prepare(dir: &str, cache: &str, mode: u8, (i, n): (usize, usize)) {
    ties::MODE.store(mode, Ordering::Relaxed);
    let e = engine(dir, cache);
    let dicts = call(&e, "refresh", Value::Null);
    let names = names_of(&dicts);
    let (mut index, mut read, mut entries) = (0.0, 0.0, 0);
    for d in dicts.as_array().unwrap().iter().skip(i).step_by(n) {
        let id = d["id"].as_str().unwrap();
        let name = &names[id];
        let t = Instant::now();
        let d = if d["state"] == "ready" { d.clone() } else { call(&e, "index", json!({ "id": id })) };
        let indexed = t.elapsed().as_secs_f64();
        let words = d["words"].as_u64().unwrap_or(0);
        if d["state"] != "ready" || words == 0 {
            println!("{name}\t{} {}", d["state"], d["error"]);
            continue;
        }
        MOST.store(NOW.load(Ordering::Relaxed), Ordering::Relaxed);
        let t = Instant::now();
        while matches!(call(&e, "relate", json!({ "id": id }))["stage"].as_str(), Some("list" | "read")) {}
        let took = t.elapsed().as_secs_f64();
        println!("{name}\t{words}\t{indexed:.2}\t{took:.2}\t{}", MOST.load(Ordering::Relaxed) >> 20);
        (index, read, entries) = (index + indexed, read + took, entries + words);
    }
    let mut files = vec![];
    walk(Path::new(cache), Path::new(cache), &mut files);
    let mut sizes = std::collections::BTreeMap::<&str, u64>::new();
    for (name, size) in &files {
        *sizes.entry(name.rsplit('.').next().unwrap().trim_end_matches(|c: char| c.is_ascii_digit())).or_default() += size;
    }
    let sizes: Vec<String> = sizes.iter().map(|(kind, size)| format!("{kind} {:.1} MB", *size as f64 / 1e6)).collect();
    println!("in all {entries} entries, index {index:.1} s, read {read:.1} s; {}", sizes.join(", "));
}

/// What the app answers: the common list, and what each dictionary has said of it.
fn ask(dir: &str, cache: &str, words: &str, out: &Path, sets: Option<String>, each: bool, (i, n): (usize, usize)) {
    let e = engine(dir, cache);
    let dicts = call(&e, "refresh", Value::Null);
    let names = names_of(&dicts);
    let sets: Value = sets.map_or(json!({ "all": null }), |f| serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap());
    let text = std::fs::read_to_string(words).unwrap();
    let mut out = packed(out);
    let (began, mut asked) = (Instant::now(), 0);
    for line in text.lines().skip(i).step_by(n) {
        let Some((lang, word)) = line.split_once('\t') else { continue };
        let found = call(&e, "lookup", json!({ "word": word }));
        let of: Vec<Value> = found["dicts"].as_array().unwrap().iter().map(|d| json!({ "id": d["id"], "word": d["word"] })).collect();
        let name = |d: &Value| names[d["id"].as_str().unwrap()].clone();
        let mut row = json!({ "lang": lang, "word": word, "dicts": of.iter().map(name).collect::<Vec<_>>(), "words": of.iter().map(|d| &d["word"]).collect::<Vec<_>>() });
        for (set, its) in sets.as_object().unwrap() {
            let of: Vec<&Value> = of.iter().filter(|d| its.as_array().is_none_or(|its| its.iter().any(|x| *x == name(d)))).collect();
            let t = Instant::now();
            let all = call(&e, "related_all", json!({ "of": of }));
            row["sets"][set] = json!({ "n": of.len(), "ms": t.elapsed().as_secs_f64() * 1e3, "groups": all["groups"] });
        }
        // Each by itself, with all that was weighed.
        if each {
            call(&e, "said", Value::Null);
            let mut all = serde_json::Map::new();
            for d in &of {
                let r = call(&e, "related", d.clone());
                all.insert(name(d), json!({ "word": r["word"], "groups": r["groups"], "said": call(&e, "said", Value::Null) }));
            }
            row["each"] = Value::Object(all);
        }
        writeln!(out, "{row}").unwrap();
        asked += 1;
        if asked % 200 == 0 {
            println!("part {i}: {asked} words, {:.0} s", began.elapsed().as_secs_f64());
        }
    }
    out.finish().unwrap().flush().unwrap();
    println!("part {i}: {asked} words, {:.0} s", began.elapsed().as_secs_f64());
}

/// A joined list in memory.
struct List {
    words: Vec<Vec<u16>>,
    /// From their ends.
    back: Vec<Vec<u16>>,
}
impl List {
    fn range(list: &[Vec<u16>], with: &[u16]) -> std::ops::Range<usize> {
        let from = list.partition_point(|w| w[..] < *with);
        from..from + list[from..].partition_point(|w| w.starts_with(with))
    }
}
impl Headwords for List {
    fn beginning(&self, word: &[u16], f: &mut dyn FnMut(&[u16])) {
        let mut n = family::SHORT.min(word.len());
        while n < word.len() && Self::range(&self.words, &word[..n]).len() > 12_000 {
            n += 1;
        }
        self.words[Self::range(&self.words, &word[..n])].iter().for_each(|w| f(w));
    }
    fn under(&self, stem: &[u16], f: &mut dyn FnMut(&[u16])) {
        let range = Self::range(&self.words, stem);
        if range.len() <= 4000 {
            self.words[range].iter().for_each(|w| f(w));
        }
    }
    fn ending(&self, with: &[u16], most: usize, f: &mut dyn FnMut(&[u16])) -> usize {
        let with: Vec<u16> = with.iter().rev().copied().collect();
        let range = Self::range(&self.back, &with);
        if range.len() <= most {
            self.back[range.clone()].iter().for_each(|w| f(&w.iter().rev().copied().collect::<Vec<_>>()));
        }
        range.len()
    }
    fn has(&self, word: &[u16]) -> bool {
        self.words.binary_search_by(|w| w[..].cmp(word)).is_ok()
    }
}

/// The plan: `{ "deu": { "dicts": ["<name>"], "far": true } }`, the words are those of `ask`. A row for each pair: the
/// word, the other one, how it was found, whether it is a compound, how sure the letters are.
fn letters_of(dump: &Path, plan: &str, asked: &str, out: &Path) {
    std::fs::create_dir_all(out).unwrap();
    let plan: Value = serde_json::from_slice(&std::fs::read(plan).unwrap()).unwrap();
    let asked = std::fs::read_to_string(asked).unwrap();
    let sorted = |mut all: Vec<Vec<u16>>| {
        all.sort();
        all.dedup();
        all
    };
    for (lang, p) in plan.as_object().unwrap() {
        let t = Instant::now();
        let mut words: Vec<Vec<u16>> = vec![];
        for name in p["dicts"].as_array().unwrap() {
            let Ok(file) = File::open(dump.join(format!("{}.heads.gz", name.as_str().unwrap()))) else { continue };
            for line in std::io::BufReader::new(flate2::read::GzDecoder::new(file)).lines() {
                let line = line.unwrap();
                let f: Vec<&str> = line.split('\t').collect();
                if f[1] == "1" {
                    words.extend(letters(f[3]));
                }
            }
        }
        let words = sorted(words);
        let mut list = Words::default();
        words.iter().for_each(|w| _ = list.push(w));
        let mut learner = Learner::new(list);
        while learner.step() < 1.0 {}
        let (_, rules, _) = learner.finish();
        let mut back: Vec<Vec<u16>> = words.iter().map(|w| w.iter().rev().copied().collect()).collect();
        back.sort();
        let list = List { words, back };
        let asked = sorted(asked.lines().filter_map(|l| l.split_once('\t')).filter(|l| l.0 == lang).filter_map(|l| letters(&dict_core::fold_marks(l.1))).collect());
        let far = p["far"] == true;
        let learned = t.elapsed();
        let (next, file) = (AtomicUsize::new(0), Mutex::new(packed(&out.join(format!("{lang}.pairs.gz")))));
        std::thread::scope(|s| {
            for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
                s.spawn(|| loop {
                    let from = next.fetch_add(200, Ordering::Relaxed);
                    let Some(some) = asked.get(from..).filter(|a| !a.is_empty()) else { break };
                    let mut lines = String::new();
                    for w in &some[..some.len().min(200)] {
                        let word = String::from_utf16_lossy(w);
                        let found = if far { family::family(&rules, &list, w, -3.0) } else { family::direct(&rules, &list, w, -2.0) };
                        let turned = family::vowels(&rules, &list, w);
                        for k in found.iter().chain(&turned) {
                            lines += &format!("{word}\t{}\t{:?}\t{}\t{:.2}\n", String::from_utf16_lossy(&k.word), k.way, k.compound as u8, k.sure);
                        }
                    }
                    file.lock().unwrap().write_all(lines.as_bytes()).unwrap();
                });
            }
        });
        file.into_inner().unwrap().finish().unwrap().flush().unwrap();
        println!("{lang}: {} words, learned in {learned:.1?}, {} asked, {:.1?}", list.words.len(), asked.len(), t.elapsed());
    }
}

/// Tells how long each part took, how much memory there is after it and how much there was at most.
fn done(what: &str) {
    static SINCE: OnceLock<Mutex<(Instant, Instant)>> = OnceLock::new();
    let now = Instant::now();
    let mut since = SINCE.get_or_init(|| Mutex::new((now, now))).lock().unwrap();
    let mb = |of: &AtomicUsize| of.load(Ordering::Relaxed) >> 20;
    println!("{:8.2} s {:+7.2} s {:6} MB, at most {:6} MB  {what}", since.0.elapsed().as_secs_f64(), since.1.elapsed().as_secs_f64(), mb(&NOW), mb(&MOST));
    MOST.store(NOW.load(Ordering::Relaxed), Ordering::Relaxed);
    since.1 = Instant::now();
}
/// `--knobs=<name>:<number>,…`
fn knobs(flag: &dyn Fn(&str) -> Option<String>) {
    let all = flag("--knobs").unwrap_or_default();
    *shared::KNOBS.lock().unwrap() = all.split(',').filter_map(|k| k.split_once(':')).map(|(k, v)| (k.to_string(), v.parse().unwrap())).chain(flag("--why").map(|_| ("why".to_string(), 1.0))).collect();
}
fn web(dir: &str, cache: &str, dicts: &str, out: &str, flag: &dyn Fn(&str) -> Option<String>) {
    *shared::DONE.lock().unwrap() = Some(done);
    knobs(flag);
    done("begins");
    std::fs::create_dir_all(out).unwrap();
    let e = engine(dir, cache);
    let names = names_of(&call(&e, "refresh", Value::Null));
    let ids: HashMap<&str, &str> = names.iter().map(|(id, name)| (&name[..], &id[..])).collect();
    let text = std::fs::read_to_string(dicts).unwrap();
    let lines: Vec<Vec<&str>> = text.lines().map(|l| l.split('\t').collect()).collect();
    let missing = lines.iter().filter(|l| !ids.contains_key(l[0])).count();
    done(&format!("{} dictionaries are open, {missing} are missing", ids.len()));
    let of: Vec<Value> = lines.iter().filter_map(|l| Some(json!({ "id": ids.get(l[0])?, "from": l[1], "to": l[2], "weight": l[5].parse::<f64>().unwrap(), "shift": l.get(6).and_then(|s| s.parse::<u64>().ok()) }))).collect();
    let langs: Vec<String> = flag("--langs").iter().flat_map(|l| l.split(',')).map(String::from).collect();
    let threads: usize = flag("--threads").map_or(std::thread::available_parallelism().map_or(4, |n| n.get()), |n| n.parse().unwrap());
    let told = call(&e, "web", json!({ "dicts": of, "langs": langs, "asked": flag("--asked"), "models": flag("--models"), "rounds": flag("--rounds").map_or(1, |n| n.parse::<u64>().unwrap()), "threads": threads, "out": out, "who": flag("--who"), "few": flag("--few"), "list": flag("--list").is_some() }));
    println!("{told}");
}
fn dicts(dir: &str, cache: &str, out: &Path) {
    std::fs::create_dir_all(out).unwrap();
    let all = call(&engine(dir, cache), "refresh", Value::Null);
    let names = names_of(&all);
    let ready = |d: &&Value| d["state"] == "ready" && d["words"].as_u64().unwrap_or(0) > 0;
    for d in all.as_array().unwrap().iter().filter(ready) {
        let meta = json!({ "from": d["from"], "to": d["to"] });
        std::fs::write(out.join(format!("{}.meta.json", names[d["id"].as_str().unwrap()])), meta.to_string()).unwrap();
    }
}
/// The texts of all articles of some dictionaries, several at a time.
fn texts(dir: &str, cache: &str, out: &Path, wanted: &[&str]) {
    std::fs::create_dir_all(out).unwrap();
    let e = engine(dir, cache);
    let names = names_of(&call(&e, "refresh", Value::Null));
    let all: Vec<(&String, &String)> = names.iter().filter(|(_, name)| wanted.contains(&&name[..])).collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            s.spawn(|| {
                while let Some((id, name)) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let t = Instant::now();
                    let told = call(&e, "dump_texts", json!({ "id": id, "path": out.join(format!("{name}.texts.gz")) }));
                    println!("{name}: {told}, {:.1} s", t.elapsed().as_secs_f64());
                }
            });
        }
    });
}
/// Words of other languages that are of one origin with those of a file: lines of a language and a word.
fn abroad(dir: &str, cache: &str, words: &str, out: &Path, flag: &dyn Fn(&str) -> Option<String>) {
    knobs(flag);
    let e = engine(dir, cache);
    let names = names_with_languages(&call(&e, "refresh", Value::Null));
    let (mut out, t, mut asked) = (BufWriter::new(File::create(out).unwrap()), Instant::now(), 0);
    for line in std::fs::read_to_string(words).unwrap().lines() {
        let Some((lang, word)) = line.split_once('\t') else { continue };
        let found = call(&e, "lookup", json!({ "word": word }));
        let of: Vec<Value> = found["dicts"].as_array().unwrap().iter().map(|d| json!({ "id": d["id"], "word": d["names"].get(0).unwrap_or(&d["word"]) })).collect();
        let all = call(&e, "related_abroad", json!({ "of": of }));
        for l in all.as_array().into_iter().flatten().filter(|l| l["lang"] == lang) {
            for w in l["words"].as_array().unwrap() {
                let (n, way) = (|k: &str| w[k].as_array().map_or(0, |a| a.len()), w["word"].as_str().unwrap());
                let who = |k: &str| w[k].as_array().into_iter().flatten().map(|id| &names[id.as_str().unwrap()][..]).collect::<Vec<_>>().join(" | ");
                let why = flag("--why").map_or(String::new(), |_| format!("\t{}\t{}", who("by"), who("named")));
                for to in w["langs"].as_array().unwrap() {
                    writeln!(out, "{lang}\t{word}\t{}\t{}\t{way}\t{:.3}\t{}\t{}\t{}{why}", to.as_str().unwrap(), dict_core::fold(way), w["likely"].as_f64().unwrap(), n("by"), n("named"), w["open"]).unwrap();
                }
            }
        }
        asked += 1;
    }
    println!("{asked} words, {:.0} ms each", t.elapsed().as_secs_f64() * 1e3 / asked.max(1) as f64);
}
/// Dictionaries by their ids: the languages and the name of each.
fn names_with_languages(dicts: &Value) -> HashMap<String, String> {
    let of = |d: &Value, k: &str| d[k].as_str().unwrap_or("").to_string();
    dicts.as_array().unwrap().iter().map(|d| (of(d, "id"), format!("{}>{} {}", of(d, "from"), of(d, "to"), of(d, "name")))).collect()
}
/// What each dictionary states of the origins of these words, the words of these with how likely each speaks of relatives.
fn stated(dir: &str, cache: &str, lang: &str, words: &[&str]) {
    let e = engine(dir, cache);
    let dicts = call(&e, "refresh", Value::Null);
    let names = names_with_languages(&dicts);
    let files: Vec<String> = std::fs::read_dir(cache).unwrap().flatten().filter_map(|f| f.file_name().into_string().ok()).filter(|f| f.ends_with(".from") || f.ends_with(".signs")).collect();
    for d in dicts.as_array().unwrap().iter().filter(|d| d["from"] == lang) {
        let id = d["id"].as_str().unwrap();
        let Some(file) = files.iter().find(|f| f.starts_with(id)) else { continue };
        let Ok(s) = Stated::open(Arc::new(File::open(Path::new(cache).join(file)).unwrap())) else { continue };
        let all: Vec<String> = words.iter().filter_map(|w| {
            let own: Vec<String> = s.of(&dict_core::fold(w), &[]).iter().map(|(name, rate)| format!("{name} {rate:.2}")).collect();
            (!own.is_empty()).then(|| format!("  {w}: {}", own.join(", ")))
        }).collect();
        if !all.is_empty() {
            println!("{}{}\n{}", names[id], if s.lists_forms() { " (lists forms)" } else { "" }, all.join("\n"));
        }
    }
}
/// What Wiktionary says of an entry, see `research/shared/origins`: how far it is followed, the words that it is and was in older languages, old roots
/// that it is of itself, and those that it is made of in so many steps.
#[derive(Default)]
struct Made {
    kind: String,
    followed: u8,
    same: Vec<u32>,
    roots: Vec<u32>,
    up: Vec<(u32, u8)>,
}
/// Whether each other word of a list is the nearest one that this is made of (1), a farther one (2), neither (0), or nobody knows (3).
/// None if nothing can be said of the word.
fn made_of(all: &[&[Made]], b: usize) -> Option<Vec<u8>> {
    // "Fliegen" is a word of its own, whatever else is written like it.
    let real = |all: &[Made]| -> Vec<usize> {
        let of = |kind: &str| (0..all.len()).filter(|i| all[*i].kind == kind).collect::<Vec<usize>>();
        ["", "f", "n"].iter().map(|k| of(k)).find(|all| !all.is_empty()).unwrap_or_default()
    };
    let mine: Vec<&Made> = real(all[b]).into_iter().map(|i| &all[b][i]).collect();
    if mine.is_empty() {
        return None;
    }
    let far: Vec<Option<Option<u8>>> = all.iter().enumerate().map(|(a, of)| {
        let theirs: HashSet<u32> = of.iter().flat_map(|m| &m.same).copied().collect();
        // The same word in another form is no answer.
        if a == b || mine.iter().any(|m| m.same.iter().any(|x| theirs.contains(x))) {
            return None;
        }
        Some(mine.iter().flat_map(|m| &m.up).filter(|x| theirs.contains(&x.0)).map(|x| x.1).min())
    }).collect();
    let nearest = far.iter().flatten().flatten().min().copied();
    if nearest.is_none() && mine.iter().any(|m| m.followed == 0) {
        return None;
    }
    let roots: HashSet<u32> = mine.iter().flat_map(|m| &m.roots).copied().collect();
    Some(far.iter().zip(all).map(|(far, of)| match far {
        None => 3,
        Some(Some(n)) => if Some(*n) == nearest { 1 } else { 2 },
        // Both may be of one old root, and nobody says how.
        Some(None) if nearest.is_none() && (real(of).is_empty() || of.iter().any(|m| m.roots.iter().chain(m.up.iter().map(|x| &x.0)).any(|x| roots.contains(x)))) => 3,
        Some(None) => 0,
    }).collect())
}
/// Families as nests: sheets of numbers to teach with for each language, <out>/<language>.x with <language>.gold, or, with trees, how often they say
/// what a word is made of. `made`: the folder that `origins … made` writes, its files packed. `--some`: only so many wrong words for each.
fn nest(dir: &str, cache: &str, shown: &str, made: &str, out: &Path, flag: &dyn Fn(&str) -> Option<String>) {
    use dict_core::related::nest::{Changes, Nest, NAMES};
    let e = engine(dir, cache);
    call(&e, "refresh", Value::Null);
    let mut nests = std::collections::BTreeMap::<(String, String), Vec<String>>::new();
    for line in std::fs::read_to_string(shown).unwrap().lines() {
        let c: Vec<&str> = line.split('\t').collect();
        if c[4] == "list" {
            nests.entry((c[0].into(), c[1].into())).or_default().push(c[2].into());
        }
    }
    std::fs::create_dir_all(out).unwrap();
    std::fs::write(out.join("names"), NAMES.join(" ")).unwrap();
    let mut webs: HashMap<String, (Changes, HashMap<String, Vec<Made>>)> = HashMap::new();
    let mut files: HashMap<String, [BufWriter<File>; 2]> = HashMap::new();
    let mut count: std::collections::BTreeMap<String, [usize; 6]> = Default::default();
    let mut all = BufWriter::new(File::create(out.join("nests.txt")).unwrap());
    let some = flag("--some").map(|n| n.parse::<usize>().unwrap());
    let wanted: HashSet<(&str, &str)> = nests.iter().flat_map(|((l, w), list)| list.iter().chain([w]).map(|w| (&l[..], &w[..]))).collect();
    for ((lang, word), list) in &nests {
        let (rules, known) = webs.entry(lang.clone()).or_insert_with(|| {
            let w = web::Web::open(Arc::new(File::open(format!("{cache}/web-{lang}.web")).unwrap())).unwrap();
            let t = Instant::now();
            let rules = w.changes().unwrap();
            eprintln!("{lang}: {} changes, {:.1} s", rules.len(), t.elapsed().as_secs_f64());
            let mut known: HashMap<String, Vec<Made>> = HashMap::new();
            let number = |s: &str| u32::from_str_radix(s, 36).unwrap();
            let mut text = String::new();
            if let Ok(f) = File::open(format!("{made}/{lang}.tsv.gz")) {
                flate2::read::GzDecoder::new(f).read_to_string(&mut text).unwrap();
            }
            for line in text.lines() {
                let c: Vec<&str> = line.split('\t').collect();
                if wanted.contains(&(&lang[..], c[0])) {
                    let mut m = Made { kind: c[1].into(), followed: c[2].parse().unwrap(), ..Default::default() };
                    c[3].split(',').filter(|x| !x.is_empty()).for_each(|x| match x.strip_suffix('!') { Some(x) => m.roots.push(number(x)), None => m.same.push(number(x)) });
                    m.up = c[4].split(',').filter_map(|x| x.split_once(':')).map(|(x, n)| (number(x.trim_end_matches('!')), n.parse().unwrap_or(u8::MAX))).collect();
                    known.entry(c[0].into()).or_default().push(m);
                }
            }
            (rules, known)
        });
        let words: Vec<String> = std::iter::once(word).chain(list).cloned().collect();
        let family = e.members(lang, &words);
        if family.len() < 4 {
            continue;
        }
        let nest = Nest::new(&family, rules);
        let of: Vec<&[Made]> = words.iter().map(|w| known.get(w).map_or(&[][..], |m| &m[..])).collect();
        let right: Vec<Option<Vec<u8>>> = (0..words.len()).map(|b| made_of(&of, b)).collect();
        let Some(trees) = flag("--trees") else {
            let f = files.entry(lang.clone()).or_insert_with(|| ["x", "gold"].map(|e| BufWriter::new(File::create(out.join(format!("{lang}.{e}"))).unwrap())));
            for (b, right) in right.iter().enumerate().filter_map(|(b, r)| Some((b, r.as_ref()?))) {
                let mut all = nest.numbers(b);
                if let Some(some) = some {
                    // Any of the others will do, but always the same ones.
                    let place = |a: usize| (a as u32 + 1).wrapping_mul(2654435761).rotate_left(b as u32 % 31);
                    all.retain(|x| right[x.0] != 3);
                    all.sort_by_key(|x| (right[x.0] != 1, place(x.0)));
                    all.truncate(all.iter().filter(|x| right[x.0] == 1).count() + some);
                }
                // How many words it may come from, a number of its own, then for each whether it does.
                let own = words[b].bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
                [all.len() as u32, own].iter().for_each(|n| f[1].write_all(&n.to_le_bytes()).unwrap());
                for (a, x) in all {
                    x.iter().for_each(|v| f[0].write_all(&v.to_le_bytes()).unwrap());
                    f[1].write_all(&[right[a]]).unwrap();
                }
            }
            continue;
        };
        let trees = shared::Trees::read(&std::fs::read_to_string(format!("{trees}/{lang}.7.txt")).unwrap_or_else(|_| std::fs::read_to_string(format!("{trees}/all.7.txt")).unwrap())).unwrap();
        let from = nest.grow(&trees, flag("--none").map_or(dict_core::related::nest::NONE, |n| n.parse().unwrap()));
        let n = count.entry(lang.clone()).or_default();
        for (b, right) in right.iter().enumerate().filter_map(|(b, r)| Some((b, r.as_ref()?))) {
            // Words that are made of others here, those under the right one, and under a farther one; those that are not, and that stand alone.
            let made = right.contains(&1);
            let is = from[b].map(|a| right[a]);
            n[if made { 0 } else { 3 }] += 1;
            match is {
                Some(1) => n[1] += 1,
                Some(2) => n[2] += 1,
                Some(3) if !made => n[5] += 1,
                None if !made => n[4] += 1,
                _ => {}
            }
        }
        // As a reader would see it. Behind each word that something is known of: "." right, "~" nobody knows, "+" below a farther one, "?" below a
        // wrong one, and the right ones.
        let mark = |b: usize| right[b].as_ref().map_or(String::new(), |r| {
            let own: Vec<&str> = (0..r.len()).filter(|a| r[*a] == 1).map(|a| &words[a][..]).collect();
            match from[b].map(|a| r[a]) {
                Some(1) => " .".into(),
                None if own.is_empty() => " .".into(),
                Some(3) => " ~".into(),
                Some(2) => format!(" + {}", own.join(", ")),
                _ => format!(" ? {}", own.join(", ")),
            }
        });
        fn put(out: &mut impl Write, words: &[String], from: &[Option<usize>], mark: &dyn Fn(usize) -> String, at: usize, deep: usize) {
            writeln!(out, "{}{}{}", "  ".repeat(deep), words[at], mark(at)).unwrap();
            for i in (0..words.len()).filter(|i| from[*i] == Some(at)) {
                put(out, words, from, mark, i, deep + 1);
            }
        }
        writeln!(all, "== {lang} {word}").unwrap();
        for root in (0..words.len()).filter(|i| from[*i].is_none()) {
            put(&mut all, &words, &from, &mark, root, 0);
        }
    }
    // Words that are made of others: how many, right, and with a farther one; words that are made of none: how many, alone, and below one that may be right.
    let share = |a: usize, b: usize| 100.0 * a as f64 / b.max(1) as f64;
    for (l, n) in &count {
        println!("{l}\t{}\t{:.1}\t{:.1}\t{}\t{:.1}\t{:.1}", n[0], share(n[1], n[0]), share(n[2], n[0]), n[3], share(n[4], n[3]), share(n[5], n[3]));
    }
    if !count.is_empty() {
        let mean = |f: &dyn Fn(&[usize; 6]) -> f64| count.values().map(f).sum::<f64>() / count.len() as f64;
        println!("mean\t\t{:.1}\t{:.1}\t\t{:.1}\t{:.1}", mean(&|n| share(n[1], n[0])), mean(&|n| share(n[2], n[0])), mean(&|n| share(n[4], n[3])), mean(&|n| share(n[5], n[3])));
    }
}
/// What the app says of two words, for each word but the first with this one.
fn two(dir: &str, cache: &str, words: &[&str]) {
    let e = engine(dir, cache);
    call(&e, "refresh", Value::Null);
    let of = |word: &str| -> Vec<Value> {
        let found = call(&e, "lookup", json!({ "word": word }));
        found["dicts"].as_array().unwrap().iter().map(|d| json!({ "id": d["id"], "word": d["names"].get(0).unwrap_or(&d["word"]) })).collect()
    };
    let one = of(words[0]);
    for w in &words[1..] {
        let other = of(w);
        let t = Instant::now();
        let all = call(&e, "related_two", json!({ "of": one, "with": other }));
        println!("{} {w}: {} and {} dictionaries, {:.0} ms\n  {all}", words[0], one.len(), other.len(), t.elapsed().as_secs_f64() * 1e3);
        if let Some(lang) = all["lang"].as_str().filter(|_| all["same"] == false) {
            let t = Instant::now();
            let beside = call(&e, "related_beside", json!({ "of": one, "with": other, "lang": lang }));
            println!("  beside, {:.0} ms: {beside}", t.elapsed().as_secs_f64() * 1e3);
        }
    }
}
/// Makes the webs as the app does, and shows its lists of some words before and after.
fn weave(dir: &str, cache: &str, words: &[&str], make: bool) {
    let e = engine(dir, cache);
    call(&e, "refresh", Value::Null);
    let why = |word: &str, of: &[Value], words: &[&str]| {
        let t = Instant::now();
        let all = call(&e, "related_why", json!({ "of": of, "words": words }));
        println!("   why {word}: {} words, {:.0} ms {}", words.len(), t.elapsed().as_secs_f64() * 1e3, all["error"]);
        for w in words {
            println!("     {w}: {}", all[w]);
        }
    };
    let show = |word: &str, web: bool| {
        let found = call(&e, "lookup", json!({ "word": word }));
        let of: Vec<Value> = found["dicts"].as_array().unwrap().iter().map(|d| json!({ "id": d["id"], "word": d["word"] })).collect();
        let t = Instant::now();
        let all = call(&e, "related_all", json!({ "of": of, "web": web }));
        println!("== {word}, web: {web}, {} dictionaries, {:.0} ms {}", of.len(), t.elapsed().as_secs_f64() * 1e3, all["error"]);
        for g in all["groups"].as_array().into_iter().flatten().filter(|g| web || ["near", "same", "family"].iter().any(|k| g["kind"] == *k)) {
            for p in g["parts"].as_array().unwrap() {
                let words: Vec<&str> = p["words"].as_array().unwrap().iter().map(|w| w.as_str().unwrap()).collect();
                println!("  {} {}[{}] {}: {}", g["kind"].as_str().unwrap(), p["lang"].as_str().unwrap_or(""), p["by"].as_str().unwrap(), words.len(), words[..words.len().min(30)].join(", "));
                if web && g["kind"] == "family" {
                    why(word, &of, &words[..words.len().min(12)]);
                }
            }
        }
    };
    let (began, mut steps, mut longest) = (Instant::now(), 0, (0.0, String::new()));
    if std::env::var("TELL").is_ok() {
        *shared::DONE.lock().unwrap() = Some(done);
    }
    let mut lang = Value::Null;
    while make {
        MOST.store(NOW.load(Ordering::Relaxed), Ordering::Relaxed);
        let t = Instant::now();
        let step = call(&e, "weave", json!({}));
        let took = t.elapsed().as_secs_f64();
        if took > longest.0 {
            longest = (took, step.to_string());
        }
        if step["lang"] != lang || step["stage"] != "web" {
            println!("{:7.1} s {:5} MB {step}", began.elapsed().as_secs_f64(), MOST.load(Ordering::Relaxed) >> 20);
            lang = step["lang"].clone();
        }
        steps += 1;
        if step["stage"] != "web" {
            break;
        }
    }
    println!("{steps} steps, the longest {:.1} s: {}", longest.0, longest.1);
    for word in words {
        show(word, false);
        show(word, true);
    }
}
/// Dictionaries that have words of all languages, each under its name.
fn wholes(cache: &str) -> HashSet<String> {
    let files = std::fs::read_dir(cache).unwrap().flatten().filter(|f| f.metadata().is_ok_and(|m| m.len() > 0));
    files.filter_map(|f| Some(f.file_name().to_str()?.strip_suffix(".langs")?.split('-').next()?.to_string())).collect()
}
/// What a reader sees, line by line.
fn shown(dir: &str, cache: &str, words: &str, out: &Path) {
    let e = engine(dir, cache);
    call(&e, "refresh", Value::Null);
    let all = call(&e, "dicts", Value::Null);
    let from: HashMap<&str, &str> = all.as_array().unwrap().iter().map(|d| (d["id"].as_str().unwrap(), d["from"].as_str().unwrap_or(""))).collect();
    let whole = wholes(cache);
    let text = std::fs::read_to_string(words).unwrap();
    let asked: Vec<(&str, &str)> = text.lines().filter_map(|l| l.split_once('\t')).map(|(l, w)| (l, w.split('\t').next().unwrap())).collect();
    let (next, to) = (AtomicUsize::new(0), Mutex::new(BufWriter::new(File::create(out).unwrap())));
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            s.spawn(|| {
                while let Some((lang, word)) = asked.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let found = call(&e, "lookup", json!({ "word": word }));
                    let of: Vec<Value> = found["dicts"].as_array().into_iter().flatten().filter(|d| from.get(d["id"].as_str().unwrap()) == Some(lang) || whole.contains(d["id"].as_str().unwrap())).map(|d| json!({ "id": d["id"], "word": d["word"] })).collect();
                    let mut lines = String::new();
                    let mut likely = Value::Null;
                    for web in [true, false] {
                        let all = call(&e, "related_all", json!({ "of": of, "web": web }));
                        if web && !all["langs"].as_array().unwrap().iter().any(|l| l["lang"] == **lang) {
                            continue;
                        }
                        for g in all["groups"].as_array().into_iter().flatten() {
                            // A dictionary of all languages may have the word in others too.
                            for p in g["parts"].as_array().unwrap().iter().filter(|p| p["lang"].as_str().is_none_or(|l| l == *lang)) {
                                let place = match (g["kind"].as_str().unwrap(), p["by"].as_str().unwrap()) {
                                    ("family", _) if !web => "old",
                                    ("family", "?") | ("maybe", "family") => "maybe",
                                    ("family", _) => "list",
                                    _ => continue,
                                };
                                let words: Vec<&str> = p["words"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
                                for (i, w) in words.iter().enumerate() {
                                    if i % 60 == 0 {
                                        likely = call(&e, "related_why", json!({ "of": of, "words": words[i..].iter().take(60).collect::<Vec<_>>(), "meaning": true }));
                                    }
                                    let p = likely[w]["likely"].as_f64().unwrap_or(-1.0);
                                    lines += &format!("{lang}\t{}\t{}\t{p:.3}\t{place}\t{i}\t{w}\n", key(lang, word), key(lang, w));
                                }
                            }
                        }
                    }
                    if lines.is_empty() {
                        lines = format!("{lang}\t{}\t\t-1\tnone\t0\t{} dictionaries\n", key(lang, word), of.len());
                    }
                    to.lock().unwrap().write_all(lines.as_bytes()).unwrap();
                }
            });
        }
    });
}
/// As the webs have a word.
fn key(lang: &str, w: &str) -> String {
    shared::letters(&shared::headword(lang, w, &dict_core::fold_marks(w))).map_or_else(|| dict_core::fold(w), |l| shared::plain_text(&String::from_utf16_lossy(&l)))
}
fn tongues(dir: &str, cache: &str, words: &str, out: &Path) {
    let e = engine(dir, cache);
    call(&e, "refresh", Value::Null);
    let notes: Value = serde_json::from_slice(&std::fs::read(Path::new(cache).join("webs.json")).unwrap()).unwrap();
    let langs: Vec<(&String, HashSet<&str>, Option<web::Web>)> = notes["langs"].as_object().unwrap().iter().filter(|l| l.1["made"] == true).map(|(l, of)| {
        let web = File::open(format!("{cache}/web-{l}.web")).ok().and_then(|f| web::Web::open(Arc::new(f)).ok());
        (l, of["own"].as_array().unwrap().iter().filter_map(Value::as_str).collect(), web)
    }).collect();
    let text = std::fs::read_to_string(words).unwrap();
    let asked: Vec<(&str, &str)> = text.lines().filter_map(|l| l.split_once('\t')).map(|(l, w)| (l, w.split('\t').next().unwrap())).collect();
    let (next, to) = (AtomicUsize::new(0), Mutex::new(BufWriter::new(File::create(out).unwrap())));
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            s.spawn(|| {
                while let Some((lang, word)) = asked.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let found = call(&e, "lookup", json!({ "word": word }));
                    let of: Vec<Value> = found["dicts"].as_array().into_iter().flatten().map(|d| json!({ "id": d["id"], "word": d["names"].get(0).unwrap_or(&d["word"]) })).collect();
                    let there = langs.iter().filter_map(|(l, own, web)| {
                        let n = of.iter().filter(|d| own.contains(d["id"].as_str().unwrap())).count();
                        let has = web.as_ref().map_or(0, |w| w.knows(&key(l, word)) as u8 + w.number(&key(l, word)).is_some() as u8);
                        (n > 0).then(|| format!("{l}:{n}/{}:{has}", own.len()))
                    });
                    let there = there.collect::<Vec<_>>().join(" ");
                    let shown = call(&e, "related_all", json!({ "of": of, "web": true }));
                    let shown: Vec<&str> = shown["langs"].as_array().into_iter().flatten().filter_map(|l| l["lang"].as_str()).collect();
                    to.lock().unwrap().write_all(format!("{lang}\t{word}\t{there}\t{}\n", shown.join(" ")).as_bytes()).unwrap();
                }
            });
        }
    });
}
fn lists(webs: &Path, words: &str, models: &Path, out: &Path) {
    let text = std::fs::read_to_string(words).unwrap();
    let mut asked: HashMap<&str, Vec<String>> = HashMap::new();
    for (lang, w) in text.lines().filter_map(|l| l.split_once('\t')) {
        if let Some(w) = shared::letters(&dict_core::fold_marks(w.split('\t').next().unwrap())) {
            asked.entry(lang).or_default().push(String::from_utf16_lossy(&w));
        }
    }
    std::fs::create_dir_all(out).unwrap();
    let all: Vec<_> = asked.into_iter().collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            s.spawn(|| {
                while let Some((lang, words)) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let Some(web) = File::open(webs.join(format!("{lang}.web"))).ok().and_then(|f| web::Web::open(Arc::new(f)).ok()) else { continue };
                    let trees = |n: usize| [lang, "all"].iter().find_map(|of| shared::Trees::read(&std::fs::read_to_string(models.join(format!("{of}.{n}.txt"))).ok()?));
                    let (two, three) = (trees(2).unwrap(), trees(3));
                    let mut words = words.clone();
                    words.sort_unstable();
                    words.dedup();
                    let mut lines = String::new();
                    for w in words {
                        for r in web.near(&w, None, &two, three.as_ref(), 0.2).unwrap_or_default() {
                            lines += &format!("{}\t{}\t{:.4}\t{:.4}", shared::plain_text(&w), shared::plain_text(&r.word), r.likely, r.place);
                            r.x[1..].iter().for_each(|x| lines += &format!("\t{x:.4}"));
                            lines.push('\n');
                        }
                    }
                    std::fs::write(out.join(format!("{lang}.top.tsv")), lines).unwrap();
                }
            });
        }
    });
}
/// What the lists of the webs make of pairs of words, see `research/shared/paronyms`: to each line of a language, two columns of any kind and two words
/// how likely the second is akin in the list of the first, as the web shows it and by itself. A minus where the web lacks one of them.
fn paronyms(cache: &str, pairs: &str, out: &Path, flag: &dyn Fn(&str) -> Option<String>) {
    knobs(flag);
    let (folds, marks) = (folds_of(flag), flag("--said").is_some());
    let text = std::fs::read_to_string(pairs).unwrap();
    let mut asked: std::collections::BTreeMap<(&str, &str), Vec<(&str, &str)>> = Default::default();
    for l in text.lines() {
        let c: Vec<&str> = l.split('\t').collect();
        asked.entry((c[0], c[3])).or_default().push((l, c[4]));
    }
    let asked: Vec<_> = asked.into_iter().collect();
    let langs: std::collections::BTreeSet<&str> = asked.iter().map(|a| a.0 .0).collect();
    // The lists of common words tell Bokmål from Nynorsk, and Croatian not from Serbian.
    let web = |l: &str| ["no", "hr", "sr"].into_iter().filter(|x| matches!((l, *x), ("nb", "no") | ("sh", "hr" | "sr"))).chain([l]).find_map(|x| web::Web::open(Arc::new(File::open(format!("{cache}/web-{x}.web")).ok()?)).ok());
    let webs: HashMap<&str, web::Web> = langs.into_iter().filter_map(|l| Some((l, web(l)?))).collect();
    let [_, two, three, ..] = shared::Trees::own();
    let (next, to) = (AtomicUsize::new(0), Mutex::new(BufWriter::new(File::create(out).unwrap())));
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            s.spawn(|| {
                while let Some(((lang, a), others)) = asked.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let Some(web) = webs.get(lang) else { continue };
                    let id = |w: &str| web.number(&key_of(lang, w));
                    let mut lines = String::new();
                    let own = id(a);
                    let near: HashMap<String, f32> = own.and_then(|w| web.near(&web.word(w)?, None, folds.get(*lang).unwrap_or(two), Some(three), 0.2)).unwrap_or_default().into_iter().map(|n| (n.word, n.likely)).collect();
                    let kin: HashMap<u32, f32> = own.and_then(|w| web.kin(w)).unwrap_or_default().into_iter().collect();
                    let said: HashMap<u32, [f32; 2]> = own.filter(|_| marks).and_then(|w| web.kin_said(w)).unwrap_or_default().into_iter().map(|r| (r.0, r.2)).collect();
                    for (line, b) in others {
                        let line = id(b).and_then(|c| said.get(&c)).filter(|_| marks).map_or_else(|| line.to_string(), |s| format!("{line}\t{}\t{}", s[0], s[1]));
                        lines += &match (own, id(b)) {
                            (Some(w), Some(c)) if w == c => format!("{line}\t1\t1\n"),
                            (Some(_), Some(c)) => format!("{line}\t{:.3}\t{:.3}\n", near.get(&web.word(c).unwrap()).unwrap_or(&0.0), kin.get(&c).unwrap_or(&0.0)),
                            _ => format!("{line}\t-\t-\n"),
                        };
                    }
                    to.lock().unwrap().write_all(lines.as_bytes()).unwrap();
                }
            });
        }
    });
}
/// All that the webs believe of some words: for each relative how likely it is as a question finds it, and in the row, what dictionaries state, and
/// how many have it. A minus where the row or the question lacks it.
fn believed(cache: &str, words: &str, out: &Path, flag: &dyn Fn(&str) -> Option<String>) {
    knobs(flag);
    let text = std::fs::read_to_string(words).unwrap();
    let mut asked: std::collections::BTreeMap<&str, Vec<&str>> = Default::default();
    text.lines().filter_map(|l| l.split_once('\t')).for_each(|(l, w)| asked.entry(l).or_default().push(w.split('\t').next().unwrap()));
    let [_, two, three, ..] = shared::Trees::own();
    let mut to = BufWriter::new(File::create(out).unwrap());
    for (lang, words) in asked {
        let Ok(file) = File::open(format!("{cache}/web-{lang}.web")) else { continue };
        let web = web::Web::open(Arc::new(file)).unwrap();
        let (next, found) = (AtomicUsize::new(0), Mutex::<Vec<(usize, String)>>::default());
        std::thread::scope(|s| {
            for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
                s.spawn(|| while let Some((i, word)) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, *words.get(i)?))) {
                    let Some(w) = web.number(&key_of(lang, word)) else { continue };
                    let mut all: HashMap<u32, [String; 4]> = web.kin_said(w).unwrap().into_iter().map(|(c, p, said)| (c, ["-".into(), format!("{p:.3}"), said[0].to_string(), said[1].to_string()])).collect();
                    for n in web.near(&web.word(w).unwrap(), None, two, Some(three), 0.2).unwrap_or_default() {
                        all.entry(web.number(&n.word).unwrap()).or_insert_with(|| std::array::from_fn(|_| "-".into()))[0] = format!("{:.3}", n.likely);
                    }
                    let mut all: Vec<_> = all.into_iter().collect();
                    all.sort_by_key(|x| x.0);
                    let lines = all.iter().map(|(c, x)| format!("{lang}\t{word}\t{}\t{}\t{}\n", web.word(*c).unwrap(), x.join("\t"), web.books(*c).unwrap())).collect();
                    found.lock().unwrap().push((i, lines));
                });
            }
        });
        let mut found = found.into_inner().unwrap();
        found.sort();
        found.iter().for_each(|f| to.write_all(f.1.as_bytes()).unwrap());
    }
}
/// How long a question takes, one after another: the mean, half of them, and 95 of 100.
fn times(cache: &str, words: &str) {
    let text = std::fs::read_to_string(words).unwrap();
    let mut asked: std::collections::BTreeMap<&str, Vec<&str>> = Default::default();
    text.lines().filter_map(|l| l.split_once('\t')).for_each(|(l, w)| asked.entry(l).or_default().push(w.split('\t').next().unwrap()));
    let [_, two, three, ..] = shared::Trees::own();
    for (lang, words) in asked {
        let Ok(file) = File::open(format!("{cache}/web-{lang}.web")) else { continue };
        let web = web::Web::open(Arc::new(file)).unwrap();
        let mut all: Vec<f64> = words.iter().filter_map(|word| {
            let key = key_of(lang, word);
            let t = Instant::now();
            web.near(&key, None, two, Some(three), 0.65)?;
            Some(t.elapsed().as_secs_f64() * 1000.0)
        }).collect();
        all.sort_by(f64::total_cmp);
        println!("{lang}: {} words, {:.2} ms, half of them within {:.2}, 95 of 100 within {:.2}, all within {:.2}", all.len(), all.iter().sum::<f64>() / all.len() as f64, all[all.len() / 2], all[all.len() * 95 / 100], all[all.len() - 1]);
    }
}
/// Of each pair of a file (a language, two words, and more): what words they are forms of, what the web believes of the pair, and the best word between them.
fn led(cache: &str, pairs: &str, out: &str) {
    let text = std::fs::read_to_string(pairs).unwrap();
    let mut to = BufWriter::new(File::create(out).unwrap());
    let mut lines: Vec<&str> = text.lines().collect();
    lines.sort();
    for run in lines.chunk_by(|a, b| a.split('\t').next() == b.split('\t').next()) {
        let lang = run[0].split('\t').next().unwrap();
        let web = web::Web::open(Arc::new(File::open(format!("{cache}/web-{lang}.web")).unwrap())).unwrap();
        for line in run {
            let v: Vec<&str> = line.split('\t').collect();
            let (Some(a), Some(b)) = (web.number(v[1]), web.number(v[2])) else { continue };
            let main = |i: u32| { let w = web.word(i).unwrap(); let m = web.word(web.number(&w).unwrap()).unwrap(); if m == w { "-".to_string() } else { m } };
            let (x, y): (HashMap<u32, f32>, Vec<(u32, f32)>) = (web.kin(a).unwrap().into_iter().collect(), web.kin(b).unwrap());
            let mut by: Vec<(f32, f32, u32)> = y.iter().filter_map(|(m, p)| Some((*x.get(m)?, *p, *m))).collect();
            by.sort_by(|a, b| (b.0 * b.1).total_cmp(&(a.0 * a.1)));
            let good: Vec<_> = by.iter().filter(|b| b.0 * b.1 >= 0.5).collect();
            let forms = good.iter().filter(|g| main(g.2) != "-").count();
            let best = by.first().map_or("-\t0\t0\t-".to_string(), |(p, q, m)| format!("{}\t{p:.3}\t{q:.3}\t{}", web.word(*m).unwrap(), main(*m)));
            writeln!(to, "{line}\t{}\t{}\t{:.3}\t{best}\t{}\t{forms}\t{}\t{}", main(a), main(b), x.get(&b).copied().unwrap_or(0.0), good.len(), web.books(a).unwrap(), web.books(b).unwrap()).unwrap();
        }
    }
}
/// How a web comes from one word to others: what it believes of the two, and the words between them with what it believes of these.
fn paths(file: &str, word: &str, others: &[&str]) {
    let web = web::Web::open(Arc::new(File::open(file).unwrap())).unwrap();
    let id = |w: &str| web.number(&dict_core::fold(w));
    let Some(w) = id(word) else { return println!("{word} is not there") };
    let [_, two, three, ..] = shared::Trees::own();
    let form = |w: &str, i: u32| Some(web.word(i).unwrap()).filter(|m| *m != dict_core::fold(w)).map_or(String::new(), |m| format!(" ({m})"));
    let near = web.near(&web.word(w).unwrap(), None, two, Some(three), 0.0).unwrap();
    let kin: HashMap<u32, f32> = web.kin(w).unwrap().into_iter().collect();
    for other in others {
        let Some(c) = id(other) else { println!("{other} is not there"); continue };
        let there = web.word(c).unwrap();
        let mut by: Vec<(f32, f32, u32)> = web.kin(c).unwrap().into_iter().filter_map(|(m, p)| Some((*kin.get(&m)?, p, m))).collect();
        by.sort_by(|a, b| (b.0 * b.1).total_cmp(&(a.0 * a.1)));
        let by: Vec<String> = by.iter().take(9).map(|(a, b, m)| format!("{} {a:.2} {b:.2}", web.word(*m).unwrap())).collect();
        let p = near.iter().position(|n| n.word == there).map(|i| (i, near[i].likely));
        println!("{word}{} {other}{}: by itself {:.3}, in the list {p:.3?}, by {}", form(word, w), form(other, c), kin.get(&c).copied().unwrap_or(0.0), by.join(", "));
    }
}
fn near(file: &str, models: &str, words: &[&str]) {
    let web = web::Web::open(Arc::new(File::open(file).unwrap())).unwrap();
    let trees = |n: usize| std::fs::read_to_string(Path::new(models).join(format!("all.{n}.txt"))).ok().and_then(|t| shared::Trees::read(&t));
    let (two, three) = (trees(2).unwrap(), trees(3));
    for word in words {
        let since = Instant::now();
        let key = dict_core::fold(word);
        let marks = twins::marks(word, &key.encode_utf16().collect::<Vec<_>>());
        let key = shared::headword(if file.ends_with("-vi.web") { "vi" } else { "" }, word, &key);
        let row = web.near(&key, marks, &two, three.as_ref(), 0.25);
        let took = since.elapsed();
        let row: Vec<String> = row.unwrap_or_default().iter().map(|r| format!("{} {:.2}", r.word, r.likely)).collect();
        println!("{word} ({took:.0?}): {}", row.join(", "));
        // Meanings one after another, each word with the number of languages, and a star where a dictionary calls it a synonym.
        let same = web.same(&key, marks).unwrap_or_default();
        for sense in 0..=same.iter().map(|o| o.sense).max().unwrap_or(0) {
            let some: Vec<String> = same.iter().filter(|o| o.sense == sense).map(|o| format!("{} {}{}", o.word, o.languages, if o.named { "*" } else { "" })).collect();
            println!("  {}", some.join(", "));
        }
    }
}
