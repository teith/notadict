//! Related words of real dictionaries, to look at and to measure:
//! `related <folder> <cache folder> [--new] [--raw=<characters>] [--only=<group>,<group>] <words | number>`.
//! `--all` asks all dictionaries that have the word at once, as "All dictionaries" in the side panel does, and goes
//! through their common list of words. The dictionaries have to be ready.
//! A number stands for so many words at random. `--new` makes the index and the files with
//! relations again and tells how long each takes, `--raw` shows the beginning of the article too.

use dict_core::{Engine, Error, Look, Result, Source, Store, Vfs};
use serde_json::{json, Value};
use std::{path::{Path, PathBuf}, sync::Arc, time::{Duration, Instant}};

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
        Ok(Arc::new(std::fs::File::open(self.0.join(path)).map_err(Error::Io)?))
    }
}
impl Store for Dir {
    fn get(&self, name: &str) -> Option<Source> {
        Some(Arc::new(std::fs::File::open(self.0.join(name)).ok()?))
    }
    fn put(&self, name: &str, data: &[u8]) -> Result<()> {
        Ok(std::fs::write(self.0.join(name), data)?)
    }
    fn remove(&self, name: &str) {
        let _ = std::fs::remove_file(self.0.join(name));
    }
}

fn main() {
    let (flags, rest): (Vec<String>, Vec<String>) = std::env::args().skip(1).partition(|a| a.starts_with("--"));
    let [dir, cache, what @ ..] = &rest[..] else { panic!("related <folder> <cache> [--new] [--raw=n] [--only=group,group] <words | number>") };
    let flag = |name: &str| flags.iter().find_map(|f| f.strip_prefix(name)).map(|v| v.trim_start_matches('='));
    let raw: usize = flag("--raw").map_or(0, |v| v.parse().unwrap_or(1000));
    let only: Vec<&str> = flag("--only").map_or(vec![], |v| v.split(',').collect());
    std::fs::create_dir_all(cache).unwrap();
    // Megabytes of the index of a dictionary, or of its files with relations.
    let size = |id: &str, related: bool| -> f64 {
        let files = std::fs::read_dir(cache).unwrap().flatten().map(|e| e.path());
        let kind = |p: &PathBuf| p.extension().is_some_and(|x| (x == "kin" || x.to_string_lossy().starts_with("ties")) == related);
        files.filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(id) && kind(p)).map(|f| f.metadata().unwrap().len() as f64 / 1e6).sum()
    };
    let e = Engine::new(Arc::new(Dir(dir.into())), Arc::new(Dir(cache.into())));
    let call = |method: &str, args: Value| e.call(method, &args).unwrap_or_else(|e| json!({ "error": e.to_string() }));
    let dicts = call("refresh", Value::Null);
    if flag("--all").is_some() {
        return all(&call, &dicts, what);
    }
    for d in dicts.as_array().unwrap() {
        let id = d["id"].as_str().unwrap();
        let t = Instant::now();
        let d = if d["state"] == "new" || flag("--new").is_some() { call("index", json!({ "id": id, "again": true })) } else { d.clone() };
        let indexed = t.elapsed();
        let count = d["words"].as_u64().unwrap_or(0);
        if d["state"] != "ready" || count == 0 {
            println!("== {}: {} {}", d["name"], d["state"], d["error"]);
            continue;
        }
        let (all, mut longest, mut at) = (Instant::now(), Duration::ZERO, String::new());
        let end = loop {
            let t = Instant::now();
            let step = call("relate", json!({ "id": id }));
            if t.elapsed() > longest {
                (longest, at) = (t.elapsed(), format!("{} {:.2}", step["stage"].as_str().unwrap_or(""), step["done"].as_f64().unwrap_or(0.0)));
            }
            if step["stage"] != "list" && step["stage"] != "read" {
                break step;
            }
        };
        println!(
            "== {} [{}] {}>{}, {count} words; index {indexed:.2?}, {:.1} MB; files {:.2?}, longest step {longest:.0?} ({at}), {:.1} MB {}",
            d["name"].as_str().unwrap(),
            d["format"].as_str().unwrap(),
            d["from"].as_str().unwrap_or(""),
            d["to"].as_str().unwrap_or(""),
            size(id, false),
            all.elapsed(),
            size(id, true),
            end["error"].as_str().unwrap_or("")
        );

        let words: Vec<String> = match what.first().and_then(|n| n.parse::<usize>().ok()) {
            Some(n) => {
                let mut x = 0x9e37_79b9_7f4a_7c15u64;
                let mut one = || {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    Some(call("neighbours", json!({ "id": id, "from": x % count, "limit": 1 }))["words"][0][1].as_str()?.to_string())
                };
                (0..n).filter_map(|_| one()).collect()
            }
            None => what.to_vec(),
        };
        let (mut times, mut some, mut total) = (Vec::new(), 0, 0);
        for w in &words {
            let t = Instant::now();
            let r = call("related", json!({ "id": id, "word": w }));
            times.push((t.elapsed(), w));
            let mut line = String::new();
            for g in r["groups"].as_array().into_iter().flatten().filter(|g| only.is_empty() || only.iter().any(|o| g["kind"] == *o)) {
                line += &format!("\n  {}:", g["kind"].as_str().unwrap());
                for p in g["parts"].as_array().unwrap() {
                    let list: Vec<&str> = p["words"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
                    total += list.len();
                    let by = p["by"].as_str().unwrap();
                    line += &if by.is_empty() { String::from(" ") } else { format!(" [{by}] ") };
                    line += &list[..list.len().min(20)].join(", ");
                    if list.len() > 20 {
                        line += &format!(" … {}", list.len());
                    }
                }
            }
            some += !line.is_empty() as usize;
            if raw > 0 {
                let page = call("article", json!({ "id": id, "word": w }));
                let page = page["html"].as_str().unwrap_or("");
                println!("\n~~ {w}: {}", page[page.find("<body").unwrap_or(0)..].chars().take(raw).collect::<String>());
            }
            if !line.is_empty() || !what.is_empty() && words.len() < 20 {
                println!("{}{line}", r["word"].as_str().unwrap_or(w));
            }
        }
        times.sort();
        if let Some((worst, w)) = times.last() {
            println!("   answers: half within {:.1?}, nine of ten within {:.1?}, the longest {worst:.1?} ({w}); {some} of {} have any, {} words each", times[times.len() / 2].0, times[times.len() * 9 / 10].0, words.len(), total / words.len());
        }
    }
}

/// Times of the common lists of all dictionaries.
fn all(call: &dyn Fn(&str, Value) -> Value, dicts: &Value, what: &[String]) {
    let timed = |method: &str, args: Value| {
        let t = Instant::now();
        (call(method, args), t.elapsed())
    };
    let ids: Vec<&str> = dicts.as_array().unwrap().iter().filter_map(|d| d["id"].as_str()).collect();
    println!("{} dictionaries", ids.len());
    let words: Vec<String> = match what.first().and_then(|n| n.parse::<u64>().ok()) {
        Some(n) => {
            let count = call("leaf", json!({ "ids": ids, "from": 0, "limit": 1 }))["count"].as_u64().unwrap();
            (0..n).filter_map(|i| Some(call("leaf", json!({ "ids": ids, "from": count / n * i + 7, "limit": 1 }))["words"][0][1].as_str()?.to_string())).collect()
        }
        None => what.to_vec(),
    };
    let show = |mut times: Vec<Duration>, name: &str| {
        times.sort();
        if let Some(last) = times.last() {
            println!("{name}: half {:.1?}, nine of ten {:.1?}, longest {last:.1?}", times[times.len() / 2], times[times.len() * 9 / 10]);
        }
    };
    let mut times: [Vec<Duration>; 5] = Default::default();
    let mut many = 0;
    for w in &words {
        let found = call("lookup", json!({ "word": w }));
        let of: Vec<Value> = found["dicts"].as_array().unwrap().iter().map(|d| json!({ "id": d["id"], "word": d["word"] })).collect();
        let its: Vec<&Value> = of.iter().map(|d| &d["id"]).collect();
        many += of.len();
        let (r, first) = timed("related_all", json!({ "of": of }));
        let (_, again) = timed("related_all", json!({ "of": of }));
        let (l, list) = timed("leaf", json!({ "ids": its, "word": w, "limit": 120 }));
        let (up, before) = timed("leaf", json!({ "ids": its, "to": l["words"][0][0], "limit": 120 }));
        let (_, middle) = timed("leaf", json!({ "ids": its, "middle": l["count"].as_u64().unwrap_or(0) / 3, "limit": 120 }));
        [first, again, list, before, middle].into_iter().zip(&mut times).for_each(|(t, all)| all.push(t));
        if words.len() <= 12 {
            println!("# {w}: {} dictionaries, {} to be made, {first:.1?}, then {again:.1?}", of.len(), r["left"]);
            for g in r["groups"].as_array().unwrap() {
                let part = |p: &Value| format!("[{}] {}", p["by"].as_str().unwrap(), p["words"].as_array().unwrap().iter().take(25).filter_map(Value::as_str).collect::<Vec<_>>().join(", "));
                let count: usize = g["parts"].as_array().unwrap().iter().map(|p| p["words"].as_array().unwrap().len()).sum();
                println!("  {} {count}: {}", g["kind"].as_str().unwrap(), g["parts"].as_array().unwrap().iter().take(6).map(part).collect::<Vec<_>>().join(" "));
            }
            let row = |v: &Value| v["words"].as_array().unwrap().iter().filter_map(|w| w[1].as_str()).collect::<Vec<_>>().join(" | ");
            println!("  list of {}, at {}: … {} ‖ {}", l["count"], l["at"], row(&up).chars().rev().take(80).collect::<Vec<_>>().into_iter().rev().collect::<String>(), row(&l).chars().take(200).collect::<String>());
        }
    }
    println!("{} words, {:.1} dictionaries each", words.len(), many as f64 / words.len().max(1) as f64);
    for (times, name) in times.into_iter().zip(["related, first time", "related again", "list at the word", "list before", "list at a third"]) {
        show(times, name);
    }
}
