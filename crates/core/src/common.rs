//! Which language headwords and texts are of where nothing says it: by the commonest words of languages.
//!
//! "DWDS" and "WordNet" say nowhere that the one is German and the other English, and beside no other dictionary of the language nobody tells them.
//! But a dictionary has most of the commonest words of its own language among its headwords and few of another one, and a text consists of them to a
//! quarter. So thirty of some sixty languages are known here: from wordfreq (its data is under CC BY-SA 4.0), and put together by hand where that has none.

use crate::{fold, lang::writing};
use std::{collections::{HashMap, HashSet}, sync::OnceLock};

const WORDS: &str = include_str!("common.txt");
/// This part of the words of a language has to be there, and of the next one no more than this part of that.
const HEADS: [f32; 2] = [0.6, 0.8];
/// The same for the words of a text: which part of them these are. A word counts as no more than this part: "et" alone makes no Latin and no Estonian.
const TEXT: [f32; 2] = [0.08, 0.8];
const MOST: f32 = 0.02;
/// A shorter text says nothing.
const LEAST: usize = 200;

struct Common {
    codes: Vec<&'static str>,
    /// How many words each has.
    many: Vec<usize>,
    /// The languages that a folded word is one of the commonest of.
    of: HashMap<String, Vec<u8>>,
}
fn common() -> &'static Common {
    static ALL: OnceLock<Common> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = Common { codes: Vec::new(), many: Vec::new(), of: HashMap::new() };
        for (n, line) in WORDS.lines().enumerate() {
            let mut words = line.split(' ');
            all.codes.extend(words.next());
            all.many.push(0);
            for w in words {
                let of = all.of.entry(fold(w)).or_default();
                if of.last() != Some(&(n as u8)) {
                    of.push(n as u8);
                    all.many[n] += 1;
                }
            }
        }
        all
    })
}
/// The best of these if it is good enough.
fn best(of: &[f32], [least, next]: [f32; 2]) -> Option<&'static str> {
    let mut all: Vec<(f32, usize)> = of.iter().copied().zip(0..).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    (all[0].0 >= least && all[1].0 <= next * all[0].0).then(|| common().codes[all[0].1])
}
/// The language of a letter that no other one with many dictionaries has.
fn letter(c: char) -> Option<&'static str> {
    Some(match c as u32 {
        0x530..=0x58f => "hy",
        0xa00..=0xa7f => "pa",
        0xa80..=0xaff => "gu",
        0xb00..=0xb7f => "or",
        0xb80..=0xbff => "ta",
        0xc00..=0xc7f => "te",
        0xc80..=0xcff => "kn",
        0xd00..=0xd7f => "ml",
        0xd80..=0xdff => "si",
        0xe00..=0xe7f => "th",
        0xe80..=0xeff => "lo",
        0xf00..=0xfff => "bo",
        0x1000..=0x109f => "my",
        0x10a0..=0x10ff => "ka",
        0x1200..=0x139f => "am",
        0x1780..=0x17ff => "km",
        0x3040..=0x30ff => "ja",
        0x4e00..=0x9fff => "zh",
        0xac00..=0xd7a3 => "ko",
        _ => return None,
    })
}
/// What the letters alone tell. Japanese has kana among its signs of Chinese.
fn by_letters<'a>(texts: impl Iterator<Item = &'a str>) -> Option<&'static str> {
    let (mut found, mut all) = (HashMap::<&str, usize>::new(), 0);
    for c in texts.flat_map(str::chars).filter(|c| c.is_alphabetic()) {
        all += 1;
        letter(c).into_iter().for_each(|l| *found.entry(l).or_default() += 1);
    }
    let of = |l: &str| found.get(l).copied().unwrap_or(0);
    if (of("ja") + of("zh")) * 2 > all && of("ja") * 10 > all {
        return Some("ja");
    }
    found.into_iter().find(|f| f.1 * 2 > all).map(|f| f.0)
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !crate::fold::is_word(c) && !unicode_normalization::char::is_combining_mark(c)).filter(|w| !w.is_empty())
}
/// Which part of the longer words of some texts are headwords.
pub fn part_of(texts: &[&str], has: impl Fn(&str) -> bool) -> f32 {
    const LONG: usize = 4;
    const SOME: usize = 500;
    let all: Vec<String> = texts.iter().flat_map(|t| words(t).filter(|w| w.chars().count() >= LONG && w.chars().all(char::is_alphabetic)).take(1 + SOME / texts.len())).map(fold).take(SOME).collect();
    all.iter().filter(|w| has(w)).count() as f32 / all.len().max(1) as f32
}

/// What the headwords of a dictionary tell.
#[derive(Debug, PartialEq)]
pub enum Heads {
    One(&'static str),
    /// They are of many languages.
    Many,
    Nothing,
}
/// The language that the headwords of a dictionary are of. `some`: a few of them, `has`: whether a folded word is one.
pub fn of_heads(some: &[&str], has: impl Fn(&str) -> bool) -> Heads {
    if let Some(l) = by_letters(some.iter().copied()) {
        return Heads::One(l);
    }
    let all = common();
    let mut found = vec![0usize; all.codes.len()];
    all.of.iter().filter(|w| has(w.0)).for_each(|w| w.1.iter().for_each(|l| found[*l as usize] += 1));
    let parts: Vec<f32> = found.iter().zip(&all.many).map(|(n, many)| *n as f32 / *many as f32).collect();
    if let Some(l) = best(&parts, HEADS) {
        return Heads::One(l);
    }
    // A large English dictionary has "der", "que" and "nie" too, as names and as what is cut short, but no "что" and no "και". The whole
    // Wiktionary has them all.
    let writings: HashSet<u8> = parts.iter().zip(&all.codes).filter(|p| *p.0 >= HEADS[0]).map(|p| writing(p.1)).collect();
    if writings.len() > 1 { Heads::Many } else { Heads::Nothing }
}
/// The language that most of these texts are written in.
pub fn of_texts(texts: &[&str]) -> Option<&'static str> {
    by_letters(texts.iter().copied()).or_else(|| {
        let all = common();
        let (mut met, mut many): (HashMap<&str, usize>, usize) = Default::default();
        for w in texts.iter().flat_map(|t| words(t)) {
            many += 1;
            if let Some((w, _)) = all.of.get_key_value(&fold(w)) {
                *met.entry(w).or_default() += 1;
            }
        }
        let mut found = vec![0.0; all.codes.len()];
        for (w, n) in met {
            all.of[w].iter().for_each(|l| found[*l as usize] += (n as f32 / many as f32).min(MOST));
        }
        best(&found, TEXT).filter(|_| many >= LEAST)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_by_their_commonest_words() {
        let de = "der die das und oder nicht ist sind ein eine auf für mit von zu im den dem des sich auch als an bei wie er sie es ich haus gehen";
        let has = |w: &str| de.split(' ').any(|x| fold(x) == w);
        assert_eq!(of_heads(&["Haus", "gehen"], has), Heads::One("de"));
        assert_eq!(of_heads(&["Haus", "gehen"], |_| true), Heads::Many);
        assert_eq!(of_heads(&["Haus", "gehen"], |w| w.is_ascii()), Heads::Nothing);
        assert_eq!(of_heads(&["전화", "학교"], |_| false), Heads::One("ko"));
        assert_eq!(of_heads(&["電話", "食べる", "学校"], |_| false), Heads::One("ja"));
        let text = "Der Hund ist ein Haustier und wird als Heim- und Nutztier gehalten. Seine wilde Stammform ist der Wolf, dem er als Unterart zugeordnet wird. ".repeat(10);
        assert_eq!(of_texts(&[&text]), Some("de"));
        assert_eq!(of_texts(&[&text[..100]]), None);
    }
}
