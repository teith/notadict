//! Random access to bytes, whatever the platform keeps them in.

use crate::{bad, Result};
use flate2::{Decompress, FlushDecompress};
use miniz_oxide::inflate::{
    core::{decompress, inflate_flags::TINFL_FLAG_HAS_MORE_INPUT, DecompressorOxide},
    TINFLStatus,
};
use std::sync::{Arc, Mutex, OnceLock};

pub trait ReadAt: Send + Sync {
    fn len(&self) -> u64;
    /// Fills `buf` completely or fails.
    fn read_at(&self, pos: u64, buf: &mut [u8]) -> std::io::Result<()>;
    /// This part is going to be read. What has to come from a disk may be on its way until then.
    fn ahead(&self, _part: std::ops::Range<u64>) {}

    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

pub type Source = Arc<dyn ReadAt>;

impl ReadAt for Vec<u8> {
    fn len(&self) -> u64 {
        self.as_slice().len() as u64
    }
    fn read_at(&self, pos: u64, buf: &mut [u8]) -> std::io::Result<()> {
        let from = usize::try_from(pos).unwrap_or(usize::MAX);
        let part = from
            .checked_add(buf.len())
            .and_then(|to| self.get(from..to))
            .ok_or(std::io::ErrorKind::UnexpectedEof)?;
        buf.copy_from_slice(part);
        Ok(())
    }
}

#[cfg(unix)]
impl ReadAt for std::fs::File {
    fn len(&self) -> u64 {
        self.metadata().map(|m| m.len()).unwrap_or(0)
    }
    fn read_at(&self, pos: u64, buf: &mut [u8]) -> std::io::Result<()> {
        std::os::unix::fs::FileExt::read_exact_at(self, buf, pos)
    }
    #[cfg(any(target_os = "linux", target_os = "android"))]
    fn ahead(&self, part: std::ops::Range<u64>) {
        // The system brings no more than this for one question.
        const STEP: u64 = 128 << 10;
        for pos in part.clone().step_by(STEP as usize) {
            let len = STEP.min(part.end - pos);
            // Only an advice: whether it was taken does not matter.
            unsafe { libc::posix_fadvise(std::os::fd::AsRawFd::as_raw_fd(self), pos as _, len as _, libc::POSIX_FADV_WILLNEED) };
        }
    }
}

#[cfg(windows)]
impl ReadAt for std::fs::File {
    fn len(&self) -> u64 {
        self.metadata().map(|m| m.len()).unwrap_or(0)
    }
    fn read_at(&self, mut pos: u64, mut buf: &mut [u8]) -> std::io::Result<()> {
        while !buf.is_empty() {
            let n = std::os::windows::fs::FileExt::seek_read(self, buf, pos)?;
            if n == 0 {
                return Err(std::io::ErrorKind::UnexpectedEof.into());
            }
            pos += n as u64;
            buf = &mut buf[n..];
        }
        Ok(())
    }
}

/// A file that is written from its beginning on, except for a few numbers there.
pub trait Draft: std::io::Write + std::io::Seek {}
impl<T: std::io::Write + std::io::Seek> Draft for T {}

/// A file for what the memory has no room for. Nobody else sees it, and it is gone as soon as
/// nobody holds it, even if the app is killed.
pub trait Scratch: ReadAt {
    fn append(&self, data: &[u8]) -> std::io::Result<()>;
}
#[cfg(unix)]
impl Scratch for std::fs::File {
    fn append(&self, data: &[u8]) -> std::io::Result<()> {
        // `read_at` does not move the place where it writes.
        std::io::Write::write_all(&mut &*self, data)
    }
}

/// Small in tests, so that every kind of file is cut everywhere.
const PIECE: usize = if cfg!(test) { 16 } else { 1 << 20 };

/// Goes through a file without having all of it in the memory. `f` is given a part, where that
/// begins, and whether it is the last one, and tells how much of it is done with. The rest comes
/// again with more after it.
pub fn in_pieces(src: &dyn ReadAt, mut f: impl FnMut(&[u8], u64, bool) -> Result<usize>) -> Result<()> {
    let len = src.len();
    let (mut data, mut at) = (Vec::new(), 0);
    loop {
        let had = data.len();
        let end = at + had as u64;
        // Twice as much each time, or a long article would be looked through again and again.
        let more = (len - end).min(had.max(PIECE) as u64);
        data.resize(had + more as usize, 0);
        src.read_at(end, &mut data[had..])?;
        let last = end + more == len;
        let done = f(&data, at, last)?;
        if last {
            return Ok(());
        }
        data.drain(..done);
        at += done as u64;
    }
}

/// Reads a range after checking it against the file size, so a damaged length
/// field cannot make us allocate gigabytes.
pub fn read_vec(src: &dyn ReadAt, pos: u64, len: u64) -> Result<Vec<u8>> {
    if pos.checked_add(len).is_none_or(|end| end > src.len()) {
        return bad("a block points outside the file");
    }
    let mut buf = vec![0; len as usize];
    src.read_at(pos, &mut buf)?;
    Ok(buf)
}

pub fn read_all(src: &dyn ReadAt) -> Result<Vec<u8>> {
    read_vec(src, 0, src.len())
}

/// Opens `.dz`/`.gz` transparently.
pub fn open_gz(src: Source) -> Result<Source> {
    match DictZip::open(src.clone())? {
        Some(dz) => Ok(Arc::new(dz)),
        None => Ok(Arc::new(Gzip::open(src, 0)?)),
    }
}

/// Where the packed data begins in a gzip member that starts at `pos`.
fn gz_body(src: &dyn ReadAt, pos: u64) -> Result<u64> {
    let head = read_vec(src, pos, src.len().saturating_sub(pos).min(80_000))?;
    if head.len() < 18 || head[..3] != [0x1f, 0x8b, 8] {
        return bad("no gzip signature");
    }
    let flags = head[3];
    let mut p = 10;
    if flags & 4 != 0 {
        p += 2 + u16::from_le_bytes([head[10], head[11]]) as usize;
    }
    for bit in [8u8, 16] {
        if flags & bit != 0 {
            match head.get(p..).and_then(|h| h.iter().position(|&b| b == 0)) {
                Some(n) => p += n + 1,
                None => return bad("gzip header is cut"),
            }
        }
    }
    Ok(pos + p as u64 + if flags & 2 != 0 { 2 } else { 0 })
}

const WINDOW: usize = 32 * 1024;
/// How far apart the places are from which unpacking can start.
const STEP: u64 = 2 << 20;

/// A gzip without a chunk table. The unpacker's state is remembered every
/// [`STEP`] bytes, so that reading at random never starts from the beginning.
/// Checksums are ignored: Babylon files often have wrong ones.
pub struct Gzip {
    src: Source,
    state: Mutex<(Unpacker, Vec<Unpacker>)>,
    len: OnceLock<u64>,
}

#[derive(Clone)]
struct Unpacker {
    inflate: DecompressorOxide,
    /// The last 32 KiB of output, which wrap around.
    window: Vec<u8>,
    input: u64,
    out: u64,
    end: bool,
}

impl Unpacker {
    /// Unpacks a little more, up to the end of the window.
    fn step(&mut self, src: &dyn ReadAt, packed: &mut (u64, Vec<u8>)) -> std::io::Result<()> {
        if !(packed.0..packed.0 + packed.1.len() as u64).contains(&self.input) {
            let n = src.len().saturating_sub(self.input).min(64 * 1024);
            *packed = (self.input, vec![0; n as usize]);
            src.read_at(self.input, &mut packed.1)?;
        }
        let input = &packed.1[(self.input - packed.0) as usize..];
        let more = packed.0 + (packed.1.len() as u64) < src.len();
        let flags = if more { TINFL_FLAG_HAS_MORE_INPUT } else { 0 };
        let at = self.out as usize % WINDOW;
        let (status, read, written) = decompress(&mut self.inflate, input, &mut self.window, at, flags);
        self.input += read as u64;
        self.out += written as u64;
        match status {
            TINFLStatus::Done => {
                // Another member may follow the checksum.
                match gz_body(src, self.input + 8) {
                    Ok(p) => (self.inflate, self.input) = (DecompressorOxide::new(), p),
                    Err(_) => self.end = true,
                }
                Ok(())
            }
            TINFLStatus::NeedsMoreInput | TINFLStatus::HasMoreOutput if read + written > 0 => Ok(()),
            _ => Err(std::io::Error::other("damaged gzip data")),
        }
    }
}

impl Gzip {
    /// Opens the gzip data that begins at `pos` of a file.
    pub fn open(src: Source, pos: u64) -> Result<Self> {
        let first = Unpacker { inflate: DecompressorOxide::new(), window: vec![0; WINDOW], input: gz_body(&*src, pos)?, out: 0, end: false };
        Ok(Gzip { src, state: Mutex::new((first.clone(), vec![first])), len: OnceLock::new() })
    }

    fn advance(&self, now: &mut Unpacker, points: &mut Vec<Unpacker>, packed: &mut (u64, Vec<u8>)) -> std::io::Result<()> {
        now.step(&*self.src, packed)?;
        if now.out >= points.last().unwrap().out + STEP {
            points.push(now.clone());
        }
        Ok(())
    }
}

impl ReadAt for Gzip {
    /// Slow the first time, because everything has to be unpacked.
    fn len(&self) -> u64 {
        *self.len.get_or_init(|| {
            let mut state = self.state.lock().unwrap();
            let (now, points) = &mut *state;
            let last = points.last().unwrap();
            if last.out > now.out {
                *now = last.clone();
            }
            let mut packed = (0, vec![]);
            while !now.end && self.advance(now, points, &mut packed).is_ok() {}
            now.out
        })
    }

    fn read_at(&self, mut pos: u64, mut buf: &mut [u8]) -> std::io::Result<()> {
        let mut state = self.state.lock().unwrap();
        let (now, points) = &mut *state;
        let mut packed = (0, vec![]);
        while !buf.is_empty() {
            if pos < now.out && now.out - pos <= WINDOW as u64 {
                let from = pos as usize % WINDOW;
                let n = buf.len().min((now.out - pos) as usize).min(WINDOW - from);
                buf[..n].copy_from_slice(&now.window[from..from + n]);
                pos += n as u64;
                buf = &mut buf[n..];
                continue;
            }
            let near = &points[points.partition_point(|p| p.out <= pos) - 1];
            if pos < now.out || near.out > now.out {
                *now = near.clone();
            }
            if now.end {
                return Err(std::io::ErrorKind::UnexpectedEof.into());
            }
            self.advance(now, points, &mut packed)?;
        }
        Ok(())
    }
}

struct DictZip {
    src: Source,
    chunk_len: usize,
    /// Start of every compressed chunk, plus the end of the last one.
    offsets: Vec<u64>,
    len: u64,
    cache: Mutex<Vec<(usize, Arc<Vec<u8>>)>>,
}

impl DictZip {
    fn open(src: Source) -> Result<Option<Self>> {
        let size = src.len();
        if size < 20 {
            return bad("gzip file is too short");
        }
        let head = read_vec(&*src, 0, size.min(80_000))?;
        if head[..3] != [0x1f, 0x8b, 8] {
            return bad("no gzip signature");
        }
        let flags = head[3];
        if flags & 4 == 0 {
            return Ok(None);
        }
        let u16_at = |p: usize| -> Result<usize> {
            match head.get(p..p + 2) {
                Some(b) => Ok(u16::from_le_bytes([b[0], b[1]]) as usize),
                None => bad("gzip header is cut"),
            }
        };
        let extra_end = 12 + u16_at(10)?;
        let mut p = 12;
        let mut table = None;
        while p + 4 <= extra_end {
            let len = u16_at(p + 2)?;
            if head.get(p..p + 2) == Some(b"RA") {
                let chunk_len = u16_at(p + 6)?;
                let count = u16_at(p + 8)?;
                let sizes = (0..count)
                    .map(|i| u16_at(p + 10 + i * 2))
                    .collect::<Result<Vec<_>>>()?;
                table = Some((chunk_len, sizes));
            }
            p += 4 + len;
        }
        let Some((chunk_len, sizes)) = table.filter(|t| t.0 > 0) else {
            return Ok(None);
        };
        let mut offsets = vec![gz_body(&*src, 0)?];
        for s in sizes {
            offsets.push(offsets.last().unwrap() + s as u64);
        }
        let mut tail = [0; 4];
        src.read_at(size - 4, &mut tail)?;
        // The size field wraps at 4 GiB, but dictzip cannot exceed 1.8 GiB.
        let len = u32::from_le_bytes(tail) as u64;
        if len > chunk_len as u64 * (offsets.len() as u64 - 1) {
            return bad("dictzip chunk table does not match the size");
        }
        Ok(Some(DictZip { src, chunk_len, offsets, len, cache: Mutex::default() }))
    }

    fn chunk(&self, n: usize) -> std::io::Result<Arc<Vec<u8>>> {
        let mut cache = self.cache.lock().unwrap();
        if let Some(i) = cache.iter().position(|c| c.0 == n) {
            let hit = cache.remove(i);
            cache.push(hit.clone());
            return Ok(hit.1);
        }
        let (from, to) = (self.offsets[n], self.offsets[n + 1]);
        let mut packed = vec![0; (to - from) as usize];
        self.src.read_at(from, &mut packed)?;
        let mut out = Vec::with_capacity(self.chunk_len);
        Decompress::new(false)
            .decompress_vec(&packed, &mut out, FlushDecompress::Sync)
            .map_err(std::io::Error::other)?;
        let out = Arc::new(out);
        if cache.len() >= 4 {
            cache.remove(0);
        }
        cache.push((n, out.clone()));
        Ok(out)
    }
}

impl ReadAt for DictZip {
    fn len(&self) -> u64 {
        self.len
    }
    fn read_at(&self, mut pos: u64, mut buf: &mut [u8]) -> std::io::Result<()> {
        if pos.checked_add(buf.len() as u64).is_none_or(|end| end > self.len) {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        while !buf.is_empty() {
            let chunk = self.chunk((pos / self.chunk_len as u64) as usize)?;
            let from = (pos % self.chunk_len as u64) as usize;
            let part = chunk.get(from..).filter(|p| !p.is_empty()).ok_or(std::io::ErrorKind::UnexpectedEof)?;
            let n = part.len().min(buf.len());
            buf[..n].copy_from_slice(&part[..n]);
            pos += n as u64;
            buf = &mut buf[n..];
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn gzip_at_random() {
        // Noise mixed with repetition, in two members.
        let mut x = 1u32;
        let data: Vec<u8> = (0..9_000_000u32)
            .map(|i| {
                x = x.wrapping_mul(1664525).wrapping_add(1013904223);
                if i / 5000 % 3 == 0 { (x >> 24) as u8 } else { (i % 251) as u8 }
            })
            .collect();
        let mut file = b"head".to_vec();
        for part in [&data[..5_000_000], &data[5_000_000..]] {
            let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            z.write_all(part).unwrap();
            file.extend(z.finish().unwrap());
        }
        file.extend(b"tail that is not gzip");
        let gz = Gzip::open(Arc::new(file), 4).unwrap();
        for at in [8_500_000usize, 10, 4_999_990, 6_300_000, 6_250_000, 0] {
            let mut buf = vec![0; 100_000];
            gz.read_at(at as u64, &mut buf).unwrap();
            assert!(buf == data[at..at + 100_000], "at {at}");
        }
        assert_eq!(gz.len(), data.len() as u64);
        assert!(gz.read_at(data.len() as u64 - 1, &mut [0; 2]).is_err());
        assert_eq!(gz.state.lock().unwrap().1.len(), 5);
    }
}
