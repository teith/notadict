//! Aard, the format of the first Aard Dictionary (`.aar`): a list of words with the places of
//! articles, each article packed by itself. Everything is big-endian. Layout as described in
//! the documentation of aardtools.

use super::{base_name, dsl::{escape, heads_html, url_encode}, told, Article, Dictionary, Meta, Sink};
use crate::{
    bad,
    engine::Vfs,
    io::read_vec,
    render::{url_decode, with_attributes, Attribute},
    Result, Source,
};
use serde_json::Value;
use std::io::Read;

pub struct Aard {
    src: Source,
    meta: Meta,
    about: Option<String>,
    count: u64,
    /// The list of places, the list of words, the articles.
    places: u64,
    words: u64,
    articles: u64,
    /// Bytes of one place: files above 4 GB have wider ones.
    row: u64,
}

const HEAD: u64 = 86;
/// An unpacked article may not be larger.
const LARGEST: u64 = 64 << 20;

fn be(b: &[u8]) -> u64 {
    b.iter().fold(0, |v, &b| v << 8 | b as u64)
}

/// Every text is packed in the way that made it the smallest, and nothing tells which one that was.
fn unpack(data: Vec<u8>) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    if data.starts_with(b"BZh") {
        bzip2::read::BzDecoder::new(&data[..]).take(LARGEST).read_to_end(&mut out)?;
    } else if data.first().is_some_and(|b| b & 15 == 8) && data.len() > 1 && be(&data[..2]).is_multiple_of(31) {
        flate2::read::ZlibDecoder::new(&data[..]).take(LARGEST).read_to_end(&mut out)?;
    } else {
        return Ok(data);
    }
    Ok(out)
}

impl Aard {
    pub fn open(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let src = vfs.open(path)?;
        let head = read_vec(&*src, 0, src.len().min(HEAD))?;
        if head.len() < HEAD as usize || !head.starts_with(b"aard") {
            return bad("not an Aard dictionary");
        }
        let n = |at: usize, len: usize| be(&head[at..at + len]);
        let (volume, volumes) = (n(62, 2), n(64, 2));
        let (told_len, count, articles) = (n(66, 4), n(70, 4), n(74, 4));
        let row = match &head[78..82] {
            b">LL\0" => 8,
            b">LQ\0" => 12,
            _ => return bad("unknown kind of the list of articles"),
        };
        if n(44, 2) != 1 || &head[82..86] != b">H>L" {
            return bad("unknown version of the format");
        }
        let places = HEAD + told_len;
        let words = places + count * row;
        if words > articles || articles > src.len() {
            return bad("the file is not complete");
        }
        let tags: Value = serde_json::from_slice(&unpack(read_vec(&*src, HEAD, told_len)?)?).unwrap_or_default();
        let tag = |k: &str| tags[k].as_str().unwrap_or("").trim();
        let mut name = tag("title").to_string();
        if name.is_empty() {
            name = base_name(path).into();
        } else if volumes > 1 {
            name.push_str(&format!(" ({volume}/{volumes})"));
        }
        let meta = Meta { name, format: "Aard".into(), from: tag("index_language").into(), to: tag("article_language").into() };
        let about = told(["description", "copyright", "source", "version", "license"].map(tag));
        Ok(Aard { src, meta, about, count, places, words, articles, row })
    }
}

/// The oldest files keep plain text and, apart from it, a list of tags with the places where
/// they begin and end.
fn with_tags(text: &str, tags: &[Value]) -> String {
    // (place, end before begin, order, what)
    let mut marks: Vec<(u64, bool, i64, String)> = Vec::new();
    for (i, t) in tags.iter().enumerate() {
        let (Some(name), Some(from), Some(to)) = (t[0].as_str(), t[1].as_u64(), t[2].as_u64()) else { continue };
        if !name.bytes().all(|b| b.is_ascii_alphanumeric()) || name.is_empty() || to < from {
            continue;
        }
        let mut begin = format!("<{name}");
        for (key, value) in t[3].as_object().into_iter().flatten() {
            if let Some(value) = value.as_str().filter(|_| key.bytes().all(|b| b.is_ascii_alphabetic())) {
                begin.push_str(&format!(" {key}=\""));
                escape(&mut begin, value);
                begin.push('"');
            }
        }
        if from == to {
            marks.push((from, true, i as i64, begin + ">"));
            continue;
        }
        // What begins first ends last.
        marks.push((from, true, i as i64, begin + ">"));
        marks.push((to, false, -(i as i64), format!("</{name}>")));
    }
    marks.sort();
    let mut marks = marks.into_iter().peekable();
    let mut out = String::new();
    for (at, c) in text.chars().chain(['\0']).enumerate() {
        while let Some(m) = marks.next_if(|m| m.0 <= at as u64) {
            out.push_str(&m.3);
        }
        match c {
            '\n' => out.push_str("<br>"),
            '\0' => {}
            c => escape(&mut out, c.encode_utf8(&mut [0; 4])),
        }
    }
    out
}

/// Links lead to other words. Older files mark them as `w:word`.
fn with_links(html: &str) -> String {
    with_attributes(html, |tag, key, value| {
        let value = value.trim();
        if (tag, key) != ("a", "href") || value.starts_with(['#', '/']) || value.contains("://") || value.starts_with("mailto:") {
            return Attribute::Same;
        }
        let to = value.strip_prefix("w:").or(value.strip_prefix("s:")).unwrap_or(value);
        let (word, place) = to.split_once('#').unwrap_or((to, ""));
        let place = if place.is_empty() { String::new() } else { format!("#{place}") };
        Attribute::New(format!("entry://{}{place}", url_encode(&url_decode(word).replace('_', " "))))
    })
}

impl Dictionary for Aard {
    fn meta(&self) -> &Meta {
        &self.meta
    }

    fn about(&self) -> Option<String> {
        self.about.clone()
    }

    /// `loc` is the place of the article.
    fn scan(&self, sink: &mut dyn Sink) -> Result<()> {
        let mut words = (0, Vec::new());
        let mut at = 0;
        while at < self.count {
            let rows = (self.count - at).min(1 << 13);
            let places = read_vec(&*self.src, self.places + at * self.row, rows * self.row)?;
            for row in places.chunks_exact(self.row as usize) {
                let place = self.words + be(&row[..4]);
                // The words lie in the same order, so one piece holds many of them.
                let word = |piece: &(u64, Vec<u8>)| {
                    let b = piece.1.get(usize::try_from(place.checked_sub(piece.0)?).ok()?..)?;
                    let len = be(b.get(..2)?) as usize;
                    Some(String::from_utf8_lossy(b.get(2..2 + len)?).into_owned())
                };
                let mut found = word(&words);
                if found.is_none() && place < self.articles {
                    words = (place, read_vec(&*self.src, place, (self.articles - place).min(1 << 18))?);
                    found = word(&words);
                }
                let Some(found) = found else { return bad("the list of words is damaged") };
                // "Cat#Breeds" is another name for a place in an article.
                let shown = found.split_once('#').filter(|s| !s.0.is_empty() && !s.1.is_empty()).map_or(&*found, |s| s.0);
                sink.word(shown, (be(&row[4..]), 0));
            }
            at += rows;
        }
        Ok(())
    }

    fn article(&self, word: &str, loc: (u64, u64)) -> Result<Article> {
        let Some(at) = self.articles.checked_add(loc.0) else { return bad("no such article") };
        let len = be(&read_vec(&*self.src, at, 4)?);
        let data = unpack(read_vec(&*self.src, at + 4, len)?)?;
        let parts: Value = serde_json::from_slice(&data).unwrap_or_default();
        let Some(text) = parts[0].as_str() else { return bad("the article is damaged") };
        if let Some(to) = parts[2]["r"].as_str().or(parts[2]["redirect"].as_str()).filter(|t| !t.is_empty()) {
            return Ok(Article::Redirect(to.into()));
        }
        let html = match parts[1].as_array().filter(|t| !t.is_empty()) {
            Some(tags) => with_links(&with_tags(text, tags)),
            None => with_links(text),
        };
        let titled = ["<h1", "class=\"heads\""].iter().any(|h| html.contains(h));
        Ok(Article::Html(if titled { html } else { heads_html(&[word]) + &html }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testing::{DirVfs, Words};
    use std::io::Write;

    fn zlib(data: &[u8]) -> Vec<u8> {
        let mut e = flate2::write::ZlibEncoder::new(Vec::new(), Default::default());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }
    fn bz2(data: &[u8]) -> Vec<u8> {
        let mut e = bzip2::write::BzEncoder::new(Vec::new(), Default::default());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    /// A file as aardtools writes it.
    fn file(wide: bool) -> Vec<u8> {
        let told = bz2(r#"{"title": "Little Test", "index_language": "en", "article_language": "ru", "license": "free"}"#.as_bytes());
        let articles = [
            ("cat", zlib(r##"["<p>кот, see <a href=\"w:Big_dog#Breeds\">dog</a>, <a href=\"http://a.org/\">a</a>, <a href=\"#x\">x</a></p>", [], {}]"##.as_bytes())),
            ("Kitten", br#"["", [], {"r": "cat"}]"#.to_vec()),
            ("old", bz2(r#"["old\nа & б", [["b", 0, 3], ["a", 4, 5, {"href": "cat"}], ["i", 4, 5]]]"#.as_bytes())),
            ("C#", br#"["<h1>C#</h1>", []]"#.to_vec()),
            ("cat#Tail", br#"["", [], {"redirect": "cat"}]"#.to_vec()),
        ];
        let (mut places, mut words, mut texts) = (Vec::new(), Vec::new(), Vec::new());
        for (word, text) in &articles {
            places.extend((words.len() as u32).to_be_bytes());
            if wide {
                places.extend([0; 4]);
            }
            places.extend((texts.len() as u32).to_be_bytes());
            words.extend((word.len() as u16).to_be_bytes());
            words.extend(word.as_bytes());
            texts.extend((text.len() as u32).to_be_bytes());
            texts.extend(text);
        }
        let mut out = b"aard".to_vec();
        out.extend([b'0'; 40]);
        out.extend([0, 1]);
        out.extend([7; 16]);
        out.extend([0, 1, 0, 1]);
        out.extend((told.len() as u32).to_be_bytes());
        out.extend((articles.len() as u32).to_be_bytes());
        out.extend(((HEAD as usize + told.len() + places.len() + words.len()) as u32).to_be_bytes());
        out.extend(if wide { b">LQ\0" } else { b">LL\0" });
        out.extend(b">H>L");
        [out, told, places, words, texts].concat()
    }

    #[test]
    fn words_and_articles() {
        let dir = tempfile::tempdir().unwrap();
        for wide in [false, true] {
            std::fs::write(dir.path().join("a.aar"), file(wide)).unwrap();
            let d = Aard::open(&DirVfs(dir.path().into()), "a.aar").unwrap();
            assert_eq!(*d.meta(), Meta { name: "Little Test".into(), format: "Aard".into(), from: "en".into(), to: "ru".into() });
            assert_eq!(d.about().unwrap(), "free");
            let mut found = Words::default();
            d.scan(&mut found).unwrap();
            assert_eq!(found.0.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), ["cat", "Kitten", "old", "C#", "cat"]);
            let article = |n: usize| match d.article(&found.0[n].0, found.0[n].1).unwrap() {
                Article::Html(h) => h,
                Article::Redirect(to) => format!("-> {to}"),
            };
            assert_eq!(
                article(0),
                "<div class=\"heads\"><h3>cat</h3></div><p>кот, see <a href=\"entry://Big%20dog#Breeds\">dog</a>, \
                 <a href=\"http://a.org/\">a</a>, <a href=\"#x\">x</a></p>"
            );
            assert_eq!(article(1), "-> cat");
            assert_eq!(article(2), "<div class=\"heads\"><h3>old</h3></div><b>old</b><br><a href=\"entry://cat\"><i>а</i></a> &amp; б");
            assert_eq!(article(3), "<h1>C#</h1>");
            assert_eq!(article(4), "-> cat");
        }
    }

    #[test]
    fn damaged_files() {
        let dir = tempfile::tempdir().unwrap();
        let vfs = DirVfs(dir.path().into());
        let whole = file(false);
        let all = |data: &[u8]| {
            std::fs::write(dir.path().join("a.aar"), data).unwrap();
            if let Ok(d) = Aard::open(&vfs, "a.aar") {
                let mut found = Words::default();
                let _ = d.scan(&mut found);
                found.0.iter().for_each(|w| drop(d.article(&w.0, w.1)));
            }
        };
        for n in 0..whole.len() {
            all(&whole[..n]);
            let mut other = whole.clone();
            other[n] ^= 0xff;
            all(&other);
        }
    }
}
