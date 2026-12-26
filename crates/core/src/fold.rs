use std::sync::OnceLock;
use unicode_normalization::char::{decompose_compatible, is_combining_mark};

/// The form words are compared in: no case, accents or punctuation, so that
/// "cafe" finds "Café" and "еще" finds "ещё".
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let table = table();
    for c in s.chars() {
        match table.get(c as usize).copied().unwrap_or(MANY) {
            NONE => {}
            MANY => unfold(c, |c| put(&mut out, c)),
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
/// What is left of a character: letters, digits and spaces.
fn unfold(c: char, mut put: impl FnMut(char)) {
    decompose_compatible(c, |c| {
        if is_combining_mark(c) {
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

/// Latin, Greek and Cyrillic letters, worked out once: they are most of what is folded.
fn table() -> &'static [u16; 0x500] {
    static TABLE: OnceLock<[u16; 0x500]> = OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|c| {
            let mut left = NONE;
            unfold(char::from_u32(c as u32).unwrap_or(' '), |c| left = if left == NONE && (c as u32) < MANY as u32 { c as u16 } else { MANY });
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
