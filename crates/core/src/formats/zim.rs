//! ZIM, the format of Kiwix: pages of a wiki or of a site with everything they need, sorted by
//! their paths and packed in clusters. Little-endian. Layout as described at
//! https://wiki.openzim.org/wiki/ZIM_file_format.

use super::{base_name, dsl::{escape, heads_html, url_encode}, told, Article, Dictionary, Meta, Sink};
use crate::{
    bad,
    engine::Vfs,
    fold::fold,
    io::{read_vec, Joined, Parts},
    render::{join, local_name, mime, url_decode, with_attributes, Attribute},
    Error, Result, Source,
};
use std::{io::Read, sync::Arc};

pub struct Zim {
    src: Source,
    meta: Meta,
    about: Option<String>,
    types: Vec<String>,
    /// How many files there are, and where the list of their places is.
    entries: (u32, u64),
    clusters: (u32, u64),
    /// Other known places in the file: a cluster may end there.
    marks: Vec<u64>,
    /// Since 2021 all content is in one space, `C`. Before, articles were in `A`, pictures in
    /// `I`, styles in `-`, and links began with these letters.
    one_space: bool,
    cache: Parts,
}

/// More than any sensible cluster has. Files that are not packed do not count: they are read by themselves.
const LARGEST: u64 = 256 << 20;
/// Paths and titles have no length of their own. Longer ones than this are damage.
const LONGEST: u64 = 128 << 10;

fn le(b: &[u8]) -> u64 {
    b.iter().rev().fold(0, |v, &b| v << 8 | b as u64)
}

/// A file inside, or another name for one.
struct Entry {
    space: u8,
    to: To,
    path: String,
    /// Empty when it is the same as the path.
    title: String,
}
enum To {
    Entry(u32),
    File { kind: u16, cluster: u32, blob: u32 },
    Nothing,
}

impl Entry {
    /// None when it goes on after the end of `data`.
    fn read(data: &[u8]) -> Option<Self> {
        let kind = le(data.get(..2)?) as u16;
        let number = |at: usize| Some(le(data.get(at..at + 4)?) as u32);
        let (to, at) = match kind {
            0xffff => (To::Entry(number(8)?), 12),
            0xfffd | 0xfffe => (To::Nothing, 8),
            _ => (To::File { kind, cluster: number(8)?, blob: number(12)? }, 16),
        };
        let mut texts = data.get(at..)?.splitn(3, |&b| b == 0);
        let (path, title, _) = (texts.next()?, texts.next()?, texts.next()?);
        let text = |b| String::from_utf8_lossy(b).into_owned();
        Some(Entry { space: data[3], to, path: text(path), title: text(title) })
    }
    /// What people call it.
    fn name(&self) -> String {
        if self.title.is_empty() { plain_path(&self.path) } else { self.title.clone() }
    }
}

/// `Ice_sheet.html` is a page about an ice sheet.
fn plain_path(path: &str) -> String {
    let path = path.strip_suffix(".html").or(path.strip_suffix(".htm")).unwrap_or(path);
    path.replace('_', " ")
}

/// Reads entries one after another: mostly they lie in the file in the order of the list.
struct Reader<'a> {
    src: &'a Source,
    at: u64,
    data: Vec<u8>,
    size: u64,
}
impl Reader<'_> {
    fn read(&mut self, at: u64) -> Result<Entry> {
        const MOST: u64 = 1 << 20;
        let near = at.checked_sub(self.at).filter(|&n| n < self.data.len() as u64);
        if let Some(e) = near.and_then(|n| Entry::read(&self.data[n as usize..])) {
            return Ok(e);
        }
        // Who jumps to and fro needs little of what is around.
        let goes_on = near.is_some() || at == self.at + self.data.len() as u64;
        self.size = if goes_on { (self.size * 4).min(MOST) } else { 512 };
        loop {
            let left = self.src.len().saturating_sub(at);
            self.data = read_vec(&**self.src, at, self.size.min(left))?;
            self.at = at;
            if let Some(e) = Entry::read(&self.data) {
                return Ok(e);
            }
            if self.size >= LONGEST.min(left) {
                return bad("a name inside is damaged");
            }
            self.size *= 4;
        }
    }
}

impl Zim {
    pub fn open(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let src = if path.to_lowercase().ends_with(".zimaa") {
            // Cut into parts for cards that take no large files.
            let base = &path[..path.len() - 2];
            let names = (b'a'..=b'z').flat_map(|a| (b'a'..=b'z').map(move |b| format!("{base}{}{}", a as char, b as char)));
            Arc::new(Joined::new(names.map_while(|n| vfs.open(&n).ok()).collect()))
        } else {
            vfs.open(path)?
        };
        let head = read_vec(&*src, 0, 80)?;
        if le(&head[..4]) != 0x44D495A {
            return bad("not a ZIM file");
        }
        let (major, minor) = (le(&head[4..6]), le(&head[6..8]));
        if !matches!(major, 5 | 6) {
            return Err(Error::Unsupported(format!("ZIM version {major}.{minor}")));
        }
        let place = |at: usize| le(&head[at..at + 8]);
        let count = |at: usize| le(&head[at..at + 4]) as u32;
        let marks: Vec<u64> = [32, 40, 48, 56, 72].map(place).into();
        let zim = Zim {
            entries: (count(24), place(32)),
            clusters: (count(28), place(48)),
            marks,
            one_space: major == 6 && minor > 0,
            types: vec![],
            meta: Meta::default(),
            about: None,
            cache: Parts::default(),
            src,
        };
        if [zim.entries, zim.clusters].iter().any(|t| t.1.checked_add(t.0 as u64 * 8).is_none_or(|end| end > zim.src.len())) {
            return bad("the file is not complete");
        }
        zim.described(place(56), path)
    }

    fn described(mut self, types: u64, path: &str) -> Result<Self> {
        let data = read_vec(&*self.src, types, LONGEST.min(self.src.len().saturating_sub(types)))?;
        self.types = data.split(|&b| b == 0).take_while(|t| !t.is_empty()).map(|t| String::from_utf8_lossy(t).to_lowercase()).collect();
        let tell = |name: &str| {
            let text = self.file(b'M', name).ok().flatten().unwrap_or_default();
            // Some put pages there.
            if text.len() > 64 << 10 { String::new() } else { String::from_utf8_lossy(&text).trim().to_string() }
        };
        let mut name = tell("Title");
        if name.is_empty() {
            name = base_name(path).into();
        }
        let language = tell("Language");
        // Several are named only where they are mixed.
        let language = if language.contains(',') { String::new() } else { language };
        let long = tell("LongDescription");
        let short = if long.is_empty() { tell("Description") } else { long };
        let about = [short, tell("Creator"), tell("Publisher"), tell("License"), tell("Source"), tell("Date")];
        self.about = told(about.iter().map(String::as_str));
        self.meta = Meta { name, format: "ZIM".into(), from: language.clone(), to: language };
        Ok(self)
    }

    fn reader(&self) -> Reader<'_> {
        Reader { src: &self.src, at: 0, data: vec![], size: 0 }
    }
    fn place(&self, (count, list): (u32, u64), n: u32) -> Result<u64> {
        if n >= count {
            return bad("no such file inside");
        }
        Ok(le(&read_vec(&*self.src, list + n as u64 * 8, 8)?))
    }
    fn entry(&self, n: u32) -> Result<Entry> {
        self.reader().read(self.place(self.entries, n)?)
    }

    fn find(&self, space: u8, path: &str) -> Result<Option<Entry>> {
        let (mut from, mut to) = (0, self.entries.0);
        while from < to {
            let mid = from + (to - from) / 2;
            let e = self.entry(mid)?;
            match (e.space, e.path.as_bytes()).cmp(&(space, path.as_bytes())) {
                std::cmp::Ordering::Equal => return Ok(Some(e)),
                std::cmp::Ordering::Less => from = mid + 1,
                std::cmp::Ordering::Greater => to = mid,
            }
        }
        Ok(None)
    }
    /// The entry that others lead to in the end.
    fn target(&self, mut e: Entry) -> Result<Entry> {
        for _ in 0..8 {
            let To::Entry(n) = e.to else { return Ok(e) };
            e = self.entry(n)?;
        }
        bad("names inside lead to one another")
    }
    fn file(&self, space: u8, path: &str) -> Result<Option<Vec<u8>>> {
        let Some(e) = self.find(space, path)? else { return Ok(None) };
        match self.target(e)?.to {
            To::File { cluster, blob, .. } => self.blob(cluster, blob).map(Some),
            _ => Ok(None),
        }
    }

    fn blob(&self, cluster: u32, blob: u32) -> Result<Vec<u8>> {
        let at = self.place(self.clusters, cluster)?;
        let kind = read_vec(&*self.src, at, 1)?[0];
        let width = if kind & 0x10 != 0 { 8 } else { 4 };
        let row = blob as u64 * width;
        if kind & 15 <= 1 {
            let (from, to) = Self::range(&read_vec(&*self.src, at + 1 + row, 2 * width)?)?;
            return read_vec(&*self.src, at + 1 + from, to - from);
        }
        let data = self.cache.get(cluster as u64, || self.unpack(cluster, at, kind & 15))?;
        let inside = |from: u64, to: u64| data.get(from as usize..to as usize).ok_or(Error::Bad("a file inside is cut".into()));
        let (from, to) = Self::range(inside(row, row + 2 * width)?)?;
        inside(from, to).map(<[u8]>::to_vec)
    }
    /// Where a file begins and where the next one does.
    fn range(b: &[u8]) -> Result<(u64, u64)> {
        let (from, to) = b.split_at(b.len() / 2);
        let (from, to) = (le(from), le(to));
        if from > to { bad("a file inside is damaged") } else { Ok((from, to)) }
    }

    fn unpack(&self, n: u32, at: u64, packing: u8) -> Result<Vec<u8>> {
        // Nothing tells the length, but the next one mostly follows at once.
        let next = self.place(self.clusters, n + 1).ok().filter(|&next| next > at);
        let end = next.or_else(|| self.marks.iter().copied().filter(|&m| m > at).min()).unwrap_or(u64::MAX).min(self.src.len());
        let packed = read_vec(&*self.src, at + 1, (end - at - 1).min(LARGEST))?;
        let mut out = Vec::new();
        match packing {
            4 => {
                let done = lzma_rs::xz_decompress(&mut &packed[..], &mut out);
                // Something else may stand after its end.
                if out.is_empty() {
                    done.or_else(|e| bad(format!("{e:?}")))?;
                }
            }
            5 => {
                let from = ruzstd::decoding::StreamingDecoder::new(&packed[..]).or_else(|e| bad(e.to_string()))?;
                from.take(LARGEST).read_to_end(&mut out)?;
            }
            p => return Err(Error::Unsupported(format!("ZIM compression {p}"))),
        }
        Ok(out)
    }

    fn is_page(&self, kind: u16) -> bool {
        self.types.get(kind as usize).is_some_and(|t| t.starts_with("text/html") || t.starts_with("text/plain"))
    }

    /// Which entries are articles, a bit for each: a site has other pages too.
    fn listed(&self) -> Option<Vec<u8>> {
        let list = self.file(b'X', "listing/titleOrdered/v1").ok()?.filter(|l| !l.is_empty())?;
        let mut bits = vec![0; self.entries.0 as usize / 8 + 1];
        for n in list.chunks_exact(4).map(|n| le(n) as usize) {
            if let Some(b) = bits.get_mut(n / 8) {
                *b |= 1 << (n % 8);
            }
        }
        Some(bits)
    }

    /// Goes through the names of articles. `f` hears whether it is only another name.
    fn names(&self, f: &mut dyn FnMut(&str, (u64, u64), bool)) -> Result<()> {
        let listed = if self.one_space { self.listed() } else { None };
        let is_listed = |n: u32| listed.as_ref().map(|bits| bits.get(n as usize / 8).is_some_and(|b| b >> (n % 8) & 1 == 1));
        let space = if self.one_space { b'C' } else { b'A' };
        let mut reader = self.reader();
        const ROWS: u32 = 64 << 10;
        for first in (0..self.entries.0).step_by(ROWS as usize) {
            let rows = ROWS.min(self.entries.0 - first);
            let places = read_vec(&*self.src, self.entries.1 + first as u64 * 8, rows as u64 * 8)?;
            for (n, place) in (first..).zip(places.chunks_exact(8)) {
                let e = reader.read(le(place))?;
                if e.space != space {
                    continue;
                }
                match e.to {
                    To::File { kind, cluster, .. } if self.is_page(kind) && is_listed(n) != Some(false) => {
                        f(&e.name(), (cluster as u64 + 1, n as u64), false);
                    }
                    To::Entry(to) if is_listed(n) == Some(true) || is_listed(to) != Some(false) => f(&e.name(), (0, to as u64), true),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// The path of a file as links on a page mean it.
    fn split<'a>(&self, path: &'a str) -> (u8, &'a str) {
        match path.split_once('/') {
            Some((space, rest)) if !self.one_space && space.len() == 1 => (space.as_bytes()[0], rest),
            _ => (if self.one_space { b'C' } else { b'A' }, path),
        }
    }

    /// Links lead to words, files are named from the root.
    fn page(&self, html: String, e: &Entry) -> String {
        let path = if self.one_space { e.path.clone() } else { format!("A/{}", e.path) };
        let dir = path.rsplit_once('/').map_or("", |d| d.0);
        // In wikis the title says the same as the path. Elsewhere it has to be looked for.
        let wiki = fold(&e.name()) == fold(&plain_path(&e.path));
        let mut looks = 0;
        let html = with_attributes(&html, |tag, key, value| match (tag, key) {
            ("a" | "area", "href") => {
                let value = value.trim();
                let (link, place) = value.split_once('#').unwrap_or((value, ""));
                if link.is_empty() || leads_out(link) {
                    return Attribute::Same;
                }
                // "Talk:Cat" is a page too.
                let name = url_decode(link.split('?').next().unwrap());
                let to = join(dir, &name);
                let (space, page) = self.split(&to);
                if !mime(page).starts_with("application/") || space == b'I' {
                    // A tap on a picture that leads to a larger one.
                    return Attribute::Gone;
                }
                let mut word = plain_path(page);
                if !wiki && looks < 1000 {
                    looks += 1;
                    if let Ok(Some(e)) = self.find(space, page) {
                        word = e.name();
                    }
                }
                let place = if place.is_empty() { String::new() } else { format!("#{place}") };
                Attribute::New(format!("entry://{}{place}", url_encode(&word)))
            }
            ("script", "src") if is_of_wiki(value) => Attribute::Gone,
            (_, "src" | "poster" | "background") | ("link", "href") => match local_name(value) {
                Some(name) => Attribute::New(url_encode(&join(dir, &name))),
                None => Attribute::Same,
            },
            _ => Attribute::Same,
        });
        with_players(html)
    }
}

/// Styles of MediaWiki leave a place for its menu at the left. The page itself takes that back in the
/// style of its `<body>`, which is lost inside the page of the app.
const WITHOUT_SIDEBAR: &str = "<style>.mw-body{margin:0!important;border:0!important;padding:0!important}</style>";

fn leads_out(link: &str) -> bool {
    let scheme = link.split_once(':').map_or(String::new(), |s| s.0.to_ascii_lowercase());
    link.starts_with("//") || matches!(&*scheme, "http" | "https" | "ftp" | "mailto" | "tel" | "geo" | "irc" | "javascript" | "data" | "magnet")
}

/// The title in the head of a page is no part of the text.
fn without_title(html: &str) -> String {
    match html.split_once("<title").and_then(|(before, rest)| Some((before, rest.split_once("</title>")?.1))) {
        Some((before, after)) => format!("{before}{after}"),
        None => html.into(),
    }
}

/// Scripts of MediaWiki itself, a dozen in each article: they serve its site and do nothing here.
fn is_of_wiki(src: &str) -> bool {
    let src = src.trim_start_matches(['.', '/']);
    ["mw/", "-/mw/", "_mw_/", "-/j/js_modules/"].iter().any(|p| src.starts_with(p))
}

/// Recordings inside the file are played by the app: the page of an article cannot reach them.
fn with_players(html: String) -> String {
    let mut out = String::new();
    let mut rest = &html[..];
    while let Some(at) = rest.find("<audio") {
        let end = rest[at..].find("</audio>").map_or(rest.len(), |n| at + n + 8);
        let element = &rest[at..end];
        let mut names = element.match_indices(" src=\"").filter_map(|(n, s)| element[n + s.len()..].split('"').next());
        out.push_str(&rest[..at]);
        match names.next().filter(|n| !n.contains(':') && !n.starts_with("//")) {
            Some(name) => out.push_str(&format!("<a class=\"snd\" href=\"sound://{name}\" style=\"font-size:1.3em;padding:0 .3em\">▶</a>")),
            None => out.push_str(element),
        }
        rest = &rest[end..];
    }
    out + rest
}

impl Dictionary for Zim {
    fn meta(&self) -> &Meta {
        &self.meta
    }

    fn about(&self) -> Option<String> {
        self.about.clone()
    }

    /// `loc` is a cluster, counted from 1, and the number of the entry, or 0 and the number of the
    /// entry that this one leads to.
    fn scan(&self, sink: &mut dyn Sink) -> Result<()> {
        self.names(&mut |word, loc, _| sink.word(word, loc))
    }

    fn mains(&self, f: &mut dyn FnMut(&str, (u64, u64))) -> Result<bool> {
        self.names(&mut |word, loc, other| if !other { f(word, loc) })?;
        Ok(true)
    }

    fn article(&self, word: &str, (cluster, n): (u64, u64)) -> Result<Article> {
        let e = self.entry(u32::try_from(n).or_else(|_| bad("no such file inside"))?)?;
        if cluster == 0 {
            return Ok(Article::Redirect(self.target(e)?.name()));
        }
        let To::File { cluster, blob, .. } = e.to else { return bad("no such article") };
        let data = self.blob(cluster, blob)?;
        let text = String::from_utf8_lossy(&data);
        let mut html = heads_html(&[word]);
        if !text.contains('<') {
            html.push_str("<div style=\"white-space:pre-wrap\">");
            escape(&mut html, &text);
            return Ok(Article::Html(html + "</div>"));
        }
        // Pages of wikis come with their titles.
        if ["<h1", "<h2", "<h3"].iter().any(|h| text.contains(h)) {
            html.clear();
        }
        html.push_str(&self.page(without_title(&text), &e));
        if html.contains("mw-body") {
            html.push_str(WITHOUT_SIDEBAR);
        }
        Ok(Article::Html(html))
    }

    fn heavy(&self) -> bool {
        true
    }

    fn resource(&self, name: &str) -> Result<Option<Vec<u8>>> {
        let (space, path) = self.split(name);
        self.file(space, path)
    }

    /// The list of types names those that are there.
    fn has_sound(&self) -> bool {
        self.types.iter().any(|t| t.starts_with("audio/") || t.starts_with("application/ogg"))
    }

    fn icon(&self) -> Option<Vec<u8>> {
        let old = || self.file(b'-', "favicon").ok()?;
        self.file(b'M', "Illustration_48x48@1").ok().flatten().or_else(old)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testing::{DirVfs, Words};

    /// From the test files of openZIM: the same book in the old layout, in the new one and in parts.
    #[test]
    fn a_wiki_in_every_layout() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["old.zim", "new.zim"] {
            std::fs::copy(DirVfs::fixtures().0.join("zim").join(name), dir.path().join(name)).unwrap();
        }
        let whole = std::fs::read(dir.path().join("new.zim")).unwrap();
        for (part, end) in whole.chunks(whole.len() / 3 + 1).zip(["aa", "ab", "ac"]) {
            std::fs::write(dir.path().join(format!("parts.zim{end}")), part).unwrap();
        }
        for name in ["old.zim", "parts.zimaa", "new.zim"] {
            let d = Zim::open(&DirVfs(dir.path().into()), name).unwrap();
            assert_eq!((d.meta().name.as_str(), d.meta().from.as_str()), ("Wikibooks", "bel"), "{name}");
            let mut words = Words::default();
            d.scan(&mut words).unwrap();
            // Another name for a page may be the same.
            let loc = |word: &str| words.0.iter().filter(|w| w.0 == word).map(|w| w.1).max().unwrap();
            assert_eq!(words.0.len(), 70, "{name}");
            let Article::Redirect(to) = d.article("Main Page", loc("Main Page")).unwrap() else { panic!() };
            assert_eq!(to, "Першая старонка");
            let Article::Html(html) = d.article(&to, loc(&to)).unwrap() else { panic!() };
            assert!(html.contains("<a href=\"entry://%D0%A7%D0%B0%D1%80%D0%BD%D0%B0%D0%B2%D1%96%D0%BA\" title=\"Чарнавік\""), "{html}");
            assert!(!html.contains("<title"));
            assert!(html.ends_with(WITHOUT_SIDEBAR));
            let style = html.split("rel=\"stylesheet\" href=\"").nth(1).unwrap().split('"').next().unwrap();
            assert!(d.resource(style).unwrap().is_some_and(|css| css.len() > 100), "{style}");
            assert!(d.resource("nothing.css").unwrap().is_none());
            let mut mains = 0;
            assert!(d.mains(&mut |_, _| mains += 1).unwrap());
            assert_eq!(mains, 66);
            assert!(!d.has_sound());
            assert!(d.icon().unwrap().starts_with(b"\x89PNG"));
        }
    }

    #[test]
    fn damaged_files_give_errors() {
        let whole = std::fs::read(DirVfs::fixtures().0.join("zim/new.zim")).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut x = 7u32;
        for n in 0..300 {
            let mut data = whole.clone();
            for _ in 0..20 {
                x = x.wrapping_mul(1664525).wrapping_add(1013904223);
                // Mostly in the header and in the lists.
                let at = x as usize % if n % 2 == 0 { 2000 } else { data.len() };
                data[at] ^= (x >> 24) as u8;
            }
            std::fs::write(dir.path().join("a.zim"), &data[..if n % 5 == 0 { data.len() / 2 } else { data.len() }]).unwrap();
            let Ok(d) = Zim::open(&DirVfs(dir.path().into()), "a.zim") else { continue };
            let mut words = Words::default();
            let _ = d.scan(&mut words);
            words.0.iter().take(5).for_each(|w| _ = d.article(&w.0, w.1));
        }
    }

    #[test]
    fn players_become_buttons() {
        let html = with_players("a<audio controls><source src=\"I/m/b.ogg\"></audio>c<audio src=\"https://x.org/a.ogg\"></audio>".into());
        assert!(html.starts_with("a<a class=\"snd\" href=\"sound://I/m/b.ogg\"") && html.contains("</a>c<audio src"), "{html}");
        assert!(leads_out("https://a.b") && leads_out("mailto:a@b.c") && !leads_out("Talk:Cat"));
    }
}
