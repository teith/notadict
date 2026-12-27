//! Dictionaries of Lingoes, `.ld2` and `.ldx`: rows with the places of words and articles, then
//! all words, then all articles, cut into pieces of 16 KB that are packed one by one. Everything
//! is little-endian. The format was found out by Xiaoyun Zhu (lingoes-extractor) and Symeon Huang
//! (kdictionary-lingoes). Behind the dictionary there may be another one of the same kind with files:
//! rows, names, pictures and sounds. The encrypted name of the dictionary is not read.

use super::{
    base_name,
    dsl::{escape, heads_html, url_encode},
    Article, Dictionary, Meta, Sink,
};
use crate::{
    bad,
    engine::Vfs,
    io::{read_vec, Parts, ReadAt},
    render::{entities, mime, url_decode, with_attributes, Attribute},
    Result, Source,
};
use encoding_rs::{Encoding, GB18030, UTF_16LE, UTF_8};
use std::io::Read;

pub struct Ld2 {
    data: Pieces,
    meta: Meta,
    /// How many entries there are, and where the words and the articles begin.
    count: u64,
    words: u64,
    texts: u64,
    of_words: &'static Encoding,
    of_texts: &'static Encoding,
    files: Option<Files>,
}

/// Pictures and sounds.
struct Files {
    data: Pieces,
    count: u64,
    names: u64,
    contents: u64,
}
/// Bytes of a row of a file: where its name and the file itself begin.
const FILE_ROW: u64 = 8;
/// The sign of a part with files.
const FILES: u64 = 4;

/// Bytes of a row: where the word and the article begin, a sign, how many other entries it
/// leads to. The word and the article end where those of the next row begin.
const ROW: u64 = 10;
/// Entries that lead to others that lead to others.
const DEEPEST: u32 = 4;

fn le(b: &[u8]) -> u64 {
    b.iter().rev().fold(0, |v, &b| v << 8 | b as u64)
}

/// What is packed, as if it were a file.
struct Pieces {
    src: Source,
    /// Where the pieces lie, and where each of them ends after that.
    at: u64,
    ends: Vec<u32>,
    size: u64,
    len: u64,
    cache: Parts,
}

impl Pieces {
    /// How much there is without packing and in one piece, then where each piece ends.
    fn open(src: Source, table: u64) -> Result<Self> {
        let sizes = read_vec(&*src, table, 8)?;
        let (len, size) = (le(&sizes[..4]), le(&sizes[4..]));
        if !(1 << 10..=1 << 24).contains(&size) {
            return bad("the table of pieces is damaged");
        }
        let pieces = len.div_ceil(size);
        let ends = read_vec(&*src, table + 8, (pieces + 1) * 4)?;
        // The first number is where the first piece begins.
        let ends = ends.chunks_exact(4).skip(1).map(|b| le(b) as u32).collect();
        Ok(Pieces { src, at: table + 8 + (pieces + 1) * 4, ends, size, len, cache: Parts::default() })
    }
}

impl ReadAt for Pieces {
    fn len(&self) -> u64 {
        self.len
    }
    fn read_at(&self, mut pos: u64, mut buf: &mut [u8]) -> std::io::Result<()> {
        while !buf.is_empty() {
            let n = pos / self.size;
            let piece = self.cache.get(n, || {
                let wrong = || std::io::Error::other("a packed piece is damaged");
                let end = *self.ends.get(n as usize).ok_or_else(wrong)? as u64;
                let from = if n == 0 { 0 } else { self.ends[n as usize - 1] as u64 };
                let packed = read_vec(&*self.src, self.at + from, end.checked_sub(from).ok_or_else(wrong)?).map_err(|_| wrong())?;
                let mut out = Vec::with_capacity(self.size as usize);
                flate2::read::ZlibDecoder::new(&packed[..]).take(self.size).read_to_end(&mut out)?;
                Ok::<_, std::io::Error>(out)
            })?;
            let there = piece.get((pos % self.size) as usize..).unwrap_or_default();
            let n = there.len().min(buf.len());
            if n == 0 {
                return Err(std::io::ErrorKind::UnexpectedEof.into());
            }
            buf[..n].copy_from_slice(&there[..n]);
            buf = &mut buf[n..];
            pos += n as u64;
        }
        Ok(())
    }
}

struct Row {
    word: u64,
    text: u64,
    others: u64,
    word_end: u64,
    text_end: u64,
}
impl Row {
    /// From a row and the beginning of the next one.
    fn new(b: &[u8]) -> Self {
        let n = |at: usize| le(&b[at..at + 4]);
        Row { word: n(0), text: n(4), others: b[9] as u64, word_end: n(10), text_end: n(14) }
    }
}

impl Ld2 {
    pub fn open(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let src = vfs.open(path)?;
        let head = read_vec(&*src, 0, src.len().min(0x60))?;
        if head.len() < 0x60 || !matches!(&head[..4], b"?LD2" | b"?LDF" | b"?LDX") {
            return bad("not a dictionary of Lingoes");
        }
        let number = |at: u64| read_vec(&*src, at, 4).map(|b| le(&b));
        let mut at = le(&head[0x5c..]) + 0x60;
        if number(at)? != 3 {
            at += number(at + 4)? + 12;
        }
        let head = read_vec(&*src, at, 0x1c)?;
        let n = |n: usize| le(&head[n * 4..n * 4 + 4]);
        let (end, rows, words) = (at + 8 + n(1), n(3), n(4));
        let table = at + 0x1c + n(2);
        if end > src.len() {
            return bad("the file is not complete");
        }
        let data = Pieces::open(src.clone(), table)?;
        if rows < 2 * ROW || rows + words > data.len {
            return bad("the table of pieces is damaged");
        }
        let files = files(&src, end);
        let meta = Meta { name: base_name(path).into(), format: "LD2".into(), ..Meta::default() };
        let mut d = Ld2 { data, meta, count: rows / ROW - 1, words: rows, texts: rows + words, of_words: UTF_8, of_texts: UTF_8, files };
        d.guess()?;
        Ok(d)
    }

    /// Nothing tells how the texts are written. Words and articles may differ in that.
    fn guess(&mut self) -> Result<()> {
        let (mut words, mut texts) = (Vec::new(), Vec::new());
        for part in 0..4 {
            let first = self.count * part / 4;
            for n in first..self.count.min(first + 16) {
                let row = self.row(n)?;
                words.push(self.piece(self.words, row.word + row.others * 4, row.word_end)?);
                // The beginning is enough, but no letter may be cut.
                texts.push(self.piece(self.texts, row.text, row.text_end.min(row.text + (1 << 12)))?);
            }
        }
        self.of_words = encoding(&words, false);
        self.of_texts = encoding(&texts, true);
        Ok(())
    }

    fn row(&self, n: u64) -> Result<Row> {
        if n >= self.count {
            return bad("no such entry");
        }
        Ok(Row::new(&read_vec(&self.data, n * ROW, ROW + 8)?))
    }

    fn piece(&self, base: u64, from: u64, to: u64) -> Result<Vec<u8>> {
        read_vec(&self.data, base + from, to.saturating_sub(from))
    }

    /// The entries that a row leads to.
    fn others(&self, row: &Row) -> Result<Vec<u64>> {
        Ok(read_vec(&self.data, self.words + row.word, row.others * 4)?.chunks_exact(4).map(le).collect())
    }

    fn word(&self, row: &Row) -> Result<String> {
        let raw = self.piece(self.words, row.word + row.others * 4, row.word_end)?;
        Ok(self.of_words.decode_without_bom_handling(&raw).0.trim_matches(['\0', ' ', '\n', '\r', '\t']).into())
    }

    /// Goes through the entries: their numbers, words, whether they have articles of their own, and others that they lead to.
    fn each(&self, f: &mut dyn FnMut(u64, &str, bool, &[u64])) -> Result<()> {
        let mut at = 0;
        while at < self.count {
            let rows = (self.count - at).min(1 << 12);
            let data = read_vec(&self.data, at * ROW, rows * ROW + 8)?;
            for n in 0..rows {
                let row = Row::new(&data[(n * ROW) as usize..]);
                let word = self.word(&row)?;
                if !word.is_empty() {
                    f(at + n, &word, row.text_end > row.text, &self.others(&row)?);
                }
            }
            at += rows;
        }
        Ok(())
    }

    fn write(&self, n: u64, word: &str, depth: u32, out: &mut String) -> Result<()> {
        let row = self.row(n)?;
        if row.text_end > row.text {
            let raw = self.piece(self.texts, row.text, row.text_end)?;
            let own = self.word(&row)?;
            out.push_str(&heads_html(&[if own.is_empty() { word } else { &own }]));
            out.push_str(&html_of(&self.of_texts.decode_without_bom_handling(&raw).0));
        } else if depth < DEEPEST {
            for other in self.others(&row)? {
                self.write(other, word, depth + 1, out)?;
            }
        }
        Ok(())
    }
}

/// The part with files, if there is one behind the dictionary. A damaged one takes nothing from the words.
fn files(src: &Source, mut at: u64) -> Option<Files> {
    // Its sign, length, the lengths of the rows, names and files, and the packed length.
    while let Ok(head) = read_vec(&**src, at, 24) {
        let n = |n: usize| le(&head[n * 4..n * 4 + 4]);
        if n(0) == FILES {
            let data = Pieces::open(src.clone(), at + 24).ok()?;
            let whole = n(2) >= FILE_ROW && n(2) + n(3) + n(4) <= data.len;
            return whole.then(|| Files { data, count: n(2) / FILE_ROW - 1, names: n(2), contents: n(2) + n(3) });
        }
        if n(0) == 0 {
            return None;
        }
        at += 8 + n(1);
    }
    None
}

impl Files {
    fn each(&self, f: &mut dyn FnMut(&str, (u64, u64))) -> Result<()> {
        let mut at = 0;
        while at < self.count {
            let rows = (self.count - at).min(1 << 12);
            let data = read_vec(&self.data, at * FILE_ROW, (rows + 1) * FILE_ROW)?;
            let n = |row: u64, half: usize| le(&data[row as usize * 8 + half..][..4]);
            for row in 0..rows {
                let (name, end) = (n(row, 0), n(row + 1, 0));
                let raw = read_vec(&self.data, self.names + name, end.saturating_sub(name))?;
                let e = if raw.get(1) == Some(&0) {
                    UTF_16LE
                } else if std::str::from_utf8(&raw).is_ok() {
                    UTF_8
                } else {
                    GB18030
                };
                let name = e.decode_without_bom_handling(&raw).0;
                let (from, to) = (n(row, 4), n(row + 1, 4));
                f(name.trim_end_matches('\0'), (from, to.saturating_sub(from)));
            }
            at += rows;
        }
        Ok(())
    }
}

/// What an address of Lingoes leads to: a file inside the dictionary or a word.
enum Place {
    File(String),
    Word(String),
}
fn place(address: &str) -> Option<Place> {
    let (kind, name) = address.trim().strip_prefix("dict://")?.split_once('/')?;
    let name = url_decode(name);
    match kind {
        "res" => Some(Place::File(name)),
        // "key.[$DictID]"
        _ if kind.starts_with("key") => Some(Place::Word(name)),
        _ => None,
    }
}

/// A picture is shown, a sound gets a button.
fn file_html(name: &str) -> String {
    let url = url_encode(name);
    if mime(name).starts_with("image/") {
        format!("<img src=\"{url}\">")
    } else {
        format!("<a class=\"snd\" href=\"sound://{url}\"></a>")
    }
}

/// HTML inside articles names files and words as Lingoes does.
fn with_places(html: &str) -> String {
    with_attributes(html, |tag, key, value| match (tag, key, place(value)) {
        ("a", "href", Some(Place::File(name))) => Attribute::New(format!("sound://{}", url_encode(&name))),
        ("a", "href", Some(Place::Word(word))) => Attribute::New(format!("entry://{}", url_encode(&word))),
        (_, _, Some(Place::File(name))) => Attribute::New(url_encode(&name)),
        _ => Attribute::Same,
    })
}

fn encoding(samples: &[Vec<u8>], cut: bool) -> &'static Encoding {
    // Every second byte of Latin letters, signs and tags is empty there.
    let (all, empty) = samples.iter().fold((0, 0), |n, s| (n.0 + s.len(), n.1 + s.iter().skip(1).step_by(2).filter(|&&b| b == 0).count()));
    if empty * 8 > all {
        return UTF_16LE;
    }
    let fits = |s: &Vec<u8>| std::str::from_utf8(s).map_or_else(|e| cut && e.error_len().is_none(), |_| true);
    if samples.iter().all(fits) {
        return UTF_8;
    }
    // Chinese words have no empty bytes in either of these two.
    let strange = |c: char| c == '\u{fffd}' || ('\u{e000}'..='\u{f8ff}').contains(&c) || c < ' ';
    let wrong = |e: &'static Encoding| samples.iter().map(|s| e.decode_without_bom_handling(s).0.chars().filter(|&c| strange(c)).count()).sum::<usize>();
    let odd = samples.iter().any(|s| s.len() % 2 == 1);
    if odd || wrong(GB18030) == 0 { GB18030 } else { UTF_16LE }
}

/// The value of an attribute that is written as `K="…"`.
fn attribute<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let (_, rest) = tag.split_once(&format!("{key}=\""))?;
    rest.split('"').next()
}

/// Tags of Lingoes have one letter each. HTML stands in `CDATA`.
fn html_of(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len() + 64);
    // Marks that separate parts of a text.
    let text = |out: &mut String, t: &str| {
        for (i, line) in t.split(['\u{1e}', '\u{1f}', '\n']).enumerate() {
            if i > 0 {
                out.push_str("<br>");
            }
            escape(out, line.trim_end_matches('\r'));
        }
    };
    let mut rest = xml.trim_end_matches('\0');
    let mut in_head = false;
    let mut in_link = false;
    let mut bare = false;
    while !rest.is_empty() {
        if let Some(inner) = rest.strip_prefix("<![CDATA[") {
            let (html, after) = inner.split_once("]]>").unwrap_or((inner, ""));
            out.push_str(&with_places(html));
            rest = after;
            continue;
        }
        if !rest.starts_with('<') {
            let end = rest.find('<').unwrap_or(rest.len());
            text(&mut out, &entities(&rest[..end]));
            rest = &rest[end..];
            continue;
        }
        let Some((tag, after)) = rest[1..].split_once('>') else {
            text(&mut out, rest);
            break;
        };
        let source = &rest[..tag.len() + 2];
        rest = after;
        let close = tag.starts_with('/');
        let name = tag.trim_start_matches('/').split([' ', '/', '\t']).next().unwrap_or("");
        // `<Ë M="dict://res/a.png" />`
        if let (Some(Place::File(name)), false) = (attribute(tag, "M").and_then(|m| place(&entities(m))), close) {
            out.push_str(&file_html(&name));
            continue;
        }
        if tag.ends_with('/') {
            match name {
                "u" => out.push_str(" · "),
                "n" | "br" | "BR" => out.push_str("<br>"),
                "hr" | "img" => out.push_str(&with_places(source)),
                _ => {}
            }
            continue;
        }
        let new = match (name, close) {
            ("H", _) => {
                in_head = !close;
                ""
            }
            // Forms of the word: "abandons|abandoned".
            ("E", false) => {
                let (forms, after) = rest.split_once("</E>").unwrap_or((rest, ""));
                let forms: Vec<_> = forms.split('|').map(str::trim).filter(|f| !f.is_empty()).collect();
                out.push_str("<div class=\"com\">");
                text(&mut out, &entities(&forms.join(", ")));
                rest = after;
                "</div>"
            }
            ("M" | "L", false) if in_head => {
                // How it is said, often without brackets.
                bare = !rest.starts_with(['[', '/', '<']);
                if bare { "<span class=\"t\">[" } else { "<span class=\"t\">" }
            }
            ("M" | "L", true) if in_head => if bare { "]</span>" } else { "</span>" },
            ("U", false) => "<span class=\"p\">",
            ("g", false) => "<b>",
            ("g", true) => "</b>",
            ("h", false) => "<i>",
            ("h", true) => "</i>",
            ("x", false) => match attribute(tag, "K").filter(|c| c.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'#')) {
                Some(color) => &format!("<span style=\"color:{color}\">"),
                None => "<span>",
            },
            ("U" | "x", true) => "</span>",
            ("Y", false) => {
                let to = attribute(tag, "O").map(entities).unwrap_or_else(|| entities(rest.split('<').next().unwrap()));
                let to = if let Some(Place::Word(word)) = place(&to) { word } else { to };
                in_link = true;
                &format!("<a href=\"entry://{}\">", url_encode(to.trim()))
            }
            ("Y", true) if std::mem::take(&mut in_link) => "</a>",
            ("C" | "F" | "I" | "N", false) => "<div>",
            ("C" | "F" | "I" | "N", true) => "</div>",
            // Others of Lingoes itself have capital letters or such that are not of ASCII.
            (n, _) if n.len() == 1 && n.as_bytes()[0].is_ascii_uppercase() || !n.is_ascii() => "",
            _ => source,
        };
        out.push_str(new);
    }
    out
}

impl Dictionary for Ld2 {
    fn meta(&self) -> &Meta {
        &self.meta
    }

    /// `loc` is the number of the entry with the article.
    fn scan(&self, sink: &mut dyn Sink) -> Result<()> {
        self.each(&mut |n, word, own, others| {
            if own {
                sink.word(word, (n, 0));
            }
            others.iter().filter(|&&o| o < self.count).for_each(|&o| sink.word(word, (o, 0)));
        })?;
        match &self.files {
            Some(files) => files.each(&mut |name, loc| sink.resource(name, loc)),
            None => Ok(()),
        }
    }

    fn resource_at(&self, (at, len): (u64, u64)) -> Result<Vec<u8>> {
        let Some(files) = &self.files else { return bad("no files inside") };
        read_vec(&files.data, files.contents + at, len)
    }

    fn mains(&self, f: &mut dyn FnMut(&str, (u64, u64))) -> Result<bool> {
        self.each(&mut |n, word, own, _| {
            if own {
                f(word, (n, 0));
            }
        })?;
        Ok(true)
    }

    fn article(&self, word: &str, loc: (u64, u64)) -> Result<Article> {
        let mut html = String::new();
        self.write(loc.0, word, 0, &mut html)?;
        Ok(Article::Html(html))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testing::DirVfs;
    use std::io::Write;

    /// Words and files.
    #[derive(Default)]
    struct Found(Vec<(String, (u64, u64))>, Vec<(String, (u64, u64))>);
    impl Sink for Found {
        fn word(&mut self, word: &str, loc: (u64, u64)) {
            self.0.push((word.into(), loc))
        }
        fn resource(&mut self, path: &str, loc: (u64, u64)) {
            self.1.push((path.into(), loc))
        }
    }

    /// Words, the entries they lead to, and articles.
    const ENTRIES: [(&str, &[u32], &str); 7] = [
        ("abaci", &[1], ""),
        ("abacus", &[], "<C><E>abaci|abacuses</E><F><H><M>ˈæbəkəs</M></H><I><N><Q>n.算盘 &amp; b</Q></N></I></F></C>"),
        ("axes", &[1, 4], ""),
        ("axis", &[], "<C><F><H /><I><N><![CDATA[<b>轴</b>]]><u /><x K=\"#880088\">see <Y O=\"big abacus\">it</Y></x></N></I></F></C>"),
        ("far", &[5], ""),
        ("远方", &[1], "<C><F><I><N>a\u{1e}b</N></I></F></C>"),
        (
            "鸟",
            &[],
            "<C><F><I><N><Ë M=\"dict://res/no 1.png\" /><Ë M=\"dict://res/a.mp3\" /><Y O=\"dict://key.[$DictID]/big%20far\">f</Y>\
             <![CDATA[<img src=\"dict://res/no 1.png\"><a href=\"dict://key.[$DictID]/far\">b</a>]]></N></I></F></C>",
        ),
    ];
    const FILES_INSIDE: [(&str, &[u8]); 2] = [("a.mp3", b"sound"), ("no 1.png", b"\x89PNG picture")];

    /// Pieces of 1 KB behind the table with their ends.
    fn pieces(all: &[u8]) -> Vec<u8> {
        let (mut ends, mut packed) = (vec![0u32], Vec::new());
        for piece in all.chunks(1 << 10) {
            let mut z = flate2::write::ZlibEncoder::new(Vec::new(), Default::default());
            z.write_all(piece).unwrap();
            packed.extend(z.finish().unwrap());
            ends.push(packed.len() as u32);
        }
        let mut body = [all.len() as u32, 1 << 10].map(u32::to_le_bytes).concat();
        body.extend(ends.iter().flat_map(|e| e.to_le_bytes()));
        [body, packed].concat()
    }

    fn part_of_files() -> Vec<u8> {
        let (mut rows, mut names, mut data) = (Vec::new(), Vec::new(), Vec::new());
        for (name, file) in FILES_INSIDE.iter().chain([&("", &b""[..])]) {
            rows.extend([names.len() as u32, data.len() as u32].map(u32::to_le_bytes).concat());
            names.extend(name.as_bytes());
            data.extend(*file);
        }
        let sizes = [rows.len(), names.len(), data.len()];
        let body = pieces(&[rows, names, data].concat());
        let head = [4, 16 + body.len(), sizes[0], sizes[1], sizes[2], body.len()];
        [head.map(|n| (n as u32).to_le_bytes()).concat(), body, vec![0; 6]].concat()
    }

    fn file(e: &'static Encoding, kind: u32) -> Vec<u8> {
        let text = |t: &str| if e == UTF_16LE { t.encode_utf16().flat_map(u16::to_le_bytes).collect() } else { e.encode(t).0.into_owned() };
        let (mut rows, mut words, mut texts) = (Vec::new(), Vec::new(), Vec::new());
        for (word, others, xml) in ENTRIES.iter().chain([&("", &[][..], "")]) {
            rows.extend((words.len() as u32).to_le_bytes());
            rows.extend((texts.len() as u32).to_le_bytes());
            rows.extend([0, others.len() as u8]);
            others.iter().for_each(|o| words.extend(o.to_le_bytes()));
            words.extend(text(word));
            texts.extend(text(xml));
        }
        let (sizes, all) = ([rows.len(), words.len(), texts.len()], [rows, words, texts].concat());
        let body = pieces(&all);
        let index = [0; 24];
        let mut out = b"?LDF".to_vec();
        out.resize(0x5c, 7);
        out.extend(5u32.to_le_bytes());
        out.extend([9; 5]);
        if kind != 3 {
            out.extend([kind, 6].map(u32::to_le_bytes).concat());
            out.extend([1; 10]);
        }
        let head = [3, (0x1c - 8 + index.len() + body.len()) as u32, index.len() as u32, sizes[0] as u32, sizes[1] as u32, sizes[2] as u32, 0];
        out.extend(head.map(u32::to_le_bytes).concat());
        [out, index.to_vec(), body, part_of_files()].concat()
    }

    #[test]
    fn words_and_articles() {
        let dir = tempfile::tempdir().unwrap();
        for (e, kind) in [(UTF_8, 3), (UTF_16LE, 5), (GB18030, 5)] {
            std::fs::write(dir.path().join("Little.ld2"), file(e, kind)).unwrap();
            let d = Ld2::open(&DirVfs(dir.path().into()), "Little.ld2").unwrap();
            assert_eq!((&*d.meta().name, d.of_words, d.of_texts), ("Little", e, e));
            let mut found = Found::default();
            d.scan(&mut found).unwrap();
            let words: Vec<_> = found.0.iter().map(|w| (w.0.as_str(), w.1 .0)).collect();
            assert_eq!(words, [("abaci", 1), ("abacus", 1), ("axes", 1), ("axes", 4), ("axis", 3), ("far", 5), ("远方", 5), ("远方", 1), ("鸟", 6)]);
            let article = |n: u64| match d.article("x", (n, 0)).unwrap() {
                Article::Html(h) => h,
                _ => panic!(),
            };
            assert_eq!(
                article(1),
                "<div class=\"heads\"><h3>abacus</h3></div><div><div class=\"com\">abaci, abacuses</div><div>\
                 <span class=\"t\">[ˈæbəkəs]</span><div><div>n.算盘 &amp; b</div></div></div></div>"
            );
            assert_eq!(
                article(3),
                "<div class=\"heads\"><h3>axis</h3></div><div><div><div><div><b>轴</b> · <span style=\"color:#880088\">see \
                 <a href=\"entry://big%20abacus\">it</a></span></div></div></div></div>"
            );
            assert!(article(4).ends_with("<h3>远方</h3></div><div><div><div><div>a<br>b</div></div></div></div>"));
            assert!(article(6).ends_with(
                "<div><img src=\"no%201.png\"><a class=\"snd\" href=\"sound://a.mp3\"></a><a href=\"entry://big%20far\">f</a>\
                 <img src=\"no%201.png\"><a href=\"entry://far\">b</a></div></div></div></div>"
            ), "{}", article(6));
            let files: Vec<_> = found.1.iter().map(|f| (f.0.as_str(), d.resource_at(f.1).unwrap())).collect();
            assert_eq!(files, FILES_INSIDE.map(|(name, file)| (name, file.to_vec())));
            let mut mains = Vec::new();
            assert!(d.mains(&mut |w, _| mains.push(w.to_string())).unwrap());
            assert_eq!(mains, ["abacus", "axis", "远方", "鸟"]);
        }
    }

    #[test]
    fn damaged_files() {
        let dir = tempfile::tempdir().unwrap();
        let whole = file(UTF_8, 5);
        let all = |data: &[u8]| {
            std::fs::write(dir.path().join("a.ld2"), data).unwrap();
            if let Ok(d) = Ld2::open(&DirVfs(dir.path().into()), "a.ld2") {
                let mut found = Found::default();
                let _ = d.scan(&mut found);
                found.0.iter().for_each(|w| drop(d.article(&w.0, w.1)));
                found.1.iter().for_each(|f| drop(d.resource_at(f.1)));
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
