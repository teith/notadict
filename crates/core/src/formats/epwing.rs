//! EPWING and Electronic Book, the formats of Japanese dictionaries on discs. `CATALOGS` or
//! `CATALOG` lists the books of a disc, and each has a folder of its own with the text (`HONMON`),
//! pictures, sounds and the shapes of letters that no standard has. Written with the help of
//! the EB library of Motoyuki Kasahara, which is free under the BSD licence.

mod packed;

use super::{dsl::{escape, heads_html, url_encode}, Article, Dictionary, Meta, Sink};
use crate::{bad, engine::Vfs, io::read_all, Result};
use base64::Engine as _;
use packed::{be, Packed, PAGE};
use std::{collections::HashMap, sync::OnceLock};
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Letters {
    Latin1,
    /// Two bytes for each.
    Jis,
    /// Those of GB 2312 too: their second byte is above 0xa0. Some signs mean other things.
    Chinese,
    Utf8,
}

pub struct Epwing {
    meta: Meta,
    letters: Letters,
    books: Vec<Book>,
}

/// One of the dictionaries of the disc.
struct Book {
    title: String,
    /// Its folder, beside the list of books.
    folder: String,
    /// The page with the table of contents.
    contents: u64,
    /// Electronic Book, the older of the two formats.
    old: bool,
    text: Packed,
    /// Files of their own for pictures and sounds.
    pictures: Option<Packed>,
    sounds: Option<Packed>,
    /// What letters of the book are in Unicode, from a file that readers make.
    unicode: Option<crate::Source>,
    known: OnceLock<HashMap<(bool, u16), String>>,
    /// Files with letters, wide ones and narrow ones, the best first.
    fonts: [Vec<(usize, Packed)>; 2],
    sets: [OnceLock<Option<Font>>; 2],
}

/// Heights of letters, and widths of wide and of narrow ones.
const SIZES: [(usize, [usize; 2]); 4] = [(16, [16, 8]), (24, [24, 16]), (30, [32, 16]), (48, [48, 24])];
/// The end of an article is not always marked.
const LONGEST: u64 = 512 << 10;
/// Links whose words are looked for in one article: each costs a look at another place.
const LINKS: usize = 500;

/// Letters of the book itself.
struct Font {
    size: usize,
    /// The first one, how many there are, and the place of their shapes.
    first: u16,
    count: u64,
    at: u64,
    /// Which of the files, or the text itself.
    file: Option<usize>,
}

/// A name in a field of fixed length.
fn name(b: &[u8]) -> Option<String> {
    let b = b.split(|&b| b == 0 || b == b' ').next()?;
    (!b.is_empty() && b.is_ascii() && !b.contains(&b'/')).then(|| String::from_utf8_lossy(b).into_owned())
}

/// The name of a film, in wide letters.
fn film(b: &[u8]) -> Option<String> {
    let name: String = b.chunks_exact(2).take_while(|c| !matches!(c, [0, 0] | [0x21, 0x21])).map(|c| narrow(jis(c[0], c[1]))).collect();
    (!name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(name)
}

/// Decimal digits, two in a byte.
fn bcd(b: &[u8]) -> u64 {
    b.iter().fold(0, |v, &b| v * 100 + (b >> 4) as u64 * 10 + (b & 15) as u64)
}

/// Pages are counted from one.
fn place(page: u64, offset: u64) -> Option<u64> {
    Some(page.checked_sub(1)? * PAGE + offset)
}

fn jis(a: u8, b: u8) -> char {
    static ALL: OnceLock<Vec<char>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let one = |n: usize| encoding_rs::EUC_JP.decode_without_bom_handling(&[(n / 94 + 0xa1) as u8, (n % 94 + 0xa1) as u8]).0.chars().next();
        (0..94 * 94).map(|n| one(n).unwrap_or('\u{fffd}')).collect()
    });
    let n = |b: u8| (b & 0x7f).wrapping_sub(0x21) as usize;
    all.get(n(a) * 94 + n(b)).copied().filter(|_| n(b) < 94).unwrap_or('\u{fffd}')
}

/// Latin letters and digits as wide as Japanese ones become usual ones.
fn narrow(c: char) -> char {
    match c {
        '\u{3000}' => ' ',
        '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap(),
        c => c,
    }
}

impl Letters {
    /// A title or a word of the index, which is filled up with zeros.
    fn decode(self, b: &[u8]) -> String {
        let end = b.iter().rposition(|&b| b != 0).map_or(0, |n| n + 1);
        let text: String = match self {
            Letters::Latin1 => b[..end].iter().map(|&b| b as char).collect(),
            Letters::Utf8 => String::from_utf8_lossy(&b[..end]).into_owned(),
            Letters::Jis | Letters::Chinese => b[..end].chunks_exact(2).map(|c| narrow(jis(c[0], c[1]))).collect(),
        };
        text.trim().into()
    }
}

impl Epwing {
    pub fn open(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let list = read_all(&*vfs.open(path)?)?;
        let old = !path.to_lowercase().ends_with('s');
        let dir = &path[..path.rfind('/').map_or(0, |n| n + 1)];
        if list.len() < 16 || list.len() > 1 << 20 {
            return bad("not a list of electronic books");
        }
        let (count, version) = (be(&list[..2]) as usize, be(&list[2..4]));
        // They mostly have capital letters, and copies small ones.
        let any = |name: &str| [name.to_string(), name.to_uppercase(), name.to_lowercase()].iter().find_map(|n| vfs.later(&format!("{dir}{n}")).ok());
        let letters = match any("LANGUAGE").map(|f| read_all(&*f)) {
            _ if !old && version >= 10 => Letters::Utf8,
            Some(Ok(b)) if b.len() >= 2 && b[..2] == [0, 1] => Letters::Latin1,
            Some(Ok(b)) if b.len() >= 2 && b[..2] == [0, 3] => Letters::Chinese,
            _ => Letters::Jis,
        };
        let size = if old { 40 } else { 164 };
        let mut books = Vec::new();
        for n in 0..count.min(64) {
            let Some(row) = list.get(16 + n * size..16 + (n + 1) * size) else { break };
            let title = letters.decode(&row[2..size.min(82) - if old { 8 } else { 0 }]);
            let Some(folder) = name(if old { &row[32..40] } else { &row[82..90] }) else { continue };
            // Newer discs tell more about each book after the list.
            let more = list.get(16 + (count + n) * size..16 + (count + n + 1) * size).filter(|m| !old && version != 1 && m[4] != 0);
            let file = |sub: &str, name: &str, hint: u8| {
                let found = any(&format!("{folder}/{sub}{name}")).map(|f| Packed::new(f, hint));
                found.or_else(|| any(&format!("{folder}/{sub}{name}.ebz")).map(|f| Packed::new(f, 0)))
            };
            let data = if old { "" } else { "DATA/" };
            let main = more.and_then(|m| name(&m[4..12])).unwrap_or(if old { "START" } else { "HONMON" }.into());
            let Some(text) = file(data, &main, more.map_or(0, |m| m[55])) else { continue };
            // What the two other files are: 1 is sounds, 2 is pictures.
            let other = |kind: u8| {
                let m = more?;
                let (at, hint) = if m[42] & 3 == kind { (44, m[54]) } else if m[41] & 3 == kind { (56, m[53]) } else { return None };
                file(data, &name(&m[at..at + 8]).filter(|n| *n != main)?, hint)
            };
            let (pictures, sounds) = (other(2), other(1));
            let fonts = [18, 50].map(|at| {
                let of = |i: usize| Some((i, file("GAIJI/", &name(&row[82 + at + i * 8..][..8])?, 0)?));
                if old { vec![] } else { [3, 2, 1, 0].into_iter().filter(|i| 82 + at + i * 8 + 8 <= size).filter_map(of).collect() }
            });
            let contents = if old { 1 } else { be(&row[94..96]) };
            let unicode = any(&format!("{folder}.map"));
            let (known, sets) = Default::default();
            books.push(Book { title, folder, contents, old, text, pictures, sounds, unicode, known, fonts, sets });
        }
        if books.is_empty() {
            return bad("the books of this list are not there");
        }
        for b in books.iter_mut().filter(|b| b.old) {
            b.unpack_old();
        }
        let titles: Vec<_> = books.iter().map(|b| b.title.as_str()).filter(|t| !t.is_empty()).collect();
        let mut title = titles.join(" · ");
        if title.chars().count() > 60 {
            title = format!("{}…", titles[0]);
        }
        if title.is_empty() {
            title = dir.trim_end_matches('/').rsplit('/').next().filter(|d| !d.is_empty()).unwrap_or("EPWING").into();
        }
        let japanese = if letters == Letters::Latin1 { "" } else { "ja" };
        let meta = Meta { name: title, format: if old { "EB" } else { "EPWING" }.into(), from: japanese.into(), to: japanese.into() };
        Ok(Epwing { meta, letters, books })
    }
}

/// What a line of the table of contents is about.
struct Part {
    kind: u8,
    page: u64,
    pages: u64,
}

/// What is met in a text.
enum Met<'a> {
    Letter(char),
    /// One of the letters of the book.
    Own { narrow: bool, code: u16 },
    /// A sign with its number and what follows it.
    Sign(u8, &'a [u8]),
}

impl Book {
    fn contents(&self) -> Result<Vec<Part>> {
        let page = self.text.read(self.contents.saturating_sub(1) * PAGE, PAGE as usize)?;
        let rows = page.chunks_exact(16).skip(1).take(page[1] as usize);
        Ok(rows.map(|r| Part { kind: r[0], page: be(&r[2..6]), pages: be(&r[6..10]) }).filter(|p| p.page > 0).collect())
    }

    /// Sony packed the articles of some books, and only the table of contents tells it.
    fn unpack_old(&mut self) {
        let Ok(all) = self.contents() else { return };
        let of = |kind: u8| all.iter().find(|p| p.kind == kind);
        let (Some(text), Some(places), Some(packed)) = (of(0), of(0x22), of(0x21)) else { return };
        if self.text.is_plain() {
            let at = |p: &Part| (p.page - 1) * PAGE;
            self.text = Packed::sebxa(self.text.source(), at(places), at(packed), at(text), at(text) + text.pages * PAGE);
        }
    }

    /// Goes through a text from a place on until `f` has had enough or the text ends.
    fn read(&self, letters: Letters, mut pos: u64, most: u64, f: &mut dyn FnMut(Met) -> bool) -> Result<()> {
        let end = pos + most;
        let (mut data, mut at) = (Vec::new(), 0);
        let mut size = 512;
        let mut thin = false;
        // Until this sign everything is about something else, such as data for programs.
        let mut skip = None;
        while pos < end {
            // No sign is longer than 46 bytes.
            if data.len() - at < 46 {
                data = self.text.up_to(pos, size)?;
                (at, size) = (0, (size * 4).min(16 << 10));
            }
            let b = &data[at..];
            let Some(&first) = b.first() else { break };
            if first == 0x1f {
                let Some(&sign) = b.get(1) else { break };
                let after = |n: usize| b.get(n).copied().unwrap_or(0);
                // Books of the older kind may leave out what follows a sign.
                let short = self.old && after(2) >= 0x1f;
                let len = match sign {
                    0x03 => return Ok(()),
                    0x09 | 0x41 | 0x14 | 0x4c | 0xd0 | 0xd1 => 4,
                    0x1c | 0x1d if letters == Letters::Chinese => 2,
                    0x1a..=0x1f | 0xe0 if !short => 4,
                    0x42 if after(2) == 0 => 4,
                    0x45 if after(2) != 0x1f => 4,
                    0x39 => 46,
                    0x3c | 0x4d => 20,
                    0x44 => 12,
                    0x4a => 18,
                    0x4b | 0x52 | 0x62..=0x64 => 8,
                    0x4f => 34,
                    0x53 => 10,
                    _ => 2,
                };
                let Some(rest) = b.get(2..len) else { break };
                match sign {
                    0x04 => thin = true,
                    0x05 => thin = false,
                    _ => {}
                }
                if skip == Some(sign) {
                    skip = None;
                } else if skip.is_none() {
                    skip = match sign {
                        0x14 => Some(0x15),
                        0x35..=0x38 | 0x3a | 0x3b | 0x3d..=0x3f | 0x49 | 0x4e | 0x70..=0x8f => Some(sign + 0x20),
                        0xe4 | 0xe6 | 0xe8 | 0xea | 0xec | 0xee | 0xf0 | 0xf2 | 0xf4 | 0xf6 | 0xf8 | 0xfa | 0xfc | 0xfe => Some(sign + 1),
                        _ => None,
                    };
                    let met = match sign {
                        0xd0 | 0xd1 => Met::Own { narrow: sign == 0xd0, code: be(rest) as u16 | 0x8080 },
                        _ => Met::Sign(sign, rest),
                    };
                    if skip.is_none() && !f(met) {
                        return Ok(());
                    }
                }
                (pos, at) = (pos + len as u64, at + len);
                continue;
            }
            let second = b.get(1).copied().unwrap_or(0);
            let (met, len) = match letters {
                Letters::Latin1 if matches!(first, 0x20..=0x7e | 0xa0..) => (Some(Met::Letter(first as char)), 1),
                Letters::Latin1 => (Some(Met::Own { narrow: true, code: be(&[first, second]) as u16 }), 2),
                Letters::Utf8 => {
                    let len = match first {
                        0..=0x7f => 1,
                        0xf0.. => 4,
                        0xe0.. => 3,
                        _ => 2,
                    };
                    let c = b.get(..len).and_then(|b| std::str::from_utf8(b).ok()).and_then(|s| s.chars().next());
                    (c.filter(|&c| c >= ' ').map(Met::Letter), if c.is_some() { len } else { 1 })
                }
                Letters::Jis | Letters::Chinese => {
                    let met = match (first, second) {
                        (0x21..=0x7e, 0x21..=0x7e) => {
                            let c = jis(first, second);
                            Some(Met::Letter(if thin { narrow(c) } else { c }))
                        }
                        (0x21..=0x7e, 0xa1..=0xfe) => {
                            encoding_rs::GBK.decode_without_bom_handling(&[first | 0x80, second]).0.chars().next().map(Met::Letter)
                        }
                        (0xa1..=0xfe, 0x21..=0x7e) => Some(Met::Own { narrow: thin, code: be(&[first, second]) as u16 }),
                        _ => None,
                    };
                    (met, 2)
                }
            };
            if let Some(met) = met.filter(|_| skip.is_none()) {
                if !f(met) {
                    return Ok(());
                }
            }
            (pos, at) = (pos + len as u64, at + len.min(b.len()));
        }
        Ok(())
    }

    /// A letter of the book in Unicode, when somebody has found it out.
    fn known(&self, narrow: bool, code: u16) -> Option<&str> {
        let load = || {
            let text = self.unicode.as_ref().and_then(|f| read_all(&**f).ok()).unwrap_or_default();
            let mut all = HashMap::new();
            // `hA121	u00E1	a`: which one, what it is, and what may stand for it.
            for line in String::from_utf8_lossy(&text).lines() {
                let mut fields = line.trim_start_matches('\u{feff}').split('\t').map(str::trim);
                let (Some(which), Some(what)) = (fields.next(), fields.next()) else { continue };
                let (Some(kind), Some(Ok(code))) = (which.chars().next(), which.get(1..).map(|c| u16::from_str_radix(c, 16))) else { continue };
                let one = |c: &str| u32::from_str_radix(c.trim().strip_prefix(['u', 'U'])?, 16).ok().and_then(char::from_u32);
                let letters: Option<String> = what.split(',').map(one).collect();
                if let Some(s) = letters.or(fields.next().map(str::to_string)).filter(|s| !s.is_empty()) {
                    all.insert((kind == 'h', code), s);
                }
            }
            all
        };
        self.known.get_or_init(load).get(&(narrow, code)).map(String::as_str)
    }

    fn file(&self, font: &Font, narrow: bool) -> &Packed {
        font.file.map_or(&self.text, |i| &self.fonts[narrow as usize][i].1)
    }

    fn font(&self, letters: Letters, narrow: bool) -> Option<&Font> {
        let open = |file: Option<usize>, size: usize, page: u64| {
            let mut font = Font { size, first: 0, count: 0, at: page * PAGE, file };
            let head = self.file(&font, narrow).read((page - 1) * PAGE, 16).ok()?;
            (font.first, font.count) = (be(&head[10..12]) as u16, be(&head[12..14]));
            let first = (font.first & 0xff) as u8;
            let right = if letters == Letters::Latin1 { (1..=0xfe).contains(&first) } else { (0x21..=0x7e).contains(&first) };
            (font.count > 0 && right).then_some(font)
        };
        let find = || {
            if self.old {
                let all = self.contents().ok()?;
                // Wide and narrow ones follow each other, each size in its turn.
                return [3, 2, 1, 0].into_iter().find_map(|i| {
                    let part = all.iter().find(|p| p.kind == 0xf1 + i as u8 * 2 + narrow as u8)?;
                    open(None, i, part.page)
                });
            }
            self.fonts[narrow as usize].iter().enumerate().find_map(|(n, f)| open(Some(n), f.0, 1))
        };
        self.sets[narrow as usize].get_or_init(find).as_ref()
    }

    /// The shape of a letter as a picture that takes the colour of the text around it.
    fn shape(&self, letters: Letters, narrow: bool, code: u16) -> Option<String> {
        let font = self.font(letters, narrow)?;
        let (height, widths) = SIZES[font.size];
        let width = widths[narrow as usize];
        let (row, least) = if letters == Letters::Latin1 { (0xfe, 1) } else { (0x5e, 0x21) };
        let number = |c: u16| ((c >> 8) as u64 * row + (c & 0xff) as u64).checked_sub(least);
        let n = number(code)?.checked_sub(number(font.first)?).filter(|&n| n < font.count)?;
        // Shapes are not cut by the borders of 1 KB.
        let bytes = width / 8 * height;
        let each = 1024 / bytes as u64;
        let bits = self.file(font, narrow).read(font.at + n / each * 1024 + n % each * bytes as u64, bytes).ok()?;
        let png = png(width, height, &bits, true)?;
        let data = base64::engine::general_purpose::STANDARD.encode(png);
        let mask = "var(--g) 0 0/100% 100% no-repeat";
        Some(format!(
            "<i style=\"--g:url(data:image/png;base64,{data});display:inline-block;width:{:.2}em;height:1em;vertical-align:-.12em;background:currentColor;-webkit-mask:{mask};mask:{mask}\"></i>",
            width as f32 / height as f32
        ))
    }

    /// The first line of a text. Letters that nobody has found out are U+FFFD.
    fn line(&self, letters: Letters, pos: u64) -> Result<String> {
        let mut out = String::new();
        self.read(letters, pos, PAGE, &mut |met| {
            match met {
                Met::Letter(c) => out.push(c),
                Met::Own { narrow, code } => out.push_str(self.known(narrow, code).unwrap_or("\u{fffd}")),
                Met::Sign(0x0a, _) => return out.trim().is_empty(),
                Met::Sign(..) => {}
            }
            out.len() < 600
        })?;
        Ok(out.trim().into())
    }
}

/// A picture of one bit for each point.
fn png(width: usize, height: usize, bits: &[u8], clear: bool) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, width as u32, height as u32);
    e.set_color(png::ColorType::Indexed);
    e.set_depth(png::BitDepth::One);
    e.set_palette(&[255, 255, 255, 0, 0, 0][..]);
    if clear {
        e.set_trns(&[0, 255][..]);
    }
    let mut w = e.write_header().ok()?;
    w.write_image_data(bits).ok()?;
    w.finish().ok()?;
    Some(out)
}

/// Words are kept in the index without anything that could be written in two ways. This makes
/// a part of a heading comparable to them: "コーヒー" may be there as "こひ" or "こおひい".
fn keys(text: &str) -> [String; 2] {
    let (mut long, mut short) = (String::new(), String::new());
    for c in text.nfkd() {
        let c = match c {
            '\u{30a1}'..='\u{30f6}' => char::from_u32(c as u32 - 0x60).unwrap(),
            c => c,
        };
        const SMALL: &str = "ぁあぃいぅうぇえぉおっつゃやゅゆょよゎわゕかゖけ";
        let mut all = SMALL.chars();
        let mut big = c;
        while let (Some(s), Some(b)) = (all.next(), all.next()) {
            if s == c {
                big = b;
            }
        }
        if c == 'ー' {
            const ROWS: [&str; 5] = ["あかさたなはまやらわ", "いきしちにひみり", "うくすつぬふむゆる", "えけせてねへめれ", "おこそとのほもよろを"];
            let last = long.chars().last();
            long.extend(ROWS.iter().find(|r| last.is_some_and(|l| r.contains(l))).and_then(|r| r.chars().next()));
        } else if big.is_alphanumeric() {
            let c = big.to_lowercase();
            long.extend(c.clone());
            short.extend(c);
        }
    }
    [long, short]
}

/// How a word of a heading is shown: "ちみ‐もうりょう" without what separates its parts.
fn tidy(part: &str) -> String {
    let part: String = part.chars().map(narrow).collect();
    let japanese = part.chars().any(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}'));
    part.chars().filter(|c| !japanese || !matches!(c, '‐' | '-' | '・' | '･' | '|' | '｜' | ' ')).collect::<String>().trim().into()
}

/// The word of the index as the heading writes it.
fn written(key: &str, heading: &str) -> String {
    const ENDS: &[char] = &['【', '】', '（', '）', '(', ')', '〔', '〕', '《', '》', '〈', '〉', '［', '］', '[', ']', '｛', '｝', '〖', '〗', '〘', '〙', '「', '」', '『', '』', '、', ',', '，', ';', '；', '/', '／', '＝', '='];
    let wanted = keys(key);
    let same = |part: &str| {
        let k = keys(part);
        !k[0].is_empty() && wanted.contains(&k[0]) || !k[1].is_empty() && wanted.contains(&k[1])
    };
    let whole = std::iter::once(heading);
    let parts = heading.split(ENDS);
    let words = heading.split(|c: char| c.is_whitespace() || c == '・' || ENDS.contains(&c));
    if let Some(part) = whole.chain(parts).chain(words).find(|p| same(p)) {
        let part = tidy(part);
        if !part.is_empty() && !part.contains('\u{fffd}') {
            return part;
        }
    }
    // The index has capital letters only.
    if key.chars().any(|c| c.is_ascii_lowercase()) { key.into() } else { key.to_lowercase() }
}

/// A word that leads to the article with this first line.
fn target(line: &str) -> String {
    let end = line.find(['【', '〔', '［', '[', '《', '〖', '（', '\t']).filter(|&n| n > 0).unwrap_or(line.len());
    tidy(line[..end].split("\u{3000}").next().unwrap())
}

impl Epwing {
    /// Goes through the words of an index: the lowest pages follow one another.
    fn words(&self, number: usize, root: u64, pages: u64, sink: &mut dyn Sink) -> Result<()> {
        let book = &self.books[number];
        let mut page = root;
        let mut data = book.text.read((page - 1) * PAGE, PAGE as usize)?;
        for _ in 0..8 {
            if data[0] & 0x80 != 0 {
                break;
            }
            // The first of the pages below.
            let at = 4 + data[1] as usize;
            page = be(&data[at..at + 4]);
            if page == 0 {
                return bad("the index is damaged");
            }
            data = book.text.read((page - 1) * PAGE, PAGE as usize)?;
        }
        let mut before = (0, String::new());
        let mut add = |key: &[u8], places: &[u8]| -> Result<()> {
            let of = |at: usize| place(be(&places[at..at + 4]), be(&places[at + 4..at + 6]));
            let (Some(text), heading) = (of(0), of(6)) else { return Ok(()) };
            let key = self.letters.decode(key);
            if key.is_empty() {
                return Ok(());
            }
            // Several words may share a heading.
            let at = heading.unwrap_or(text);
            if before.0 != at + 1 {
                before = (at + 1, book.line(self.letters, at).unwrap_or_default());
            }
            sink.word(&written(&key, &before.1), (text, number as u64));
            Ok(())
        };
        for _ in 0..pages.max(1) {
            if data[0] & 0x80 == 0 {
                break;
            }
            let (fixed, count) = (data[1] as usize, be(&data[2..4]));
            let mut at = 4;
            let mut group = Vec::new();
            for _ in 0..count {
                let b = &data[at..];
                let Some(&first) = b.first() else { break };
                let second = b.get(1).copied().unwrap_or(0) as usize;
                // How long the word is, where it begins, and whether places follow it.
                let (from, len, found) = match (data[0] & 0x10 != 0, fixed) {
                    (false, 0) => (1, first as usize, true),
                    (false, n) => (0, n, true),
                    (true, _) => match first {
                        0x00 => (2, second, true),
                        0x80 => (4, second, false),
                        0xc0 => (2, second, true),
                        _ => break,
                    },
                };
                let Some(key) = b.get(from..from + len) else { break };
                if !found {
                    group = key.to_vec();
                    at += from + len;
                    continue;
                }
                let Some(places) = b.get(from + len..from + len + 12) else { break };
                add(if data[0] & 0x10 != 0 && first == 0xc0 && len == 0 { &group } else { key }, places)?;
                at += from + len + 12;
            }
            if data[0] & 0x20 != 0 {
                break;
            }
            page += 1;
            data = match book.text.read((page - 1) * PAGE, PAGE as usize) {
                Ok(d) => d,
                Err(_) => break,
            };
        }
        Ok(())
    }

    fn html(&self, number: usize, pos: u64, word: &str) -> Result<String> {
        let book = &self.books[number];
        let mut out = String::new();
        // Lines have margins, so they are put together one by one.
        let mut line = String::new();
        let mut margin = 0u64;
        let mut open: Vec<(u8, &str)> = Vec::new();
        let (mut stop, mut letters) = (None, 0);
        // Where a link begins, or a picture.
        let mut link = None;
        let mut size = (0, 0);
        let mut links = 0;
        let mut first: Option<String> = None;
        let mut plain = String::new();
        let mut end_line = |line: &mut String, plain: &mut String, margin: u64, open: &[(u8, &str)]| {
            open.iter().rev().for_each(|o| line.push_str(&format!("</{}>", o.1.split(' ').next().unwrap())));
            if first.is_none() && !plain.trim().is_empty() {
                first = Some(std::mem::take(plain));
                // Books begin an article with its heading, but it may also be all in one line.
                let key = |t: &str| keys(t)[0].clone();
                let has = key(first.as_ref().unwrap()).contains(&key(word)) && first.as_ref().unwrap().chars().count() < 120;
                if has {
                    out.push_str(&format!("<div class=\"heads\"><h3>{line}</h3></div>"));
                } else {
                    out.push_str(&heads_html(&[word]));
                    out.push_str(&format!("<div>{line}</div>"));
                }
            } else if line.is_empty() {
                // Not more than one empty line.
                if !out.ends_with("<br>") && first.is_some() {
                    out.push_str("<br>");
                }
            } else if margin > 1 {
                out.push_str(&format!("<div style=\"margin-left:{:.1}em\">{line}</div>", (margin - 1).min(9) as f32 * 0.8));
            } else {
                out.push_str(&format!("<div>{line}</div>"));
            }
            line.clear();
            plain.clear();
            open.iter().for_each(|o| line.push_str(&format!("<{}>", o.1)));
        };
        let file = |kind: &str, a: u64, b: &str| format!("epwing/{number}/{kind}-{a}{b}");
        let image = |name: String| format!("<img src=\"{name}\">");
        book.read(self.letters, pos, LONGEST, &mut |met| {
            let (sign, b) = match met {
                Met::Letter(c) => {
                    letters += 1;
                    plain.push(c);
                    escape(&mut line, c.encode_utf8(&mut [0; 4]));
                    return true;
                }
                Met::Own { narrow, code } => {
                    letters += 1;
                    match (book.known(narrow, code), book.shape(self.letters, narrow, code)) {
                        (Some(s), _) => {
                            plain.push_str(s);
                            escape(&mut line, s);
                        }
                        (None, shape) => line.push_str(shape.as_deref().unwrap_or("〓")),
                    }
                    return true;
                }
                Met::Sign(sign, b) => (sign, b),
            };
            let mut begin = |line: &mut String, end: u8, tag: &'static str| {
                open.push((end, tag));
                line.push_str(&format!("<{tag}>"));
            };
            match sign {
                0x09 => margin = be(b),
                0x0a => end_line(&mut line, &mut plain, margin, &open),
                0x06 => begin(&mut line, 0x07, "sub"),
                0x0e => begin(&mut line, 0x0f, "sup"),
                0x12 => begin(&mut line, 0x13, "em"),
                0xe0 => begin(&mut line, 0xe1, if be(b) == 1 { "i" } else { "b" }),
                0x07 | 0x0f | 0x13 | 0xe1 => {
                    if let Some(n) = open.iter().rposition(|o| o.0 == sign) {
                        let after = open.split_off(n);
                        after.iter().rev().for_each(|o| line.push_str(&format!("</{}>", o.1)));
                        after[1..].iter().for_each(|o| line.push_str(&format!("<{}>", o.1)));
                        open.extend_from_slice(&after[1..]);
                    }
                }
                0x41 => {
                    // The next article begins with the same sign as this one.
                    let what = be(b);
                    if letters > 0 && stop == Some(what) {
                        return false;
                    }
                    stop.get_or_insert(what);
                }
                0x42 => link = Some((line.len(), plain.len())),
                0x62 => {
                    let Some((at, before)) = link.take().filter(|l| l.0 <= line.len() && l.1 <= plain.len()) else { return true };
                    let mut to = String::new();
                    links += 1;
                    if let Some(pos) = place(bcd(&b[..4]), bcd(&b[4..6])).filter(|_| links < LINKS) {
                        to = target(&book.line(self.letters, pos).unwrap_or_default());
                    }
                    if to.is_empty() || to.contains('\u{fffd}') {
                        to = tidy(plain[before..].trim_start_matches(['→', '⇒', '⇨', '☞']));
                    }
                    if !to.is_empty() && line.len() > at {
                        line.insert_str(at, &format!("<a href=\"entry://{}\">", url_encode(&to)));
                        line.push_str("</a>");
                    }
                }
                // Pictures of black points. How large they are comes first, where they are last.
                0x44 => size = (bcd(&b[6..10]), bcd(&b[2..6])),
                0x32 => size = (0, 0),
                0x64 | 0x52 | 0x4b => {
                    let mut pos = place(bcd(&b[..4]), bcd(&b[4..6]));
                    if sign == 0x4b || size.0 == 0 || size.1 == 0 {
                        (pos, size) = pos.and_then(|p| book.picture(p)).map_or((None, size), |p| (Some(p.0), p.1));
                    }
                    if let Some(pos) = pos {
                        line.push_str(&image(file("points", pos, &format!("-{}-{}.png", size.0, size.1))));
                    }
                    size = (0, 0);
                }
                0x4d | 0x3c => {
                    if let Some(pos) = place(bcd(&b[12..16]), bcd(&b[16..18])) {
                        line.push_str(&image(file("picture", pos, if b[0] == 0 { ".bmp" } else { ".jpg" })));
                    }
                }
                0x4a => {
                    let (from, to) = (place(bcd(&b[4..8]), bcd(&b[8..10])), place(bcd(&b[10..14]), bcd(&b[14..16])));
                    // The second kind is notes for a synthesizer.
                    if let (Some(from), Some(to), false) = (from, to, b[0] == 2) {
                        line.push_str(&format!("<a class=\"snd\" href=\"sound://{}\"></a>", file("sound", from, &format!("-{to}.wav"))));
                    }
                }
                // Films are files of their own. The engine finds them, as all that lies beside a dictionary.
                0x39 => {
                    if let Some(name) = film(&b[20..36]) {
                        line.push_str(&format!("<a class=\"film\" href=\"sound://{}\"></a>", url_encode(&format!("{}/MOVIE/{name}", book.folder))));
                    }
                }
                _ => {}
            }
            true
        })?;
        if !line.is_empty() {
            end_line(&mut line, &mut plain, margin, &open);
        }
        if first.is_none() && out.is_empty() {
            return bad("the article is empty");
        }
        if self.books.len() > 1 && !book.title.is_empty() {
            out.push_str("<div class=\"com\">");
            escape(&mut out, &book.title);
            out.push_str("</div>");
        }
        Ok(out)
    }
}

impl Book {
    /// A picture that other places refer to: where its points are, and how large it is.
    fn picture(&self, pos: u64) -> Option<(u64, (u64, u64))> {
        let b = self.text.up_to(pos, 22).ok().filter(|b| b.len() == 22)?;
        if b[..2] != [0x1f, 0x45] || b[4..6] != [0x1f, 0x31] {
            return None;
        }
        let at = [12, 14].into_iter().find(|&n| b[n..n + 2] == [0x1f, 0x51])? + 2;
        Some((place(bcd(&b[at..at + 4]), bcd(&b[at + 4..at + 6]))?, (bcd(&b[8..10]), bcd(&b[10..12]))))
    }

    fn sound(&self, from: u64, to: u64) -> Result<Vec<u8>> {
        let file = self.sounds.as_ref().unwrap_or(&self.text);
        let mut len = (to + 1).saturating_sub(from).min(64 << 20) as usize;
        let mut head = file.read(from, 4)?;
        let mut from = from;
        if head == b"fmt " {
            head = file.read(from, 32)?;
            from += 32;
            len = len.saturating_sub(32);
        } else {
            // All sounds are alike, and what they are is told once.
            let part = self.contents()?.into_iter().find(|p| p.kind == 0xd8);
            let Some(part) = part else { return bad("nothing tells the kind of the sound") };
            head = file.read((part.page - 1) * PAGE + 32, 28)?;
            head.extend((len as u32).to_le_bytes());
        }
        let data = file.up_to(from, len)?;
        Ok([b"RIFF".as_slice(), &(len as u32 + 36).to_le_bytes(), b"WAVE", &head, &data].concat())
    }
}

impl Dictionary for Epwing {
    fn meta(&self) -> &Meta {
        &self.meta
    }

    fn about(&self) -> Option<String> {
        let titles: Vec<_> = self.books.iter().map(|b| b.title.as_str()).collect();
        (titles.len() > 1).then(|| titles.join("\n"))
    }

    /// `loc` is the place of the article and the number of the book.
    fn scan(&self, sink: &mut dyn Sink) -> Result<()> {
        let mut last = Ok(());
        let mut any = false;
        for (n, book) in self.books.iter().enumerate() {
            let parts = match book.contents() {
                Ok(p) => p,
                Err(e) => {
                    last = Err(e);
                    continue;
                }
            };
            // The same words in syllables, as they are written, and in Latin letters.
            for part in parts.iter().filter(|p| matches!(p.kind, 0x90..=0x92)) {
                match self.words(n, part.page, part.pages, sink) {
                    Ok(()) => any = true,
                    Err(e) => last = Err(e),
                }
            }
        }
        if any { Ok(()) } else { last }
    }

    fn article(&self, word: &str, loc: (u64, u64)) -> Result<Article> {
        if loc.1 >= self.books.len() as u64 {
            return bad("no such book");
        }
        Ok(Article::Html(self.html(loc.1 as usize, loc.0, word)?))
    }

    /// Those that lie among the texts are known by the part that tells what they are.
    fn has_sound(&self) -> bool {
        self.books.iter().any(|b| b.sounds.is_some() || b.contents().is_ok_and(|all| all.iter().any(|p| p.kind == 0xd8)))
    }

    fn resource(&self, name: &str) -> Result<Option<Vec<u8>>> {
        let Some(name) = name.strip_prefix("epwing/") else { return Ok(None) };
        let Some((book, name)) = name.split_once('/').and_then(|n| Some((self.books.get(n.0.parse::<usize>().ok()?)?, n.1))) else { return Ok(None) };
        let name = name.rsplit_once('.').map_or(name, |n| n.0);
        let mut fields = name.split('-');
        let kind = fields.next().unwrap_or("");
        let n: Vec<u64> = fields.map_while(|f| f.parse().ok()).collect();
        match (kind, &n[..]) {
            ("points", &[pos, width, height]) if (1..=9999).contains(&width) && (1..=9999).contains(&height) => {
                let bits = book.text.read(pos, (width.div_ceil(8) * height) as usize)?;
                Ok(png(width as usize, height as usize, &bits, false))
            }
            ("picture", &[pos]) => {
                let file = book.pictures.as_ref().unwrap_or(&book.text);
                let head = file.read(pos, 8)?;
                if &head[..4] != b"data" {
                    // Its length is not told. Whoever draws it finds the end.
                    return Ok(Some(file.up_to(pos, 1 << 20)?));
                }
                let len = u32::from_le_bytes(head[4..].try_into().unwrap()).min(64 << 20);
                Ok(Some(file.up_to(pos + 8, len as usize)?))
            }
            ("sound", &[from, to]) => book.sound(from, to).map(Some),
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testing::{DirVfs, Words};
    use std::path::Path;

    fn wide(text: &str) -> Vec<u8> {
        encoding_rs::EUC_JP.encode(text).0.iter().map(|b| b & 0x7f).collect()
    }
    fn digits(n: u64, len: usize) -> Vec<u8> {
        (0..len).rev().map(|i| (n / 100u64.pow(i as u32) % 100) as u8).map(|n| n / 10 * 16 + n % 10).collect()
    }
    fn at(n: u64) -> Vec<u8> {
        [digits(n / PAGE + 1, 4), digits(n % PAGE, 2)].concat()
    }

    /// A book of three pages: contents, texts with a picture of points and a sound, words.
    fn text() -> Vec<u8> {
        let mut page = vec![0, 3];
        page.resize(16, 0);
        for (kind, n) in [(0u8, 2u32), (0x91, 3), (0xff, 0)] {
            page.extend([kind, 0]);
            page.extend([n, 1].map(u32::to_be_bytes).concat());
            page.resize(page.len().next_multiple_of(16), 0);
        }
        page.resize(PAGE as usize, 0);
        let (points, sound) = (PAGE + 1500, PAGE + 1600);
        let mut places = Vec::new();
        let mut article = |heading: &str, rest: &[Vec<u8>]| {
            places.push((page.len() as u32 - PAGE as u32) as u16);
            page.extend([0x1f, 0x09, 0, 1, 0x1f, 0x41, 1, 0]);
            page.extend(wide(heading));
            page.extend([0x1f, 0x61, 0x1f, 0x0a]);
            rest.iter().for_each(|r| page.extend(r));
            page.extend([0x1f, 0x0a]);
        };
        article(
            "いぬ【犬】",
            &[
                [[0x1f, 0x44, 0, 0].to_vec(), digits(3, 4), digits(10, 4)].concat(),
                wide("絵"),
                [[0x1f, 0x64].to_vec(), at(points)].concat(),
                [[0x1f, 0x4a, 1, 0, 0, 0].to_vec(), at(sound), at(sound + 32 + 6 - 1)].concat(),
                vec![0x1f, 0x6a, 0x1f, 0x42],
                wide("→猫"),
                [[0x1f, 0x62].to_vec(), at(PAGE * 7)].concat(),
                [vec![0x1f, 0x39], vec![0; 20], wide("ｆＩＬＭ１"), vec![0; 14], vec![0x1f, 0x59]].concat(),
                vec![0x1f, 0x35],
                wide("隠"),
                vec![0x1f, 0x55, 0x1f, 0x04],
                wide("ＡＢ　ｃ"),
                vec![0x1f, 0x05],
            ],
        );
        article("ねこ【猫】", &[wide("本文"), vec![0x1f, 0x0a, 0x1f, 0x0a, 0x1f, 0x0a, 0xa1, 0x21]]);
        page.extend([0x1f, 0x03]);
        page.resize(points as usize, 0);
        page.extend([0xff, 0xc0, 0x80, 0x40, 0xff, 0xc0]);
        page.resize(sound as usize, 0);
        page.extend(b"fmt \x10\0\0\0\x01\0\x01\0\x11\x2b\0\0\x22\x56\0\0\x02\0\x10\0data\x06\0\0\0sounds");
        page.resize(PAGE as usize * 2, 0);
        // A leaf that is the first and the last one, with words of any length.
        page.extend([0xe0, 0, 0, 3]);
        for (word, n) in [("イヌ", 0), ("犬", 0), ("猫", 1)] {
            let word = wide(word);
            page.push(word.len() as u8);
            page.extend(word);
            for _ in 0..2 {
                page.extend(2u32.to_be_bytes());
                page.extend(places[n].to_be_bytes());
            }
        }
        page.resize(PAGE as usize * 3, 0);
        page
    }

    /// Writes a disc of the newer or of the older kind.
    fn disc(dir: &Path, old: bool, text: &[u8]) {
        let title = wide("試験");
        let mut list = [0, 1, 0, 1].to_vec();
        list.resize(16 + 2, 0);
        list.extend(&title);
        list.resize(16 + if old { 32 } else { 82 }, 0);
        list.extend(b"BOOK    ");
        if !old {
            list.extend([0, 0, 0, 0, 0, 1]);
            list.resize(16 + 164, 0);
        }
        let (name, file) = if old { ("CATALOG", "BOOK/START") } else { ("CATALOGS", "BOOK/DATA/HONMON") };
        std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        std::fs::write(dir.join(name), list).unwrap();
        std::fs::write(dir.join(file), text).unwrap();
    }

    fn html(d: &Epwing, w: &(String, (u64, u64))) -> String {
        match d.article(&w.0, w.1) {
            Ok(Article::Html(h)) => h,
            _ => String::new(),
        }
    }

    #[test]
    fn pictures_sounds_and_ends_of_articles() {
        for old in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            disc(dir.path(), old, &text());
            let d = Epwing::open(&DirVfs(dir.path().into()), if old { "CATALOG" } else { "CATALOGS" }).unwrap();
            assert_eq!((&*d.meta().name, &*d.meta().from), ("試験", "ja"));
            let mut found = Words::default();
            d.scan(&mut found).unwrap();
            assert_eq!(found.0.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), ["いぬ", "犬", "猫"]);
            assert_eq!(
                html(&d, &found.0[0]),
                "<div class=\"heads\"><h3>いぬ【犬】</h3></div><div>絵<img src=\"epwing/0/points-3548-10-3.png\">\
                 <a class=\"snd\" href=\"sound://epwing/0/sound-3648-3685.wav\"></a><a href=\"entry://猫\">→猫</a><a class=\"film\" href=\"sound://BOOK/MOVIE/fILM1\"></a>AB c</div>"
                    .replace("entry://猫", &format!("entry://{}", url_encode("猫")))
            );
            assert_eq!(html(&d, &found.0[2]), "<div class=\"heads\"><h3>ねこ【猫】</h3></div><div>本文</div><br><div>〓</div>");
            let picture = d.resource("epwing/0/points-3548-10-3.png").unwrap().unwrap();
            let mut r = png::Decoder::new(std::io::Cursor::new(picture)).read_info().unwrap();
            assert_eq!((r.info().width, r.info().height), (10, 3));
            let mut bits = vec![0; r.output_buffer_size().unwrap()];
            r.next_frame(&mut bits).unwrap();
            assert_eq!(bits, [0xff, 0xc0, 0x80, 0x40, 0xff, 0xc0]);
            let sound = d.resource("epwing/0/sound-3648-3685.wav").unwrap().unwrap();
            assert!(sound.starts_with(b"RIFF\x2a\0\0\0WAVEfmt ") && sound.ends_with(b"data\x06\0\0\0sounds"));
            assert!(d.resource("epwing/7/points-1-1-1.png").unwrap().is_none() && d.resource("a.png").unwrap().is_none());
        }
    }

    /// Made with FreePWING, the tool that such dictionaries are made with, and packed by ebzip.
    #[test]
    fn a_whole_book() {
        let d = Epwing::open(&DirVfs::fixtures(), "epwing/CATALOGS").unwrap();
        assert_eq!(d.meta().name, "試験辞典");
        let mut found = Words::default();
        d.scan(&mut found).unwrap();
        let get = |word: &str| html(&d, found.0.iter().find(|w| w.0 == word).unwrap_or_else(|| panic!("{word}")));
        // "コーヒー" is there twice: as it is said and as it is written.
        assert_eq!(found.0.len(), 306);
        assert!(d.has_sound());
        let coffee = get("コーヒー");
        assert_eq!(coffee, get("珈琲"));
        assert!(coffee.starts_with("<div class=\"heads\"><h3>コーヒー【珈琲】</h3></div><div style=\"margin-left:0.8em\">飲み物 H<sub>2</sub>O x<sup>3</sup> 外字<i "));
        assert!(coffee.contains("<em>strong</em> a&lt;b &amp; c "));
        for to in ["ちみもうりょう", "Great Britain"] {
            assert!(coffee.contains(&format!("<a href=\"entry://{}\">", url_encode(to))), "{coffee}");
            get(to);
        }
        assert!(get("word 299 abc").ends_with(">text of w299</div>"));
        let names: Vec<_> = coffee.match_indices("epwing/").map(|(n, _)| coffee[n..].split('"').next().unwrap()).collect();
        let files: Vec<_> = names.iter().map(|n| d.resource(n).unwrap().unwrap()).collect();
        assert!(files[0].starts_with(b"BM") && files[1].starts_with(&[0xff, 0xd8]) && files[2].starts_with(b"RIFF"));
        assert!(files[0].len() == 7254 && files[2].len() == 844, "{} {}", files[0].len(), files[2].len());
        // The 71st letter of its set, in the largest of the sizes.
        let shape = d.books[0].shape(d.letters, false, 0xa121 + 70).unwrap();
        assert!(coffee.contains(&shape));
        assert_ne!(Some(shape), d.books[0].shape(d.letters, false, 0xa121 + 69));
        assert!(d.books[0].shape(d.letters, false, 0xa227).is_none());
    }

    #[test]
    fn words_as_headings_write_them() {
        assert_eq!(written("コオヒイ", "コーヒー【珈琲】"), "コーヒー");
        assert_eq!(written("こひ", "コーヒー【珈琲】"), "コーヒー");
        assert_eq!(written("珈琲", "コーヒー【珈琲】"), "珈琲");
        assert_eq!(written("かつこう", "かっ‐こう【格好・恰好】"), "かっこう");
        assert_eq!(written("恰好", "かっ‐こう【格好・恰好】"), "恰好");
        assert_eq!(written("WELLKNOWN", "well-known ［形］"), "well-known");
        assert_eq!(written("DOG", "ｄｏｇ １"), "dog");
        assert_eq!(written("OTHER", "dog"), "other");
        assert_eq!(target("ちみ‐もうりょう【魑魅魍魎】"), "ちみもうりょう");
    }

    #[test]
    fn letters_that_readers_have_found_out() {
        let dir = tempfile::tempdir().unwrap();
        disc(dir.path(), false, &text());
        std::fs::write(dir.path().join("BOOK.map"), "# a comment\nzA121\tu5B57,u0301\nhA121\t-\tx\n").unwrap();
        let d = Epwing::open(&DirVfs(dir.path().into()), "CATALOGS").unwrap();
        assert_eq!((d.books[0].known(false, 0xa121), d.books[0].known(true, 0xa121)), (Some("字\u{301}"), Some("x")));
    }

    #[test]
    fn damaged_files() {
        let dir = tempfile::tempdir().unwrap();
        let whole = text();
        let all = |data: &[u8], old: bool| {
            disc(dir.path(), old, data);
            let Ok(d) = Epwing::open(&DirVfs(dir.path().into()), if old { "CATALOG" } else { "CATALOGS" }) else { return };
            let mut found = Words::default();
            let _ = d.scan(&mut found);
            for w in &found.0 {
                let html = html(&d, w);
                html.match_indices("epwing/").for_each(|(n, _)| drop(d.resource(html[n..].split('"').next().unwrap())));
            }
        };
        let used = (0..whole.len()).filter(|&n| n < 64 || whole[n] != 0);
        for n in used {
            for value in [0xff, 0, whole[n] ^ 0x80] {
                let mut other = whole.clone();
                other[n] = value;
                all(&other, n % 2 == 0);
            }
            all(&whole[..n], n % 2 == 0);
        }
    }
}
