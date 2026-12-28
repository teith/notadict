//! For experiments: the file with the web of a language, and the question that the app asks it. See docs/SHARED.md.
//!
//! The file holds what the first look has found: for each word its relatives, how likely each is by itself, and which
//! piece of the word it has too. The second look, through a third word, is taken when a word is asked for: it needs no
//! more than the rows of sixteen relatives. That is far less work than looking for all words beforehand, and the file is
//! smaller, as the lists that come out of it are longer than what they are made of.
//!
//! ```text
//! magic | u32 of the head: words, dictionaries, bytes of the letters, of the rules, of the first words, of the texts
//! letters: their number | u32 (letter, code) | f32 scores of two letters | f32 of gaps
//! rules of forms, which are not among the words: lines of what goes and what comes instead
//! table of the texts: u32 (place of the first word, place of the block) | first words
//! texts: 32 words each without what they have in common with the one before; for each two bytes: how many dictionaries
//!        have it, which part of the sources say something of it
//! table of the rows: u32 place of the block | blocks, packed: how many relatives each word has | how far they are from
//!        one another in the list | how likely | where the piece begins | how long it is
//! ```

use super::{
    family::{Map, SHORT},
    forms::Rule,
    shared::{has, likely, put_var, shape, step, var, Letters, Piece, Rows, Tongue, Trees, Ways, ASKED, LIKELY, NEW, UNSEEN},
};
use crate::{bad, io::read_vec, Result, Source};
use flate2::{read::DeflateDecoder, write::DeflateEncoder, Compression};
use std::{
    collections::HashMap,
    io::{Read, Write},
    sync::Mutex,
};

const MAGIC: &[u8; 8] = b"DICTWEB3";
const HEAD: u64 = 32;
/// Words in a block.
const BLOCK: usize = 32;

fn zigzag(n: i64) -> u32 {
    (n << 1 ^ n >> 63) as u32
}
fn back(n: u32) -> i64 {
    (n >> 1) as i64 ^ -((n & 1) as i64)
}

/// `rows` have to be marked.
pub fn save(t: &Tongue, rows: &Rows, rules: &[Rule]) -> Vec<u8> {
    let words = &t.words;
    let l = &t.letters;
    let mut letters = (l.size as u32).to_le_bytes().to_vec();
    let mut codes: Vec<(u16, u8)> = l.codes.iter().map(|(c, n)| (*c, *n)).collect();
    codes.sort_unstable();
    letters.extend((codes.len() as u32).to_le_bytes());
    codes.iter().for_each(|(c, n)| letters.extend(((*c as u32) << 8 | *n as u32).to_le_bytes()));
    l.inside.iter().chain(&l.gap).for_each(|x| letters.extend(x.to_le_bytes()));

    let (mut table, mut firsts, mut texts) = (Vec::<u32>::new(), Vec::<u8>::new(), Vec::<u8>::new());
    let (mut places, mut blocks) = (Vec::<u32>::new(), Vec::<u8>::new());
    for from in (0..words.len()).step_by(BLOCK) {
        table.extend([firsts.len() as u32, texts.len() as u32]);
        let some = from..(from + BLOCK).min(words.len());
        let mut last = String::from_utf16_lossy(words.get(from));
        firsts.extend(last.as_bytes());
        for i in some.clone().skip(1) {
            let now = String::from_utf16_lossy(words.get(i));
            let same = last.bytes().zip(now.bytes()).take_while(|(a, b)| a == b).count();
            texts.extend([same as u8, (now.len() - same) as u8]);
            texts.extend(&now.as_bytes()[same..]);
            last = now;
        }
        for i in some.clone() {
            texts.extend([t.known[i], (t.heard_of(i as u32)[1] * 255.0).round() as u8]);
        }
        let mut columns: [Vec<u8>; 5] = Default::default();
        for i in some {
            let mut row: Vec<(u32, f32, Piece)> = rows.marked(i as u32).collect();
            row.sort_unstable_by_key(|r| r.0);
            put_var(&mut columns[0], row.len() as u32);
            let mut last = None;
            for (c, p, piece) in row {
                put_var(&mut columns[1], last.map_or_else(|| zigzag(c as i64 - i as i64), |l: u32| c - l - 1));
                last = Some(c);
                columns[2].push(step(p));
                columns[3].push(piece.from);
                columns[4].push(piece.n);
            }
        }
        places.push(blocks.len() as u32);
        let mut z = DeflateEncoder::new(&mut blocks, Compression::new(6));
        columns.iter().for_each(|c| z.write_all(c).unwrap());
        z.finish().unwrap();
    }
    let mut out = MAGIC.to_vec();
    let rules: String = rules.iter().map(|r| format!("{}\t{}\n", String::from_utf16_lossy(&r.from), String::from_utf16_lossy(&r.to))).collect();
    [words.len(), t.dicts() as usize, letters.len(), rules.len(), firsts.len(), texts.len()].iter().for_each(|n| out.extend((*n as u32).to_le_bytes()));
    out.extend(letters);
    out.extend(rules.as_bytes());
    table.iter().for_each(|x| out.extend(x.to_le_bytes()));
    out.extend(firsts);
    out.extend(texts);
    places.iter().for_each(|x| out.extend(x.to_le_bytes()));
    out.extend(blocks);
    out
}

/// What a block of the texts tells of a word.
#[derive(Clone)]
struct Text {
    word: String,
    /// See [`Tongue::heard_of`].
    heard: [f32; 2],
}
struct Relative {
    word: u32,
    likely: f32,
    piece: Piece,
}
/// A relative of a word: how likely it is, its place in the list, and what that place depends on.
pub struct Near {
    pub word: String,
    pub likely: f32,
    pub place: f32,
    pub x: [f32; 12],
}
/// Places in [`Near::x`]: how many dictionaries have the word and how many sources speak of it, each also as the part of
/// the list that has less.
const DC: usize = 2;
const VOICES: usize = 8;
const POP: usize = 10;
const VOP: usize = 11;
/// So much less each further relative of a kind counts in the order.
const AGAIN: f32 = 0.85;
/// The word is in it ("abfliegen" at "fliegen"), its beginning is ("flieger"), it is in the word, or it has another form of
/// the root ("Flug"). German verbs have dozens of the first kind, and these would fill the front of the list.
fn kind(word: &[u16], other: &[u16]) -> usize {
    let start = word.len().saturating_sub(2).max(3);
    if has(other, word) {
        0
    } else if word.len() > start && has(other, &word[..start]) {
        1
    } else if has(word, other) {
        2
    } else {
        3
    }
}
/// Such a file. What finds the blocks is kept in memory.
pub struct Web {
    src: Source,
    words: usize,
    dicts: f32,
    letters: Letters,
    /// What goes and what comes instead in forms.
    rules: Vec<(String, String)>,
    table: Vec<(u32, u32)>,
    firsts: Vec<u8>,
    texts: (u64, u64),
    places: Vec<u32>,
    rows: u64,
    /// How many blocks of rows and of texts were read so far.
    pub read: Mutex<[usize; 2]>,
}
impl Web {
    pub fn open(src: Source) -> Result<Web> {
        let head = read_vec(&*src, 0, HEAD)?;
        let num = |d: &[u8]| u32::from_le_bytes(d[..4].try_into().unwrap());
        if &head[..8] != MAGIC {
            return bad("the web has another version");
        }
        let [words, dicts, letters, rules, firsts, texts] = std::array::from_fn(|i| num(&head[8 + 4 * i..]));
        let l = read_vec(&*src, HEAD, letters as u64)?;
        let l: Vec<&[u8]> = l.chunks_exact(4).collect();
        let (size, codes) = (num(l[0]) as usize, num(l[1]) as usize);
        let scores: Vec<f32> = l[2 + codes..].iter().map(|b| f32::from_bits(num(b))).collect();
        if scores.len() != size * size + size {
            return bad("the web has no letters");
        }
        let codes = l[2..2 + codes].iter().map(|b| num(b)).map(|c| ((c >> 8) as u16, c as u8)).collect();
        let kept = Letters::kept(size, codes, scores[..size * size].to_vec(), scores[size * size..].to_vec());
        let blocks = (words as usize).div_ceil(BLOCK) as u64;
        let mut at = HEAD + letters as u64;
        let lines = read_vec(&*src, at, rules as u64)?;
        let rules = String::from_utf8_lossy(&lines).lines().filter_map(|l| l.split_once('\t')).map(|(a, b)| (a.to_string(), b.to_string())).collect();
        at += lines.len() as u64;
        let table = read_vec(&*src, at, blocks * 8)?.chunks_exact(8).map(|c| (num(c), num(&c[4..]))).collect();
        at += blocks * 8;
        let firsts = read_vec(&*src, at, firsts as u64)?;
        at += firsts.len() as u64;
        let texts = (at, at + texts as u64);
        let places = read_vec(&*src, texts.1, blocks * 4)?.chunks_exact(4).map(num).collect();
        Ok(Web { src, words: words as usize, dicts: dicts as f32, letters: kept, rules, table, firsts, texts, places, rows: texts.1 + blocks * 4, read: Mutex::default() })
    }
    fn first(&self, block: usize) -> &[u8] {
        let to = self.table.get(block + 1).map_or(self.firsts.len(), |t| t.0 as usize);
        &self.firsts[self.table[block].0 as usize..to]
    }
    fn count(&self, block: usize) -> usize {
        BLOCK.min(self.words - block * BLOCK)
    }
    fn texts(&self, block: usize) -> Option<Vec<Text>> {
        self.read.lock().unwrap()[1] += 1;
        let from = self.texts.0 + self.table[block].1 as u64;
        let to = self.table.get(block + 1).map_or(self.texts.1, |t| self.texts.0 + t.1 as u64);
        let data = read_vec(&*self.src, from, to - from).ok()?;
        let mut words = vec![self.first(block).to_vec()];
        let mut rest = &data[..];
        while words.len() < self.count(block) {
            let [same, more, tail @ ..] = rest else { return None };
            let (own, tail) = tail.split_at_checked(*more as usize)?;
            let word = [words.last()?.get(..*same as usize)?, own].concat();
            words.push(word);
            rest = tail;
        }
        let heard = |x: &[u8]| [x[0] as f32 / self.dicts, x[1] as f32 / 255.0];
        words.into_iter().zip(rest.chunks_exact(2)).map(|(w, x)| Some(Text { word: String::from_utf8(w).ok()?, heard: heard(x) })).collect()
    }
    /// A block of the rows as it is unpacked.
    fn rows(&self, block: usize) -> Option<Vec<u8>> {
        self.read.lock().unwrap()[0] += 1;
        let from = self.rows + self.places[block] as u64;
        let to = self.places.get(block + 1).map_or(self.src.len(), |t| self.rows + *t as u64);
        let mut data = Vec::new();
        DeflateDecoder::new(&read_vec(&*self.src, from, to - from).ok()?[..]).read_to_end(&mut data).ok()?;
        Some(data)
    }
    /// The row of a word out of its block, by the numbers of the words.
    fn row(&self, data: &[u8], w: u32) -> Option<Vec<Relative>> {
        let at = w as usize % BLOCK;
        let mut rest = data;
        let counts: Vec<usize> = (0..self.count(w as usize / BLOCK)).map(|_| var(&mut rest).map(|n| n as usize)).collect::<Option<_>>()?;
        let (before, all) = (counts[..at].iter().sum::<usize>(), counts.iter().sum::<usize>());
        for _ in 0..before {
            var(&mut rest)?;
        }
        let bytes = data.get(data.len().checked_sub(3 * all)?..)?;
        let mut last = None;
        (before..before + counts[at]).map(|i| {
            let n = var(&mut rest)?;
            let word = last.map_or_else(|| (w as i64 + back(n)) as u32, |l: u32| l + n + 1);
            last = Some(word);
            Some(Relative { word, likely: likely(bytes[i]), piece: Piece { from: bytes[all + i], n: bytes[2 * all + i] } })
        }).collect()
    }
    /// The number of a folded word.
    fn find(&self, word: &str) -> Option<u32> {
        let (mut from, mut to) = (0, self.table.len());
        while from < to {
            let mid = (from + to) / 2;
            // In the order of their letters as the lists have it.
            if std::str::from_utf8(self.first(mid)).ok()?.encode_utf16().le(word.encode_utf16()) { from = mid + 1 } else { to = mid }
        }
        let block = from.checked_sub(1)?;
        Some((block * BLOCK + self.texts(block)?.iter().position(|t| t.word == word)?) as u32)
    }
    /// The word that this one is a form of, by the rule with the most words behind it.
    fn main_of(&self, form: &str) -> Option<u32> {
        self.rules.iter().find_map(|(from, to)| {
            let stem = form.strip_suffix(&to[..])?;
            (stem.chars().count() + from.chars().count() >= SHORT).then(|| self.find(&[stem, &from[..]].concat()))?
        })
    }
    fn code(&self, word: &str) -> Vec<u8> {
        word.encode_utf16().map(|c| self.letters.codes.get(&c).copied().unwrap_or(0)).collect()
    }
    /// Relatives of a folded word in their order. `two`: the trees of the second look, `three`: those of the order.
    pub fn near(&self, word: &str, two: &Trees, three: Option<&Trees>, least: f32) -> Option<Vec<Near>> {
        let w = self.find(word).or_else(|| self.main_of(word))?;
        let mut blocks: HashMap<usize, Vec<Text>> = HashMap::new();
        let mut text = |i: u32| -> Option<Text> {
            let b = i as usize / BLOCK;
            if !blocks.contains_key(&b) {
                blocks.insert(b, self.texts(b)?);
            }
            blocks[&b].get(i as usize % BLOCK).cloned()
        };
        let mut unpacked: HashMap<usize, Vec<u8>> = HashMap::new();
        let mut row_of = |i: u32| -> Option<Vec<Relative>> {
            let b = i as usize / BLOCK;
            if !unpacked.contains_key(&b) {
                unpacked.insert(b, self.rows(b)?);
            }
            self.row(&unpacked[&b], i)
        };
        let own = text(w)?;
        let word = &own.word[..];
        // In the order that [`Rows`] has.
        let mut row: Vec<(Relative, f32)> = row_of(w)?.into_iter().map(|r| text(r.word).map(|t| (r, t.heard[0]))).collect::<Option<_>>()?;
        row.sort_by(|(a, x), (b, y)| b.likely.total_cmp(&a.likely).then(y.total_cmp(x)).then(a.word.cmp(&b.word)));
        let mut thirds: HashMap<u32, Vec<u16>> = HashMap::new();
        let mut ways: Map<Ways> = Map::default();
        for (m, _) in row.iter().take(ASKED).take_while(|r| r.0.likely >= LIKELY) {
            let third = text(m.word)?.word;
            let theirs = row_of(m.word)?;
            let mine = theirs.iter().find(|r| r.word == w).map_or_else(|| self.letters.piece(&self.code(&third), &self.code(word)), |r| r.piece);
            for c in theirs.iter().filter(|c| c.word != w) {
                ways.entry(c.word as u64).or_default().add(m.likely * c.likely, m.word, || mine.over(c.piece));
            }
            thirds.insert(m.word, third.encode_utf16().collect());
        }
        let x: Vec<u16> = word.encode_utf16().collect();
        let mut all: Vec<(u32, f32, Ways)> = row.iter().map(|(r, _)| (r.word, r.likely, ways.remove(&(r.word as u64)).unwrap_or_default())).collect();
        all.extend(ways.iter().filter(|(_, e)| e.best >= NEW).map(|(c, e)| (*c as u32, UNSEEN, *e)));
        let mut out = Vec::new();
        for (c, before, e) in all {
            let other = text(c)?;
            let y: Vec<u16> = other.word.encode_utf16().collect();
            let inside = thirds.get(&e.by).filter(|_| e.best > 0.0).map_or(0, |t| has(&x, t) as u8 + has(&y, t) as u8);
            let p = two.part(&e.numbers(before, inside));
            if p >= least {
                let (kind, s) = (kind(&x, &y), shape(&x, &y, own.heard, other.heard));
                let x = [p, before, s[0], s[1], s[2], s[3], s[4], s[5], s[6], ((s[0] + 0.005) / (s[1] + 0.005)).ln(), 0.0, 0.0];
                out.push((kind, Near { word: other.word, place: p, likely: p, x }));
            }
        }
        // How common a word is says something beside its neighbours only: collections are of all sizes.
        for (from, to) in [(DC, POP), (VOICES, VOP)] {
            let mut all: Vec<f32> = out.iter().map(|r| r.1.x[from]).collect();
            all.sort_unstable_by(f32::total_cmp);
            for (_, r) in &mut out {
                let v = r.x[from];
                r.x[to] = (all.partition_point(|x| *x < v) + all.partition_point(|x| *x <= v)) as f32 / (2 * all.len()) as f32;
            }
        }
        if let Some(m) = three {
            // What the editors would name, but a word that may be a stranger is worse than one that is missed.
            out.iter_mut().for_each(|(_, r)| r.place = m.part(&r.x) * r.likely.powi(4));
        }
        let by_place = |a: &(usize, Near), b: &(usize, Near)| b.1.place.total_cmp(&a.1.place).then(a.1.word.cmp(&b.1.word));
        out.sort_by(by_place);
        let mut many = [0i32; 4];
        for (kind, r) in &mut out {
            r.place *= AGAIN.powi(many[*kind].min(30));
            many[*kind] += 1;
        }
        out.sort_by(by_place);
        Some(out.into_iter().map(|r| r.1).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{family::Words, shared::{joined, Masks}};
    use super::*;
    use std::sync::Arc;

    #[test]
    fn steps_and_numbers() {
        for p in [0.1, 0.25, 0.5, 0.9, 0.99] {
            assert!((likely(step(p)) - p).abs() < 0.03, "{p}");
        }
        for n in [0, 1, -1, 77, -4_000_000, 4_000_000] {
            assert_eq!(back(zigzag(n)), n);
        }
    }

    #[test]
    fn kinds_of_relatives() {
        let of = |a: &str, b: &str| kind(&a.encode_utf16().collect::<Vec<_>>(), &b.encode_utf16().collect::<Vec<_>>());
        assert_eq!(["abfliegen", "flieger", "flug"].map(|w| of("fliegen", w)), [0, 1, 3]);
        assert_eq!((of("abflug", "flug"), of("tor", "tür")), (2, 3));
    }

    #[test]
    fn a_web_is_read_as_it_was_written() {
        let of = |w: &str| w.encode_utf16().collect::<Vec<u16>>();
        let mut names: Vec<String> = ["abflug", "fliege", "fliegen", "flug", "tor", "tör", "tür"].map(String::from).into();
        names.extend((b'a'..=b'z').flat_map(|a| ["b", "ung"].map(|end| format!("{}o{end}", a as char))));
        names.sort_by_key(|w| of(w));
        let mut words = Words::default();
        names.iter().for_each(|w| _ = words.push(&of(w)));
        let known = names.iter().map(|w| if w == "flug" { 2 } else { 1 }).collect();
        let mut t = Tongue::new(words, known, 2, 1);
        t.masks = Masks::new(names.len(), &[]);
        t.links = joined(names.len(), vec![]);
        t.learn(1);
        let id = |w: &str| t.find(&of(w)).unwrap();
        let pairs = [("fliegen", "flug", 0.9), ("abflug", "flug", 0.9), ("fliege", "fliegen", 0.5)];
        let mut rows = Rows::new(&t.known, pairs.map(|(a, b, p)| Rows::pack(id(a), id(b), p)).into(), 10, 1);
        rows.mark(&t, 1);
        let rules = [Rule::new("en", "st"), Rule::new("", "s")];
        let web = Web::open(Arc::new(save(&t, &rows, &rules))).unwrap();
        for (i, w) in names.iter().enumerate() {
            assert_eq!(web.find(w), Some(i as u32), "{w}");
            let mut own: Vec<_> = rows.marked(i as u32).collect();
            own.sort_by_key(|r| r.0);
            let read = web.row(&web.rows(i / BLOCK).unwrap(), i as u32).unwrap();
            assert_eq!(read.iter().map(|r| (r.word, r.likely, r.piece)).collect::<Vec<_>>(), own, "{w}");
        }
        // Likely where the first look says so, less so where only a third word does.
        let two = Trees::read("0 1 5  0 0.3 1 2 0  1 0.3 3 4 0  -1 0 0 0 3  -1 0 0 0 -3  -1 0 0 0 1").unwrap();
        let row = web.near("fliegen", &two, None, 0.5).unwrap();
        assert_eq!(row.iter().map(|r| &r.word[..]).collect::<Vec<_>>(), ["fliege", "flug", "abflug"]);
        assert_eq!((row[2].x[1], row[1].x[2]), (UNSEEN, 1.0));
        assert_eq!((row[0].x[POP], row[1].x[POP]), (1.0 / 3.0, 5.0 / 6.0));
        assert!(web.near("fluss", &two, None, 0.5).is_none());
        // Forms have what their words have.
        assert_eq!(web.near("fliegst", &two, None, 0.5).unwrap().len(), 3);
        assert_eq!(web.near("flugs", &two, None, 0.5).unwrap()[0].word, "abflug");
    }
}
