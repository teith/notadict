//! dictd: `.index` with base-64 positions, `.dict[.dz]` with plain text.

use super::{base_name, dsl::{escape, heads_html, url_encode}, told, Article, Dictionary, Meta, Sink};
use crate::{bad, engine::Vfs, fold::fold, io, Result, Source};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

pub struct Dictd {
    index: Source,
    dict: Source,
    meta: Meta,
    /// See [`Dictd::wrapped`]: at how many places nothing was found, or [`WHOLE`].
    looks: AtomicU8,
}

/// Lines are as long as they are.
const WHOLE: u8 = u8::MAX;

/// Entries about the dictionary itself.
fn is_service(word: &str) -> bool {
    word.starts_with("00database") || word.starts_with("00-database")
}

fn number(s: &str) -> Option<u64> {
    s.bytes().try_fold(0u64, |v, b| {
        let digit = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        v.checked_mul(64)?.checked_add(digit as u64)
    })
}

/// `word, position, length[, how the word is really written]`
fn line(l: &str) -> Option<(&str, (u64, u64))> {
    let mut parts = l.trim_end_matches('\r').split('\t');
    let (word, at, len) = (parts.next()?, number(parts.next()?)?, number(parts.next()?)?);
    Some((parts.next().filter(|w| !w.is_empty()).unwrap_or(word), (at, len)))
}

/// An entry about the dictionary itself, without its headword.
fn service(index: &Source, dict: &Source, what: &str) -> Result<String> {
    // They sort before everything else.
    let head = io::read_vec(&**index, 0, index.len().min(64 * 1024))?;
    let head = String::from_utf8_lossy(&head);
    let mut all = head.lines().filter_map(line).filter(|(word, _)| is_service(word));
    let Some((_, (at, len))) = all.find(|(word, _)| word.replace('-', "").strip_prefix("00database").is_some_and(|w| w.starts_with(what))) else {
        return Ok(String::new());
    };
    let text = io::read_vec(&**dict, at, len)?;
    let text = String::from_utf8_lossy(&text);
    Ok(text.lines().filter(|l| !is_service(l.trim())).flat_map(|l| [l, "\n"]).collect())
}

impl Dictd {
    pub fn open(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let base = &path[..path.len() - ".index".len()];
        let dict = match vfs.open(&format!("{base}.dict.dz")) {
            Ok(dz) => io::open_gz(dz)?,
            Err(_) => vfs.open(&format!("{base}.dict"))?,
        };
        let index = vfs.open(path)?;
        let mut name = service(&index, &dict, "short")?.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("").to_string();
        if name.is_empty() {
            name = base_name(path).into();
        }
        let meta = Meta { name, format: "dictd".into(), ..Meta::default() };
        Ok(Dictd { index, dict, meta, looks: AtomicU8::new(0) })
    }

    /// Whether lines were broken at some 70 characters, as it was usual. In newer files each line
    /// is as long as it is, and "Synonyms: ..." under a long one does not belong to it. The text
    /// around the first articles that have such a place tells, most of it is unpacked already.
    fn wrapped(&self, at: u64) -> bool {
        let looks = self.looks.load(Relaxed);
        if looks >= 8 {
            return looks != WHOLE;
        }
        let (all, some) = (self.dict.len(), 16 * 1024);
        let from = at.min(all.saturating_sub(some));
        let data = io::read_vec(&*self.dict, from, some.min(all - from)).unwrap_or_default();
        // One of these may stand in any file.
        let long = String::from_utf8_lossy(&data).lines().filter(|l| l.chars().nth(90).is_some()).nth(3).is_some();
        self.looks.store(if long { WHOLE } else { looks + 1 }, Relaxed);
        !long
    }
}

impl Dictionary for Dictd {
    fn meta(&self) -> &Meta {
        &self.meta
    }

    fn about(&self) -> Option<String> {
        let part = |what| service(&self.index, &self.dict, what).unwrap_or_default();
        told([&*part("info"), &*part("url")])
    }

    fn scan(&self, sink: &mut dyn Sink) -> Result<()> {
        let mut found = false;
        io::in_pieces(&*self.index, |data, _, last| {
            // The end of the last line may be yet to come.
            let done = if last { data.len() } else { data.iter().rposition(|&b| b == b'\n').map_or(0, |n| n + 1) };
            for l in data[..done].split(|&b| b == b'\n') {
                let l = String::from_utf8_lossy(l);
                let Some((word, loc)) = line(&l) else { continue };
                found = true;
                if !is_service(word) {
                    sink.word(word, loc);
                }
            }
            Ok(done)
        })?;
        if !found { bad("not a dictd index") } else { Ok(()) }
    }

    fn article(&self, word: &str, (at, len): (u64, u64)) -> Result<Article> {
        let data = io::read_vec(&*self.dict, at, len)?;
        let text = String::from_utf8_lossy(&data);
        let text = text.trim_end();
        // The first line is usually the word again.
        let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
        let (first, rest) = if fold(first) == fold(word) && !rest.is_empty() { (first.trim(), rest) } else { (word, text) };
        let mut html = heads_html(&[first]);
        for (indent, line) in unwrap(rest, || self.wrapped(at)) {
            // No deep indents: phones are narrow.
            html.push_str(&format!("<div class=\"m{}\">", indent.div_ceil(4).min(3)));
            links(&mut html, &line);
            html.push_str("</div>");
        }
        Ok(Article::Html(html))
    }

    fn packed(&self) -> Option<&io::Gzip> {
        io::ReadAt::packed(&*self.dict)
    }
}

/// Puts lines together again that were broken.
fn unwrap(text: &str, broken: impl Fn() -> bool) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    let mut last = 0;
    for l in text.lines() {
        let line = l.trim();
        let first = line.split(' ').next().unwrap_or("");
        let item = first.len() < 5 && first.starts_with(|c: char| c.is_ascii_digit());
        match out.last_mut() {
            // The next word would not have fitted.
            Some((_, prev)) if !line.is_empty() && !item && last + 1 + first.chars().count() > 64 && broken() => {
                prev.push(' ');
                prev.push_str(line);
            }
            _ if line.is_empty() => {}
            _ => out.push((l.len() - l.trim_start().len(), line.to_string())),
        }
        last = l.trim_end().chars().count();
    }
    out
}

/// `{word}` is a link.
fn links(html: &mut String, text: &str) {
    let mut rest = text;
    while let Some((before, tail)) = rest.split_once('{') {
        escape(html, before);
        match tail.split_once('}').filter(|t| !t.0.is_empty() && t.0.len() < 200 && !t.0.contains('{')) {
            Some((target, tail)) => {
                // WordNet marks where an adjective stands: "meaning(a)".
                let word = ["(a)", "(p)", "(ip)"].iter().find_map(|m| target.strip_suffix(m)).unwrap_or(target);
                html.push_str(&format!("<a href=\"entry://{}\">", url_encode(word)));
                escape(html, target);
                html.push_str("</a>");
                rest = tail;
            }
            None => {
                html.push('{');
                rest = tail;
            }
        }
    }
    escape(html, rest);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testing::{DirVfs, Words};

    #[test]
    fn index_and_links() {
        let dir = tempfile::tempdir().unwrap();
        let info = "00-database-short\n     Little Test\n";
        let cat = "cat\n  1: a <pet> that likes to sleep in the sun for hours, see also {big\n     dog}\n  2: a whip\n";
        std::fs::write(dir.path().join("a.dict"), format!("{info}{cat}")).unwrap();
        assert_eq!((info.len(), cat.len()), (35, 95));
        std::fs::write(dir.path().join("a.index"), "00-database-short\tA\tj\ncat\tj\tBf\nkitty\tj\tBA\tKitty\nnonsense\n").unwrap();
        let d = Dictd::open(&DirVfs(dir.path().into()), "a.index").unwrap();
        assert_eq!(d.meta().name, "Little Test");
        let mut words = Words::default();
        d.scan(&mut words).unwrap();
        assert_eq!(words.0, [("cat".to_string(), (35, 95)), ("Kitty".into(), (35, 64))]);
        let Article::Html(h) = d.article("cat", (35, 95)).unwrap() else { panic!() };
        assert_eq!(h, "<div class=\"heads\"><h3>cat</h3></div><div class=\"m1\">1: a &lt;pet&gt; that likes to sleep in the sun for hours, see also <a href=\"entry://big%20dog\">big dog</a></div><div class=\"m1\">2: a whip</div>");
    }

    #[test]
    fn lines_that_were_never_broken() {
        let dir = tempfile::tempdir().unwrap();
        let one = "Abscheu\ndégoût, horreur, répulsion, détestation, exécration, aversion\n   Synonyms: {Ekel}, {Widerwille}\n";
        let long = "eine starke Abneigung gegen jemanden oder etwas, was man wirklich gar nicht leiden kann, und zwar sehr\n";
        let lines = |rest: &str| {
            std::fs::write(dir.path().join("a.dict"), format!("{one}{rest}")).unwrap();
            std::fs::write(dir.path().join("a.index"), "abscheu\tA\tB\n").unwrap();
            let d = Dictd::open(&DirVfs(dir.path().into()), "a.index").unwrap();
            let Article::Html(h) = d.article("Abscheu", (0, one.len() as u64)).unwrap() else { panic!() };
            h.matches("<div class=\"m").count()
        };
        assert_eq!(lines(&long.repeat(4)), 2);
        assert_eq!(lines(long), 1);
    }

    #[test]
    fn adjective_marks() {
        let mut html = String::new();
        links(&mut html, "{aware(p)} {f(x)}");
        assert_eq!(html, "<a href=\"entry://aware\">aware(p)</a> <a href=\"entry://f%28x%29\">f(x)</a>");
    }
}
