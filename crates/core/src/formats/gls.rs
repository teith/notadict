//! Sources of Babylon glossaries, `.gls[.dz]`: a header, then articles that are
//! separated by blank lines. The first line of an article lists its words, the
//! rest is HTML. Files are kept like those of DSL.

use super::{base_name, dsl::{detect, heads_html, Lines}, told, Article, Dictionary, Meta, Sink};
use crate::{bad, engine::Vfs, io, text, Result, Source};
use encoding_rs::Encoding;

pub struct Gls {
    src: Source,
    enc: &'static Encoding,
    /// Where the first article starts.
    body: u64,
    meta: Meta,
    about: Option<String>,
}

impl Gls {
    pub fn open(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let mut src = vfs.open(path)?;
        if path.to_lowercase().ends_with(".dz") {
            src = io::open_gz(src)?;
        }
        let head = io::read_vec(&*src, 0, src.len().min(64 * 1024))?;
        let (enc, bom) = detect(&head);
        let mut meta = Meta { name: base_name(path).into(), format: "GLS".into(), ..Meta::default() };
        let mut lines = Lines::new(&src, enc, bom);
        let mut found = false;
        let mut about = [const { String::new() }; 3];
        while let Some((_, raw)) = lines.next()? {
            let line = enc.decode_without_bom_handling(&raw).0;
            let Some(line) = line.trim().strip_prefix("###") else {
                if found || line.trim().is_empty() {
                    continue;
                }
                return bad("no GLS header");
            };
            found = true;
            let (key, value) = line.split_once(':').unwrap_or((line, ""));
            let value = value.trim().to_string();
            match key.trim().to_lowercase().as_str() {
                "glossary title" if !value.is_empty() => meta.name = value,
                "description" => about[0] = value,
                "author" => about[1] = value,
                "copyright" => about[2] = value,
                "source language" => meta.from = value,
                "target language" => meta.to = value,
                "glossary section" => break,
                _ => {}
            }
        }
        let body = lines.pos;
        Ok(Gls { src, enc, body, meta, about: told(about.iter().map(String::as_str)) })
    }

    fn decode(&self, raw: &[u8]) -> String {
        self.enc.decode_without_bom_handling(raw).0.into_owned()
    }
}

/// `colour|color`
fn words(line: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in line.split('|') {
        let w = text::plain(w).split_whitespace().collect::<Vec<_>>().join(" ");
        if !w.is_empty() && !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

impl Dictionary for Gls {
    fn meta(&self) -> &Meta {
        &self.meta
    }

    fn about(&self) -> Option<String> {
        self.about.clone()
    }

    /// `loc` is the byte range of an article with its words.
    fn scan(&self, sink: &mut dyn Sink) -> Result<()> {
        let mut lines = Lines::new(&self.src, self.enc, self.body);
        let mut now: Option<(u64, Vec<String>)> = None;
        while let Some((at, raw)) = lines.next()? {
            let line = self.decode(&raw);
            if !line.trim().is_empty() {
                now.get_or_insert_with(|| (at, words(&line)));
            } else if let Some((start, words)) = now.take() {
                words.iter().for_each(|w| sink.word(w, (start, at - start)));
            }
        }
        if let Some((start, words)) = now {
            words.iter().for_each(|w| sink.word(w, (start, lines.pos - start)));
        }
        Ok(())
    }

    fn article(&self, _: &str, (at, len): (u64, u64)) -> Result<Article> {
        if len > 1 << 26 {
            return bad("the article is too long");
        }
        let all = self.decode(&io::read_vec(&*self.src, at, len)?);
        let (first, rest) = all.split_once('\n').unwrap_or((&all, ""));
        let mut html = heads_html(&words(first));
        for line in rest.lines() {
            html.push_str(line.trim_end());
            html.push('\n');
        }
        Ok(Article::Html(html))
    }

    fn packed(&self) -> Option<&io::Gzip> {
        io::ReadAt::packed(&*self.src)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testing::{DirVfs, Words};

    #[test]
    fn words_and_articles() {
        let text = "\r\n### Glossary title:Little Test\r\n### Author:me\r\n### Source language:English\r\n### Target language:Russian\r\n\
                    ### Glossary section:\r\n\r\ncolour|color| hue\r\n<b>цвет</b><br>\r\nкраска\r\n\r\n\r\ncat\r\nкот";
        let dir = tempfile::tempdir().unwrap();
        let wide: Vec<u8> = "\u{feff}".encode_utf16().chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect();
        std::fs::write(dir.path().join("a.gls"), text).unwrap();
        std::fs::write(dir.path().join("b.gls"), wide).unwrap();
        for file in ["a.gls", "b.gls"] {
            let d = Gls::open(&DirVfs(dir.path().into()), file).unwrap();
            assert_eq!(*d.meta(), Meta { name: "Little Test".into(), format: "GLS".into(), from: "English".into(), to: "Russian".into() });
            assert_eq!(d.about().unwrap(), "me");
            let mut found = Words::default();
            d.scan(&mut found).unwrap();
            assert_eq!(found.0.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), ["colour", "color", "hue", "cat"]);
            let Article::Html(h) = d.article("", found.0[0].1).unwrap() else { panic!() };
            assert_eq!(h, "<div class=\"heads\"><h3>colour</h3><h3>color</h3><h3>hue</h3></div><b>цвет</b><br>\nкраска\n");
            let Article::Html(h) = d.article("", found.0[3].1).unwrap() else { panic!() };
            assert_eq!(h, "<div class=\"heads\"><h3>cat</h3></div>кот\n");
        }
    }
}
