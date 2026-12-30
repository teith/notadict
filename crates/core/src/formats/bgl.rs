//! Babylon `.bgl`: one gzip stream of blocks. Written from descriptions of the
//! format; the project uses no code of other readers.

use super::{base_name, dsl::{escape, heads_html}, resource_key, told, Article, Dictionary, Meta, Sink};
use crate::{bad, engine::Vfs, fold::fold, io::{Gzip, ReadAt}, text, Result};
use encoding_rs::*;

type Enc = &'static Encoding;

pub struct Bgl {
    data: Gzip,
    meta: Meta,
    /// How words and articles are written.
    from: Enc,
    to: Enc,
    icon: Option<Vec<u8>>,
    about: Option<String>,
}

/// Language codes 0 to 3D. An empty name means "other".
#[rustfmt::skip]
const LANGUAGES: [(&str, Enc); 62] = [
    ("en", WINDOWS_1252), ("fr", WINDOWS_1252), ("it", WINDOWS_1252), ("es", WINDOWS_1252),
    ("nl", WINDOWS_1252), ("pt", WINDOWS_1252), ("de", WINDOWS_1252), ("ru", WINDOWS_1251),
    ("ja", SHIFT_JIS), ("zh", BIG5), ("zh", GBK), ("el", WINDOWS_1253),
    ("ko", EUC_KR), ("tr", WINDOWS_1254), ("he", WINDOWS_1255), ("ar", WINDOWS_1256),
    ("th", WINDOWS_874), ("", WINDOWS_1252), ("zh", GBK), ("zh", BIG5),
    ("", WINDOWS_1250), ("", WINDOWS_1252), ("", WINDOWS_1251), ("", SHIFT_JIS),
    ("", WINDOWS_1257), ("", WINDOWS_1253), ("", EUC_KR), ("", WINDOWS_1254),
    ("", WINDOWS_874), ("pl", WINDOWS_1250), ("hu", WINDOWS_1250), ("cs", WINDOWS_1250),
    ("lt", WINDOWS_1257), ("lv", WINDOWS_1257), ("ca", WINDOWS_1252), ("hr", WINDOWS_1250),
    ("sr", WINDOWS_1250), ("sk", WINDOWS_1250), ("sq", WINDOWS_1252), ("ur", WINDOWS_1256),
    ("sl", WINDOWS_1250), ("et", WINDOWS_1252), ("bg", WINDOWS_1251), ("da", WINDOWS_1252),
    ("fi", WINDOWS_1252), ("is", WINDOWS_1252), ("no", WINDOWS_1252), ("ro", WINDOWS_1250),
    ("sv", WINDOWS_1252), ("uk", WINDOWS_1251), ("be", WINDOWS_1251), ("fa", WINDOWS_1256),
    ("eu", WINDOWS_1252), ("mk", WINDOWS_1251), ("af", WINDOWS_1252), ("", WINDOWS_1252),
    ("la", WINDOWS_1252), ("eo", WINDOWS_1254), ("", WINDOWS_1252), ("hy", WINDOWS_1252),
    ("hi", WINDOWS_1252), ("", WINDOWS_1252),
];

/// Charsets are numbered from the letter A.
fn charset(code: u8) -> Option<Enc> {
    const ALL: [Enc; 14] = [
        WINDOWS_1252, WINDOWS_1252, WINDOWS_1250, WINDOWS_1251, SHIFT_JIS, BIG5, GBK, WINDOWS_1257, WINDOWS_1253,
        EUC_KR, WINDOWS_1254, WINDOWS_1255, WINDOWS_1256, WINDOWS_874,
    ];
    ALL.get(code.checked_sub(b'A')? as usize).copied()
}

fn be(b: &[u8]) -> usize {
    b.iter().fold(0, |v, &b| v << 8 | b as usize)
}

/// Cuts a field that starts with its length in `n` bytes.
fn field<'a>(data: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let end = n + be(data.get(..n)?);
    let out = data.get(n..end)?;
    *data = &data[end..];
    Some(out)
}

struct Entry<'a> {
    word: &'a [u8],
    others: Vec<&'a [u8]>,
    text: &'a [u8],
}

fn entry(kind: u8, mut d: &[u8]) -> Option<Entry<'_>> {
    let mut others = Vec::new();
    if kind == 11 {
        let word = field(&mut d, 5)?;
        let count = be(d.get(..4)?);
        d = &d[4..];
        for _ in 0..count {
            match field(&mut d, 4)? {
                [] => break,
                w => others.push(w),
            }
        }
        return Some(Entry { word, others, text: field(&mut d, 4)? });
    }
    let (word, text) = (field(&mut d, 1)?, field(&mut d, 2)?);
    while let Some(w) = field(&mut d, 1) {
        others.push(w);
    }
    Some(Entry { word, others, text })
}

fn is_entry(kind: u8) -> bool {
    matches!(kind, 1 | 7 | 10 | 11 | 13)
}

impl Bgl {
    pub fn open(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let src = vfs.open(path)?;
        let mut head = [0; 6];
        src.read_at(0, &mut head)?;
        if !matches!(head[..4], [0x12, 0x34, 0, 1 | 2]) {
            return bad("not a Babylon file");
        }
        let data = Gzip::open(src, be(&head[4..]) as u64)?;
        let (mut title, mut wide) = (Vec::new(), String::new());
        // By the languages, by the charset fields, for the whole file.
        let mut language = [("", WINDOWS_1252); 2];
        let (mut chosen, mut common, mut utf8) = ([None; 2], None, false);
        let mut icon = None;
        // Of the description, the author, the address and the rights.
        let mut about = [const { Vec::new() }; 4];
        // The description comes before the articles. Old files have it after them, and then all is gone through.
        let mut told_how = false;
        blocks(&data, &mut |kind, _, d| {
            match (kind, d) {
                (0, [8, c, ..]) => common = charset(*c),
                (3, [hi, lo, v @ ..]) if !v.is_empty() => {
                    let number = be(&v[v.len().saturating_sub(4)..]);
                    let code = be(&[*hi, *lo]);
                    told_how |= matches!(code, 0x07 | 0x08 | 0x1a | 0x1b);
                    match code {
                        0x01 => title = v.to_vec(),
                        0x09 => about[0] = v.to_vec(),
                        code @ (0x02..=0x04) => about[code - 1] = v.to_vec(),
                        0x30 => wide = UTF_16LE.decode_without_bom_handling(v).0.trim_matches(['\0', ' ']).to_string(),
                        code @ (0x07 | 0x08) => {
                            if let Some(l) = LANGUAGES.get(number) {
                                language[code - 7] = *l;
                            }
                        }
                        code @ (0x1a | 0x1b) => chosen[code - 0x1a] = v.iter().find(|b| **b != 0).and_then(|b| charset(*b)),
                        0x11 => utf8 = number & 0x8000 != 0,
                        0x0b => icon = Some(v.to_vec()),
                        _ => {}
                    }
                }
                _ => {}
            }
            Ok(!(told_how && is_entry(kind)))
        })?;
        let enc = |i: usize| if utf8 { UTF_8 } else { chosen[i].or(common).unwrap_or(language[i].1) };
        let mut name = plain(&decode(&title, enc(1)));
        if name.is_empty() {
            name = if wide.is_empty() { base_name(path).into() } else { wide };
        }
        let meta = Meta { name, format: "BGL".into(), from: language[0].0.into(), to: language[1].0.into() };
        let about = about.map(|v| decode(&v, enc(1)).replace('\0', ""));
        Ok(Bgl { data, meta, from: enc(0), to: enc(1), icon, about: told(about.iter().map(String::as_str)) })
    }

    fn word(&self, raw: &[u8]) -> String {
        // "word$123$": a number tells words that look the same apart.
        let mut raw = raw;
        while let Some(rest) = raw.strip_suffix(b"$") {
            match rest.iter().rposition(|&b| b == b'$') {
                Some(n) if n > 0 && rest[n + 1..].iter().all(u8::is_ascii_digit) => raw = &rest[..n],
                _ => break,
            }
        }
        plain(&decode(raw, self.from))
    }
}

/// Calls `f` with the type, position and contents of each block until it says no.
fn blocks(data: &Gzip, f: &mut dyn FnMut(u8, u64, &[u8]) -> Result<bool>) -> Result<()> {
    let mut pos = 0;
    let mut block = Vec::new();
    loop {
        let mut b = [0; 4];
        // Files end in different ways, with or without a closing block.
        if data.read_at(pos, &mut b[..1]).is_err() {
            return Ok(());
        }
        pos += 1;
        let (kind, mut len) = (b[0] & 15, (b[0] >> 4) as usize);
        if len < 4 {
            let n = len + 1;
            if data.read_at(pos, &mut b[..n]).is_err() {
                return Ok(());
            }
            pos += n as u64;
            len = be(&b[..n]);
        } else {
            len -= 4;
        }
        if len > 256 << 20 {
            return bad("a block is too long");
        }
        block.resize(len, 0);
        if data.read_at(pos, &mut block).is_err() || !f(kind, pos, &block)? {
            return Ok(());
        }
        pos += len as u64;
    }
}

/// Text where `<charset c=X>...</charset>` marks parts in other encodings.
fn decode(raw: &[u8], main: Enc) -> String {
    let mut out = String::new();
    // None stands for "T": characters by their numbers.
    let mut open: Vec<Option<Enc>> = Vec::new();
    let mut put = |part: &[u8], enc: Option<Enc>| match enc {
        Some(e) => out.push_str(&e.decode_without_bom_handling(part).0),
        None => out.extend(
            part.split(|&b| b == b';')
                .filter_map(|n| char::from_u32(u32::from_str_radix(std::str::from_utf8(n).ok()?.trim(), 16).ok()?)),
        ),
    };
    let starts = |s: &[u8], tag: &[u8]| s.len() >= tag.len() && s[..tag.len()].eq_ignore_ascii_case(tag);
    let (mut from, mut i) = (0, 0);
    while i < raw.len() {
        let rest = &raw[i..];
        let close = starts(rest, b"</charset>");
        if !close && !starts(rest, b"<charset ") {
            i += 1;
            continue;
        }
        put(&raw[from..i], *open.last().unwrap_or(&Some(main)));
        let len = rest.iter().position(|&b| b == b'>').map_or(rest.len(), |n| n + 1);
        if close {
            open.pop();
        } else {
            let code = rest[..len].iter().position(|&b| b == b'=').and_then(|n| rest[n + 1..len].iter().find(|b| b.is_ascii_alphabetic()));
            open.push(match code.map(u8::to_ascii_uppercase) {
                Some(b'U') => Some(UTF_8),
                Some(b'T') => None,
                Some(c) => Some(charset(c).unwrap_or(main)),
                None => Some(main),
            });
        }
        i += len;
        from = i;
    }
    put(&raw[from..], *open.last().unwrap_or(&Some(main)));
    out
}

/// A word without markup.
fn plain(html: &str) -> String {
    text::plain(html).replace('\n', " ")
}

/// What follows the text of an article.
#[derive(Default)]
struct Extra<'a> {
    speech: &'static str,
    title: &'a [u8],
    sound: &'a [u8],
}

fn split(raw: &[u8]) -> (&[u8], Extra<'_>) {
    let mut extra = Extra::default();
    // The same byte sometimes occurs inside the text, with a space after it.
    let Some(at) = raw.windows(2).position(|w| w[0] == 0x14 && w[1] != b' ') else { return (raw, extra) };
    let mut d = &raw[at + 1..];
    while let [code, rest @ ..] = d {
        d = rest;
        let ok = match code {
            0x02 => {
                extra.speech = d.first().map_or("", |c| speech(*c));
                skip(&mut d, 1)
            }
            0x06 => skip(&mut d, 1),
            0x07 => skip(&mut d, 2),
            0x13 | 0x1a => field(&mut d, 1).is_some(),
            0x18 => field(&mut d, 1).map(|t| extra.title = t).is_some(),
            0x28 => field(&mut d, 2).is_some(),
            0x40..=0x4f => skip(&mut d, 1 + (*code as usize - 0x3f)),
            0x50 | 0x60 => {
                let kind = d.first().copied();
                let text = if skip(&mut d, 1) { field(&mut d, if *code == 0x50 { 1 } else { 2 }) } else { None };
                // Other kinds repeat it in private encodings.
                if let (Some(0x1b), Some(t)) = (kind, text) {
                    extra.sound = t;
                }
                text.is_some()
            }
            _ => false,
        };
        if !ok {
            break;
        }
    }
    (&raw[..at], extra)
}

fn skip(d: &mut &[u8], n: usize) -> bool {
    d.get(n..).map(|rest| *d = rest).is_some()
}

fn speech(code: u8) -> &'static str {
    const ALL: [&str; 19] = [
        "n.", "adj.", "v.", "adv.", "interj.", "pron.", "prep.", "conj.", "suff.", "pref.", "art.", "", "abbr.",
        "m. n., adj.", "f. n., adj.", "m. f. n., adj.", "f. n.", "m. f. n.", "m. n.",
    ];
    ALL.get(code.wrapping_sub(0x30) as usize).unwrap_or(&"")
}

impl Dictionary for Bgl {
    fn meta(&self) -> &Meta {
        &self.meta
    }

    fn about(&self) -> Option<String> {
        self.about.clone()
    }

    fn scan(&self, sink: &mut dyn Sink) -> Result<()> {
        blocks(&self.data, &mut |kind, pos, d| {
            let loc = (pos, (d.len() as u64) << 4 | kind as u64);
            if kind == 2 {
                let mut rest = d;
                if let Some(name) = field(&mut rest, 1) {
                    let at = pos + (d.len() - rest.len()) as u64;
                    sink.resource(&resource_key(&decode(name, self.from)), (at, rest.len() as u64));
                }
            } else if is_entry(kind) {
                if let Some(e) = entry(kind, d) {
                    let mut seen = vec![String::new()];
                    for w in std::iter::once(e.word).chain(e.others) {
                        let w = self.word(w);
                        if !seen.contains(&w) {
                            sink.word(&w, loc);
                            seen.push(w);
                        }
                    }
                }
            }
            Ok(true)
        })
    }

    fn article(&self, _: &str, (pos, len): (u64, u64)) -> Result<Article> {
        let raw = self.resource_at((pos, len >> 4))?;
        let Some(e) = entry((len & 15) as u8, &raw) else { return bad("an article is cut") };
        let (text, extra) = split(e.text);
        let title = plain(&decode(extra.title, self.from));
        let title = if title.is_empty() { self.word(e.word) } else { title };
        let body: String = decode(text, self.to).chars().filter_map(|c| match c {
            '\n' => Some('\n'),
            // Among them the marks around names of pictures.
            c if c.is_control() => None,
            c => Some(c),
        }).collect();
        let mut html = if has_heading(&body, &title) { String::new() } else { heads_html(&[title]) };
        let sound = plain(&decode(extra.sound, WINDOWS_1252));
        if !sound.is_empty() {
            html.push_str("<div class=\"t\">[");
            escape(&mut html, &sound);
            html.push_str("]</div>");
        }
        if !extra.speech.is_empty() {
            html.push_str(&format!("<span class=\"p\">{}</span> ", extra.speech));
        }
        html.push_str(&body.replace('\n', "<br>"));
        Ok(Article::Html(html))
    }

    fn resource_at(&self, (pos, len): (u64, u64)) -> Result<Vec<u8>> {
        if len > 256 << 20 {
            return bad("a block is too long");
        }
        let mut out = vec![0; len as usize];
        self.data.read_at(pos, &mut out)?;
        Ok(out)
    }

    fn icon(&self) -> Option<Vec<u8>> {
        self.icon.clone()
    }

    fn packed(&self) -> Option<&Gzip> {
        Some(&self.data)
    }
}

/// Converted books often begin an article with its title: "107 [a] bit" for 107.
fn has_heading(body: &str, title: &str) -> bool {
    let text = crate::text::plain(body);
    let (first, title) = (fold(text.trim_start().lines().next().unwrap_or("")), fold(title));
    // Tags before the first letter of the text.
    let mut rest = body.trim_start();
    let mut stands_out = false;
    while let Some((tag, tail)) = rest.strip_prefix('<').and_then(|r| r.split_once('>')) {
        let name = tag.split(char::is_whitespace).next().unwrap_or("").to_lowercase();
        stands_out |= matches!(name.as_str(), "b" | "strong" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6");
        rest = tail.trim_start();
    }
    let follows = first.strip_prefix(&title);
    !title.is_empty() && follows.is_some_and(|f| f.is_empty() || stands_out && f.starts_with(' '))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testing::{DirVfs, Words};
    use std::io::Write;

    fn block(out: &mut Vec<u8>, kind: u8, d: &[u8]) {
        if d.len() < 12 {
            out.push((d.len() as u8 + 4) << 4 | kind);
        } else {
            out.push(1 << 4 | kind);
            out.extend((d.len() as u16).to_be_bytes());
        }
        out.extend(d);
    }

    #[test]
    fn does_not_repeat_the_title() {
        assert!(has_heading("<H3><B>107 [a] bit</B></H3>\n<P>We use", "107"));
        assert!(has_heading("<b>Honestly</b><br>text", "honestly"));
        assert!(has_heading("<P><B><B>honestly</B></B> (discourse marker) <a href=x>157</a></P>", "honestly"));
        assert!(has_heading("<DIV><FONT color=brown> <H3><B>422 past <SPAN>(2)</SPAN></B></H3></FONT>", "422"));
        assert!(!has_heading("<b>cat</b>egory", "cat"));
        assert!(!has_heading("bit by bit<br>text", "bit"));
        assert!(!has_heading("<H3>1078 x</H3>", "107"));
        assert!(!has_heading("", "107"));
    }

    #[test]
    fn finds_the_encodings_after_the_articles() {
        let mut d = Vec::new();
        let text = WINDOWS_1251.encode("голос").0;
        block(&mut d, 1, &[b"\x04\xe4\xe4ni\0\x05", &text[..]].concat());
        block(&mut d, 3, b"\0\x01Finnish-Russian");
        block(&mut d, 3, b"\0\x07\0\0\0\x2c");
        block(&mut d, 3, b"\0\x08\0\0\0\x07");
        block(&mut d, 3, b"\0\x1aB");
        block(&mut d, 3, b"\0\x1bD");
        let mut z = flate2::write::GzEncoder::new(b"\x12\x34\0\x01\0\x06".to_vec(), Default::default());
        z.write_all(&d).unwrap();
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.bgl"), z.finish().unwrap()).unwrap();

        let d = Bgl::open(&DirVfs(dir.path().into()), "a.bgl").unwrap();
        assert_eq!(*d.meta(), Meta { name: "Finnish-Russian".into(), format: "BGL".into(), from: "fi".into(), to: "ru".into() });
        let mut words = Words::default();
        d.scan(&mut words).unwrap();
        assert_eq!(words.0[0].0, "ääni");
        let Article::Html(html) = d.article("", words.0[0].1).unwrap() else { panic!() };
        assert!(html.ends_with("голос"), "{html}");
    }

    #[test]
    fn reads_blocks() {
        let mut d = Vec::new();
        block(&mut d, 3, b"\0\x01My <b>Glossary</b>");
        block(&mut d, 3, b"\0\x07\0\0\0\0");
        block(&mut d, 3, b"\0\x08\0\0\0\x07");
        block(&mut d, 3, b"\0\x0bICON");
        block(&mut d, 2, b"\x07Cat.bmpBMdata");
        let text = [&WINDOWS_1251.encode("кот <img src='\u{1e}Cat.bmp\u{1f}'>\n<charset c=U>").0[..], "ё→".as_bytes(), b"</charset><charset c=\"T\">00E6;0062;</charset>",
            b"\x14\x02\x30\x07\x01\x02\x18\x04Cat!\x50\x1b\x03k&t"].concat();
        let mut e = b"\x06cat$1$".to_vec();
        e.extend((text.len() as u16).to_be_bytes());
        e.extend(&text);
        e.extend(b"\x04cats\x0bkitty&#39;s");
        block(&mut d, 1, &e);
        block(&mut d, 11, b"\0\0\0\0\x03dog\0\0\0\x01\0\0\0\x05hound\0\0\0\x04wolf");
        block(&mut d, 4, b"");
        let mut z = flate2::write::GzEncoder::new(b"\x12\x34\0\x02\0\x08..".to_vec(), Default::default());
        z.write_all(&d).unwrap();
        let mut file = z.finish().unwrap();
        // A wrong checksum, as in real files.
        let n = file.len();
        file[n - 8..].fill(0);
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.bgl"), file).unwrap();

        let d = Bgl::open(&DirVfs(dir.path().into()), "a.bgl").unwrap();
        assert_eq!(*d.meta(), Meta { name: "My Glossary".into(), format: "BGL".into(), from: "en".into(), to: "ru".into() });
        assert_eq!(d.icon().unwrap(), b"ICON");
        let mut words = Words::default();
        d.scan(&mut words).unwrap();
        assert_eq!(words.0.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), ["cat", "cats", "kitty's", "dog", "hound"]);
        let html = |i: usize| match d.article("", words.0[i].1).unwrap() {
            Article::Html(h) => h,
            _ => panic!(),
        };
        assert_eq!(html(1), "<div class=\"heads\"><h3>Cat!</h3></div><div class=\"t\">[k&amp;t]</div><span class=\"p\">n.</span> кот <img src='Cat.bmp'><br>ё→æb");
        assert_eq!(html(4), "<div class=\"heads\"><h3>dog</h3></div>wolf");
    }
}
