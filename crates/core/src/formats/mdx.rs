//! MDict `.mdx` articles and `.mdd` resources, engine versions 1.x and 2.x.

use super::{base_name, resource_key, told, Article, Dictionary, Meta, Sink};
use crate::{bad, engine::Vfs, io::read_vec, Error, Result, Source};
use encoding_rs::{Encoding, BIG5, GB18030, UTF_16LE, UTF_8};
use ripemd::{Digest, Ripemd128};
use std::{
    collections::HashMap,
    io::Read,
    sync::{Arc, Mutex, OnceLock},
};

/// The container shared by both file types.
struct Container {
    src: Source,
    attrs: HashMap<String, String>,
    enc: &'static Encoding,
    v2: bool,
    encrypted_index: bool,
    keys_at: u64,
    /// Packed position and unpacked position of every record block, and the end.
    blocks: Vec<(u64, u64)>,
    cache: Mutex<crate::io::Parts>,
}

/// Sequential big-endian fields whose width depends on the version.
struct Fields<'a> {
    data: &'a [u8],
    v2: bool,
}
impl<'a> Fields<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if n > self.data.len() {
            return bad("MDict section is cut");
        }
        let (a, b) = self.data.split_at(n);
        self.data = b;
        Ok(a)
    }
    fn be(&mut self, n: usize) -> Result<u64> {
        Ok(self.take(n)?.iter().fold(0, |v, &b| v << 8 | b as u64))
    }
    fn num(&mut self) -> Result<u64> {
        self.be(if self.v2 { 8 } else { 4 })
    }
}

impl Container {
    fn open(src: Source, is_mdd: bool) -> Result<Self> {
        let len = read_vec(&*src, 0, 4)?.iter().fold(0, |v, &b| v << 8 | b as u64);
        if len > 1 << 24 {
            return bad("not an MDict file");
        }
        let head = UTF_16LE.decode_without_bom_handling(&read_vec(&*src, 4, len)?).0.into_owned();
        let attrs = attributes(&head);
        let get = |k: &str| attrs.get(k).map_or("", String::as_str);
        let version: f32 = get("generatedbyengineversion").trim().parse().unwrap_or(0.0);
        if version >= 3.0 {
            return Err(Error::Unsupported("MDict 3.0 files".into()));
        }
        if version < 1.0 {
            return bad("not an MDict file");
        }
        let v2 = version >= 2.0;
        let encrypted = match get("encrypted") {
            "" | "No" => 0,
            "Yes" => 1,
            n => n.parse::<u32>().unwrap_or(0),
        };
        if encrypted & 1 != 0 {
            return Err(Error::Unsupported("the dictionary is locked with a registration key".into()));
        }
        let enc = match get("encoding").to_uppercase().as_str() {
            _ if is_mdd => UTF_16LE,
            "" | "UTF-8" | "UTF8" => UTF_8,
            "UTF-16" | "UTF16" => UTF_16LE,
            "GBK" | "GB2312" | "GB18030" => GB18030,
            "BIG5" => BIG5,
            e => Encoding::for_label(e.as_bytes()).ok_or(Error::Unsupported(format!("encoding {e}")))?,
        };
        let mut c = Container {
            src,
            attrs,
            enc,
            v2,
            encrypted_index: encrypted & 2 != 0,
            keys_at: 4 + len + 4,
            blocks: vec![],
            cache: Mutex::default(),
        };
        c.read_blocks()?;
        Ok(c)
    }

    /// Sizes of the key section: blocks, unpacked index, packed index, keys.
    fn key_head(&self) -> Result<(u64, u64, u64, u64, u64)> {
        let size = if self.v2 { 44 } else { 16 };
        let head = read_vec(&*self.src, self.keys_at, size)?;
        let mut f = Fields { data: &head, v2: self.v2 };
        let (blocks, _entries) = (f.num()?, f.num()?);
        let unpacked = if self.v2 { f.num()? } else { 0 };
        Ok((self.keys_at + size, blocks, unpacked, f.num()?, f.num()?))
    }

    fn read_blocks(&mut self) -> Result<()> {
        let (at, _, _, info, keys) = self.key_head()?;
        let at = at.saturating_add(info).saturating_add(keys);
        let size = if self.v2 { 32 } else { 16 };
        let head = read_vec(&*self.src, at, size)?;
        let mut f = Fields { data: &head, v2: self.v2 };
        let (count, _entries, info, _) = (f.num()?, f.num()?, f.num()?, f.num()?);
        let info_data = read_vec(&*self.src, at + size, info)?;
        let mut f = Fields { data: &info_data, v2: self.v2 };
        let (mut packed, mut full) = (at + size + info, 0u64);
        self.blocks.push((packed, full));
        for _ in 0..count {
            packed = packed.saturating_add(f.num()?);
            full = full.saturating_add(f.num()?);
            self.blocks.push((packed, full));
        }
        Ok(())
    }

    /// Calls `f` with every key and the range of its record.
    fn keys(&self, f: &mut dyn FnMut(&str, (u64, u64))) -> Result<()> {
        let (at, count, unpacked, info_len, _) = self.key_head()?;
        let mut info = read_vec(&*self.src, at, info_len)?;
        if self.v2 {
            if self.encrypted_index && info.len() > 8 {
                decrypt_index(&mut info);
            }
            info = unpack(&info, unpacked)?;
        }
        let unit = if self.enc == UTF_16LE { 2 } else { 1 };
        let mut fields = Fields { data: &info, v2: self.v2 };
        let mut pos = at + info_len;
        let mut last: Option<(String, u64)> = None;
        for _ in 0..count {
            fields.num()?;
            for _ in 0..2 {
                // First and last key of the block, not needed for a full scan.
                let n = fields.be(if self.v2 { 2 } else { 1 })? as usize;
                fields.take((n + self.v2 as usize) * unit)?;
            }
            let (packed, full) = (fields.num()?, fields.num()?);
            let block = unpack(&read_vec(&*self.src, pos, packed)?, full)?;
            pos += packed;
            let mut keys = Fields { data: &block, v2: self.v2 };
            while !keys.data.is_empty() {
                let offset = keys.num()?;
                let end = keys
                    .data
                    .chunks_exact(unit)
                    .position(|c| c.iter().all(|&b| b == 0))
                    .map_or(keys.data.len(), |n| n * unit);
                let key = self.enc.decode_without_bom_handling(keys.take(end)?).0.into_owned();
                keys.take(unit.min(keys.data.len()))?;
                if let Some((k, from)) = last.replace((key, offset)) {
                    f(&k, (from, offset.saturating_sub(from)));
                }
            }
        }
        if let Some((k, from)) = last {
            f(&k, (from, self.blocks.last().unwrap().1.saturating_sub(from)));
        }
        Ok(())
    }

    fn block(&self, n: usize) -> Result<Arc<Vec<u8>>> {
        self.cache.lock().unwrap().get(n as u64, || {
            let (a, b) = (self.blocks[n], self.blocks[n + 1]);
            unpack(&read_vec(&*self.src, a.0, b.0 - a.0)?, b.1 - a.1)
        })
    }

    fn record(&self, (at, len): (u64, u64)) -> Result<Vec<u8>> {
        let end = at.saturating_add(len);
        if end > self.blocks.last().unwrap().1 {
            return bad("record is outside the file");
        }
        let mut out = Vec::new();
        let mut n = self.blocks.partition_point(|b| b.1 <= at).saturating_sub(1);
        let mut pos = at;
        while pos < end {
            let start = self.blocks[n].1;
            let data = self.block(n)?;
            let from = (pos - start) as usize;
            let to = ((end - start) as usize).min(data.len());
            let Some(part) = data.get(from..to) else { return bad("record is outside its block") };
            out.extend(part);
            pos = self.blocks[n + 1].1;
            n += 1;
        }
        Ok(out)
    }
}

/// The key comes from the checksum stored next to the data, so this hides the
/// index from a hex editor and nothing more.
fn decrypt_index(info: &mut [u8]) {
    let mut h = Ripemd128::new();
    h.update(&info[4..8]);
    h.update([0x95, 0x36, 0, 0]);
    let key = h.finalize();
    let mut prev = 0x36;
    for (i, b) in info[8..].iter_mut().enumerate() {
        let c = *b;
        *b = c.rotate_left(4) ^ prev ^ i as u8 ^ key[i % 16];
        prev = c;
    }
}

fn unpack(block: &[u8], full: u64) -> Result<Vec<u8>> {
    if block.len() < 8 || full > 1 << 30 {
        return bad("compressed block");
    }
    let (kind, data) = (block[0], &block[8..]);
    let out = match kind {
        0 => data.to_vec(),
        1 => {
            let mut out = vec![0; full as usize];
            let n = lzokay::decompress::decompress(data, &mut out).or_else(|_| bad("LZO block"))?;
            out.truncate(n);
            out
        }
        2 => {
            let mut out = Vec::new();
            flate2::read::ZlibDecoder::new(data).take(full + 1).read_to_end(&mut out)?;
            out
        }
        k => return Err(Error::Unsupported(format!("compression {k}"))),
    };
    if out.len() as u64 != full {
        return bad("compressed block has a wrong size");
    }
    Ok(out)
}

/// Attributes of the only tag in the header, with lowercase names.
fn attributes(xml: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut rest = xml;
    while let Some((left, tail)) = rest.split_once("=\"") {
        let name = left.rsplit(|c: char| c.is_whitespace() || c == '<').next().unwrap_or("");
        let Some((value, tail)) = tail.split_once('"') else { break };
        out.insert(name.to_lowercase(), unescape(value));
        rest = tail;
    }
    out
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some((before, tail)) = rest.split_once('&') {
        out.push_str(before);
        (out, rest) = match crate::text::entity(tail) {
            Some((c, after)) => (out + c.encode_utf8(&mut [0; 4]), after),
            None => (out + "&", tail),
        };
    }
    out + rest
}

#[test]
fn entities_in_the_header() {
    assert_eq!(unescape("Learner&#x27;s &lt;b&gt; &amp;lt; R&D"), "Learner's <b> &lt; R&D");
}

/// Pictures, sounds and styles. There may be gigabytes of them in several files, and a text does not wait for them.
struct Volume {
    file: Source,
    open: OnceLock<Container>,
}
impl Volume {
    fn get(&self) -> Result<&Container> {
        if self.open.get().is_none() {
            let _ = self.open.set(Container::open(self.file.clone(), true)?);
        }
        Ok(self.open.get().unwrap())
    }
}

pub struct Mdx {
    mdx: Container,
    /// `name.mdd`, `name.1.mdd` and so on.
    mdd: Vec<Volume>,
    styles: HashMap<String, (String, String)>,
    meta: Meta,
}

/// The volume number shares a word with the position of a resource.
const VOLUME: u32 = 48;

impl Mdx {
    pub fn open(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let mdx = Container::open(vfs.open(path)?, false)?;
        let stem = &path[..path.len() - 4];
        let mut mdd = Vec::new();
        for i in 0..100 {
            let name = if i == 0 { format!("{stem}.mdd") } else { format!("{stem}.{i}.mdd") };
            match vfs.later(&name) {
                Ok(file) => mdd.push(Volume { file, open: OnceLock::new() }),
                Err(_) if i == 0 => {}
                Err(_) => break,
            }
        }
        // Triples of lines: number, text before, text after.
        let sheet = mdx.attrs.get("stylesheet").cloned().unwrap_or_default();
        let lines: Vec<&str> = sheet.lines().collect();
        let styles = lines
            .chunks(3)
            .filter(|c| c.len() >= 2)
            .map(|c| (c[0].trim().to_string(), (c[1].to_string(), c.get(2).unwrap_or(&"").to_string())))
            .collect();
        // Some makers of dictionaries escape it twice.
        let title = mdx.attrs.get("title").map_or(String::new(), |t| unescape(t.trim()));
        let name = if title.is_empty() || title.starts_with("Title (No HTML") { base_name(path) } else { &title };
        let meta = Meta { name: name.into(), format: "MDX".into(), ..Meta::default() };
        Ok(Mdx { mdx, mdd, styles, meta })
    }

    /// Replaces the `` `1` `` marks of compact dictionaries. A mark lasts until
    /// the next one.
    fn apply_styles(&self, text: &str) -> String {
        if self.styles.is_empty() {
            return text.to_string();
        }
        let mut out = String::with_capacity(text.len() * 2);
        let mut end = "";
        let mut rest = text;
        while let Some(at) = rest.find('`') {
            out.push_str(&rest[..at]);
            let tail = &rest[at + 1..];
            match tail.find('`').map(|n| (&tail[..n], &tail[n + 1..])) {
                Some((id, after)) if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) => {
                    out.push_str(end);
                    end = "";
                    if let Some((a, b)) = self.styles.get(id) {
                        out.push_str(a);
                        end = b;
                    }
                    rest = after;
                }
                _ => {
                    out.push('`');
                    rest = tail;
                }
            }
        }
        out.push_str(rest);
        out.push_str(end);
        out
    }
}

impl Dictionary for Mdx {
    fn meta(&self) -> &Meta {
        &self.meta
    }

    fn about(&self) -> Option<String> {
        // Some makers of dictionaries escape it twice.
        let text = unescape(self.mdx.attrs.get("description")?);
        // What MdxBuilder writes when nobody has filled it in.
        told([&*text]).filter(|t| !t.starts_with("Paste the description of this product"))
    }

    fn scan(&self, sink: &mut dyn Sink) -> Result<()> {
        self.mdx.keys(&mut |k, loc| sink.word(k.trim(), loc))?;
        for (i, m) in self.mdd.iter().enumerate() {
            m.get()?.keys(&mut |k, (at, len)| sink.resource(&resource_key(k), ((i as u64) << VOLUME | at, len)))?;
        }
        Ok(())
    }

    fn article(&self, _word: &str, loc: (u64, u64)) -> Result<Article> {
        let raw = self.mdx.record(loc)?;
        let text = self.mdx.enc.decode_without_bom_handling(&raw).0;
        let text = text.trim_end_matches(['\0', '\r', '\n']);
        if let Some(target) = text.trim_start().strip_prefix("@@@LINK=") {
            return Ok(Article::Redirect(target.trim().to_string()));
        }
        Ok(Article::Html(self.apply_styles(text)))
    }

    fn resource_at(&self, (at, len): (u64, u64)) -> Result<Vec<u8>> {
        match self.mdd.get((at >> VOLUME) as usize) {
            Some(m) => m.get()?.record((at & ((1 << VOLUME) - 1), len)),
            None => bad("no such volume"),
        }
    }
}
