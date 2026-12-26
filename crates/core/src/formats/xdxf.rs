//! XDXF: one XML file, `.xdxf[.dz]`, with an `<ar>` for every article. Files are
//! in `.xdxf.files.zip`, in a `.xdxf.files` folder or next to the dictionary.

use super::{base_name, dsl::{escape, heads_html, is_sound, url_encode}, told, Abbreviations, Article, Dictionary, Meta, Sink};
use crate::{bad, engine::Vfs, io, text, Result, Source};

pub struct Xdxf {
    src: Source,
    meta: Meta,
    abbr: Abbreviations,
    /// The markup describes meaning; line ends in it say nothing.
    logical: bool,
    about: Option<String>,
}

/// The next element with one of these names from `from` on: where it starts, where
/// its content starts and ends, and where the text after it starts.
fn element(s: &[u8], names: &[&str], mut from: usize) -> Option<(usize, usize, usize, usize)> {
    loop {
        let at = from + s.get(from..)?.iter().position(|&b| b == b'<')?;
        from = at + 1;
        let tag = &s[at + 1..];
        let Some(name) = names.iter().find(|n| {
            tag.starts_with(n.as_bytes()) && tag.get(n.len()).is_some_and(|c| c.is_ascii_whitespace() || *c == b'>')
        }) else {
            continue;
        };
        let open = at + 1 + tag.iter().position(|&b| b == b'>')? + 1;
        let close = format!("</{name}>");
        let mut end = open;
        while !s[end..].starts_with(close.as_bytes()) {
            end += 1 + s[(end + 1).min(s.len())..].iter().position(|&b| b == b'<')?;
        }
        return Some((at, open, end, end + close.len()));
    }
}

fn inner(s: &[u8], names: &[&str]) -> Option<String> {
    let e = element(s, names, 0)?;
    let t = text::plain(&String::from_utf8_lossy(&s[e.1..e.2]));
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    (!t.is_empty()).then_some(t)
}

/// Every element with one of these names.
fn all<'a>(s: &'a [u8], names: &'a [&str]) -> impl Iterator<Item = &'a [u8]> + 'a {
    let mut from = 0;
    std::iter::from_fn(move || {
        let e = element(s, names, from)?;
        from = e.3;
        Some(&s[e.1..e.2])
    })
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let rest = &tag[tag.find(&format!("{name}="))? + name.len() + 1..];
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    Some(rest[1..].split(quote).next()?.to_string())
}

/// A word without tags, which may stand right inside it.
fn clean(k: &str) -> String {
    let mut parts = k.split('<');
    let mut out = parts.next().unwrap_or("").to_string();
    parts.filter_map(|p| p.split_once('>')).for_each(|p| out.push_str(p.1));
    text::plain(&out).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What a `<k>` stands for: with its optional parts and without them.
fn forms(k: &str) -> Vec<String> {
    let mut out = vec![clean(k)];
    let mut short = k.to_string();
    while let Some((a, b)) = short.find("<opt>").and_then(|a| Some((a, a + short[a..].find("</opt>")?))) {
        short.replace_range(a..b + 6, "");
    }
    let short = clean(&short);
    if !out.contains(&short) {
        out.push(short);
    }
    out.retain(|w| !w.is_empty());
    out
}

impl Xdxf {
    pub fn open(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let mut src = vfs.open(path)?;
        if path.to_lowercase().ends_with(".dz") {
            src = io::open_gz(src)?;
        }
        // Abbreviations are listed before the articles, but mostly there are few or none.
        let mut size = 1 << 15;
        let mut head = io::read_vec(&*src, 0, src.len().min(size))?;
        loop {
            if let Some(e) = element(&head, &["ar"], 0) {
                head.truncate(e.0);
                break;
            }
            if head.len() < size as usize || size == 1 << 20 {
                break;
            }
            size *= 2;
            let more = io::read_vec(&*src, head.len() as u64, src.len().min(size) - head.len() as u64)?;
            head.extend(more);
        }
        let top = String::from_utf8_lossy(&head[..head.len().min(20_000)]).into_owned();
        let Some(root) = top.find("<xdxf").and_then(|n| top[n..].split('>').next()) else {
            return bad("not an XDXF file");
        };
        let mut name = inner(&head, &["full_name", "full_title"]).or_else(|| inner(&head, &["title"])).unwrap_or_default();
        if name.is_empty() {
            // Usually it is `Name of the dictionary/dict.xdxf`.
            name = match (base_name(path), path.rsplit('/').nth(1)) {
                ("dict", Some(dir)) => dir.into(),
                (file, _) => file.into(),
            };
        }
        let mut abbr = Abbreviations::new();
        for def in all(&head, &["abr_def", "abbr_def"]) {
            let Some(full) = inner(def, &["v", "abr_v", "abbr_v"]) else { continue };
            for k in all(def, &["k", "abr_k", "abbr_k"]) {
                abbr.insert(text::plain(&String::from_utf8_lossy(k)).trim().to_string(), full.clone());
            }
        }
        let lang = |name| attribute(root, name).unwrap_or_default();
        let meta = Meta { name, format: "XDXF".into(), from: lang("lang_from"), to: lang("lang_to") };
        // Since revision 34 there is only the logical kind, and nothing says so.
        let logical = match attribute(root, "format") {
            Some(f) => f == "logical",
            None => attribute(root, "revision").and_then(|r| r.trim().parse().ok()).is_some_and(|r: u32| r >= 34),
        };
        let about = element(&head, &["description"], 0).and_then(|e| told([&*String::from_utf8_lossy(&head[e.1..e.2])]));
        Ok(Xdxf { src, meta, abbr, logical, about })
    }
}

impl Dictionary for Xdxf {
    fn meta(&self) -> &Meta {
        &self.meta
    }

    fn about(&self) -> Option<String> {
        self.about.clone()
    }

    /// `loc` is the place of an `<ar>` with its tags.
    fn scan(&self, sink: &mut dyn Sink) -> Result<()> {
        let mut found = false;
        io::in_pieces(&*self.src, |data, start, _| {
            let mut from = 0;
            while let Some((at, open, end, next)) = element(data, &["ar"], from) {
                for k in all(&data[open..end], &["k"]) {
                    for w in forms(&String::from_utf8_lossy(k)) {
                        sink.word(&w, (start + at as u64, (next - at) as u64));
                    }
                }
                from = next;
                found = true;
            }
            Ok(from)
        })?;
        if found { Ok(()) } else { bad("no articles") }
    }

    fn article(&self, word: &str, (at, len): (u64, u64)) -> Result<Article> {
        let data = io::read_vec(&*self.src, at, len)?;
        let Some((_, open, end, _)) = element(&data, &["ar"], 0) else { return bad("no article here") };
        let data = &data[open..end];
        // The words go above the article instead of being its first line.
        let mut heads = Vec::new();
        let mut body = String::new();
        let mut from = 0;
        while let Some((at, open, end, next)) = element(data, &["k"], from) {
            heads.push(clean(&String::from_utf8_lossy(&data[open..end])));
            body.push_str(String::from_utf8_lossy(&data[from..at]).trim());
            from = next;
        }
        body.push_str(&String::from_utf8_lossy(&data[from..]));
        if heads.is_empty() {
            heads.push(word.into());
        }
        let mut html = heads_html(&heads);
        to_html(&mut html, body.trim(), &self.abbr, self.logical);
        Ok(Article::Html(html))
    }

    fn packed(&self) -> Option<&io::Gzip> {
        io::ReadAt::packed(&*self.src)
    }
}

/// How deep block quotes, the indents of visual XDXF, are nested.
fn quote_depth(text: &str) -> usize {
    let (mut depth, mut max) = (0usize, 0);
    for (at, _) in text.match_indices("blockquote") {
        if text[..at].ends_with("</") {
            depth = depth.saturating_sub(1);
        } else if text[..at].ends_with('<') {
            depth += 1;
            max = max.max(depth);
        }
    }
    max
}

/// Leaves out the headword at the start of an article, where the app already
/// shows the same word as the heading.
pub fn without_heading<'a>(text: &'a str, word: &str) -> &'a str {
    text.trim_start()
        .strip_prefix("<k>")
        .and_then(|t| t.split_once("</k>"))
        .filter(|(k, _)| clean(k) == word.trim())
        .map_or(text, |(_, rest)| rest.trim_start())
}

/// What a type of a reference is called in classes of other formats: see `related::labels`.
fn relation(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "syn" => "synonym",
        "ant" => "antonym",
        "hpr" => "hypernym",
        "hpn" => "hyponym",
        "mer" => "meronym",
        "hol" => "holonym",
        "ent" | "rel" => "related",
        "phr" => "phrases",
        "spv" => "see",
        _ => return None,
    })
}

/// XDXF is close to HTML; only its own tags need replacing.
pub fn to_html(out: &mut String, text: &str, abbr: &Abbreviations, logical: bool) {
    if logical {
        out.push_str("<div class=\"xd\">");
    } else {
        // Files converted from DSL may close their indents only at the end of
        // an article, dozens of levels deep. The steps then share a fixed width.
        match quote_depth(text) {
            n if n > 16 => out.push_str(&format!("<div class=\"pre\" style=\"--notadict-step:{:.3}em\">", 9.6 / n as f32)),
            _ => out.push_str("<div class=\"pre\">"),
        }
    }
    let mut rest = text;
    // Meanings inside meanings.
    let mut depth = 0i32;
    // Inside a list of related words: the sign of the last one.
    let mut related: Option<&str> = None;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if rest.starts_with("<!--") {
            rest = rest.split_once("-->").map_or("", |r| r.1);
            continue;
        }
        let Some(end) = rest.find('>') else { break };
        let tag = &rest[1..end];
        rest = &rest[end + 1..];
        let name = tag.trim_start_matches('/').split(|c: char| c == '/' || c.is_whitespace()).next().unwrap_or("");
        let close = tag.starts_with('/');
        match (name, close) {
            ("sr", _) if logical => {
                related = (!close).then_some("");
                out.push_str(if close { "</div>" } else { "<div class=\"sr\">" });
            }
            ("etm" | "categ", _) if logical => out.push_str(match (close, name) {
                (true, _) => "</div>",
                (_, "etm") => "<div class=\"com\">",
                _ => "<div class=\"com categ\">",
            }),
            ("kref" | "iref", false) => {
                if let Some(last) = related {
                    // Signs instead of words: they need no translation.
                    let sign = match attribute(tag, "type").as_deref() {
                        Some("syn") => "=",
                        Some("ant") => "≠",
                        _ => "→",
                    };
                    out.truncate(out.trim_end().len());
                    if sign != last {
                        out.push_str(&format!(" <span class=\"com\">{sign}</span> "));
                    } else {
                        out.push_str(", ");
                    }
                    related = Some(sign);
                }
                let n = rest.find(&format!("</{name}>")).unwrap_or(rest.len());
                let target = match attribute(tag, "href") {
                    Some(url) if name == "iref" => text::plain(&url),
                    _ => format!("entry://{}", url_encode(&clean(&rest[..n]))),
                };
                out.push_str("<a href=\"");
                escape(out, &target);
                match attribute(tag, "type").as_deref().and_then(relation) {
                    Some(kind) => out.push_str(&format!("\" data-rel=\"{kind}\">")),
                    None => out.push_str("\">"),
                }
            }
            ("kref" | "iref", true) => out.push_str("</a>"),
            ("k", false) => out.push_str("<b class=\"k\">"),
            ("k", true) => out.push_str("</b>"),
            ("abr" | "abbr", false) => {
                out.push_str("<span class=\"p\"");
                if let Some(full) = abbr.get(rest.split('<').next().unwrap_or("").trim()) {
                    out.push_str(" title=\"");
                    escape(out, full);
                    out.push('"');
                }
                out.push('>');
            }
            ("tr", false) => out.push_str("<span class=\"t\">"),
            ("gr" | "pos", false) => out.push_str("<span class=\"p\">"),
            ("ex", _) if logical => out.push_str(if close { "</div>" } else { "<div class=\"ex opt\">" }),
            ("ex", false) => out.push_str("<span class=\"ex opt\">"),
            ("co" | "etm" | "categ", false) => out.push_str("<span class=\"com\">"),
            ("abr" | "abbr" | "tr" | "gr" | "pos" | "ex" | "co" | "etm" | "categ", true) => {
                out.push_str("</span>");
                // Parts may follow each other without a space between them.
                if logical && ["<tr", "<gr", "<co", "<abbr", "<deftext"].iter().any(|t| rest.starts_with(t)) {
                    out.push(' ');
                }
            }
            ("ex_orig", false) => out.push_str("<i>"),
            ("ex_orig", true) => out.push_str("</i> "),
            ("def", false) if logical => {
                depth += 1;
                out.push_str(&format!("<section class=\"def d{depth}\">"));
            }
            ("def", true) if logical => {
                depth -= 1;
                out.push_str("</section>");
            }
            ("c", false) => {
                let color = attribute(tag, "c").unwrap_or_default();
                let color: String = color.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '#').collect();
                out.push_str(&if color.is_empty() { "<font class=\"c\">".into() } else { format!("<font color=\"{color}\">") });
            }
            ("c", true) => out.push_str("</font>"),
            ("rref", false) => {
                let n = if tag.ends_with('/') { 0 } else { rest.find("</rref>").unwrap_or(rest.len()) };
                // Since revision 33 the file is in an attribute.
                let file = attribute(tag, "lctn").map_or_else(|| rest[..n].trim().to_string(), |f| text::plain(&f));
                let file = file.as_str();
                if file.is_empty() || attribute(tag, "size").is_some() {
                    // Nothing to show, or a piece of a larger file, which cannot be cut out.
                } else if is_sound(file) {
                    out.push_str(&format!("<a class=\"snd\" href=\"sound://{}\"></a>", url_encode(file)));
                } else {
                    out.push_str(&format!("<img src=\"{}\" alt=\"\">", url_encode(file)));
                }
                rest = &rest[n..];
            }
            ("rref" | "ar" | "def" | "deftext" | "dtrn" | "ex_tran" | "sr" | "nu" | "opt" | "su", _) => {}
            _ => out.push_str(&format!("<{tag}>")),
        }
    }
    out.push_str(rest);
    out.push_str("</div>");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testing::{DirVfs, Words};

    #[test]
    fn tags() {
        let mut s = String::new();
        to_html(&mut s, "<k>a</k> <kref>b &amp; c</kref><br/><c c=\"red\">d</c>", &Abbreviations::new(), false);
        assert_eq!(s, "<div class=\"pre\"><b class=\"k\">a</b> <a href=\"entry://b%20%26%20c\">b &amp; c</a><br/><font color=\"red\">d</font></div>");
    }

    #[test]
    fn revision_34() {
        let dir = tempfile::tempdir().unwrap();
        let file = r#"<?xml version="1.0" encoding="UTF-8" ?>
<xdxf revision="034"><meta_info><full_title>New</full_title></meta_info><lexicon>
<ar><k>home</k><def><tr>həum</tr><gr>n.<rref start="1" size="5" lctn="all.opus"/></gr>
  <def><deftext>A house.</deftext></def>
  <def><deftext>A land.</deftext><categ><kref idref="a1">Society</kref></categ></def>
  <sr>
    <kref type="syn">house</kref>
    <kref type="syn">my
      place</kref>
    <kref type="rel">home-made</kref>
  </sr><rref lctn="home.mp3"/>
</def></ar></lexicon></xdxf>"#;
        std::fs::write(dir.path().join("dict.xdxf"), file).unwrap();
        let d = Xdxf::open(&DirVfs(dir.path().into()), "dict.xdxf").unwrap();
        let mut words = Words::default();
        d.scan(&mut words).unwrap();
        let Article::Html(html) = d.article("", words.0[0].1).unwrap() else { panic!() };
        let html = html.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(
            html,
            "<div class=\"heads\"><h3>home</h3></div><div class=\"xd\"><section class=\"def d1\"><span class=\"t\">həum</span> \
             <span class=\"p\">n.</span> <section class=\"def d2\">A house.</section> <section class=\"def d2\">A land.\
             <div class=\"com categ\"><a href=\"entry://Society\">Society</a></div></section> \
             <div class=\"sr\"> <span class=\"com\">=</span> <a href=\"entry://house\" data-rel=\"synonym\">house</a>, \
             <a href=\"entry://my%20place\" data-rel=\"synonym\">my place</a> <span class=\"com\">→</span> \
             <a href=\"entry://home-made\" data-rel=\"related\">home-made</a> </div><a class=\"snd\" href=\"sound://home.mp3\"></a> </section></div>"
        );
    }

    #[test]
    fn nested_quotes() {
        let html = |n: usize| {
            let mut s = String::new();
            to_html(&mut s, &format!("{}a{}", "<blockquote>".repeat(n), "</blockquote>".repeat(n)), &Abbreviations::new(), false);
            s
        };
        assert!(html(16).starts_with("<div class=\"pre\"><blockquote>"));
        assert!(html(48).starts_with("<div class=\"pre\" style=\"--notadict-step:0.200em\"><blockquote>"));
        assert_eq!(quote_depth(&"<blockquote>a</blockquote>".repeat(20)), 1);
    }

    #[test]
    fn heading_once() {
        assert_eq!(without_heading("<k>a &amp; b</k>\n<b>c</b>", "a & b"), "<b>c</b>");
        assert_eq!(without_heading("<k>go</k>\nc", "went"), "<k>go</k>\nc");
    }

    #[test]
    fn long_head() {
        let dir = tempfile::tempdir().unwrap();
        let abbr: String = (0..3000).map(|i| format!("<abr_def><k>a{i}.</k><v>meaning {i}</v></abr_def>")).collect();
        let file = format!("<xdxf format=\"visual\"><abbreviations>{abbr}</abbreviations><ar><k>a</k><abr>a2999.</abr></ar></xdxf>");
        std::fs::write(dir.path().join("dict.xdxf"), file).unwrap();
        let d = Xdxf::open(&DirVfs(dir.path().into()), "dict.xdxf").unwrap();
        let mut words = Words::default();
        d.scan(&mut words).unwrap();
        let Article::Html(html) = d.article("a", words.0[0].1).unwrap() else { panic!() };
        assert!(html.contains("meaning 2999"), "{html}");
    }

    #[test]
    fn whole_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE xdxf SYSTEM "http://xdxf.sourceforge.net/xdxf_lousy.dtd">
<xdxf lang_from="ENG" lang_to="RUS" format="logical">
<full_name>Little &amp; Test</full_name><description>About <b>it</b></description>
<abbreviations><abr_def><k>n.</k><k>noun</k><v>имя существительное</v></abr_def></abbreviations>
<ar><k>colo<opt>u</opt>r</k>
<def><gr><abr>n.</abr></gr><def>цвет<ex><ex_orig>a colour</ex_orig><ex_tran>цвет</ex_tran></ex></def><def>краска</def></def></ar>
<ar f="x"><k>hue</k><k>tint</k><def><kref>colour</kref> <rref>hue.mp3</rref></def></ar>
</xdxf>"#;
        std::fs::write(dir.path().join("dict.xdxf"), file).unwrap();
        let d = Xdxf::open(&DirVfs(dir.path().into()), "dict.xdxf").unwrap();
        assert_eq!((d.meta().name.as_str(), d.meta().from.as_str()), ("Little & Test", "ENG"));
        let mut words = Words::default();
        d.scan(&mut words).unwrap();
        assert_eq!(words.0.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), ["colour", "color", "hue", "tint"]);
        let html = |n: usize| match d.article("", words.0[n].1).unwrap() {
            Article::Html(h) => h,
            _ => panic!(),
        };
        assert_eq!(
            html(0),
            "<div class=\"heads\"><h3>colour</h3></div><div class=\"xd\"><section class=\"def d1\"><span class=\"p\">\
             <span class=\"p\" title=\"имя существительное\">n.</span></span><section class=\"def d2\">цвет<div class=\"ex opt\">\
             <i>a colour</i> цвет</div></section><section class=\"def d2\">краска</section></section></div>"
        );
        assert!(html(3).starts_with("<div class=\"heads\"><h3>hue</h3><h3>tint</h3></div>"));
        assert!(html(3).ends_with("<a href=\"entry://colour\">colour</a> <a class=\"snd\" href=\"sound://hue.mp3\"></a></section></div>"));
    }
}
