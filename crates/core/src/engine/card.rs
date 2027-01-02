//! What a card for learning a word has on it: how it sounds and a short translation or definition.

use super::*;
use crate::defs;
use crate::related::{self as rel, Custom, Facts, Known, Manner};

/// Dictionaries that are asked, one after another, and articles of each.
const DICTS: usize = 12;
const ARTICLES: usize = 8;
/// As much of an article as is read, in bytes. What a word means stands at the beginning.
const LONG: usize = 60_000;
/// Translations on one card, and how many letters they may have together.
pub(super) const MEANINGS: usize = 4;
const WIDE: usize = 80;
/// Where no dictionary translates the word, so much of an article is there instead.
const TEXT: usize = 160;

/// A dictionary that nothing has to be prepared for, and whether its translations are in another
/// writing than its headwords.
struct Plain<'a>(&'a Live, bool);
impl Manner for Plain<'_> {
    fn own(&self) -> bool {
        false
    }
    fn apart(&self) -> bool {
        self.1
    }
    fn prose(&self) -> bool {
        false
    }
    fn known(&self, fold: &str) -> Known {
        match self.0.words().some(fold, 1) {
            Ok(found) if !found.is_empty() => Known::Headword,
            _ => Known::No,
        }
    }
}

impl Engine {
    /// `sound` is a transcription without its brackets, `text` a translation, or how an article
    /// begins where there is none (`whole` is false then). Dictionaries are asked in their order. A translation goes
    /// before a definition of an earlier dictionary (`name` is the one that it comes from), at most `most` of them, unless the reader has put them in this order for cards: `strict`.
    pub(super) fn card(&self, word: &str, dicts: &Dicts, strict: bool, most: usize) -> Result<Value> {
        let found = self.lookup(word, &dicts.iter().filter(|d| !is_bank(&d.0)).cloned().collect())?;
        let (mut sound, mut said, mut begins) = (None, None, None);
        let mut name = String::new();
        for d in found["dicts"].as_array().into_iter().flatten().take(DICTS) {
            let (Some(id), Some(form)) = (d["id"].as_str(), d["word"].as_str()) else { continue };
            // One that is damaged leaves the word to the others.
            let Ok((info, live)) = self.live(id) else { continue };
            let Ok(articles) = live.articles(form) else { continue };
            let articles: Vec<&str> = articles.iter().take(ARTICLES).map(|h| cut(h, LONG)).collect();
            // The base form sounds in another way than the form that was kept.
            if sound.is_none() && fold(form) == fold(word) {
                sound = articles.iter().find_map(|h| transcription(&defs::without_menus(h)));
            }
            if said.is_none() && !(strict && begins.is_some()) {
                said = translation(&info, &live, form, &articles, most);
                if said.is_some() {
                    name = info.meta.name.clone();
                }
                if said.is_none() && begins.is_none() {
                    begins = definition(&articles, form, most).or_else(|| articles.iter().find_map(|h| beginning(&defs::without_menus(h), form)));
                    if begins.is_some() {
                        name = info.meta.name.clone();
                    }
                }
            }
            if sound.is_some() && (said.is_some() || strict && begins.is_some()) {
                break;
            }
        }
        Ok(json!({ "sound": sound.unwrap_or_default(), "whole": said.is_some(), "name": name, "text": said.or(begins).unwrap_or_default() }))
    }
}

/// The first translations that the articles of one dictionary name.
fn translation(info: &Info, live: &Live, word: &str, articles: &[&str], most: usize) -> Option<String> {
    let (from, to) = (info.meta.from.as_str(), info.meta.to.as_str());
    let named = !from.is_empty() && !to.is_empty();
    let manner = Plain(live, lang::writing(from) != lang::writing(to));
    if (named && from == to) || (!named && explains(&manner, word, articles)) {
        return None;
    }
    let read = |html: &&str| {
        let facts: Facts = rel::read(html, word, Custom { foreign: true, ..Custom::default() }, &mut |w| manner.known(w) != Known::No);
        // "Synonyms: Einrichtung, Anstalt" are words of the first language.
        let near: HashSet<String> = facts.rels.iter().map(|r| fold(&r.word)).collect();
        let mut all = facts.meanings(word, &manner);
        all.retain(|m| !near.contains(&m.key));
        // Pieces of longer phrases only when there is nothing else.
        if all.iter().any(|m| !m.weak) {
            all.retain(|m| !m.weak);
        }
        all
    };
    let all: Vec<Vec<rel::Meaning>> = articles.iter().map(read).collect();
    // Some have an article for each meaning, and the usual one is not always the first.
    let mut out = String::new();
    let mut had = HashSet::new();
    for m in (0..most).flat_map(|n| all.iter().filter_map(move |a| a.get(n))) {
        if had.len() >= most || (!out.is_empty() && out.chars().count() + m.text.chars().count() + 2 > WIDE) {
            break;
        }
        if had.insert(&m.key) {
            out += if out.is_empty() { "" } else { ", " };
            out += &m.text;
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The first definitions that have room on a card.
fn definition(articles: &[&str], word: &str, most: usize) -> Option<String> {
    let mut all = articles.iter().flat_map(|h| defs::find(h, word));
    let mut out = shorten(&all.next()?);
    // Without a wish for fewer there are as many as have room.
    let more = if most < MEANINGS { most.max(1) - 1 } else { usize::MAX };
    for d in all.take(more) {
        if out.chars().count() + d.chars().count() + 2 > TEXT {
            break;
        }
        out.truncate(out.trim_end_matches('.').len());
        out += "; ";
        out += &d;
    }
    Some(out)
}

/// Whether a dictionary that does not name its languages explains words in their own one: then
/// most words of its articles are headwords too.
fn explains(manner: &Plain, word: &str, articles: &[&str]) -> bool {
    // Menus and grammar are in one language in any case.
    let said = articles.iter().flat_map(|h| defs::find(h, word)).collect::<Vec<_>>().join(" ");
    let text = if fulltext::words(&said).count() > 5 { said } else { articles.iter().map(|h| text::plain(cut(h, 2000))).collect::<Vec<_>>().join(" ") };
    let (word, mine) = (fold(word), rel::writing(word));
    let words: Vec<String> = fulltext::words(&text).map(|w| w.0).filter(|w| w.chars().count() > 2 && *w != word && rel::writing(w) == mine).take(40).collect();
    words.len() >= 3 && words.iter().filter(|w| manner.known(w) != Known::No).count() * 2 >= words.len()
}

/// `[ˈhæpɪ]` or `/ˈhæpi/` near the beginning, without what is around it.
fn transcription(text: &str) -> Option<String> {
    let text = cut(text, 600);
    let mut rest = text;
    while let Some(at) = rest.find(['[', '/']) {
        let end = if rest[at..].starts_with('[') { ']' } else { '/' };
        let inside = &rest[at + 1..];
        let Some(to) = inside.find([end, '\n']) else {
            rest = inside;
            continue;
        };
        let sound = inside[..to].trim();
        if inside[to..].starts_with(end) && sound.chars().count() <= 60 && !sound.contains(['[', ';']) && sound.chars().any(is_sound) {
            return Some(sound.into());
        }
        // The second line of "and/or" may be the first one of a transcription.
        rest = inside;
    }
    None
}

/// Letters of the phonetic alphabet that no language writes its words with.
fn is_sound(c: char) -> bool {
    matches!(c, '\u{250}'..='\u{2af}' | 'ˈ' | 'ˌ' | 'ː' | 'ˑ' | 'θ')
}

/// How an article goes on after its word.
fn beginning(text: &str, word: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().map(str::trim).skip_while(|l| fold(l) == fold(word) || l.is_empty()).collect();
    let all = lines.join(" ");
    // It has a place of its own on the card.
    let all = match transcription(&all) {
        Some(sound) => all.replacen(&format!("[{sound}]"), "", 1).replacen(&format!("/{sound}/"), "", 1).split_whitespace().collect::<Vec<_>>().join(" "),
        None => all,
    };
    (!all.is_empty()).then(|| shorten(&all))
}

fn shorten(all: &str) -> String {
    if all.chars().count() <= TEXT {
        return all.into();
    }
    let short: String = all.chars().take(TEXT).collect();
    // Not in the middle of a word, where words have spaces between them.
    let end = short.rfind(' ').filter(|at| *at > short.len() / 2).unwrap_or(short.len());
    format!("{}…", short[..end].trim_end_matches([' ', ',', ';', '.', ':']))
}

fn cut(text: &str, most: usize) -> &str {
    let mut end = text.len().min(most);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sounds() {
        for (text, sound) in [
            ("happy\n[ˈhæpɪ] adj.", Some("ˈhæpɪ")),
            ("either/or\nword /ˈwɜːd/ n", Some("ˈwɜːd")),
            ("[разг.] дом [m]", None),
            ("Haus [haʊ̯s", None),
            ("1/2 ʃ [x; ʃ]", None),
        ] {
            assert_eq!(transcription(text).as_deref(), sound, "{text}");
        }
    }
    #[test]
    fn beginnings() {
        assert_eq!(beginning("cat\n\nan animal\nwith fur", "Cat").as_deref(), Some("an animal with fur"));
        assert_eq!(beginning("cat", "cat"), None);
        assert_eq!(beginning("went [wɛnt] p. of go", "cat").as_deref(), Some("went p. of go"));
        let long = beginning(&"слово ".repeat(100), "cat").unwrap();
        assert!(long.ends_with("слово…") && long.chars().count() <= TEXT + 1, "{long}");
    }
}
