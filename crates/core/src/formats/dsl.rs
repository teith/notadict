//! Lingvo DSL sources: `.dsl`, `.dsl.dz`, with files in `.files.zip`, in a
//! `.files` folder or next to the dictionary.

use super::{base_name, Abbreviations, Article, Dictionary, Meta, Sink};
use crate::{bad, engine::Vfs, fold::fold, io, Result, Source};
use encoding_rs::{Encoding, UTF_16BE, UTF_16LE, UTF_8, WINDOWS_1250, WINDOWS_1251, WINDOWS_1252};
use std::borrow::Cow;

pub struct Dsl {
    src: Source,
    enc: &'static Encoding,
    /// Where the first card starts.
    body: u64,
    meta: Meta,
    abbr: Abbreviations,
}

impl Dsl {
    pub fn open(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let mut dsl = Self::open_file(vfs, path)?;
        let stem = path.to_lowercase().find(".dsl").map_or(path, |n| path.get(..n).unwrap_or(path));
        for ext in [".dsl", ".dsl.dz"] {
            if let Ok(a) = Self::open_file(vfs, &format!("{stem}_abrv{ext}")) {
                dsl.abbr = a.as_abbreviations().unwrap_or_default();
                break;
            }
        }
        Ok(dsl)
    }

    fn as_abbreviations(mut self) -> Result<Abbreviations> {
        // All of them are needed: one question to the system instead of hundreds.
        self.src = std::sync::Arc::new(io::read_all(&*self.src)?);
        struct Cards(Vec<(String, (u64, u64))>);
        impl Sink for Cards {
            fn word(&mut self, word: &str, loc: (u64, u64)) {
                self.0.push((word.into(), loc))
            }
            fn resource(&mut self, _: &str, _: (u64, u64)) {}
        }
        let mut cards = Cards(vec![]);
        self.scan(&mut cards)?;
        let mut out = Abbreviations::new();
        for (word, (at, len)) in cards.0 {
            let text = self.decode(&io::read_vec(&*self.src, at, len)?);
            out.insert(word, plain(&text));
        }
        Ok(out)
    }

    fn open_file(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let mut src = vfs.open(path)?;
        if path.to_lowercase().ends_with(".dz") {
            src = io::open_gz(src)?;
        }
        let head = io::read_vec(&*src, 0, src.len().min(64 * 1024))?;
        let (enc, bom) = detect(&head);
        let mut meta = Meta { name: base_name(path).into(), format: "DSL".into(), ..Meta::default() };
        let mut lines = Lines::new(&src, enc, bom);
        let mut body = bom;
        while let Some((at, raw)) = lines.next()? {
            let line = enc.decode_without_bom_handling(&raw).0;
            let line = line.trim();
            if let Some(directive) = line.strip_prefix('#') {
                let (key, value) = directive.split_once(char::is_whitespace).unwrap_or((directive, ""));
                let value = value.trim().trim_matches('"').trim().to_string();
                match key.to_uppercase().as_str() {
                    "NAME" if !value.is_empty() => meta.name = value,
                    "INDEX_LANGUAGE" => meta.from = value,
                    "CONTENTS_LANGUAGE" => meta.to = value,
                    _ => {}
                }
            } else if !line.is_empty() {
                body = at;
                break;
            }
            body = lines.pos;
        }
        Ok(Dsl { src, enc, body, meta, abbr: Abbreviations::new() })
    }

    fn decode(&self, raw: &[u8]) -> String {
        self.enc.decode_without_bom_handling(raw).0.into_owned()
    }

    /// Whether a line is certainly a part of an article, and no headword inside of it: `@ word`. False when only
    /// the whole line can tell.
    fn is_text(&self, raw: &[u8]) -> bool {
        let low = (self.enc == UTF_16BE) as usize;
        let at = |i: usize| match self.enc == UTF_16LE || self.enc == UTF_16BE {
            true => raw.get(2 * i..2 * i + 2).map(|c| (c[low] as u32) | (c[1 - low] as u32) << 8),
            false => raw.get(i).map(|b| *b as u32),
        };
        let blank = |c: &u32| *c == b' ' as u32 || *c == b'\t' as u32;
        at(0).filter(blank).is_some() && (1..).map_while(at).find(|c| !blank(c)).is_some_and(|c| (0x21..0x7f).contains(&c) && c != b'@' as u32)
    }
}

pub(super) fn detect(head: &[u8]) -> (&'static Encoding, u64) {
    match head {
        [0xff, 0xfe, ..] => return (UTF_16LE, 2),
        [0xfe, 0xff, ..] => return (UTF_16BE, 2),
        [0xef, 0xbb, 0xbf, ..] => return (UTF_8, 3),
        [_, 0, ..] => return (UTF_16LE, 0),
        [0, _, ..] => return (UTF_16BE, 0),
        _ => {}
    }
    // The sample may end in the middle of a character.
    match std::str::from_utf8(head) {
        Ok(_) => return (UTF_8, 0),
        Err(e) if e.error_len().is_none() => return (UTF_8, 0),
        _ => {}
    }
    let top = String::from_utf8_lossy(&head[..head.len().min(1000)]).to_lowercase();
    if ["russian", "ukrainian", "belarus", "cyrillic", "bulgarian"].iter().any(|l| top.contains(l)) {
        (WINDOWS_1251, 0)
    } else if ["polish", "czech", "hungarian", "easterneuropean"].iter().any(|l| top.contains(l)) {
        (WINDOWS_1250, 0)
    } else {
        (WINDOWS_1252, 0)
    }
}

/// So much of a file is read at a time.
const PIECE: usize = 1 << 18;
const FIRST: usize = 1 << 13;

/// Reads lines with their positions, in one- or two-byte encodings.
pub(super) struct Lines<'a> {
    src: &'a Source,
    /// Which byte of two is the lower one.
    wide: Option<usize>,
    /// The part of the file that was read last: so many bytes from `buf_at` on.
    buf: Vec<u8>,
    have: usize,
    buf_at: u64,
    pub pos: u64,
}

impl<'a> Lines<'a> {
    pub fn new(src: &'a Source, enc: &'static Encoding, pos: u64) -> Self {
        let wide = if enc == UTF_16LE { Some(0) } else if enc == UTF_16BE { Some(1) } else { None };
        Lines { src, wide, buf: vec![], have: 0, buf_at: pos, pos }
    }

    /// Where the first line of `data` ends, which has none before `at`.
    fn end(&self, data: &[u8], mut at: usize) -> Option<usize> {
        while let Some(n) = memchr::memchr(b'\n', &data[at..]) {
            let i = at + n;
            match self.wide {
                None => return Some(i),
                Some(lo) if i % 2 == lo && data.get(i ^ 1) == Some(&0) => return Some(i & !1),
                // A part of another character.
                _ => at = i + 1,
            }
        }
        None
    }

    /// The next line without its end, and where it starts.
    pub fn next(&mut self) -> Result<Option<(u64, &[u8])>> {
        let at = self.pos;
        let mut scanned = 0;
        loop {
            let from = (self.pos - self.buf_at) as usize;
            let have = &self.buf[from..self.have];
            if let Some(n) = self.end(have, scanned) {
                self.pos += (n + if self.wide.is_some() { 2 } else { 1 }) as u64;
                return Ok(Some((at, &self.buf[from..from + n])));
            }
            scanned = have.len() / 2 * 2;
            let left = self.src.len() - (self.buf_at + self.have as u64);
            if left == 0 {
                self.pos = self.src.len();
                return Ok((from < self.have).then(|| (at, &self.buf[from..self.have])));
            }
            self.buf.copy_within(from..self.have, 0);
            self.have -= from;
            self.buf_at = self.pos;
            // Often it is only about the first lines, so it begins with little.
            let more = left.min(PIECE.min(FIRST.max(2 * self.buf.len())) as u64) as usize;
            if self.buf.len() < self.have + more {
                self.buf.resize(self.have + more, 0);
            }
            self.src.read_at(self.buf_at + self.have as u64, &mut self.buf[self.have..][..more])?;
            self.have += more;
        }
    }
}

impl Dictionary for Dsl {
    fn meta(&self) -> &Meta {
        &self.meta
    }

    /// `loc` is the byte range of a card, headwords included.
    fn scan(&self, sink: &mut dyn Sink) -> Result<()> {
        let mut lines = Lines::new(&self.src, self.enc, self.body);
        let mut words: Vec<String> = Vec::new();
        let mut first: Option<String> = None;
        let (mut start, mut end, mut in_body) = (self.body, self.body, false);
        while let Some((at, raw)) = lines.next()? {
            // Most lines are texts of articles, and nothing in them matters here.
            if self.is_text(raw) {
                in_body |= !words.is_empty();
                end = lines.pos;
                continue;
            }
            let line = self.decode(raw);
            let blank = line.trim().is_empty();
            if !blank && !line.starts_with([' ', '\t']) {
                if in_body {
                    words.drain(..).for_each(|w| sink.word(&w, (start, end - start)));
                    first = None;
                }
                if in_body || words.is_empty() {
                    start = at;
                }
                in_body = false;
                let h = Heading::parse(&line, first.as_deref());
                first.get_or_insert(h.shown);
                words.extend(h.forms);
            } else if !blank && !words.is_empty() {
                in_body = true;
                if let Some(sub) = line.trim().strip_prefix('@') {
                    words.extend(Heading::parse(sub.trim(), first.as_deref()).forms);
                }
            }
            end = lines.pos;
        }
        words.drain(..).for_each(|w| sink.word(&w, (start, end - start)));
        Ok(())
    }

    fn article(&self, word: &str, (at, len): (u64, u64)) -> Result<Article> {
        if len > 1 << 26 {
            return bad("card is too long");
        }
        let text = self.decode(&io::read_vec(&*self.src, at, len)?);
        let mut heads: Vec<String> = Vec::new();
        let mut rest = text.as_str();
        while let Some(line) = rest.lines().next().filter(|l| !l.starts_with([' ', '\t'])) {
            if !line.trim().is_empty() {
                heads.push(Heading::parse(line, heads.first().map(String::as_str)).shown);
            }
            rest = rest.split_once('\n').map_or("", |r| r.1);
        }
        let main = heads.first().map_or(word, String::as_str);
        Ok(Article::Html(heads_html(&heads) + &to_html(rest, main, &self.abbr)))
    }

    fn packed(&self) -> Option<&io::Gzip> {
        io::ReadAt::packed(&*self.src)
    }
}

/// Headwords above an article.
pub(crate) fn heads_html(heads: &[impl AsRef<str>]) -> String {
    let mut html = String::from("<div class=\"heads\">");
    for h in heads {
        html.push_str("<h3>");
        escape(&mut html, h.as_ref());
        html.push_str("</h3>");
    }
    html + "</div>"
}

/// A headword line: `{to }colo(u)r` is shown as "to colo(u)r" and found as
/// "color" and "colour".
pub struct Heading {
    pub shown: String,
    pub forms: Vec<String>,
}

impl Heading {
    pub fn parse(line: &str, first: Option<&str>) -> Self {
        // Most of them have none of the signs below.
        if !line.contains(['\\', '{', '}', '~', '(']) {
            let shown = spaced(line);
            return Heading { forms: if shown.is_empty() { vec![] } else { vec![shown.clone()] }, shown };
        }
        let mut shown = String::new();
        // Alternating text that is always present and optional text.
        let mut parts: Vec<(bool, String)> = vec![(false, String::new())];
        let (mut hidden, mut optional) = (false, false);
        let mut chars = line.trim().chars().peekable();
        while let Some(c) = chars.next() {
            let mut put = |s: &str| {
                shown.push_str(s);
                if !hidden {
                    parts.last_mut().unwrap().1.push_str(s);
                }
            };
            match c {
                '\\' => {
                    if let Some(c) = chars.next() {
                        put(c.encode_utf8(&mut [0; 4]));
                    }
                }
                '{' if chars.next_if_eq(&'{').is_some() => {
                    // A comment, up to "}}".
                    while let Some(c) = chars.next() {
                        if c == '}' && chars.next_if_eq(&'}').is_some() {
                            break;
                        }
                    }
                }
                '{' => hidden = true,
                '}' => hidden = false,
                // Formatting is only allowed inside braces.
                '[' if hidden => while chars.next().is_some_and(|c| c != ']') {},
                '~' if first.is_some() => put(first.unwrap()),
                '(' if !hidden && !optional => {
                    shown.push(c);
                    parts.push((true, String::new()));
                    optional = true;
                }
                ')' if !hidden && optional => {
                    shown.push(c);
                    parts.push((false, String::new()));
                    optional = false;
                }
                c => put(c.encode_utf8(&mut [0; 4])),
            }
        }
        let options = parts.iter().filter(|p| p.0).count().min(4);
        let mut forms: Vec<String> = Vec::new();
        for mask in (0..1u32 << options).rev() {
            let mut i = 0;
            let mut form = String::new();
            for (optional, text) in &parts {
                let keep = !optional || i >= options || mask >> i & 1 == 1;
                i += *optional as usize;
                if keep {
                    form.push_str(text);
                }
            }
            let form = spaced(&form);
            if !form.is_empty() && !forms.contains(&form) {
                forms.push(form);
            }
        }
        let shown = spaced(&shown);
        // The text inside braces is worth finding too when that is all there is.
        if forms.iter().all(|f| fold(f).is_empty()) && !shown.is_empty() {
            forms = vec![shown.clone()];
        }
        Heading { shown, forms }
    }
}

/// With one space between words and none around them.
fn spaced(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for word in s.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

pub(crate) fn escape(out: &mut String, s: &str) {
    s.chars().for_each(|c| escape_char(out, c));
}
fn escape_char(out: &mut String, c: char) {
    match c {
        '<' => out.push_str("&lt;"),
        '>' => out.push_str("&gt;"),
        '&' => out.push_str("&amp;"),
        '"' => out.push_str("&quot;"),
        c => out.push(c),
    }
}

/// Percent-encodes a word for use in a link.
pub(crate) fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) {
            out.push(b as char)
        } else {
            out.push_str(&format!("%{b:02X}"))
        }
    }
    out
}

pub(crate) fn is_sound(name: &str) -> bool {
    let end = name.rsplit_once('.').map_or(String::new(), |n| n.1.to_lowercase());
    matches!(&*end, "wav" | "mp3" | "ogg" | "oga" | "opus" | "spx" | "m4a" | "aac" | "flac")
}

/// Converters cut transcriptions into pieces of one colour with a space between
/// them: `\[[c blue]d[/c] [c blue]a[/c] [c blue]ɪˈvɜː[/c]\]` is one word.
fn tighten(line: &str, is_phrase: bool) -> Cow<'_, str> {
    const GAP: &str = "[/c] [c ";
    // The American voiced t, with its mark torn off.
    const TORN: &str = "t \u{32c}";
    if line.contains(TORN) {
        return tighten(&line.replace(TORN, "t\u{32c}"), is_phrase).into_owned().into();
    }
    if !line.contains(GAP) {
        return line.into();
    }
    let mut out = String::new();
    let mut rest = line;
    while let Some((at, len)) = rest.find("\\[").and_then(|at| Some((at, rest[at..].find("\\]")?))) {
        out.push_str(&rest[..at]);
        let sounds = &rest[at..at + len];
        rest = &rest[at + len..];
        let mut colors = sounds.split("[c ").skip(1).map(|s| s.split(']').next());
        let first = colors.next();
        if !sounds.contains(|c| "ɪəæɑɒɔʊʌɜɛɚɝːˈˌʃʒθðŋɡ".contains(c)) || !colors.all(|c| Some(c) == first) {
            out.push_str(sounds);
            continue;
        }
        let mut pieces = sounds.split(GAP);
        out.push_str(pieces.next().unwrap());
        for p in pieces {
            // The next word of a phrase begins with a stress.
            let is_word = is_phrase && p.split_once(']').is_some_and(|p| p.1.starts_with(['ˈ', 'ˌ']));
            out.push_str(if is_word { GAP } else { "[/c][c " });
            out.push_str(p);
        }
        // The bracket itself is a piece as well.
        if out.ends_with("[/c] ") {
            out.pop();
        }
    }
    out.push_str(rest);
    out.into()
}

/// Converts the body of a card. Tags may cross line ends in DSL; in the output
/// every line is a block, and open tags are closed and opened again around it.
pub fn to_html(body: &str, word: &str, abbr: &Abbreviations) -> String {
    let mut out = String::with_capacity(body.len() * 2);
    let mut open: Vec<(String, String)> = Vec::new();
    let mut margin = 0u32;
    let mut in_comment = false;
    for line in body.lines() {
        let line = &*tighten(line.trim(), word.contains(' '));
        if let Some(sub) = line.strip_prefix('@') {
            // A sub-card. A lone "@" only ends the previous one.
            let sub = Heading::parse(sub.trim(), Some(word)).shown;
            open.clear();
            margin = 0;
            if !sub.is_empty() {
                out.push_str("<h4>");
                escape(&mut out, &sub);
                out.push_str("</h4>");
            }
            continue;
        }
        if line.is_empty() {
            continue;
        }
        let mut html = String::new();
        for t in &open {
            html.push_str(&t.1);
        }
        let mut line_margin = None;
        let mut s = line;
        while let Some(c) = s.chars().next() {
            if in_comment {
                match s.find("}}") {
                    Some(n) => {
                        s = &s[n + 2..];
                        in_comment = false;
                        continue;
                    }
                    None => break,
                }
            }
            let rest = &s[c.len_utf8()..];
            match c {
                '\\' => {
                    let Some(n) = rest.chars().next() else { break };
                    if n == ' ' { html.push_str("&nbsp;") } else { escape_char(&mut html, n) }
                    s = &rest[n.len_utf8()..];
                }
                '{' if rest.starts_with('{') => {
                    in_comment = true;
                    s = &rest[1..];
                }
                '~' => {
                    escape(&mut html, word);
                    s = rest;
                }
                '<' if rest.starts_with('<') && rest.contains(">>") => {
                    let (target, tail) = rest[1..].split_once(">>").unwrap();
                    link(&mut html, target, word);
                    s = tail;
                }
                '[' => match rest.split_once(']') {
                    Some((tag, tail)) => {
                        s = tag_html(&mut html, tag, tail, (word, abbr), &mut open, &mut margin, &mut line_margin);
                    }
                    None => {
                        html.push('[');
                        s = rest;
                    }
                },
                c => {
                    escape_char(&mut html, c);
                    s = rest;
                }
            }
        }
        for t in open.iter().rev() {
            html.push_str("</");
            html.push_str(&t.0);
            html.push('>');
        }
        out.push_str(&format!("<div class=\"m{}\">{html}</div>", line_margin.unwrap_or(margin)));
    }
    out
}

fn link(html: &mut String, target: &str, word: &str) {
    let shown = Heading::parse(target, Some(word)).shown;
    html.push_str(&format!("<a href=\"entry://{}\">", url_encode(&shown)));
    escape(html, &shown);
    html.push_str("</a>");
}

/// Handles one tag and returns the text after it.
fn tag_html<'a>(
    html: &mut String,
    tag: &str,
    tail: &'a str,
    (word, abbr): (&str, &Abbreviations),
    open: &mut Vec<(String, String)>,
    margin: &mut u32,
    line_margin: &mut Option<u32>,
) -> &'a str {
    let tag = tag.trim();
    let (name, arg) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
    let name = name.to_lowercase();

    // Tags whose content is a name, not text.
    if matches!(name.as_str(), "s" | "video" | "ref" | "url" | "preview") {
        let Some(n) = tail.find(&format!("[/{name}")) else { return tail };
        let after = tail[n..].split_once(']').map_or("", |t| t.1);
        let inner = strip_tags(&tail[..n]);
        match name.as_str() {
            "ref" => link(html, &inner, word),
            "url" => {
                html.push_str("<a href=\"");
                if !inner.contains("://") {
                    html.push_str("http://");
                }
                escape(html, &inner);
                html.push_str("\">");
                escape(html, &inner);
                html.push_str("</a>");
            }
            _ if is_sound(&inner) => {
                html.push_str(&format!("<a class=\"snd\" href=\"sound://{}\"></a>", url_encode(&inner)));
            }
            _ => html.push_str(&format!("<img src=\"{}\" alt=\"\">", url_encode(&inner))),
        }
        return after;
    }
    if name == "br" {
        html.push_str("<br>");
        return tail;
    }
    let (closing, name) = match name.strip_prefix('/') {
        Some(n) => (true, n.to_string()),
        None => (false, name),
    };
    if let Some(level) = name.strip_prefix('m').filter(|l| l.len() <= 1) {
        if closing {
            *line_margin = Some(line_margin.unwrap_or(*margin));
            *margin = 0;
        } else {
            *margin = level.parse().unwrap_or(0);
            line_margin.get_or_insert(*margin);
        }
        return tail;
    }
    let (el, start) = match name.as_str() {
        "b" | "i" | "u" | "sub" | "sup" => (name.as_str(), format!("<{name}>")),
        "c" => {
            let color: String = arg.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '#').collect();
            // The author picked these for white paper; the frame script adapts them.
            ("font", if color.is_empty() { "<font class=\"c\">".into() } else { format!("<font color=\"{color}\">") })
        }
        "*" => ("span", "<span class=\"opt\">".into()),
        "'" => ("span", "<span class=\"acc\">".into()),
        "p" | "ex" | "com" | "t" => ("span", format!("<span class=\"{name}\">")),
        // Marks for search zones and spell checking; nothing to show.
        "trn" | "trs" | "!trs" | "trn1" | "lang" => return tail,
        _ => {
            // Unknown text in brackets is most likely just text.
            html.push('[');
            if closing {
                html.push('/');
            }
            escape(html, tag.trim_start_matches('/'));
            html.push(']');
            return tail;
        }
    };
    if !closing {
        let mut start = start;
        if name == "p" && !abbr.is_empty() {
            let text = strip_tags(tail.split("[/p").next().unwrap_or(""));
            if let Some(full) = abbr.get(text.trim()) {
                start = String::from("<span class=\"p\" title=\"");
                escape(&mut start, full);
                start.push_str("\">");
            }
        }
        html.push_str(&start);
        open.push((el.to_string(), start));
        return tail;
    }
    // Tags may be closed in the wrong order: close down to the match, then
    // reopen what was above it.
    let class = start.split_whitespace().next().unwrap_or(&start).trim_end_matches('>').to_string();
    let is_match = |t: &(String, String)| {
        if el == "span" { t.1.starts_with(start.trim_end_matches('>')) } else { t.1.starts_with(&class) && t.0 == el }
    };
    if let Some(i) = open.iter().rposition(is_match) {
        if name == "'" && html.ends_with(char::is_alphabetic) {
            // The frame turns this accent into colour when the reader prefers that.
            html.push('\u{301}');
        }
        for t in open[i..].iter().rev() {
            html.push_str(&format!("</{}>", t.0));
        }
        open.remove(i);
        for t in &open[i..] {
            html.push_str(&t.1);
        }
    }
    tail
}

/// The text of an article without any markup, in one line.
pub(crate) fn plain(body: &str) -> String {
    let lines = body.lines().filter(|l| l.starts_with([' ', '\t'])).map(strip_tags);
    lines.collect::<Vec<_>>().join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.trim().chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.extend(chars.next()),
            '[' => while chars.next().is_some_and(|c| c != ']') {},
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testing::{DirVfs, Words};

    fn to_html(body: &str, word: &str) -> String {
        super::to_html(body, word, &Abbreviations::new())
    }

    #[test]
    fn abbreviations() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.dsl"), "#NAME \"a\"\n\ncat\n\t[p][i]n[/i][/p] [p]x[/p]\n").unwrap();
        std::fs::write(dir.path().join("a_abrv.dsl"), "#NAME \"b\"\n\nn\nn.\n\t[m1]noun, [i]\"x\"[/i][/m]\n").unwrap();
        let d = Dsl::open(&DirVfs(dir.path().into()), "a.dsl").unwrap();
        let mut w = Words::default();
        d.scan(&mut w).unwrap();
        let Article::Html(h) = d.article("cat", w.0[0].1).unwrap() else { panic!() };
        assert!(h.ends_with("<span class=\"p\" title=\"noun, &quot;x&quot;\"><i>n</i></span> <span class=\"p\">x</span></div>"), "{h}");
    }

    fn forms(s: &str) -> Vec<String> {
        Heading::parse(s, None).forms
    }

    #[test]
    fn headings() {
        assert_eq!(forms("colo(u)r"), ["colour", "color"]);
        assert_eq!(forms("{to }be"), ["be"]);
        assert_eq!(Heading::parse("{to }be", None).shown, "to be");
        assert_eq!(forms(r"a\(b\)"), ["a(b)"]);
        assert_eq!(forms("bipolar {(}affective{)} disorder"), ["bipolar affective disorder"]);
        assert_eq!(Heading::parse("Abc {[sub]}e{[/sub]}", None).shown, "Abc e");
        assert_eq!(Heading::parse("~ up", Some("get")).shown, "get up");
        assert_eq!(forms("word {{note}}"), ["word"]);
        assert_eq!(forms(" a \u{a0} b\t"), ["a b"]);
        assert!(forms("\u{a0}").is_empty());
    }

    #[test]
    fn lines_in_every_encoding() {
        // Letters with the byte of a line's end in them, a line longer than what is read at a time, blank lines, a
        // word inside of a card, an odd space, and no end at the end.
        let one = format!("Њива Ċ\r\n \t \r\n\t{}\r\n\t@ sub  word\r\n", "Њ".repeat(PIECE));
        let two = "\u{a0}two\nthree\n\n\tтекст";
        let text = format!("\u{feff}#NAME \"x\"\r\n\r\n{one}{two}");
        let wide = |bytes: fn(u16) -> [u8; 2]| text.encode_utf16().flat_map(bytes).collect::<Vec<_>>();
        for data in [wide(u16::to_le_bytes), wide(u16::to_be_bytes), text.clone().into_bytes()] {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join("a.dsl"), data).unwrap();
            let d = Dsl::open(&DirVfs(dir.path().into()), "a.dsl").unwrap();
            let mut w = Words::default();
            d.scan(&mut w).unwrap();
            let card = |(at, len)| d.decode(&io::read_vec(&*d.src, at, len).unwrap());
            let cards: Vec<_> = w.0.iter().map(|(word, loc)| (word.as_str(), card(*loc))).collect();
            assert!(cards == [("Њива Ċ", one.clone()), ("sub word", one.clone()), ("two", two.into()), ("three", two.into())], "{}", d.enc.name());
        }
    }

    #[test]
    fn body() {
        assert_eq!(
            to_html("\t[m1][b]1.[/b] [trn]cat[/trn][/m]\n\t[m2][*][ex]a ~[/ex][/*][/m]\n", "dog"),
            "<div class=\"m1\"><b>1.</b> cat</div><div class=\"m2\"><span class=\"opt\"><span class=\"ex\">a dog</span></span></div>"
        );
        assert_eq!(to_html("[c red]x[/c] <<a b>>", ""), "<div class=\"m0\"><font color=\"red\">x</font> <a href=\"entry://a%20b\">a b</a></div>");
        assert_eq!(to_html("[s]a.wav[/s][s]b.jpg[/s]", ""), "<div class=\"m0\"><a class=\"snd\" href=\"sound://a.wav\"></a><img src=\"b.jpg\" alt=\"\"></div>");
        // Crossed tags, and tags crossing lines, still nest properly.
        assert_eq!(to_html("[b]1[i]2[/b]3[/i]", ""), "<div class=\"m0\"><b>1<i>2</i></b><i>3</i></div>");
        assert_eq!(to_html("[b]1\n2[/b]", ""), "<div class=\"m0\"><b>1</b></div><div class=\"m0\"><b>2</b></div>");
        assert_eq!(to_html(r"\[x\] <i> [zz]", ""), "<div class=\"m0\">[x] &lt;i&gt; [zz]</div>");
        assert_eq!(to_html("к[']о[/']т", ""), "<div class=\"m0\">к<span class=\"acc\">о\u{301}</span>т</div>");
        assert_eq!(to_html("[*]a[p]n[/p][/*]b", ""), "<div class=\"m0\"><span class=\"opt\">a<span class=\"p\">n</span></span>b</div>");
    }

    #[test]
    fn transcriptions_in_pieces() {
        let c = |s: &str| s.replace('<', "[c darkcyan]").replace('>', "[/c]");
        assert_eq!(tighten(&c("<\\[><d> <a> <ɪˈvɜː.ʃ> <ə> <n><\\]> x"), false), c("<\\[><d><a><ɪˈvɜː.ʃ><ə><n><\\]> x"));
        assert_eq!(tighten(&c("<\\[><ˈwɔː.tə> <r> <\\]> <a> <b>"), false), c("<\\[><ˈwɔː.tə><r><\\]> <a> <b>"));
        assert_eq!(tighten(&c("<\\[><ˈwɔː.tə> <r> <ˌpɪs.t> <ə> <l><\\]>"), true), c("<\\[><ˈwɔː.tə><r> <ˌpɪs.t><ə><l><\\]>"));
        assert_eq!(tighten("ˈwɑː.t \u{32c}ɚ", false), "ˈwɑː.t\u{32c}ɚ");
        // Words in brackets, and pieces that differ, stay as they are.
        for s in ["<\\[><not> <this><\\]>", "<\\[><ə> [c red]ɪ><\\]>", "<ə> <l>", "<\\[><ə> <l>"] {
            assert_eq!(tighten(&c(s), false), c(s));
        }
    }

    #[test]
    fn same_result_in_every_encoding() {
        let text = "#NAME \"Проба\"\r\n#INDEX_LANGUAGE \"Russian\"\r\n\r\nкот\r\nкошка\r\n\t[b]cat[/b]\r\n\r\n\t@ котик\r\n\tkitty\r\nпёс\r\n\tdog";
        let dir = tempfile::tempdir().unwrap();
        let utf16: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let utf16be: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
        let files: Vec<(&str, Vec<u8>)> = vec![
            ("a.dsl", text.into()),
            ("b.dsl", [&[0xff, 0xfe][..], &utf16].concat()),
            ("c.dsl", [&[0xfe, 0xff][..], &utf16be].concat()),
            ("d.dsl", WINDOWS_1251.encode(text).0.into_owned()),
            ("e.dsl", utf16),
        ];
        for (name, data) in files {
            std::fs::write(dir.path().join(name), data).unwrap();
            let d = Dsl::open(&DirVfs(dir.path().into()), name).unwrap();
            assert_eq!(d.meta.name, "Проба", "{name}");
            let mut w = Words::default();
            d.scan(&mut w).unwrap();
            let words: Vec<_> = w.0.iter().map(|w| w.0.as_str()).collect();
            assert_eq!(words, ["кот", "кошка", "котик", "пёс"], "{name}");
            let Article::Html(h) = d.article("кот", w.0[0].1).unwrap() else { panic!() };
            assert_eq!(h, "<div class=\"heads\"><h3>кот</h3><h3>кошка</h3></div><div class=\"m0\"><b>cat</b></div><h4>котик</h4><div class=\"m0\">kitty</div>", "{name}");
            let Article::Html(h) = d.article("пёс", w.0[3].1).unwrap() else { panic!() };
            assert!(h.ends_with("dog</div>"), "{name}");
        }
    }
}
