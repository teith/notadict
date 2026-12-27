//! SDict, the format of Alexey Semenoff's dictionaries (`.dct`): a list of words with the places
//! of articles, each article packed by itself. Everything is little-endian.

use super::{base_name, dsl::{escape, heads_html, url_encode}, told, Article, Dictionary, Meta, Sink};
use crate::{bad, engine::Vfs, io::{read_vec, ReadAt}, text, Error, Result, Source};
use std::io::Read;

pub struct SDict {
    src: Source,
    meta: Meta,
    about: Option<String>,
    packing: u8,
    count: u64,
    words: u64,
    articles: u64,
}

const HEAD: u64 = 43;
const LARGEST: u64 = 64 << 20;

fn le(b: &[u8]) -> u64 {
    b.iter().rev().fold(0, |v, &b| v << 8 | b as u64)
}

/// A text after its length.
fn unit(src: &dyn ReadAt, at: u64, packing: u8) -> Result<String> {
    let len = le(&read_vec(src, at, 4)?);
    let data = read_vec(src, at + 4, len)?;
    let mut out = Vec::new();
    match packing {
        0 => out = data,
        1 => drop(flate2::read::ZlibDecoder::new(&data[..]).take(LARGEST).read_to_end(&mut out)?),
        2 => drop(bzip2::read::BzDecoder::new(&data[..]).take(LARGEST).read_to_end(&mut out)?),
        n => return Err(Error::Unsupported(format!("SDict packed with {n}"))),
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}

impl SDict {
    pub fn open(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let src = vfs.open(path)?;
        let head = read_vec(&*src, 0, src.len().min(HEAD))?;
        if head.len() < HEAD as usize || !head.starts_with(b"sdct") {
            return bad("not an SDict dictionary");
        }
        let n = |at: usize| le(&head[at..at + 4]);
        let language = |at: usize| String::from_utf8_lossy(&head[at..at + 3]).trim_end_matches('\0').trim().to_string();
        // The rest of this byte tells about the short list of words, which is not needed here.
        let packing = head[10] & 15;
        let mut name = text::plain(&unit(&*src, n(19), packing)?);
        if name.trim().is_empty() {
            name = base_name(path).into();
        }
        let meta = Meta { name: name.trim().into(), format: "SDict".into(), from: language(4), to: language(7) };
        let about = [23, 27].map(|at| unit(&*src, n(at), packing).unwrap_or_default());
        let (words, articles) = (n(35), n(39));
        if words > src.len() || articles > src.len() {
            return bad("the file is not complete");
        }
        Ok(SDict { src, meta, about: told(about.iter().map(String::as_str)), packing, count: n(11), words, articles })
    }
}

/// Articles are HTML with a few tags of their own: `<t>` for transcription, `<f>` for forms,
/// `<l>` for a list and `<r>` for a link. Lines end as they are written.
fn html_of(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 32);
    let mut rest = text.trim_end();
    let mut begin = true;
    while let Some(c) = rest.chars().next() {
        if c == '<' {
            // "a < b <r>c</r>" has one tag that begins twice.
            let end = rest[1..].find(['<', '>']).map_or(rest.len(), |n| n + 1 + rest[n + 1..].starts_with('>') as usize);
            let tag = rest[1..end].trim_end_matches('>').trim().to_lowercase();
            let new = match tag.trim_end_matches('/').trim() {
                "t" => Some("<span class=\"t\" dir=\"ltr\">"),
                "f" => Some("<span class=\"p\">"),
                "/t" | "/f" => Some("</span>"),
                "l" => Some("<ul>"),
                "/l" => Some("</ul>"),
                "p" | "br" => Some("<br>"),
                "/p" => Some(""),
                _ => None,
            };
            if tag == "r" {
                let to = rest[end..].split('<').next().unwrap();
                out.push_str(&format!("<a href=\"entry://{}\">", url_encode(text::plain(to).trim())));
            } else if tag == "/r" {
                out.push_str("</a>");
            } else if let Some(new) = new {
                out.push_str(new);
                begin = new == "<br>";
            } else if tag.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/') && rest[..end].ends_with('>') {
                out.push_str(&rest[..end]);
            } else {
                // "a < b"
                out.push_str("&lt;");
                rest = &rest[1..];
                continue;
            }
            rest = &rest[end..];
            continue;
        }
        match c {
            '\n' => out.push_str("<br>"),
            '\r' => {}
            ' ' if begin => out.push('\u{a0}'),
            '>' => escape(&mut out, ">"),
            c => out.push(c),
        }
        if c != '\r' {
            begin = c == '\n' || begin && c == ' ';
        }
        rest = &rest[c.len_utf8()..];
    }
    out
}

impl Dictionary for SDict {
    fn meta(&self) -> &Meta {
        &self.meta
    }

    fn about(&self) -> Option<String> {
        self.about.clone()
    }

    /// `loc` is the place of the article.
    fn scan(&self, sink: &mut dyn Sink) -> Result<()> {
        // Usually the articles come after the words.
        let end = if self.articles > self.words { self.articles } else { self.src.len() };
        let (mut at, mut piece) = (self.words, Vec::new());
        let mut from = at;
        for _ in 0..self.count {
            let mut there = (at - from) as usize;
            if piece.len() < there + 8 || piece.len() < there + le(&piece[there..there + 2]) as usize {
                // An item has a length of two bytes, so this is enough for any.
                (from, there) = (at, 0);
                piece = read_vec(&*self.src, at, end.saturating_sub(at).min(1 << 18))?;
            }
            // How far the next word is, how far the one before it, the place of the article.
            let Some(head) = piece.get(there..there + 8) else { return bad("the list of words is cut") };
            let len = le(&head[..2]) as usize;
            if len == 0 {
                break;
            }
            let Some(word) = piece.get(there + 8..there + len) else { return bad("the list of words is damaged") };
            sink.word(String::from_utf8_lossy(word).trim(), (le(&head[4..8]), 0));
            at += len as u64;
        }
        Ok(())
    }

    fn article(&self, word: &str, loc: (u64, u64)) -> Result<Article> {
        let Some(at) = self.articles.checked_add(loc.0) else { return bad("no such article") };
        Ok(Article::Html(heads_html(&[word]) + &html_of(&unit(&*self.src, at, self.packing)?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testing::{DirVfs, Words};

    /// Made as the compiler of SDict does it, without packing.
    fn file() -> Vec<u8> {
        let unit = |t: &str| [&(t.len() as u32).to_le_bytes()[..], t.as_bytes()].concat();
        let (title, copyright, version) = (unit("Little Test"), unit("me"), unit("1.0"));
        let (mut words, mut articles, mut before) = (Vec::new(), Vec::new(), 0u16);
        for (word, text) in [("cat", "<t>kæt</t>\n  кот, a < b & <r>big dog</r>"), ("кот", "<f>noun</f><l><li>cat</li></l>")] {
            let len = word.len() as u16 + 8;
            words.extend([len.to_le_bytes(), before.to_le_bytes()].concat());
            words.extend((articles.len() as u32).to_le_bytes());
            words.extend(word.as_bytes());
            articles.extend(unit(text));
            before = len;
        }
        let mut out = b"sdcten\0ru\0\x30".to_vec();
        let mut at = HEAD as u32;
        out.extend([2u32, 0].map(u32::to_le_bytes).concat());
        for part in [&title, &copyright, &version, &Vec::new(), &words] {
            out.extend(at.to_le_bytes());
            at += part.len() as u32;
        }
        out.extend(at.to_le_bytes());
        [out, title, copyright, version, words, articles].concat()
    }

    fn articles(d: &SDict) -> Vec<(String, String)> {
        let mut found = Words::default();
        let _ = d.scan(&mut found);
        let text = |w: &(String, (u64, u64))| match d.article(&w.0, w.1) {
            Ok(Article::Html(h)) => h,
            _ => String::new(),
        };
        found.0.iter().map(|w| (w.0.clone(), text(w))).collect()
    }

    #[test]
    fn words_and_articles() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.dct"), file()).unwrap();
        let d = SDict::open(&DirVfs(dir.path().into()), "a.dct").unwrap();
        assert_eq!(*d.meta(), Meta { name: "Little Test".into(), format: "SDict".into(), from: "en".into(), to: "ru".into() });
        assert_eq!(d.about().unwrap(), "me\n1.0");
        let head = |w: &str| format!("<div class=\"heads\"><h3>{w}</h3></div>");
        assert_eq!(
            articles(&d),
            [
                (
                    "cat".into(),
                    head("cat") + "<span class=\"t\" dir=\"ltr\">kæt</span><br>\u{a0}\u{a0}кот, a &lt; b & <a href=\"entry://big%20dog\">big dog</a>"
                ),
                ("кот".into(), head("кот") + "<span class=\"p\">noun</span><ul><li>cat</li></ul>"),
            ]
        );
    }

    /// The file that the Sdict module of Perl is tested with.
    #[test]
    fn a_packed_file() {
        let d = SDict::open(&DirVfs::fixtures(), "sdict/test.dct").unwrap();
        assert_eq!((d.meta().name.as_str(), d.packing), ("title", 1));
        let all = articles(&d);
        assert_eq!(all.iter().map(|a| a.0.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
        assert!(all[1].1.ends_with("</div>letter b"), "{all:?}");
    }

    #[test]
    fn damaged_files() {
        let dir = tempfile::tempdir().unwrap();
        let whole = file();
        let all = |data: &[u8]| {
            std::fs::write(dir.path().join("a.dct"), data).unwrap();
            if let Ok(d) = SDict::open(&DirVfs(dir.path().into()), "a.dct") {
                articles(&d);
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
