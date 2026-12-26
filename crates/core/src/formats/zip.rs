//! Just enough ZIP to read files of dictionaries: stored and deflated ones.

use crate::{bad, io::{read_vec, ReadAt}, Error, Result, Source};
use std::io::Read;

use super::resource_key;

/// Files next to a dictionary. Recordings of all its words are a hundred thousand names, so
/// only their hashes are kept, and names are read from the file.
pub struct Zip {
    src: Source,
    dir: u64,
    /// A hash and the place of its record in the directory.
    names: Vec<(u32, u32)>,
}

fn u16_at(b: &[u8], p: usize) -> u64 {
    b.get(p..p + 2).map_or(0, |b| u16::from_le_bytes(b.try_into().unwrap()) as u64)
}
fn u32_at(b: &[u8], p: usize) -> u64 {
    b.get(p..p + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()) as u64)
}
fn u64_at(b: &[u8], p: usize) -> u64 {
    u32_at(b, p) | u32_at(b, p + 4) << 32
}

/// Old archivers wrote names in the DOS code page.
fn decode(name: &[u8]) -> String {
    match std::str::from_utf8(name) {
        Ok(s) => s.to_string(),
        Err(_) => encoding_rs::IBM866.decode(name).0.into_owned(),
    }
}

/// Position and size of the list of files.
pub fn directory(src: &dyn ReadAt) -> Result<(u64, u64)> {
    let size = src.len();
    let tail_at = size.saturating_sub(66_000);
    let tail = read_vec(src, tail_at, size - tail_at)?;
    let Some(e) = tail.windows(4).rposition(|w| w == b"PK\x05\x06") else {
        return bad("no ZIP directory");
    };
    let (len, at) = (u32_at(&tail, e + 12), u32_at(&tail, e + 16));
    if at != 0xffff_ffff && len != 0xffff_ffff {
        return Ok((at, len));
    }
    // ZIP64: the locator sits right before the classic record.
    let Some(l) = e.checked_sub(20).filter(|&l| tail[l..].starts_with(b"PK\x06\x07")) else {
        return bad("no ZIP64 directory");
    };
    let rec = read_vec(src, u64_at(&tail, l + 8), 56)?;
    Ok((u64_at(&rec, 48), u64_at(&rec, 40)))
}

/// What the directory says about one file.
struct Record<'a> {
    name: &'a [u8],
    loc: (u64, u64),
    /// Its own length.
    len: usize,
}

/// None at the end of the directory. A record without what follows its name and place will do.
fn record(dir: &[u8]) -> Result<Option<Record<'_>>> {
    if !dir.starts_with(b"PK\x01\x02") {
        return Ok(None);
    }
    let (mut packed, full, mut at) = (u32_at(dir, 20), u32_at(dir, 24), u32_at(dir, 42));
    let (n, x, c) = (u16_at(dir, 28) as usize, u16_at(dir, 30) as usize, u16_at(dir, 32) as usize);
    let (Some(name), Some(extra)) = (dir.get(46..46 + n), dir.get(46 + n..46 + n + x)) else {
        return bad("ZIP directory is cut");
    };
    let mut q = 0;
    while q + 4 <= extra.len() {
        if u16_at(extra, q) == 1 {
            let mut v = q + 4 + if full == 0xffff_ffff { 8 } else { 0 };
            if packed == 0xffff_ffff {
                packed = u64_at(extra, v);
                v += 8;
            }
            if at == 0xffff_ffff {
                at = u64_at(extra, v);
            }
        }
        q += 4 + u16_at(extra, q + 2) as usize;
    }
    Ok(Some(Record { name, loc: (at, packed), len: 46 + n + x + c }))
}

/// Calls `f` with every record and its place in the directory.
fn records(dir: &[u8], mut f: impl FnMut(usize, Record)) -> Result<()> {
    let mut p = 0;
    while let Some(r) = record(&dir[p.min(dir.len())..])? {
        let at = p;
        p += r.len;
        f(at, r);
    }
    Ok(())
}

/// Calls `f` with the name and place of every file.
pub fn list(src: &dyn ReadAt, mut f: impl FnMut(&str, (u64, u64))) -> Result<()> {
    let (at, len) = directory(src)?;
    records(&read_vec(src, at, len)?, |_, r| f(&decode(r.name), r.loc))
}

/// The name of the file that is kept at a place.
pub fn name_at(src: &dyn ReadAt, at: u64) -> Result<String> {
    let head = read_vec(src, at, 30)?;
    Ok(decode(&read_vec(src, at + 30, u16_at(&head, 26))?))
}

pub fn unpack(src: &dyn ReadAt, (at, packed): (u64, u64)) -> Result<Vec<u8>> {
    let head = read_vec(src, at, 30)?;
    let data = read_vec(src, at + 30 + u16_at(&head, 26) + u16_at(&head, 28), packed)?;
    match u16_at(&head, 8) {
        0 => Ok(data),
        8 => {
            let mut out = Vec::new();
            flate2::read::DeflateDecoder::new(&data[..]).read_to_end(&mut out)?;
            Ok(out)
        }
        m => Err(Error::Unsupported(format!("ZIP compression {m}"))),
    }
}

/// Of a name the way [`resource_key`] makes it.
fn hash(name: &[u8]) -> u32 {
    let fnv = |h: u32, b: u8| (h ^ b as u32).wrapping_mul(0x0100_0193);
    if !name.is_ascii() {
        return resource_key(&decode(name)).bytes().fold(0x811c_9dc5, fnv);
    }
    let plain = name.iter().map(|&b| if b == b'\\' { b'/' } else { b.to_ascii_lowercase() });
    plain.skip_while(|b| matches!(b, b'.' | b'/')).fold(0x811c_9dc5, fnv)
}

impl Zip {
    pub fn open(src: Source) -> Result<Self> {
        let (dir, len) = directory(&*src)?;
        if len > u32::MAX as u64 {
            return bad("too many files in the ZIP");
        }
        let mut names = Vec::new();
        records(&read_vec(&*src, dir, len)?, |at, r| names.push((hash(r.name), at as u32)))?;
        names.sort_unstable();
        Ok(Zip { src, dir, names })
    }

    pub fn read(&self, key: &str) -> Result<Option<Vec<u8>>> {
        let hash = hash(key.as_bytes());
        let (from, to) = (self.names.partition_point(|n| n.0 < hash), self.names.partition_point(|n| n.0 <= hash));
        // A file may have been put there once more: the last one is the right one.
        for (_, at) in self.names[from..to].iter().rev() {
            let at = self.dir + *at as u64;
            let head = read_vec(&*self.src, at, 46)?;
            let head = read_vec(&*self.src, at, 46 + u16_at(&head, 28) + u16_at(&head, 30))?;
            match record(&head)? {
                Some(r) if resource_key(&decode(r.name)) == key => return unpack(&*self.src, r.loc).map(Some),
                _ => {}
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// An archive of stored files.
    fn pack(files: &[(&[u8], &[u8])]) -> Vec<u8> {
        let (mut out, mut dir) = (Vec::new(), Vec::new());
        for (name, data) in files {
            let sizes = [(data.len() as u32).to_le_bytes(), (data.len() as u32).to_le_bytes()].concat();
            let lens = [name.len() as u8, 0, 0, 0];
            dir.extend([&b"PK\x01\x02"[..], &[0; 16], &sizes, &lens, &[0; 10], &(out.len() as u32).to_le_bytes(), name].concat());
            out.extend([&b"PK\x03\x04"[..], &[0; 14], &sizes, &lens, name, data].concat());
        }
        let end = [&b"PK\x05\x06"[..], &[0; 8], &(dir.len() as u32).to_le_bytes(), &(out.len() as u32).to_le_bytes(), &[0; 2]].concat();
        [out, dir, end].concat()
    }

    #[test]
    fn names() {
        let dos = encoding_rs::IBM866.encode("ЁЛКА.wav").0;
        let data = pack(&[(b"Audio\\House.WAV", b"1"), (b"a.css", b"old"), ("Ёж.wav".as_bytes(), b"2"), (&dos, b"3"), (b"a.css", b"new"), (b"./b.css", b"4")]);
        let zip = Zip::open(Arc::new(data.clone())).unwrap();
        let read = |name: &str| zip.read(&resource_key(name)).unwrap().map(|d| String::from_utf8(d).unwrap());
        for (name, text) in [("audio/house.wav", "1"), ("ёж.WAV", "2"), ("ёлка.wav", "3"), ("a.css", "new"), ("b.css", "4")] {
            assert_eq!(read(name).as_deref(), Some(text), "{name}");
        }
        assert_eq!(read("house.wav"), None);
        let mut all = Vec::new();
        list(&data, |name, _| all.push(name.to_string())).unwrap();
        assert_eq!(all, ["Audio\\House.WAV", "a.css", "Ёж.wav", "ЁЛКА.wav", "a.css", "./b.css"]);
    }
}
