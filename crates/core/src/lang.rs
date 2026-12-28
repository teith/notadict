//! Languages of dictionaries: every format spells them its own way.

/// Code, how names of the language begin (English name first), other codes.
const LANGUAGES: &[(&str, &[&str], &[&str])] = &[
    ("en", &["english", "англ", "englisch", "anglais", "inglés", "ingles", "inglês", "angielsk", "américain", "americain", "ingiliz", "i̇ngiliz"], &["eng"]),
    ("ru", &["russian", "русск", "рус", "rosyjsk", "russisch"], &["rus", "russe", "russo", "ruso"]),
    ("uk", &["ukrain", "украин", "україн"], &["ukr", "ua"]),
    ("be", &["belarus", "byelorus", "белорус", "белару"], &["bel", "by"]),
    ("de", &["german", "deutsch", "немец", "allemand", "alemán", "aleman", "alemão", "tedesc", "duits", "niemiec"], &["deu", "ger", "ge"]),
    ("fr", &["french", "franç", "франц", "franç", "francés", "frances", "francês", "franzö", "französ", "frans", "francus"], &["fra", "fre"]),
    ("es", &["spanish", "españ", "испан", "spanis", "espagn", "espanhol", "espanol", "spagnol", "castellan", "hiszpań"], &["spa", "sp"]),
    ("it", &["italian", "итал", "italien", "italiaans", "włosk"], &["ita"]),
    ("pt", &["portug", "порту", "português"], &["por"]),
    ("pl", &["polish", "polski", "польск", "polon", "polnisch"], &["pol"]),
    ("cs", &["czech", "чешск"], &["ces", "cze", "cz"]),
    ("sk", &["slovak", "словац"], &["slk", "slo"]),
    ("sl", &["sloven", "словен"], &["slv"]),
    ("nl", &["dutch", "nederl", "нидерл", "голланд", "niederl", "néerl", "neerl", "flamand"], &["nld", "dut", "du"]),
    ("sv", &["swed", "швед"], &["swe", "sw"]),
    ("no", &["norweg", "норвеж"], &["nor", "nob", "nno", "nb", "nn"]),
    ("da", &["danish", "датск", "danois", "dänisch"], &["dan"]),
    ("fi", &["finnish", "финск", "finnois", "suomi"], &["fin"]),
    ("et", &["eston", "эстон"], &["est"]),
    ("lv", &["latvian", "латыш", "latvie", "lettisch"], &["lav"]),
    ("lt", &["lithuan", "литов"], &["lit"]),
    ("hu", &["hungar", "венгер"], &["hun"]),
    ("ro", &["romanian", "român", "roumain", "rumän", "румын"], &["ron", "rum"]),
    ("bg", &["bulgar", "болгар", "бълг"], &["bul"]),
    ("sr", &["serb", "сербск", "српск"], &["srp"]),
    ("hr", &["croat", "хорват"], &["hrv"]),
    ("mk", &["macedon", "македон"], &["mkd"]),
    ("sq", &["alban", "албан", "albán"], &["sqi", "alb"]),
    ("tr", &["turkish", "турец", "türk", "turc"], &["tur"]),
    ("az", &["azer", "азерб"], &["aze"]),
    ("kk", &["kazakh", "казах", "қазақ"], &["kaz"]),
    ("ky", &["kyrgyz", "киргиз", "кыргыз"], &["kir"]),
    ("uz", &["uzbek", "узбек"], &["uzb"]),
    ("tg", &["tajik", "таджик"], &["tgk"]),
    ("tt", &["tatar", "татар"], &["tat"]),
    ("ba", &["bashkir", "башкир"], &["bak"]),
    ("mn", &["mongol", "монгол"], &["mon"]),
    ("el", &["greek", "гречес", "ελλην", "griech", "griego"], &["ell", "gre", "gr"]),
    ("la", &["latin", "латин"], &["lat"]),
    ("eo", &["esperanto", "эсперанто"], &["epo"]),
    ("ga", &["irish", "ирланд"], &["gle"]),
    ("cy", &["welsh", "валлий"], &["cym", "wel"]),
    ("eu", &["basque", "баскс"], &["eus", "baq"]),
    ("gl", &["galician", "gallego", "галис"], &["glg"]),
    ("oc", &["occitan", "provenç", "окситан"], &["oci"]),
    ("br", &["breton", "bretón", "бретон"], &["bre"]),
    ("gd", &["gaelic", "гэльск"], &["gla"]),
    ("bs", &["bosni", "боснийск"], &["bos"]),
    ("cv", &["chuvash", "чуваш", "чăваш"], &["chv"]),
    ("tk", &["turkmen", "туркмен"], &["tuk"]),
    ("ug", &["uyghur", "уйгур"], &["uig"]),
    ("bo", &["tibetan", "тибет"], &["bod", "tib"]),
    ("ne", &["nepali", "непальск"], &["nep"]),
    ("te", &["telugu", "телугу"], &["tel"]),
    ("yo", &["yoruba", "йоруба"], &["yor"]),
    ("ca", &["catalan", "катал"], &["cat"]),
    ("is", &["iceland", "исланд"], &["isl", "ice"]),
    ("af", &["afrikaans", "африкаанс"], &["afr"]),
    ("sw", &["swahili", "суахили"], &["swa"]),
    ("id", &["indones", "индонез"], &["ind"]),
    ("ml", &["malayalam", "малаялам"], &["mal"]),
    ("ms", &["malay", "малайск"], &["msa", "may"]),
    ("vi", &["vietnam", "вьетн"], &["vie"]),
    ("tl", &["tagalog", "filipino", "тагал"], &["tgl"]),
    ("he", &["hebrew", "иврит"], &["heb", "iw"]),
    ("yi", &["yiddish", "идиш"], &["yid"]),
    ("ar", &["arabic", "араб"], &["ara"]),
    ("fa", &["persian", "farsi", "персид"], &["fas", "per"]),
    ("ur", &["urdu", "урду"], &["urd"]),
    ("hy", &["armenian", "армян"], &["hye", "arm"]),
    ("ka", &["georgian", "грузин"], &["kat", "geo"]),
    ("hi", &["hindi", "хинди"], &["hin"]),
    ("sa", &["sanskrit", "санскр"], &["san"]),
    ("bn", &["bengali", "бенгал"], &["ben"]),
    ("ta", &["tamil", "тамил"], &["tam"]),
    ("th", &["thai", "тайск"], &["tha"]),
    ("ja", &["japan", "япон", "日本", "japon"], &["jpn", "jp"]),
    ("zh", &["chinese", "китай", "中文", "汉", "chinois", "漢"], &["zho", "chi", "cn"]),
    ("ko", &["korean", "корей", "한국"], &["kor", "kr"]),
];

pub fn codes() -> impl Iterator<Item = &'static str> {
    LANGUAGES.iter().map(|l| l.0)
}

/// `EnglishUnitedStates`, `eng`, `Англо` → `en`; empty when unknown.
pub fn code(name: &str) -> &'static str {
    let n = name.trim().to_lowercase();
    if n.is_empty() {
        return "";
    }
    LANGUAGES
        .iter()
        .find(|l| l.0 == n || l.2.contains(&n.as_str()) || l.1.iter().any(|p| n.starts_with(p)))
        .map_or("", |l| l.0)
}

/// Languages with the same number are written with the same letters. Codes that nobody knows are
/// taken for Latin ones.
pub fn writing(code: &str) -> u8 {
    match code {
        "ru" | "uk" | "be" | "bg" | "sr" | "mk" | "kk" | "ky" | "tg" | "tt" | "ba" | "mn" => 1,
        "el" => 2,
        "he" | "yi" => 3,
        "ar" | "fa" | "ur" => 4,
        "hy" => 5,
        "ka" => 6,
        "hi" | "sa" => 7,
        "bn" => 8,
        "ta" => 9,
        "th" => 10,
        "ja" | "zh" => 11,
        "ko" => 12,
        _ => 0,
    }
}

/// Chinese and Japanese names of dictionaries have the pair as two characters.
const TOGETHER: &[(&str, &str, &str)] = &[
    ("英和", "en", "ja"), ("和英", "ja", "en"), ("英日", "en", "ja"), ("日英", "ja", "en"),
    ("英汉", "en", "zh"), ("英漢", "en", "zh"), ("汉英", "zh", "en"), ("漢英", "zh", "en"),
    ("日汉", "ja", "zh"), ("汉日", "zh", "ja"), ("德汉", "de", "zh"), ("汉德", "zh", "de"),
    ("法汉", "fr", "zh"), ("汉法", "zh", "fr"), ("俄汉", "ru", "zh"), ("汉俄", "zh", "ru"),
    ("英英", "en", "en"),
];

/// Finds a pair such as "En-Ru", "eng_rus", "English-Russian" or
/// "Англо-русский" in the name of a dictionary.
pub fn guess(name: &str) -> Option<(&'static str, &'static str)> {
    pair(name).or_else(|| {
        // "English (Legal)-French"
        let (before, rest) = name.split_once('(')?;
        let (_, after) = rest.split_once(')')?;
        pair(&format!("{}{}", before.trim_end(), after.trim_start()))
    })
}

/// Of files of wikis: `dewiki-20170825`, `enwiktionary`. A wiktionary explains words of all languages in its own.
fn wiki(name: &str) -> Option<(&'static str, &'static str)> {
    let name = name.to_lowercase();
    let (lang, rest) = name.split_at(name.find("wik")?);
    let lang = if lang == "simple" { "en" } else { LANGUAGES.iter().find(|l| l.0 == lang)?.0 };
    ["wiki", "wiktionary"].iter().any(|w| rest.starts_with(w)).then_some((if rest.starts_with("wiktionary") { "" } else { lang }, lang))
}

/// The only language that a name has: "Dictionary of English Idioms". Nobody knows whether the other one is the same.
fn alone(name: &str) -> Option<&'static str> {
    let mut found = None;
    let letters: Vec<(usize, char)> = name.char_indices().collect();
    let mut i = 0;
    while i < letters.len() {
        let end = (i..letters.len()).find(|&j| !letters[j].1.is_alphabetic()).unwrap_or(letters.len());
        if end - i >= 5 {
            let word: String = letters[i..end].iter().map(|l| l.1).collect::<String>().to_lowercase();
            if let Some(l) = LANGUAGES.iter().find(|l| l.1.iter().any(|p| word.starts_with(p))) {
                // "Danish-Klingon": one of a pair, and the other one is not known.
                let joins = |c: Option<&(usize, char)>| c.is_some_and(|c| matches!(c.1, '-' | '–' | '—' | '→' | '↔' | '>' | '/' | '_'));
                if joins(letters[..i].last()) || joins(letters.get(end)) || found.is_some_and(|f| f != l.0) {
                    return None;
                }
                found = Some(l.0);
            }
        }
        i = end + 1;
    }
    found
}

/// Languages of a dictionary that does not tell them itself, by its name or its file. Either may stay empty.
pub fn of_names(name: &str, file: &str) -> Option<(&'static str, &'static str)> {
    let stem = file.split('.').next().unwrap_or(file);
    let together = |n: &str| TOGETHER.iter().filter_map(|t| Some((n.find(t.0)?, t))).min_by_key(|t| t.0).map(|t| (t.1 .1, t.1 .2));
    guess(name)
        .or_else(|| guess(stem))
        .or_else(|| wiki(stem))
        .or_else(|| together(name))
        .or_else(|| together(stem))
        .or_else(|| alone(name).or_else(|| alone(stem)).map(|l| (l, "")))
}

fn pair(name: &str) -> Option<(&'static str, &'static str)> {
    // Words with what separates each from the previous one.
    let mut words: Vec<(String, String)> = Vec::new();
    let mut gap = String::new();
    let mut inside = false;
    let mut before = ' ';
    for c in name.chars() {
        if c.is_alphabetic() {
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
    for w in words.windows(2) {
        let (a, b, gap) = (&w[0].1, &w[1].1, w[1].0.trim());
        let short = a.chars().count() <= 3 || b.chars().count() <= 3;
        // Two letters are often just a word, so codes need a proper separator.
        if short && !matches!(gap, "-" | "_" | "–" | "—" | ">" | "->" | "→" | "/") && !(gap.is_empty() && w[1].0.is_empty()) {
            continue;
        }
        let (a, b) = (code(a), code(b));
        if !a.is_empty() && !b.is_empty() {
            return Some((a, b));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        for (n, c) in [("EnglishUnitedStates", "en"), ("Russian", "ru"), ("GermanNewSpelling", "de"), ("ukr", "uk"), ("Klingon", ""), ("Latvian", "lv"), ("Latin", "la")] {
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
            ("Danish-Klingon", "", None),
            ("Duden - Deutsches Universalwörterbuch", "", Some(("de", ""))),
            ("English for Germans", "", None),
            ("Roman mythology", "", None),
            ("Longman 6", "longman.mdx", None),
        ] {
            assert_eq!(of_names(n, f), p, "{n} {f}");
        }
    }
}
