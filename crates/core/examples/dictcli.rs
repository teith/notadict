//! Try the core from a terminal: `dictcli <folder> <cache folder> <method> [json]`.
//! Indexes whatever is new first. With `FREE=300` it does that like a phone with 300 MB of
//! free memory.

use dict_core::{Draft, Engine, Error, Look, Result, Source, Store, Vfs};
use serde_json::{json, Value};
use std::{path::{Path, PathBuf}, sync::Arc, time::Instant};

struct Dir(PathBuf);
fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, u64)>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(m) = e.metadata() else { continue };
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
    fn write(&self, name: &str, fill: &mut dyn FnMut(&mut dyn Draft) -> Result<()>) -> Result<()> {
        fill(&mut std::fs::File::create(self.0.join(name))?)
    }
    #[cfg(unix)]
    fn free(&self) -> Option<u64> {
        Some(std::env::var("FREE").ok()?.parse::<u64>().ok()? << 20)
    }
    #[cfg(unix)]
    fn scratch(&self) -> std::io::Result<Arc<dyn dict_core::Scratch>> {
        let path = self.0.join("sort.tmp");
        let file = std::fs::File::options().read(true).write(true).create(true).truncate(true).open(&path)?;
        std::fs::remove_file(path)?;
        Ok(Arc::new(file))
    }
    fn remove(&self, name: &str) {
        let _ = std::fs::remove_file(self.0.join(name));
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let [_, dir, cache, method, rest @ ..] = &a[..] else { panic!("dictcli <folder> <cache> <method> [json]") };
    std::fs::create_dir_all(cache).unwrap();
    let e = Engine::new(Arc::new(Dir(dir.into())), Arc::new(Dir(cache.into())));
    for d in e.call("refresh", &Value::Null).unwrap().as_array().unwrap() {
        if d["state"] == "new" {
            let t = Instant::now();
            let r = e.call("index", &json!({ "id": d["id"] })).unwrap();
            eprintln!("{} [{}] {} words, {:?} {}", r["name"], r["format"], r["words"], t.elapsed(), r["error"]);
        }
    }
    if method == "texts" {
        for d in e.call("dicts", &Value::Null).unwrap().as_array().unwrap().iter().filter(|d| d["texts"] == false) {
            let t = Instant::now();
            while e.call("index_text", &json!({ "id": d["id"] })).unwrap()["done"].as_f64() < Some(1.0) {}
            eprintln!("{}: text {:?}", d["name"], t.elapsed());
        }
    }
    let args = rest.first().map_or(Value::Null, |s| serde_json::from_str(s).unwrap());
    let t = Instant::now();
    let r = e.call(method, &args).unwrap();
    eprintln!("{method}: {:?}", t.elapsed());
    match r["html"].as_str() {
        Some(html) => println!("{html}"),
        None => println!("{r:#}"),
    }
}
