//! What the reader may have meant: typing mistakes, the wrong keyboard layout,
//! Russian in Latin letters.

use std::collections::HashSet;

enum Script {
    Latin,
    Cyrillic,
    Greek,
}
/// By the first letter; other scripts have no typing mistakes to look for.
fn script_of(text: &str) -> Option<Script> {
    text.chars().find_map(|c| match c as u32 {
        0x41..=0x5a | 0x61..=0x7a | 0xc0..=0x24f | 0x1e00..=0x1eff => Some(Script::Latin),
        0x370..=0x3ff | 0x1f00..=0x1fff => Some(Script::Greek),
        0x400..=0x52f => Some(Script::Cyrillic),
        _ => None,
    })
}

/// Everything one typing mistake away: a letter lost, added, replaced or two
/// neighbours swapped.
pub fn edits(key: &str) -> Vec<String> {
    let w: Vec<char> = key.chars().collect();
    if w.len() < 3 || w.len() > 24 {
        return vec![];
    }
    let letters: Vec<char> = match script_of(key) {
        Some(Script::Latin) => ('a'..='z').collect(),
        Some(Script::Cyrillic) => ('а'..='я').chain("іґєў".chars()).filter(|c| *c != 'й').collect(),
        Some(Script::Greek) => ('α'..='ω').collect(),
        _ => vec![],
    };
    let mut out = Vec::new();
    let mut put = |parts: &[&[char]]| out.push(parts.concat().into_iter().collect::<String>().trim().to_string());
    for i in 0..=w.len() {
        let (a, b) = w.split_at(i);
        if let [x, rest @ ..] = b {
            put(&[a, rest]);
            if let [y, rest @ ..] = rest {
                if x != y {
                    put(&[a, &[*y, *x], rest]);
                }
            }
        }
        for &c in &letters {
            if let [x, rest @ ..] = b {
                if *x != c {
                    put(&[a, &[c], rest]);
                }
            }
            put(&[a, &[c], b]);
        }
    }
    unique(out)
}

/// Whether two mistakes or fewer are between the words: letters lost, added or replaced.
pub fn near(a: &[char], b: &str) -> bool {
    const FAR: usize = 9;
    // How far the first `n` letters of `b` are from as many of `a`, two less, one less, one more, two more. Everything
    // else is further away than that anyway.
    let mut row = [FAR, FAR, 0, 1, 2];
    let mut n = 0;
    for c in b.chars() {
        n += 1;
        for k in 0..row.len() {
            row[k] = match (n + k).checked_sub(2) {
                Some(0) => n,
                Some(i) if i <= a.len() => {
                    let added = row.get(k + 1).map_or(FAR, |x| x + 1);
                    let lost = if k > 0 { row[k - 1] + 1 } else { FAR };
                    (row[k] + (a[i - 1] != c) as usize).min(added).min(lost)
                }
                _ => FAR,
            };
        }
        if row.iter().all(|x| *x > 2) {
            return false;
        }
    }
    (a.len() + 2).checked_sub(n).and_then(|k| row.get(k)).is_some_and(|x| *x <= 2)
}

const LATIN: &str = "`qwertyuiop[]asdfghjkl;'zxcvbnm,.";
const RUSSIAN: &str = "ёйцукенгшщзхъфывапролджэячсмитьбю";

/// The same keys in the other layout: "cj,frf" is "собака", "вщп" is "dog".
fn layout(text: &str) -> Option<String> {
    let (from, to) = match script_of(text)? {
        Script::Latin => (LATIN, RUSSIAN),
        Script::Cyrillic => (RUSSIAN, LATIN),
        _ => return None,
    };
    let key = |c: char| if c.is_whitespace() || c == '-' { Some(c) } else { to.chars().nth(from.chars().position(|x| x == c)?) };
    text.to_lowercase().chars().map(key).collect()
}

/// Longer spellings come first. Two letters stand for either.
const SOUNDS: &[(&str, &[&str])] = &[
    ("shch", &["щ"]), ("sch", &["щ"]), ("zh", &["ж"]), ("kh", &["х"]), ("ts", &["ц", "тс"]), ("ch", &["ч"]), ("sh", &["ш"]),
    ("yu", &["ю"]), ("ju", &["ю"]), ("iu", &["ю", "иу"]), ("ya", &["я"]), ("ja", &["я"]), ("ia", &["ия", "я"]), ("yo", &["ё"]), ("jo", &["ё"]),
    ("ye", &["е"]), ("a", &["а"]), ("b", &["б"]), ("c", &["ц", "к"]), ("d", &["д"]), ("e", &["е", "э"]), ("f", &["ф"]), ("g", &["г"]),
    ("h", &["х"]), ("i", &["и"]), ("j", &["й", "ж"]), ("k", &["к"]), ("l", &["л"]), ("m", &["м"]), ("n", &["н"]), ("o", &["о"]),
    ("p", &["п"]), ("q", &["к"]), ("r", &["р"]), ("s", &["с"]), ("t", &["т"]), ("u", &["у"]), ("v", &["в"]), ("w", &["в", "ш"]),
    ("x", &["кс", "х"]), ("y", &["ы", "й"]), ("z", &["з"]), ("'", &["ь"]), (" ", &[" "]), ("-", &["-"]),
];

fn russian(text: &str) -> Vec<String> {
    let low = text.trim().to_lowercase();
    let mut rest = low.as_str();
    let mut out = vec![String::new()];
    while !rest.is_empty() {
        let Some((from, to)) = SOUNDS.iter().find(|s| rest.starts_with(s.0)) else { return vec![] };
        rest = &rest[from.len()..];
        // Too many readings: go on with the usual ones.
        let to = if out.len() > 16 { &to[..1] } else { to };
        out = to.iter().flat_map(|t| out.iter().map(move |o| format!("{o}{t}"))).collect();
    }
    out
}

/// Other readings of the same keystrokes, likely ones first.
pub fn readings(text: &str) -> Vec<String> {
    let mut out: Vec<String> = layout(text).into_iter().collect();
    if matches!(script_of(text), Some(Script::Latin)) {
        out.extend(russian(text));
    }
    unique(out)
}

fn unique(mut list: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    list.retain(|s| seen.insert(s.clone()));
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn other_readings() {
        let has = |a: &str, b: &str| assert!(readings(a).contains(&b.to_string()), "{a}: {:?}", readings(a));
        has("cj,frf", "собака");
        has("вщп", "dog");
        has("sobaka", "собака");
        has("Shchuka", "щука");
        has("vyhod", "выход");
        has("jabloko", "яблоко");
        has("ezhik", "ежик");
        assert!(readings("日本").is_empty());
    }

    /// The usual table of distances, all of it.
    fn distance(a: &[char], b: &[char]) -> usize {
        let mut row: Vec<usize> = (0..=a.len()).collect();
        for (j, c) in b.iter().enumerate() {
            let mut diagonal = std::mem::replace(&mut row[0], j + 1);
            for i in 0..a.len() {
                let next = (diagonal + (a[i] != *c) as usize).min(row[i] + 1).min(row[i + 1] + 1);
                diagonal = std::mem::replace(&mut row[i + 1], next);
            }
        }
        row[a.len()]
    }
    #[test]
    fn two_mistakes() {
        // All words of up to six letters out of two, against each other.
        let words: Vec<Vec<char>> = (0..7).flat_map(|n| (0..1 << n).map(move |bits| (0..n).map(|i| if bits >> i & 1 == 1 { 'ы' } else { 'b' }).collect())).collect();
        for a in &words {
            for b in &words {
                assert_eq!(near(a, &b.iter().collect::<String>()), distance(a, b) <= 2, "{a:?} {b:?}");
            }
        }
        let near = |a: &str, b: &str| super::near(&a.chars().collect::<Vec<_>>(), b);
        assert!(near("accommodation", "acomodation") && near("собака", "сабакa") && near("kitten", "smitten"));
        assert!(!near("kitten", "sitting") && !near("accommodation", "acomodatio") && !near("собака", "кошка"));
    }
}
