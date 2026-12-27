//! Files of electronic books: as they are, packed by `ebzip`, by publishers with codes of
//! Huffman (EPWING), or by Sony (S-EBXA). Whatever it is, they are read as if they were not packed.

use crate::{bad, io::{read_vec, Parts}, Result, Source};
use std::{collections::BinaryHeap, io::Read, sync::{Arc, OnceLock}};

pub const PAGE: u64 = 2048;
/// Of files that are not packed so much is read at once.
const PLAIN: u64 = if cfg!(test) { PAGE } else { 32 << 10 };
const SEBXA: u64 = 4096;

pub fn be(b: &[u8]) -> u64 {
    b.iter().fold(0, |v, &b| v << 8 | b as u64)
}

/// A place in codes of Huffman.
enum Node {
    /// Where a one leads to, and a zero.
    Fork(usize, usize),
    /// So many bytes of this number.
    Leaf(u32, usize),
    End,
}

enum Kind {
    Plain,
    Ebzip { slice: u64, width: u64 },
    Huffman { index: u64, nodes: Vec<Node>, newer: bool },
    /// Only the articles are packed, the rest of the file is not.
    Sebxa { index: u64, base: u64, start: u64 },
}

pub struct Packed {
    src: Source,
    /// What the catalogue tells of the packing.
    hint: u8,
    kind: OnceLock<std::result::Result<(Kind, u64), String>>,
    parts: Parts,
}

impl Packed {
    pub fn new(src: Source, hint: u8) -> Self {
        Packed { src, hint, kind: OnceLock::new(), parts: Parts::default() }
    }

    /// For books of the older kind, whose table of contents tells whether the text is packed.
    pub fn sebxa(src: Source, index: u64, base: u64, start: u64, end: u64) -> Self {
        let kind = OnceLock::from(Ok((Kind::Sebxa { index, base, start }, end)));
        Packed { src, hint: 0, kind, parts: Parts::default() }
    }

    pub fn source(&self) -> Source {
        self.src.clone()
    }

    pub fn is_plain(&self) -> bool {
        matches!(self.kind(), Ok((Kind::Plain, _)))
    }

    /// The kind of packing and the size without it.
    fn kind(&self) -> Result<&(Kind, u64)> {
        self.kind.get_or_init(|| self.look().map_err(|e| e.to_string())).as_ref().or_else(|e| bad(e))
    }

    fn look(&self) -> Result<(Kind, u64)> {
        let len = self.src.len();
        let head = read_vec(&*self.src, 0, len.min(48))?;
        if head.starts_with(b"EBZip") && head.len() >= 22 {
            let (mode, level) = (head[5] >> 4, head[5] & 15);
            if !matches!(mode, 1 | 2) || level > 5 {
                return bad("unknown kind of ebzip");
            }
            let size = be(&head[9..14]);
            let width = (2..5).find(|w| size < 1 << (w * 8)).unwrap_or(5);
            return Ok((Kind::Ebzip { slice: PAGE << level, width }, size));
        }
        if self.hint == 0 {
            return Ok((Kind::Plain, len));
        }
        if head.len() < 48 {
            return bad("the packed file is cut");
        }
        let n = |i: usize| be(&head[i * 4..i * 4 + 4]);
        let (index, index_len, codes) = (n(0), n(1), read_vec(&*self.src, n(2), n(3).min(1 << 20))?);
        if index_len < 36 {
            return bad("the packed file is damaged");
        }
        // Each row is for 16 pages. The last one may have less.
        let last = read_vec(&*self.src, index + (index_len / 36 - 1) * 36, 36)?;
        let pages = (1..16).find(|i| be(&last[4 + i * 2..6 + i * 2]) == 0).unwrap_or(16);
        let newer = self.hint == 0x12;
        let nodes = codes_of(&codes, newer)?;
        Ok((Kind::Huffman { index, nodes, newer }, (index_len / 36 * 16 - 16 + pages as u64) * PAGE))
    }

    /// A piece of the unpacked file and the place where it begins.
    fn piece(&self, pos: u64) -> Result<(Arc<Vec<u8>>, u64)> {
        let (kind, len) = self.kind()?;
        if pos >= *len {
            return bad("a place outside of the file");
        }
        let (from, size) = match kind {
            Kind::Plain => (0, PLAIN),
            Kind::Ebzip { slice, .. } => (0, *slice),
            Kind::Huffman { .. } => (0, PAGE),
            // What comes before is numbered from the other end.
            Kind::Sebxa { start, .. } if pos < *start => {
                let n = pos / SEBXA;
                let data = self.parts.get(!n, || read_vec(&*self.src, n * SEBXA, SEBXA.min(start - n * SEBXA)))?;
                return Ok((data, n * SEBXA));
            }
            Kind::Sebxa { start, .. } => (*start, SEBXA),
        };
        let n = (pos - from) / size;
        let begin = from + n * size;
        let src = &*self.src;
        let data = self.parts.get(n, || match kind {
            Kind::Plain => read_vec(src, begin, size.min(len - begin)),
            Kind::Ebzip { slice, width } => {
                let places = read_vec(src, 22 + n * width, width * 2)?;
                let (at, end) = (be(&places[..*width as usize]), be(&places[*width as usize..]));
                let data = read_vec(src, at, end.saturating_sub(at).min(*slice))?;
                if data.len() as u64 == *slice {
                    return Ok(data);
                }
                let mut out = Vec::with_capacity(*slice as usize);
                flate2::read::ZlibDecoder::new(&data[..]).take(*slice).read_to_end(&mut out)?;
                Ok(out)
            }
            Kind::Huffman { index, nodes, newer } => {
                let row = read_vec(src, index + n / 16 * 36, 36)?;
                let i = (n % 16) as usize * 2;
                let mut at = be(&row[..4]) + be(&row[4 + i..6 + i]);
                if *newer {
                    at += 1;
                    if read_vec(src, at - 1, 1)?[0] != 0 {
                        return read_vec(src, at, PAGE);
                    }
                }
                // Codes that do not make the page smaller are possible, but never twice as large.
                let data = read_vec(src, at, (PAGE * 2).min(src.len().saturating_sub(at)))?;
                Ok(by_codes(nodes, &data))
            }
            Kind::Sebxa { index, base, .. } => {
                let at = if n == 0 { *base } else { base + be(&read_vec(src, index + (n - 1) * 4, 4)?) };
                // Every eight pieces have a byte before them, so it cannot be longer.
                let data = read_vec(src, at, (SEBXA * 9 / 8 + 1).min(src.len().saturating_sub(at)))?;
                Ok(by_repeats(&data))
            }
        })?;
        Ok((data, begin))
    }

    pub fn read(&self, mut pos: u64, len: usize) -> Result<Vec<u8>> {
        let out = self.up_to(pos, len)?;
        pos += out.len() as u64;
        if out.len() < len { bad(format!("nothing at {pos}")) } else { Ok(out) }
    }

    /// Less than `len` at the end of the file.
    pub fn up_to(&self, mut pos: u64, len: usize) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        let end = self.kind()?.1;
        while out.len() < len && pos < end {
            let (piece, begin) = self.piece(pos)?;
            let there = piece.get((pos - begin) as usize..).unwrap_or_default();
            let n = there.len().min(len - out.len());
            if n == 0 {
                return bad("a packed piece is damaged");
            }
            out.extend_from_slice(&there[..n]);
            pos += n as u64;
        }
        Ok(out)
    }
}

/// Builds the codes from how often everything occurs: numbers of four bytes in newer files, of
/// two bytes, and single ones.
fn codes_of(b: &[u8], newer: bool) -> Result<Vec<Node>> {
    let pairs = if newer { 0x400 * 4 } else { 0 };
    let Some(longer) = b.len().checked_sub(512 + pairs) else { return bad("the table of codes is cut") };
    let (longer, rest) = b.split_at(if newer { longer / 6 * 6 } else { longer / 4 * 4 });
    let (two, one) = if newer { rest.split_at(pairs) } else { (longer, rest) };
    let mut leaves: Vec<(u64, Node)> = Vec::new();
    if newer {
        leaves.extend(longer.chunks_exact(6).map(|c| (be(&c[4..]), Node::Leaf(be(&c[..4]) as u32, 4))));
    }
    leaves.extend(two.chunks_exact(4).map(|c| (be(&c[2..]), Node::Leaf(be(&c[..2]) as u32, 2))));
    leaves.extend(one.chunks_exact(2).take(256).enumerate().map(|(i, c)| (be(c), Node::Leaf(i as u32, 1))));
    leaves.push((1, Node::End));
    // The order of those that are equally frequent matters, and it is the one that this way of
    // sorting leaves them in.
    for i in 0..leaves.len() {
        let mut most = i;
        for j in i + 1..leaves.len() {
            if leaves[most].0 < leaves[j].0 {
                most = j;
            }
        }
        leaves.swap(i, most);
    }
    // The rarest two are joined until one is left. Of equal ones the last counts as the rarest.
    let mut heap: BinaryHeap<_> = leaves.iter().enumerate().filter(|l| l.1 .0 > 0).map(|(i, l)| (std::cmp::Reverse(l.0), i)).collect();
    let mut nodes: Vec<Node> = leaves.into_iter().map(|l| l.1).collect();
    while heap.len() > 1 {
        let (one, zero) = (heap.pop().unwrap(), heap.pop().unwrap());
        heap.push((std::cmp::Reverse(one.0 .0 + zero.0 .0), nodes.len()));
        nodes.push(Node::Fork(one.1, zero.1));
    }
    Ok(nodes)
}

fn by_codes(nodes: &[Node], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(PAGE as usize + 4);
    let mut now = nodes.len() - 1;
    for bit in data.iter().flat_map(|b| (0..8).rev().map(move |i| b >> i & 1)) {
        let Node::Fork(one, zero) = nodes[now] else { break };
        now = if bit == 1 { one } else { zero };
        match nodes[now] {
            Node::Fork(..) => continue,
            Node::Leaf(value, n) => out.extend_from_slice(&value.to_be_bytes()[4 - n..]),
            Node::End => break,
        }
        if out.len() as u64 >= PAGE {
            break;
        }
        now = nodes.len() - 1;
    }
    out.resize(PAGE as usize, 0);
    out
}

/// Either a byte, or a place among the last 4096 bytes and how much to take from there.
fn by_repeats(data: &[u8]) -> Vec<u8> {
    let size = SEBXA as usize;
    let mut out = Vec::with_capacity(size + 18);
    let mut data = data.iter().map(|&b| b as usize);
    'all: while let Some(signs) = data.next() {
        for bit in 0..8 {
            if out.len() >= size {
                break 'all;
            }
            let Some(first) = data.next() else { break 'all };
            if signs >> bit & 1 == 1 {
                out.push(first as u8);
                continue;
            }
            let Some(second) = data.next() else { break 'all };
            let from = (((second & 0xf0) << 4) + first + 18) % size;
            for i in from..from + (second & 15) + 3 {
                // Before anything is written there are zeros.
                out.push(out.get(i % size).copied().unwrap_or(0));
            }
        }
    }
    out.resize(size, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Packs as publishers did, with the codes that reading makes.
    fn huffman(data: &[u8], newer: bool) -> Vec<u8> {
        let mut often = [0u16; 256];
        data.iter().for_each(|&b| often[b as usize] += 1);
        let mut table = Vec::new();
        if newer {
            table.extend([b"word".as_slice(), &[0, 90]].concat());
            table.extend((0..0x400u16).flat_map(|i| [0x3000 + i, i % 3]).flat_map(u16::to_be_bytes));
        } else {
            table.extend([b"th".as_slice(), &[0, 50], b"e ", &[0, 50]].concat());
        }
        table.extend(often.iter().flat_map(|n| n.to_be_bytes()));
        let nodes = codes_of(&table, newer).unwrap();
        let mut codes = Vec::new();
        let mut open = vec![(nodes.len() - 1, String::new())];
        while let Some((n, code)) = open.pop() {
            match &nodes[n] {
                Node::Fork(one, zero) => open.extend([(*one, code.clone() + "1"), (*zero, code + "0")]),
                Node::Leaf(value, n) => codes.push((value.to_be_bytes()[4 - n..].to_vec(), code)),
                Node::End => codes.push((vec![], code)),
            }
        }
        codes.sort_by_key(|c| std::cmp::Reverse(c.0.len()));
        let (mut pages, mut places) = (Vec::new(), Vec::new());
        for (i, page) in data.chunks(PAGE as usize).enumerate() {
            places.push(pages.len());
            if newer && i == 1 {
                pages.push(1);
                pages.extend(page);
                continue;
            }
            if newer {
                pages.push(0);
            }
            let (mut bits, mut rest) = (String::new(), page);
            loop {
                let (what, code) = codes.iter().find(|c| rest.starts_with(&c.0)).unwrap();
                bits += code;
                if what.is_empty() {
                    break;
                }
                rest = &rest[what.len()..];
            }
            pages.extend(bits.as_bytes().chunks(8).map(|b| b.iter().enumerate().fold(0, |v, (i, b)| v | (b - b'0') << (7 - i))));
        }
        let begin = 48 + table.len();
        let mut index = Vec::new();
        for row in places.chunks(16) {
            index.extend(((begin + row[0]) as u32).to_be_bytes());
            index.extend((0..16).flat_map(|i| row.get(i).map_or(0, |p| (p - row[0]) as u16).to_be_bytes()));
        }
        let mut out = [begin + pages.len(), index.len(), 48, table.len()].iter().flat_map(|&n| (n as u32).to_be_bytes()).collect::<Vec<_>>();
        out.resize(48, 0);
        [out, table, pages, index].concat()
    }

    fn text() -> Vec<u8> {
        (0..2500).flat_map(|i| format!("the {} word {}; ", i * 7919 % 1000, i).into_bytes()).take(PAGE as usize * 20).collect()
    }

    #[test]
    fn files_packed_by_publishers() {
        let text = text();
        for (hint, newer) in [(0x11, false), (0x12, true)] {
            let f = Packed::new(Arc::new(huffman(&text, newer)), hint);
            assert_eq!(f.kind().unwrap().1, text.len() as u64);
            assert!(f.read(0, text.len()).unwrap() == text);
            assert_eq!(f.read(PAGE * 17 - 3, 9).unwrap(), &text[PAGE as usize * 17 - 3..][..9]);
            assert!(f.read(text.len() as u64 - 3, 9).is_err());
        }
    }

    #[test]
    fn files_packed_by_sony() {
        // Two bytes, then the first six of them again and again, and zeros from before the beginning.
        let packed = [0b0000_0011, b'a', b'b', 0xee, 0xf3, 0x00, 0x10];
        let out = by_repeats(&packed);
        assert_eq!(&out[..8], b"abababab");
        assert_eq!(out.len(), 4096);

        let literal = |t: &[u8]| t.chunks(8).flat_map(|c| [&[0xff], c].concat()).collect::<Vec<u8>>();
        let text = text();
        let (one, two) = (literal(&text[..4096]), literal(&text[4096..8192]));
        let index = [(one.len() as u32).to_be_bytes().to_vec(), vec![0; 4]].concat();
        let mut file = vec![7; 2048];
        file.extend(index);
        file.resize(4096, 0);
        file.extend([one, two].concat());
        let f = Packed::sebxa(Arc::new(file), 2048, 4096, 2048, 2048 + 8192);
        assert_eq!(f.read(2046, 5).unwrap(), [&[7, 7], &text[..3]].concat());
        assert!(f.read(2048, 8192).unwrap() == text[..8192]);
    }

    #[test]
    fn damaged_files() {
        for (hint, data) in [(0x11, huffman(&text()[..6000], false)), (0x12, huffman(&text()[..6000], true))] {
            for n in (0..data.len()).step_by(101) {
                let mut other = data.clone();
                other[n] ^= 0xff;
                for data in [other, data[..n].to_vec()] {
                    let f = Packed::new(Arc::new(data), hint);
                    let _ = f.up_to(0, 7000);
                }
            }
        }
    }
}
