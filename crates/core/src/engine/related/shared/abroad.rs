//! Words of other languages that have one origin with a word, loans among them: "Haus", "huis" and "hus" for "house". Two sources tell of
//! them. What dictionaries translate a word by means the same, so it is enough that the letters go together. And articles in the word's own
//! language name words of others with the name of the language in front: "akin to Dutch dier, German Tier". Those may mean something else by
//! now.

use super::*;
use super::answer::key;
use crate::{crew::each, lang, related::abroad::Letters, text::plain};
use std::collections::BTreeMap;

/// A phrase of more words has nothing to do with the origin of a single one.
const PHRASE: usize = 3;
/// So many words of an article are looked at, and so many of those that a word's articles name are looked for in the lists of others.
const TOKENS: usize = 6000;
const NAMED: usize = 300;
/// So many headwords of a dictionary may have the word as a translation.
const SHARED: usize = 200;
/// The name of a language may stand for several words behind it: "Danish and Swedish hus".
const BEFORE: usize = 5;
/// What an article names as a word of another language is one of the same origin as long as the letters say no less than this: "Zeit" for
/// "tide". Of the words that a list of translations names most are less alike.
const ALIKE: f32 = -4.0;
/// How much a word that is less alike than that says for an article on origins and against a list of translations, one that is a little, and
/// one that is very much: logarithms of how many times more often the one has it than the other.
const ORIGINS: [f32; 3] = [-1.5, -0.2, 1.2];
/// A word that so many dictionaries of the article's language have is one of it: "the Old English word".
const USUAL: f32 = 0.1;
const COMMON: f32 = 0.3;
/// From here on a word is shown, and so many of each language. Of so many it is asked whether dictionaries of the language have them.
const LIKELY: f32 = 0.8;
const EACH: usize = 3;
const LOOKED: usize = 9;
/// Two words of one language that are so much alike are most likely forms of one, and the one with so much less to speak for it can go.
const FORM: f32 = 4.0;
const LESS: f32 = 0.8;
/// So many headwords of a dictionary are the same but for capitals and signs.
const SAME: usize = 8;
/// A word that the language of the article has so many times more often stands there by its own right: "Züge" beside "trains".
const FOREIGN: f32 = 4.0;

/// A word of another language, and who says something of it.
#[derive(Default)]
struct Found {
    /// As it is written, and how many wrote it so.
    ways: Vec<(String, usize)>,
    odds: f32,
    /// Dictionaries that translate the one by the other, and those whose article on the word names it as one of its language.
    said: BTreeSet<String>,
    named: BTreeSet<String>,
}
impl Found {
    fn add(&mut self, way: &str, odds: f32) {
        self.odds = odds;
        match self.ways.iter_mut().find(|w| w.0 == way) {
            Some(w) => w.1 += 1,
            None => self.ways.push((way.to_string(), 1)),
        }
    }
    /// As most write it, but rather not "ТЕЛЕФОН".
    fn written(&self) -> String {
        let way = self.ways.iter().rev().max_by_key(|w| (!is_loud(&w.0), w.1)).map(|w| &w.0[..]).unwrap_or_default();
        if is_loud(way) { way.to_lowercase() } else { way.to_string() }
    }
    /// How likely it is of the same origin. Measured in research/shared/abroad: the letters say the most where one word only translates the
    /// other, and little is left to say for them where an article names it.
    fn likely(&self) -> f32 {
        let odds = self.odds.min(11.0);
        let logit = match (self.said.is_empty(), self.named.is_empty()) {
            (_, true) => 0.35 + 0.4 * odds,
            (_, false) if odds < ALIKE => return 0.0,
            (true, false) => 2.6 + 0.15 * odds,
            (false, false) => 3.4 + 0.15 * odds,
        };
        1.0 / (1.0 + (-logit).exp())
    }
}
/// A word as it is shown, once for all languages that write it so.
struct Shown {
    word: String,
    langs: Vec<String>,
    likely: f32,
    open: bool,
    said: BTreeSet<String>,
    named: BTreeSet<String>,
}
/// All words of other languages by their languages and by how the letters have them.
type All = BTreeMap<(String, String), Found>;
/// The name of a language in a text: "German", or "G." with all that it may stand for.
enum Name {
    Whole(&'static str),
    /// `letter`: one letter stands for far too much, "C." also for Cervus.
    Short { all: Vec<&'static str>, letter: bool },
}
/// A word that a text names: its letters, how it is written, what the letters say, and the names of languages before it.
struct Token {
    key: String,
    way: String,
    odds: f32,
    names: Vec<Name>,
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(crate::fold::is_word(c) || unicode_normalization::char::is_combining_mark(c))).filter(|w| !w.is_empty())
}
/// "WEBSTER"
fn is_loud(word: &str) -> bool {
    word.chars().count() > 1 && word.contains(char::is_uppercase) && !word.contains(char::is_lowercase)
}
/// How the table of letters has a word of a language.
pub(super) fn letters(lang: &str, word: &str) -> String {
    net::plain_text(&key(lang, word))
}
/// A word before another one in a text, and what stands between them.
type Before<'a> = (&'a str, &'a str);
/// The languages that the last words before one may name, the last of them first: "Sw. & Dan. hus", "Danish and Swedish hus".
fn languages(before: &[Before]) -> Vec<Name> {
    let (mut all, mut i, mut joined) = (Vec::new(), before.len(), true);
    while i > 0 {
        let (word, after) = before[i - 1];
        // "[n. OE. der": the first is no language.
        if !all.is_empty() && after.contains(|c: char| !matches!(c, '.' | ',' | ';' | '&' | '/' | '+' | '-') && !c.is_whitespace()) {
            break;
        }
        // What is called "German Low German" is one language.
        joined |= after.contains(|c: char| c != '.' && !c.is_whitespace());
        let last: Vec<&str> = before[i.saturating_sub(3)..i].iter().map(|w| w.0).collect();
        // "n." is a noun, "G." is German.
        let letter = word.chars().count() == 1;
        let short = after.starts_with('.') && (!letter || word.starts_with(char::is_uppercase));
        if let Some(code) = lang::in_text(&last).filter(|_| joined) {
            all.push(Name::Whole(code));
            i -= (1..=last.len()).find(|n| lang::in_text(&last[last.len() - n..]) == Some(code)).unwrap_or(1);
            joined = false;
        } else if let Some(codes) = Some(lang::short(word)).filter(|l| joined && short && !l.is_empty()) {
            all.push(Name::Short { all: codes, letter });
            (i, joined) = (i - 1, false);
        } else if !joined && word.chars().count() <= 3 && !after.contains('.') {
            // "and"
            (i, joined) = (i - 1, true);
        } else {
            break;
        }
    }
    all
}
impl Engine {
    /// What dictionaries translate a word by, or have it as a translation of.
    fn said_abroad(&self, asked: &[&Asked], lang: &str, word: &str, x: &str, all: &mut All) {
        let table = Letters::own();
        let other = |a: &Asked| if a.from == lang { a.to.clone() } else { a.from.clone() };
        let there = asked.iter().filter(|a| !other(a).is_empty() && other(a) != lang).collect();
        let said = each(there, |a: &&Asked| {
            let to = other(a);
            let mut out: Vec<(String, String, f32)> = Vec::new();
            for m in a.shown.as_deref().and_then(|w| a.gives(w)).unwrap_or_default().into_iter().filter(|m| !m.weak && words(&m.text).count() <= PHRASE) {
                let all = words(&m.text).filter_map(|w| Some((letters(&to, w), w))).filter_map(|(y, w)| Some((table.odds(x, &y)?, y, w)));
                out.extend(all.max_by(|a, b| a.0.total_cmp(&b.0)).map(|(odds, y, w)| (y, w.to_string(), odds)));
            }
            (a.id.clone(), to, out)
        });
        let have: HashSet<&str> = asked.iter().map(|a| &a.id[..]).collect();
        let into = |info: &Info| info.meta.to == lang && !info.meta.from.is_empty() && info.meta.from != lang && !have.contains(&info.id[..]);
        let turned = each(self.active().into_iter().filter(|(info, _)| into(info)).collect(), |(info, live)| {
            let mut out: Vec<(String, String, f32)> = Vec::new();
            let (open, lone) = (self.open_related(&info, &live), self.lone(&info));
            for part in open.as_deref().and_then(|o| o.ties.as_deref()).unwrap_or(&[]).iter().chain(&lone) {
                for (n, note) in part.find(ties::key(Space::Said, &fold(word)), SHARED).unwrap_or_default() {
                    if unspelled(note).0 & 3 == WEAK {
                        continue;
                    }
                    if let Some(e) = live.words().get(n).ok().flatten().filter(|e| words(&e.word).count() == 1) {
                        let y = letters(&info.meta.from, &e.word);
                        out.extend(table.odds(x, &y).map(|odds| (y, e.word, odds)));
                    }
                }
            }
            (info.id.clone(), info.meta.from.clone(), out)
        });
        for (id, to, out) in said.into_iter().chain(turned) {
            for (y, way, odds) in out {
                let f = all.entry((to.clone(), y)).or_default();
                f.said.insert(id.clone());
                f.add(&way, odds);
            }
        }
    }
    /// What the articles of the word name as words of other languages.
    fn named_abroad(&self, notes: &steps::Notes, asked: &[&Asked], lang: &str, word: &str, x: &str, all: &mut All) {
        let table = Letters::own();
        let texts = each(asked.to_vec(), |a: &Asked| {
            let near = Near::new(&a.live, a.open.as_deref(), fold(word));
            let mut out: Vec<Token> = Vec::new();
            for text in near.own(word).map(|o| o.html).unwrap_or_default().iter().map(|h| plain(h)) {
                let mut before: Vec<Before> = Vec::new();
                let at = |w: &str| w.as_ptr() as usize - text.as_ptr() as usize;
                for w in words(&text).take(TOKENS) {
                    if let Some(last) = before.last_mut() {
                        last.1 = &text[at(last.0) + last.0.len()..at(w)];
                    }
                    // "fa[eth]ir" is no word, neither are "1913" and "WEBSTER".
                    let cut = text[at(w) + w.len()..].starts_with(['[', '?', '=']) || text[..at(w)].ends_with(']');
                    let names = if cut || w.contains(char::is_numeric) || is_loud(w) || lang::in_text(&[w]).is_some() { vec![] } else { languages(&before) };
                    if !names.is_empty() {
                        let key = letters("", w);
                        out.extend(table.odds(x, &key).map(|odds| Token { key, way: w.to_string(), odds, names }));
                    }
                    before.push((w, ""));
                    if before.len() > BEFORE {
                        before.remove(0);
                    }
                }
            }
            (a, out)
        });
        let mut tokens: BTreeMap<String, Vec<(&Asked, Token)>> = BTreeMap::new();
        for (a, out) in texts {
            for t in out {
                tokens.entry(t.key.clone()).or_default().push((a, t));
            }
        }
        let mut tokens: Vec<_> = tokens.into_iter().collect();
        tokens.sort_by(|a, b| b.1[0].1.odds.total_cmp(&a.1[0].1.odds));
        tokens.truncate(NAMED);
        let keys: Vec<String> = tokens.iter().map(|t| fold(&t.1[0].1.way)).collect();
        let has = each(self.active(), |(info, live)| (info.id.clone(), keys.iter().map(|k| live.words().some(k, 1).is_ok_and(|e| !e.is_empty())).collect::<Vec<bool>>()));
        let mut found: BTreeMap<&str, Vec<(String, &'static str, Token)>> = BTreeMap::new();
        for (i, (y, by)) in tokens.into_iter().enumerate() {
            let ids: Vec<&str> = has.iter().filter(|h| h.1[i]).map(|h| &h.0[..]).collect();
            // How usual it is in the dictionaries of a language.
            let share = |of: &str| notes.share(of, &ids);
            for (a, mut t) in by {
                let home = share(lang).max(share(&a.to));
                for name in std::mem::take(&mut t.names) {
                    let of: Vec<&str> = match name {
                        // Nobody has a dictionary of Gothic, but the book knows what is Gothic.
                        Name::Whole(l) if notes.many(l) == 0 => Some(l).filter(|_| home < USUAL).into_iter().collect(),
                        Name::Whole(l) => Some(l).filter(|l| if y == x { share(l) > home / 2.0 } else { share(l) > home && home < COMMON }).into_iter().collect(),
                        // "D." is Dutch before a word that German dictionaries hardly have. "Prov. et fig., qui" is no word of Provençal.
                        Name::Short { all, letter } => {
                            let least = all.iter().map(|l| share(l) / 2.0).fold(2.0 * home, f32::max);
                            all.into_iter().filter(|l| share(l) > least && (!letter || t.odds >= 0.0)).collect()
                        }
                    };
                    let one = |to| (y.clone(), to, Token { key: String::new(), way: t.way.clone(), odds: t.odds, names: vec![] });
                    found.entry(&a.id).or_default().extend(of.into_iter().filter(|l| *l != lang).map(one));
                }
            }
        }
        for (id, words) in found {
            // What an article tells of the origin of its word is mostly alike. A list of translations by languages is not.
            let mut each_once: Vec<_> = words.iter().map(|w| (w.1, &w.0, w.2.odds)).collect();
            each_once.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
            each_once.dedup_by(|a, b| (a.0, a.1) == (b.0, b.1));
            let speaks: f32 = each_once.iter().map(|w| ORIGINS[(w.2 >= 0.0) as usize + (w.2 >= ALIKE) as usize]).sum();
            let translates = speaks < 0.0;
            for (y, to, t) in words.into_iter().filter(|w| w.2.odds >= if translates || notes.many(w.1) == 0 { 0.0 } else { ALIKE }) {
                let f = all.entry((to.to_string(), y)).or_default();
                if translates { &mut f.said } else { &mut f.named }.insert(id.to_string());
                f.add(&t.way, t.odds);
            }
        }
    }
    /// Of the words of each language those that are likely, first those that more have: "Haus" before "Hausmusik". Where there are
    /// dictionaries of the language they have to have the word too, and not far less often than those of `lang`: how it is spoken is no word,
    /// and "Züge" is none of English. With each whether any dictionary has it.
    fn best_abroad(&self, notes: &steps::Notes, lang: &str, all: All) -> Vec<(String, Found, bool)> {
        let score = |f: &Found| f.likely() * (1.0 + f.said.len() as f32 + 2.0 * f.named.len() as f32).ln();
        let mut all: Vec<((String, String), Found)> = all.into_iter().filter(|(_, f)| f.likely() >= LIKELY).collect();
        all.sort_by(|a, b| a.0 .0.cmp(&b.0 .0).then(score(&b.1).total_cmp(&score(&a.1))).then(b.1.odds.total_cmp(&a.1.odds)));
        // Rather "Telefon" than "Telefonapparat" beside it, and "huis" than "huizen", if that has little to speak for it.
        let mut best: Vec<((String, String), Found)> = Vec::new();
        for (at, f) in all {
            let same = || best.iter().rev().take_while(|b| b.0 .0 == at.0);
            let is_form = |b: &((String, String), Found)| score(&f) < LESS * score(&b.1) && Letters::own().odds(&b.0 .1, &at.1).is_some_and(|o| o >= FORM);
            if same().count() < LOOKED && !same().any(|b| b.0 .1.chars().count() > 2 && at.1.contains(&b.0 .1) || is_form(b)) {
                best.push((at, f));
            }
        }
        let has = each(self.active(), |(info, live)| {
            let own = notes.has(lang, &info.id);
            best.iter().map(|((to, y), f)| {
                let theirs = notes.has(to, &info.id);
                let ways: Vec<String> = if own || theirs || notes.many(to) == 0 { f.ways.iter().map(|w| fold(&w.0)).collect::<BTreeSet<_>>().iter().filter_map(|w| live.words().some(w, SAME).ok()).flatten().map(|e| e.1.word).collect() } else { vec![] };
                let is = |w: &String| letters(to, w) == *y;
                ([!ways.is_empty(), theirs && !ways.is_empty(), own && !ways.is_empty()], ways.into_iter().filter(|w| theirs && is(w)).collect::<BTreeSet<_>>())
            }).collect::<Vec<([bool; 3], BTreeSet<String>)>>()
        });
        let mut out: Vec<(String, Found, bool)> = Vec::new();
        for (i, ((to, _), mut f)) in best.into_iter().enumerate() {
            let [any, theirs, own] = std::array::from_fn(|k| has.iter().filter(|h| h[i].0[k]).count());
            let [there, here] = [(theirs, &to[..]), (own, lang)].map(|(n, l)| n as f32 / notes.many(l).max(1) as f32);
            if (notes.many(&to) == 0 || theirs > 0 && here < FOREIGN * there) && out.iter().filter(|o| o.0 == to).count() < EACH {
                // "Nacht", though most who speak of it write "nacht".
                let mut ways: BTreeMap<&String, usize> = BTreeMap::new();
                has.iter().flat_map(|h| &h[i].1).for_each(|w| *ways.entry(w).or_default() += 1);
                if !ways.is_empty() {
                    f.ways = ways.into_iter().map(|(w, n)| (w.clone(), n)).collect();
                }
                out.push((to, f, any > 0));
            }
        }
        out
    }
    /// `of`: the dictionaries that have a word, as [`Engine::related_all`] gets them. For each language of the word those of other languages
    /// that are most likely of its origin, with how likely each is, and the dictionaries that translate the one by the other or name it.
    pub(in crate::engine) fn related_abroad(&self, of: &Value) -> Result<Value> {
        let asked: Vec<Asked> = self.asked(of).into_iter().map(|a| a.0).collect();
        let Some(word) = asked.first().and_then(|a| a.shown.clone()) else { return Ok(json!([])) };
        let notes = self.notes();
        let mut langs: Vec<String> = self.languages_of(&notes, &asked, &word, None).into_iter().map(|l| l.0).collect();
        if langs.is_empty() {
            // Few dictionaries, or a rare word.
            langs.extend(notes.main(&asked.iter().map(|a| &a.id[..]).collect::<Vec<_>>()).map(String::from));
        }
        let mut out = Vec::new();
        for lang in langs {
            let (own, x) = (asked.iter().filter(|a| notes.has(&lang, &a.id)).collect::<Vec<_>>(), letters(&lang, &word));
            let mut all = All::new();
            self.said_abroad(&own, &lang, &word, &x, &mut all);
            self.named_abroad(&notes, &own, &lang, &word, &x, &mut all);
            let mut words: Vec<Shown> = Vec::new();
            for (to, f, open) in self.best_abroad(&notes, &lang, all) {
                let (word, likely) = (f.written(), f.likely());
                match words.iter_mut().find(|w| w.word == word) {
                    Some(w) => {
                        (w.likely, w.open) = (w.likely.max(likely), w.open | open);
                        w.langs.push(to);
                        w.said.extend(f.said);
                        w.named.extend(f.named);
                    }
                    None => words.push(Shown { word, langs: vec![to], likely, open, said: f.said, named: f.named }),
                }
            }
            words.sort_by(|a, b| b.likely.total_cmp(&a.likely).then(b.langs.len().cmp(&a.langs.len())));
            let words: Vec<Value> = words.into_iter().map(|w| json!({ "word": w.word, "langs": w.langs, "likely": w.likely, "by": w.said, "named": w.named, "open": w.open })).collect();
            out.push(json!({ "lang": lang, "words": words }));
        }
        Ok(out.into())
    }
}
