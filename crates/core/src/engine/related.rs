//! Words that belong together with a word: what its article and other articles say of
//! them, words of one root, phrases. All of it in one dictionary, where every word shown
//! has an article.
//!
//! What the article itself says is there at once. The rest needs two files, made in steps
//! while somebody looks: `kin` from the list of headwords, `ties` from all articles.

use super::*;
use crate::related::{
    self as rel,
    family::{self, letters, Headwords, Learner, Words},
    roots::{self, Filter, Habits, Roots},
    ties::{self, Space},
    Facts, Kind, Manner, Pos,
};
use std::{cell::RefCell, rc::Rc};

/// Headwords, and bytes of articles, that one call goes through.
const LIST: u32 = 100_000;
const STEP: usize = 1 << 20;
/// Entries that a file of ties can tell apart.
const MOST: u32 = 1 << 24;

/// A translation that more words have says little about any of them.
const COMMON: usize = 120;
/// Notes from this one on tell of definitions of one word: what part of speech the word
/// explained is, and what is around the definition. Kinds of relations are below.
const NEAR: u8 = 12;
/// The note of an article that only leads to another one.
const FORM: u8 = 31;

/// Longest article that is read, in bytes: some encyclopedias have books in them.
const LONG: usize = 400_000;

#[derive(Default)]
pub(super) struct State {
    /// Work that is under way, the one asked for last at the end. Two at most: each takes
    /// some memory, but going to another dictionary and back should not begin it anew.
    jobs: Mutex<Vec<Job>>,
    /// The dictionary that was asked last.
    open: Mutex<Option<(String, Arc<Open>)>>,
}

struct Open {
    roots: Roots,
    ties: Option<Vec<ties::Part>>,
}

struct Job {
    id: String,
    stage: Stage,
}
enum Stage {
    List { at: u32, words: Words, filter: Filter, cards: Vec<u64> },
    Learn { learner: Box<Learner>, filter: Filter, cards: Vec<u64> },
    /// Places of articles with the entries that lead there, in the order of the file.
    Read { docs: Vec<((u64, u64), u32)>, at: usize, part: ties::Builder, parts: usize },
}

impl Engine {
    fn open_related(&self, info: &Info, live: &Live) -> Option<Arc<Open>> {
        let name = Self::cache_name(info, "kin");
        let mut open = self.related.open.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, kept)) = open.as_ref().filter(|o| o.0 == name) {
            return Some(kept.clone());
        }
        let roots = Roots::open(self.store.get(&name)?).ok().filter(|r| r.entries == live.words.count)?;
        let parts = || -> Option<Vec<ties::Part>> {
            let n: usize = String::from_utf8(io::read_all(&*self.store.get(&Self::cache_name(info, "ties"))?).ok()?).ok()?.parse().ok()?;
            (0..n).map(|i| ties::Part::open(self.store.get(&Self::cache_name(info, &format!("ties{i}")))?).ok()).collect()
        };
        let made = Arc::new(Open { roots, ties: parts() });
        *open = Some((name, made.clone()));
        Some(made)
    }

    /// Forgets everything about a dictionary that changes or goes away.
    pub(super) fn drop_related(&self, info: &Info) {
        self.related.jobs.lock().unwrap_or_else(|e| e.into_inner()).retain(|j| j.id != info.id);
        self.remove_related(info);
    }

    fn remove_related(&self, info: &Info) {
        *self.related.open.lock().unwrap_or_else(|e| e.into_inner()) = None;
        ["kin", "ties"].iter().for_each(|k| self.store.remove(&Self::cache_name(info, k)));
        for name in (0..).map(|i| Self::cache_name(info, &format!("ties{i}"))) {
            if self.store.get(&name).is_none() {
                break;
            }
            self.store.remove(&name);
        }
    }

    /// Goes on with the files of a dictionary: first the one that needs only its headwords,
    /// then the one that needs its articles. Answers how much of the stage is done.
    pub(super) fn relate(&self, id: &str) -> Result<Value> {
        let mut jobs = self.related.jobs.lock().unwrap_or_else(|e| e.into_inner());
        let (info, live) = self.live(id)?;
        if live.words.count >= MOST {
            return Ok(json!({ "stage": "ready", "done": 1 }));
        }
        let mut j = match jobs.iter().position(|j| j.id == id) {
            Some(i) => jobs.remove(i),
            None => {
                let open = self.open_related(&info, &live);
                let stage = match open.as_ref() {
                    Some(o) if o.ties.is_some() => return Ok(json!({ "stage": "ready", "done": 1 })),
                    Some(_) => Self::reading(&live)?,
                    None => {
                        self.remove_related(&info);
                        Stage::List { at: 0, words: Words::default(), filter: Filter::new(live.words.count as usize), cards: vec![] }
                    }
                };
                if jobs.len() > 1 {
                    jobs.remove(0);
                }
                Job { id: id.into(), stage }
            }
        };
        let answer = self.step(&info, &live, &mut j)?;
        if answer.0 != "ready" {
            jobs.push(j);
        }
        Ok(json!({ "stage": answer.0, "done": answer.1 }))
    }

    /// One step of the work: its stage, and how much of the stage is done.
    fn step(&self, info: &Info, live: &Live, j: &mut Job) -> Result<(&'static str, f64)> {
        Ok(match &mut j.stage {
            Stage::List { at, words, filter, cards } => {
                let end = *at + LIST;
                live.words.walk(*at, |n, e| {
                    if n == end {
                        return false;
                    }
                    filter.add(&e.fold);
                    if let Some(w) = letters(&e.fold) {
                        words.push(&w);
                    }
                    cards.push(roots::card(e.loc, n));
                    *at = n + 1;
                    true
                })?;
                let done = *at as f64 / live.words.count.max(1) as f64;
                if *at < end || live.words.count <= *at {
                    cards.sort_unstable();
                    let same = |a: Option<&u64>, b: u64| a.is_some_and(|a| a >> 24 == b >> 24);
                    let cards = (0..cards.len()).filter(|i| same(cards.get(i + 1), cards[*i]) || (*i > 0 && same(cards.get(i - 1), cards[*i]))).map(|i| cards[i]).collect();
                    let filter = std::mem::replace(filter, Filter::new(0));
                    j.stage = Stage::Learn { learner: Box::new(Learner::new(std::mem::take(words))), filter, cards };
                }
                ("list", done / 2.0)
            }
            Stage::Learn { learner, filter, cards } => {
                let mut done = 0.0;
                for _ in 0..8 {
                    done = learner.step();
                    if done >= 1.0 {
                        break;
                    }
                }
                if done >= 1.0 {
                    let learner = std::mem::replace(&mut **learner, Learner::new(Words::default()));
                    let (words, rules, order) = learner.finish();
                    let habits = habits(info, live, filter)?;
                    let file = roots::build(&words, &order, &rules, filter, &habits, live.words.count, std::mem::take(cards));
                    self.store.put(&Self::cache_name(info, "kin"), &file)?;
                    j.stage = Self::reading(live)?;
                }
                ("list", 0.5 + done / 2.0)
            }
            Stage::Read { docs, at, part, parts } => {
                let Some(open) = self.open_related(info, live) else { return bad("the file of roots is gone") };
                let roots = &open.roots;
                let mut read = 0;
                while *at < docs.len() && read < STEP && !part.full() {
                    let (loc, n) = docs[*at];
                    // Several headwords may lead to one article.
                    let all = docs[*at..].iter().take_while(|d| d.0 == loc).count();
                    let card = *at..*at + all;
                    *at += all;
                    let Some(e) = live.words.get(n)? else { continue };
                    // One damaged article should not stop the others.
                    match live.dict.article(&e.word, loc) {
                        Ok(Article::Html(html)) => {
                            read += html.len() + 200;
                            let (n, word) = if all > 1 { main_word(live, &docs[card], &html, e)? } else { (n, e.word) };
                            if !roots.habits.heads || about(&html, &fold(&word)) {
                                note(part, roots, n, &word, &html);
                            }
                        }
                        Ok(Article::Redirect(to)) => {
                            read += 200;
                            part.add(Space::Named, &fold(to.split('#').next().unwrap_or("")), n, FORM);
                        }
                        Err(_) => read += 200,
                    }
                }
                let end = *at == docs.len();
                if (end || part.full()) && !part.is_empty() {
                    let file = std::mem::take(part).build(end && *parts == 0);
                    self.store.put(&Self::cache_name(info, &format!("ties{parts}")), &file)?;
                    *parts += 1;
                }
                if end {
                    self.store.put(&Self::cache_name(info, "ties"), parts.to_string().as_bytes())?;
                    *self.related.open.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    return Ok(("ready", 1.0));
                }
                ("read", *at as f64 / docs.len() as f64)
            }
        })
    }

    fn reading(live: &Live) -> Result<Stage> {
        let mut docs = Vec::with_capacity(live.words.count as usize);
        live.words.walk(0, |n, e| {
            docs.push((e.loc, n));
            true
        })?;
        docs.sort_unstable();
        Ok(Stage::Read { docs, at: 0, part: Default::default(), parts: 0 })
    }

    /// Words that belong together with a word, in groups. `roots` and `ties` tell which
    /// files were there: without them some groups are missing.
    pub(super) fn related(&self, id: &str, word: &str) -> Result<Value> {
        let (info, live) = self.live(id)?;
        let open = self.open_related(&info, &live);
        let ready = live.words.count >= MOST;
        let key = fold(word);
        let mut near = Near { live: &live, open: open.as_deref(), writing: rel::writing(&key), key, shown: String::new(), words: RefCell::default(), beginnings: RefCell::default(), groups: Groups::default() };
        let shown = near.find(&info, word)?;
        if near.open.is_some_and(|o| o.roots.habits.small) {
            let mut list = std::mem::take(&mut near.groups.list);
            // Each word is an article to read. The first ones of a part are on the screen.
            let mut left = 200;
            for shown in [true, false] {
                for (_, words) in list.iter_mut().flat_map(|g| &mut g.parts) {
                    let at = words.len().min(12);
                    let (first, others) = words.split_at_mut(at);
                    for w in if shown { first } else { others } {
                        if left == 0 {
                            break;
                        }
                        left -= 1;
                        if let Some(there) = near.written_there(w) {
                            *w = there;
                        }
                    }
                }
            }
            near.groups.list = list;
        }
        let part = |(by, words): &(String, Vec<String>)| json!({ "by": by, "words": words });
        let groups: Vec<_> = near.groups.list.iter().map(|g| json!({ "kind": g.kind, "parts": g.parts.iter().map(part).collect::<Vec<_>>() })).collect();
        Ok(json!({
            "word": shown,
            "groups": groups,
            "roots": ready || open.is_some(),
            "ties": ready || open.as_ref().is_some_and(|o| o.ties.is_some()),
        }))
    }
}

/// Looks at some articles all over the dictionary.
fn habits(info: &Info, live: &Live, filter: &Filter) -> Result<Habits> {
    const SPOTS: u32 = 12;
    // Pieces that are headwords, among all of one word.
    let (mut known, mut pieces, mut read) = (0, 0, 0);
    // Articles that say something, those that do it in another writing, those that name a
    // part of speech, those that begin with their word. How long articles are.
    let (mut said, mut apart, mut named, mut heads, mut counts) = (0, 0, 0, 0, Vec::new());
    let mut words: HashMap<String, u32> = HashMap::new();
    let mut lines = rel::Lines::default();
    // Headwords with a large letter, articles that write their word as the list does and those
    // that write it with other letters.
    let (mut large, mut alike, mut other) = (0, 0, 0);
    // Spots of a small dictionary overlap.
    let mut next = 0;
    for spot in 1..=SPOTS {
        let mut docs = Vec::new();
        let from = (live.words.count as u64 * spot as u64 / (SPOTS as u64 + 1)) as u32;
        live.words.walk(from.max(next), |n, e| {
            next = n + 1;
            docs.push(e);
            docs.len() < 10
        })?;
        for e in docs {
            let Ok(Article::Html(html)) = live.dict.article(&e.word, e.loc) else { continue };
            lines.add(short(&html));
            let facts = rel::read(short(&html), &e.word, false, &mut |w| filter.maybe(&fold(w)));
            let mine = rel::writing(&e.word);
            said += !facts.pieces.is_empty() as u32;
            named += !facts.pos.is_empty() as u32;
            counts.push(facts.count);
            heads += (Begins::of(&html).before(&e.fold) == Some(0)) as u32;
            large += e.word.contains(char::is_uppercase) as u32;
            match written_there(&html, &e.word) {
                Some(w) if w == e.word => alike += 1,
                Some(_) => other += 1,
                None => {}
            }
            apart += facts.pieces.iter().any(|p| rel::writing(&p.text) != mine) as u32;
            for p in facts.pieces.iter().filter(|p| !p.text.contains(' ')) {
                pieces += 1;
                known += filter.maybe(&fold(&p.text)) as u32;
            }
            let mine: HashSet<String> = fulltext::words(&text::plain(short(&html))).map(|w| w.0).filter(|w| w.chars().count() > 1 && w.chars().all(char::is_alphabetic)).collect();
            mine.into_iter().for_each(|w| *words.entry(w).or_default() += 1);
            read += 1;
        }
    }
    // Words of one article in twenty: "the", "of", "adj".
    let mut usual: Vec<(u32, String)> = words.into_iter().filter(|w| w.1 >= 5 && w.1 * 20 >= read).map(|w| (w.1, w.0)).collect();
    usual.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    usual.truncate(100);
    let own = match (info.meta.from.as_str(), info.meta.to.as_str()) {
        // Not a word is said about the languages. A dictionary that explains words in their
        // own language has articles for "the" and "of" too, or has explanations of one word.
        ("", _) | (_, "") => {
            let top = &usual[..usual.len().min(30)];
            let there = top.iter().filter(|w| filter.maybe(&w.1)).count();
            (top.len() >= 15 && there * 100 >= top.len() * 72) || (pieces >= 20 && known * 10 >= pieces * 6)
        }
        (from, to) => from == to,
    };
    counts.sort_unstable();
    Ok(Habits {
        own,
        wrapped: lines.wrapped(),
        apart: !own && said >= 10 && apart * 10 >= said * 6,
        prose: counts.get(counts.len() / 2).is_some_and(|n| *n > 20) && named * 5 < read,
        heads: heads * 10 >= read * 3,
        // Where all articles begin with a large letter it tells nothing.
        small: large == 0 && other >= 3 && other * 20 >= read && alike * 20 >= other,
        usual: usual.into_iter().map(|w| w.1).collect(),
    })
}

/// The text of the first bytes of an article, and whether that is all of it.
fn beginning(html: &str, most: usize) -> (String, bool) {
    // Formats that know the headwords put them above the text.
    let html = html.strip_prefix("<div class=\"heads\">").and_then(|h| h.split_once("</div>")).map_or(html, |h| h.1);
    let mut end = html.len().min(most);
    while !html.is_char_boundary(end) {
        end -= 1;
    }
    // Not in the middle of a tag.
    let part = &html[..end];
    let part = part.rfind('<').filter(|at| !part[*at..].contains('>')).map_or(part, |at| &part[..at]);
    (text::plain(part), end == html.len())
}
/// Pages may have a lot of markup before the first word.
const FIRST: [usize; 3] = [160, 700, 6000];

/// The first words of an article.
struct Begins(String);
impl Begins {
    fn of(html: &str) -> Self {
        let mut words = Vec::new();
        for most in &FIRST[1..] {
            let (text, all) = beginning(html, *most);
            words = fulltext::words(&text).map(|w| w.0).take(20).collect();
            if all || words.len() > 12 {
                break;
            }
        }
        Begins(format!(" {} ", words.join(" ")))
    }
    /// How many words are before a folded one.
    fn before(&self, fold: &str) -> Option<usize> {
        let at = self.0.find(&format!(" {} ", spaced(fold)))?;
        Some(self.0[..at].split(' ').count() - 1)
    }
}
/// How an article that begins with its word writes it: "Haus" and "Mary's hand", where the
/// list has "haus" and "marys hand".
fn written_there(html: &str, word: &str) -> Option<String> {
    let (text, _) = beginning(html, FIRST[0]);
    let text = text.trim_start_matches(|c: char| !crate::fold::is_word(c) && !word.starts_with(c));
    let mut rest = text.chars();
    for a in word.chars() {
        let same = |b: &char| a == *b || a.to_lowercase().eq(b.to_lowercase());
        // Signs that the list has left out.
        rest.find(|b| same(b) || crate::fold::is_word(*b)).filter(same)?;
    }
    let rest = rest.as_str();
    (!rest.starts_with(crate::fold::is_word)).then(|| text[..text.len() - rest.len()].to_string())
}
/// "Somber, sombre", "destroy, destroyed": the article is about both, but not about a phrase
/// further on. Most articles begin with their word, so that a few letters are enough to tell.
fn about(html: &str, fold: &str) -> bool {
    let word = format!(" {} ", spaced(fold));
    for most in FIRST {
        let (text, all) = beginning(html, most);
        let mut begins = String::from(" ");
        let mut count = 0;
        for (w, _) in fulltext::words(&text).take(20) {
            begins.push_str(&w);
            begins.push(' ');
            count += 1;
            if begins.ends_with(&word) {
                return true;
            }
        }
        if all || count > 12 {
            break;
        }
    }
    false
}

/// The headword that an article of several ones begins with: "white", not "Abies concolor".
fn main_word(live: &Live, card: &[((u64, u64), u32)], html: &str, first: crate::index::Entry) -> Result<(u32, String)> {
    let begins = Begins::of(html);
    // Formats that know all words of an article put them above it.
    let above = html.split_once("<h3>").and_then(|h| Some(fold(&text::plain(h.1.split_once("</h3>")?.0))));
    let mut second = None;
    for (_, n) in card.iter().take(40) {
        let Some(e) = live.words.get(*n)? else { continue };
        if begins.before(&e.fold) == Some(0) {
            return Ok((*n, e.word));
        }
        if above.as_ref() == Some(&e.fold) {
            second.get_or_insert((*n, e.word));
        }
    }
    Ok(second.unwrap_or((card[0].1, first.word)))
}

/// As much of an article as is worth reading.
fn short(html: &str) -> &str {
    let mut end = html.len().min(LONG);
    while !html.is_char_boundary(end) {
        end -= 1;
    }
    &html[..end]
}

/// Writes down what an article says that is of use for other words.
fn note(part: &mut ties::Builder, roots: &Roots, n: u32, word: &str, html: &str) {
    let facts = rel::read(short(html), word, roots.habits.wrapped, &mut |w| roots.filter.maybe(&fold(w)));
    // A long list of references is about the word itself, not about those in it.
    let see = facts.rels.iter().filter(|r| r.kind == Kind::See).count() <= 3;
    for r in &facts.rels {
        if !matches!(r.kind, Kind::Phrase | Kind::Topic) && (see || r.kind != Kind::See) {
            part.add(Space::Named, &fold(&r.word), n, r.kind as u8);
        }
    }
    for t in &facts.topics {
        part.add(Space::Topic, &fold(t), n, 0);
    }
    if roots.habits.own {
        for m in facts.meanings(word, roots) {
            part.add(Space::Named, &m.key, n, NEAR + class(m.pos) * 3 + m.stands as u8);
        }
    } else {
        for (i, m) in facts.meanings(word, roots).into_iter().enumerate() {
            part.add(Space::Said, &m.key, n, class(m.pos) << 2 | place(i, m.weak));
        }
    }
}

/// Parts of speech in three bits; 0 is unknown.
fn class(pos: Option<Pos>) -> u8 {
    match pos {
        None => 0,
        Some(Pos::Noun | Pos::Name) => 1,
        Some(Pos::Verb) => 2,
        Some(Pos::Adjective) => 3,
        Some(Pos::Adverb) => 4,
        Some(_) => 5,
    }
}
/// The place of a translation among others in two bits: the first ones say more. The last
/// value is for what is next to a longer phrase.
fn place(i: usize, weak: bool) -> u8 {
    match i {
        _ if weak => WEAK,
        0 => 0,
        1..=2 => 1,
        _ => 2,
    }
}
const WEAK: u8 = 3;
const PLACES: [f32; 4] = [1.0, 0.8, 0.5, 0.4];

/// Groups on the screen, in their order.
const ORDER: [&str; 14] = ["syn", "ant", "near", "same", "broader", "narrower", "part", "whole", "family", "phrase", "topic", "card", "see", "link"];
fn name(kind: Kind) -> &'static str {
    match kind {
        Kind::Syn => "syn",
        Kind::Ant => "ant",
        Kind::Near => "near",
        Kind::Broader => "broader",
        Kind::Narrower => "narrower",
        Kind::Part => "part",
        Kind::Whole => "whole",
        Kind::Family => "family",
        Kind::Phrase => "phrase",
        Kind::Topic => "topic",
        Kind::See => "see",
    }
}
/// Whether a note tells of a definition.
fn near(note: u8) -> bool {
    (NEAR..FORM).contains(&note)
}
fn stands(note: u8) -> u8 {
    (note - NEAR) % 3
}
/// Whether a word that stands alone in definitions is no explanation there but a mark:
/// "Familiarly." does so time and again, and then the article goes on. "Money." in a
/// dictionary of slang is all that is said.
fn a_mark(named: &[(u32, u8)]) -> bool {
    let count = |f: &dyn Fn(u8) -> bool| named.iter().filter(|n| near(n.1) && f(stands(n.1))).count();
    let (all, alone) = (count(&|_| true), count(&|s| s == rel::Stands::Alone as u8));
    all - count(&|s| s == rel::Stands::Only as u8) > COMMON || (alone >= 6 && alone * 5 >= all * 4)
}
/// Parts of speech that articles name.
fn classes(all: &[Facts]) -> HashSet<u8> {
    all.iter().flat_map(|f| &f.pos).map(|p| class(Some(*p))).filter(|c| *c != 5).collect()
}
/// An ending or a beginning has an article, but it is no word.
fn whole(word: &str) -> bool {
    !word.starts_with(['-', '‑', '–']) && !word.ends_with(['-', '‑', '–'])
}
/// "Bank.2" and "bank (2)" are the word "bank".
fn unnumbered(fold: &str) -> &str {
    let bare = fold.trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ' ' | '(' | ')'));
    if bare.is_empty() { fold } else { bare }
}
/// A folded text without signs, its words parted by single spaces.
fn spaced(fold: &str) -> String {
    fold.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// What a word is for the one that names it so.
fn turned(note: u8) -> &'static str {
    let kinds = [Kind::Syn, Kind::Ant, Kind::Near, Kind::Broader, Kind::Narrower, Kind::Part, Kind::Whole, Kind::Family, Kind::See];
    match kinds.into_iter().find(|k| *k as u8 == note) {
        Some(Kind::Broader) => "narrower",
        Some(Kind::Narrower) => "broader",
        Some(Kind::Part) => "whole",
        Some(Kind::Whole) => "part",
        Some(k) => name(k),
        None if near(note) => "near",
        None => "card",
    }
}

struct Group {
    kind: &'static str,
    /// Words by what they have in common, when that can be told.
    parts: Vec<(String, Vec<String>)>,
}
#[derive(Default)]
struct Groups {
    list: Vec<Group>,
    /// Folded words that are there already: by their meaning, by their form, in topics.
    /// What is said about the form of a word does not hide what is said about its meaning.
    seen: [HashSet<String>; 3],
}
impl Groups {
    fn add(&mut self, kind: &'static str, by: &str, word: String, key: String) {
        let set = match kind {
            // The weakest groups have only what no other has.
            "see" | "link" | "card" => {
                if self.seen.iter().any(|s| s.contains(&key)) {
                    return;
                }
                0
            }
            "family" | "phrase" => 1,
            "topic" => 2,
            _ => 0,
        };
        if !self.seen[set].insert(key) {
            return;
        }
        let place = |k: &str| ORDER.iter().position(|o| *o == k);
        let at = self.list.iter().position(|g| place(g.kind) >= place(kind)).unwrap_or(self.list.len());
        if self.list.get(at).is_none_or(|g| g.kind != kind) {
            self.list.insert(at, Group { kind, parts: vec![] });
        }
        let parts = &mut self.list[at].parts;
        match parts.iter_mut().find(|p| p.0 == by) {
            Some(p) => p.1.push(word),
            None => parts.push((by.into(), vec![word])),
        }
    }
}

/// Looks for words near one word.
struct Near<'a> {
    live: &'a Live,
    open: Option<&'a Open>,
    /// The word itself, folded and as it is written here, and the writing it is in.
    key: String,
    shown: String,
    writing: Option<u32>,
    /// Folded texts and how the headword is written, if it is one.
    words: RefCell<HashMap<String, Option<String>>>,
    beginnings: RefCell<HashMap<Vec<u16>, Rc<Words>>>,
    groups: Groups,
}

impl Near<'_> {
    /// A headword as the dictionary writes it.
    fn word(&self, text: &str) -> Option<String> {
        let key = fold(text);
        if self.open.is_some_and(|o| !o.roots.filter.maybe(&key)) {
            return None;
        }
        if let Some(w) = self.words.borrow().get(&key).filter(|w| w.as_deref().is_none_or(|w| w == text)) {
            return w.clone();
        }
        let found = self.live.words.exact(&key).unwrap_or_default();
        // "Grave" is not "-grave".
        let w = found.iter().find(|e| e.word == text).or(found.iter().find(|e| whole(&e.word))).or(found.first()).map(|e| e.word.clone());
        self.words.borrow_mut().insert(key, w.clone());
        w
    }

    /// A headword as its own article writes it.
    fn written_there(&self, word: &str) -> Option<String> {
        let own = self.live.words.exact(&fold(word)).ok()?;
        own.iter().filter(|e| e.word == word).take(3).find_map(|e| match self.live.dict.article(&e.word, e.loc) {
            Ok(Article::Html(html)) => written_there(&html, word),
            _ => None,
        })
    }

    /// Puts a word on the screen, unless it is the word itself, a sentence or not in the
    /// same writing: those are translations, abbreviations, marks of grammar.
    fn show(&mut self, kind: &'static str, by: &str, word: String) {
        let key = fold(&word);
        // An affix is close only to affixes.
        let fits = whole(&word) || !whole(&self.shown);
        if fits && unnumbered(&key) != unnumbered(&self.key) && word.chars().count() <= 60 && word.split_whitespace().count() <= 7 && rel::writing(&key) == self.writing {
            self.groups.add(kind, by, word, key);
        }
    }

    /// Finds everything and answers how the word is written here.
    fn find(&mut self, info: &Info, word: &str) -> Result<Option<String>> {
        let key = self.key.clone();
        let Some(shown) = self.word(word) else { return Ok(None) };
        self.shown = shown.clone();
        let mut own = Vec::new();
        self.live.words.prefix(&key, |e| {
            let same = e.fold == key;
            if same {
                own.push(e.loc);
            }
            same
        })?;
        let own_language = match self.open {
            Some(o) => o.roots.habits.own,
            None => !info.meta.from.is_empty() && info.meta.from == info.meta.to,
        };
        // Headwords of the same articles.
        let mut card = Vec::new();
        if let Some(open) = self.open {
            for loc in &own {
                for n in open.roots.sharing(*loc)? {
                    card.extend(self.live.words.get(n)?.filter(|e| e.loc == *loc));
                }
            }
        }

        let articles = self.live.articles(word)?;
        let mut all: Vec<Facts> = articles.iter().map(|html| self.read(html, &shown)).collect();
        // Phrases lead to the article of their main word, and what it says is about that one.
        let heads = self.open.is_some_and(|o| o.roots.habits.heads);
        let mut first = Vec::new();
        for (html, facts) in articles.iter().zip(&mut all).filter(|_| heads || card.len() > 1) {
            let begins = Begins::of(html);
            let main = card.iter().map(|e| &e.word).filter(|w| begins.before(&fold(w)) == Some(0)).max_by_key(|w| w.len()).cloned();
            // Some files have a copy of the article for each of its words.
            let main = main.or_else(|| self.word(begins.0.split(' ').nth(1)?).filter(|_| heads));
            if let Some(main) = main.filter(|w| fold(w) != key) {
                first.push(main);
                if !about(html, &key) {
                    *facts = Facts::default();
                }
            }
        }
        let classes: HashSet<u8> = classes(&all);

        // What the article says.
        let mut later = Vec::new();
        for facts in &all {
            for r in &facts.rels {
                let Some(w) = self.word(&r.word) else { continue };
                match r.kind {
                    Kind::Topic => self.topic(&w, &key)?,
                    Kind::See => later.push(w),
                    kind => self.show(name(kind), "", w),
                }
            }
            if let Some(open) = self.open.filter(|_| own_language) {
                for m in facts.meanings(word, &open.roots) {
                    if let Some(w) = self.word(&m.text).filter(|w| whole(w) && whole(&shown)) {
                        if !a_mark(&self.named(&m.key)?) && self.fits(&w, &classes)? {
                            self.show("near", "", w);
                        }
                    }
                }
            }
        }
        later.into_iter().for_each(|w| self.show("see", "", w));
        let mut topics: Vec<&String> = all.iter().flat_map(|f| &f.topics).collect();
        topics.dedup();
        for t in topics {
            let mut same = Vec::new();
            for part in self.ties() {
                same.extend(part.find(ties::key(Space::Topic, &fold(t)), COMMON)?);
            }
            for (n, _) in same.iter().filter(|_| same.len() <= COMMON) {
                if let Some(e) = self.live.words.get(*n)? {
                    self.show("topic", t, e.word);
                }
            }
        }

        // What other articles say.
        let mut named = self.named(&key)?;
        let mark = a_mark(&named);
        let references = named.iter().filter(|n| n.1 == Kind::See as u8 || n.1 == FORM).count();
        named.retain(|(_, note)| match note {
            &note if near(note) => !mark && (note - NEAR < 3 || classes.is_empty() || classes.contains(&((note - NEAR) / 3))),
            // Hundreds of articles refer to it: it is not close to any of them.
            &note => (note != Kind::See as u8 && note != FORM) || references <= COMMON,
        });
        // Definitions that consist of this word alone say more.
        named.sort_by_key(|(n, note)| (if near(*note) { NEAR + 2 - stands(*note) } else { *note }, *n));
        for (n, note) in named {
            // Its own phrases stand in the same article.
            if let Some(e) = self.live.words.get(n)?.filter(|e| !near(note) || (whole(&e.word) && whole(&shown) && !own.contains(&e.loc))) {
                self.show(turned(note), "", e.word);
            }
        }
        if !own_language {
            self.same(&all, &key)?;
        }

        self.family(&key, &shown, own_language, &articles, &all)?;
        self.phrases(&key)?;

        first.into_iter().chain(card.into_iter().map(|e| e.word)).for_each(|w| self.show("card", "", w));
        for inside in [false, true] {
            for l in all.iter().flat_map(|f| &f.links).filter(|l| l.inside == inside) {
                if let Some(w) = self.word(&l.word) {
                    self.show("link", "", w);
                }
            }
        }
        Ok(Some(shown))
    }

    fn read(&self, html: &str, word: &str) -> Facts {
        rel::read(short(html), word, self.open.is_some_and(|o| o.roots.habits.wrapped), &mut |w| self.word(w).is_some())
    }

    fn ties(&self) -> &[ties::Part] {
        self.open.and_then(|o| o.ties.as_deref()).unwrap_or(&[])
    }

    /// Articles that name a folded word, with their notes.
    fn named(&self, key: &str) -> Result<Vec<(u32, u8)>> {
        let mut out = Vec::new();
        for part in self.ties() {
            out.extend(part.find(ties::key(Space::Named, key), 1000)?);
        }
        Ok(out)
    }

    /// Whether a word may be of one of these parts of speech: a noun is not explained by an adverb.
    fn fits(&self, word: &str, of: &HashSet<u8>) -> Result<bool> {
        if of.is_empty() {
            return Ok(true);
        }
        let mut all = Vec::new();
        for html in self.live.articles(word)? {
            // It stands near the beginning.
            let mut end = html.len().min(3000);
            while !html.is_char_boundary(end) {
                end -= 1;
            }
            all.push(rel::read(&html[..end], word, false, &mut |_| false));
        }
        let its = classes(&all);
        Ok(its.is_empty() || !its.is_disjoint(of))
    }

    /// Words of a page that lists words on one subject.
    fn topic(&mut self, page: &str, own: &str) -> Result<()> {
        let mut words = Vec::new();
        for html in self.live.articles(page)? {
            let facts = self.read(&html, page);
            words.extend(facts.links.into_iter().map(|l| l.word).chain(facts.rels.into_iter().map(|r| r.word)));
        }
        words.retain(|w| fold(w) != own);
        if words.len() < 4 {
            self.show("see", "", page.to_string());
            return Ok(());
        }
        for w in words {
            if let Some(w) = self.word(&w) {
                self.show("topic", page, w);
            }
        }
        Ok(())
    }

    /// Words with the same translations.
    fn same(&mut self, all: &[Facts], own: &str) -> Result<()> {
        let Some(open) = self.open else { return Ok(()) };
        let mut pieces: Vec<rel::Meaning> = Vec::new();
        for m in all.iter().flat_map(|f| f.meanings(own, &open.roots)) {
            if !pieces.iter().any(|o| o.key == m.key) {
                pieces.push(m);
            }
        }
        // "Lock, stock and barrel" is not about a lock.
        let phrase = |fold: &str| fold.split(' ').count() > 2;
        // By word: the first translation it shares, how much all of them say together, and
        // whether one of them stands there by itself.
        let mut found: HashMap<u32, (usize, f32, bool)> = HashMap::new();
        for (i, m) in pieces.iter().enumerate().filter(|(_, m)| !(m.weak && phrase(own))) {
            let mut list = Vec::new();
            for part in self.ties() {
                list.extend(part.find(ties::key(Space::Said, &m.key), COMMON)?);
            }
            if list.len() > COMMON {
                continue;
            }
            let rare = 1.0 / (1.0 + list.len() as f32).ln().max(0.7);
            for (n, note) in list {
                let (mine, other) = (class(m.pos), note >> 2);
                // "A town in Ukraine" and "a river in Ukraine" are not close.
                if (mine != 0 && other != 0 && mine != other) || (m.weak && note & 3 == WEAK) {
                    continue;
                }
                let says = rare * PLACES[place(i, m.weak) as usize] * PLACES[(note & 3) as usize];
                let sum = found.entry(n).or_insert((i, 0.0, false));
                sum.1 += says;
                sum.2 |= note & 3 != WEAK;
            }
        }
        let mut rows: Vec<(usize, f32, u32, bool)> = found.iter().map(|(n, (i, says, sound))| (*i, *says, *n, *sound)).collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
        let (mut last, mut shown) = (usize::MAX, 0);
        for (i, _, n, sound) in rows {
            if i != last {
                (last, shown) = (i, 0);
            }
            if shown == 24 {
                continue;
            }
            if let Some(e) = self.live.words.get(n)?.filter(|e| e.fold != own && (sound || !phrase(&e.fold))) {
                shown += 1;
                self.show("same", &pieces[i].text, e.word);
            }
        }
        Ok(())
    }

    /// Words of one root. The headwords alone tell how likely two words are akin, and
    /// articles speak for the doubtful ones: one names the other word, or both have a
    /// translation with the same beginning.
    fn family(&mut self, key: &str, shown: &str, own_language: bool, articles: &[String], all: &[Facts]) -> Result<()> {
        let (Some(open), Some(w)) = (self.open, letters(key)) else { return Ok(()) };
        /// How sure a word has to be when articles say nothing for it, and the least that
        /// they can help. Fitted on lists of derived words of twelve languages.
        const ALONE: f32 = 2.0;
        const LEAST: f32 = -2.0;
        /// Articles read for one word.
        const ASKED: usize = 32;
        // With their help it may be less, but a small dictionary has not taught much.
        let taught = (self.live.words.count as f32 / 10_000.0).ln() / 6f32.ln();
        let enough = ALONE - 0.8 * taught.clamp(0.0, 1.0);
        let usual = &open.roots.habits.usual;
        let mut found = family::family(&open.roots.rules, self, &w, LEAST);
        found.sort_by(|a, b| b.sure.total_cmp(&a.sure));
        let mut mine = Speech::default();
        articles.iter().zip(all).for_each(|(html, facts)| mine.add(html, facts, key, usual));
        let mut asked = 0;
        for k in found.iter_mut().filter(|k| k.sure < ALONE) {
            let text = String::from_utf16_lossy(&k.word);
            let mut other = Speech::default();
            if asked < ASKED {
                asked += 1;
                for html in self.live.articles(&text)? {
                    let facts = rel::read(short(&html), &text, false, &mut |_| false);
                    other.add(&html, &facts, &text, usual);
                }
            }
            let named = other.names(&k.word, &w).max(mine.names(&w, &k.word)) - if k.compound { 0.5 } else { 0.0 };
            let said = mine.echoes(&other, family::common(&k.word, &w)) * if own_language { 0.6 } else { 1.0 };
            let help = named.max(said) + 0.4 * named.min(said).max(0.0);
            k.sure += if help > 0.0 { help } else { enough - ALONE };
        }
        found.retain(|k| k.sure >= enough);
        // Compounds come after the words made of this one alone: there can be hundreds.
        let compound = |k: &family::Kin| k.compound && k.word.len() > w.len();
        found.sort_by(|a, b| compound(a).cmp(&compound(b)).then(b.sure.total_cmp(&a.sure)));
        for k in found {
            let back = family::common(&k.word, &w) < family::SHORT;
            let Some((word, same)) = self.written(&String::from_utf16_lossy(&k.word), shown, back) else { continue };
            // The last part of a compound says what it is: "spezifisch" is not a kind of "Fisch".
            let large = |w: &str| w.starts_with(char::is_uppercase);
            let (long, short) = if k.word.len() > w.len() { (word.as_str(), shown) } else { (shown, word.as_str()) };
            if k.compound && back && !large(long) && large(short) {
                continue;
            }
            // "Schonzeit" has nothing to do with "schön", but "häuslich" has with "Haus".
            if same || (!k.compound && k.sure >= ALONE) {
                self.show("family", "", word);
            }
        }
        Ok(())
    }

    /// How a folded word is written, and whether what it shares with another one has the
    /// same marks there.
    fn written(&self, key: &str, other: &str, back: bool) -> Option<(String, bool)> {
        let found = self.live.words.exact(key).unwrap_or_default();
        let mut whole = found.iter().filter(|w| whole(&w.word)).peekable();
        let first = *whole.peek()?;
        let best = whole.find(|w| same_marks(&w.word, other, back));
        Some((best.unwrap_or(first).word.clone(), best.is_some()))
    }

    /// Headwords with the word in them.
    fn phrases(&mut self, key: &str) -> Result<()> {
        if key.chars().count() < 2 {
            return Ok(());
        }
        let mut found: Vec<(String, String)> = Vec::new();
        let start = format!("{key} ");
        self.live.words.prefix(&start, |e| {
            found.push((e.fold, e.word));
            found.len() < 300
        })?;
        if let Some(inner) = &self.live.inner {
            let mut looked = 0;
            inner.prefix(key, |e| {
                looked += 1;
                if e.fold == key || e.fold.starts_with(&start) {
                    found.push((fold(&e.word), e.word));
                }
                looked < 5000 && found.len() < 600
            })?;
        }
        found.sort_by_cached_key(|f| (f.0.split(' ').count(), f.0.chars().count(), f.0.clone()));
        found.dedup_by(|a, b| a.0 == b.0);
        for (_, w) in found.into_iter().take(200) {
            self.show("phrase", "", w);
        }
        Ok(())
    }
}

/// Translations and definitions of any kind, whatever the dictionary is.
struct Nothing;
impl Manner for Nothing {
    fn own(&self) -> bool {
        false
    }
    fn apart(&self) -> bool {
        false
    }
    fn prose(&self) -> bool {
        false
    }
    fn known(&self, _: &str) -> rel::Known {
        rel::Known::Headword
    }
}

/// What articles of a word can say of its root.
#[derive(Default)]
struct Speech {
    /// The first words of the text and their places in it.
    words: Vec<(Vec<u16>, usize)>,
    /// The longest words of translations.
    said: Vec<Vec<u16>>,
}
impl Speech {
    fn add(&mut self, html: &str, facts: &Facts, word: &str, usual: &[String]) {
        let words = rel::opening(html, word).into_iter().enumerate().filter(|(_, w)| !usual.contains(w));
        self.words.extend(words.filter_map(|(i, w)| Some((letters(&w)?, i))));
        let longest = |m: rel::Meaning| m.key.split(' ').filter_map(letters).max_by_key(Vec::len);
        self.said.extend(facts.meanings(word, &Nothing).into_iter().take(8).filter_map(longest));
    }

    /// How much it says for a word that a translation of it begins as one of this word does:
    /// "ужас" and "ужасный". Loanwords share a beginning by chance, and in the translation
    /// too: "апокопа" and "апокриф" have no more in common than the words themselves have.
    fn echoes(&self, other: &Speech, same: usize) -> f32 {
        let share = |x: &[u16], y: &[u16]| {
            let both = family::common(x, y);
            if both < 4 && both < x.len().max(y.len()) {
                return 0.0;
            }
            let part = 2.0 * both as f32 / (x.len() + y.len()) as f32;
            (6.0 * (part - 0.55) + if both > same { 0.8 } else { 0.0 }).min(2.0)
        };
        self.said.iter().flat_map(|x| other.said.iter().map(move |y| share(x, y))).fold(0.0, f32::max)
    }

    /// How much it says for the other word that the article of `of` has it, or has
    /// something nearer to it than `of` itself: a form of it.
    fn names(&self, of: &[u16], other: &[u16]) -> f32 {
        let same = family::common(of, other);
        let least = if same < family::SHORT { other.len() - 1 } else { other.len().saturating_sub(3).max(same.min(other.len() - 1) + 1) };
        let says = |(t, at): &(Vec<u16>, usize)| match () {
            _ if t == of => 0.0,
            _ if t == other => if *at < 12 { 3.2 } else { 2.4 },
            // Its own forms are not told from it by the letters they share.
            _ if family::common(t, of) > family::common(t, other) => 0.0,
            _ if family::common(t, other) >= least.max(family::SHORT) && t.len() <= other.len() + 2 => 1.4,
            _ => 0.0,
        };
        self.words.iter().map(says).fold(0.0, f32::max)
    }
}

/// Whether two words have the same marks over the letters they share: "Fähre" and "fahren"
/// do not. The dots of "ё" are often left out and tell nothing.
fn same_marks(a: &str, b: &str, back: bool) -> bool {
    let signs = |w: &str| -> Vec<char> {
        let w = w.chars().filter(|c| c.is_alphabetic()).flat_map(char::to_lowercase).map(|c| if c == 'ё' { 'е' } else { c });
        if back { w.rev().collect() } else { w.collect() }
    };
    let bare = |c: char| fold(c.encode_utf8(&mut [0; 4]));
    let (a, b) = (signs(a), signs(b));
    a.iter().zip(&b).find(|(a, b)| a != b).is_none_or(|(a, b)| bare(*a) != bare(*b))
}

impl Headwords for Near<'_> {
    fn beginning(&self, with: &[u16], f: &mut dyn FnMut(&[u16])) {
        let kept = self.beginnings.borrow().get(with).cloned();
        let list = kept.unwrap_or_else(|| {
            let mut words = Words::default();
            let _ = self.live.words.keys(&String::from_utf16_lossy(with), |k| {
                if let Some(w) = letters(k) {
                    words.push(&w);
                }
            });
            let words = Rc::new(words);
            self.beginnings.borrow_mut().insert(with.to_vec(), words.clone());
            words
        });
        (0..list.len()).for_each(|i| f(list.get(i)));
    }
    fn ending(&self, with: &[u16], most: usize, f: &mut dyn FnMut(&[u16])) -> usize {
        self.open.map_or(0, |o| o.roots.ending(with, most, f).unwrap_or(0))
    }
    fn has(&self, word: &[u16]) -> bool {
        self.word(&String::from_utf16_lossy(word)).is_some()
    }
}
