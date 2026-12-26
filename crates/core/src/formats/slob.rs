//! Slob, the format of Aard 2: a sorted list of keys that point at items in
//! compressed bins. Everything is big-endian. Layout as described by its author
//! at https://github.com/itkach/slob.

use super::{base_name, dsl::{escape, heads_html}, resource_key, told, Article, Dictionary, Meta, Sink};
use crate::{bad, engine::Vfs, io::{read_vec, ReadAt}, Error, Result, Source};
use std::{collections::HashMap, io::Read, sync::{Arc, Mutex}};

pub struct Slob {
    src: Source,
    meta: Meta,
    about: Option<String>,
    packing: String,
    /// Kinds of content, such as `text/html;charset=utf-8`.
    types: Vec<String>,
    keys: Table,
    bins: Table,
    /// The bins opened last: neighbours are often needed together.
    cache: Mutex<Vec<(u64, Arc<Vec<u8>>)>>,
}

/// A count, that many positions, and the things at those positions.
struct Table {
    count: u64,
    at: u64,
}
impl Table {
    fn open(src: &dyn ReadAt, at: u64) -> Result<Self> {
        let count = number(&read_vec(src, at, 4)?);
        if count * 8 > src.len() {
            return bad("the list is longer than the file");
        }
        Ok(Table { count, at: at + 4 })
    }
    fn data(&self) -> u64 {
        self.at + self.count * 8
    }
    fn place(&self, src: &dyn ReadAt, n: u64) -> Result<u64> {
        if n >= self.count {
            return bad("no such item");
        }
        number(&read_vec(src, self.at + n * 8, 8)?).checked_add(self.data()).map_or_else(|| bad("position"), Ok)
    }
}

fn number(b: &[u8]) -> u64 {
    b.iter().fold(0, |v, &b| v << 8 | b as u64)
}

/// Reads fields one after another from a piece that is already in memory.
struct Fields<'a>(&'a [u8]);
impl<'a> Fields<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if n > self.0.len() {
            return bad("a field is cut");
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn number(&mut self, size: usize) -> Result<u64> {
        Ok(number(self.take(size)?))
    }
    /// Text after its length, which takes `size` bytes.
    fn text(&mut self, size: usize) -> Result<String> {
        let n = self.number(size)? as usize;
        let mut b = self.take(n)?;
        // Room is left in tags, so that they can be edited in place.
        if size == 1 && n == 255 {
            b = b.split(|&b| b == 0).next().unwrap();
        }
        Ok(String::from_utf8_lossy(b).into_owned())
    }
}

impl Slob {
    pub fn open(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let src = vfs.open(path)?;
        let head = read_vec(&*src, 0, src.len().min(1 << 20))?;
        let mut f = Fields(&head);
        if f.take(8).ok() != Some(b"!-1SLOB\x1f") {
            return bad("not a slob");
        }
        f.take(16)?;
        let encoding = f.text(1)?.to_lowercase();
        if !matches!(encoding.as_str(), "utf-8" | "utf8" | "ascii") {
            return Err(Error::Unsupported(format!("slob in {encoding}")));
        }
        let packing = f.text(1)?;
        let mut tags = HashMap::new();
        for _ in 0..f.number(1)? {
            tags.insert(f.text(1)?, f.text(1)?);
        }
        let types = (0..f.number(1)?).map(|_| f.text(2)).collect::<Result<Vec<_>>>()?;
        f.number(4)?;
        let bins_at = f.number(8)?;
        if f.number(8)? > src.len() {
            return bad("the file is not complete");
        }
        let keys_at = (head.len() - f.0.len()) as u64;
        let tag = |k: &str| tags.get(k).map(|s| s.trim().to_string()).unwrap_or_default();
        let mut name = tag("label");
        if name.is_empty() {
            name = base_name(path).into();
        }
        let meta = Meta { name, format: "Slob".into(), ..Meta::default() };
        let about = ["description", "copyright", "source", "uri", "license.name", "license.url", "created.by", "created.at"];
        let about = told(about.iter().filter_map(|k| tags.get(*k)).map(String::as_str));
        let (keys, bins) = (Table::open(&*src, keys_at)?, Table::open(&*src, bins_at)?);
        Ok(Slob { src, meta, about, packing, types, keys, bins, cache: Mutex::default() })
    }

    /// Where the kinds of items of a bin are, and how many items it has.
    fn kinds(&self, bin: u64) -> Result<(u64, u64)> {
        let at = self.bins.place(&*self.src, bin)?;
        Ok((at + 4, number(&read_vec(&*self.src, at, 4)?)))
    }

    fn bin(&self, n: u64) -> Result<Arc<Vec<u8>>> {
        let mut cache = self.cache.lock().unwrap();
        if let Some(b) = cache.iter().find(|b| b.0 == n) {
            return Ok(b.1.clone());
        }
        let (at, count) = self.kinds(n)?;
        let len = number(&read_vec(&*self.src, at + count, 4)?);
        let packed = read_vec(&*self.src, at + count + 4, len)?;
        let mut out = Vec::new();
        match self.packing.as_str() {
            "" => out = packed,
            "zlib" => drop(flate2::read::ZlibDecoder::new(&packed[..]).read_to_end(&mut out)?),
            "bz2" => drop(bzip2::read::BzDecoder::new(&packed[..]).read_to_end(&mut out)?),
            "lzma2" => lzma_rs::lzma2_decompress(&mut &packed[..], &mut out).or_else(|e| bad(format!("{e:?}")))?,
            p => return Err(Error::Unsupported(format!("slob compression {p}"))),
        }
        let out = Arc::new(out);
        if cache.len() == 3 {
            cache.remove(0);
        }
        cache.push((n, out.clone()));
        Ok(out)
    }

    /// An item and its kind.
    fn item(&self, (bin, n): (u64, u64)) -> Result<(&str, Vec<u8>)> {
        let (at, count) = self.kinds(bin)?;
        if n >= count {
            return bad("no such item");
        }
        let kind = read_vec(&*self.src, at + n, 1)?[0] as usize;
        let data = self.bin(bin)?;
        let mut f = Fields(&data);
        f.take(n as usize * 4)?;
        let from = f.number(4)? as usize;
        let mut f = Fields(data.get(count as usize * 4 + from..).unwrap_or(&[]));
        let len = f.number(4)? as usize;
        Ok((self.types.get(kind).map_or("", String::as_str), f.take(len)?.to_vec()))
    }
}

impl Dictionary for Slob {
    fn meta(&self) -> &Meta {
        &self.meta
    }

    fn about(&self) -> Option<String> {
        self.about.clone()
    }

    /// `loc` is the number of a bin and of an item in it.
    fn scan(&self, sink: &mut dyn Sink) -> Result<()> {
        let is_text: Vec<bool> = self.types.iter().map(|t| t.starts_with("text/html") || t.starts_with("text/plain")).collect();
        let mut kinds: HashMap<u64, Vec<u8>> = HashMap::new();
        // Keys lie in order, so they are read in big pieces.
        let end = if self.bins.at > self.keys.at { self.bins.at - 4 } else { self.src.len() };
        let mut at = self.keys.data();
        let mut left = self.keys.count;
        let mut size = 1 << 20;
        while left > 0 {
            let piece = read_vec(&*self.src, at, size.min(end.saturating_sub(at)))?;
            let mut f = Fields(&piece);
            let mut used = 0;
            while left > 0 {
                let mut key = || Ok::<_, Error>((f.text(2)?, f.number(4)?, f.number(2)?, f.text(1)?));
                let Ok((key, bin, item, _)) = key() else { break };
                used = piece.len() - f.0.len();
                left -= 1;
                let kinds = match kinds.entry(bin) {
                    std::collections::hash_map::Entry::Occupied(k) => k.into_mut(),
                    std::collections::hash_map::Entry::Vacant(k) => {
                        let (at, count) = self.kinds(bin)?;
                        k.insert(read_vec(&*self.src, at, count)?)
                    }
                };
                let Some(&kind) = kinds.get(item as usize) else { continue };
                if is_text.get(kind as usize) == Some(&true) {
                    sink.word(&key, (bin, item));
                } else {
                    sink.resource(&resource_key(&key), (bin, item));
                }
            }
            if used == 0 {
                return bad("the list of keys is damaged");
            }
            at += used as u64;
            size = 1 << 20;
        }
        Ok(())
    }

    fn article(&self, word: &str, loc: (u64, u64)) -> Result<Article> {
        let (kind, data) = self.item(loc)?;
        let text = String::from_utf8_lossy(&data);
        let mut html = heads_html(&[word]);
        if kind.starts_with("text/plain") {
            html.push_str("<div style=\"white-space:pre-wrap\">");
            escape(&mut html, &text);
            return Ok(Article::Html(html + "</div>"));
        }
        // Pages of wikis come with their titles.
        if ["<h1", "<h2", "<h3"].iter().any(|h| text.contains(h)) {
            html.clear();
        }
        Ok(Article::Html(html + &text))
    }

    fn heavy(&self) -> bool {
        self.packing == "lzma2"
    }

    fn resource_at(&self, loc: (u64, u64)) -> Result<Vec<u8>> {
        Ok(self.item(loc)?.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testing::DirVfs;

    #[derive(Default)]
    struct All(Vec<(String, (u64, u64))>, Vec<(String, (u64, u64))>);
    impl Sink for All {
        fn word(&mut self, word: &str, loc: (u64, u64)) {
            self.0.push((word.into(), loc))
        }
        fn resource(&mut self, path: &str, loc: (u64, u64)) {
            self.1.push((path.into(), loc))
        }
    }

    /// Made by pyglossary, once for every compression.
    #[test]
    fn keys_and_items() {
        for packing in ["lzma2", "bz2", "zlib"] {
            let d = Slob::open(&DirVfs::fixtures(), &format!("slob/{packing}.slob")).unwrap();
            assert_eq!((d.meta().name.as_str(), d.packing.as_str()), ("Little Test", packing));
            let mut all = All::default();
            d.scan(&mut all).unwrap();
            let mut names: Vec<_> = all.0.iter().map(|w| w.0.as_str()).collect();
            names.sort();
            assert_eq!(names, ["cat", "colour", "hue", "кот"]);
            let html = |word: &str| {
                let loc = all.0.iter().find(|w| w.0 == word).unwrap().1;
                match d.article(word, loc).unwrap() {
                    Article::Html(h) => h,
                    _ => panic!(),
                }
            };
            assert!(html("colour").contains("<b>цвет</b>"), "{}", html("colour"));
            assert!(html("hue").contains("<h3>hue</h3>"));
            assert!(html("кот").contains("a &lt;pet&gt;"), "{}", html("кот"));
            let file = all.1.iter().find(|f| f.0.ends_with("dot.png")).unwrap();
            assert!(d.resource_at(file.1).unwrap().starts_with(b"\x89PNG"));
        }
    }
}
