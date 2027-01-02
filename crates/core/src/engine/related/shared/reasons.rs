//! Why a word stands in the common list of another one, for a reader who wants to judge alone: what both are called in other languages,
//! which articles name the one beside the other, which other roots change in the same way, and where both come from. Nothing of it is kept
//! anywhere. The articles and the webs tell it when somebody asks.

use super::*;
use super::answer::{self, written};
use crate::{crew::each, related::{laws::Like, origins::Stated}};
use std::collections::BTreeMap;

/// Words that are asked about at once.
const WORDS: usize = 60;
/// So many dictionaries of each language are read for a word of the list, and so many of their texts are compared.
const BOOKS: usize = 3;
const TEXTS: usize = 12;
/// Languages that are told, and other roots.
const SHOWN: usize = 3;
/// From here on two texts are akin, and so much says one that stands for both words.
const AKIN: f32 = 0.6;
const SAME: f32 = 0.9;
/// A phrase of more words is no name for a thing, and each further word of a shorter one makes it say less if it has so many letters.
const PHRASE: usize = 3;
const FURTHER: f32 = 0.8;
const LONG: usize = 4;
/// A translation so far down in an article says half as much as the first one.
const DOWN: f32 = 8.0;
/// From here on a word of an article is one of its origin, and so much is enough where the other word has it too.
const ORIGIN: f32 = 0.45;
const COMMON: f32 = 0.2;

/// A text that stands for a word: folded, as it is written, how many dictionaries have it, and how far down at most. For those of the
/// word that the list belongs to also their [`core`] and its relatives in the web of the language.
struct Stands {
    key: String,
    shown: String,
    many: usize,
    place: usize,
    core: Option<(String, f32)>,
    kin: HashMap<u32, f32>,
}
/// What a dictionary has for the word that the list belongs to.
struct Book<'a> {
    asked: &'a Asked,
    to: &'a str,
    /// Its own entries, and those whose articles name it.
    entries: Vec<u32>,
    named: HashSet<u32>,
}
/// All texts of a word in one language.
type Texts = Vec<Stands>;
/// The same for the word of the list, and the web of the language.
struct Known {
    texts: Texts,
    web: Option<Arc<Web>>,
}
/// A dictionary that states origins, and that of the word that the list belongs to. `doubted`: where it names words for other reasons, "hom. foi, fois".
struct Origin<'a> {
    asked: &'a Asked,
    stated: Stated,
    doubted: &'a [u8],
    own: Vec<(String, f32)>,
}
/// Two texts of a language that speak for two words.
struct Said {
    much: f32,
    lang: String,
    texts: [String; 2],
}

/// How a web has the word that says the most in a text, "fly" in "to fly", and how much it says there.
fn core(key: &str) -> Option<(String, f32)> {
    let words = || key.split(' ').filter(|w| !w.is_empty());
    let word = words().max_by_key(|w| w.chars().count()).filter(|_| words().count() <= PHRASE)?;
    let further = words().filter(|w| *w != word && w.chars().count() >= LONG).count();
    Some((String::from_utf16_lossy(&net::letters(word)?), FURTHER.powi(further as i32)))
}
fn add(all: &mut Texts, new: Vec<rel::Meaning>) {
    for (place, m) in new.into_iter().enumerate() {
        match all.iter_mut().find(|t| t.key == m.key) {
            Some(t) => (t.many, t.place) = (t.many + 1, t.place.min(place)),
            None => all.push(Stands { key: m.key, shown: m.text, many: 1, place, core: None, kin: HashMap::new() }),
        }
    }
}
/// Those that most dictionaries have come first, and those further up.
fn first(mut all: Texts) -> Texts {
    all.sort_by_key(|t| (std::cmp::Reverse(t.many), t.place));
    all.truncate(TEXTS);
    all
}

impl Asked {
    /// The translations that the articles of a word give, each once. `rare`: without those that too many others have.
    fn says(&self, word: &str, rare: bool) -> Option<Vec<rel::Meaning>> {
        let mut all = self.gives(word)?;
        let near = Near::new(&self.live, self.open.as_deref(), fold(word));
        all.retain(|m| !m.weak && (!rare || !near.usual(&m.key).unwrap_or(false)));
        Some(all)
    }
    /// All that may be one, also what stands beside longer texts.
    pub(super) fn gives(&self, word: &str) -> Option<Vec<rel::Meaning>> {
        let open = self.open.as_deref().filter(|o| !o.roots.habits.own)?;
        let near = Near::new(&self.live, Some(open), fold(word));
        let mut own = near.own(word).ok()?;
        if let ([], [main]) = (&own.html[..], &own.of[..]) {
            own = near.own(&main.clone()).ok()?;
        }
        let mut all: Vec<rel::Meaning> = Vec::new();
        for m in own.html.iter().take(ARTICLES).flat_map(|html| near.read(html, word).meanings(&near.key, &open.roots)) {
            match all.iter_mut().find(|a| a.key == m.key) {
                Some(a) => a.weak &= m.weak,
                None if m.key != near.key => all.push(m),
                None => {}
            }
        }
        Some(all)
    }
    /// How the articles of a word write these words of its origin.
    fn writes_origin(&self, word: &str, origin: &[String]) -> Vec<String> {
        let near = Near::new(&self.live, self.open.as_deref(), fold(word));
        let text: String = near.own(word).map(|o| o.html.iter().map(|h| crate::text::plain(h) + "\n").collect()).unwrap_or_default();
        Stated::written(&text, origin)
    }
    /// The entries of a word, and those whose articles name it.
    fn entries(&self, word: &str) -> (Vec<u32>, Vec<u32>) {
        let near = Near::new(&self.live, self.open.as_deref(), fold(word));
        let entries = near.entries_of(&near.key).unwrap_or_default().into_iter().map(|e| e.0).collect();
        (entries, near.named(&near.key, |_| true).unwrap_or_default().into_iter().map(|e| e.0).collect())
    }
}

/// Where two words come from as one dictionary states it: words that both articles have, or else some of each that are no words of the
/// dictionary itself. Rather one with the former. `form`: whether something is a form of a word of the language, as in quotations.
fn from(all: &[Origin], form: impl Fn(&str) -> bool, lang: &str, word: &str, other: &str) -> Value {
    let key = net::plain_text(&answer::key(lang, other));
    let mut best: Option<(f32, &Origin, [Vec<String>; 3])> = None;
    for o in all {
        let theirs = o.stated.of(&key, o.doubted);
        let is_head = |w: &str| o.asked.live.words().some(w, 1).is_ok_and(|e| !e.is_empty());
        let both = |a: &(String, f32)| theirs.iter().find(|b| b.0 == a.0).map(|b| (a.0.clone(), (a.1 * b.1).sqrt())).filter(|b| b.1 >= COMMON);
        // One of its own words may be there for what it means.
        let mut same: Vec<(String, f32)> = o.own.iter().filter_map(both).filter(|w| !form(&w.0) && (w.1 >= ORIGIN || !is_head(&w.0))).collect();
        same.sort_by(|a, b| b.1.total_cmp(&a.1));
        let foreign = |of: &[(String, f32)]| of.iter().filter(|w| w.1 >= ORIGIN && !is_head(&w.0) && !form(&w.0)).take(SHOWN).map(|w| w.0.clone()).collect::<Vec<_>>();
        let [a, b] = if same.is_empty() { [&o.own, &theirs].map(|w| foreign(w)) } else { Default::default() };
        let much = match same.first() {
            Some(first) => 1.0 + first.1,
            None if a.is_empty() || b.is_empty() => continue,
            None => o.own[0].1.min(theirs[0].1),
        };
        if best.as_ref().is_none_or(|b| much > b.0) {
            best = Some((much, o, [same.into_iter().take(SHOWN).map(|w| w.0).collect(), a, b]));
        }
    }
    let Some((_, o, [same, a, b])) = best else { return Value::Null };
    // "Fātum" rather than the goddesses that the article tells of too.
    let written = |of: &str, words: &[String]| {
        let mut all = if words.is_empty() { vec![] } else { o.asked.writes_origin(of, words) };
        let small = |w: &String| !w.starts_with(char::is_uppercase);
        if all.iter().any(small) {
            all.retain(small);
        }
        all
    };
    json!({ "in": o.asked.id, "same": written(word, &same), "one": written(word, &a), "other": written(other, &b) })
}

impl Engine {
    /// Dictionaries that have a word, as the interface names them.
    pub(super) fn asked(&self, of: &Value) -> Vec<(Asked, Info)> {
        let of: Vec<_> = of.as_array().into_iter().flatten().filter_map(|d| Some((self.live(d["id"].as_str()?).ok()?, d["word"].as_str()?))).collect();
        each(of, |((info, live), word)| {
            let open = self.open_related(&info, &live);
            let (id, from, to) = (info.id.clone(), info.meta.from.clone(), info.meta.to.clone());
            (Asked { id, from, to, keys: [fold(word), fold(word)], shown: Some(word.to_string()), live, open, groups: vec![] }, info)
        })
    }
    /// `of`: the dictionaries as [`Engine::related_all`] gets them, `words`: some of the list that it gave. For each of them what is known.
    /// `meaning`: they are there for what they mean, so only one name for both says something.
    pub(in crate::engine) fn related_why(&self, of: &Value, among: &HashSet<String>, words: &Value, meaning: bool) -> Result<Value> {
        let words: Vec<&str> = words.as_array().into_iter().flatten().filter_map(Value::as_str).take(WORDS).collect();
        let (asked, stated): (Vec<Asked>, Vec<Option<Stated>>) = self.asked(of).into_iter().map(|(a, info)| (a, self.stated(&info).filter(|s| !meaning && !s.lists_forms()))).unzip();
        let Some(word) = asked.first().and_then(|a| a.shown.clone()) else { return Ok(json!({})) };

        // What is said of the word itself.
        let own = each(asked.iter().collect(), |a| {
            let word = a.shown.as_deref().unwrap_or_default();
            let (entries, named) = a.entries(word);
            (Book { asked: a, to: &a.to, entries, named: named.into_iter().collect() }, a.says(word, true).unwrap_or_default())
        });
        let mut said: BTreeMap<&str, Texts> = BTreeMap::new();
        let mut books = Vec::new();
        for (book, new) in own {
            add(said.entry(book.to).or_default(), new);
            books.push(book);
        }
        let mut known: Vec<(&str, Known)> = said.into_iter().filter(|s| !s.1.is_empty()).map(|(lang, texts)| {
            let mut texts = first(texts);
            let web = self.web_of(lang);
            for t in &mut texts {
                t.core = core(&net::headword(lang, &t.shown, &t.key));
                let kin = web.as_ref().filter(|_| !meaning).zip(t.core.as_ref()).and_then(|(w, c)| w.kin(w.number(&c.0)?));
                t.kin = kin.into_iter().flatten().filter(|k| k.1 >= AKIN).collect();
            }
            (lang, Known { texts, web })
        }).collect();
        // Languages that say the most come first, and the rest is not asked where they are enough.
        known.sort_by_key(|(_, k)| std::cmp::Reverse((k.web.is_some(), k.texts.iter().map(|t| t.many).sum::<usize>())));

        let notes = self.notes();
        let langs = self.tongues_of(&notes, &asked, among).langs;
        // And how likely each of them is there.
        let webs: Vec<(&str, String, Arc<Web>, HashMap<String, f32>, HashMap<String, bool>)> = langs.iter().take(answer::LANGUAGES).filter_map(|l| {
            let (web, x, said) = (self.web_of(l.0)?, answer::key(l.0, &word), self.said_of(l.0));
            let mut near = web.near(&x, None, &Trees::own()[1], None, 0.0).unwrap_or_default();
            verdicts::heed(&said, &web, &x, &mut near);
            let said = verdicts::others(&said, &web, &x).into_iter().collect();
            Some((l.0, x, web, near.into_iter().map(|n| (n.word, n.likely)).collect(), said))
        }).collect();
        let of = langs.first().map_or("", |l| l.0);
        let origins: Vec<Origin> = asked.iter().zip(stated).filter_map(|(asked, stated)| {
            let stated = stated?;
            let doubted = notes.doubted(of, &asked.id);
            let own = stated.of(&net::plain_text(&answer::key(of, &word)), doubted);
            own.iter().any(|w| w.1 >= COMMON).then_some(Origin { asked, stated, doubted, own })
        }).collect();
        let there: Vec<&Asked> = asked.iter().filter(|a| a.open.is_some()).collect();
        let shown = |w: &str| written(&there, w, &[], false);
        let form = |w: &str| webs.first().is_some_and(|l| l.2.is_form(w));
        let all = each(words, |other| {
            let mut named: Vec<&str> = Vec::new();
            // The dictionaries of each language that have the word.
            let mut texts: BTreeMap<&str, Vec<&Asked>> = BTreeMap::new();
            for b in &books {
                let Some(open) = b.asked.open.as_deref() else { continue };
                if !open.roots.filter.maybe(&fold(other)) {
                    continue;
                }
                let (entries, names) = b.asked.entries(other);
                if entries.iter().any(|e| b.named.contains(e)) || names.iter().any(|e| b.entries.contains(e)) {
                    named.push(&b.asked.id);
                }
                if !entries.is_empty() {
                    texts.entry(b.to).or_default().push(b.asked);
                }
            }
            let mut said: Vec<Said> = Vec::new();
            for (lang, one) in &known {
                if said.iter().filter(|s| s.much >= SAME).count() >= SHOWN {
                    break;
                }
                let mut two = Texts::new();
                texts.get(&lang[..]).into_iter().flatten().filter_map(|b| b.says(other, false).filter(|n| !n.is_empty())).take(BOOKS).for_each(|new| add(&mut two, new));
                let two = first(two);
                let speak = |much: f32, x: &Stands, y: &Stands| {
                    let down = 1.0 + (x.place + y.place) as f32 / 2.0 / DOWN;
                    Said { much: much * (1.0 + (x.many.min(y.many) as f32).ln()) / down, lang: lang.to_string(), texts: [&x.shown, &y.shown].map(String::clone) }
                };
                let mut best: Vec<Said> = Vec::new();
                for y in &two {
                    let of = core(&net::headword(lang, &y.shown, &y.key));
                    let number = one.web.as_ref().zip(of.as_ref()).and_then(|(w, c)| w.number(&c.0));
                    for x in &one.texts {
                        // One name for both, or the same word in two of them.
                        let much = if x.key == y.key { 1.0 } else if meaning { 0.0 } else { x.core.as_ref().zip(of.as_ref()).filter(|(a, b)| a.0 == b.0).map_or(0.0, |(a, b)| a.1 * b.1) };
                        let akin = number.and_then(|n| x.kin.get(&n)).map_or(0.0, |p| p * x.core.as_ref().map_or(0.0, |c| c.1) * of.as_ref().map_or(0.0, |c| c.1));
                        let much = akin.max(SAME * much);
                        if much > 0.0 {
                            best.push(speak(much, x, y));
                        }
                    }
                }
                said.extend(best.into_iter().max_by(|a, b| a.much.total_cmp(&b.much)));
            }
            said.sort_by(|a, b| b.much.total_cmp(&a.much));
            said.truncate(SHOWN);

            let (mut like, mut by, mut likely, mut own) = (Vec::new(), None, None, None);
            // A language that both are words of, rather one where they are akin.
            let both = webs.iter().filter_map(|(lang, x, web, near, said)| {
                let y = answer::key(lang, other);
                let two = web.number(&y)?;
                let other = web.word(two)?;
                Some((near.get(&other).copied(), web.number(x)?, two, web, x, y, said.get(&other).copied()))
            });
            if let Some((near, one, two, web, x, y, judged)) = both.rev().max_by(|a, b| a.0.is_some().cmp(&b.0.is_some())) {
                (like, likely, own) = (web.like(x, &y), near, judged);
                // A word that has nothing to do with the other one by itself, or nobody knows what.
                if said.is_empty() && named.is_empty() && like.is_empty() || web.kin(one).is_some_and(|k| !k.iter().any(|k| k.0 == two)) {
                    by = web.between(one, two).and_then(|w| shown(&w)).filter(|w| w != other);
                }
            }
            let like: Vec<Value> = like.into_iter().filter_map(|Like { turn, pairs, many }| {
                let pairs: Vec<[String; 2]> = pairs.into_iter().filter_map(|[a, b]| Some([shown(&a)?, shown(&b)?])).take(SHOWN).collect();
                (!pairs.is_empty()).then(|| json!({ "turn": turn, "pairs": pairs, "many": many }))
            }).collect();
            let said: Vec<Value> = said.into_iter().map(|s| json!([s.lang, s.texts[0], s.texts[1]])).collect();
            (other.to_string(), json!({ "likely": likely, "own": own, "said": said, "named": named, "like": like, "by": by, "from": from(&origins, form, of, &word, other) }))
        });
        Ok(Value::Object(all.into_iter().collect()))
    }
}
