//! Dictionaries that have words of all languages, each under its name, as every Wiktionary does: "Russian" stands above the word there, or
//! "ходить (Russisch)", and a page may have several. So its own headings tell of which languages its words are.

use crate::{lang, text};
use std::collections::BTreeSet;

/// A heading names a language in at least this part of the articles, this part of the headings of that level does, and there are no more of
/// them in an article: a book that has each word in five languages has five.
const ARTICLES: f32 = 0.5;
const NAMES: f32 = 0.6;
const EACH: f32 = 1.5;
/// So many languages are not there by chance.
const LANGUAGES: usize = 3;
/// A heading is no longer than that, with its tags.
const LONG: usize = 2000;

/// What stands over a part of an article: its level, what is in it, and where it begins and ends.
pub struct Heading<'a> {
    pub level: u8,
    html: &'a str,
    at: usize,
    end: usize,
}
impl Heading<'_> {
    pub fn language(&self) -> Option<&'static str> {
        language(&text::plain(self.html))
    }
}
/// An article without the headword that the app puts above it.
pub fn body(html: &str) -> &str {
    html.strip_prefix("<div class=\"heads\">").and_then(|h| h.split_once("</div>")).map_or(html, |h| h.1)
}
/// All headings of an article, `<h2 id="x">Old <b>English</b></h2>`.
pub fn headings(html: &str) -> Vec<Heading<'_>> {
    let html = body(html);
    let b = html.as_bytes();
    let (mut out, mut from) = (Vec::new(), 0);
    while let Some(at) = memchr::memchr(b'<', &b[from..]).map(|i| from + i) {
        from = at + 1;
        let [h, level, next] = [1, 2, 3].map(|i| b.get(at + i).copied().unwrap_or(0));
        if h | 32 != b'h' || !(b'1'..=b'6').contains(&level) || next.is_ascii_alphanumeric() {
            continue;
        }
        let Some(open) = memchr::memchr(b'>', &b[at..]).map(|i| at + i + 1) else { break };
        let near = &b[open..(open + LONG).min(b.len())];
        let Some(close) = memchr::memchr_iter(b'<', near).find(|i| near[*i..].get(1..4).is_some_and(|t| t[0] == b'/' && t[1] | 32 == b'h' && t[2] == level)) else { continue };
        let end = memchr::memchr(b'>', &b[open + close..]).map_or(b.len(), |i| open + close + i + 1);
        out.push(Heading { level: level - b'0', html: &html[open..open + close], at, end });
        from = end;
    }
    out
}
/// The language that a heading names: "English", "ходить (Russisch)", "Italiano [modifica]", "Русский (дореформенная орфография)".
fn language(heading: &str) -> Option<&'static str> {
    let whole = heading.split('[').next()?.trim();
    let parts = whole.strip_suffix(')').and_then(|w| w.rsplit_once('('));
    parts.and_then(|w| lang::exactly(w.1)).or_else(|| lang::exactly(whole)).or_else(|| lang::exactly(parts?.0.trim()))
}
/// The language that an article without headings begins with: "<p><a>Tedesco</a> <b>ablehnen</b>".
fn first(html: &str) -> Option<&'static str> {
    let run = body(html).split('<').filter_map(|t| t.split_once('>').map_or(Some(t), |t| Some(t.1))).find(|t| t.contains(char::is_alphabetic))?;
    language(&text::plain(run))
}
/// Where an article leads that is nothing but a link, as wikis have them for other spellings and for forms.
pub fn leads_to(html: &str) -> Option<String> {
    let html = body(html);
    if html.len() > LONG || html.matches("<a").count() != 1 {
        return None;
    }
    let link = html.split_once("<a")?.1.split_once('>')?.1.split_once("</a")?.0;
    let word = text::plain(link).trim().to_string();
    (!word.is_empty() && text::plain(html).trim() == word).then_some(word)
}

/// The level of headings that name the language of what stands below them, if a dictionary has that. `some`: headings of a few articles, each
/// with its level and the language that it names.
pub fn level(some: &[Vec<(u8, Option<&'static str>)>]) -> Option<u8> {
    let part = |n: usize, of: usize| n as f32 / of.max(1) as f32;
    (1..=6).find(|level| {
        let of: Vec<Vec<Option<&str>>> = some.iter().map(|a| a.iter().filter(|h| h.0 == *level).map(|h| h.1).collect()).collect();
        let (all, named) = (of.iter().map(Vec::len).sum(), of.iter().flatten().flatten().count());
        let with = of.iter().filter(|a| a.iter().any(Option::is_some)).count();
        let langs: BTreeSet<&str> = of.iter().flatten().copied().flatten().collect();
        part(with, some.len()) >= ARTICLES && part(named, all) >= NAMES && part(named, with) <= EACH && langs.len() >= LANGUAGES
    })
}
/// The languages that an article has something of, each once.
pub fn languages(html: &str, level: u8) -> Vec<&'static str> {
    let all = headings(html);
    if all.is_empty() {
        return first(html).into_iter().collect();
    }
    let mut out = Vec::new();
    for l in all.iter().filter(|h| h.level == level).filter_map(Heading::language) {
        if !out.contains(&l) {
            out.push(l);
        }
    }
    out
}
/// What an article has of one language.
pub fn only(html: &str, level: u8, lang: &str) -> String {
    let html = body(html);
    let all = headings(html);
    if all.is_empty() {
        return if first(html) == Some(lang) { html.into() } else { String::new() };
    }
    let all: Vec<Heading> = all.into_iter().filter(|h| h.level <= level).collect();
    let ends = all.iter().skip(1).map(|h| h.at).chain([html.len()]);
    all.iter().zip(ends).filter(|(h, _)| h.level == level && h.language() == Some(lang)).map(|(h, end)| &html[h.end..end]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUSE: &str = "<div class=\"heads\"><h3>house</h3></div><h2 id=\"e\"><span class=\"x\">English</span> [edit]</h2><h3>Etymology</h3><p>From Middle English hous</p><H2>French</H2 ><h3>Noun</h3><p>house (music)</p>\
        <h2>Jèrriais</h2><p>x</p><h1>See also</h1><p>German</p>";

    #[test]
    fn headings_name_languages() {
        let all: Vec<(u8, Option<&str>)> = headings(HOUSE).iter().map(|h| (h.level, h.language())).collect();
        assert_eq!(all, [(2, Some("en")), (3, None), (2, Some("fr")), (3, None), (2, Some("nrf")), (1, None)]);
        assert_eq!(languages(HOUSE, 2), ["en", "fr", "nrf"]);
        assert_eq!(only(HOUSE, 2, "en"), "<h3>Etymology</h3><p>From Middle English hous</p>");
        assert_eq!(only(HOUSE, 2, "fr"), "<h3>Noun</h3><p>house (music)</p>");
        assert_eq!(only(HOUSE, 2, "de"), "");
        // Old articles of some have no headings, and other spellings nothing but a link.
        let old = "<p> <a href=\"tedesco\" title=\"tedesco\">Tedesco</a> <b>ablehnen</b></p><ol><li>rifiutare</li></ol>";
        assert_eq!(languages(&format!("<div class=\"heads\"><h3>Italiano</h3></div>{old}"), 2), ["de"]);
        assert_eq!((languages(old, 2), only(old, 2, "de"), only(old, 2, "it")), (vec!["de"], old.to_string(), String::new()));
        assert_eq!((languages("<p>rifiutare, <a>Tedesco</a></p>", 2), languages("Italiano", 2)), (vec![], vec!["it"]));
        let to = ["<div class=\"heads\"><h3>авиеток</h3></div><a href=\"авиетка\">авиетка</a>", "<p><b><a href='x'>All &amp; <i>one</i></a></b></p>\n", "s. <a>x</a>", "<a>x</a>, <a>y</a>", "<a>x", "x", "<a></a>"];
        assert_eq!(to.map(leads_to), [Some("авиетка".to_string()), Some("All & one".into()), None, None, None, None, None]);
        assert!(headings("<h2>never closed").is_empty() && headings("a < b <h2").is_empty() && headings("<hr><header>x</header>").is_empty());
        let of = ["ходить (Russisch)", "Русский", "Norwegian Bokmål", "Old English", "Serbo-Croatian", "Italiano", "Gift (Deutsch)", "Русский (дореформенная орфография)"].map(language);
        assert_eq!(of, ["ru", "ru", "no", "ang", "sh", "it", "de", "ru"].map(Some));
        assert_eq!(["Note / Riferimenti", "Etymology", "Inhaltsverzeichnis", "Translingual", "English literature", "ходить", "", "()"].map(language), [None; 8]);
    }
    #[test]
    fn which_headings_do() {
        let page = |lang: &'static str| vec![(2, Some(lang)), (3, None), (3, None)];
        let wiktionary: Vec<_> = ["en", "de", "ru", "en", "la", "en"].map(page).into_iter().chain([vec![], vec![(2, None), (2, Some("en"))]]).collect();
        assert_eq!(level(&wiktionary), Some(2));
        // One language, or each word in five of them, or what is hardly ever there.
        assert_eq!(level(&["en"; 9].map(page)), None);
        assert_eq!(level(&vec![["en", "de", "fr", "it", "es"].map(|l| (2, Some(l))).to_vec(); 9]), None);
        assert_eq!(level(&[wiktionary, vec![vec![(3, None)]; 9]].concat()), None);
        assert_eq!(level(&[]), None);
    }
}
