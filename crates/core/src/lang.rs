//! Languages of dictionaries: every format spells them its own way.

/// Code, how names of the language begin (English name first), other codes.
const LANGUAGES: &[(&str, &[&str], &[&str])] = &[
    ("en", &["english", "англ"], &["eng"]),
    ("ru", &["russian", "русск", "рус"], &["rus"]),
    ("uk", &["ukrain", "украин", "україн"], &["ukr", "ua"]),
    ("be", &["belarus", "byelorus", "белорус", "белару"], &["bel", "by"]),
    ("de", &["german", "deutsch", "немец"], &["deu", "ger", "ge"]),
    ("fr", &["french", "franç", "франц"], &["fra", "fre"]),
    ("es", &["spanish", "españ", "испан"], &["spa", "sp"]),
    ("it", &["italian", "итал"], &["ita"]),
    ("pt", &["portug", "порту"], &["por"]),
    ("pl", &["polish", "polski", "польск"], &["pol"]),
    ("cs", &["czech", "чешск"], &["ces", "cze", "cz"]),
    ("sk", &["slovak", "словац"], &["slk", "slo"]),
    ("sl", &["sloven", "словен"], &["slv"]),
    ("nl", &["dutch", "nederl", "нидерл", "голланд"], &["nld", "dut", "du"]),
    ("sv", &["swed", "швед"], &["swe", "sw"]),
    ("no", &["norweg", "норвеж"], &["nor", "nob", "nno", "nb", "nn"]),
    ("da", &["danish", "датск"], &["dan"]),
    ("fi", &["finnish", "финск"], &["fin"]),
    ("et", &["eston", "эстон"], &["est"]),
    ("lv", &["latvian", "латыш"], &["lav"]),
    ("lt", &["lithuan", "литов"], &["lit"]),
    ("hu", &["hungar", "венгер"], &["hun"]),
    ("ro", &["roman", "румын"], &["ron", "rum"]),
    ("bg", &["bulgar", "болгар", "бълг"], &["bul"]),
    ("sr", &["serb", "сербск", "српск"], &["srp"]),
    ("hr", &["croat", "хорват"], &["hrv"]),
    ("mk", &["macedon", "македон"], &["mkd"]),
    ("sq", &["alban", "албан"], &["sqi", "alb"]),
    ("tr", &["turkish", "турец"], &["tur"]),
    ("az", &["azer", "азерб"], &["aze"]),
    ("kk", &["kazakh", "казах", "қазақ"], &["kaz"]),
    ("ky", &["kyrgyz", "киргиз", "кыргыз"], &["kir"]),
    ("uz", &["uzbek", "узбек"], &["uzb"]),
    ("tg", &["tajik", "таджик"], &["tgk"]),
    ("tt", &["tatar", "татар"], &["tat"]),
    ("ba", &["bashkir", "башкир"], &["bak"]),
    ("mn", &["mongol", "монгол"], &["mon"]),
    ("el", &["greek", "гречес", "ελλην"], &["ell", "gre", "gr"]),
    ("la", &["latin", "латин"], &["lat"]),
    ("eo", &["esperanto", "эсперанто"], &["epo"]),
    ("ga", &["irish", "ирланд"], &["gle"]),
    ("cy", &["welsh", "валлий"], &["cym", "wel"]),
    ("eu", &["basque", "баскс"], &["eus", "baq"]),
    ("ca", &["catalan", "катал"], &["cat"]),
    ("is", &["iceland", "исланд"], &["isl", "ice"]),
    ("af", &["afrikaans", "африкаанс"], &["afr"]),
    ("sw", &["swahili", "суахили"], &["swa"]),
    ("id", &["indones", "индонез"], &["ind"]),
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
    ("ja", &["japan", "япон", "日本"], &["jpn", "jp"]),
    ("zh", &["chinese", "китай", "中文", "汉"], &["zho", "chi", "cn"]),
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

/// Finds a pair such as "En-Ru", "eng_rus", "English-Russian" or
/// "Англо-русский" in the name of a dictionary.
pub fn guess(name: &str) -> Option<(&'static str, &'static str)> {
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
        ] {
            assert_eq!(guess(n), p, "{n}");
        }
    }
}
