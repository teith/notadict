//! Random access to bytes, whatever the platform keeps them in.

use crate::{bad, Error, Result};
use flate2::{Decompress, FlushDecompress};
use miniz_oxide::{
    deflate::compress_to_vec,
    inflate::{
        core::{decompress, inflate_flags::*, BlockBoundaryState, DecompressorOxide},
        TINFLStatus,
    },
};
use std::sync::{
    atomic::{AtomicUsize, Ordering::Relaxed},
    Arc, Mutex, MutexGuard, OnceLock, PoisonError,
};

pub trait ReadAt: Send + Sync {
    fn len(&self) -> u64;
    /// Fills `buf` completely or fails.
    fn read_at(&self, pos: u64, buf: &mut [u8]) -> std::io::Result<()>;
    /// This part is going to be read. What has to come from a disk may be on its way until then.
    fn ahead(&self, _part: std::ops::Range<u64>) {}
    /// When everything before a place has to be unpacked to read what is there.
    fn packed(&self) -> Option<&Gzip> {
        None
    }
    /// What an earlier run has found out about this file, see [`Gzip::places`].
    fn places(&self) -> Option<Source> {
        None
    }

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

/// Something that is opened when it is read for the first time: on Android that takes long.
pub struct Later<F> {
    open: F,
    there: OnceLock<Source>,
}
impl<F: Fn() -> Result<Source> + Send + Sync> Later<F> {
    pub fn new(open: F) -> Self {
        Later { open, there: OnceLock::new() }
    }
    fn there(&self) -> std::io::Result<&Source> {
        if self.there.get().is_none() {
            let _ = self.there.set((self.open)().map_err(|e| match e {
                Error::Io(e) => e,
                e => std::io::Error::other(e.to_string()),
            })?);
        }
        Ok(self.there.get().unwrap())
    }
}
impl<F: Fn() -> Result<Source> + Send + Sync> ReadAt for Later<F> {
    /// Whoever goes on to read hears why there is nothing.
    fn len(&self) -> u64 {
        self.there().map_or(0, |s| s.len())
    }
    fn read_at(&self, pos: u64, buf: &mut [u8]) -> std::io::Result<()> {
        self.there()?.read_at(pos, buf)
    }
}

/// A file and what is known about it.
pub struct Known {
    pub file: Source,
    pub places: Source,
}
impl ReadAt for Known {
    fn len(&self) -> u64 {
        self.file.len()
    }
    fn read_at(&self, pos: u64, buf: &mut [u8]) -> std::io::Result<()> {
        self.file.read_at(pos, buf)
    }
    fn ahead(&self, part: std::ops::Range<u64>) {
        self.file.ahead(part);
    }
    fn places(&self) -> Option<Source> {
        Some(self.places.clone())
    }
}

/// A file that was cut into parts.
pub struct Joined {
    /// Each with the place where it begins.
    parts: Vec<(u64, Source)>,
    len: u64,
}
impl Joined {
    pub fn new(files: Vec<Source>) -> Self {
        let mut len = 0;
        let mut begin = |f: &Source| {
            len += f.len();
            len - f.len()
        };
        let parts = files.into_iter().map(|f| (begin(&f), f)).collect();
        Joined { parts, len }
    }
}
impl ReadAt for Joined {
    fn len(&self) -> u64 {
        self.len
    }
    fn read_at(&self, mut pos: u64, mut buf: &mut [u8]) -> std::io::Result<()> {
        while !buf.is_empty() {
            let after = self.parts.partition_point(|p| p.0 <= pos);
            let (begin, file) = after.checked_sub(1).map(|i| &self.parts[i]).ok_or(std::io::ErrorKind::UnexpectedEof)?;
            let left = (begin + file.len()).saturating_sub(pos).min(buf.len() as u64) as usize;
            if left == 0 {
                return Err(std::io::ErrorKind::UnexpectedEof.into());
            }
            let (now, rest) = buf.split_at_mut(left);
            file.read_at(pos - begin, now)?;
            (pos, buf) = (pos + left as u64, rest);
        }
        Ok(())
    }
}

/// Opens `.dz`/`.gz` transparently.
pub fn open_gz(src: Source) -> Result<Source> {
    match DictZip::open(src.clone())? {
        Some(dz) => Ok(Arc::new(dz)),
        None => Ok(Arc::new(Gzip::open(src, 0)?)),
    }
}

/// So much of a file holds the header of most gzips, and so much that of every sensible one.
const HEAD: [u64; 2] = [4096, 80_000];

/// Where the packed data begins in a gzip member that starts at `pos`.
fn gz_body(src: &dyn ReadAt, pos: u64) -> Result<u64> {
    let there = src.len().saturating_sub(pos);
    gz_body_in(&read_vec(src, pos, there.min(HEAD[0]))?, pos).or_else(|_| gz_body_in(&read_vec(src, pos, there.min(HEAD[1]))?, pos))
}
fn gz_body_in(head: &[u8], pos: u64) -> Result<u64> {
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
const STEP: u64 = 1 << 20;

/// A gzip without a chunk table. Every [`STEP`] bytes a place is remembered where unpacking can
/// start, so that reading at random never goes all the way from the beginning. The places can be
/// kept for the next run of the app, whose first article would otherwise wait for that.
/// Checksums are ignored: Babylon files often have wrong ones.
pub struct Gzip {
    src: Source,
    state: Mutex<(Unpacker, Places)>,
    len: OnceLock<u64>,
}

struct Unpacker {
    inflate: DecompressorOxide,
    /// The last 32 KiB of output, which wrap around.
    window: Vec<u8>,
    input: u64,
    out: u64,
    end: bool,
}

/// The end of a block of packed data.
struct Place {
    /// So many bytes have come out before it.
    out: u64,
    /// Where the packed data goes on.
    input: u64,
    /// How many bits of the byte before that belong to the next block, and these bits.
    bits: (u8, u8),
    /// Where the window of that moment lies among [`Places::windows`], and its length there. The
    /// beginning has none.
    window: (u64, u32),
}

struct Places {
    /// The first one is the beginning.
    list: Vec<Place>,
    /// Packed, one after another.
    windows: Windows,
    /// Somebody has gone through to the end.
    all: bool,
}
enum Windows {
    Found(Vec<u8>),
    /// From an earlier run.
    Kept(Source),
}

impl Unpacker {
    fn at(place: &Place, windows: &dyn ReadAt) -> std::io::Result<Self> {
        let mut window = vec![0; WINDOW];
        if place.window.1 > 0 {
            let mut packed = vec![0; place.window.1 as usize];
            windows.read_at(place.window.0, &mut packed)?;
            window = inflate(&packed, WINDOW)?;
            if window.len() != WINDOW {
                return Err(std::io::ErrorKind::InvalidData.into());
            }
        }
        let bits = BlockBoundaryState { num_bits: place.bits.0, bit_buf: place.bits.1, ..Default::default() };
        Ok(Unpacker { inflate: DecompressorOxide::from_block_boundary_state(&bits), window, input: place.input, out: place.out, end: false })
    }

    /// Unpacks a little more, up to the end of the window or of a block. Tells whether a block
    /// begins where it has stopped.
    fn step(&mut self, src: &dyn ReadAt, packed: &mut (u64, Vec<u8>)) -> std::io::Result<bool> {
        if !(packed.0..packed.0 + packed.1.len() as u64).contains(&self.input) {
            let n = src.len().saturating_sub(self.input).min(64 * 1024);
            *packed = (self.input, vec![0; n as usize]);
            src.read_at(self.input, &mut packed.1)?;
        }
        let input = &packed.1[(self.input - packed.0) as usize..];
        let more = packed.0 + (packed.1.len() as u64) < src.len();
        let flags = TINFL_FLAG_STOP_ON_BLOCK_BOUNDARY | if more { TINFL_FLAG_HAS_MORE_INPUT } else { 0 };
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
                Ok(!self.end)
            }
            TINFLStatus::BlockBoundary => Ok(true),
            TINFLStatus::NeedsMoreInput | TINFLStatus::HasMoreOutput if read + written > 0 => Ok(false),
            _ => Err(std::io::Error::other("damaged gzip data")),
        }
    }
}

impl Places {
    fn beginning(input: u64) -> Self {
        Places { list: vec![Place { out: 0, input, bits: (0, 0), window: (0, 0) }], windows: Windows::Found(vec![]), all: false }
    }
    /// The last one that is not after `pos`.
    fn before(&self, pos: u64) -> &Place {
        &self.list[self.list.partition_point(|p| p.out <= pos) - 1]
    }
    fn start(&self, place: &Place) -> std::io::Result<Unpacker> {
        match &self.windows {
            Windows::Found(all) => Unpacker::at(place, all),
            Windows::Kept(file) => Unpacker::at(place, &**file),
        }
    }
    fn add(&mut self, now: &Unpacker) {
        let Windows::Found(all) = &mut self.windows else { return };
        let window = compress_to_vec(&now.window, 1);
        // There is none between two members, where nothing is left of the last byte.
        let bits = now.inflate.block_boundary_state().unwrap_or_default();
        self.list.push(Place { out: now.out, input: now.input, bits: (bits.num_bits, bits.bit_buf), window: (all.len() as u64, window.len() as u32) });
        all.extend(window);
    }
}

/// How the file with the places begins. Then come the length of the packed file and of the unpacked
/// one, the number of places, for each four numbers more, and the windows.
const PLACES: u64 = u64::from_le_bytes(*b"places 1");
const ROW: usize = 4;

fn numbers(file: &dyn ReadAt, at: u64, rows: u64) -> Option<Vec<[u64; ROW]>> {
    let data = read_vec(file, at, rows.checked_mul(8 * ROW as u64)?).ok()?;
    let number = |b: &[u8]| u64::from_le_bytes(b.try_into().unwrap());
    Some(data.chunks_exact(8 * ROW).map(|r| std::array::from_fn(|i| number(&r[8 * i..8 * i + 8]))).collect())
}

impl Gzip {
    /// Opens the gzip data that begins at `pos` of a file.
    pub fn open(src: Source, pos: u64) -> Result<Self> {
        let places = Places::beginning(gz_body(&*src, pos)?);
        let now = places.start(&places.list[0])?;
        let known = src.places();
        let gzip = Gzip { src, state: Mutex::new((now, places)), len: OnceLock::new() };
        if let Some(file) = known {
            gzip.recall(file);
        }
        Ok(gzip)
    }

    fn advance(&self, now: &mut Unpacker, places: &mut Places, packed: &mut (u64, Vec<u8>)) -> std::io::Result<()> {
        if now.step(&*self.src, packed)? && now.out >= places.list.last().unwrap().out + STEP {
            places.add(now);
        }
        places.all |= now.end;
        Ok(())
    }

    /// Whether everything has been unpacked in this run, so that `places` takes no time.
    pub fn is_unpacked(&self) -> bool {
        self.state.lock().unwrap().1.all
    }

    /// What `recall` needs in the next run. None when they come from there.
    pub fn places(&self) -> Option<Vec<u8>> {
        let len = self.len();
        let state = self.state.lock().unwrap();
        let Places { list, windows: Windows::Found(windows), .. } = &state.1 else { return None };
        let at = 8 * ROW as u64 * (1 + list.len() as u64);
        let mut out: Vec<u8> = [PLACES, self.src.len(), len, list.len() as u64].iter().flat_map(|n| n.to_le_bytes()).collect();
        for p in list {
            let last = p.window.1 as u64 | (p.bits.0 as u64) << 32 | (p.bits.1 as u64) << 40;
            out.extend([p.out, p.input, at + p.window.0, last].iter().flat_map(|n| n.to_le_bytes()));
        }
        out.extend(windows);
        Some(out)
    }

    /// Takes the places from an earlier run. False when they are not those of this file.
    pub fn recall(&self, file: Source) -> bool {
        let read = || {
            let [kind, packed, len, count] = numbers(&*file, 0, 1)?[0];
            let list: Vec<_> = numbers(&*file, 8 * ROW as u64, count)?
                .iter()
                .map(|&[out, input, at, last]| Place { out, input, bits: ((last >> 32) as u8 & 7, (last >> 40) as u8), window: (at, last as u32) })
                .collect();
            let fits = (kind, packed) == (PLACES, self.src.len()) && list.first()?.out == 0 && list.is_sorted_by_key(|p| p.out);
            fits.then_some((len, list))
        };
        let Some((len, list)) = read() else { return false };
        let _ = self.len.set(len);
        self.state.lock().unwrap().1 = Places { list, windows: Windows::Kept(file), all: false };
        true
    }
}

impl ReadAt for Gzip {
    /// Slow the first time, because everything has to be unpacked.
    fn len(&self) -> u64 {
        *self.len.get_or_init(|| {
            let mut state = self.state.lock().unwrap();
            let (now, places) = &mut *state;
            let last = places.list.last().unwrap();
            if last.out > now.out {
                if let Ok(there) = places.start(last) {
                    *now = there;
                }
            }
            let mut packed = (0, vec![]);
            while !now.end && self.advance(now, places, &mut packed).is_ok() {}
            now.out
        })
    }

    fn read_at(&self, mut pos: u64, mut buf: &mut [u8]) -> std::io::Result<()> {
        let mut state = self.state.lock().unwrap();
        let (now, places) = &mut *state;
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
            let near = places.before(pos);
            if pos < now.out || near.out > now.out {
                match places.start(near) {
                    Ok(there) => *now = there,
                    // The file with the windows is damaged: then it goes on as if there were none.
                    Err(_) if near.out > 0 => {
                        *places = Places::beginning(places.list[0].input);
                        continue;
                    }
                    Err(e) => return Err(e),
                }
            }
            if now.end {
                return Err(std::io::ErrorKind::UnexpectedEof.into());
            }
            self.advance(now, places, &mut packed)?;
        }
        Ok(())
    }

    fn packed(&self) -> Option<&Gzip> {
        Some(self)
    }
}

/// Unpacks raw deflate data that is `len` bytes long at most.
fn inflate(packed: &[u8], len: usize) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(len);
    Decompress::new(false).decompress_vec(packed, &mut out, FlushDecompress::Sync).map_err(std::io::Error::other)?;
    Ok(out)
}

/// Parts of files that are packed piece by piece, as they were unpacked, the one used last at the
/// end: the next article often stands in the same one.
static PARTS: Mutex<Vec<Part>> = Mutex::new(Vec::new());
/// So much all of them may take together, for a word may be in hundreds of dictionaries.
const ROOM: usize = 8 << 20;
/// The last ones stay however large they are: several files may be read from end to end at the same
/// time, and none should drive out what another one goes on with.
const LAST: usize = 4;
/// So many a file may have among them. Several threads may read it, and each of them goes from one to the next.
const EACH: usize = 8;

struct Part {
    file: usize,
    number: u64,
    data: Arc<Slot>,
    /// Zero until it has been unpacked.
    size: usize,
}
type Slot = Mutex<Option<Arc<Vec<u8>>>>;

fn parts() -> MutexGuard<'static, Vec<Part>> {
    PARTS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The parts of one file.
pub struct Parts(usize);

impl Default for Parts {
    fn default() -> Self {
        static FILES: AtomicUsize = AtomicUsize::new(0);
        Parts(FILES.fetch_add(1, Relaxed))
    }
}
impl Drop for Parts {
    fn drop(&mut self) {
        parts().retain(|p| p.file != self.0);
    }
}
impl Parts {
    /// Whoever comes first unpacks the part, and others who want the same one wait for that. Different ones are
    /// unpacked at the same time.
    pub fn get<E>(&self, number: u64, unpack: impl FnOnce() -> std::result::Result<Vec<u8>, E>) -> std::result::Result<Arc<Vec<u8>>, E> {
        let own = |p: &Part| p.file == self.0;
        let mut all = parts();
        let part = match all.iter().rposition(|p| own(p) && p.number == number) {
            Some(i) => all.remove(i),
            None => {
                if all.iter().filter(|p| own(p)).count() == EACH {
                    let first = all.iter().position(own).unwrap();
                    all.remove(first);
                }
                Part { file: self.0, number, data: Arc::default(), size: 0 }
            }
        };
        let slot = part.data.clone();
        all.push(part);
        drop(all);

        let mut there = slot.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(data) = &*there {
            return Ok(data.clone());
        }
        let data = Arc::new(unpack()?);
        *there = Some(data.clone());
        drop(there);
        let mut all = parts();
        if let Some(part) = all.iter_mut().rfind(|p| Arc::ptr_eq(&p.data, &slot)) {
            part.size = data.len();
        }
        let mut size: usize = all.iter().map(|p| p.size).sum();
        while size > ROOM && all.len() > LAST {
            size -= all.remove(0).size;
        }
        Ok(data)
    }
}

struct DictZip {
    src: Source,
    chunk_len: usize,
    /// Start of every compressed chunk, plus the end of the last one.
    offsets: Vec<u64>,
    len: u64,
    cache: Parts,
}

impl DictZip {
    fn open(src: Source) -> Result<Option<Self>> {
        let size = src.len();
        if size < 20 {
            return bad("gzip file is too short");
        }
        let mut head = read_vec(&*src, 0, size.min(HEAD[0]))?;
        if head[..3] != [0x1f, 0x8b, 8] {
            return bad("no gzip signature");
        }
        let flags = head[3];
        if flags & 4 == 0 {
            return Ok(None);
        }
        if head.len() < 12 + u16::from_le_bytes([head[10], head[11]]) as usize {
            head = read_vec(&*src, 0, size.min(HEAD[1]))?;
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
        let mut offsets = vec![gz_body_in(&head, 0).or_else(|_| gz_body(&*src, 0))?];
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
        Ok(Some(DictZip { src, chunk_len, offsets, len, cache: Parts::default() }))
    }

    fn chunk(&self, n: usize) -> std::io::Result<Arc<Vec<u8>>> {
        self.cache.get(n as u64, || {
            let (from, to) = (self.offsets[n], self.offsets[n + 1]);
            let mut packed = vec![0; (to - from) as usize];
            self.src.read_at(from, &mut packed)?;
            inflate(&packed, self.chunk_len)
        })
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

    /// Counts the bytes that were asked for.
    struct Read(Vec<u8>, AtomicUsize);
    impl ReadAt for Read {
        fn len(&self) -> u64 {
            self.0.len() as u64
        }
        fn read_at(&self, pos: u64, buf: &mut [u8]) -> std::io::Result<()> {
            self.1.fetch_add(buf.len(), Relaxed);
            self.0.read_at(pos, buf)
        }
    }

    #[test]
    fn unpacked_parts_share_the_room() {
        // Other tests put theirs there too, so this looks at its own ones, and at what is true at any time.
        let made = AtomicUsize::new(0);
        let part = |of: &Parts, n: u64, len: usize| {
            let data = of.get(n, || { made.fetch_add(1, Relaxed); Ok::<_, ()>(vec![n as u8; len]) }).unwrap();
            assert!(data.len() == len && data[0] == n as u8);
            let all = parts();
            assert!(all.len() <= LAST || all.iter().map(|p| p.size).sum::<usize>() <= ROOM);
        };
        let own = |of: &Parts| parts().iter().filter(|p| p.file == of.0).map(|p| p.number).collect::<Vec<_>>();
        let one = Parts::default();
        for n in [1, 2, 3, 4, 5, 6, 7, 8, 1, 9] {
            part(&one, n, 10);
        }
        assert_eq!((own(&one), made.load(Relaxed)), (vec![3, 4, 5, 6, 7, 8, 1, 9], 9));
        assert!(one.get(10, || Err(())).is_err());
        part(&one, 10, 10);

        let many: Vec<_> = (0..200).map(|_| Parts::default()).collect();
        for n in 0..4 {
            many.iter().for_each(|of| part(of, n, 58_000));
        }
        // Whoever was used last has the room.
        assert_eq!(own(&many[199]).last(), Some(&3));
        assert!(own(&one).is_empty() && own(&many[0]).is_empty());
        // Unless another test comes in between.
        assert!((0..20).any(|_| { part(&one, 7, 2 * ROOM); own(&one) == [7] }));
        let before = made.load(Relaxed);
        for n in 0..100 {
            part([&one, &many[1]][n % 2], 8, ROOM / 2 + 1);
        }
        assert!(made.load(Relaxed) - before < 100);
        drop(one);
        let left: Vec<_> = many.iter().map(|of| of.0).collect();
        drop(many);
        assert!(parts().iter().all(|p| !left.contains(&p.file)));
    }

    #[test]
    fn parts_are_unpacked_at_the_same_time_but_once() {
        let of = Parts::default();
        let both = std::sync::Barrier::new(2);
        std::thread::scope(|s| {
            for n in 0..2 {
                let (of, both) = (&of, &both);
                s.spawn(move || of.get(n, || { both.wait(); Ok::<_, ()>(vec![]) }).unwrap());
            }
        });
        // Unless another test drives it out.
        assert!((2..20).any(|n| {
            let made = AtomicUsize::new(0);
            let unpack = || {
                made.fetch_add(1, Relaxed);
                std::thread::sleep(std::time::Duration::from_millis(5));
                Ok::<_, ()>(vec![1])
            };
            std::thread::scope(|s| (0..4).for_each(|_| _ = s.spawn(|| assert_eq!(of.get(n, unpack).unwrap()[..], [1]))));
            made.into_inner() == 1
        }));
    }

    #[test]
    fn gzip_at_random() {
        // Noise mixed with repetition, in three members.
        let mut x = 1u32;
        let data: Vec<u8> = (0..9_000_000u32)
            .map(|i| {
                x = x.wrapping_mul(1664525).wrapping_add(1013904223);
                if i / 5000 % 3 == 0 { (x >> 24) as u8 } else { (i % 251) as u8 }
            })
            .collect();
        let mut file = b"head".to_vec();
        for (part, level) in [(&data[..4_000_000], 1), (&data[4_000_000..5_500_000], 0), (&data[5_500_000..], 6)] {
            let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(level));
            z.write_all(part).unwrap();
            file.extend(z.finish().unwrap());
        }
        file.extend(b"tail that is not gzip");
        let src = Arc::new(Read(file, AtomicUsize::new(0)));
        let open = || Gzip::open(src.clone(), 4).unwrap();
        let check = |gz: &Gzip| {
            // In the middle of a member, at its edges, forth and back.
            for at in [8_500_000usize, 10, 3_999_990, 6_300_000, 6_250_000, 0, 5_450_000, 8_900_000] {
                let mut buf = vec![0; 100_000];
                gz.read_at(at as u64, &mut buf).unwrap();
                assert!(buf == data[at..at + 100_000], "at {at}");
            }
            assert!(gz.read_at(data.len() as u64 - 1, &mut [0; 2]).is_err());
            assert_eq!(gz.len(), data.len() as u64);
        };
        let gz = open();
        assert!(!gz.is_unpacked());
        check(&gz);
        assert!(gz.is_unpacked());
        let places = gz.places().unwrap();
        let count = gz.state.lock().unwrap().1.list.len();
        assert!((7..=9).contains(&count), "{count} places");

        // The next run goes on with them, and unpacks little for whatever it reads.
        let gz = open();
        assert!(gz.recall(Arc::new(places.clone())));
        assert!(gz.places().is_none());
        for at in [8_990_000u64, 20_000, 5_990_000, 4_990_000, 2_000_000] {
            let before = src.1.load(Relaxed);
            let mut buf = [0; 1000];
            gz.read_at(at, &mut buf).unwrap();
            assert!(buf == data[at as usize..at as usize + 1000], "at {at}");
            let read = src.1.load(Relaxed) - before;
            assert!(read < 1_400_000, "{read} bytes for the one at {at}");
        }
        check(&gz);
        assert_eq!(gz.state.lock().unwrap().1.list.len(), count);

        // Those of another file are not taken, and damaged ones do no harm.
        let gz = open();
        for wrong in [vec![], places[..100].to_vec(), [&[1], &places[1..]].concat(), vec![7; places.len()]] {
            assert!(!gz.recall(Arc::new(wrong)));
        }
        check(&gz);
        let gz = open();
        let mut damaged = places.clone();
        damaged[32 * (1 + count)..].fill(0xff);
        assert!(gz.recall(Arc::new(damaged)));
        check(&gz);
    }
}
