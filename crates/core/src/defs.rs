//! Where an article of an explanatory dictionary says what its word means, among menus, grammar,
//! examples and all the rest.

use crate::fold::fold;
use crate::related::{
    self as rel, attributes,
    labels::{self, Class, Kind},
    tag_end,
};
use crate::text;

/// Tags without an end.
const EMPTY: &[&str] = &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"];
/// One of these ends another of its kind that was left open.
const ENDLESS: &[&str] = &["li", "p", "dd", "dt", "tr", "td", "th", "option"];
const SMALL: &[&str] = &["a", "abbr", "acronym", "b", "em", "font", "i", "small", "span", "strong", "sub", "sup", "u"];
/// Definitions that are taken from one article.
const MOST: usize = 3;

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Text,
    /// Not a definition: an example, a part of speech, synonyms.
    Beside,
    /// Leads to places of the same article.
    Menu,
}

struct Open<'a> {
    name: &'a str,
    part: Part,
    /// Where a definition begins, and whether it belongs to the word and not to a phrase.
    def: Option<(usize, bool)>,
    phrase: bool,
}

fn is(name: &str, of: &[&str]) -> bool {
    of.iter().any(|n| n.eq_ignore_ascii_case(name))
}

fn names(value: &str) -> impl Iterator<Item = &str> {
    value.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty())
}

/// "js-toc" is what a script finds the element by: at Cambridge the whole article has it.
fn is_menu(value: &str) -> bool {
    value.split_whitespace().filter(|c| !c.starts_with("js-")).flat_map(names).any(|w| is(w, &["toc", "contents", "tableofcontents", "menu", "nav", "navbar", "navigation", "breadcrumb", "breadcrumbs"]))
}

/// Classes that dictionaries give to a definition itself, not to what is around it: "def ddef_d",
/// "dtText", "dwdswb-definition", "enumeration__text".
fn is_def(class: &str) -> bool {
    class.split_whitespace().any(|c| {
        let c = c.to_ascii_lowercase();
        matches!(&*c, "def" | "dfn" | "dtext" | "dttext" | "ddef_d" | "deftext" | "def_text" | "def-text" | "definition-text" | "enumeration__text" | "gloss")
            || c.strip_suffix("definition").or(c.strip_suffix("_def")).or(c.strip_suffix("-def")).is_some_and(|b| b.is_empty() || !b.ends_with(char::is_alphanumeric) || c.ends_with("def"))
    })
}

/// The article without what is not wanted, and the definitions that are marked as such.
/// `named`: names of classes tell menus too.
fn walk(html: &str, only_menus: bool, named: bool) -> (String, Vec<(String, bool)>) {
    let mut out = String::with_capacity(html.len() / 2);
    let mut defs = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    let mut rest = html;
    fn close(open: &mut Vec<Open>, to: usize, out: &str, defs: &mut Vec<(String, bool)>) {
        while open.len() > to {
            if let Some((from, own)) = open.pop().and_then(|o| o.def) {
                defs.push((text::plain(&out[from..]).replace('\n', " "), own));
            }
        }
    }
    while !rest.is_empty() {
        let part = open.last().map_or(Part::Text, |o| o.part);
        let at = memchr::memchr(b'<', rest.as_bytes()).unwrap_or(rest.len());
        if part == Part::Text {
            out.push_str(&rest[..at]);
        }
        rest = &rest[at..];
        if let Some(tail) = rest.strip_prefix("<!--") {
            rest = tail.split_once("-->").map_or("", |t| t.1);
            continue;
        }
        let ends = rest.starts_with("</");
        let tag = rest.get(1 + ends as usize..).unwrap_or("");
        if !tag.starts_with(|c: char| c.is_ascii_alphabetic()) {
            // A sign and not a tag.
            let n = 1.min(rest.len());
            if part == Part::Text {
                out.push_str(&rest[..n]);
            }
            rest = &rest[n..];
            continue;
        }
        let Some(end) = tag_end(tag) else { break };
        let whole = &rest[..1 + ends as usize + end + 1];
        rest = &rest[whole.len()..];
        let tag = &tag[..end];
        let name = &tag[..tag.bytes().position(|b| !b.is_ascii_alphanumeric()).unwrap_or(tag.len())];
        if ends {
            if let Some(n) = open.iter().rposition(|o| o.name.eq_ignore_ascii_case(name)) {
                close(&mut open, n, &out, &mut defs);
                if part == Part::Text || open.last().map_or(Part::Text, |o| o.part) == Part::Text {
                    out.push_str(whole);
                }
            }
            continue;
        }
        if is(name, &["script", "style", "title"]) {
            let end = format!("</{name}");
            rest = rest.as_bytes().windows(end.len()).position(|w| w.eq_ignore_ascii_case(end.as_bytes())).map_or("", |i| &rest[i..]);
            continue;
        }
        if is(name, ENDLESS) && open.last().is_some_and(|o| o.name.eq_ignore_ascii_case(name)) {
            let n = open.len() - 1;
            close(&mut open, n, &out, &mut defs);
        }
        let (above, phrase, inside) = open.last().map_or((Part::Text, false, false), |o| (o.part, o.phrase, open.iter().any(|o| o.def.is_some())));
        let mut now = Open { name, part: above, def: None, phrase };
        let mut class = "";
        for (key, value) in attributes(&tag[name.len()..]) {
            if key.eq_ignore_ascii_case("class") {
                class = value;
            }
            let jumps = key.eq_ignore_ascii_case("href") && (value.starts_with('#') || value.starts_with("entry://#"));
            if jumps && !inside || (key.eq_ignore_ascii_case("class") || key.eq_ignore_ascii_case("id")) && named && is_menu(value) {
                now.part = Part::Menu;
            }
        }
        if is(name, &["nav", "button", "select"]) {
            now.part = Part::Menu;
        }
        if now.part != Part::Menu && !only_menus {
            let kind = labels::class(class);
            now.phrase |= matches!(kind, Some(Class::Group(_) | Class::Example));
            match kind {
                _ if !inside && is_def(class) => {
                    now.part = Part::Text;
                    now.def = Some((out.len(), !now.phrase));
                }
                // "pos-body" may hold the whole article.
                Some(Class::Pos | Class::Label) if is(name, SMALL) && !inside && begins(&out) => now.part = Part::Beside,
                // A link to a related word may be a word of a definition.
                Some(Class::Group(Kind::See)) if inside => {}
                Some(Class::Example | Class::Skip | Class::Group(_)) => now.part = Part::Beside,
                _ => {}
            }
        }
        if now.part == Part::Text || above == Part::Text {
            out.push_str(whole);
        }
        if !is(name, EMPTY) {
            open.push(now);
        }
    }
    close(&mut open, 0, &out, &mut defs);
    (out, defs)
}

/// Whether the line has no words yet. Further on "jmd." and "etw." are a part of what is said.
fn begins(out: &str) -> bool {
    let from = memchr::memrchr_iter(b'<', out.as_bytes()).find(|at| {
        let tag = out[at + 1..].trim_start_matches('/');
        !is(&tag[..tag.bytes().position(|b| !b.is_ascii_alphanumeric()).unwrap_or(tag.len())], SMALL)
    });
    !text::plain(&out[from.unwrap_or(0)..]).split(|c: char| !c.is_alphabetic()).any(|w| w.chars().count() > 2)
}

/// An article without the menus that lead around in it. One that would lose everything stays as it is.
pub fn without_menus(html: &str) -> String {
    for named in [true, false] {
        let out = text::plain(&walk(html, true, named).0);
        let mut lines: Vec<&str> = out.lines().filter(|l| !counts(l)).collect();
        lines.dedup();
        if !lines.is_empty() {
            return lines.join("\n");
        }
    }
    text::plain(html)
}

/// What the word means, the first few meanings.
pub fn find(html: &str, word: &str) -> Vec<String> {
    let found = find_in(html, word, true);
    // What is called a menu may hold the whole article.
    if found.is_empty() { find_in(html, word, false) } else { found }
}

fn find_in(html: &str, word: &str, named: bool) -> Vec<String> {
    let (rest, mut defs) = walk(html, false, named);
    for d in &mut defs {
        d.0 = tidy(&d.0).to_string();
    }
    defs.retain(|d| d.0.chars().count() > 2);
    if defs.iter().any(|d| d.1) {
        defs.retain(|d| d.1);
    }
    let mut found: Vec<String> = Vec::new();
    for (d, _) in defs {
        if !found.contains(&d) {
            found.push(d);
        }
    }
    if found.is_empty() {
        found = in_lines(&text::plain(&rest), word);
    }
    found.truncate(MOST);
    found
}

/// Definitions of an article that marks nothing: behind numbers, or else the first line that looks like one.
fn in_lines(text: &str, word: &str) -> Vec<String> {
    let (mut numbered, mut plain, mut behind) = (Vec::new(), None, None);
    let mut waits = false;
    let name = fold(word);
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if counts(line) || fold(line) == name {
            continue;
        }
        let (line, number) = lead(line);
        if line.is_empty() {
            waits |= number;
            continue;
        }
        let number = std::mem::take(&mut waits) || number;
        let line = without_topic(tidy(line), number);
        if line.is_empty() {
            waits = number;
            continue;
        }
        if let Some(rest) = after(line, &name) {
            behind = behind.or_else(|| sentence(rest, 3).then(|| rest.to_string()));
            // "Water is a clear liquid" goes on, "I. run1 S1 /rʌn/ verb" is a heading.
            if !number || line.contains(" /") || line.contains('[') || line[..line.len() - rest.len()].contains(|c: char| c.is_ascii_digit()) {
                continue;
            }
        }
        if number && sentence(line, 1) {
            numbered.push(line.to_string());
            if numbered.len() == MOST {
                break;
            }
        } else if !number && plain.is_none() && sentence(line, 3) {
            plain = Some(line.to_string());
        }
    }
    if numbered.is_empty() { plain.or(behind).into_iter().collect() } else { numbered }
}

/// Longman and Cambridge name the topic of a meaning before it: "LIQUID the clear liquid", "MOVE QUICKLY".
fn without_topic(line: &str, number: bool) -> &str {
    let bare = line.split('[').next().unwrap_or(line);
    if bare.chars().filter(|c| c.is_uppercase()).count() > 2 && !bare.contains(char::is_lowercase) {
        return "";
    }
    match line.split_once(' ') {
        Some((topic, rest)) if number && topic.len() > 3 && topic.bytes().all(|b| b.is_ascii_uppercase() || b == b'/') && rest.starts_with(char::is_lowercase) => rest,
        _ => line,
    }
}

/// "verb (1)", "more… (2)": a line of a menu.
fn counts(line: &str) -> bool {
    line.chars().count() < 60 && line.strip_suffix(')').and_then(|l| l.rsplit_once('(')).is_some_and(|(_, n)| (1..4).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The line without numbers, bullets and labels in brackets before it, and whether there was a number.
fn lead(mut line: &str) -> (&str, bool) {
    let mut number = false;
    loop {
        // So Cambridge marks its definitions.
        number |= line.trim_start().starts_with('▸');
        // Collins tells with these how usual a word is.
        if ["◆◆", "◆◇", "◇◇"].iter().any(|s| line.trim_start().starts_with(s)) {
            line = line.trim_start().trim_start_matches(['◆', '◇']);
        }
        line = line.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '▸' | '▪' | '•' | '■' | '●' | '►' | ':' | '*' | '❖' | '|'));
        let end = line.find(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, 'Ⅰ'..='Ⅻ')).unwrap_or(line.len());
        let (mark, rest) = line.split_at(end);
        let closed = rest.starts_with(['.', ')']) && rest[1..].chars().next().is_none_or(char::is_whitespace);
        let digits = mark.bytes().take_while(u8::is_ascii_digit).count();
        let is_number = (1..3).contains(&digits) && mark.len() <= digits + 1 && (closed || rest.starts_with(' ') || rest.is_empty())
            || closed && mark.len() == 1 && mark.as_bytes()[0].is_ascii_lowercase()
            || number && mark.len() == 1 && (rest.starts_with(" :") || rest.starts_with(" ["))
            || !mark.is_empty() && mark.chars().all(|c| matches!(c, 'Ⅰ'..='Ⅻ'))
            || !mark.is_empty() && mark.bytes().all(|b| matches!(b, b'I' | b'V' | b'X')) && (closed || rest.is_empty());
        if is_number {
            number = true;
            line = rest.trim_start_matches(['.', ')']);
        } else if let Some(rest) = brackets(line) {
            line = rest;
        } else {
            return (line, number);
        }
    }
}

/// What follows "[transitive]" or "<itr.; ist>:".
fn brackets(line: &str) -> Option<&str> {
    let (from, to) = [('[', ']'), ('<', '>')].into_iter().find(|b| line.starts_with(b.0))?;
    let mut depth = 0;
    let end = line.char_indices().find(|(_, c)| {
        depth += (*c == from) as i32 - (*c == to) as i32;
        depth == 0
    })?;
    let rest = &line[end.0 + 1..];
    rest.chars().next().is_none_or(|c| c.is_whitespace() || c == ':').then_some(rest)
}

/// Without references at the end and signs before an example.
fn tidy(line: &str) -> &str {
    let mut end = line.find(['⇨', '⇒', '→', '↑']).filter(|at| *at > 0).unwrap_or(line.len());
    for sign in [" OPP ", " SYN ", " — see ", " (Freq. "] {
        end = end.min(line.find(sign).unwrap_or(end));
    }
    let line = &line[..end];
    line.trim_start_matches([':', ' ', ';']).trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ':' | ';' | ','))
}

/// What follows the word at the beginning of a line, without its transcription and part of speech.
fn after<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let end = line.char_indices().map(|(i, _)| i).chain([line.len()]).skip(1).take(name.chars().count() * 2 + 4).filter(|i| line[*i..].chars().next().is_none_or(|c| !c.is_alphabetic() && !matches!(c, '·' | '‧' | '-' | '\u{301}')))
        .find(|i| fold(&line[..*i].replace(['·', '‧'], "")) == name)?;
    let mut rest = line[end..].trim_start_matches([' ', ',']);
    // "run1", "run 1".
    rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    loop {
        rest = lead(rest).0;
        if let Some(tail) = rest.strip_prefix('/').and_then(|r| r.split_once('/')).filter(|(s, _)| s.len() < 80) {
            rest = tail.1;
            continue;
        }
        match rest.split_once(' ') {
            Some((first, tail)) if first != "a" && labels::pos(first.trim_matches(['(', ')', ','])).is_some() => rest = tail,
            _ => return Some(rest),
        }
    }
}

/// Whether it can say what a word means: no caption, no transcription, no example, at least so many words.
fn sentence(line: &str, least: usize) -> bool {
    let words = line.split_whitespace().filter(|w| w.contains(char::is_alphabetic)).count();
    let far_east = line.chars().filter(|c| matches!(c, '\u{3040}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}')).count();
    let caption = line.split_once(':').is_some_and(|(before, _)| before.split_whitespace().count() < 3);
    let sounds = line.contains(['ˈ', 'ː', 'ˌ']);
    (words >= least || far_east >= 4)
        && line.chars().count() > 2
        && !line.starts_with(['↑', '→', '⇒', '⇨', '»', '□', '◇', '◊', '◆', '☆', '-', '–', '—', '~', '/', '<', '[', '='])
        && !(caption || sounds)
        && labels::pos(line).is_none()
        && rel::listed(line, "").is_none_or(|l| l.1.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As the site of Cambridge makes its pages, with the menu of the MDX.
    const PAGE: &str = r##"<div class="page"><div class="cont"><b>Contents</b><ul><li><a href="#v">verb</a> (1)<ul><li>retrieve (1)</li><li>more… (1)</li></ul></li></ul></div>
<div class="pr entry-body__el"><div class="pos-header dpos-h"><span class="hw">fetch</span> <span class="pos">verb</span> <span class="ipa">fetʃ</span></div>
<div class="pos-body"><div class="def-block ddef_block"><div class="ddef_h"><span class="epp-xref">B1</span><div class="def ddef_d db">to go to another place to get <a class="query" href="/x">something</a>: </div></div>
<div class="def-body"><div class="examp"><span class="eg deg">Shall I fetch your coat?</span></div></div></div>
<div class="def-block"><div class="def ddef_d db">to be sold for a price</div></div>
<div class="idioms"><div class="def">to do small jobs</div></div></div></div></div>"##;

    #[test]
    fn marked() {
        assert_eq!(find(PAGE, "fetch"), ["to go to another place to get something", "to be sold for a price"]);
        assert_eq!(find("<p class='dwdswb-definition'>Gebäude</p><p class=definitions>x</p>", "Haus"), ["Gebäude"]);
        assert!(!without_menus(PAGE).contains("(1)"));
        assert_eq!(without_menus("<a href='#a'>one</a>"), "one");
    }
    /// The MDX "Cambridge English Dictionary Online": the root itself is "js-toc".
    #[test]
    fn menus_around_all() {
        let page = |root: &str| format!(r##"<div class="{root}"><div class="mod mod-toc"><div class="h3">Contents</div><ul><li><a>verb</a> <span>(1)</span><ul><li><a href="#b-1">fetch (1)</a></li></ul></li></ul></div>
<div class="tabs__content on"><h3><span class="hw">fetch</span></h3><span class="pos">verb</span><p class="def-head"><b class="def">to go and <a href="entry://get">get</a> something: </b></p><span class="def-body"><span class="eg">Fetch it!</span></span></div></div>"##);
        for root in ["tabs js-tabs-wrap js-toc", "toc"] {
            assert_eq!(find(&page(root), "fetch"), ["to go and get something"], "{root}");
            assert!(without_menus(&page(root)).contains("to go and get something"));
        }
        assert!(!without_menus(&page("js-toc")).contains("Contents"));
    }
    #[test]
    fn by_lines() {
        for (html, word, defs) in [
            // The menu alone, without any classes.
            ("<b>Contents</b><br>verb (1)<br>fetch (1)<br>fetch<br>verb<br>to go and get something<br>Go and fetch it now!", "fetch", &["to go and get something"][..]),
            ("Haus, das; -es, Häuser [mhd. hūs]:<br>1.<br>a) Gebäude, das Menschen dient:<br>ein großes Haus bauen;<br>b) Wohnung, Heim", "Haus", &["Gebäude, das Menschen dient", "Wohnung, Heim"]),
            ("re·trieve<br>/rɪˈtriːv/ verb<br>1 [+ obj]<br>1 a : to get and bring back<br>Police retrieved it soon", "retrieve", &["to get and bring back"]),
            ("[Date: 1400; Origin: x]<br>1. to find something ⇨ recover:<br>• Syn: get, find", "retrieve", &["to find something"]),
            ("apple /ˈæpl/ n. a round fruit with firm flesh", "apple", &["a round fruit with firm flesh"]),
            ("maison [mɛzɔ̃] n. f.<br>I<br>1 Bâtiment d'habitation. ⇒ Bâtiment, bâtisse", "maison", &["Bâtiment d'habitation."]),
            ("cat<br>noun", "cat", &[]),
            // Some articles are whole pages with the name of the dictionary as the title.
            ("<html><head><title>My Big Dictionary</title></head><body><p>noun</p><p>a small tame animal</p></body></html>", "cat", &["a small tame animal"]),
            ("run1 /rʌn/ verb (past tense ran)<br>1. MOVE QUICKLY<br>a) [intransitive] to move very quickly<br>2. RACE to run in a race OPP walk", "run", &["to move very quickly", "to run in a race"]),
            ("I. run1 S1 /rʌn/ verb<br>▸ (ILLNESS)<br>▸ F0<br>▸ a condition of the bowels", "run", &["a condition of the bowels"]),
            ("<b>Haus</b><br>1. <i class=p>ugs.</i> <i class=p>jmd.</i> Heim, in dem <i class=p>jmd.</i> lebt", "Haus", &["Heim, in dem jmd. lebt"]),
        ] {
            assert_eq!(find(html, word), defs, "{html}");
        }
    }
}
