//! Words of other languages that have one origin with a word, loans among them: "Haus", "huis" and "hus" for "house". Two sources tell of
//! them. What dictionaries translate a word by means the same, so it is enough that the letters go together. And articles in the word's own
//! language name words of others with the name of the language in front: "akin to Dutch dier, German Tier". Those may mean something else by
//! now.

use super::*;
use super::answer::key;
use crate::{crew::each, lang, related::{abroad::Letters, elsewhere::asked_from}, text::plain};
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
/// Where an article tells of the origin of its word the names of several languages stand so near each other, counted in words.
const ROUND: usize = 20;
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
/// So many dictionaries that have a word are asked if it is only a form.
const ASKED: usize = 5;
/// What all dictionaries of a language lack is no word of it if they have so many together. Of less they say nothing: "авантюрист" is not
/// among some thousand Bulgarian words of a Wiktionary. Measured in research/shared/abroad.
pub(super) const RICH: usize = 500_000;
/// A word that the language of the article has so many times more often stands there by its own right: "Züge" beside "trains". If those of the
/// other language say nothing, so many of its own dictionaries are enough: "structured" in a small Turkish one.
const FOREIGN: f32 = 4.0;
const OWN: f32 = 0.1;

/// From here on two words of another language are akin, and below that they are not. So many languages are told.
pub(super) const AKIN: f32 = 0.8;
const APART: f32 = 0.2;
const BESIDE: usize = 4;
/// A word that so many dictionaries have would have relatives if there were some.
const KNOWN: usize = 3;

/// A word of another language, and who says something of it.
#[derive(Default)]
struct Found {
    /// As it is written, and how many wrote it so.
    ways: Vec<(String, usize)>,
    odds: f32,
    /// Dictionaries that translate the one by the other, and those whose article on the word names it as one of its language.
    said: BTreeSet<String>,
    named: BTreeSet<String>,
    /// Somebody calls it a word of its language.
    told: bool,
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
/// A word that a text names: its letters, how it is written, what the letters say, and the names of languages before it. `label`: more than a space parts it
/// from these, "Danish: [1] magnet". `at`: the text and the place in it, counted in words.
struct Token {
    key: String,
    way: String,
    odds: f32,
    names: Vec<Name>,
    label: bool,
    at: (usize, usize),
}
impl Token {
    /// "Dutch hand, Old Norse hond": another language's word that is written in another way and goes with the letters stands near it.
    fn beside(&self, other: &Token, lang: &str) -> bool {
        let of = |t: &Token| t.names.first().and_then(|n| match n {
            Name::Whole(l) => Some(*l),
            Name::Short { all, .. } => all.first().copied(),
        });
        let near = self.at.0 == other.at.0 && self.at.1.abs_diff(other.at.1) <= ROUND;
        near && other.key != self.key && other.odds >= 0.0 && of(other).is_some_and(|l| l != lang && Some(l) != of(self))
    }
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(crate::fold::is_word(c) || unicode_normalization::char::is_combining_mark(c))).filter(|w| !w.is_empty())
}
/// "WEBSTER"
fn is_loud(word: &str) -> bool {
    word.chars().count() > 1 && word.contains(char::is_uppercase) && !word.contains(char::is_lowercase)
}
/// Whether a word is written as those of a language are: "Fraktion" is none of Armenian.
pub(super) fn fits(lang: &str, word: &str) -> bool {
    (lang::writing(lang) == lang::writing("la")) == (rel::writing(word) == rel::writing("a"))
}
/// What a dictionary has for a word, however others write it.
fn same_as(live: &Live, ways: &[(String, usize)]) -> Vec<(u32, Entry)> {
    let folds: BTreeSet<String> = ways.iter().map(|w| fold(&w.0)).collect();
    folds.iter().filter_map(|w| live.words().some(w, SAME).ok()).flatten().collect()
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
    /// The languages that the dictionaries have so many words of that they should have any that is looked for.
    fn rich(&self, notes: &steps::Notes) -> BTreeSet<String> {
        let active = self.active();
        let of: HashMap<&str, &(Info, Arc<Live>)> = active.iter().map(|d| (&d.0.id[..], d)).collect();
        let size = |lang: &str, (info, live): &(Info, Arc<Live>)| self.whole_of(info).map_or(live.words().count as usize, |w| w.size(lang));
        notes.sum(|lang, id| of.get(id).map_or(0, |d| size(lang, d)), RICH)
    }
    /// What the articles of the word name as words of other languages.
    fn named_abroad(&self, notes: &steps::Notes, rich: &BTreeSet<String>, asked: &[&Asked], lang: &str, word: &str, x: &str, all: &mut All) {
        let table = Letters::own();
        let texts = each(asked.to_vec(), |a: &Asked| {
            let near = Near::new(&a.live, a.open.as_deref(), fold(word));
            let mut out: Vec<Token> = Vec::new();
            for (n, text) in near.own(word).map(|o| o.html).unwrap_or_default().iter().map(|h| plain(h)).enumerate() {
                let mut before: Vec<Before> = Vec::new();
                let at = |w: &str| w.as_ptr() as usize - text.as_ptr() as usize;
                for (i, w) in words(&text).take(TOKENS).enumerate() {
                    if let Some(last) = before.last_mut() {
                        last.1 = &text[at(last.0) + last.0.len()..at(w)];
                    }
                    // "fa[eth]ir" is no word, neither are "1913" and "WEBSTER".
                    let cut = text[at(w) + w.len()..].starts_with(['[', '?', '=']) || text[..at(w)].ends_with(']');
                    let names = if cut || w.contains(char::is_numeric) || is_loud(w) || lang::in_text(&[w]).is_some() { vec![] } else { languages(&before) };
                    if !names.is_empty() {
                        let key = letters("", w);
                        let marks = before.iter().rev().take_while(|b| b.0.contains(char::is_numeric)).chain(before.iter().rfind(|b| !b.0.contains(char::is_numeric)));
                        let label = marks.into_iter().any(|b| b.1.contains(|c: char| !matches!(c, '.' | ',') && !c.is_whitespace()));
                        out.extend(table.odds(x, &key).map(|odds| Token { key, way: w.to_string(), odds, names, label, at: (n, i) }));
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
        // Which of them a dictionary has, and as words of which languages if it is one of all.
        let has = each(self.active(), |(info, live)| {
            let whole = self.whole_of(&info);
            let of = |k: &String| {
                let found = live.words().some(k, if whole.is_some() { SAME } else { 1 }).ok().filter(|e| !e.is_empty())?;
                Some(whole.as_ref().map(|w| found.iter().flat_map(|e| w.of(e.0)).map(String::from).collect::<Vec<_>>()))
            };
            (info.id.clone(), keys.iter().map(of).collect::<Vec<Option<Option<Vec<String>>>>>())
        });
        // How usual one of them is in the dictionaries of a language, and in those of the article's own.
        let share = |i: usize, of: &str| {
            let is = |h: &Option<Vec<String>>| h.as_ref().is_none_or(|langs| langs.iter().any(|l| l == of));
            let ids: Vec<&str> = has.iter().filter(|h| h.1[i].as_ref().is_some_and(is)).map(|h| &h.0[..]).collect();
            notes.share(of, &ids)
        };
        let home = |i: usize, a: &Asked| share(i, lang).max(share(i, &a.to));
        // "Italienische Musik" is no word of Italian, but "Italian: Musik" would be, as would be "musik", and "Dutch hand, Old Norse hond" tells of the origin of "hand".
        let capital = |w: &str| w.starts_with(char::is_uppercase);
        let differs = |way: &str| way.to_lowercase() != word.to_lowercase() || capital(word) && !capital(way);
        let akin = |a: &Asked, t: &Token| tokens.iter().enumerate().any(|(i, (_, by))| by.iter().any(|(b, o)| b.id == a.id && t.beside(o, lang)) && home(i, a) < USUAL);
        let another = |a: &Asked, t: &Token| t.label || differs(&t.way) || akin(a, t);
        let mut found: BTreeMap<&str, Vec<(&str, &'static str, &Token)>> = BTreeMap::new();
        for (i, (y, by)) in tokens.iter().enumerate() {
            for (a, t) in by {
                let home = home(i, a);
                for name in &t.names {
                    let of: Vec<&str> = match name {
                        // Nobody has a dictionary of Gothic, but the book knows what is Gothic.
                        Name::Whole(l) if !rich.contains(*l) && (home < USUAL || y == x && fits(l, &t.way) && another(a, t)) => vec![*l],
                        Name::Whole(l) => Some(*l).filter(|l| if y == x { share(i, l) > home / 2.0 } else { share(i, l) > home && home < COMMON }).into_iter().collect(),
                        // "D." is Dutch before a word that German dictionaries hardly have. "Prov. et fig., qui" is no word of Provençal.
                        Name::Short { all, letter } => {
                            let least = all.iter().map(|l| share(i, l) / 2.0).fold(2.0 * home, f32::max);
                            all.iter().copied().filter(|l| share(i, l) > least && (!letter || t.odds >= 0.0)).collect()
                        }
                    };
                    found.entry(&a.id).or_default().extend(of.into_iter().filter(|l| *l != lang).map(|to| (&y[..], to, t)));
                }
            }
        }
        for (id, words) in found {
            // What an article tells of the origin of its word is mostly alike. A list of translations by languages is not.
            let mut each_once: Vec<_> = words.iter().map(|w| (w.1, w.0, w.2.odds)).collect();
            each_once.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
            each_once.dedup_by(|a, b| (a.0, a.1) == (b.0, b.1));
            let speaks: f32 = each_once.iter().map(|w| ORIGINS[(w.2 >= 0.0) as usize + (w.2 >= ALIKE) as usize]).sum();
            let translates = speaks < 0.0;
            for (y, to, t) in words.into_iter().filter(|w| w.2.odds >= if translates || !rich.contains(w.1) { 0.0 } else { ALIKE }) {
                let f = all.entry((to.to_string(), y.to_string())).or_default();
                if translates { &mut f.said } else { &mut f.named }.insert(id.to_string());
                f.told = true;
                f.add(&t.way, t.odds);
            }
        }
    }
    /// Of the words of each language those that are likely, first those that more have: "Haus" before "Hausmusik". Where the dictionaries
    /// are `rich` in words of the language they have to have the word too, and not far less often than those of `lang`: how it is spoken is no
    /// word, and "Züge" is none of English. Where they have too few words for that, the word itself and its forms have to be called theirs by
    /// somebody. What they have as a form of another word gives way to that, unless the letters have something
    /// against it: "huis" for "huizen". With each whether any dictionary has it.
    fn best_abroad(&self, notes: &steps::Notes, rich: &BTreeSet<String>, lang: &str, word: &str, x: &str, all: All) -> Vec<(String, Found, bool)> {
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
        let dicts = self.active();
        let has = each(dicts.iter().collect(), |(info, live): &(Info, Arc<Live>)| {
            let own = notes.has(lang, &info.id);
            best.iter().map(|((to, y), f)| {
                let theirs = notes.has(to, &info.id);
                if !own && !theirs && rich.contains(to) {
                    return ([false; 3], vec![]);
                }
                let found = same_as(live, &f.ways);
                // A dictionary of all languages has "Abhörens" too, but not as a word of Latin.
                let whole = self.whole_of(info).filter(|_| !found.is_empty());
                let of = |is: bool, lang: &str| found.iter().filter(|e| is && whole.as_ref().is_none_or(|w| w.has(e.0, lang))).map(|e| &e.1.word).collect::<BTreeSet<_>>();
                let (theirs, own) = (of(theirs, to), of(own, lang));
                ([!found.is_empty(), !theirs.is_empty(), !own.is_empty()], theirs.into_iter().filter(|w| letters(to, w) == *y).cloned().collect())
            }).collect::<Vec<([bool; 3], Vec<String>)>>()
        });
        // In an article on "house" the words "plural houses" stand beside the translation.
        let web = self.web_of(lang);
        let main = |w: &str| web.as_ref().and_then(|web| web.number(&key(lang, w)));
        let itself = |y: &str, f: &Found| y == x || main(&f.written()).is_some_and(|m| main(word) == Some(m));
        let mut kept: Vec<(String, Found, bool)> = Vec::new();
        let mut by: Vec<Vec<usize>> = Vec::new();
        for (i, ((to, y), mut f)) in best.into_iter().enumerate() {
            let [any, theirs, own] = std::array::from_fn(|k| has.iter().filter(|h| h[i].0[k]).count());
            let [there, here] = [(theirs, &to[..]), (own, lang)].map(|(n, l)| n as f32 / notes.many(l).max(1) as f32);
            let is = match theirs {
                0 if rich.contains(&to) => false,
                0 if itself(&y, &f) => f.told,
                // "Water" between Arabic words.
                0 => here < if fits(&to, &f.written()) { OWN } else { f32::MIN_POSITIVE },
                _ => here < FOREIGN * there,
            };
            if is && kept.iter().filter(|o| o.0 == to).count() < EACH {
                // "Nacht", though most who speak of it write "nacht".
                let mut ways: BTreeMap<&String, usize> = BTreeMap::new();
                has.iter().flat_map(|h| &h[i].1).for_each(|w| *ways.entry(w).or_default() += 1);
                if !ways.is_empty() {
                    f.ways = ways.into_iter().map(|(w, n)| (w.clone(), n)).collect();
                }
                by.push((0..has.len()).filter(|d| has[*d][i].0[1]).take(ASKED).collect());
                kept.push((to, f, any > 0));
            }
        }
        let mains = self.mains_abroad(&dicts, &kept, &by);
        let mut out: Vec<(String, Found, bool)> = Vec::new();
        for ((to, mut f, open), main) in kept.into_iter().zip(mains) {
            let main = main.and_then(|m| Some((Letters::own().odds(x, &letters(&to, &m))?, m)));
            if let Some((odds, main)) = main.filter(|m| m.0 >= LESS * f.odds) {
                (f.ways, f.odds) = (vec![(main, 1)], odds);
            }
            match out.iter_mut().find(|o| o.0 == to && o.1.written() == f.written()) {
                Some(o) => {
                    o.1.said.extend(f.said);
                    o.1.named.extend(f.named);
                }
                None => out.push((to, f, open)),
            }
        }
        out
    }
    /// What words of other languages are forms of. `by`: the dictionaries that are asked for each. Nothing if most of them have it as a word of its
    /// own.
    fn mains_abroad(&self, dicts: &[(Info, Arc<Live>)], words: &[(String, Found, bool)], by: &[Vec<usize>]) -> Vec<Option<String>> {
        let mut asked: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        by.iter().enumerate().for_each(|(i, of)| of.iter().for_each(|d| asked.entry(*d).or_default().push(i)));
        let told = each(asked.into_iter().collect(), |(d, all): (usize, Vec<usize>)| {
            let (info, live) = &dicts[d];
            let (open, whole) = (self.open_related(info, live), self.whole_of(info));
            let mains = |i: usize| -> BTreeSet<String> {
                let Some(open) = &open else { return BTreeSet::new() };
                let mut found = same_as(live, &words[i].1.ways);
                found.retain(|e| whole.as_ref().is_none_or(|w| w.has(e.0, &words[i].0)));
                if found.iter().any(|e| open.roots.mains.has(e.0)) {
                    return BTreeSet::new();
                }
                found.iter().filter_map(|e| Near::new(live, Some(open), fold(&e.1.word)).own(&e.1.word).ok()).flat_map(|own| own.of).collect()
            };
            all.into_iter().map(|i| (i, mains(i))).collect::<Vec<_>>()
        });
        let mut found: Vec<Vec<BTreeSet<String>>> = vec![Vec::new(); words.len()];
        told.into_iter().flatten().filter(|t| !t.1.is_empty()).for_each(|(i, mains)| found[i].push(mains));
        found.into_iter().zip(by).map(|(all, by)| {
            let mut many: BTreeMap<&String, usize> = BTreeMap::new();
            all.iter().flatten().for_each(|w| *many.entry(w).or_default() += 1);
            many.into_iter().filter(|_| 2 * all.len() > by.len()).max_by_key(|m| m.1).map(|m| m.0.clone())
        }).collect()
    }
    /// The relatives of a word of a language in others, up to [`EACH`] of each, and whether any dictionary has them.
    fn far(&self, notes: &steps::Notes, rich: &BTreeSet<String>, asked: &[Asked], lang: &str, word: &str) -> Vec<(String, Found, bool)> {
        let (own, x) = (asked.iter().filter(|a| notes.has(lang, &a.id)).collect::<Vec<_>>(), letters(lang, word));
        let mut all = All::new();
        self.said_abroad(&own, lang, word, &x, &mut all);
        self.named_abroad(notes, rich, &own, lang, word, &x, &mut all);
        self.best_abroad(notes, rich, lang, word, &x, all)
    }
    /// `of`: the dictionaries that have a word, as [`Engine::related_all`] gets them. For each language of the word those of other languages
    /// that are most likely of its origin, with how likely each is, and the dictionaries that translate the one by the other or name it.
    pub(in crate::engine) fn related_abroad(&self, of: &Value, among: &HashSet<String>) -> Result<Value> {
        let asked: Vec<Asked> = self.asked(of).into_iter().map(|a| a.0).collect();
        let Some(word) = asked.first().and_then(|a| a.shown.clone()) else { return Ok(json!([])) };
        let notes = self.notes();
        let mut langs: Vec<String> = self.languages_of(&notes, &asked, among, &word, None).into_iter().map(|l| l.0).collect();
        if langs.is_empty() {
            // Few dictionaries, or a rare word.
            langs.extend(notes.main(&asked.iter().map(|a| &a.id[..]).collect::<Vec<_>>()).map(String::from));
        }
        let (mut out, rich) = (Vec::new(), self.rich(&notes));
        for lang in langs {
            let mut words: Vec<Shown> = Vec::new();
            for (to, f, open) in self.far(&notes, &rich, &asked, &lang, &word) {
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
    /// What became of two words of a language in others, see [`crate::related::elsewhere`]: for each one that has relatives of both, the two that say the
    /// most, and whether they are akin there. "Homem" and "ombro" for "hombre" and "hombro".
    pub(in crate::engine) fn related_beside(&self, of: &Value, with: &Value, lang: &str) -> Result<Value> {
        let [one, other] = [of, with].map(|of| self.asked(of).into_iter().map(|a| a.0).collect::<Vec<_>>());
        let [Some(x), Some(y)] = [&one, &other].map(|all| all.first().and_then(|a| a.shown.clone())) else { return Ok(json!([])) };
        let notes = self.notes();
        let (rich, table) = (self.rich(&notes), Letters::own());
        let [a, b] = [letters(lang, &x), letters(lang, &y)];
        let from = asked_from(&a, &b);
        let [one, other] = [(&one, &x, &a, from[0]), (&other, &y, &b, from[1])].map(|(asked, word, own, from)| {
            let mut all = self.far(&notes, &rich, asked, lang, word);
            let reach = |to: &str, f: &Found| Some(table.reach(&table.word(own)?, &table.word(&letters(to, &f.written()))?));
            all.retain(|(to, f, _)| from == 0 || reach(to, f).is_some_and(|r| r.round() as usize >= from));
            all
        });
        let mut out: Vec<(f32, Value)> = Vec::new();
        for to in one.iter().map(|w| &w.0).collect::<BTreeSet<_>>() {
            let Some(web) = self.web_of(to) else { continue };
            // How akin they are there, and how sure it is that they are relatives of the two at all.
            let mut best: Option<(f32, f32, String, String)> = None;
            for (f, g) in one.iter().filter(|w| w.0 == *to).flat_map(|f| other.iter().filter(|w| w.0 == *to).map(move |g| (&f.1, &g.1))) {
                let (a, b) = (f.written(), g.written());
                let Some((m, n)) = web.number(&key(to, &a)).zip(web.number(&key(to, &b))) else { continue };
                let Some((kin, theirs)) = web.kin(m).zip(web.kin(n)) else { continue };
                let akin = if m == n { 1.0 } else { kin.iter().find(|k| k.0 == n).map_or(0.0, |k| k.1) };
                // That a word of one dictionary has no relatives at all only tells that little is known of it.
                let known = |w: u32, kin: &[(u32, f32)]| !kin.is_empty() || web.books(w).is_some_and(|n| n >= KNOWN);
                if akin < AKIN && (akin >= APART || !known(m, &kin) || !known(n, &theirs)) {
                    continue;
                }
                let sure = f.likely() * g.likely();
                let akin = if akin < AKIN { 0.0 } else { akin };
                if best.as_ref().is_none_or(|b| (akin, sure) > (b.0, b.1)) {
                    best = Some((akin, sure, a, b));
                }
            }
            out.extend(best.map(|(akin, sure, a, b)| (sure, json!({ "lang": to, "one": a, "other": b, "akin": akin > 0.0 }))));
        }
        out.sort_by(|a, b| b.0.total_cmp(&a.0));
        Ok(out.into_iter().map(|o| o.1).take(BESIDE).collect())
    }
}
