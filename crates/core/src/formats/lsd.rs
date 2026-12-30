//! ABBYY Lingvo compiled dictionaries, versions 7, 9 and 11 to x6.
//!
//! Ported from lsd2dsl (MIT licence, see THIRD_PARTY.md). Articles inside are
//! DSL text, so rendering is shared with the DSL format. lsd2dsl starts at
//! version 11; 7 and 9 were worked out from real files: only the header differs.

use super::{
    base_name,
    bits::{bit_len, BitReader, Huffman},
    dsl, resource_key, told, Abbreviations, Article, Dictionary, Meta, Sink,
};
use crate::{bad, engine::Vfs, io::read_vec, Error, Result, Source};
use std::{collections::HashMap, io::Read, sync::OnceLock};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    User,
    /// Lingvo 12 system files: user tables with system articles.
    OldSystem,
    System,
    /// x5 system files, additionally scrambled.
    Scrambled,
    Abbreviations,
}

pub struct Lsd {
    src: Source,
    meta: Meta,
    kind: Kind,
    about_at: u64,
    tables_at: u64,
    articles_at: u64,
    pages_at: u64,
    pages: u32,
    entries: u32,
    files: HashMap<String, (u64, u32)>,
    tables: OnceLock<Tables>,
    abbr: Abbreviations,
    icon: Vec<u8>,
}

struct Tables {
    prefix: Vec<u16>,
    article_syms: Vec<u32>,
    heading_syms: Vec<u32>,
    articles: Huffman,
    headings: Huffman,
    prefix_len: Huffman,
    postfix_len: Huffman,
    max_ref: u32,
}

impl Lsd {
    pub fn open(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let mut lsd = Self::open_file(vfs, path)?;
        if let Ok(a) = Self::open_file(vfs, &format!("{}_abrv.lsd", &path[..path.len() - 4])) {
            lsd.abbr = a.as_abbreviations().unwrap_or_default();
        }
        Ok(lsd)
    }

    fn as_abbreviations(mut self) -> Result<Abbreviations> {
        // All of them are needed: one question to the system instead of hundreds.
        self.src = std::sync::Arc::new(read_vec(&*self.src, 0, self.src.len())?);
        let mut cards = Vec::new();
        self.headings(&mut |h, reference| cards.push((h, reference)))?;
        let mut out = Abbreviations::new();
        for (heading, reference) in cards {
            let text = self.text(reference as u64)?;
            let full = dsl::plain(&text.lines().map(|l| format!(" {l}\n")).collect::<String>());
            dsl::Heading::parse(&heading, None).forms.into_iter().for_each(|f| drop(out.insert(f, full.clone())));
        }
        Ok(out)
    }

    fn open_file(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let src = vfs.open(path)?;
        let mut r = BitReader::new(&*src, 0);
        if r.bytes(8)? != b"LingVo\0\0" {
            return bad("not an LSD file");
        }
        let version = r.u32_le()?;
        let kind = match version {
            0x70000 | 0x90000 | 0x110001 | 0x120001 | 0x132001 | 0x142001 | 0x152001 => Kind::User,
            0x131001 => Kind::OldSystem,
            0x141004 => Kind::System,
            0x151005 => Kind::Scrambled,
            0x145001 | 0x155001 => Kind::Abbreviations,
            v => return Err(Error::Unsupported(format!("LSD version {v:#x}"))),
        };
        r.bytes(8)?;
        let entries = r.u32_le()?;
        let about_at = r.u32_le()? as u64;
        let tables_at = r.u32_le()? as u64;
        let articles_at = r.u32_le()? as u64;
        let pages_at = r.u32_le()? as u64;
        r.bytes(4)?;
        let pages = r.u16_le()? as u32 + 1;
        r.bytes(2)?;
        let (from, to) = (r.u16_le()?, r.u16_le()?);

        let n = r.byte()? as usize;
        let name = String::from_utf16_lossy(&r.text(n)?);
        let (mut icon, mut files) = (Vec::new(), HashMap::new());
        // The rest differs before version 11, and nothing there is needed.
        let old = version < 0x110000;
        if !old {
            for _ in 0..2 {
                let n = r.byte()? as usize;
                r.text(n)?;
            }
            let capitals = r.bits(32)?.swap_bytes();
            let capitals = if capitals > 0x10000 { return bad("header") } else { capitals };
            r.text(capitals as usize)?;
            if version > 0x120000 {
                let n = r.u16_le()? as usize;
                icon = r.bytes(n)?;
            }
            if version > 0x140000 {
                r.bytes(4)?;
            }
            let files_at = r.u32_le()? as u64;
            let data_at = r.u32_le()? as u64;
            files = match version {
                v if v < 0x120000 => HashMap::new(),
                // Headings hold absolute offsets.
                v if v < 0x140000 => read_files(&src, files_at, 0)?,
                _ => read_files(&src, files_at, data_at)?,
            };
        }

        let name = name.trim();
        let meta = Meta {
            name: if name.is_empty() { base_name(path) } else { name }.to_string(),
            format: "LSD".into(),
            from: if old { old_language(from) } else { language(from) },
            to: if old { old_language(to) } else { language(to) },
        };
        Ok(Lsd { src, meta, kind, about_at, tables_at, articles_at, pages_at, pages, entries, files, tables: OnceLock::new(), abbr: Abbreviations::new(), icon })
    }

    fn reader(&self, pos: u64) -> BitReader<'_> {
        BitReader::new(&*self.src, pos)
    }

    fn tables(&self) -> Result<&Tables> {
        if let Some(t) = self.tables.get() {
            return Ok(t);
        }
        let mut r = self.reader(self.tables_at);
        if self.kind == Kind::Scrambled {
            r = r.scrambled();
        }
        let n = r.bits(32)?;
        if n > 0x100000 {
            return bad("prefix is too long");
        }
        let abbr = self.kind == Kind::Abbreviations;
        let prefix = (0..n).map(|_| Ok(r.bits(16)? as u16 ^ if abbr { 0x879a } else { 0 })).collect::<Result<_>>()?;
        let (mut article_syms, mut heading_syms) = (r.symbols()?, r.symbols()?);
        if abbr {
            article_syms.iter_mut().chain(&mut heading_syms).for_each(|s| *s ^= 0x1325);
        }
        let articles = Huffman::read(&mut r)?;
        let headings = Huffman::read(&mut r)?;
        let (prefix_len, postfix_len) = if matches!(self.kind, Kind::System | Kind::Scrambled) {
            let postfix = Huffman::read(&mut r)?;
            r.bits(32)?;
            (Huffman::read(&mut r)?, postfix)
        } else {
            (Huffman::read(&mut r)?, Huffman::read(&mut r)?)
        };
        r.bits(32)?;
        let max_ref = r.bits(32)?;
        let t = Tables { prefix, article_syms, heading_syms, articles, headings, prefix_len, postfix_len, max_ref };
        Ok(self.tables.get_or_init(|| t))
    }

    /// Headwords in DSL notation with references to their articles.
    fn headings(&self, f: &mut dyn FnMut(String, u32)) -> Result<()> {
        let t = self.tables()?;
        for page in 0..self.pages {
            let mut r = self.reader(self.pages_at + 512 * page as u64);
            let leaf = r.bits(1)? == 1;
            r.bits(64)?;
            let count = r.bits(16)?;
            r.align();
            if !leaf {
                continue;
            }
            let mut known: Vec<u16> = Vec::new();
            for _ in 0..count {
                let keep = t.prefix_len.decode(&mut r)? as usize;
                let add = t.postfix_len.decode(&mut r)?;
                known.truncate(keep);
                for _ in 0..add {
                    let sym = t.headings.decode(&mut r)? as usize;
                    match t.heading_syms.get(sym) {
                        Some(&s) => known.push(s as u16),
                        None => return bad("heading symbol"),
                    }
                }
                let reference = r.reference(t.max_ref)?;
                let mut extra = Vec::new();
                if r.bits(1)? == 1 {
                    for _ in 0..r.bits(8)? {
                        extra.push((r.bits(8)?, r.bits(16)? as u16));
                    }
                }
                f(heading_dsl(&known, &extra), reference);
            }
        }
        Ok(())
    }

    fn text(&self, reference: u64) -> Result<String> {
        self.text_at(self.articles_at + reference)
    }
    fn text_at(&self, pos: u64) -> Result<String> {
        let t = self.tables()?;
        let mut r = self.reader(pos);
        if self.kind == Kind::Scrambled {
            r = r.scrambled();
        }
        let mut len = r.bits(16)?;
        if len == 0xffff {
            len = r.bits(32)?;
        }
        if len > 1 << 26 {
            return bad("article is too long");
        }
        let system = matches!(self.kind, Kind::OldSystem | Kind::System | Kind::Scrambled);
        let mut out: Vec<u16> = Vec::new();
        while out.len() < len as usize {
            let i = t.articles.decode(&mut r)? as usize;
            let Some(&sym) = t.article_syms.get(i) else { return bad("article symbol") };
            // A symbol is a character, or a copy from the shared prefix, or a
            // copy from the text decoded so far.
            let code = if !system {
                sym
            } else if sym < 0x80 {
                sym + 0x10000
            } else {
                sym - 0x80
            };
            match code {
                0..=0xffff => out.push(code as u16),
                0x10000..=0x1003f => {
                    let at = r.bits(bit_len(t.prefix.len() as u32))? as usize;
                    let n = (code - 0x10000) as usize + 3;
                    let Some(rest) = t.prefix.get(at..) else { return bad("article reference") };
                    out.extend(&rest[..n.min(rest.len())]);
                }
                _ => {
                    let at = r.bits(bit_len(len))? as usize;
                    let n = (code - 0x1003d) as usize;
                    if at >= out.len() {
                        return bad("article reference");
                    }
                    let end = (at + n).min(out.len());
                    out.extend_from_within(at..end);
                }
            }
        }
        Ok(String::from_utf16_lossy(&out))
    }
}

fn read_files(src: &Source, at: u64, base: u64) -> Result<HashMap<String, (u64, u32)>> {
    let mut r = BitReader::new(&**src, at);
    let mut out = HashMap::new();
    for _ in 0..r.u32_le()? {
        let n = r.byte()? as usize;
        let name = String::from_utf16_lossy(&r.text(n)?);
        let offset = r.u32_le()?;
        r.u32_le()?;
        let full = r.u32_le()?;
        let packed = r.u32_le()?;
        if full > 0 {
            out.insert(resource_key(&name), (base + offset as u64, packed));
        }
    }
    Ok(out)
}

/// Sorted characters are stored compressed; the ones DSL marks as unsorted
/// (`{...}`) come separately with their positions.
fn heading_dsl(sorted: &[u16], extra: &[(u32, u16)]) -> String {
    let (mut sorted, mut extra) = (sorted.iter(), extra.iter().peekable());
    let mut next = |i: u32| match extra.next_if(|e| e.0 == i) {
        Some(e) => Some((e.1, false)),
        None => sorted.next().map(|&c| (c, true)).or_else(|| extra.next().map(|e| (e.1, false))),
    };
    let mut out: Vec<u16> = Vec::new();
    let mut group = false;
    let mut i = 0;
    while let Some((c, is_sorted)) = next(i) {
        let (mut c, mut is_sorted) = (c, is_sorted);
        let escaped = c == b'\\' as u16;
        if escaped {
            i += 1;
            let Some(n) = next(i) else { break };
            (c, is_sorted) = n;
        }
        if group == is_sorted {
            out.push(if is_sorted { b'}' } else { b'{' } as u16);
            group = !is_sorted;
        }
        if escaped {
            out.push(b'\\' as u16);
        }
        out.push(c);
        i += 1;
    }
    if group {
        out.push(b'}' as u16);
    }
    String::from_utf16_lossy(&out)
}

impl Dictionary for Lsd {
    fn meta(&self) -> &Meta {
        &self.meta
    }

    fn icon(&self) -> Option<Vec<u8>> {
        Some(self.icon.clone())
    }

    fn about(&self) -> Option<String> {
        told([&*self.text_at(self.about_at).ok()?])
    }

    fn scan(&self, sink: &mut dyn Sink) -> Result<()> {
        let mut n = 0;
        self.headings(&mut |h, reference| {
            n += 1;
            for form in dsl::Heading::parse(&h, None).forms {
                sink.word(&form, (reference as u64, 0));
            }
        })?;
        if n != self.entries {
            return bad(format!("{n} of {} headwords were read", self.entries));
        }
        Ok(())
    }

    fn article(&self, word: &str, loc: (u64, u64)) -> Result<Article> {
        Ok(Article::Html(dsl::heads_html(&[word]) + &dsl::to_html(&self.text(loc.0)?, word, &self.abbr)))
    }

    fn has_sound(&self) -> bool {
        self.files.keys().any(|name| dsl::is_sound(name))
    }

    fn resource(&self, name: &str) -> Result<Option<Vec<u8>>> {
        let Some(&(at, packed)) = self.files.get(&resource_key(name)) else { return Ok(None) };
        let mut out = Vec::new();
        flate2::read::ZlibDecoder::new(&read_vec(&*self.src, at, packed as u64)?[..]).read_to_end(&mut out)?;
        Ok(Some(out))
    }
}

/// Lingvo's own language ids, before it took those of Windows. Only Russian has
/// been seen in a file; the rest stay unknown rather than guessed.
fn old_language(id: u16) -> String {
    if id == 2 { "Russian" } else { "" }.into()
}

/// Windows language ids. Only the primary language matters here.
fn language(lcid: u16) -> String {
    match lcid & 0x3ff {
        0x01 => "Arabic", 0x02 => "Bulgarian", 0x03 => "Catalan", 0x04 => "Chinese", 0x05 => "Czech",
        0x06 => "Danish", 0x07 => "German", 0x08 => "Greek", 0x09 => "English", 0x0a => "Spanish",
        0x0b => "Finnish", 0x0c => "French", 0x0d => "Hebrew", 0x0e => "Hungarian", 0x0f => "Icelandic",
        0x10 => "Italian", 0x11 => "Japanese", 0x12 => "Korean", 0x13 => "Dutch", 0x14 => "Norwegian",
        0x15 => "Polish", 0x16 => "Portuguese", 0x18 => "Romanian", 0x19 => "Russian", 0x1a => "Croatian",
        0x1b => "Slovak", 0x1c => "Albanian", 0x1d => "Swedish", 0x1f => "Turkish", 0x21 => "Indonesian",
        0x22 => "Ukrainian", 0x23 => "Belarusian", 0x24 => "Slovenian", 0x25 => "Estonian", 0x26 => "Latvian",
        0x27 => "Lithuanian", 0x2b => "Armenian", 0x2c => "Azerbaijani", 0x2d => "Basque", 0x36 => "Afrikaans",
        0x37 => "Georgian", 0x3f => "Kazakh", 0x44 => "Tatar", 0x76 => "Latin",
        _ => "",
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testing::DirVfs;

    fn open(name: &str) -> Lsd {
        Lsd::open(&DirVfs::fixtures(), &format!("lsd/{name}")).unwrap()
    }
    fn headings(d: &Lsd) -> Vec<(String, u32)> {
        let mut out = Vec::new();
        d.headings(&mut |h, r| out.push((h, r))).unwrap();
        out
    }

    #[test]
    fn article_text_and_name() {
        let d = open("test.lsd");
        assert_eq!(d.meta.name, "Country Capital Dictionary [en-en]");
        assert_eq!((d.meta.from.as_str(), d.meta.to.as_str()), ("English", "English"));
        let texts: Vec<_> = headings(&d).iter().map(|h| d.text(h.1 as u64).unwrap()).collect();
        assert_eq!(texts, ["abcd", "aabb33", "1234"]);
    }

    #[test]
    fn headings_in_three_lingvo_versions() {
        for v in ["12", "x3", "x5"] {
            let d = open(&format!("headingsTestDict1_{v}.lsd"));
            let got: Vec<_> = headings(&d).into_iter().map(|h| h.0).collect();
            assert_eq!(got, ["Abc", "Abcde", "Abcdefg", "Abcdefg123", "Abcdefg123ZzzzZ", "anotherone", "Zzxx"], "{v}");
            assert_eq!(d.about().unwrap(), "yjsakfabcdaskdhabbdfjkgh1jkh33jkhj331ddj", "{v}");
            assert_eq!(open(&format!("overlay_{v}.lsd")).about(), None);
        }
    }

    /// The tables, headwords and articles are those of version 12.
    #[test]
    fn lingvo_7_and_9() {
        let mut data = std::fs::read(DirVfs::fixtures().0.join("lsd/headingsTestDict1_12.lsd")).unwrap();
        data[48..52].copy_from_slice(&[2, 0, 2, 0]);
        // Version 9 has two more bytes after the name; nothing past the name may matter.
        let after = 53 + 2 * data[52] as usize;
        data[after..after + 2].copy_from_slice(&[0xff, 0xff]);
        for v in [0x70000u32, 0x90000] {
            data[8..12].copy_from_slice(&v.to_le_bytes());
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join("a.lsd"), &data).unwrap();
            let d = Lsd::open(&DirVfs(dir.path().into()), "a.lsd").unwrap();
            assert_eq!((d.meta.from.as_str(), d.meta.to.as_str()), ("Russian", "Russian"));
            assert_eq!(headings(&d).len(), 7);
            assert_eq!(headings(&d)[1].0, "Abcde");
            assert_eq!(d.about().unwrap(), "yjsakfabcdaskdhabbdfjkgh1jkh33jkhj331ddj");
        }
    }

    #[test]
    fn unsorted_parts() {
        let got: Vec<_> = headings(&open("unsorted_testdict.lsd")).into_iter().map(|h| h.0).collect();
        assert_eq!(
            got,
            [
                r"\[\\{ab}\]", r"\[{ab}\]", r"\[a\~b{cd}ef\]", r"\[ab\{{cd}ef\]", r"\[ab{cd}ef\]", r"\\1ab{cd}\]",
                r"\\2ab{(cd)}\]", r"\\3ab{abcd}", r"ab{cd}ef", r"bb{c\~d}e",
            ]
        );
        let got: Vec<_> = headings(&open("testext.lsd")).into_iter().map(|h| h.0).collect();
        assert_eq!(got, ["Abc {[sub]}e{[/sub]}", "bipolar {(}affective{)} disorder"]);
    }

    #[test]
    fn pictures_inside() {
        for v in ["12", "x3", "x5"] {
            let d = open(&format!("overlay_{v}.lsd"));
            assert_eq!(d.files.len(), 2);
            let want = std::fs::read(DirVfs::fixtures().0.join("lsd/image1.bmp")).unwrap();
            assert!(d.resource("image1.bmp").unwrap() == Some(want), "{v}");
            assert!(d.resource("missing.bmp").unwrap().is_none());
        }
    }

    #[test]
    fn damaged_files_fail_without_panic() {
        let good = std::fs::read(DirVfs::fixtures().0.join("lsd/overlay_x5.lsd")).unwrap();
        let mut seed = 1u32;
        for round in 0..3000 {
            let mut data = good.clone();
            for _ in 0..1 + round % 4 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let i = (seed >> 8) as usize % data.len();
                data[i] = seed as u8;
            }
            struct One(Vec<u8>);
            impl Vfs for One {
                fn list(&self, _: crate::engine::Look) -> Vec<(String, u64)> { vec![] }
                fn open(&self, _: &str) -> Result<Source> { Ok(std::sync::Arc::new(self.0.clone())) }
            }
            let Ok(d) = Lsd::open(&One(data), "x.lsd") else { continue };
            let mut refs = vec![];
            let _ = d.headings(&mut |_, r| refs.push(r));
            for r in refs.iter().take(10) {
                let _ = d.text(*r as u64);
            }
            let _ = d.about();
            let _ = d.resource("image1.bmp");
        }
    }
}
