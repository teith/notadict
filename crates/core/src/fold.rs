use std::sync::OnceLock;
use unicode_normalization::char::{decompose_compatible, is_combining_mark};

/// The form words are compared in: no case, accents or punctuation, so that
/// "cafe" finds "Café" and "еще" finds "ещё".
pub fn fold(s: &str) -> String {
    folded(s, |_| false)
}
/// The same, but with the marks that are letters: see [`is_letter_mark`].
pub fn fold_marks(s: &str) -> String {
    folded(s, is_letter_mark)
}
fn folded(s: &str, kept: impl Fn(char) -> bool + Copy) -> String {
    let mut out = String::with_capacity(s.len());
    let table = table();
    for c in s.chars() {
        match table.get(c as usize).copied().unwrap_or(MANY) {
            NONE => {}
            MANY => unfold(c, kept, |c| put(&mut out, c)),
            // The table has only letters of its own range, and spaces.
            x => put(&mut out, char::from_u32(x as u32).unwrap_or(' ')),
        }
    }
    out.truncate(out.trim_end().len());
    if out.is_empty() {
        // Entries such as "!" or "€" consist of punctuation only.
        return s.trim().to_lowercase();
    }
    out
}
fn put(out: &mut String, c: char) {
    if c != ' ' || !(out.is_empty() || out.ends_with(' ')) {
        out.push(c);
    }
}
/// What is left of a character: letters, digits and spaces, and the marks that are `kept`.
fn unfold(c: char, kept: impl Fn(char) -> bool, mut put: impl FnMut(char)) {
    decompose_compatible(c, |c| {
        if is_combining_mark(c) {
            if kept(c) {
                put(c);
            }
            return;
        }
        for c in c.to_lowercase() {
            if c.is_alphanumeric() {
                put(c);
            } else if c.is_whitespace() || matches!(c, '-' | '‐'..='―' | '_' | '/') {
                put(' ');
            }
        }
    });
}

/// Marks that are letters in all but name: the vowels of the scripts of India, Tibet, Burma, Thailand, Laos and Cambodia, the tones of
/// some, the lower letters of Tibetan, and what makes "ga" of "ka" in Japanese. Without them "काम", work, is the same word as "कम", less.
/// That is good for searching and bad for whoever compares words. The dot under a letter of Hindi is left out as often as not, and the
/// accents of the Vedas are none of their letters.
pub fn is_letter_mark(c: char) -> bool {
    let there = matches!(c as u32, 0x900..=0x10ff | 0x1700..=0x17ff | 0x1900..=0x1aaf | 0x1b00..=0x1ccf | 0x3099..=0x309a | 0xa800..=0xa8df | 0xa900..=0xabff);
    there && !matches!(c as u32, 0x93c | 0x951..=0x954 | 0x9bc | 0xa3c | 0xabc | 0xb3c | 0xc3c | 0xcbc) && is_combining_mark(c)
}
/// Whether a word has such marks, by themselves or in one character with a letter, as "ำ" of Thai has.
pub fn has_letter_marks(s: &str) -> bool {
    let within = |c: char| {
        let mut any = false;
        decompose_compatible(c, |c| any |= is_letter_mark(c));
        any
    };
    // Signs of Chinese and syllables of Korean have none.
    s.bytes().any(|b| b >= 0xe0) && s.chars().any(|c| c >= '\u{900}' && !matches!(c, '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}') && within(c))
}

/// `char::is_alphabetic`, which has to search for letters that are not ASCII: here the ones
/// of most dictionaries are known at once.
pub fn is_letter(c: char) -> bool {
    match c {
        '\0'..='\x7f' => c.is_ascii_alphabetic(),
        '\u{c0}'..='\u{24f}' => !matches!(c, '×' | '÷'),
        '\u{400}'..='\u{481}' | '\u{48a}'..='\u{52f}' => true,
        _ => c.is_alphabetic(),
    }
}
/// `char::is_alphanumeric` in the same way.
pub fn is_word(c: char) -> bool {
    is_letter(c) || if c.is_ascii() { c.is_ascii_digit() } else { c.is_numeric() }
}

/// Which letters with marks a text has, in four bits: "schön" folds like "schon", but is
/// another word. 0 is none. The dots of "ё" are often left out and tell nothing. Neither do
/// signs of stress and the vowels of Hebrew and Arabic, but those of Hindi do.
pub fn marks(text: &str) -> u8 {
    let (mut h, mut last) = (0u32, ' ');
    for c in text.chars() {
        let c = if c.is_ascii() { c } else { unicode_normalization::char::compose(last, c).unwrap_or(c) };
        last = c;
        if (c as u32) >= 0x900 && is_combining_mark(c) {
            h = h.wrapping_mul(37).wrapping_add(c as u32);
            continue;
        }
        // Signs of Chinese and syllables of Korean have none.
        if c.is_ascii() || matches!(c, 'ё' | 'Ё' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}') {
            continue;
        }
        let small = c.to_lowercase().next().unwrap_or(c);
        let bare = match table().get(c as usize) {
            Some(x) => *x as u32 == small as u32 || *x == NONE,
            None => {
                let mut bare = true;
                unfold(c, |_| false, |x| bare &= x == small);
                bare
            }
        };
        if !bare {
            h = h.wrapping_mul(37).wrapping_add(small as u32);
        }
    }
    // This number keeps the marks that one letter may have apart in most languages.
    if h == 0 { 0 } else { ((h.wrapping_mul(3_443_753_721) >> 16) % 15 + 1) as u8 }
}

/// Latin, Greek and Cyrillic letters, worked out once: they are most of what is folded.
fn table() -> &'static [u16; 0x500] {
    static TABLE: OnceLock<[u16; 0x500]> = OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|c| {
            let mut left = NONE;
            unfold(char::from_u32(c as u32).unwrap_or(' '), |_| false, |c| left = if left == NONE && (c as u32) < MANY as u32 { c as u16 } else { MANY });
            left
        })
    })
}
/// Nothing is left of the character, or not one letter.
const NONE: u16 = 0;
const MANY: u16 = u16::MAX;

/// Base forms an inflected English word may come from, most likely first.
/// Only for the list of similar words: articles are found by Hunspell dictionaries.
pub fn base_forms(word: &str) -> Vec<String> {
    let w = fold(word);
    let mut out: Vec<String> = Vec::new();
    if !w.is_ascii() || w.contains(' ') {
        return out;
    }
    let mut add = |s: String| {
        if s.len() >= 2 && s != w && !out.contains(&s) {
            out.push(s)
        }
    };
    for (end, subs) in [
        ("ies", &["y", "ie"][..]),
        ("ves", &["f", "fe"]),
        ("es", &["", "e"]),
        ("s", &[""]),
        ("ied", &["y"]),
        ("ed", &["", "e"]),
        ("ying", &["ie", "y"]),
        ("ing", &["", "e"]),
        ("iest", &["y"]),
        ("est", &["", "e"]),
        ("ier", &["y"]),
        ("er", &["", "e"]),
        ("ily", &["y"]),
        ("ly", &[""]),
    ] {
        let Some(stem) = w.strip_suffix(end).filter(|s| s.len() >= 2) else { continue };
        let b = stem.as_bytes();
        // running -> run
        if matches!(end, "ed" | "ing" | "er" | "est") && b[b.len() - 1] == b[b.len() - 2] {
            add(stem[..stem.len() - 1].to_string());
        }
        for sub in subs {
            add(format!("{stem}{sub}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folding() {
        assert_eq!(fold("  Café-au  Lait! "), "cafe au lait");
        assert_eq!(fold("Ещё"), "еще");
        assert_eq!(fold("don't"), "dont");
        assert_eq!(fold("€"), "€");
        assert_eq!(fold("日本語"), "日本語");
    }
    #[test]
    fn marks_of_letters() {
        assert!(["schon", "HAUS", "дом", "до\u{301}м", "ещё", "家", "하늘", "كِتَاب", "שָׁלוֹם"].iter().all(|w| marks(w) == 0));
        assert_eq!((marks("schön"), marks("SCHÖN")), (marks("scho\u{308}n"), marks("schön")));
        for (a, b) in [("schön", "schon"), ("côté", "cote"), ("côté", "côte"), ("рой", "рои"), ("かぎ", "かき"), ("bán", "bạn"), ("ano", "año"), ("समर", "समीर"), ("มา", "ม้า")] {
            assert_ne!(marks(a), marks(b), "{a} {b}");
        }
    }
    #[test]
    fn marks_that_are_letters() {
        for (word, bare, whole) in [
            ("काम", "कम", "काम"), ("हिन्दी", "हनद", "हिन्दी"), ("ज़मीन", "जमन", "जमीन"), ("ที่", "ท", "ที่"), ("ทำ", "ทา", "ท\u{e4d}า"), ("ນ້ຳ", "ນາ", "ນ\u{ec9}\u{ecd}າ"), ("ភាសា", "ភស", "ភាសា"), ("བརྒྱད་", "བརད", "བརྒྱད"), ("かぎ", "かき", "かき\u{3099}"),
            ("Café", "cafe", "cafe"), ("كِتَاب", "كتاب", "كتاب"), ("하늘", "하늘", "하늘"),
        ] {
            let same = |s: &str| fold(s).chars().eq(s.chars().flat_map(|c| fold(c.encode_utf8(&mut [0; 4])).chars().collect::<Vec<_>>()));
            assert!(same(bare) && fold(word) == fold(bare), "{word}: {}", fold(word));
            assert_eq!(fold_marks(word), if has_letter_marks(word) { whole.to_string() } else { fold(word) }, "{word}");
            assert_eq!(has_letter_marks(word), fold_marks(word) != fold(word), "{word}");
        }
    }
    #[test]
    fn letters_are_letters() {
        for c in '\0'..=char::MAX {
            assert_eq!((is_letter(c), is_word(c)), (c.is_alphabetic(), c.is_alphanumeric()), "{c:?}");
        }
    }
    #[test]
    fn the_table_folds_like_the_rules() {
        use unicode_normalization::UnicodeNormalization;
        let slow = |s: &str| {
            let mut out = String::new();
            for c in s.nfkd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase) {
                if c.is_alphanumeric() {
                    out.push(c);
                } else if (c.is_whitespace() || matches!(c, '-' | '‐'..='―' | '_' | '/')) && !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            let out = out.trim_end().to_string();
            if out.is_empty() { s.trim().to_lowercase() } else { out }
        };
        for c in (0..0x3_0000).filter_map(char::from_u32) {
            for s in [format!("a{c}b"), format!("{c}{c}"), format!("e\u{301}{c}\u{323}x ")] {
                assert_eq!(fold(&s), slow(&s), "{:x}", c as u32);
            }
        }
    }
    #[test]
    fn english_forms() {
        for (from, to) in [("horses", "horse"), ("running", "run"), ("studies", "study"), ("wolves", "wolf"), ("making", "make"), ("happiest", "happy")] {
            assert!(base_forms(from).contains(&to.to_string()), "{from}");
        }
    }
}
