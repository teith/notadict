//! Vietnamese writes the syllables of a word apart: "sinh viên", a student, is "sinh" and "viên" as 学生 is 学 and 生. Each syllable is
//! a word or a root, and "sinh" has nothing to do with "sính" or "kinh". So one syllable is one sign here, as in Chinese, and takes three
//! places in the lists of words like any other sign. These have characters that no script uses.

use unicode_normalization::UnicodeNormalization;

/// The language that writes so.
pub fn apart(lang: &str) -> bool {
    lang == "vi" || lang == "vie"
}

const LETTERS: &str = "aăâbcdđeêghiklmnoôơpqrstuưvxy";
const TONES: &str = "\u{300}\u{301}\u{303}\u{309}\u{323}";
/// Letters of a syllable at most ("nghiêng"), and how many numbers each may have, with one for none.
const LONG: usize = 7;
const N: u64 = 30;
/// The characters of private use: so many from here on.
const FROM: u16 = 0xe000;
const UNITS: u64 = 6400;
/// Numbers of syllables are thrown all over what three of them can say, so that two syllables hardly ever have one of the three in common.
/// The second one undoes the first.
const ALL: u64 = UNITS * UNITS * UNITS;
const TIMES: u64 = 161_803_398_873;
const BACK: u64 = inverse(TIMES);

const fn times(a: u64, b: u64) -> u64 {
    ((a as u128 * b as u128) % ALL as u128) as u64
}
/// `x` with `x * of` = 1 among the numbers below [`ALL`]: Euler's theorem, as only 2 and 5 divide that.
const fn inverse(of: u64) -> u64 {
    let (mut n, mut power, mut out) = (ALL / 5 * 2 - 1, of, 1);
    while n > 0 {
        if n & 1 == 1 {
            out = times(out, power);
        }
        power = times(power, power);
        n >>= 1;
    }
    out
}
pub(super) fn is_unit(c: u16) -> bool {
    (FROM..FROM + UNITS as u16).contains(&c)
}
fn number(syllable: &str) -> Option<u64> {
    let (mut n, mut tone, mut many) = (0, 0, 0);
    // Its vowels stand together: "virus" is no syllable.
    let (mut vowels, mut last) = (0, false);
    for c in syllable.nfd().collect::<String>().chars() {
        if let Some(t) = TONES.chars().position(|t| t == c) {
            tone = t as u64 + 1;
            continue;
        }
        // The marks of "ă", "â" and "ơ" change the letter before them.
        if matches!(c, '\u{302}' | '\u{306}' | '\u{31b}') {
            let bare = LETTERS.chars().nth((n % N).checked_sub(1)? as usize)?;
            let marked = unicode_normalization::char::compose(bare, c)?;
            n = n / N * N + LETTERS.chars().position(|l| l == marked)? as u64 + 1;
            continue;
        }
        n = n * N + LETTERS.chars().position(|l| l == c)? as u64 + 1;
        let vowel = "aeiouy".contains(c);
        vowels += (vowel && !last) as usize;
        (last, many) = (vowel, many + 1);
    }
    (vowels == 1 && many <= LONG).then_some(n * 6 + tone)
}
/// The signs of a word, if it consists of syllables. The number that tells it from another one ("ba 2") is no part of it.
pub fn signs(word: &str) -> Option<String> {
    let word = word.to_lowercase();
    let mut parts: Vec<&str> = word.split(|c: char| !(c.is_alphanumeric() || unicode_normalization::char::is_combining_mark(c))).filter(|p| !p.is_empty()).collect();
    if parts.len() > 1 && parts.last().is_some_and(|p| p.len() < 3 && p.bytes().all(|b| b.is_ascii_digit())) {
        parts.pop();
    }
    let mut out = String::with_capacity(parts.len() * 9);
    for p in &parts {
        let n = times(number(p)?, TIMES);
        out.extend([n / UNITS / UNITS, n / UNITS % UNITS, n % UNITS].iter().filter_map(|u| char::from_u32(FROM as u32 + *u as u32)));
    }
    (!parts.is_empty()).then_some(out)
}
/// Which letter has the tone: people write it in two ways ("hoà", "hòa"), so where it stood is not kept.
fn toned(letters: &[char]) -> Option<usize> {
    let vowel = |c: &char| !"bcdđghklmnpqrstvx".contains(*c);
    let to = letters.iter().rposition(vowel)? + 1;
    let mut from = letters[..to].iter().rposition(|c| !vowel(c)).map_or(0, |i| i + 1);
    // "u" and "i" of "quà" and "già" are no vowels.
    from += (to - from > 1 && from > 0 && matches!((letters[from - 1], letters[from]), ('q', 'u') | ('g', 'i'))) as usize;
    let marked = letters[from..to].iter().rposition(|c| !c.is_ascii());
    Some(from + marked.unwrap_or(match to - from {
        n if to < letters.len() => n - 1,
        n => (n - 1) / 2,
    }))
}
/// The way back.
pub(super) fn text(units: &[u16]) -> String {
    let mut out = String::new();
    for three in units.chunks(3) {
        let n = times(three.iter().fold(0, |n, u| n * UNITS + u.wrapping_sub(FROM) as u64) % ALL, BACK);
        let (tone, mut rest) = ((n % 6) as usize, n / 6);
        let mut letters = Vec::new();
        while rest > 0 {
            letters.extend((rest % N).checked_sub(1).and_then(|l| LETTERS.chars().nth(l as usize)));
            rest /= N;
        }
        letters.reverse();
        if !out.is_empty() {
            out.push(' ');
        }
        let at = toned(&letters);
        for (i, c) in letters.into_iter().enumerate() {
            match TONES.chars().nth(tone.wrapping_sub(1)).filter(|_| Some(i) == at) {
                Some(t) => out.extend([c, t].iter().collect::<String>().nfc()),
                None => out.push(c),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_syllable_is_a_sign() {
        assert_eq!(times(TIMES, BACK), 1);
        let units = |w: &str| signs(w).map(|s| s.encode_utf16().collect::<Vec<u16>>());
        for w in ["sinh viên", "nghiêng", "ăn", "ở", "đường", "cá heo", "quốc gia", "xã hội chủ nghĩa"] {
            let u = units(w).unwrap();
            assert!(u.len() == 3 * w.split(' ').count() && u.iter().all(|c| is_unit(*c)), "{w}");
            assert_eq!(signs(&text(&u)), signs(w), "{w}");
        }
        assert_eq!([text(&units("sinh viên").unwrap()), text(&units("Ăn (2)").unwrap()), text(&units("BA").unwrap())], ["sinh viên", "ăn", "ba"]);
        for w in ["hòa", "hoàn", "đào", "ngoài", "khuỷu", "chiếu", "mứa", "đường", "già", "gì", "quá", "quý", "yếu", "thúy", "giếng", "mía", "ý", "ở", "ì"] {
            assert_eq!(text(&units(w).unwrap()), w);
        }
        // Where the tone stands, how the marks are written, and hyphens do not matter.
        assert!(signs("hoà") == signs("hòa") && signs("vie\u{302}\u{323}t") == signs("việt") && signs("a-xít") == signs("a xít"));
        // Another tone is another syllable, and has none of the three in common.
        let (a, b) = (units("bán").unwrap(), units("bàn").unwrap());
        assert!(a.iter().zip(&b).all(|(a, b)| a != b));
        assert_eq!([signs("internet"), signs("karaoke"), signs("brr"), signs(""), signs("zu")], [None, None, None, None, None]);
    }
}
