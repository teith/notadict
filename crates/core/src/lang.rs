//! Languages of dictionaries: every format spells them its own way.

use crate::fold;
use std::sync::OnceLock;

/// A line for each language: its code, how names of it begin in the languages of readers, and after a bar what has to be the whole word:
/// other codes and short names, with "=" where one stands alone in a title as well. All as [`fold`] leaves it and the words of a name
/// together. The longest beginning wins: "slovensky" is Slovak, "slovenski" Slovenian. Two lines are of no language: "?" has what begins
/// like a name and is none, such as "germanic", and "-" what says no more than the name after it: "modern Greek". A code with "!" is a
/// usual word, and nobody means the language by it: "new".
const NAMES: &str = include_str!("languages.txt");

struct Names {
    codes: Vec<&'static str>,
    /// Where each begins in [`NAMES`] and in which line it is, sorted by what is there.
    starts: Vec<(u32, u16)>,
    whole: Vec<(u32, u16)>,
}
fn entry(at: u32) -> &'static str {
    let rest = &NAMES[at as usize..];
    &rest[..rest.find([' ', '\n']).unwrap_or(rest.len())]
}
fn names() -> &'static Names {
    static ALL: OnceLock<Names> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = Names { codes: Vec::new(), starts: Vec::new(), whole: Vec::new() };
        let mut at = 0;
        for (n, line) in NAMES.lines().enumerate() {
            let mut end = false;
            for (i, word) in line.split(' ').enumerate() {
                let place = at + (word.as_ptr() as usize - line.as_ptr() as usize);
                match word {
                    "|" => end = true,
                    _ if i == 0 => {
                        all.codes.push(word.trim_end_matches('!'));
                        if !word.ends_with('!') {
                            all.whole.push((place as u32, n as u16));
                        }
                    }
                    _ if end => all.whole.push(((place + word.starts_with('=') as usize) as u32, n as u16)),
                    _ => all.starts.push((place as u32, n as u16)),
                }
            }
            at += line.len() + 1;
        }
        all.starts.sort_unstable_by_key(|e| entry(e.0));
        all.whole.sort_unstable_by_key(|e| entry(e.0));
        all
    })
}
/// What a folded name tells.
struct Told {
    code: &'static str,
    /// How much of the name that took.
    by: usize,
    /// Whether it also tells it in a title that has no other language.
    alone: bool,
}
fn told(name: &str) -> Option<Told> {
    let all = names();
    let find = |list: &[(u32, u16)], name: &str| list.binary_search_by(|e| entry(e.0).cmp(name)).ok().map(|i| list[i]);
    if let Some((at, line)) = find(&all.whole, name) {
        return Some(Told { code: all.codes[line as usize], by: name.len(), alone: NAMES[..at as usize].ends_with('=') });
    }
    let ends = std::iter::once(name.len()).chain(name.char_indices().rev().map(|c| c.0).filter(|at| *at > 0));
    ends.into_iter().find_map(|by| find(&all.starts, &name[..by]).map(|(_, line)| Told { code: all.codes[line as usize], by, alone: name.chars().count() >= 5 })).or_else(|| aged(name))
}

/// What stands before the name of a language, or after it, for the oldest state of it that has a code, and for the one between.
const AGES: [&[&str]; 2] = [
    &["old", "ancient", "alt", "ancien", "vieux", "antiguo", "antico", "antigo", "древне", "старо", "давньо", "staro", "oud", "gammel", "forn", "stara"],
    &["middle", "mittel", "moyen", "medio", "medievale", "средневеков", "средне", "середньо", "srednio", "stredo", "middel", "stredoveka"],
];
const OLDER: &[(&str, [&str; 2])] = &[
    ("en", ["ang", "enm"]),
    ("de", ["goh", "gmh"]),
    ("nds", ["osx", "gml"]),
    ("nl", ["", "dum"]),
    ("fr", ["fro", "frm"]),
    ("oc", ["pro", ""]),
    ("ga", ["sga", "mga"]),
    ("el", ["grc", ""]),
    ("ru", ["orv", ""]),
    ("fa", ["peo", "pal"]),
    ("hy", ["xcl", ""]),
    ("is", ["non", ""]),
    ("no", ["non", ""]),
    ("tr", ["otk", "ota"]),
    ("fy", ["ofs", ""]),
    ("zh", ["lzh", ""]),
];
fn older(code: &str, age: usize) -> Option<&'static str> {
    OLDER.iter().find(|o| o.0 == code).map(|o| o.1[age]).filter(|c| !c.is_empty())
}
/// "oudfrans", "staroanglictina".
fn aged(name: &str) -> Option<Told> {
    let (age, rest) = AGES.iter().enumerate().find_map(|(age, of)| Some((age, of.iter().find_map(|w| name.strip_prefix(w))?)))?;
    let of = told(rest).filter(|_| rest.chars().count() >= 4)?;
    Some(Told { code: older(of.code, age).unwrap_or(of.code), by: name.len() - rest.len() + of.by, alone: true })
}
fn known(code: &str) -> bool {
    !matches!(code, "?" | "-")
}

pub fn codes() -> impl Iterator<Item = &'static str> {
    names().codes.iter().copied().filter(|c| known(c))
}

/// `EnglishUnitedStates`, `eng`, `Англо`, "Old Norse" → `en`, `en`, `en`, `non`; empty when unknown.
pub fn code(name: &str) -> &'static str {
    named(name).first().map_or("", |n| n.code)
}

/// The language that the last of some words of a text names, "Old High German".
pub fn in_text(words: &[&str]) -> Option<&'static str> {
    // "is" and "la" are codes, and in a text words like any other.
    let last = named(&words.last().filter(|w| w.chars().count() > 3).map(|_| words.join(" "))?).pop()?;
    Some(last.code).filter(|c| !c.is_empty())
}
/// The language that a text names and nothing else: "Old English", "Norwegian Bokmål", but not "English literature".
pub fn exactly(text: &str) -> Option<&'static str> {
    let all = named(text);
    let code = all.first()?.code;
    (!code.is_empty() && all.len() <= 2 && all.iter().all(|n| n.code == code)).then_some(code)
}
/// Languages that a name cut short may stand for: "Engl.", "нем.", "G.".
pub fn short(name: &str) -> Vec<&'static str> {
    let (name, all) = (fold(name).replace(' ', ""), names());
    if name.is_empty() {
        return vec![];
    }
    let like = |list: &'static [(u32, u16)], is: fn(&str, &str) -> bool| {
        let name = name.clone();
        list[list.partition_point(|e| entry(e.0) < &name[..])..].iter().take_while(move |e| is(entry(e.0), &name)).map(|e| all.codes[e.1 as usize])
    };
    let mut codes: Vec<&str> = like(&all.starts, |name, short| name.starts_with(short)).chain(like(&all.whole, |name, short| name == short)).filter(|c| known(c)).collect();
    codes.sort_unstable();
    codes.dedup();
    codes
}

/// Languages with the same number are written with the same letters. Codes that nobody knows are
/// taken for Latin ones.
pub fn writing(code: &str) -> u8 {
    match code {
        "ru" | "uk" | "be" | "bg" | "sr" | "mk" | "kk" | "ky" | "tg" | "tt" | "ba" | "mn" | "cv" | "cu" | "orv" | "rue" | "ab" | "abq" | "av" | "ce" | "inh" | "kbd" | "ady" | "lez" | "dar" | "lbe" | "kum" | "nog"
        | "krc" | "os" | "tab" | "agx" | "rut" | "tkr" | "udi" | "kaa" | "tyv" | "alt" | "kjh" | "cjs" | "sah" | "xal" | "bua" | "evn" | "eve" | "gld" | "ulc" | "oaa" | "niv" | "ckt" | "kpy" | "itl" | "yrk" | "nio"
        | "sel" | "ket" | "kca" | "mns" | "kv" | "koi" | "udm" | "chm" | "mrj" | "myv" | "mdf" | "sjd" | "dng" | "yag" | "sgh" => 1,
        "el" | "grc" => 2,
        "he" | "yi" | "arc" => 3,
        "ar" | "fa" | "ur" | "ug" | "ps" | "prs" | "ckb" | "sd" | "ks" | "bal" | "glk" | "mzn" | "lrc" | "arz" | "ary" | "apc" => 4,
        "hy" | "xcl" => 5,
        "ka" | "xmf" | "sva" | "bbl" => 6,
        "hi" | "sa" | "mr" | "ne" | "mai" | "bho" | "bh" | "awa" | "raj" | "kok" | "new" | "pra" => 7,
        "bn" | "as" => 8,
        "ta" => 9,
        "th" => 10,
        "ja" | "zh" | "yue" | "lzh" | "wuu" | "hak" | "ryu" => 11,
        "ko" => 12,
        "te" => 13,
        "kn" => 14,
        "ml" => 15,
        "gu" => 16,
        "pa" => 17,
        "or" => 18,
        "si" => 19,
        "km" => 20,
        "lo" => 21,
        "my" | "shn" | "mnw" => 22,
        "bo" | "dz" => 23,
        "am" | "ti" | "gez" => 24,
        "syr" | "aii" => 25,
        "dv" => 26,
        "cop" => 27,
        _ => 0,
    }
}

/// Chinese, Japanese and Korean titles have the pair as two characters: "英和辞典", "汉英词典", "영한사전".
fn together(title: &str) -> Option<(&'static str, &'static str)> {
    let of = |c: char| {
        Some(match c {
            '英' | '영' => "en",
            '汉' | '漢' | '中' | '华' | '華' | '중' => "zh",
            '日' | '和' | '일' => "ja",
            '法' | '仏' | '불' => "fr",
            '德' | '独' | '독' => "de",
            '俄' | '露' | '노' | '러' => "ru",
            '西' | '서' => "es",
            '意' | '伊' => "it",
            '韩' | '韓' | '한' => "ko",
            '葡' => "pt",
            '越' => "vi",
            '泰' => "th",
            '拉' | '羅' => "la",
            '阿' => "ar",
            '藏' => "bo",
            '蒙' => "mn",
            '维' | '維' => "ug",
            '梵' => "sa",
            '缅' | '緬' => "my",
            '柬' => "km",
            '荷' | '蘭' => "nl",
            _ => return None,
        })
    };
    // These say it by themselves. The others are parts of other words too, and "和" is "and" in Chinese.
    const SURE: &[&str] = &["英和", "和英", "英日", "日英", "英汉", "英漢", "汉英", "漢英", "日汉", "汉日", "德汉", "汉德", "法汉", "汉法", "俄汉", "汉俄", "英英", "仏和", "和仏", "独和", "和独", "西和", "和西", "露和", "和露", "伊和", "和伊", "羅和", "葡和", "和葡", "蘭和"];
    let letters: Vec<char> = title.chars().collect();
    letters.windows(2).enumerate().find_map(|(i, w)| {
        let after = letters.get(i + 2).copied();
        let korean = |c: char| ('가'..='힣').contains(&c);
        let sure = match (korean(w[0]), korean(w[1])) {
            (true, true) => title.contains("사전") && after.is_none_or(|c| !korean(c) || matches!(c, '사' | '대' | '소' | '입' | '활')),
            (false, false) => SURE.contains(&&*String::from_iter(w)) || !w.contains(&'和') && after.is_some_and(|c| matches!(c, '词' | '辞' | '詞' | '辭' | '字' | '大' | '双' | '雙')),
            _ => false,
        };
        of(w[0]).zip(of(w[1])).filter(|_| sure)
    })
}

/// A word of a title and the language that it names, or several words that name one together: "Old High German".
struct Named {
    /// What separates it from the previous one.
    gap: String,
    letters: usize,
    code: &'static str,
    alone: bool,
}
fn named(title: &str) -> Vec<Named> {
    let mut words: Vec<(String, String)> = Vec::new();
    let mut gap = String::new();
    let mut inside = false;
    let mut before = ' ';
    for c in title.chars() {
        if c.is_alphabetic() || inside && unicode_normalization::char::is_combining_mark(c) {
            // UniversalEnRu
            let hump = c.is_uppercase() && before.is_lowercase();
            if !inside || hump {
                words.push((std::mem::take(&mut gap), String::new()));
            }
            words.last_mut().unwrap().1.push(c);
            inside = true;
        } else {
            inside = false;
            gap.push(c);
        }
        before = c;
    }
    let folded: Vec<String> = words.iter().map(|w| fold(&w.1).replace(' ', "")).collect();
    let mut out: Vec<Named> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        gap += &words[i].0;
        // The longest name of several words. It has to need the last of them, not only its beginning: "German-Icelandic" is not Germanic.
        let found = (1..=3.min(words.len() - i)).rev().find_map(|n| {
            let apart = words[i + 1..i + n].iter().any(|w| !matches!(w.0.trim(), "" | "-"));
            let (whole, last) = (folded[i..i + n].concat(), &folded[i + n - 1]);
            let needs = |by: usize| whole.get(whole.len() - last.len()..by).is_some_and(|w| w == last || w.chars().count() >= 4);
            told(&whole).filter(|t| !apart && (n == 1 || t.code != "?" && needs(t.by))).map(|t| (n, t))
        });
        let (mut n, mut code, alone) = found.map_or((1, "", false), |(n, t)| (n, t.code, t.alone));
        // "American" is English, but not in "American Spanish". The code of Dutch is a usual word behind it: "Américain du cinéma".
        let next = || folded.get(i + n).filter(|w| words[i + n].0 == " " && w.chars().count() > 3).and_then(|w| told(w));
        if code == "-" && ["ameri", "амери"].iter().any(|a| folded[i].starts_with(a)) && !next().is_some_and(|t| known(t.code)) {
            code = "en";
        }
        // "Persa antiguo"
        if known(code) && !code.is_empty() {
            let age = folded.get(i + n).filter(|_| words[i + n].0 == " ").and_then(|w| AGES.iter().position(|a| a.contains(&&**w)));
            if let Some(old) = age.and_then(|a| older(code, a)) {
                (n, code) = (n + 1, old);
            }
        }
        if code != "-" {
            let letters = words[i..i + n].iter().map(|w| w.1.chars().count()).sum();
            out.push(Named { gap: std::mem::take(&mut gap), letters, code: if known(code) { code } else { "" }, alone });
        }
        i += n;
    }
    out
}

/// Finds a pair such as "En-Ru", "eng_rus", "English-Russian" or
/// "Англо-русский" in the name of a dictionary.
pub fn guess(name: &str) -> Option<(&'static str, &'static str)> {
    pair(name).or_else(|| {
        // "English (Legal)-French"
        let (before, rest) = name.split_once('(')?;
        let (_, after) = rest.split_once(')')?;
        pair(&format!("{}{}", before.trim_end(), after.trim_start()))
    }).or_else(|| sides(name))
}
/// "Anglais de l'hydrologie - Français": one language on each side, with other words beside it.
fn sides(name: &str) -> Option<(&'static str, &'static str)> {
    let (a, b) = [" - ", " – ", " — ", " → ", " -> "].iter().find_map(|by| name.split_once(by))?;
    let only = |side: &str| {
        let mut all: Vec<&str> = named(side).iter().filter(|w| w.alone && !w.code.is_empty()).map(|w| w.code).collect();
        all.dedup();
        (all.len() == 1).then(|| all[0])
    };
    only(a).zip(only(b)).filter(|(a, b)| a != b)
}

/// Of files of wikis: `dewiki-20170825`, `enwiktionary`. A wiktionary explains words of all languages in its own.
fn wiki(name: &str) -> Option<(&'static str, &'static str)> {
    let name = name.to_lowercase();
    let (lang, rest) = name.split_at(name.find("wik")?);
    let lang = if lang == "simple" { "en" } else { codes().find(|c| *c == lang)? };
    ["wiki", "wiktionary"].iter().any(|w| rest.starts_with(w)).then_some((if rest.starts_with("wiktionary") { "" } else { lang }, lang))
}

/// The only language that a name has: "Dictionary of English Idioms". Nobody knows whether the other one is the same.
fn alone(name: &str) -> Option<&'static str> {
    let mut found = None;
    let words = named(name);
    for (i, w) in words.iter().enumerate().filter(|(_, w)| !w.code.is_empty() && w.alone) {
        // "Danish-Dothraki": one of a pair, and the other one is not known.
        let joins = |c: Option<char>| c.is_some_and(|c| matches!(c, '-' | '–' | '—' | '→' | '↔' | '>' | '/' | '_'));
        if i > 0 && joins(w.gap.chars().last()) || joins(words.get(i + 1).and_then(|w| w.gap.chars().next())) || found.is_some_and(|f| f != w.code) {
            return None;
        }
        found = Some(w.code);
    }
    found.or_else(|| {
        // "reader.dict RU", but not "Collins IT" or "Oxford UK".
        let last = name.split_whitespace().last().filter(|l| name.chars().any(char::is_lowercase) && LAST.contains(l))?;
        Some(code(last)).filter(|c| !c.is_empty())
    })
}
/// Codes at the end of a title that mean nothing else.
const LAST: &[&str] = &[
    "EN", "DE", "FR", "ES", "RU", "PL", "PT", "NL", "CS", "CZ", "SK", "HU", "RO", "BG", "UA", "SV", "FI", "DA", "EL", "TR", "HE", "AR", "FA", "HI", "JA", "JP", "ZH", "CN", "KO", "KR", "VI", "LT", "LV", "ET",
];

/// Languages of a dictionary that does not tell them itself, by its name or its file. Either may stay empty.
pub fn of_names(name: &str, file: &str) -> Option<(&'static str, &'static str)> {
    let stem = file.split('.').next().unwrap_or(file);
    guess(name)
        .or_else(|| guess(stem))
        .or_else(|| wiki(stem))
        .or_else(|| together(name))
        .or_else(|| together(stem))
        .or_else(|| alone(name).or_else(|| alone(stem)).map(|l| (l, "")))
}

fn pair(name: &str) -> Option<(&'static str, &'static str)> {
    let usual = |code: &str| names().codes.iter().take_while(|c| **c != "?").any(|c| *c == code);
    named(name).windows(2).find_map(|w| {
        let (a, b, gap) = (&w[0], &w[1], w[1].gap.trim());
        // Two letters are often just a word, so codes need a proper separator, and rare ones a usual one beside them.
        let short = a.letters <= 3 || b.letters <= 3;
        let apart = matches!(gap, "-" | "_" | "–" | "—" | ">" | "->" | "→" | "/") || w[1].gap.is_empty();
        let sure = if short { apart && (usual(a.code) || usual(b.code)) } else { apart || a.code != b.code };
        (sure && !a.code.is_empty() && !b.code.is_empty()).then_some((a.code, b.code))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_the_name_of_its_language() {
        codes().for_each(|c| assert!(["", c].contains(&code(c)), "{c} is taken for {}", code(c)));
        let long = "afr ara deu ell eng est eus fas fra gle hin hye isl jpn kat kor lat mkd nld nob nno pol ron rus sqi srp swe swh vie zho";
        assert!(long.split(' ').all(|c| code(c).len() == 2), "{:?}", long.split(' ').map(code).collect::<Vec<_>>());
    }
    #[test]
    fn names_in_texts() {
        let last = |text: &str| in_text(&text.split(' ').collect::<Vec<_>>());
        assert_eq!([last("akin to Dutch"), last("Old High German"), last("aus dem Lateinischen"), last("из греческого")], [Some("nl"), Some("goh"), Some("la"), Some("el")]);
        // "is" is Icelandic only where codes stand, and "house" is no language, whatever stands before it.
        assert_eq!([last("this is"), last("German house"), last("")], [None; 3]);
        assert_eq!([short("Engl"), short("нем"), short("schwed")], [["en"], ["de"], ["sv"]]);
        assert!(short("D").contains(&"nl") && short("D").contains(&"de") && short("").is_empty() && short("Webster").is_empty());
    }
    #[test]
    fn names() {
        for (n, c) in [("EnglishUnitedStates", "en"), ("Russian", "ru"), ("GermanNewSpelling", "de"), ("ukr", "uk"), ("Dothraki", ""), ("Latvian", "lv"), ("Latin", "la")]
            .into_iter()
            .chain([("Old English", "ang"), ("OldEnglish", "ang"), ("Middle High German", "gmh"), ("Древнегреческий", "grc"), ("ancien français", "fro"), ("oudfrans", "fro"), ("staropolski", "pl")])
            .chain([("Greek", "el"), ("Khmer", "km"), ("khm", "km"), ("Slovenský", "sk"), ("slovenski", "sl"), ("Türkmence", "tk"), ("Türkçe", "tr"), ("Germanic", ""), ("Modern Greek", "el")])
            .chain([("Český", "cs"), ("한국어", "ko"), ("ქართული", "ka"), ("Persa antiguo", "peo"), ("Sardinian", "sc")])
         {
            assert_eq!(code(n), c, "{n}");
        }
    }
    #[test]
    fn pairs() {
        for (n, p) in [
            ("Oxford Advanced (En-En)", Some(("en", "en"))),
            ("FreeDict_En-Ru", Some(("en", "ru"))),
            ("UniversalEnRu", Some(("en", "ru"))),
            ("English - Italian dictionary", Some(("en", "it"))),
            ("Новый большой англо-русский словарь", Some(("en", "ru"))),
            ("eng_rus", Some(("en", "ru"))),
            ("To be or no to be", None),
            ("Longman 6", None),
            ("Collins COBUILD", None),
            ("Français-Espagnol", Some(("fr", "es"))),
            ("Dizionario Italiano-Inglese / Inglese-Italiano", Some(("it", "en"))),
            ("Freelang English (Legal)-French Dictionary", Some(("en", "fr"))),
            ("dict.cc BS-DE-BS", Some(("bs", "de"))),
            ("Old English-English", Some(("ang", "en"))),
            ("Freelang English - Koine Greek Dictionary", Some(("en", "grc"))),
            ("Français ancien - Français", Some(("fro", "fr"))),
            ("Древнегреческо-русский словарь", Some(("grc", "ru"))),
            ("Anglicko-český slovník", Some(("en", "cs"))),
            ("Słownik niemiecko-polski", Some(("de", "pl"))),
            ("English-Modern Greek", Some(("en", "el"))),
            ("Mittelhochdeutsch – Deutsch", Some(("gmh", "de"))),
            ("Alsacien-Français", Some(("gsw", "fr"))),
            ("Burmese-English", Some(("my", "en"))),
            ("Коми-русский словарь", Some(("kv", "ru"))),
            ("Serbo-Croatian-English", Some(("sh", "en"))),
            ("Irish Gaelic - English", Some(("ga", "en"))),
            ("new-war words", None),
            ("German - English Dictionary", Some(("de", "en"))),
            ("German-Icelandic", Some(("de", "is"))),
            ("Eurfa Cymraeg, Welsh-English", Some(("cy", "en"))),
            ("Latin American Spanish-English", Some(("es", "en"))),
            ("Slavic-Germanic parallels", None),
            ("Americain (US) - Français", Some(("en", "fr"))),
            ("Français - Americain (US)", Some(("fr", "en"))),
            ("Freelang Américain des affaires - Français", Some(("en", "fr"))),
            ("Freelang Américain du cinéma - Français", Some(("en", "fr"))),
            ("Anglais de l'hydrologie - Français", Some(("en", "fr"))),
            ("Espagnol de l'astronomie - Français", Some(("es", "fr"))),
            ("American Spanish-English", Some(("es", "en"))),
            ("Duden - Deutsches Universalwörterbuch", None),
            ("Longman - English - a history", None),
        ] {
            assert_eq!(guess(n), p, "{n}");
        }
    }
    #[test]
    fn names_and_files() {
        for (n, f, p) in [
            ("", "dewiki-20170825-02.ifo", Some(("de", "de"))),
            ("", "simplewiki-20170118.ifo", Some(("en", "en"))),
            ("", "enwiktionary-20140221-1.ifo", Some(("", "en"))),
            ("specieswiki", "specieswiki-20131031.ifo", None),
            ("ライトハウス英和辞典", "", Some(("en", "ja"))),
            ("牛津袖珍英汉双解词典", "", Some(("en", "zh"))),
            ("Dictionary of English Idioms", "", Some(("en", ""))),
            ("Словарь синонимов русского языка", "", Some(("ru", ""))),
            ("Danish-Dothraki", "", None),
            ("Old Norse Dictionary", "", Some(("non", ""))),
            ("Lexer: Mittelhochdeutsches Handwörterbuch", "", Some(("gmh", ""))),
            ("Thai Dictionary", "", Some(("th", ""))),
            ("Pali Text Society", "", Some(("pi", ""))),
            ("Краткий словарь языка коми", "", Some(("kv", ""))),
            ("영한사전", "", Some(("en", "ko"))),
            ("新西汉词典", "", Some(("es", "zh"))),
            ("Каталог слов", "", None),
            ("Duden - Deutsches Universalwörterbuch", "", Some(("de", ""))),
            ("English for Germans", "", None),
            ("Roman mythology", "", None),
            ("American Heritage Dictionary", "", Some(("en", ""))),
            ("reader.dict RU", "", Some(("ru", ""))),
            ("Collins IT", "", None),
            ("Oxford Collocations UK", "", None),
            ("DWDS - Artikel", "", None),
            ("Longman 6", "longman.mdx", None),
        ] {
            assert_eq!(of_names(n, f), p, "{n} {f}");
        }
    }
    #[test]
    fn names_are_folded_and_each_is_of_one_language() {
        let mut seen: std::collections::HashMap<String, &str> = Default::default();
        for line in NAMES.lines() {
            let code = line.split(' ').next().unwrap().trim_end_matches('!');
            let mut whole = false;
            for w in line.split(' ').skip(1) {
                if w == "|" {
                    whole = true;
                    continue;
                }
                let name = w.trim_start_matches('=');
                assert!(!name.is_empty() && fold(name) == name, "{code}: {w:?} is not folded: {:?}", fold(name));
                let old = seen.insert(format!("{whole} {name}"), code);
                assert!(old.is_none(), "{name}: {old:?} and {code}");
                assert_eq!(told(name).map(|t| t.code), Some(code), "{name}");
            }
        }
        assert!(super::names().codes.len() > 300);
    }
}
