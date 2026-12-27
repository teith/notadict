//! Goes through real dictionaries and says what looks wrong:
//! `check <folder> <output folder> [samples per dictionary]`.
//! Writes report.json without texts of articles, and pages of a few articles to look at.

use dict_core::{Engine, Error, Look, Result, Source, Store, Vfs};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::{Path, PathBuf}, sync::Arc, time::Instant};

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

/// Values of an attribute in the part of a page that comes from the dictionary.
fn values<'a>(html: &'a str, start: &'a str) -> impl Iterator<Item = &'a str> {
    html.split(start).skip(1).filter_map(|s| s.split('"').next())
}

/// Markup that was meant to be converted but is shown to the reader.
fn leftovers(text: &str, dsl: bool) -> Option<&'static str> {
    let tag = |open: char, close: char| {
        text.split(open).skip(1).any(|s| {
            let Some((t, _)) = s.split_once(close) else { return false };
            let t = t.trim_start_matches('/').split([' ', '=']).next().unwrap_or("");
            ["b", "i", "u", "m", "m1", "m2", "m3", "c", "p", "t", "s", "ex", "com", "trn", "!trs", "ref", "url", "lang", "sup", "sub", "br", "div", "span", "font", "img", "a", "k"].contains(&t)
        })
    };
    if text.contains('\u{fffd}') {
        Some("wrong characters")
    } else if text.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\t' | '\r')) {
        Some("control characters")
    } else if dsl && tag('[', ']') {
        Some("DSL tags in the text")
    } else if tag('<', '>') {
        Some("HTML tags in the text")
    } else {
        None
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let [_, dir, out, rest @ ..] = &a[..] else { panic!("check <folder> <output folder> [samples]") };
    let samples: u64 = rest.first().map_or(300, |s| s.parse().unwrap());
    let out = PathBuf::from(out);
    let (cache, pages) = (out.join("cache"), out.join("pages"));
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::create_dir_all(&pages).unwrap();
    let e = Engine::new(Arc::new(Dir(dir.into())), Arc::new(Dir(cache)));
    // A damaged file must not stop the rest.
    let call = |method: &str, args: &Value| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| e.call(method, args))).unwrap_or_else(|_| Err("PANIC".into()))
    };
    let mut report = Vec::new();
    for (nth, d) in call("refresh", &Value::Null).unwrap().as_array().unwrap().iter().enumerate() {
        let start = Instant::now();
        let d = if d["state"] == "new" {
            call("index", &json!({ "id": d["id"] })).unwrap_or_else(|e| json!({ "path": d["path"], "name": d["name"], "state": "error", "error": e }))
        } else { d.clone() };
        let scan = start.elapsed().as_millis() as u64;
        let id = &d["id"];
        let mut row = json!({
            "path": d["path"], "name": d["name"], "format": d["format"], "from": d["from"], "to": d["to"],
            "bytes": d["size"], "words": d["words"], "scan_ms": scan, "error": d["error"],
        });
        eprintln!("{} [{}]: {} words, {scan} ms {}", d["path"], d["format"], d["words"], d["error"]);
        if d["state"] != "ready" {
            report.push(row);
            continue;
        }
        let total = d["words"].as_u64().unwrap_or(0);
        let mut troubles: BTreeMap<String, (u64, Vec<String>)> = BTreeMap::new();
        let mut pictured = false;
        let (mut looked, mut slowest, mut spent, mut kept) = (0u64, (0, String::new()), 0u128, 0);
        for k in 0..samples.min(total) {
            let from = k * total / samples.min(total);
            let page = call("headwords", &json!({ "id": id, "from": from, "limit": 1 }));
            let Some(word) = page.ok().and_then(|p| p["words"][0].as_str().map(String::from)) else { continue };
            looked += 1;
            let start = Instant::now();
            let shown = call("article", &json!({ "id": id, "word": word }));
            let took = start.elapsed().as_micros();
            spent += took;
            if took > slowest.0 {
                slowest = (took, word.clone());
            }
            let mut found: Vec<String> = Vec::new();
            match &shown {
                Err(e) => found.push(format!("error: {e}")),
                Ok(v) if !v["html"].as_str().unwrap().contains("<article") => found.push("no article".into()),
                Ok(v) => {
                    let html = v["html"].as_str().unwrap();
                    let body = html.split_once("</head>").map_or("", |b| b.1);
                    let text = call("text", &json!({ "id": id, "word": word })).unwrap_or_default();
                    let text = text.as_str().unwrap_or("");
                    if text.trim().lines().count() < 2 && !body.contains("<img") && !body.contains("sound:") {
                        found.push("nothing but the word".into());
                    }
                    // Brackets in other formats are just brackets.
                    found.extend(leftovers(text, d["format"] == "DSL" || d["format"] == "LSD").map(String::from));
                    if values(body, " src=\"").any(|s| !s.starts_with("data:")) {
                        found.push("missing picture".into());
                    }
                    if let Some(s) = values(body, "href=\"").find(|s| s.starts_with("sound:")) {
                        if call("media", &json!({ "id": id, "name": s })).map_or(true, |m| m["mime"].is_null()) {
                            found.push("missing sound".into());
                        }
                    }
                }
            }
            let new = found.iter().any(|f| !troubles.contains_key(f));
            for f in found {
                let t = troubles.entry(f).or_default();
                t.0 += 1;
                if t.1.len() < 5 {
                    t.1.push(word.clone());
                }
            }
            let html = shown.as_ref().ok().and_then(|v| v["html"].as_str()).unwrap_or("");
            let picture = !pictured && values(html, " src=\"").any(|s| s.starts_with("data:"));
            pictured |= picture;
            // Three ordinary articles from the middle, the first with a picture, and the first of every trouble.
            let ordinary = kept < 3 && k >= samples.min(total) / 4 * (kept + 1);
            if new || ordinary || picture {
                kept += ordinary as u64;
                for dark in [false, true] {
                    let look = json!({ "dark": dark });
                    if let Ok(v) = call("article", &json!({ "id": id, "word": word, "look": look })) {
                        let kind = if new { "trouble" } else if picture { "picture" } else { "plain" };
                        let name = format!("{nth:02}-{kind}-{k}-{}.html", if dark { "dark" } else { "light" });
                        let _ = std::fs::write(pages.join(name), v["html"].as_str().unwrap());
                    }
                }
            }
        }
        row["looked"] = json!(looked);
        row["average_us"] = json!(spent as u64 / looked.max(1));
        row["slowest"] = json!({ "us": slowest.0 as u64, "word": slowest.1 });
        row["troubles"] = json!(troubles.iter().map(|(k, v)| (k.clone(), json!({ "count": v.0, "words": v.1 }))).collect::<BTreeMap<_, _>>());
        report.push(row);
    }
    std::fs::write(out.join("report.json"), serde_json::to_vec_pretty(&report).unwrap()).unwrap();
}
