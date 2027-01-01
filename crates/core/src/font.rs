//! What a font file calls itself, so that articles can ask for it by that name.

use crate::{io::read_vec, ReadAt, Result};
use serde::{Deserialize, Serialize};

/// Real tables of names have a few KB, or some hundreds with licences in every language.
const MOST: u64 = 1 << 20;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Font {
    /// What the family is called, in every language that the file knows.
    pub families: Vec<String>,
    /// Names of this very file, such as `Arial Bold`.
    pub full: Vec<String>,
    pub weight: u16,
    pub italic: bool,
}

fn u16_at(data: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?) as usize)
}
fn u32_at(data: &[u8], at: usize) -> Option<u64> {
    Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?) as u64)
}

/// None when it is not a TrueType or OpenType font. Of a collection it is the first one, as in browsers.
pub fn read(src: &dyn ReadAt) -> Result<Option<Font>> {
    if src.len() < 16 {
        return Ok(None);
    }
    let mut at = 0;
    let mut head = read_vec(src, 0, 16)?;
    if head.starts_with(b"ttcf") {
        at = u32_at(&head, 12).unwrap_or(0);
        if at + 12 > src.len() {
            return Ok(None);
        }
        head = read_vec(src, at, 12)?;
    }
    if !matches!(&head[..4], [0, 1, 0, 0] | b"OTTO" | b"true") {
        return Ok(None);
    }
    let size = u16_at(&head, 4).unwrap_or(0) as u64 * 16;
    if at + 12 + size > src.len() {
        return Ok(None);
    }
    let tables = read_vec(src, at + 12, size)?;
    let table = |tag: &[u8]| -> Result<Vec<u8>> {
        let place = tables.chunks_exact(16).find(|t| t.starts_with(tag)).and_then(|t| Some((u32_at(t, 8)?, u32_at(t, 12)?)));
        match place {
            Some((from, len)) if len <= MOST && from + len <= src.len() => read_vec(src, from, len),
            _ => Ok(vec![]),
        }
    };
    let mut font = Font { weight: 400, ..names(&table(b"name")?) };
    let os2 = table(b"OS/2")?;
    // Some old ones count from 1 to 9 there.
    if let Some(weight) = u16_at(&os2, 4).filter(|w| (100..=1000).contains(w)) {
        font.weight = weight as u16;
    }
    font.italic = u16_at(&os2, 62).is_some_and(|style| style & 1 != 0);
    Ok(Some(font))
}

fn names(table: &[u8]) -> Font {
    let mut font = Font::default();
    let (Some(count), Some(texts)) = (u16_at(table, 2), u16_at(table, 4)) else { return font };
    for i in 0..count {
        let field = |n: usize| u16_at(table, 6 + i * 12 + n * 2);
        let (Some(platform), Some(kind), Some(len), Some(from)) = (field(0), field(3), field(4), field(5)) else { break };
        let Some(data) = table.get(texts + from..texts + from + len) else { continue };
        let name = match platform {
            0 | 3 => String::from_utf16_lossy(&data.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()),
            // Encodings of old Macs differ, but not in these letters.
            1 if data.is_ascii() => String::from_utf8_lossy(data).into_owned(),
            _ => continue,
        };
        let list = match kind {
            1 | 16 => &mut font.families,
            4 | 6 => &mut font.full,
            _ => continue,
        };
        // It goes into a style sheet.
        let sane = !name.trim().is_empty() && !name.contains(|c: char| c.is_control() || matches!(c, '"' | '\\' | '<' | '\u{fffd}'));
        if sane && !list.iter().any(|n| n.to_lowercase() == name.trim().to_lowercase()) {
            list.push(name.trim().into());
        }
    }
    font
}

#[cfg(test)]
pub(crate) mod testing {
    /// The tables of a font that are read here.
    pub fn made(names: &[(u16, &str)], weight: u16, italic: bool) -> Vec<u8> {
        let mut texts = Vec::new();
        let mut name = [0u16, names.len() as u16, 6 + names.len() as u16 * 12].map(u16::to_be_bytes).concat();
        for (kind, text) in names {
            let text: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
            name.extend([3, 1, 0x409, *kind, text.len() as u16, texts.len() as u16].map(u16::to_be_bytes).concat());
            texts.extend(text);
        }
        name.extend(texts);
        let mut os2 = vec![0; 64];
        os2[4..6].copy_from_slice(&weight.to_be_bytes());
        os2[63] = italic as u8;
        let mut out = vec![0, 1, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0];
        let mut at = 12 + 32;
        for (tag, data) in [(b"OS/2", &os2), (b"name", &name)] {
            out.extend(tag);
            out.extend([0, at, data.len() as u32].map(u32::to_be_bytes).concat());
            at += data.len() as u32;
        }
        out.extend(os2);
        out.extend(name);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_tell_their_names() {
        let data = testing::made(&[(1, "Фонетика"), (1, "Phon"), (2, "Bold"), (4, "Phon Bold"), (6, "Phon-Bold"), (16, "phon"), (1, "a\"b")], 700, true);
        let font = Font { families: vec!["Фонетика".into(), "Phon".into()], full: vec!["Phon Bold".into(), "Phon-Bold".into()], weight: 700, italic: true };
        assert_eq!(read(&data).unwrap(), Some(font));
        // Files that are cut off or are something else.
        for n in 0..data.len() {
            let _ = read(&data[..n].to_vec());
        }
        assert_eq!(read(&b"<!doctype html><p>no such font".to_vec()).unwrap(), None);
        assert_eq!(read(&b"ttcf\0\x01\0\0\0\0\0\x01\xff\xff\xff\xff".to_vec()).unwrap(), None);
    }
}
