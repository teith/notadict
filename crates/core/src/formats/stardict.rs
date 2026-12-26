//! StarDict: `.ifo` + `.idx[.gz]` + `.dict[.dz]` + optional `.syn`, files in `res/`.

use super::{base_name, dsl::{escape, heads_html, url_encode}, told, xdxf, Abbreviations, Article, Dictionary, Meta, Sink};
use crate::{bad, engine::Vfs, io, Result, Source};
use std::collections::HashMap;

pub struct StarDict {
    idx: Source,
    dict: Source,
    syn: Option<Source>,
    types: String,
    wide: bool,
    meta: Meta,
    abbr: Abbreviations,
    about: Option<String>,
}

impl StarDict {
    pub fn open(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let mut sd = Self::open_file(vfs, path)?;
        if let Ok(a) = Self::open_file(vfs, &format!("{}_abrv.ifo", &path[..path.len() - 4])) {
            sd.abbr = a.as_abbreviations().unwrap_or_default();
        }
        Ok(sd)
    }

    fn as_abbreviations(mut self) -> Result<Abbreviations> {
        // All of them are needed: one question to the system instead of hundreds.
        self.dict = std::sync::Arc::new(io::read_all(&*self.dict)?);
        let data = io::read_all(&*self.idx)?;
        let n = if self.wide { 8 } else { 4 };
        let mut out = Abbreviations::new();
        let mut rest = &data[..];
        while let Some((word, nums)) = record(&mut rest, n + 4) {
            let text = io::read_vec(&*self.dict, be(&nums[..n]), be(&nums[n..]))?;
            out.insert(String::from_utf8_lossy(word).into(), String::from_utf8_lossy(&text).trim_matches(['\0', '\n']).into());
        }
        Ok(out)
    }

    fn open_file(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let text = String::from_utf8_lossy(&io::read_all(&*vfs.open(path)?)?).into_owned();
        if !text.trim_start_matches('\u{feff}').starts_with("StarDict's dict ifo file") {
            return bad("not a StarDict .ifo file");
        }
        let info: HashMap<&str, &str> =
            text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())).collect();
        let base = &path[..path.len() - 4];
        let any = |names: &[&str]| {
            for ext in names {
                if let Ok(s) = vfs.open(&format!("{base}{ext}")) {
                    return if ext.ends_with('z') { io::open_gz(s) } else { Ok(s) };
                }
            }
            bad(format!("{} is missing next to the .ifo file", names[0]))
        };
        // Lists of words are read for the index. Articles do not wait until they are opened.
        let list = |names: &[&str]| {
            for ext in names {
                if let Ok(s) = vfs.later(&format!("{base}{ext}")) {
                    return Ok(if ext.ends_with('z') { std::sync::Arc::new(io::Later::new(move || io::open_gz(s.clone()))) } else { s });
                }
            }
            bad(format!("{} is missing next to the .ifo file", names[0]))
        };
        Ok(StarDict {
            idx: list(&[".idx", ".idx.gz", ".idx.dz"])?,
            dict: any(&[".dict", ".dict.dz"])?,
            syn: list(&[".syn", ".syn.dz"]).ok(),
            types: info.get("sametypesequence").unwrap_or(&"").to_string(),
            wide: info.get("idxoffsetbits") == Some(&"64"),
            meta: Meta {
                name: info.get("bookname").filter(|n| !n.is_empty()).unwrap_or(&base_name(path)).to_string(),
                format: "StarDict".into(),
                ..Meta::default()
            },
            abbr: Abbreviations::new(),
            about: told(["description", "author", "email", "website", "date"].iter().filter_map(|k| info.get(k).copied())),
        })
    }

    /// The list of words without the `.syn` file.
    fn words(&self, f: &mut dyn FnMut(&str, (u64, u64))) -> Result<()> {
        let n = if self.wide { 8 } else { 4 };
        records(&self.idx, n + 4, &mut |word, nums| f(&String::from_utf8_lossy(word), (be(&nums[..n]), be(&nums[n..]))))
    }
}

/// Every string of a file with the `n` bytes after it.
fn records(src: &Source, n: usize, f: &mut dyn FnMut(&[u8], &[u8])) -> Result<()> {
    io::in_pieces(&**src, |data, _, _| {
        let mut rest = data;
        while let Some((word, nums)) = record(&mut rest, n) {
            f(word, nums);
        }
        Ok(data.len() - rest.len())
    })
}

/// Cuts a zero-terminated string and `n` bytes after it.
fn record<'a>(data: &mut &'a [u8], n: usize) -> Option<(&'a [u8], &'a [u8])> {
    let end = data.iter().position(|&b| b == 0)?;
    let (word, tail) = (&data[..end], &data[end + 1..]);
    let nums = tail.get(..n)?;
    *data = &tail[n..];
    Some((word, nums))
}
fn be(b: &[u8]) -> u64 {
    b.iter().fold(0, |v, &b| v << 8 | b as u64)
}

impl Dictionary for StarDict {
    fn meta(&self) -> &Meta {
        &self.meta
    }

    fn about(&self) -> Option<String> {
        self.about.clone()
    }

    fn scan(&self, sink: &mut dyn Sink) -> Result<()> {
        let mut locs = Vec::new();
        self.words(&mut |word, loc| {
            sink.word(word, loc);
            if self.syn.is_some() {
                locs.push(loc);
            }
        })?;
        if let Some(syn) = &self.syn {
            records(syn, 4, &mut |word, num| {
                if let Some(&loc) = locs.get(be(num) as usize) {
                    sink.word(&String::from_utf8_lossy(word), loc);
                }
            })?;
        }
        Ok(())
    }

    /// Forms are in the `.syn` file.
    fn mains(&self, f: &mut dyn FnMut(&str, (u64, u64))) -> Result<bool> {
        if self.syn.is_some() {
            self.words(f)?;
        }
        Ok(self.syn.is_some())
    }

    fn article(&self, word: &str, (at, len): (u64, u64)) -> Result<Article> {
        let data = io::read_vec(&*self.dict, at, len)?;
        let mut rest = &data[..];
        let mut html = heads_html(&[word]);
        let mut types = self.types.chars();
        while !rest.is_empty() {
            // Without a common type list each field starts with its type.
            let (kind, last) = if self.types.is_empty() {
                let k = rest[0] as char;
                rest = &rest[1..];
                (k, false)
            } else {
                match types.next() {
                    Some(k) => (k, types.as_str().is_empty()),
                    None => break,
                }
            };
            let field;
            if last {
                field = rest;
                rest = &[];
            } else if kind.is_uppercase() {
                let Some(n) = rest.get(..4).map(|b| be(b) as usize).filter(|n| n + 4 <= rest.len()) else { break };
                field = &rest[4..4 + n];
                rest = &rest[4 + n..];
            } else {
                let n = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
                field = &rest[..n];
                rest = &rest[(n + 1).min(rest.len())..];
            }
            let text = String::from_utf8_lossy(field);
            let text = text.trim_end_matches('\0');
            match kind {
                'h' => html.push_str(text),
                'x' => xdxf::to_html(&mut html, xdxf::without_heading(text, word), &self.abbr, false),
                'g' => html.push_str(&format!("<div class=\"pre\">{text}</div>")),
                't' => {
                    html.push_str("<div class=\"t\">[");
                    escape(&mut html, text);
                    html.push_str("]</div>");
                }
                'm' | 'l' | 'y' | 'w' | 'k' => {
                    html.push_str("<div class=\"pre\">");
                    escape(&mut html, text);
                    html.push_str("</div>");
                }
                'r' => {
                    for line in text.lines() {
                        match line.split_once(':') {
                            Some(("img", f)) => html.push_str(&format!("<img src=\"{}\" alt=\"\">", url_encode(f))),
                            Some(("snd", f)) => {
                                html.push_str(&format!("<a class=\"snd\" href=\"sound://{}\"></a>", url_encode(f)))
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(Article::Html(html))
    }

    fn packed(&self) -> Option<&io::Gzip> {
        io::ReadAt::packed(&*self.dict)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testing::{DirVfs, Words};

    #[test]
    fn index_synonyms_and_fields() {
        let dir = tempfile::tempdir().unwrap();
        let w = |n: &str, d: &[u8]| std::fs::write(dir.path().join(n), d).unwrap();
        w("a.ifo", b"StarDict's dict ifo file\nversion=2.4.2\nbookname=Test\nauthor=Me\ndescription=Two animals<br>and no more\nsametypesequence=tm\n");
        w("a.dict", "kæt\0a <pet>dɔg\0another".as_bytes());
        let mut idx = Vec::new();
        for (word, at, len) in [("cat", 0u32, 12u32), ("dog", 12, 13)] {
            idx.extend(word.as_bytes());
            idx.push(0);
            idx.extend(at.to_be_bytes());
            idx.extend(len.to_be_bytes());
        }
        w("a.idx", &idx);
        w("a.syn", b"hound\0\0\0\0\x01");
        let d = StarDict::open(&DirVfs(dir.path().into()), "a.ifo").unwrap();
        assert_eq!(d.about().unwrap(), "Two animals\nand no more\nMe");
        let mut words = Words::default();
        d.scan(&mut words).unwrap();
        assert_eq!(words.0, [("cat".into(), (0, 12)), ("dog".into(), (12, 13)), ("hound".to_string(), (12, 13))]);
        let Article::Html(h) = d.article("cat", (0, 12)).unwrap() else { panic!() };
        assert!(h.ends_with("<div class=\"t\">[kæt]</div><div class=\"pre\">a &lt;pet&gt;</div>"), "{h}");
    }
}
