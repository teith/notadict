//! What an article itself says about words that belong together.
//!
//! Dictionaries tell it in few ways, whatever the format is:
//! - the class of an element or the type of a reference (`<kref type="syn">`, `class="xr syn"`);
//! - a caption before a list on the same line ("Synonyms: glad, merry", "см. радость");
//! - a caption on a line of its own and lists under it, up to the next caption;
//! - plain lists of words, in dictionaries that have nothing else.
//!
//! [`read`] goes through the page of an article once and finds all of them. It never
//! guesses words: whatever it takes for one has to be `known`, a headword.

pub mod abroad;
pub mod nest;
pub mod deep;
pub mod elsewhere;
pub mod origins;
pub mod families;
pub mod family;
pub mod forms;
pub mod heads;
pub(crate) mod labels;
pub mod laws;
pub mod parted;
pub mod pieces;
pub mod radicals;
pub mod roots;
pub mod same;
pub mod says;
pub mod sections;
pub mod shared;
pub mod signs;
pub mod sounds;
pub mod stems;
pub mod stretch;
pub mod syllables;
pub mod ties;
pub mod twins;
pub mod web;

use crate::{
    fold::{is_letter, is_word},
    text::entity,
};
pub use labels::{Kind, Mark, Pos};
use labels::{class, mark, pos, Class};
use std::collections::BTreeMap;

/// A word that an article names.
#[derive(Debug, Clone, PartialEq)]
pub struct Rel {
    pub kind: Kind,
    /// The headword to open, as the article spells it.
    pub word: String,
    /// Words of one line or of one sense have the same number.
    pub sense: u32,
}

/// Words of a page that lists what belongs to one subject. Its items may be of several
/// groups, told by names of their attributes: `<li data-hw="abandon" data-accepting_failure_t="b2">`.
/// Then only the words of the same group as `own` are given, and the name of the group.
pub fn listed(html: &str, own: &str) -> Option<(String, Vec<String>)> {
    let groups = |tag: &str| -> Vec<String> { attributes(tag).filter_map(|(k, _)| Some(k.strip_prefix("data-")?.strip_suffix("_t")?.replace(['_', '-'], " "))).collect() };
    let own = crate::fold(own);
    let mut items: Vec<(Vec<String>, String)> = Vec::new();
    for item in html.split("<li ").skip(1) {
        let Some(end) = tag_end(item) else { continue };
        let link = item[end..].split_once("<a ").and_then(|a| Some(a.1.split_once('>')?.1.split_once("</a>")?.0));
        items.extend(link.map(|word| (groups(&item[..end]), crate::text::plain(word).trim().to_string())));
    }
    let mine: Vec<&String> = items.iter().filter(|i| crate::fold(&i.1) == own).flat_map(|i| &i.0).collect();
    // The smallest group says most.
    let of = |name: &String| items.iter().filter(|i| i.0.contains(name)).count();
    let name = mine.into_iter().filter(|name| of(name) >= 4).min_by_key(|name| of(name))?.clone();
    Some((name.clone(), items.into_iter().filter(|i| i.0.contains(&name)).map(|i| i.1).collect()))
}

/// A link that the article says nothing about.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub word: String,
    /// It stands inside a sentence, as links of encyclopedias do.
    pub inside: bool,
    /// Two folded words before it: "plural of", for the first links only.
    pub after: String,
}

/// "{Marsh hawk}, or {Hen harrier} (Zool.), a hawk; called also {mouse hawk}" under "marsh".
#[derive(Debug, Clone)]
pub struct Entry {
    pub names: Vec<String>,
    pub facts: Facts,
}
impl Entry {
    /// What it says of one of its names: the other ones mean the same.
    fn of(&self, key: &str) -> Facts {
        let others = self.names.iter().map(|n| Rel { kind: Kind::Syn, word: n.clone(), sense: 0 });
        let rels = others.chain(self.facts.rels.iter().cloned()).filter(|r| crate::fold(&r.word) != key).collect();
        Facts { rels, ..self.facts.clone() }
    }
}

/// A short piece of a definition or a translation between two commas.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub text: String,
    /// The part of speech that was named last.
    pub pos: Option<Pos>,
    /// Nothing but such pieces stands between two semicolons or full stops: "merry, glad;",
    /// not "a box of wood, metal".
    pub alone: bool,
    pub place: Place,
    /// It has no look of its own.
    pub plain: bool,
    /// Nothing but short pieces is in its sentence.
    pub whole: bool,
    /// How far the line is from the edge of the page.
    pub indent: u16,
    pub line: u32,
    /// Pieces between the same two semicolons or full stops have one number.
    pub part: u32,
    /// So have those of one sentence.
    pub sentence: u32,
}

/// Definitions stand first, examples and notes come after them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    /// Right after the number of a sense.
    Sense,
    /// The first sentence of a line.
    Line,
    Later,
}

#[derive(Debug, Default, Clone)]
pub struct Facts {
    pub rels: Vec<Rel>,
    /// Pages with words on one subject, and how the article calls them.
    pub pages: Vec<(String, String)>,
    pub links: Vec<Link>,
    /// Phrases that have an entry inside the article.
    pub inside: Vec<Entry>,
    /// Single words that lines below the first one begin with and tell of: "<b>Befund</b>, what was
    /// found" under "befinden". They are made of the word, or have nothing to do with it.
    pub below: Vec<String>,
    /// Other forms of the word, as its article begins with them: "Battle, v. i. [imp. & p. p.
    /// {Battled}]".
    pub forms: Vec<String>,
    /// The word is such a form itself, and the article is about another.
    pub form: bool,
    /// Names of subjects that elements of the format give, whether they have articles or not.
    pub topics: Vec<String>,
    pub pos: Vec<Pos>,
    pub pieces: Vec<Piece>,
    /// Lines that may be in the language of the headword: those where pieces stand among longer
    /// phrases, and all of them where the dictionary is [`Custom::told`].
    pub mixed: Vec<Line>,
    /// Senses have numbers.
    pub numbered: bool,
    /// How many words have no look of their own.
    pub plain: u32,
    /// How many words there are outside of brackets, without marks and the word itself.
    pub count: u32,
    /// How the text begins, without examples and marks: folded words. Only [`opening`] and
    /// [`read_with_words`] gather them.
    pub words: Vec<String>,
    /// Lines of text, to tell a page that is a list of links from one that is an article.
    pub lines: u32,
    /// Lines that consist of a link and little else.
    pub link_lines: u32,
    /// The last line has nothing but something in brackets and one piece without a full stop.
    tail: bool,
}

/// A line of text that has something to say.
#[derive(Debug, Clone)]
pub struct Line {
    pub number: u32,
    /// Another one of the same sense stands above it.
    pub under: bool,
    pub text: String,
}
impl Line {
    /// How many of its words are headwords and how many there are, but for the folded word itself.
    pub fn headwords(&self, word: &str, known: impl Fn(&str) -> bool) -> (usize, usize) {
        let words = || crate::fulltext::words(&self.text).map(|w| w.0).filter(|w| w.chars().count() > 1 && *w != word);
        (words().filter(|w| known(w)).count(), words().count())
    }
}

/// How much there was of the facts before a line.
#[derive(Default)]
struct Size {
    rels: usize,
    pieces: usize,
    mixed: usize,
    plain: u32,
    count: u32,
}

/// A translation or a short explanation, folded, to be compared with those of other words.
#[derive(Debug, Clone, PartialEq)]
pub struct Meaning {
    pub text: String,
    pub key: String,
    pub pos: Option<Pos>,
    pub stands: Stands,
    /// A longer phrase is next to it: "a town in the north, Ukraine".
    pub weak: bool,
}

/// What is around a definition of one word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stands {
    /// Other definitions are in the same sentence: "dull; dusky; gloomy".
    Among,
    /// It is a sentence by itself, and the article goes on. So do marks: "Familiarly."
    Alone,
    /// The article says nothing more.
    Only,
}

/// What is known of the dictionary that an article is from.
pub trait Manner {
    /// It explains words in their own language: then only definitions that are headwords
    /// themselves are of use.
    fn own(&self) -> bool;
    /// Its translations are in another writing than its headwords.
    fn apart(&self) -> bool;
    /// It is an encyclopedia: a word between two commas there is not what the article is about.
    fn prose(&self) -> bool;
    /// What a folded text is there.
    fn known(&self, fold: &str) -> Known;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Known {
    Headword,
    /// A word that stands in many articles and says nothing about any: "hence", "as".
    Usual,
    No,
}

/// Pieces of one article that are kept: later ones are far from the word.
const MEANINGS: usize = 24;

impl Facts {
    /// Files made from texts of dictionaries often have the next headword at the end of an
    /// article, after the mark of the source: "[1913 Webster] Happily".
    fn cut_tail(&mut self) {
        if self.tail && self.lines > 1 {
            self.pieces.pop();
        }
    }

    /// What the article says of the phrases that have an entry inside it, by their keys.
    pub fn phrases(&self) -> BTreeMap<String, Facts> {
        let mut all: BTreeMap<String, Facts> = BTreeMap::new();
        for entry in &self.inside {
            for key in entry.names.iter().map(|n| crate::fold(n)) {
                let said = entry.of(&key);
                all.entry(key).or_default().add(said);
            }
        }
        all
    }
    /// The same of one of them.
    pub fn phrase(&self, key: &str) -> Option<Facts> {
        let entries = self.inside.iter().filter(|e| e.names.iter().any(|n| crate::fold(n) == key));
        entries.map(|e| e.of(key)).reduce(|mut all, more| {
            all.add(more);
            all
        })
    }
    fn size(&self) -> Size {
        Size { rels: self.rels.len(), pieces: self.pieces.len(), mixed: self.mixed.len(), plain: self.plain, count: self.count }
    }
    /// What some lines have added, as facts of a phrase.
    fn since(&self, had: &Size) -> Facts {
        let of_word = |r: &&Rel| matches!(r.kind, Kind::Phrase | Kind::Family);
        Facts {
            rels: self.rels[had.rels..].iter().filter(|r| !of_word(r)).cloned().collect(),
            pieces: self.pieces[had.pieces..].to_vec(),
            mixed: self.mixed[had.mixed..].to_vec(),
            plain: self.plain - had.plain,
            count: self.count - had.count,
            ..Facts::default()
        }
    }
    fn forget_pieces(&mut self, had: &Size) {
        self.pieces.truncate(had.pieces);
        self.mixed.truncate(had.mixed);
        (self.plain, self.count, self.tail) = (had.plain, had.count, false);
    }
    fn add(&mut self, more: Facts) {
        self.rels.extend(more.rels);
        self.pieces.extend(more.pieces);
        self.mixed.extend(more.mixed);
        (self.plain, self.count) = (self.plain + more.plain, self.count + more.count);
    }

    /// What the pieces mean the word is.
    pub fn meanings(&self, word: &str, of: &dyn Manner) -> Vec<Meaning> {
        self.said(word, of, false)
    }
    /// What the lines under the translations say in the language of the word, see [`Custom::told`].
    pub fn explained(&self, word: &str, of: &dyn Manner) -> Vec<Meaning> {
        self.said(word, of, true)
    }
    fn said(&self, word: &str, of: &dyn Manner, explained: bool) -> Vec<Meaning> {
        let mine = writing(word);
        let own = of.own() || explained;
        // In long texts most of what stands between two commas is a part of a sentence.
        let strict = own || of.prose();
        if own && of.prose() && self.count > 12 {
            return vec![];
        }
        let is = |p: &Piece| {
            let key = crate::fold(&p.text);
            // "In general", "of course", "or else" join sentences; "to pass away" is a verb.
            let joins = own && p.pos != Some(Pos::Verb) && key.split_once(' ').is_some_and(|(first, _)| of.known(first) == Known::Usual);
            match of.known(&key) {
                Known::No if !own => Known::Headword,
                _ if joins => Known::Usual,
                known => known,
            }
        };
        // Examples are in the language of the word: "to be happy" is not a translation.
        let foreign = !own && (of.apart() || self.pieces.iter().filter(|p| writing(&p.text) != mine).count() * 2 >= self.pieces.len());
        // "Człowiek, który pracuje w piekarni": the meaning is told in the language of the word.
        let word = crate::fold(word);
        let mut native: Vec<u32> = Vec::new();
        for line in self.mixed.iter().filter(|l| !own && !foreign && !l.under) {
            let (known, all) = line.headwords(&word, |w| of.known(w) != Known::No);
            if known >= 2 && known * 100 >= all * 35 {
                native.push(line.number);
            }
        }
        let under = |p: &Piece| self.mixed.binary_search_by_key(&p.line, |l| l.number).is_ok_and(|n| self.mixed[n].under);
        // Quotations are often in a colour of their own, or further from the edge.
        let edge = self.pieces.iter().map(|p| p.indent).min().unwrap_or(0);
        let defines = |p: &Piece| p.alone && p.place <= (if self.numbered && !explained { Place::Sense } else { Place::Line }) && (p.plain || self.plain < 4) && p.indent < edge + 2;
        // "An event, a thing that brings joy", "said of steam, air, water": a clause at the end
        // belongs to all before it, and one at the beginning to all after it. After a usual
        // word come examples: "as, affirmative, active".
        let clause = |part: u32| {
            let fits = |p: &Piece| !p.text.contains(' ') || is(p) == Known::Headword;
            let all = &self.pieces[self.pieces.partition_point(|p| p.part < part)..self.pieces.partition_point(|p| p.part <= part)];
            all.first().is_some_and(|p| !fits(p) || is(p) == Known::Usual) || all.last().is_some_and(|p| !fits(p)) || (all.iter().filter(|p| fits(p)).take(4).count() < 4 && !all.iter().all(fits))
        };
        // All pieces of a part get the same answer, and some articles are long.
        let mut last = None;
        let mut clause = |part: u32| match last {
            Some((of, is)) if of == part => is,
            _ => last.insert((part, clause(part))).1,
        };
        let stands = |n: usize, p: &Piece| {
            let beside = |n: Option<usize>| n.and_then(|n| self.pieces.get(n)).is_some_and(|o| o.sentence == p.sentence);
            match () {
                _ if self.count <= p.text.split_whitespace().count() as u32 + 2 => Stands::Only,
                _ if p.whole && !beside(n.checked_sub(1)) && !beside(Some(n + 1)) => Stands::Alone,
                _ => Stands::Among,
            }
        };
        let mut out: Vec<Meaning> = Vec::new();
        for (n, p) in self.pieces.iter().enumerate() {
            if out.len() == MEANINGS {
                break;
            }
            // "Grandis, ...; lastly, amplus" is no list of translations.
            if under(p) != explained || (strict && !(defines(p) && !clause(p.part))) || (!own && of.prose() && !p.whole) || (writing(&p.text) != mine) != foreign || (!p.text.contains(' ') && object(&p.text)) || (!p.alone && native.binary_search(&p.line).is_ok()) {
                continue;
            }
            let key = crate::fold(&p.text);
            let names_it = key == word || key.strip_prefix(&word).is_some_and(|t| t.starts_with(' ')) || key.strip_suffix(&word).is_some_and(|t| t.ends_with(' '));
            if names_it || is(p) != Known::Headword || out.iter().any(|m| m.key == key) {
                continue;
            }
            out.push(Meaning { text: p.text.clone(), key, pos: p.pos, stands: stands(n, p), weak: !p.alone });
        }
        out
    }
}

/// Whether a name goes on after its comma: "Adobe Systems, Inc.", "Guy Steele, Jr."
fn after_name(rest: &str) -> bool {
    let word = rest.trim_start().split(|c: char| !is_letter(c)).next().unwrap_or("");
    matches!(word, "Inc" | "Ltd" | "LLC" | "Jr" | "Sr")
}

/// Whether the last word begins with a capital letter.
fn begins_big(text: &str) -> bool {
    text.trim_end().chars().rev().take(40).take_while(|c| *c != ' ').last().is_some_and(char::is_uppercase)
}

/// Abbreviations of "somebody" and "something" that some lists of headwords have too.
pub fn is_object(fold: &str) -> bool {
    matches!(fold, "sb" | "sth" | "smb" | "smth" | "jd" | "jdn" | "jdm" | "jds" | "jmd" | "jmdn" | "jmdm" | "jmds" | "etw" | "qn" | "qc" | "qqn" | "qqc" | "qch" | "qqch" | "alg" | "algn")
}

/// "smb", "etw", "что-л": somebody or something, most often without a vowel at the end.
fn object(word: &str) -> bool {
    let word = word.rsplit(|c: char| !is_letter(c)).next().unwrap_or("");
    // Most words need no folding to be told from these.
    if word.len() > 10 || (word.len() > 4 && word.contains(['a', 'e', 'i', 'o', 'u', 'а', 'е', 'и', 'о', 'у'])) {
        return false;
    }
    let word = crate::fold(word);
    if matches!(word.as_str(), "etw" | "alg" | "algn" | "iem") {
        return true;
    }
    let plain = word.chars().all(|c| matches!(c, 'a'..='z' | 'а'..='я'));
    // "krk" and "vlk" are words.
    plain && !word.contains(['a', 'e', 'i', 'o', 'u', 'y', 'а', 'е', 'и', 'о', 'у', 'ы', 'э', 'ю', 'я']) && !(word.len() >= 3 && word.contains(['r', 'l']))
}

/// Whether a full stop after a phrase is only that of "sth." or "что-л.": "carve sth. out".
/// By itself such a word is a mark like any other: "etw. herausschneiden". Another caption begins
/// something new: "и пр. см. дом".
fn inside_phrase(before: &str, after: &str) -> bool {
    let next = after.trim_start();
    let caption = || next.split_once('.').is_some_and(|(word, _)| word.len() <= 12 && matches!(mark(word), Some(Mark::Group(_))));
    next.len() < after.len() && !caption() && next.starts_with(char::is_lowercase) && before.trim_start().rsplit_once(' ').is_some_and(|(_, last)| object(last) && mark(last).is_none() && pos(last).is_none())
}

/// Tells the writing of a text by its first letter. The numbers mean nothing by themselves.
pub fn writing(text: &str) -> Option<u32> {
    Some(match text.chars().find(|c| is_letter(*c))? as u32 {
        0x41..=0x24f | 0x1e00..=0x1eff | 0xff21..=0xff5a => 1,
        0x370..=0x3ff | 0x1f00..=0x1fff => 2,
        0x400..=0x52f => 3,
        0x600..=0x77f | 0x8a0..=0x8ff | 0xfb50..=0xfdff | 0xfe70..=0xfeff => 4,
        0x1100..=0x11ff | 0x3130..=0x318f | 0xac00..=0xd7af => 5,
        0x3040..=0x30ff | 0x3400..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x3ffff => 6,
        // Most others have a block of 128 each.
        n => n / 128 + 100,
    })
}

/// Texts made from DICT files write links as `{word}`.
const BRACES: u32 = u32::MAX;

/// What may join the last two words of a list.
const JOINS: [&str; 11] = [" or ", " and ", " oder ", " und ", " ou ", " et ", " или ", " и ", " y ", " o ", "/"];

/// Longest list item, in words.
const ITEM: usize = 4;

/// Longest list that is looked through to its end before its words are taken.
const LISTED: usize = 12;
/// For each longer piece a list of words has so many short ones.
const LIST: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Role {
    #[default]
    Text,
    Label,
    Example,
    Skip,
}

/// How a piece of text looks and what its elements say about it.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
struct Look {
    /// 0 is the plain text of the article.
    style: u32,
    kind: Option<Kind>,
    /// Number of the element that says the kind.
    by: u32,
    role: Role,
    /// In a table of forms only what captions name is of use.
    table: bool,
    /// Number of the link, from 1; [`BRACES`] for a word in braces.
    link: u32,
}

struct Open<'a> {
    name: &'a str,
    /// What was before the element.
    look: Look,
    block: bool,
    indent: u16,
    pre: bool,
}

struct Run {
    end: usize,
    look: Look,
}

/// What ends a piece of a line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sep {
    /// Only another look: the same phrase goes on.
    Look,
    Item,
    Colon,
    /// The end of a sentence or of an abbreviation.
    Stop,
    Dash,
    /// A bracket opens or closes.
    Bracket,
    End,
}

#[derive(Clone, Copy, Debug)]
struct Atom {
    from: usize,
    to: usize,
    look: Look,
    before: Sep,
    after: Sep,
    depth: u8,
}

/// A caption on a line of its own is open.
struct Section {
    kind: Option<Kind>,
    /// Level of the heading, 0 for a caption that only looks like one.
    level: u8,
    style: u32,
    indent: u16,
    lines: u32,
    numbered: bool,
    /// Its lines are further from the edge than the caption.
    inner: bool,
}

struct Scope {
    kind: Option<Kind>,
    /// Where the caption begins.
    at: usize,
    depth: u8,
    /// Only links right after the caption count.
    tight: bool,
    /// The caption has a colon: what follows is a list and nothing else.
    listed: bool,
}

/// How the articles of a dictionary are written.
#[derive(Clone, Copy, Default, Debug)]
pub struct Custom<'a> {
    /// Lines of plain text are cut at some width all over it (see [`Lines`]).
    pub wrapped: bool,
    /// And words with them, with a hyphen.
    pub cut: bool,
    /// Articles have the entries that come after them at their end.
    pub stuck: bool,
    /// Words are explained in another language of the same writing: in an Italian dictionary
    /// "as opposed to city" says nothing about the Italian word "city".
    pub foreign: bool,
    /// Under the translations of a sense its meaning is told in the language of the headword:
    /// "chanteur", and below it "jemand, der singt".
    pub told: bool,
    /// Folded words that many articles have: "of", "with", "used".
    pub usual: &'a [String],
}

/// What some lines of an article tell of.
#[derive(Debug, Clone, Copy)]
struct Told {
    /// How deep the first of them stands.
    indent: u16,
    /// A phrase with the word of the article. Otherwise it is that word, inside the article of
    /// another one.
    longer: bool,
    /// It is a headword.
    known: bool,
    /// What it is stands right after it.
    said: bool,
}

struct Reader<'k> {
    known: &'k mut dyn FnMut(&str) -> bool,
    custom: Custom<'k>,
    /// The word of the article, folded: in the article "synonym" it is not a caption.
    own: String,
    /// It is a beginning or an ending of words.
    affix: bool,
    facts: Facts,
    text: String,
    runs: Vec<Run>,
    links: Vec<String>,
    atoms: Vec<Atom>,
    section: Option<Section>,
    /// A list that the line before did not finish.
    carry: Option<Scope>,
    /// What the lines tell of when it is not the word of the article, see `names`.
    entry: Option<Told>,
    /// Names that stand on a line of their own, and how deep.
    title: Option<(Vec<String>, u16)>,
    /// Nothing was there yet but headwords that the format puts above the article.
    above: bool,
    /// The article begins with another word.
    other: bool,
    /// The phrase that it begins with, folded, when the first line tells what it is.
    first: Option<String>,
    sense: u32,
    line: u32,
    /// Brackets that the line has left open.
    deep: u8,
    pos: Option<Pos>,
    part: u32,
    sentence: u32,
    /// The line before had only the number of a sense.
    number: bool,
    /// The number of the last sense.
    counted: u32,
    /// The number of the last sense that has translations, and how many words were there before
    /// it, see [`Facts::count`]. Whether another explanation comes in the next line.
    translated: (u32, u32),
    next: bool,
    /// The word has been named, with something about it.
    headed: bool,
    /// The element with a kind that has come to sentences: in a box with synonyms, notes and
    /// patterns of use stand after the list.
    shut: u32,
    /// The last line that had a caption of synonyms in it.
    synonyms: u32,
    /// How many of the first words are wanted.
    gather: usize,
}

/// Everything the article of a word says about other words. `known` tells whether a text
/// is a headword of the dictionary.
pub fn read(html: &str, word: &str, custom: Custom, known: &mut dyn FnMut(&str) -> bool) -> Facts {
    go(html, word, custom, known, 0, false)
}

/// The same and what [`opening`] answers, in one pass.
pub fn read_with_words(html: &str, word: &str, custom: Custom, most: usize, known: &mut dyn FnMut(&str) -> bool) -> Facts {
    go(html, word, custom, known, most, false)
}

/// The first words of an article, folded, without its marks and examples: up to the end of the
/// piece of text where there are as many as are wanted.
pub fn opening(html: &str, word: &str, most: usize) -> Vec<String> {
    go(html, word, Custom::default(), &mut |_| false, most, true).words
}

/// `gather`: how many of the first words are wanted. `only`: nothing after them is of interest.
fn go(html: &str, word: &str, custom: Custom, known: &mut dyn FnMut(&str) -> bool, gather: usize, only: bool) -> Facts {
    let affix = word.starts_with(['-', '‑', '–']) || word.ends_with(['-', '‑', '–']);
    let mut r = Reader { known, custom, own: crate::fold(word), affix, facts: Facts::default(), text: String::new(), runs: vec![], links: vec![], atoms: vec![], section: None, carry: None, entry: None, title: None, above: true, other: false, first: None, sense: 0, line: 0, deep: 0, pos: None, part: 0, sentence: 0, number: false, counted: 0, translated: (0, 0), next: false, headed: false, shut: 0, synonyms: 0, gather: if only { usize::MAX } else { gather } };
    let mut stack: Vec<Open> = Vec::new();
    let mut look = Look::default();
    let mut elements = 0;
    let mut indent = 0u16;
    let mut head = 0u8;
    // Line breaks of the text are line breaks on the page; how long is the line so far?
    let (mut pre, mut wide) = (false, 0);
    // The text was cut into lines of one width.
    let (mut pre_wide, mut full) = (false, 0);
    // The last line has spaces at its end.
    let mut blank = false;
    // Where our own list of the headwords ends.
    let heads = html.find("</div>").filter(|_| html.starts_with("<div class=\"heads\">")).unwrap_or(0);
    let mut rest = html;
    'text: while !rest.is_empty() && !(only && r.facts.words.len() >= gather) {
        let at = rest.find(['<', '&']).unwrap_or(rest.len());
        if pre {
            for (i, line) in rest[..at].split('\n').enumerate() {
                let mut text = line;
                if i > 0 {
                    let half = custom.cut && r.is_half(line);
                    let joins = match custom.wrapped {
                        _ if half => true,
                        true => !(ends(&r.text, blank, line) || custom.cut && (has_room(wide, full, line) || line.trim_start().starts_with("= "))),
                        false => (pre_wide && goes_on(&r.text, line)) || no_room(wide, line),
                    };
                    // Many texts begin with the word on a line of its own.
                    if !joins || r.is_own(&r.text) {
                        r.end_line(head, indent);
                    } else if half {
                        r.drop_hyphen();
                        text = line.trim_start();
                    } else {
                        r.put(" ", look);
                    }
                    wide = 0;
                }
                if let Some(end) = custom.stuck.then(|| next_entry(line, word, i > 0 && r.text.is_empty())).flatten() {
                    r.put(&line[..end], look);
                    rest = &rest[rest.find("</div").unwrap_or(rest.len())..];
                    continue 'text;
                }
                r.put(text, look);
                wide += line.chars().count();
                blank = line.ends_with("  ");
            }
        } else {
            r.put(&rest[..at], look);
        }
        rest = &rest[at..];
        if rest.is_empty() {
            break;
        }
        if let Some(tail) = rest.strip_prefix('&') {
            match entity(tail) {
                Some((c, tail)) => {
                    r.put(c.encode_utf8(&mut [0; 4]), look);
                    rest = tail;
                }
                None => {
                    r.put("&", look);
                    rest = tail;
                }
            }
            continue;
        }
        if let Some(tail) = rest.strip_prefix("<!--") {
            rest = tail.split_once("-->").map_or("", |t| t.1);
            continue;
        }
        let closes = rest.starts_with("</");
        let tag = &rest[1 + closes as usize..];
        if !tag.starts_with(|c: char| c.is_ascii_alphabetic() || c == '!' || c == '?') {
            r.put("<", look);
            rest = &rest[1..];
            continue;
        }
        let name = small(&tag[..tag.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(tag.len())]);
        let Some(end) = tag_end(tag) else { break };
        let attrs = &tag[name.len()..end];
        rest = tag.get(end + 1..).unwrap_or("");
        let shape = shape(name);
        if closes {
            // A stray closing tag closes nothing.
            if let Some(i) = innermost(&stack, |o| o.name.eq_ignore_ascii_case(name)) {
                let block = stack[i..].iter().any(|o| o.block);
                if block {
                    r.end_line(head, indent);
                    head = 0;
                }
                if is(name, &["li", "ol"]) {
                    r.number = false;
                }
                look = stack[i].look;
                indent = stack[i].indent;
                pre = stack[i].pre;
                stack.truncate(i);
            } else if shape == Shape::Block {
                r.end_line(head, indent);
            }
            continue;
        }
        match shape {
            Shape::Raw => {
                let close = format!("</{name}");
                let at = rest.as_bytes().windows(close.len()).position(|w| w.eq_ignore_ascii_case(close.as_bytes()));
                rest = at.map_or("", |i| &rest[i..]);
                continue;
            }
            Shape::Break => {
                r.end_line(head, indent);
                continue;
            }
            Shape::Void => continue,
            Shape::Inline | Shape::Block => {}
        }
        if shape == Shape::Block {
            r.end_line(head, indent);
            head = 0;
            // Lists and tables of old pages often do not close their items.
            let (same, inside): (&[&str], &[&str]) = match () {
                _ if is(name, &["li"]) => (&["li"], &["ul", "ol"]),
                _ if is(name, &["dt", "dd"]) => (&["dt", "dd"], &["dl"]),
                _ if is(name, &["td", "th"]) => (&["td", "th"], &["table", "tr"]),
                _ if is(name, &["tr"]) => (&["tr"], &["table"]),
                _ if is(name, &["p"]) => (&["p"], &["div", "td", "li"]),
                _ => (&[], &[]),
            };
            if let Some(i) = innermost(&stack, |o| is(o.name, same) || is(o.name, inside)).filter(|i| is(stack[*i].name, same)) {
                look = stack[i].look;
                indent = stack[i].indent;
                pre = stack[i].pre;
                stack.truncate(i);
            }
        }
        if attrs.ends_with('/') && shape == Shape::Inline {
            continue;
        }
        // Senses are items of a list with numbers, and what is no item tells of something else.
        if is(name, &["li"]) && innermost(&stack, |o| is(o.name, &["ul", "ol"])).is_some_and(|i| is(stack[i].name, &["ol"])) {
            (r.number, r.facts.numbered) = (true, true);
            r.translated.1 = r.facts.count;
        }
        // A table with names of its rows and columns shows forms and data.
        if is(name, &["th"]) {
            look.table = true;
            stack.iter_mut().rev().take_while(|o| !is(o.name, &["table"])).for_each(|o| o.look.table = true);
        }
        stack.push(Open { name, look, block: shape == Shape::Block, indent, pre });
        if is(name, &["pre"]) || attrs.contains("class=\"pre\"") || attrs.contains("pre-wrap") {
            (pre, wide, pre_wide) = (true, 0, widest(rest, 60) > 60);
            full = if custom.cut { widest(rest, 200) } else { 0 };
        }
        if is(name, &["ul", "ol", "dl", "dd", "blockquote"]) {
            indent += 1;
        }
        if name.len() == 2 && name.as_bytes()[0].eq_ignore_ascii_case(&b'h') && matches!(name.as_bytes()[1], b'1'..=b'6') {
            head = if html.len() - rest.len() < heads { ABOVE } else { name.as_bytes()[1] - b'0' };
        }
        elements += 1;
        apply(name, attrs, elements, &mut look, &mut indent, &mut r.links);
        // `<div class=hidden id=examples_dhamma_1>`
        if shape == Shape::Block {
            let id = attributes(attrs).find(|a| a.0.eq_ignore_ascii_case("id")).and_then(|a| a.1.split(|c: char| !c.is_alphanumeric()).next());
            match id.filter(|id| !r.own.starts_with(&crate::fold(id))).and_then(class) {
                Some(Class::Example) => look.role = Role::Example,
                Some(Class::Skip) => look.role = Role::Skip,
                _ => {}
            }
        }
    }
    r.end_line(head, indent);
    r.facts.cut_tail();
    // "Lehrerin" is made from "Lehrer", but "Mutter" is not from "Vater".
    for x in r.facts.rels.iter_mut().filter(|x| x.kind == Kind::Pair) {
        let same = crate::fold(&x.word).chars().zip(r.own.chars()).take_while(|(a, b)| a == b).count();
        x.kind = if same >= family::SHORT { Kind::Family } else { Kind::Near };
    }
    // "Successful, make, fail" are words that go with "attempt", but no expressions with it.
    r.facts.rels.retain(|x| x.kind != Kind::Phrase || in_phrase(&crate::fold(&x.word), &r.own));
    // "Kartenspieler" in the notes of a list of words made from "Haus" is none of them.
    let alike = |x: &Rel| x.word.split(' ').any(|w| akin(&crate::fold(w), &r.own)) || r.own.chars().next() == crate::fold(&x.word).chars().next();
    let (mut all, mut made) = (0, 0);
    r.facts.rels.iter().filter(|x| x.kind == Kind::Family).for_each(|x| (all, made) = (all + 1, made + alike(x) as u32));
    if all > 3 && made * 2 >= all {
        r.facts.rels.retain(|x| x.kind != Kind::Family || alike(x));
    }
    r.facts
}

/// Whether two folded words have a part in common that may be their root: a word made from
/// another one keeps at least that, or its consonants: "кіт", "котик".
pub fn akin(a: &str, b: &str) -> bool {
    let shares = |a: &[char], b: &[char], n: usize| n > 0 && a.windows(n).any(|x| b.windows(n).any(|y| x == y));
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let bare = |w: &[char]| w.iter().copied().filter(|c| !"aeiouyаеиоуыэюяіє".contains(*c)).collect::<Vec<char>>();
    shares(&a, &b, a.len().min(b.len()).div_ceil(2).min(3)) || (a.first() == b.first() && shares(&bare(&a), &bare(&b), 2))
}

/// "Ogival, ale" and "amigo, ga" have the end of another form behind them, as French and Spanish
/// dictionaries write adjectives: the word itself.
pub fn without_end(word: &str) -> Option<&str> {
    let (word, end) = word.split_once(',')?;
    let (word, end) = (word.trim(), end.trim().trim_end_matches(|c: char| c == '.' || c.is_ascii_digit()));
    // It begins with one of the last letters: "accusateur, trice". "Church, Alonzo" is a name.
    let joins = |c: char| word.chars().rev().take(5).any(|w| w.to_lowercase().eq(c.to_lowercase()));
    // "Later, tater" is a rhyme: another form ends in another way.
    let rhymes = word.chars().rev().zip(end.chars().rev()).take_while(|(a, b)| a.to_lowercase().eq(b.to_lowercase())).count() > 2;
    let fits = !word.contains(' ') && !rhymes && end.chars().count() <= 8 && end.chars().all(is_letter) && end.chars().next().is_some_and(joins);
    fits.then_some(word)
}

/// Whether a folded word is in a folded phrase, as it is or with another ending.
pub fn in_phrase(phrase: &str, word: &str) -> bool {
    let words = |s: &'_ str| s.split(|c: char| !is_word(c)).filter(|w| !w.is_empty()).map(|w| w.chars().collect::<Vec<char>>()).collect::<Vec<_>>();
    let (parts, own) = (words(phrase), words(word));
    let single = parts.len() < 2;
    own.iter().any(|o| {
        // A sign of Chinese is a whole word, and Arabic puts vowels into a root.
        let least = match *o.first().unwrap_or(&' ') as u32 {
            0x3040.. => 1,
            0x590..=0x8ff => o.len().min(2),
            _ => o.len().min(if o.len() > 5 { 4 } else { 3 }),
        };
        parts.iter().any(|p| match () {
            _ if p == o => !single,
            // "Haustür" is made with "Haus", but "carry" is not with "car".
            _ if single => o.len() < p.len() && (least == 1 || p.len() >= o.len() + 3) && p.windows(o.len().min(4)).any(|x| x == &o[..o.len().min(4)]),
            _ => p.len() >= least && p.windows(least).any(|x| o.windows(least).any(|y| x == y)),
        })
    })
}

/// The letters of a text alone, folded.
fn letters(text: &str) -> Vec<char> {
    crate::fold(text).chars().filter(|c| c.is_alphabetic()).collect()
}

/// A word that a sign joins to another one: "Be*tween", "Bel\"fry", "(bru-tal)" are not about
/// "be", "bel" and "bru".
fn syllable(text: &str, at: &std::ops::Range<usize>) -> bool {
    let joint = |c: &char| matches!(c, '-' | '*' | '"' | '·' | '•' | '‧' | '|' | '\'' | '`' | '´');
    let both = |mut to: std::iter::Peekable<&mut dyn Iterator<Item = char>>| to.next_if(joint).is_some() && to.next().is_some_and(is_word);
    both((&mut text[..at.start].chars().rev() as &mut dyn Iterator<Item = char>).peekable()) || both((&mut text[at.end..].chars() as &mut dyn Iterator<Item = char>).peekable())
}

/// Files of plain text cut long lines at some width. A line goes on in the next one if
/// the first word there had no room: "1. A house, a building for people to live / in."
fn no_room(wide: usize, next: &str) -> bool {
    let next = next.trim_start();
    let first = next.split(' ').next().unwrap_or("").chars().count();
    wide + 1 + first > 66 && next.starts_with(|c: char| is_letter(c) || matches!(c, '(' | '"' | '{' | '\'' | '«'))
}
/// Where words are cut to fill the lines, one that is not full ends on purpose.
fn has_room(wide: usize, full: usize, next: &str) -> bool {
    let first = next.split_whitespace().next().unwrap_or("").chars().count();
    wide + 1 + first + 1 < full
}
/// In a text with such lines: a sentence that has not ended.
fn goes_on(line: &str, next: &str) -> bool {
    let next = next.trim_start();
    !line.trim_end().ends_with(['.', ';', ':', '!', '?', '|']) && next.starts_with(|c: char| c.is_lowercase() || matches!(c, '(' | '{' | '.' | ',')) && !is_lettered(next)
}
/// "(a) A hawk", "(2) A harrier".
fn is_lettered(line: &str) -> bool {
    line.trim_start().strip_prefix('(').is_some_and(|t| t.starts_with(|c: char| c.is_ascii_alphanumeric()) && t[1..].starts_with(')'))
}
/// Whether a line of a wrapped text is the last one of its paragraph. Two spaces at the end
/// say so in some files, in others only the next line tells.
fn ends(line: &str, blank: bool, next: &str) -> bool {
    let next = next.trim_start();
    let bare = next.trim_start_matches(|c: char| c.is_ascii_digit());
    // "1.\nGlad"
    let number = !line.contains(is_letter) && !line.trim().is_empty();
    // "2) Glad", and "2: glad", but not "12:30".
    let counted = is_lettered(next) || bare.len() < next.len() && (bare.starts_with(['.', ')', '°']) || bare.starts_with(": "));
    next.is_empty() || (!number && (blank || counted || next.starts_with(['•', '♦', '◊', '■', '▪', '●'])))
}

/// Where the next entries begin in a line, if the file has them at the end of an article: after
/// a gap, or on a line of their own. "The finest hall.   halves. See half."
fn next_entry(line: &str, word: &str, begins: bool) -> Option<usize> {
    if begins && is_next(line.trim_start(), word) {
        return Some(0);
    }
    gaps(line).find(|(_, next)| is_next(next, word)).map(|g| g.0)
}
/// Gaps in the middle of a line with what stands after them.
fn gaps(line: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut from = line.len() - line.trim_start().len();
    std::iter::from_fn(move || {
        let at = from + line.get(from..)?.find("   ")?;
        let next = line[at..].trim_start();
        from = line.len() - next.len();
        Some((at, next))
    })
}
/// Whether the text begins with a word in small letters that comes after this one in the list.
fn is_next(text: &str, word: &str) -> bool {
    let small = |t: &str| t.chars().take_while(|c| is_letter(*c) || *c == '-').flat_map(char::to_lowercase).collect::<String>();
    text.starts_with(char::is_lowercase) && text.chars().next() == word.chars().flat_map(char::to_lowercase).next() && small(text) > word.to_lowercase()
}

/// Tells whether a dictionary has texts with lines cut at some width, by some of its articles.
/// One article is often too short to show it.
#[derive(Default, Debug)]
pub struct Lines {
    /// Lines that break off in the middle of a sentence, and lines wider than any page.
    broken: u32,
    wide: u32,
    /// Lines with a hyphen at the end, which break off in the middle of a word.
    cut: u32,
    /// Small letters after a gap in the middle of a line, and those that begin one of the next
    /// headwords.
    gaps: u32,
    stuck: u32,
}
impl Lines {
    pub fn add(&mut self, html: &str, word: &str) {
        for block in html.split("class=\"pre\"").skip(1) {
            for (_, next) in block.lines().flat_map(gaps).filter(|(_, next)| next.starts_with(char::is_lowercase)) {
                self.gaps += 1;
                self.stuck += is_next(next, word) as u32;
            }
            let (mut width, mut last, mut tag) = (0, ' ', true);
            // After a line of the usual width that broke off, or one that ends with a hyphen.
            let (mut broke, mut hyphen, mut letter) = (false, false, false);
            for c in block.split("</div").next().unwrap_or("").chars() {
                match c {
                    '<' => tag = true,
                    '>' if tag => tag = false,
                    _ if tag => {}
                    '\n' => {
                        self.wide += (width > 90) as u32;
                        broke = (45..=90).contains(&width) && (is_letter(last) || last == ',');
                        hyphen = (20..=90).contains(&width) && last == '-' && letter;
                        width = 0;
                    }
                    _ => {
                        if !c.is_whitespace() {
                            self.broken += (broke && c.is_lowercase()) as u32;
                            self.cut += (hyphen && c.is_lowercase()) as u32;
                            (broke, hyphen) = (false, false);
                        }
                        width += 1;
                        letter = is_letter(last);
                        last = c;
                    }
                }
            }
        }
    }
    pub fn wrapped(&self) -> bool {
        let broken = self.broken + self.cut;
        broken >= 8 && self.wide * 10 <= broken
    }
    /// Whether the next entries stand at the end of articles. In text with wide spaces between
    /// all words some of them begin like that too, but few.
    pub fn stuck(&self) -> bool {
        self.stuck >= 3 && self.stuck * 2 >= self.gaps
    }
    /// Whether words are cut too. Elsewhere one line in fifty has a hyphen at its end, and
    /// that is a part of the word: "twelve-\ntone".
    pub fn cuts(&self) -> bool {
        self.wrapped() && self.cut * 10 >= self.broken
    }
}

/// The innermost of the open elements that is what is looked for. A page has them some dozens
/// deep, and only in a broken one, where nothing is closed, the search would have no end.
fn innermost(stack: &[Open], of: impl Fn(&Open) -> bool) -> Option<usize> {
    let from = stack.len().saturating_sub(400);
    stack[from..].iter().rposition(of).map(|i| from + i)
}

/// The width of the longest line, up to the end of the block or to the first one above `enough`.
fn widest(html: &str, enough: usize) -> usize {
    let (mut widest, mut wide, mut tag) = (0, 0, false);
    let html = &html.as_bytes()[..html.len().min(4000)];
    let end = html.windows(5).position(|w| w == b"</div").unwrap_or(html.len());
    for &b in &html[..end] {
        match b {
            b'<' => tag = true,
            b'>' => tag = false,
            b'\n' => wide = 0,
            // The first byte of a letter.
            _ if !tag && b & 0xc0 != 0x80 => {
                wide += 1;
                widest = widest.max(wide);
                if wide > enough {
                    break;
                }
            }
            _ => {}
        }
    }
    widest
}

#[derive(PartialEq, Clone, Copy)]
enum Shape {
    Inline,
    Block,
    Break,
    Void,
    Raw,
}

/// Names of tags are compared as [`small`] gives them.
fn is(name: &str, of: &[&str]) -> bool {
    of.contains(&name)
}

/// The name of a tag in small letters, if it means something here. Old pages have `<LI>`.
fn small(name: &str) -> &str {
    if !name.bytes().any(|b| b.is_ascii_uppercase()) {
        return name;
    }
    [BREAK, RAW, VOID, BLOCK, BOLD, ITALIC, OTHER].iter().flat_map(|list| *list).find(|n| n.eq_ignore_ascii_case(name)).unwrap_or(&name)
}
const BREAK: &[&str] = &["br", "hr"];
const RAW: &[&str] = &["script", "style", "template", "svg", "audio", "video", "select"];
const VOID: &[&str] = &["img", "input", "link", "meta", "wbr", "source", "col", "embed", "base"];
const BLOCK: &[&str] = &[
    "p", "div", "li", "ul", "ol", "dl", "dt", "dd", "td", "th", "tr", "table", "tbody", "thead", "tfoot", "caption", "blockquote", "h1", "h2", "h3", "h4", "h5", "h6", "section",
    "article", "aside", "header", "footer", "nav", "main", "details", "summary", "figure", "figcaption", "center", "pre", "hgroup", "body", "html", "head", "title", "form", "fieldset",
    "address",
];
/// The level of a heading with a headword. "Ant wren" above the article "wren" is no caption.
const ABOVE: u8 = 9;
const BOLD: &[&str] = &["b", "strong", "th", "dt", "h1", "h2", "h3", "h4", "h5", "h6"];
const ITALIC: &[&str] = &["i", "em", "cite", "dfn", "var"];
const OTHER: &[&str] = &["u", "small", "big", "sup", "sub", "abbr", "acronym", "s", "strike", "code", "tt", "kbd", "mark", "summary", "a", "rt", "rp"];

fn shape(name: &str) -> Shape {
    match () {
        // Most tags are these.
        _ if is(name, &["a", "b", "i", "span", "font", "sup"]) => Shape::Inline,
        _ if is(name, BLOCK) => Shape::Block,
        _ if is(name, BREAK) => Shape::Break,
        _ if is(name, RAW) => Shape::Raw,
        _ if is(name, VOID) => Shape::Void,
        _ => Shape::Inline,
    }
}

/// Where a tag ends: a `>` inside quotes is a part of an attribute.
pub(crate) fn tag_end(tag: &str) -> Option<usize> {
    let mut quote = 0u8;
    for (i, b) in tag.bytes().enumerate() {
        match b {
            b'"' | b'\'' if quote == 0 && i > 0 && tag.as_bytes()[..i].iter().rev().find(|c| !c.is_ascii_whitespace()) == Some(&b'=') => quote = b,
            _ if b == quote && quote != 0 => quote = 0,
            b'>' if quote == 0 => return Some(i),
            _ => {}
        }
    }
    tag.find('>')
}

/// Attributes of a tag, values without quotes and with entities as they are.
pub(crate) fn attributes(text: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut rest = text;
    std::iter::from_fn(move || {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if rest.is_empty() {
            return None;
        }
        let n = rest.find(|c: char| c.is_whitespace() || c == '=' || c == '/').unwrap_or(rest.len()).max(1);
        // The first character may be of several bytes.
        let n = (n..=rest.len()).find(|n| rest.is_char_boundary(*n))?;
        let (key, tail) = rest.split_at(n);
        let Some(value) = tail.trim_start().strip_prefix('=') else {
            rest = tail;
            return Some((key, ""));
        };
        let value = value.trim_start();
        let (value, tail) = match value.chars().next() {
            Some(q @ ('"' | '\'')) => value[1..].split_once(q).unwrap_or((&value[1..], "")),
            _ => value.split_at(value.find(char::is_whitespace).unwrap_or(value.len())),
        };
        rest = tail;
        Some((key, value))
    })
}

/// Any number that differs for different looks.
fn mix(seed: u32, text: &str) -> u32 {
    text.bytes().fold(seed ^ 0x811c9dc5, |h, b| (h ^ b.to_ascii_lowercase() as u32).wrapping_mul(0x01000193)) | 1
}

/// Adds what an element says to the look of the text in it.
fn apply(name: &str, attrs: &str, number: u32, look: &mut Look, indent: &mut u16, links: &mut Vec<String>) {
    // Bold is the same look whatever tag makes it.
    let tag = match () {
        _ if is(name, &["a", "span", "font", "div", "p", "rt", "rp"]) => "",
        _ if is(name, BOLD) => "b",
        _ if is(name, ITALIC) => "i",
        _ if is(name, OTHER) => name,
        _ => "",
    };
    if !tag.is_empty() {
        look.style = mix(look.style, tag);
    }
    if is(name, &["abbr", "acronym"]) && look.role == Role::Text {
        look.role = Role::Label;
    }
    if is(name, &["sup", "rt", "rp", "figcaption"]) {
        look.role = Role::Skip;
    }
    if attrs.is_empty() {
        return;
    }
    let anchor = is(name, &["a"]);
    for (key, value) in attributes(attrs) {
        if value.is_empty() {
            continue;
        }
        if anchor && key.eq_ignore_ascii_case("href") {
            links.push(address(value));
            look.link = links.len() as u32;
            continue;
        }
        let names = ["class", "unbox", "xt", "data-rel", "data-type", "type", "rel"].iter().any(|n| n.eq_ignore_ascii_case(key));
        if names || key.eq_ignore_ascii_case("color") || key.eq_ignore_ascii_case("foreground") || key.eq_ignore_ascii_case("weight") {
            if key.eq_ignore_ascii_case("class") && name == "div" {
                if let Some(n) = value.strip_prefix('m').and_then(|n| n.parse::<u16>().ok()) {
                    *indent += n;
                    continue;
                }
            }
            // "pre" is our own class for articles of plain text.
            if (!anchor || !key.eq_ignore_ascii_case("class")) && value != "pre" {
                look.style = mix(look.style, value);
            }
        } else if key.eq_ignore_ascii_case("style") {
            if ["bold", "color", "italic", "caps"].iter().any(|s| value.contains(s)) {
                look.style = mix(look.style, value);
            }
            if value.replace(' ', "").to_ascii_lowercase().contains("display:none") {
                look.role = Role::Skip;
            }
        }
        if !names {
            continue;
        }
        match class(value) {
            // A reference in a list of synonyms is a synonym.
            Some(Class::Group(Kind::See)) if look.kind.is_some() => {}
            // Synonyms of an idiom are not those of its word.
            Some(Class::Group(kind)) if look.kind == Some(Kind::Phrase) && kind != Kind::Phrase => look.role = Role::Skip,
            Some(Class::Group(kind)) => (look.kind, look.by) = (Some(kind), number),
            Some(Class::Example) => look.role = Role::Example,
            Some(Class::Skip) => look.role = Role::Skip,
            Some(Class::Pos | Class::Label) if is(name, &["table", "ul", "ol", "dl"]) => look.table = true,
            Some(Class::Pos | Class::Label) if look.role == Role::Text => look.role = Role::Label,
            _ => {}
        }
    }
}

/// The headword that a link leads to; empty when it leads elsewhere.
fn address(href: &str) -> String {
    let mut link = href.trim();
    let mut inner = false;
    for scheme in ["entry://", "bword://", "x-dictionary:d:", "mdict://", "dict://"] {
        if link.get(..scheme.len()).is_some_and(|s| s.eq_ignore_ascii_case(scheme)) {
            link = &link[scheme.len()..];
            inner = true;
        }
    }
    if !inner && (link.contains("://") || link.starts_with("javascript:") || link.starts_with("data:") || link.starts_with("mailto:") || link.starts_with("//")) {
        return String::new();
    }
    let link = link.trim_start_matches("./").trim_start_matches('/');
    // "word#sense" and "word?level=2" are places and views of one article.
    let link = link.split(['#', '?']).next().unwrap_or("");
    let mut out = crate::render::url_decode(link);
    if out.contains('&') {
        out = crate::text::plain(&out);
    }
    // Wikis have files and special pages in the same space.
    if out.ends_with(".ogg") || out.ends_with(".mp3") || out.ends_with(".wav") || out.ends_with(".png") || out.ends_with(".jpg") || out.ends_with(".svg") || out.ends_with(".css") || out.ends_with(".js") {
        return String::new();
    }
    out.replace('_', " ").trim().to_string()
}

impl Reader<'_> {
    fn put(&mut self, text: &str, look: Look) {
        let start = self.text.len();
        for c in text.chars() {
            if c.is_whitespace() {
                if !self.text.is_empty() && !self.text.ends_with(' ') {
                    self.text.push(' ');
                }
            } else if !c.is_control() && !matches!(c, '\u{ad}' | '\u{200b}' | '\u{feff}') {
                self.text.push(c);
            }
        }
        if self.text.len() == start {
            return;
        }
        match self.runs.last_mut() {
            Some(r) if r.look == look => r.end = self.text.len(),
            _ => self.runs.push(Run { end: self.text.len(), look }),
        }
    }

    /// Whether the line ends in the middle of a word: "фа-\nйла".
    fn is_half(&self, next: &str) -> bool {
        self.text.strip_suffix('-').is_some_and(|t| t.ends_with(is_letter)) && next.trim_start().starts_with(char::is_lowercase)
    }
    fn drop_hyphen(&mut self) {
        self.text.pop();
        let end = self.text.len();
        while self.runs.len() > 1 && self.runs[self.runs.len() - 2].end >= end {
            self.runs.pop();
        }
        if let Some(run) = self.runs.last_mut() {
            run.end = end;
        }
    }

    fn end_line(&mut self, head: u8, indent: u16) {
        if self.text.trim().is_empty() {
            self.text.clear();
            self.runs.clear();
            return;
        }
        self.line += 1;
        self.facts.lines += 1;
        self.facts.tail = false;
        self.split();
        self.part_captions();
        let atoms = std::mem::take(&mut self.atoms);
        if !atoms.is_empty() {
            self.walk(&atoms, head, indent);
        }
        self.atoms = atoms;
        self.atoms.clear();
        self.text.clear();
        self.runs.clear();
    }

    /// Cuts the line into pieces between commas, brackets and changes of the look.
    fn split(&mut self) {
        let text = self.text.as_str();
        let atoms = &mut self.atoms;
        let known = &mut self.known;
        let (mut from, mut depth) = (0, 0u8);
        let mut before = Sep::End;
        let mut start = 0;
        let mut push = |from: usize, to: usize, look: Look, before: &mut Sep, after: Sep, depth: u8| {
            let part = &text[from..to];
            let (a, b) = (from + part.len() - part.trim_start().len(), from + part.trim_end().len());
            if a < b && text[a..b].contains(|c: char| is_word(c) || is_sign(c)) {
                atoms.push(Atom { from: a, to: b, look, before: *before, after, depth });
                *before = after;
            } else if let (Some(last), true) = (atoms.last_mut(), after != Sep::Look) {
                // Two signs in a row: the stronger one stays, a colon above all: "син.:".
                let stronger = matches!(after, Sep::Stop | Sep::Bracket | Sep::End) && last.after != Sep::Colon || after == Sep::Colon && last.after == Sep::Stop;
                if last.after == Sep::Look || stronger || last.look.role == Role::Skip {
                    last.after = after;
                }
                *before = after;
            } else if after != Sep::Look {
                *before = after;
            }
        };
        // Inside braces, unless they hold more than a word or a phrase.
        let mut braces = false;
        // "{cf. glad}" is no link but a remark in brackets.
        let mut remark = false;
        let closes = |inner: &str| inner.bytes().take(60).position(|b| b == b'}');
        let begins_remark = |inner: &str| {
            let first = closes(inner).and_then(|n| inner[..n].split_once(". ").or(inner[..n].split_once(": ")));
            first.is_some_and(|(first, rest)| first.len() < 20 && rest.contains(is_word) && mark(first).is_some())
        };
        // "{Guy Steele, Jr.}" and "{Canton, or China, matting}" are names, "{red, reddish}" and
        // "{trap, snare, or gin}" are lists.
        let mut is_name = |inner: &str| {
            let parts = || inner.split(',').map(str::trim);
            let joined = |p: &str| p.starts_with("and ") || p.starts_with("& ");
            // Some are not closed: "{Endless, or perpetual, {screw}".
            inner.contains(',') && !inner.contains('{') && (parts().rev().skip(1).any(|p| p.starts_with("or ")) || (known(inner) && (parts().any(joined) || !parts().any(&mut *known))))
        };
        let mut name = 0;
        // Inside a letter that some files write so: "cro[^u]te", "[=a]ge".
        let mut letter = false;
        for (i, run) in self.runs.iter().enumerate() {
            let run = &Run { end: run.end, look: Look { link: if braces { BRACES } else { run.look.link }, ..run.look } };
            let piece = &text[start..run.end];
            let mut chars = piece.char_indices().peekable();
            let mut prev = text[..start].chars().next_back().unwrap_or(' ');
            while let Some((n, c)) = chars.next() {
                let at = start + n;
                let end = at + c.len_utf8();
                let next = chars.peek().map(|c| c.1).or_else(|| text[run.end..].chars().next()).unwrap_or(' ');
                let sep = match c {
                    '[' if letter_in_brackets(&text[end..]) => {
                        letter = true;
                        None
                    }
                    _ if letter => {
                        letter = c != ']';
                        None
                    }
                    _ if at < name => None,
                    // "Adobe Systems, Inc."
                    ',' if after_name(&text[end..]) && begins_big(&text[from..at]) => None,
                    // A digit on both sides is a number, not a list.
                    ',' if prev.is_ascii_digit() && next.is_ascii_digit() => None,
                    ',' | ';' | '、' | '，' | '；' | '،' | '؛' | '|' | '¦' | '•' | '■' | '♦' | '◆' | '▪' | '∙' | '●' | '‖' | '¶' | '□' | '·' if c != '·' || prev == ' ' => Some(Sep::Item),
                    '/' if prev == ' ' && next == ' ' => Some(Sep::Item),
                    // "{news:comp.lang.c}"
                    ':' if braces && next != ' ' => None,
                    ':' | '：' if !next.is_ascii_digit() && next != '/' => Some(Sep::Colon),
                    // "{A. absinthium}"
                    '.' if braces && next != '}' => None,
                    '{' if begins_remark(&text[end..]) => Some(Sep::Bracket),
                    '}' if remark => Some(Sep::Bracket),
                    // "Amp?re": a letter was lost.
                    '!' | '?' if is_letter(prev) && is_letter(next) => None,
                    '。' | '!' | '?' | '！' | '？' => Some(Sep::Stop),
                    '.' if !is_word(next) && next != ',' && next != '.' => (!inside_phrase(&text[from..at], &text[end..])).then_some(Sep::Stop),
                    '—' | '–' if prev == ' ' || next == ' ' => Some(Sep::Dash),
                    '-' if prev == ' ' && next == ' ' || prev == '-' || next == '-' => Some(Sep::Dash),
                    '(' | '[' | '（' | '【' | '〔' | '<' => Some(Sep::Bracket),
                    ')' | ']' | '）' | '】' | '〕' | '>' => Some(Sep::Bracket),
                    _ if is_sign(c) => Some(Sep::Look),
                    _ => None,
                };
                let braced = Look { link: if braces { BRACES } else { run.look.link }, ..run.look };
                if sep.is_none() && (c == '{' || (c == '}' && braces)) {
                    push(from, at, braced, &mut before, Sep::Look, depth);
                    from = end;
                    let inner = closes(&text[end..]).filter(|_| c == '{' && run.look.link == 0).map(|n| &text[end..end + n]);
                    braces = inner.is_some();
                    name = inner.filter(|t| is_name(t)).map_or(0, |t| end + t.len());
                    prev = c;
                    continue;
                }
                if let Some(sep) = sep {
                    push(from, at, braced, &mut before, sep, depth);
                    from = end;
                    match c {
                        '(' | '[' | '（' | '【' | '〔' | '<' | '{' => depth = depth.saturating_add(1),
                        ')' | ']' | '）' | '】' | '〕' | '>' | '}' => depth = depth.saturating_sub(1),
                        _ if is_sign(c) => push(at, end, run.look, &mut before, Sep::Look, depth),
                        _ => {}
                    }
                    if matches!(c, '{' | '}') {
                        remark = c == '{';
                    }
                }
                prev = c;
            }
            // Another look in the middle of a word does not cut it, a link and the end of a group do.
            let next = self.runs.get(i + 1);
            let cuts = next.is_none_or(|n| {
                n.look.link != run.look.link || n.look.role != run.look.role || n.look.by != run.look.by || text[run.end..].starts_with(|c: char| !is_word(c) && !matches!(c, '-' | '\'' | '’')) || text[..run.end].ends_with(|c: char| !is_word(c))
            });
            if cuts {
                push(from, run.end, Look { link: if braces { BRACES } else { run.look.link }, ..run.look }, &mut before, if next.is_none() { Sep::End } else { Sep::Look }, depth);
                from = run.end;
            }
            start = run.end;
        }
        self.deep = depth;
        // "Informal[9]: glad": what is left out has a sign after it that belongs to the word before.
        for i in (1..atoms.len()).rev() {
            if atoms[i].look.role == Role::Skip && atoms[i - 1].look.role != Role::Skip {
                atoms[i - 1].after = atoms[i].after;
            }
        }
    }

    /// A caption does not always begin a line or a sentence: "power grids Synonyms: {…}".
    fn part_captions(&mut self) {
        let mut atoms = Vec::with_capacity(self.atoms.len());
        for (i, a) in self.atoms.iter().copied().enumerate() {
            atoms.push(a);
            if a.after != Sep::Colon || a.look.link > 0 {
                continue;
            }
            let part = &self.text[a.from..a.to];
            let listed = self.atoms.get(i + 1).is_some_and(|n| n.look.link > 0);
            let caption = |text: &str| match mark(text) {
                Some(Mark::Group(kind)) => kind != Kind::Topic && (listed || text.starts_with(char::is_uppercase)),
                Some(Mark::Other | Mark::Note) => text.starts_with(char::is_uppercase),
                Some(Mark::Meaning) | None => false,
            };
            // "Near synonyms" is one caption.
            let Some(at) = part.rmatch_indices(' ').take(2).map(|s| s.0).filter(|at| caption(&part[at + 1..])).last().filter(|_| mark(part).is_none()) else { continue };
            atoms.pop();
            atoms.push(Atom { to: a.from + at, after: Sep::Item, ..a });
            atoms.push(Atom { from: a.from + at + 1, before: Sep::Item, ..a });
        }
        self.atoms = atoms;
    }

    fn walk(&mut self, atoms: &[Atom], head: u8, indent: u16) {
        let text = std::mem::take(&mut self.text);
        let goes_on = self.carry.is_some();
        let had = self.facts.size();
        self.walk_text(&text, atoms, head, indent);
        if !goes_on {
            // "{Marsh hawk}. (Zool.)", and in the next lines "(a) A hawk", "(b) The marsh harrier."
            let part = is_lettered(&text);
            let under = |line: u16| (indent > line || (indent == line && part)) && head == 0;
            self.entry = self.entry.filter(|e| under(e.indent));
            let title = self.title.take().filter(|(_, line)| under(*line));
            if self.entry.is_none_or(|e| !e.longer) {
                let titled = title.is_some();
                let (names, line) = title.unwrap_or_else(|| (self.names(&text, atoms), indent));
                if self.above && head != ABOVE {
                    self.first = names.first().filter(|name| name.contains(' ') && (self.known)(name)).map(|name| crate::fold(name));
                }
                if !titled && !self.above && self.facts.below.len() < 40 {
                    self.facts.below.extend(names.first().filter(|name| !name.contains(' ')).cloned());
                }
                // An article that begins with its word is about that one.
                let own = self.other && names.iter().any(|name| crate::fold(name) == self.own);
                let longer = names.first().is_some_and(|name| self.is_longer(name) || self.is_beside(name));
                if atoms.len() == 1 && !titled {
                    // "{To lay to}" may have its meanings in the next lines. "Layer: {protocol
                    // layer}" is a reference.
                    self.title = (own || longer).then_some((names, line));
                } else if longer || own {
                    if names.len() == 1 && one_by_one(&text, atoms) {
                        self.facts.forget_pieces(&had);
                    }
                    let plain = |a: &Atom| a.depth == 0 && a.look.role == Role::Text && a.look.link == 0 && a.look.style == 0;
                    let said = !titled && atoms.iter().any(|a| plain(a) && !conjunction(&text[a.from..a.to]) && pos(&text[a.from..a.to]).is_none() && a.to - a.from > 2);
                    self.entry = Some(Told { indent: line, longer, known: (self.known)(&names[0]), said });
                    self.facts.inside.push(Entry { names, facts: Facts::default() });
                }
            }
            if self.above && head != ABOVE {
                let begins = start(&text, 200);
                let own = |t: &str| crate::fold(t).strip_prefix(self.own.as_str()).is_some_and(|t| !t.starts_with(is_word));
                // The number may have a line of its own.
                let part = first_part(begins);
                self.above = part == Some("") && !own(begins);
                self.other = !self.above && !own(begins) && !part.is_some_and(own);
            }
        }
        if let Some(e) = self.entry {
            let mut more = self.facts.since(&had);
            // "{Jujube paste}, the jelly of the jujube". What is set deeper, "[1913 Webster] Jujitsu",
            // tells of it only when its own line says nothing.
            if e.said && indent > e.indent {
                more.forget_pieces(&Size::default());
            }
            self.facts.inside.last_mut().unwrap().facts.add(more);
        }
        if self.entry.is_some_and(|e| e.longer && e.known) {
            // "{Green sickness}, chlorosis" does not mean that "green" is that.
            self.facts.forget_pieces(&had);
        }
        if self.entry.is_some_and(|e| e.longer) && self.facts.rels.len() > had.rels {
            // Its links are still links of the article.
            let links: Vec<String> = atoms.iter().filter(|a| a.look.link > 0).map(|a| crate::fold(&self.address(&text, a))).collect();
            for r in self.facts.rels.split_off(had.rels) {
                match r.kind {
                    Kind::Phrase | Kind::Family => self.facts.rels.push(r),
                    _ if links.contains(&crate::fold(&r.word)) => self.facts.links.push(Link { word: r.word, inside: true, after: String::new() }),
                    _ => {}
                }
            }
        }
        self.text = text;
    }

    /// "<b>Head money</b>, a kind of tax": what the line, and those set deeper under it, tell of.
    /// "<b>Dutch leaf</b>, or <b>Dutch gold</b>" has two names, but "<b>Adiabatic line</b> or
    /// <b>curve</b>" only a half of the second one.
    fn names(&mut self, text: &str, atoms: &[Atom]) -> Vec<String> {
        let Some(a) = atoms.first().filter(|a| a.look.link > 0 || a.look.style != 0) else { return vec![] };
        // What it is has to follow: "<b>Dutch leaf</b>, or <b>Dutch gold</b>, a kind of brass", or
        // stands in the next lines. After a definition may stand a link, or a list that has a
        // class of its own.
        let same = |b: &Atom| (b.look.link > 0, b.look.style) == (a.look.link > 0, a.look.style) || conjunction(&text[b.from..b.to]);
        let told = atoms.iter().find(|b| !same(b)).map_or(atoms.len() == 1, |b| b.look.link == 0 && b.look.kind.is_none());
        // And the phrase is all that looks so, not the beginning of a quote.
        let whole = a.look.link > 0 || self.runs.iter().find(|r| r.end >= a.to).is_none_or(|r| !text[a.to..r.end].contains(is_letter));
        if !told || !whole || a.depth > 0 || a.look.role != Role::Text || a.look.kind.is_some() || self.section.is_some() || a.to - a.from > 100 {
            return vec![];
        }
        // "{Marsh St. John's-wort}" is one name, though a full stop is in it.
        let links = &self.links;
        let name = |a: &Atom| {
            let part = &text[a.from..a.to];
            let link = links.get((a.look.link as usize).wrapping_sub(1)).filter(|l| l.strip_prefix(part).is_some_and(|l| l.starts_with(". ")));
            link.map_or(part, |l| l.as_str()).to_string()
        };
        let mut names = vec![name(a)];
        // "<b>See glad</b> [web]", but "{Ant bird}, a bird that lives on ants".
        if names[0].split(' ').next().is_some_and(|w| mark(w).is_some()) && !(a.look.link > 0 && (self.known)(&names[0])) {
            return vec![];
        }
        for pair in atoms.windows(2).take_while(|p| same(&p[1])).take(LISTED) {
            let [b, c] = pair else { break };
            if c.look.link > 0 || c.look.style != 0 {
                let gap = &text[b.to..c.from];
                let after_or = either(gap.trim_matches([' ', ','])) || either(&text[b.from..b.to]);
                let comma = gap.contains(',') || text[..b.from].trim_end().ends_with(',');
                if after_or && comma && text[c.from..c.to].contains(' ') && c.to - c.from <= 100 {
                    names.push(name(c));
                }
            }
        }
        names
    }

    /// A phrase with the word.
    fn is_longer(&self, phrase: &str) -> bool {
        let phrase = crate::fold(phrase);
        // "Hold something over" is "hold over".
        let any = |w: &str| labels::article(w) || is_object(w) || labels::anything(w) || w == "somebody";
        let words = |s: &str| s.split(' ').filter(|w| !any(w)).map(str::to_string).collect::<Vec<_>>();
        let (parts, own) = (words(&phrase), words(&self.own));
        // Longer ones are sentences: examples. And words of one root are in definitions:
        // "a building where things are stored" is no phrase with "storehouse".
        (own.len() + 1..=6.max(own.len() + 1)).contains(&parts.len()) && !own.is_empty() && own.iter().all(|o| parts.iter().any(|p| is_form(p, o)))
    }

    /// Some files cut long articles, and the second half of "white" begins with a phrase: "{White
    /// elm}, a tree" is followed by "{White ensign}" and by all the others.
    fn is_beside(&mut self, phrase: &str) -> bool {
        let Some(first) = &self.first else { return false };
        let key = crate::fold(phrase);
        let shared = |w: &str| first.split(' ').any(|f| is_form(w, f));
        let some = key.split(' ').any(|w| w.chars().count() > 2 && !labels::article(w) && shared(w));
        some && key != self.own && !key.split(' ').all(shared) && (self.known)(phrase)
    }

    /// "ЧЕПРАК см. чапрак": the word of the article and a caption, with nothing between them.
    fn own_before_caption(&self, text: &str, atoms: &[Atom]) -> Option<Vec<Atom>> {
        let a = atoms.first().filter(|a| self.line <= 3 && a.look.link == 0)?;
        let part = &text[a.from..a.to];
        let words = self.own.split(' ').count();
        let (at, _) = part.match_indices(' ').nth(words - 1)?;
        let rest = part[at..].trim_start();
        // "You see red" is a phrase.
        let told = labels::lead(rest).is_some_and(|(_, name, _)| name.contains(['.', ' ']) || name.starts_with(char::is_uppercase));
        if !(told || (mark(rest).is_some() && matches!(a.after, Sep::Stop | Sep::Colon))) || crate::fold(&part[..at]) != self.own {
            return None;
        }
        let mut all = atoms.to_vec();
        all[0].from = a.to - rest.len();
        all[0].before = Sep::Item;
        all.insert(0, Atom { to: a.from + at, after: Sep::Item, ..*a });
        Some(all)
    }

    fn walk_text(&mut self, text: &str, atoms: &[Atom], head: u8, indent: u16) {
        let split = self.own_before_caption(text, atoms);
        let atoms = split.as_deref().unwrap_or(atoms);
        let visible = |a: &&Atom| a.look.role != Role::Skip;
        let first = match atoms.iter().find(visible) {
            Some(a) => a,
            None => return,
        };
        let last = atoms.iter().rev().find(visible).unwrap();
        let whole = &text[first.from..last.to];
        let linked = atoms.iter().any(|a| a.look.link > 0);
        let bare = atoms.iter().any(|a| a.depth == 0 && a.look.role == Role::Text);

        // A caption on a line of its own.
        let one_look = atoms.iter().filter(visible).all(|a| a.look.style == first.look.style);
        let colon = matches!(last.after, Sep::Colon);
        if whole.len() < 90 && !linked && head == 0 {
            // "Synonyme de citharède" is a whole definition.
            if let Some((kind, words)) = self.told(whole, &text[last.to..], kind_of(first)) {
                self.gather(text, atoms);
                self.sense += 1;
                let sense = self.sense;
                self.facts.rels.extend(words.into_iter().map(|word| Rel { kind, word, sense }));
                return;
            }
        }
        if whole.len() < 90 && (!linked || head > 0) && head != ABOVE {
            // "Nothing found? Similar words:"
            let said = self.mark(whole).or_else(|| self.mark(whole.rsplit_once("? ")?.1));
            // Where nothing marks it, "opposite" is a translation, and "Synonyms" a caption.
            let titled = |k: Kind| k != Kind::See && whole.chars().count() >= 5 && !whole.starts_with(char::is_lowercase);
            let captive = head > 0 || colon || (one_look && first.look.style != 0) || matches!(said, Some(Mark::Group(k)) if titled(k));
            if captive {
                match said {
                    // "noun" and "phrase" under a word are its part of speech, and so is
                    // "(expressions (phrases, clauses, etc.))".
                    Some(Mark::Group(Kind::Phrase)) if !colon && head == 0 && (first.depth > 0 || (pos(whole).is_some() && !whole.ends_with('s'))) => {}
                    // So are "v:" and "ср." above the meanings, though "v. dom" and "ср.:" lead on.
                    Some(Mark::Group(Kind::See)) if head == 0 && !(colon && whole.len() > 1) && pos(whole).is_some() => {}
                    Some(Mark::Group(kind)) => {
                        self.section = Some(Section { kind: Some(kind), level: head, style: first.look.style, indent, lines: 0, numbered: false, inner: false });
                        self.carry = None;
                        return;
                    }
                    Some(Mark::Other | Mark::Note) => {
                        self.section = Some(Section { kind: None, level: head, style: first.look.style, indent, lines: 0, numbered: false, inner: false });
                        self.carry = None;
                        return;
                    }
                    Some(Mark::Meaning) => {
                        (self.section, self.carry) = (None, None);
                        return;
                    }
                    None => {
                        let closes = self.section.as_ref().is_some_and(|s| if s.level > 0 { head > 0 && head <= s.level } else { head > 0 || (first.look.style == s.style && s.style != 0) || (colon && s.style == 0) });
                        if closes {
                            self.section = None;
                            self.carry = None;
                        }
                    }
                }
            }
        }
        if head > 0 {
            return;
        }

        self.gather(text, atoms);
        // Does the line belong to the open caption?
        let numbered = whole.starts_with(|c: char| c.is_ascii_digit()) || whole.starts_with('[');
        let mut base = None;
        let mut quiet = false;
        if let Some(s) = &mut self.section {
            let mut stays = true;
            if s.level == 0 {
                if indent < s.indent {
                    stays = false;
                } else if indent == s.indent && s.lines > 0 {
                    // Lines on the level of the caption: only while they look alike.
                    stays = !s.inner && s.numbered == numbered && (numbered || lead(text, atoms));
                }
            }
            if stays {
                if s.lines == 0 {
                    s.numbered = numbered;
                }
                s.lines += 1;
                s.inner |= indent > s.indent;
                base = s.kind;
                quiet = s.kind.is_none();
            } else {
                self.section = None;
            }
        }
        if quiet {
            // Translations, examples, sources: not about words close to this one.
            self.carry = None;
            return;
        }

        self.sense += 1;
        let before = self.facts.rels.len();
        let own = if self.line <= 3 { self.own_pieces(text, atoms) } else { 0 };
        let mut taken: Vec<bool> = (0..atoms.len()).map(|i| i < own).collect();
        // Where the text after the headword begins.
        let start = atoms.get(own).map_or(0, |a| a.from);
        let mut scope = self.carry.take();
        // Long pieces are sentences: a list does not go on after one.
        let mut prose = false;
        let mut found_here = self.facts.rels.len();
        // How many words were found before the last semicolon or mark.
        let mut since = found_here;
        let mut i = own;
        let mut only_links = linked;
        // The line told the part of speech: "dog, v. [p. p. dogged; vb. n. dogging]".
        let mut named = false;
        // The rest of the line is a note.
        let mut note = false;
        let mut extra = 0;
        // Where the first list begins: "Lively, nimble. See spry." has its meanings before it.
        let mut lists = atoms.len();
        // Where the list, or what goes on after a mark, begins.
        let mut begin = own;
        let commas = atoms.iter().any(|a| a.after == Sep::Item);
        while i < atoms.len() {
            let a = atoms[i];
            i += 1;
            let part = &text[a.from..a.to];
            if matches!(a.look.role, Role::Skip | Role::Example) {
                continue;
            }
            taken[i - 1] = true;
            if i >= 2 && text[atoms[i - 2].to..a.from].contains([';', '；', '؛']) {
                since = self.facts.rels.len();
            }
            // "[cf. Dan. jordnöd] (Bot.)": the bracket ends, and another one begins.
            let left = |s: &Scope| a.depth < s.depth || (i >= 2 && s.depth > 0 && s.at < a.from && lowest(&text[atoms[i - 2].to..a.from], atoms[i - 2].depth) < s.depth);
            // "See <a>glad</a>, adj. <a>Merry</a>" goes on after its abbreviation.
            let over = |s: &Scope| s.tight && s.kind != Some(Kind::See) && a.before == Sep::Stop;
            if scope.as_ref().is_some_and(|s| left(s) || over(s)) {
                scope = None;
            }
            let next = atoms.get(i);
            let next_link = a.after == Sep::Look && next.is_some_and(|n| n.look.link > 0);

            if a.look.link == 0 {
                // "1. = glad": the whole meaning is a sign and a word.
                if let Some((kind, words)) = self.signed(text, atoms, i - 1) {
                    self.sense += 1;
                    let sense = self.sense;
                    self.facts.rels.extend(words.into_iter().map(|word| Rel { kind, word, sense }));
                    taken[i] = true;
                    i += 1;
                    found_here = self.facts.rels.len();
                    continue;
                }
                // "The same as glad", "dim. of house": a definition that is another word.
                if let Some((kind, words, to)) = self.formula(text, atoms, i - 1) {
                    self.tag(part);
                    self.sense += 1;
                    let sense = self.sense;
                    self.facts.rels.extend(words.into_iter().map(|word| Rel { kind, word, sense }));
                    taken[i - 1..to].iter_mut().for_each(|t| *t = true);
                    i = to;
                    found_here = self.facts.rels.len();
                    continue;
                }
                // A caption inside the line.
                if let Some(kind) = self.caption(text, atoms, i - 1, next_link) {
                    let kind = kind.filter(|k| *k != Kind::See || !of_origin(&text[start..a.from]));
                    if kind.is_none() && base.is_some() && a.after == Sep::Colon {
                        // "Dated, note: glad" in a list of synonyms: a mark of what follows.
                        self.facts.rels.truncate(since);
                        continue;
                    }
                    scope = Some(Scope { kind, at: a.from, depth: a.depth, tight: a.after != Sep::Colon && next_link && a.look.style == 0 && matches!(kind, Some(Kind::See | Kind::Syn | Kind::Ant)), listed: a.after == Sep::Colon });
                    begin = i;
                    lists = lists.min(i - 1);
                    prose = false;
                    self.sense += 1;
                    if kind == Some(Kind::Syn) {
                        self.synonyms = self.line;
                    }
                    if a.after == Sep::Colon {
                        note = kind.is_none() && matches!(mark(part), Some(Mark::Note));
                        if note {
                            self.compared(text, &atoms[i..]);
                        }
                    }
                    found_here = self.facts.rels.len();
                    since = found_here;
                    continue;
                }
                // `<span class="see">compare <b>…`: with no word after it a caption is not one either.
                if a.look.kind.is_some_and(|k| matches!(self.mark(part), Some(Mark::Group(own)) if own == k)) {
                    continue;
                }
                let starts = matches!(a.before, Sep::Stop | Sep::Bracket | Sep::End | Sep::Dash | Sep::Item | Sep::Colon);
                if let Some((kind, words, to)) = self.set_off(text, atoms, i - 1).filter(|_| starts && scope.is_none()) {
                    let before = &text[start..a.from];
                    if !(kind == Kind::See && (of_origin(before) || self.of_phrase(before, &words[0]))) {
                        let sense = self.sense;
                        self.facts.rels.extend(words.into_iter().map(|word| Rel { kind, word, sense }));
                    }
                    taken[i..to].iter_mut().for_each(|t| *t = true);
                    lists = lists.min(i - 1);
                    i = to;
                    continue;
                }
                // "SYN glad, merry; ANT sad": such captions have a list after them.
                let capital = |p: &(&str, &str)| p.0.chars().count() <= 4 && (i == 1 || !p.0.contains(char::is_lowercase));
                let short = matches!(part.split_once(' ').filter(capital).and_then(|p| mark(p.0)), Some(Mark::Group(Kind::Syn | Kind::Ant)));
                if starts && !broken(text, &a) && !cites(text, &a) && !matches!(a.after, Sep::Look | Sep::Colon) && (scope.is_none() || short) {
                    if let Some((kind, mut words)) = self.told(part, &text[a.to..], a.look.kind) {
                        lists = lists.min(i - 1);
                        let before = &text[start..a.from];
                        let sense = self.sense;
                        if kind == Kind::See && (of_origin(before) || words.first().is_some_and(|w| self.of_phrase(before, w))) {
                            words.clear();
                        } else if short {
                            scope = (a.after == Sep::Item).then_some(Scope { kind: Some(kind), at: a.from, depth: a.depth, tight: false, listed: false });
                            (begin, prose) = (i, false);
                        } else if let [first] = &words[..] {
                            let apart = self.taken_apart(text, atoms, i - 1, first).filter(|_| kind == Kind::See);
                            if let Some((all, to)) = apart.or_else(|| self.listed_after(text, atoms, i - 1, kind, first)) {
                                taken[i..to].iter_mut().for_each(|t| *t = true);
                                (words, i) = (all, to);
                            }
                        }
                        self.facts.rels.extend(words.into_iter().map(|word| Rel { kind, word, sense }));
                        continue;
                    }
                }
                let bracketed = in_brackets(text, &a);
                if a.look.kind.is_some() && part.split_whitespace().nth(ITEM).is_some() {
                    self.shut = a.look.by;
                }
                if a.look.role == Role::Label || (a.look.style != 0 && pos(part).is_some()) || bracketed {
                    // Far from the word such letters are initials and numbers of volumes.
                    if (self.line <= 4 || i == 1) && !(bracketed && named) {
                        self.tag(part);
                    }
                    continue;
                }
                if let Some(mark) = self.plain_mark(text, atoms, i - 1, named) {
                    self.tag(mark);
                    named = true;
                    continue;
                }
                // "_colloq. glad"
                if part.starts_with('_') && !part.contains(' ') && text[a.to..].starts_with('.') {
                    continue;
                }
            }

            let kind = a.look.kind.or(match &scope {
                Some(s) => s.kind,
                None => base,
            });
            let shut = scope.as_ref().map_or(note, |s| s.kind.is_none()) && a.look.kind.is_none();
            if shut {
                if note && a.look.link > 0 && !a.look.table && !is_power(part, a.look.link) {
                    let word = self.link(text, &a);
                    self.facts.links.extend(word.map(|word| Link { word, inside: true, after: String::new() }));
                }
                continue;
            }
            // Marks stand before their words, and a list may have some: "colloq.: glad".
            if let Some(to) = label(text, atoms, i - 1).filter(|_| kind.is_some() && (kind != Some(Kind::See) || a.look.style != 0)) {
                taken[i - 1..to].iter_mut().for_each(|t| *t = true);
                (i, begin) = (to, to);
                // "Colloq., dated: glad" on a line of its own.
                if a.look.style == 0 && scope.is_none() {
                    self.facts.rels.truncate(since);
                }
                since = self.facts.rels.len();
                continue;
            }
            // "<i><a>colloq.</a>, <a>dated</a>:</i> a house": marks are links in some wikis.
            if let Some(to) = label(text, atoms, i - 1).filter(|_| kind.is_none() && a.look.link > 0 && a.look.link != BRACES && a.look.style != 0) {
                i = to;
                continue;
            }
            if a.look.link > 0 {
                // "{content(p)}": a letter there is a mark.
                if a.look.link == BRACES && a.depth > 0 && part.chars().count() == 1 {
                    continue;
                }
                // "Glad (slang of <a>sailors</a>)" in a list on lines of its own.
                if a.depth > 0 && a.look.kind.is_none() && scope.is_none() && base.is_some() && bare {
                    continue;
                }
                let target = self.address(text, &a);
                if kind == Some(Kind::Topic) {
                    self.subject(&target, part);
                    continue;
                }
                let unfolded = self.unfold(text, atoms, i - 1);
                if let Some(kind) = kind.filter(|k| !matches!(k, Kind::See | Kind::Phrase) && a.look.link != BRACES && unfolded.is_none()) {
                    if let Some((to, word)) = self.phrase(text, atoms, i - 1, begin, commas, kind) {
                        taken[i - 1..to].iter_mut().for_each(|t| *t = true);
                        (i, begin) = (to, to);
                        self.facts.rels.extend(word.map(|word| Rel { kind, word, sense: self.sense }));
                        if scope.as_ref().is_some_and(|s| s.tight) {
                            found_here = self.facts.rels.len();
                        }
                        continue;
                    }
                }
                let n = i - 1;
                let words = match unfolded {
                    Some((to, words)) => {
                        i = to;
                        words
                    }
                    None if !self.stands_alone(text, atoms, n) => vec![],
                    // "{merry, or glad}"
                    None => {
                        let last = part.split_once(' ').filter(|p| a.before == Sep::Item && conjunction(p.0)).map(|p| p.1);
                        self.target(&target, last.unwrap_or(part)).into_iter().collect()
                    }
                };
                // Where a reference leads to no headword it may be a translation.
                let told = kind.is_some_and(|k| k != Kind::See || !words.is_empty());
                taken[n..i].iter_mut().for_each(|t| *t = told);
                for word in words {
                    let phrase = kind == Some(Kind::See) && scope.as_ref().is_some_and(|s| s.at >= start && self.of_phrase(&text[start..s.at], &word));
                    match kind {
                        Some(_) if phrase => self.facts.links.push(Link { word, inside: true, after: String::new() }),
                        Some(kind) => self.facts.rels.push(Rel { kind, word, sense: self.sense }),
                        // What leads out of the dictionary is no word of it, unless a caption says so.
                        None if a.look.table || target.is_empty() || is_power(part, a.look.link) => {}
                        None if self.names_form(text, atoms, n, &word) => {}
                        None => {
                            let inside = in_sentence(atoms, n);
                            let after = if self.facts.links.len() < 12 { last_words(&text[..a.from]) } else { String::new() };
                            self.facts.links.push(Link { word, inside, after });
                        }
                    }
                }
                // "A happy mood; gladness. See <a>joy</a>" has a meaning before its reference.
                if scope.as_ref().is_some_and(|s| s.tight) {
                    found_here = self.facts.rels.len();
                }
                continue;
            }
            if let Some(s) = &scope {
                // "Called also <a>glad</a>, or the <a>merry</a>".
                if s.tight && !part.split(' ').all(|w| conjunction(w) || labels::article(w)) {
                    // "See <a>Grain weevil</a>, under <a>Weevil</a>": where that one is told of.
                    if let Some(place) = next.filter(|n| s.kind == Some(Kind::See) && n.look.link > 0 && labels::under(part)) {
                        let word = self.link(text, place);
                        self.facts.links.extend(word.map(|word| Link { word, inside: true, after: String::new() }));
                        taken[i] = true;
                        i += 1;
                    }
                    scope = None;
                    continue;
                }
            }
            let Some(kind) = kind else {
                taken[i - 1] = false;
                extra += part.split_whitespace().count();
                only_links = only_links && extra <= 6;
                continue;
            };
            if (prose && a.look.kind.is_none()) || (a.look.kind.is_some() && self.shut == a.look.by) {
                continue;
            }
            if kind == Kind::Topic {
                self.subject("", part);
                continue;
            }
            // "Syn.: obs. gladsome": the list goes on after such a mark, but not in "cf. also Goth. glad".
            let word = joined(part);
            let foreign = kind == Kind::See && word.starts_with(char::is_uppercase);
            // "[Cf. It. Gesuita]": languages have short names, and a remark on the origin is in brackets.
            let origin = kind == Kind::See && a.depth > 0 && word.chars().count() <= 5;
            let goes_on = |n: &&Atom| {
                let caption = || captioned(&text[n.from..n.to]);
                let lower = n.depth == a.depth && text[n.from..].starts_with(char::is_lowercase);
                (lower && (foreign || conjunction(part) || !caption())) || (origin && n.depth >= a.depth && !caption())
            };
            let after = next.filter(|_| !word.contains(' ') && (a.after == Sep::Stop || origin) && text[a.to..].starts_with('.')).filter(goes_on);
            // "См. калибр. калиберный", "Syn.: quick, swift. usu. with at".
            if after.is_some_and(|n| !self.is_whole(word) || (kind != Kind::See && self.item(&text[n.from..n.to]).is_some())) {
                if foreign {
                    scope = None;
                } else if matches!(mark(part), Some(Mark::Group(other @ (Kind::Syn | Kind::Ant))) if other != kind) {
                    // "Glad, ant. sad": nobody knows what the rest is.
                    scope = Some(Scope { kind: None, at: a.from, depth: a.depth, tight: false, listed: false });
                }
                continue;
            }
            // "Mephitic air <i>(old)</i> or <i>(history)</i>".
            let joins = !matches!(a.before, Sep::Item | Sep::Colon | Sep::End) || !matches!(a.after, Sep::Item | Sep::Stop | Sep::End);
            let link_before = i >= 2 && atoms[i - 2].look.link > 0;
            // "<a>Glad</a>, and, less often, <a>merry</a>".
            if (joins || link_before) && a.look.kind.is_none() && conjunction(part) {
                continue;
            }
            // "and" between two links, "the" before one.
            if a.look.kind.is_none() && (next_link || (a.before == Sep::Look && link_before)) {
                continue;
            }
            // "<a>ire</a> – to go" explains the word.
            if a.before == Sep::Dash && link_before && atoms[i - 2].look.link != BRACES && kind != Kind::See {
                continue;
            }
            // "Rich, a home — a full cup, wealthy": the sign is a part of the phrase.
            let comma = |at: usize| text[at..].trim_start().starts_with(',');
            if a.after == Sep::Dash && i >= 2 && comma(atoms[i - 2].to) && next.is_some_and(|n| comma(n.to)) {
                let word = self.item(&text[a.from..atoms[i].to]);
                self.facts.rels.extend(word.map(|word| Rel { kind, word, sense: self.sense }));
                i += 1;
                continue;
            }
            // Pieces of one phrase that only look different. No headword is longer than that.
            let mut j = i;
            while atoms[j - 1].after == Sep::Look && atoms[j - 1].to - a.from <= 100 && atoms.get(j).is_some_and(|n| n.look.link == 0 && n.look.role == a.look.role) {
                j += 1;
            }
            if j > i {
                let joined = &text[a.from..atoms[j - 1].to];
                if let Some(word) = self.item(joined) {
                    self.facts.rels.push(Rel { kind, word, sense: self.sense });
                    i = j;
                    if atoms[j - 1].after == Sep::Stop {
                        scope = None;
                        prose = true;
                    }
                    continue;
                }
            }
            let enumerator = part.len() <= 3 && part.chars().all(|c| c.is_ascii_digit());
            if enumerator || (part.chars().count() == 1 && a.after == Sep::Bracket) {
                self.sense += 1;
                continue;
            }
            let count = labels::numbered(part, kind == Kind::See).unwrap_or(part).split_whitespace().filter(|w| !w.starts_with(|c: char| c.is_ascii_digit())).count();
            if count > ITEM {
                prose = true;
                if scope.is_some() && a.look.kind.is_none() {
                    scope = Some(Scope { kind: None, at: a.from, depth: a.depth, tight: false, listed: false });
                }
                continue;
            }
            if kind == Kind::See && a.look.link == 0 && cites(text, &a) {
                scope = None;
                prose = true;
                continue;
            }
            // "See below", "see <a>glad</a>; also, illustrations of <a>merry</a>".
            let place = |at: usize| writing(&text[at..]) == writing(word) && labels::elsewhere(word, &text[a.to..]);
            if kind == Kind::See && scope.as_ref().is_some_and(|s| !s.listed && place(s.at)) {
                taken[i - 1] = true;
                scope = scope.filter(|_| labels::also(word));
                continue;
            }
            // "Voy. CRAPAUDINE, plante": what that is.
            if kind == Kind::See && a.look.link == 0 && part.starts_with(char::is_lowercase) && self.facts.rels[found_here..].last().is_some_and(|r| in_capitals(&r.word)) {
                continue;
            }
            if a.depth == 0 || a.look.kind.is_some() || scope.as_ref().is_some_and(|s| s.depth >= a.depth) {
                let mut words = self.items(kind, part, false);
                // "Glad, merry, and sad.", but not "or simply, sad".
                if words.is_empty() && (a.after != Sep::Item || next.is_some_and(|n| joined(&text[n.from..n.to]).len() < n.to - n.from)) {
                    words = self.items(kind, joined(part), false);
                }
                for word in words {
                    if kind == Kind::See && scope.as_ref().is_some_and(|s| s.at >= start && self.of_phrase(&text[start..s.at], &word)) {
                        continue;
                    }
                    // Proverbs are sentences: a word between two commas there is not a phrase.
                    if kind != Kind::Phrase || word.contains(' ') || a.look.kind.is_some() {
                        self.facts.rels.push(Rel { kind, word, sense: self.sense });
                    }
                }
            }
            if a.after == Sep::Stop && a.look.kind.is_none() {
                prose = true;
                if scope.is_some() {
                    scope = None;
                }
            }
        }
        // "Types: an assassination, rescue, suicide attempt": words that go before this one.
        let goes_with = |a: &Atom| crate::fold(&text[a.from..a.to]).strip_prefix(self.own.as_str()).is_some_and(|end| end.len() <= 2);
        if matches!(base, Some(Kind::Narrower | Kind::Broader)) && atoms.len() > 2 && atoms.last().is_some_and(goes_with) && atoms[..atoms.len() - 1].iter().all(|a| a.after == Sep::Look) {
            self.facts.rels.truncate(before);
        }
        if only_links {
            self.facts.link_lines += 1;
        }
        // "Syn: glad, merry," goes on in the next line.
        let open = text.trim_end().ends_with([',', ';']);
        let deep = self.deep;
        self.carry = scope.filter(|s| s.kind.is_some() && !s.tight && (open || (s.depth > 0 && deep >= s.depth))).map(|s| Scope { at: 0, ..s });
        if base.is_none() {
            let listed = self.facts.rels.len() > found_here;
            if listed {
                taken[lists..].iter_mut().for_each(|t| *t = true);
            }
            if (!listed || (own + 1..atoms.len()).contains(&lists)) && !self.is_example(text) {
                self.pieces(text, atoms, &taken, indent, listed);
            }
        }
    }

    /// "<a>Out</a> of the <a>house</a>", "<a>biological</a> father": in some wikis each word
    /// of a list is a link to its own page, and what the list names is the phrase. Answers
    /// where it ends, and the phrase if there is an article for it. `begin`: the first piece
    /// that may belong to it. `commas`: the line has some.
    fn phrase(&mut self, text: &str, atoms: &[Atom], n: usize, begin: usize, commas: bool, kind: Kind) -> Option<(usize, Option<String>)> {
        /// Pieces on either side of a link that are looked at.
        const FAR: usize = 10;
        let link = &atoms[n];
        let own = |a: &Atom| self.is_own(&text[a.from..a.to]);
        // "Glad <i>colloq.</i>", "glad adj.", "glad 1": such pieces are marks.
        let mark = |a: &Atom| {
            let part = &text[a.from..a.to];
            let short = !part.contains(' ') && text[a.to..].starts_with('.');
            a.look.link == 0 && !own(a) && (a.look.style != link.look.style || short || !part.contains(is_letter) || pos(part).is_some())
        };
        let goes = |i: usize| {
            let (a, b) = (&atoms[i], &atoms[i + 1]);
            let fits = |x: &Atom| x.look.role == link.look.role && x.look.by == link.look.by && x.look.link != BRACES && x.depth == link.depth && !mark(x);
            // "glad/merry" are two words.
            let close = text[a.to..b.from].chars().all(|c| c.is_whitespace() || matches!(c, '\'' | '’' | '-'));
            let slash = text[a.from..a.to].ends_with('/') || text[b.from..b.to].starts_with('/');
            a.after == Sep::Look && close && !slash && fits(a) && fits(b)
        };
        let from = (begin.min(n)..n).rev().take(FAR).take_while(|i| goes(*i)).last().unwrap_or(n);
        let to = (n..atoms.len() - 1).take(FAR).take_while(|i| goes(*i)).last().map_or(n, |i| i + 1);
        if from == to {
            return None;
        }
        // A list may do without commas, though none was met that does.
        let named = |a: &Atom| a.look.link > 0 && self.links[a.look.link as usize - 1] == text[a.from..a.to];
        if to - from >= 2 && !commas && atoms[from..=to].iter().all(named) {
            return None;
        }
        if let Some(word) = self.item(&text[atoms[from].from..atoms[to].to]) {
            return Some((to + 1, Some(word)));
        }
        // "House and yard": two words of the list.
        let and = |i: &usize| atoms[*i].look.link == 0 && conjunction(&text[atoms[*i].from..atoms[*i].to]);
        let from = (from..n).rev().find(and).map_or(from, |i| i + 1);
        let to = (n..=to).find(and).unwrap_or(to + 1);
        // "<a>sich</a> <a>freuen</a>", "the <a>house</a>".
        let last = &atoms[to - 1];
        let mut before = (from..to - 1).flat_map(|i| text[atoms[i].from..atoms[i].to].split_whitespace());
        let small = before.clone().all(labels::article);
        // A barrel organ is a "<a>mechanisches</a> <a>Musikinstrument</a>", so it is an instrument.
        let capital = |w: &str| w.starts_with(char::is_uppercase);
        let thing = kind == Kind::Broader && capital(&text[last.from..last.to]) && !before.any(capital);
        let target = ((small || thing) && last.look.link > 0).then(|| self.links[last.look.link as usize - 1].clone());
        Some((to, target.and_then(|t| self.target(&t, &text[last.from..last.to]))))
    }

    /// Keeps the words of a line, if there are not enough of them yet.
    fn gather(&mut self, text: &str, atoms: &[Atom]) {
        if self.facts.words.len() < self.gather {
            for a in atoms.iter().filter(|a| a.look.role == Role::Text) {
                let text = &text[a.from..a.to];
                self.facts.words.extend(crate::fulltext::words(text).filter(|w| !syllable(text, &w.1)).map(|w| w.0));
            }
        }
    }

    /// Whether the piece `n` of a line is a caption: a group, or `Some(None)` for any other.
    fn caption(&mut self, text: &str, atoms: &[Atom], n: usize, next_link: bool) -> Option<Option<Kind>> {
        let a = &atoms[n];
        let part = &text[a.from..a.to];
        if part.len() > 90 {
            return None;
        }
        let starts = n == 0 || matches!(a.before, Sep::Stop | Sep::Bracket | Sep::End | Sep::Dash | Sep::Item | Sep::Colon);
        // A caption without a colon does not look like the list after it.
        let after = atoms.get(n + 1);
        let apart = (a.look.style != 0 || a.look.role == Role::Label) && !matches!(a.after, Sep::Item | Sep::End) && after.is_none_or(|b| b.look.style != a.look.style || b.look.link > 0);
        // Most pieces of a line cannot be captions, whatever they say.
        if !(a.after == Sep::Colon || next_link || apart || (matches!(a.after, Sep::Stop | Sep::Dash) && (n == 0 || (starts && part.chars().count() <= 4)))) {
            return None;
        }
        // "Same as the <a>house</a>".
        let bare = || part.rsplit_once(' ').filter(|p| next_link && labels::article(p.1)).and_then(|p| self.mark(p.0));
        let kind = match self.mark(part).or_else(bare) {
            Some(Mark::Group(kind)) => kind,
            Some(Mark::Other | Mark::Note) => return (a.after == Sep::Colon || (apart && a.before != Sep::Look)).then_some(None),
            Some(Mark::Meaning) | None => return None,
        };
        let dotted = a.after == Sep::Colon || part.ends_with('.') || text[a.to..].starts_with('.');
        if !dotted && labels::is_word_too(part) {
            return None;
        }
        // "Of the genus <a>Plasmodium</a> (syn. <a>Haematozoon</a>)": the other name of another word.
        let beside = |b: &Atom| text[b.to..a.from].chars().all(|c| c.is_whitespace() || matches!(c, '}' | '(' | '['));
        let of_link = |b: &Atom| b.look.link > 0 && b.before == Sep::Look && b.depth < a.depth && beside(b) && !self.is_own(&text[b.from..b.to]);
        if matches!(kind, Kind::Syn | Kind::Ant) && a.before == Sep::Bracket && n > 0 && of_link(&atoms[n - 1]) {
            return None;
        }
        let abbreviated = part.chars().count() <= 4;
        // "ОКНО, окна, ср." is the neuter gender, "Ср. окно", "(ср. окно)" and "; ср. окно" mean "compare",
        // and so does "самолет с двумя крыльями, ср. моноплан."
        let last = |b: &Atom| b.look.link == 0 && text[b.from..].starts_with(char::is_lowercase) && matches!(text[b.to..].chars().next(), None | Some('.' | ')' | ']'));
        let semicolon = text[..a.from].trim_end().ends_with(';');
        let compare = (part == "Ср" && (semicolon || a.before != Sep::Item))
            || (part == "ср" && (semicolon || a.before == Sep::Bracket || (a.before == Sep::Item && after.is_some_and(last))));
        let fits = match () {
            // In a sentence only these can stand right before a link: "part of", "is derived from" say something else.
            _ if next_link => (starts && matches!(kind, Kind::See | Kind::Syn | Kind::Ant)) || apart,
            // "v : to act" is a verb.
            _ if a.after == Sep::Colon && kind == Kind::See && pos(part).is_some() => false,
            _ if a.after == Sep::Colon => starts || apart,
            // "phrase", "s." and "v." without a link are parts of speech.
            _ if pos(part).is_some() && !compare => false,
            _ if apart => kind != Kind::See || self.follows(text, atoms, n),
            // "Syn. -- Glad; merry".
            _ if n == 0 && matches!(kind, Kind::Syn | Kind::Ant) => matches!(a.after, Sep::Stop | Sep::Dash),
            _ if starts && kind == Kind::See && a.after == Sep::Stop && abbreviated => self.follows(text, atoms, n),
            _ if starts && matches!(kind, Kind::Syn | Kind::Ant) && a.after == Sep::Stop && abbreviated => self.begins_list(text, atoms, n, kind),
            _ => false,
        };
        fits.then_some(Some(kind))
    }

    /// A headword that is not an abbreviation: those are short, and no vowel is at their end.
    fn is_whole(&mut self, word: &str) -> bool {
        let long = word.chars().count();
        let last = crate::fold(word).chars().next_back();
        word.chars().all(char::is_lowercase) && (long > 4 || (long > 2 && last.is_some_and(|c| "aeiouyаеиоуыьэюя".contains(c)))) && self.item(word).is_some()
    }

    fn mark(&self, text: &str) -> Option<Mark> {
        if let Some(m) = mark(text) {
            return (crate::fold(text) != self.own).then_some(m);
        }
        // "Synonyms of happy" over the article "happy".
        let (m, _, rest) = labels::lead(text)?;
        (crate::fold(rest) == self.own).then_some(m)
    }

    /// A word right after its caption: "same as glad", "see joy", "Synonyme de citharède". Two when
    /// both are headwords: "см. ярмонка и ярмарка".
    fn told(&mut self, text: &str, after: &str, by: Option<Kind>) -> Option<(Kind, Vec<String>)> {
        let (Mark::Group(kind), name, rest) = labels::lead(text)? else { return None };
        if by.is_some() || !matches!(kind, Kind::Syn | Kind::Ant | Kind::See) || (self.custom.foreign && kind == Kind::Ant) || crate::fold(rest) == self.own || mark(rest).is_some() || (writing(name) == writing(rest) && labels::elsewhere(rest, after)) {
            return None;
        }
        // "To see red" under "see", and "see red" where that is a headword. Greek has a "sy`n" too.
        if crate::fold(name) == self.own || name.contains('`') || (self.known)(text) {
            return None;
        }
        // "Ant hill", "ant, bee", and "syn" is a son in Polish and sight in Swedish.
        let word = kind != Kind::See && name.chars().count() <= 4 && name.chars().all(is_letter) && name.contains(char::is_lowercase);
        if (word || name.ends_with([',', ';'])) && self.item(name).is_some() {
            return None;
        }
        let see = kind == Kind::See;
        let word = self.item_of(labels::so_on(rest), !see, see).map(|word| vec![word]);
        let mut words = word.or_else(|| self.both(rest, !see))?;
        if see && words.len() > 1 && words.iter().all(|w| self.of_own(w, is_form)) {
            words = self.other_forms(words.iter().map(String::as_str).collect());
        }
        Some((kind, words))
    }

    /// "A mood; see also <b>glad</b>, <b>merry</b>.": a plain caption in the piece `n` and headwords
    /// after it that are no links, but look different. Answers them and the piece after them.
    fn set_off(&mut self, text: &str, atoms: &[Atom], n: usize) -> Option<(Kind, Vec<String>, usize)> {
        let (a, b) = (&atoms[n], atoms.get(n + 1)?);
        let part = &text[a.from..a.to];
        let plain = |c: &Atom| c.look == Look::default();
        if a.after != Sep::Look || !plain(a) || plain(b) || labels::is_word_too(part) {
            return None;
        }
        let Some(Mark::Group(kind @ (Kind::See | Kind::Syn | Kind::Ant))) = self.mark(part) else { return None };
        // "And" and numbers of meanings.
        let joins = |c: &Atom| plain(c) && text[c.from..c.to].split(' ').all(|w| conjunction(w) || w.bytes().all(|b| b.is_ascii_digit()));
        let (mut words, mut to) = (vec![], n + 1);
        for (i, c) in atoms.iter().enumerate().skip(n + 1).take(LISTED) {
            let part = &text[c.from..c.to];
            if c.depth != a.depth || c.look.role != Role::Text || c.look.link > 0 {
                break;
            }
            if c.look == b.look {
                // "Compare <b>favourably</b> with" is a phrase.
                let ends = c.after != Sep::Look || atoms.get(i + 1).is_none_or(joins);
                let found = if ends && !self.is_own(part) && !labels::elsewhere(part, &text[c.to..]) { self.items(kind, part, false) } else { vec![] };
                if found.is_empty() {
                    break;
                }
                words.extend(found);
                to = i + 1;
            } else if !joins(c) {
                break;
            }
            if c.after == Sep::Stop {
                break;
            }
        }
        (!words.is_empty()).then_some((kind, words, to))
    }

    /// "See also glad, merry, sad.": all words of a list that begins in the piece `n`, and the piece
    /// after it, when it has nothing but headwords up to the end of the sentence, unlike "see glad,
    /// for it is so".
    fn listed_after(&mut self, text: &str, atoms: &[Atom], n: usize, kind: Kind, first: &str) -> Option<(Vec<String>, usize)> {
        let capitals = in_capitals(first);
        let mut words = vec![first.to_string()];
        let mut to = atoms.len().min(n + 1 + LISTED);
        for i in n + 1..to {
            let (a, gap) = (&atoms[i], &text[atoms[i - 1].to..atoms[i].from]);
            let word = joined(&text[a.from..a.to]);
            if a.depth < atoms[n].depth || gap.contains('.') || matches!(word, "etc" | "usw" | "др" | "пр") {
                to = i;
                break;
            }
            // "дом (dom), сад (sad)"
            if a.depth > atoms[n].depth {
                continue;
            }
            // "Voy. CRAPAUDINE, plante"
            let other = capitals && word.contains(char::is_lowercase);
            if a.look != atoms[n].look || other || !gap.contains([',', ';']) || pos(word).is_some() || labels::elsewhere(word, &text[a.to..]) {
                return None;
            }
            let found = self.items(kind, word, false);
            if found.is_empty() {
                return None;
            }
            // "Rimetterci: see rimettere, ci."
            words.extend(found.into_iter().filter(|w| w.chars().count() > 3 || !self.own.contains(&crate::fold(w))));
        }
        (words.len() > 1 && (to < atoms.len() || atoms.len() <= n + LISTED)).then_some((words, to))
    }

    /// "On wheels: see on, wheels": wikis take phrases apart so, and their own words say nothing new.
    /// Answers those that have another form there, "jeniec" for "nie brać jeńców", and the piece
    /// after the list.
    fn taken_apart(&mut self, text: &str, atoms: &[Atom], n: usize, first: &str) -> Option<(Vec<String>, usize)> {
        let mut words = vec![first];
        let mut to = n + 1;
        if !self.of_own(first, is_form) {
            return None;
        }
        for (i, a) in atoms.iter().enumerate().skip(n + 1).take(LISTED) {
            let word = joined(&text[a.from..a.to]);
            if a.depth < atoms[n].depth || text[atoms[i - 1].to..a.from].contains(['.', ':']) || (a.depth == atoms[n].depth && !self.of_own(word, is_form)) {
                break;
            }
            if a.depth == atoms[n].depth {
                words.push(word);
                to = i + 1;
            }
        }
        (words.len() > 1).then(|| (self.other_forms(words), to))
    }

    /// Whether these are words of the phrase that the article is about, or their forms.
    fn of_own(&self, text: &str, is: fn(&str, &str) -> bool) -> bool {
        // "D'" and "arancio" of "fiori d'arancio", where the key has "darancio".
        let cut = text.ends_with(['\'', '’']);
        let short = |of: &str, w: &str| of.strip_suffix(w).is_some_and(|d| d.len() == 1 && w.len() > 2) || (cut && of.starts_with(w));
        self.own.contains(' ') && crate::fold(text).split(|c| !is_word(c)).filter(|w| !w.is_empty()).all(|w| labels::article(w) || self.own.split(' ').any(|o| is(o, w) || short(o, w)))
    }

    fn other_forms(&mut self, words: Vec<&str>) -> Vec<String> {
        words.into_iter().filter(|w| !self.of_own(w, |a, b| a == b)).collect::<Vec<_>>().into_iter().filter_map(|w| self.item(w)).collect()
    }

    /// "Battle, v. i. [imp. & p. p. {Battled}]": the link `n` stands after the name of a form.
    fn names_form(&mut self, text: &str, atoms: &[Atom], n: usize, word: &str) -> bool {
        // No dash is between them: "Famous, a. Known, etc. -- {Famously}, adv."
        let beside = |b: &Atom| text[b.to..atoms[n].from].chars().all(|c| matches!(c, '.' | ' ' | '{'));
        let short = |b: &Atom| b.look.link == 0 && b.after == Sep::Stop && b.to - b.from <= 10 && beside(b);
        if self.line > 3 || n == 0 || !short(&atoms[n - 1]) {
            return false;
        }
        let same = |text: &str| text.chars().zip(self.own.chars()).take_while(|(a, b)| a == b).count();
        let (head, key) = (crate::fold(start(text, self.own.len() * 2 + 12)), crate::fold(word));
        // The line begins with the word or its main one.
        if same(&head) < 3 {
            return false;
        }
        if key == self.own {
            self.facts.form |= head.strip_prefix(self.own.as_str()).is_none_or(|rest| rest.starts_with(is_word));
        } else if same(&key) < 3 || key.len() < self.own.len() || key.chars().count() > same(&key) + 4 {
            return false;
        } else {
            self.facts.forms.push(key);
        }
        true
    }

    /// "White house (see white)": a phrase is described at another word of it, and that word
    /// has nothing to do with "house".
    fn of_phrase(&self, before: &str, to: &str) -> bool {
        let to = crate::fold(to);
        if to.contains(' ') || akin(&to, &self.own) {
            return false;
        }
        let words: Vec<String> = before.rsplit(|c: char| !is_word(c)).filter(|w| !w.is_empty()).take(12).map(crate::fold).collect();
        // "ДОВЕРОВ порошок. См. порошок.": the word is known from this phrase only.
        let only = self.line == 1 && words.len() == 2 && words[1] == self.own;
        !only && words.iter().any(|w| begins(w, &to)) && words.iter().any(|w| begins(w, &self.own))
    }

    /// A sentence that says nothing but how another word is related to this one: its kind,
    /// the words and the number of the piece after them.
    fn formula(&mut self, text: &str, atoms: &[Atom], n: usize) -> Option<(Kind, Vec<String>, usize)> {
        let a = &atoms[n];
        if a.look.kind.is_some() {
            return None;
        }
        let begins = n == 0 || a.before != Sep::Look;
        // "Called also <a>glad</a>, and opposed to <a>sad</a>".
        let second = || {
            let and = text[a.from..a.to].split_once(' ').filter(|p| conjunction(p.0))?.0.len() + 1;
            let goes_on = n > 0 && (a.before == Sep::Item || atoms[n - 1].look.link > 0);
            labels::formula(&text[a.from + and..]).filter(|f| goes_on && f.0 & labels::INSIDE > 0).map(|f| (f.0, f.1, f.2 + and, true))
        };
        let first = labels::formula(&text[a.from..]).filter(|_| begins).map(|f| (f.0, f.1, f.2, false));
        let (way, kind, len, joined) = first.or_else(second)?;
        // "To act; opposed to rest", "to act -- opposed to rest".
        let inside = joined || (n > 0 && matches!(a.before, Sep::Item | Sep::Dash | Sep::Bracket));
        let gap = if n > 0 { &text[atoms[n - 1].to..a.from] } else { "" };
        if (way == labels::INSIDE && !inside) || (way == labels::AFTER && (a.before == Sep::Bracket || gap.contains(','))) {
            return None;
        }
        if way & labels::FIRST > 0 {
            let part = |c: &Atom| &text[c.from..c.to];
            let marks = |part: &str| part.starts_with(['_', '*']) || part.chars().count() < 4 || !part.contains(is_letter) || pos(part).is_some();
            let words = || atoms[..n.min(LISTED)].iter().filter(|c| c.depth == 0 && c.look.role == Role::Text && (!marks(part(c)) || self.is_own(part(c))));
            // Some files have "посужу, посудишь. Буд. вр. от посудить" at the end of "посуетиться".
            let forms = words().next().is_none_or(|c| self.is_own(part(c))) && words().skip(1).all(|c| !part(c).contains(' '));
            if n > LISTED || !forms || words().rev().skip(1).any(|c| c.after == Sep::Stop) {
                return None;
            }
        }
        let from = a.from + len;
        // "A kind of magic" is only an example under "kind".
        if self.own.len() > 2 && text[a.from..from].split(|c: char| !is_word(c)).any(|w| crate::fold(w) == self.own) {
            return None;
        }
        let mut at = n + atoms[n..].iter().position(|a| a.to > from)?;
        // "Opposed to an <a>idealist</a>".
        if text[from.max(atoms[at].from)..atoms[at].to].split_whitespace().all(labels::article) {
            at = Some(at + 1).filter(|i| atoms[at].after == Sep::Look && atoms.get(*i).is_some_and(|b| b.look.link > 0))?;
        }
        let b = &atoms[at];
        let part = text[from.max(b.from)..b.to].trim();
        // Pieces of a list may begin so too: "glad, same as merry".
        let listed = a.before == Sep::Item && n > 0 && way & (labels::INSIDE | labels::AFTER) == 0;
        if b.look.link == 0 && (listed || broken(text, b) || (self.custom.foreign && way & labels::FORM == 0)) {
            return None;
        }
        // "Abkürzung für französisch: Système international"
        if text[a.from..from].starts_with("Abk") && part.starts_with(char::is_lowercase) {
            return None;
        }
        if kind == Kind::Broader {
            // "A sort of small, rich cheese" and not "a type of bread, usually with raisins".
            let after = text[b.to..].strip_prefix(',').and_then(|t| t.split(|c: char| !is_word(c)).find(|w| !w.is_empty()));
            let adjective = after.is_some_and(|w| w.starts_with(char::is_lowercase) && !self.custom.usual.contains(&crate::fold(w)));
            // "A type of <a>semiconductor</a> read-only <a>memory</a>".
            let mut next = atoms[at + 1..].iter().take(2).take_while(|_| b.after == Sep::Look);
            if adjective || (b.look.link > 0 && next.any(|n| n.look.link > 0)) {
                return None;
            }
        }
        if b.look.link > 0 {
            if let Some((to, words)) = self.unfold(text, atoms, at) {
                return (!words.is_empty()).then_some((kind, words, to));
            }
            let address = if b.look.link == BRACES { part.to_string() } else { self.links[b.look.link as usize - 1].clone() };
            let mut words: Vec<String> = self.target(&address, part).into_iter().collect();
            // "Opposed to {dull}, {sluggish}, or {inert}". But "Dextrous, Dextrously. Same as
            // {Dexterous}, {Dexterously}" is said of two words.
            let mut to = at + 1;
            while let Some(next) = next_link(text, atoms, to, way & labels::FORM == 0).filter(|_| !matches!(kind, Kind::Broader | Kind::Family) && words.len() < LISTED) {
                words.extend(self.link(text, &atoms[next]));
                to = next + 1;
            }
            return (!words.is_empty()).then_some((kind, words, to));
        }
        // "A type of light <a>perfume</a>", "abbreviation of English <i>Sandawe</i>": the words go together.
        // But after "a species of bird" comes its Latin name.
        let marked = |c: &Atom| c.look.link > 0 || (c.look.style != 0 && b.look.style == 0 && kind != Kind::Broader);
        let goes_on = |c: &&Atom| b.look.style == a.look.style && b.after == Sep::Look && c.look.role == Role::Text && marked(c);
        if let Some(c) = atoms.get(at + 1).filter(goes_on) {
            let rest = &text[c.from..c.to];
            if rest.starts_with(is_letter) && pos(rest).is_none() && mark(rest).is_none() {
                let word = self.item(&text[from.max(b.from)..c.to])?;
                return Some((kind, vec![word], at + 2));
            }
        }
        let digit = |s: &str| s.contains(|c: char| c.is_ascii_digit());
        let mut words = if way & labels::FORM > 0 { self.items(kind, part, true) } else { self.every(part)? };
        if words.is_empty() {
            // "house in its 2nd sense", "to go-to walk"
            let (head, tail) = part.split_once(' ').unwrap_or((part, "1"));
            words = self.items(kind, head, true);
            if words.is_empty() {
                words = head.split(['-', '–']).filter_map(|w| self.item(w)).collect();
            }
            if words.is_empty() || !digit(tail) {
                return None;
            }
        }
        // "The opposite of something"
        if way & labels::FORM == 0 && labels::anything(&words[0]) {
            return None;
        }
        // "to go in the 1st, 3rd and 4th senses - to walk"
        let mut to = at + 1;
        while let Some(b) = atoms.get(to).filter(|b| b.look.link == 0 && b.depth == a.depth) {
            let part = &text[b.from..b.to];
            let before = &atoms[to - 1];
            // "Same as glad. -- Dr. Knight", but "… в 1 знач. - распускаться".
            if text[before.to..b.from].contains(['.', '!', '?']) && !digit(&text[before.from..before.to]) {
                break;
            }
            if b.before == Sep::Dash && !part.contains(' ') {
                words.extend(self.item(part));
            } else if !digit(part) || matches!(b.before, Sep::Stop | Sep::End) {
                break;
            }
            to += 1;
        }
        Some((kind, words, to))
    }

    /// "Yuletide = yule", "2: _n. = alignment", "→ glad": the words after the sign `n`, when nothing
    /// but numbers and marks stands before it in this meaning.
    fn signed(&mut self, text: &str, atoms: &[Atom], n: usize) -> Option<(Kind, Vec<String>)> {
        let a = &atoms[n];
        let kind = match &text[a.from..a.to] {
            "=" => Kind::Syn,
            sign if sign.chars().all(is_sign) && matches!(mark(sign), Some(Mark::Group(Kind::See))) => Kind::See,
            _ => return None,
        };
        let b = atoms.get(n + 1).filter(|b| b.look.link == 0 && b.depth == a.depth && a.depth == 0 && !matches!(b.after, Sep::Look | Sep::Dash))?;
        let marks = |c: &Atom| {
            let part = &text[c.from..c.to];
            let number = part.len() <= 3 && part.chars().all(|c| c.is_ascii_digit());
            !part.contains(' ') && matches!(c.after, Sep::Stop | Sep::Colon | Sep::Bracket) && (number || part.starts_with('_') || pos(part).is_some())
        };
        // A sound may stand before it, but in "f(x) = max" and "* = zero" there is more.
        let begins = match atoms[..n].last() {
            Some(c) => text[..a.from].ends_with(' ') && ((c.depth == 0 && marks(c)) || atoms[..n].iter().all(|c| c.depth > 0 || c.look.role != Role::Text || marks(c))),
            None => text[..a.from].trim().is_empty(),
        };
        Some((kind, self.every(&text[b.from..b.to]).filter(|words| begins && !words.is_empty())?))
    }

    /// "A happy mood. Syn. glad, merry; ant. sad": whether an abbreviation in the middle of a line
    /// is a caption.
    fn begins_list(&mut self, text: &str, atoms: &[Atom], n: usize, kind: Kind) -> bool {
        let (a, next) = (&atoms[n], atoms.get(n + 1));
        let part = &text[a.from..a.to];
        let upper = part.starts_with(char::is_uppercase);
        let fits = match kind {
            // "Wickedness, crime; sin."
            Kind::Syn => !labels::is_word_too(part) || (upper && a.before == Sep::Stop),
            // By itself it may be "antiquated" or a name: "adj. ant. Feliz", "Ant. Palladio".
            _ => {
                let after = next.is_some_and(|b| text[b.from..].starts_with(char::is_lowercase));
                (upper && after) || self.synonyms == self.line
            }
        };
        // "Emmet, pismire, ant."
        let listed = text[..a.from].trim_end().ends_with(',') && self.item(part).is_some();
        fits && !listed && next.is_some_and(|b| b.look.link > 0 || !self.items(kind, &text[b.from..b.to], false).is_empty())
    }

    /// The next piece is a headword, or the one after "тж." in "см. тж. cheque".
    fn follows(&mut self, text: &str, atoms: &[Atom], n: usize) -> bool {
        let n = n + usize::from(atoms.get(n + 1).is_some_and(|a| labels::also(&text[a.from..a.to])));
        match atoms.get(n + 1) {
            Some(a) if a.look.link > 0 => true,
            Some(a) => {
                let part = &text[a.from..a.to];
                matches!(mark(part), Some(Mark::Group(Kind::See))) || self.every(also(part)).is_some()
            }
            None => false,
        }
    }

    /// The words of the link that begins with this piece, and the next piece after it, when it
    /// leads to no headword and has a bracket in its text: "keep (someone) abreast of" is one
    /// phrase, "colorful (US) / colourful" two words.
    fn unfold(&mut self, text: &str, atoms: &[Atom], n: usize) -> Option<(usize, Vec<String>)> {
        const OPEN: [char; 5] = ['(', '[', '（', '【', '〔'];
        const CLOSE: [char; 5] = [')', ']', '）', '】', '〕'];
        let a = &atoms[n];
        let same = |b: &Atom| b.look.link == a.look.link;
        if a.look.link == BRACES || !atoms.get(n + 1).is_some_and(same) || (n > 0 && same(&atoms[n - 1])) {
            return None;
        }
        let to = n + atoms[n..].iter().take_while(|b| same(b)).count();
        // "(rare) glad" begins with the bracket.
        let low = atoms[n..to].iter().map(|b| b.depth).min()?;
        let from = if a.depth > low { text[..a.from].rfind(OPEN)? } else { a.from };
        let link = &text[from..atoms[to - 1].to];
        if link.len() > 200 || !link.contains(OPEN) || (self.known)(&self.links[a.look.link as usize - 1]) {
            return None;
        }
        // "Automobilist[Luxembourg]], Switzerland>": what is left of the code of a page.
        let link = link.find("]]").and_then(|end| link[..end].rfind('[')).map_or(link, |at| &link[..at]);
        // Without what stands in brackets, and with it.
        let (mut short, mut long) = (String::new(), String::new());
        let (mut depth, mut inner) = (0u32, 0);
        for (at, c) in link.char_indices() {
            if OPEN.contains(&c) {
                depth += 1;
                inner = at + c.len_utf8();
            } else if CLOSE.contains(&c) {
                depth = depth.saturating_sub(1);
                if depth == 0 && link.get(inner..at).is_some_and(labels::aspect) {
                    short.push(';');
                }
            } else {
                for (s, _) in [(&mut long, true), (&mut short, depth == 0)].into_iter().filter(|s| s.1) {
                    if !(c.is_whitespace() && s.ends_with(char::is_whitespace)) {
                        s.push(c);
                    }
                }
            }
        }
        let parts: Vec<&str> = short.split([',', ';']).flat_map(|p| p.split(" / ")).collect();
        // Commas of a sentence do not make a list.
        let list = parts.len() == 1 || parts.iter().all(|p| p.split_whitespace().nth(ITEM).is_none());
        let mut words: Vec<String> = parts.into_iter().filter(|_| list).filter_map(|p| self.last(p)).collect();
        if words.is_empty() {
            words.extend(self.item(&long));
        }
        Some((to, words))
    }

    /// Whether the piece `n` of a link can be its word when no headword is like all of the link.
    /// "Beyond compare, without compare" is a list. Of "1. glad", "glad (US)" and "jdn./etw. zeigen"
    /// one piece is the word, and "die Kontrolle über jdn./etw. behalten" or "John A. Glad" has none.
    fn stands_alone(&mut self, text: &str, atoms: &[Atom], n: usize) -> bool {
        /// A longer link is no name of a word.
        const MANY: usize = 12;
        let a = &atoms[n];
        let same = |b: &&Atom| b.look.link == a.look.link;
        let from = n - atoms[..n].iter().rev().take(MANY).take_while(same).count();
        let to = n + atoms[n..].iter().take(MANY).take_while(same).count();
        let all = &atoms[from..to];
        if all.len() == 1 || a.look.link == BRACES || (self.known)(&self.links[a.look.link as usize - 1]) {
            return true;
        }
        let part = |b: &Atom| &text[b.from..b.to];
        let object = |w: &str| is_object(&crate::fold(w));
        let words = |b: &Atom| part(b).split(|c: char| !is_word(c)).filter(|w| w.contains(is_letter) && !labels::article(w) && !object(w)).count();
        let marks = |b: &Atom| words(b) == 0 || b.look.role == Role::Label || pos(part(b)).is_some() || (text[b.to..].starts_with('.') && part(b).chars().count() <= 3);
        let last = all.len() - 1;
        let long = if last > 1 { 3 } else { 2 };
        if all.len() < MANY && all.iter().enumerate().all(|(i, b)| words(b) <= long && (i == last || b.after == Sep::Item)) {
            return true;
        }
        if marks(a) && n + 1 < to {
            return false;
        }
        // "Riff. See also Thesaurus:joke"
        let others = &atoms[from..n];
        let others = &others[others.iter().rposition(|b| b.after == Sep::Colon).map_or(0, |i| i + 1)..];
        if others.iter().all(marks) {
            return a.after != Sep::Item || n + 1 == to;
        }
        // The verb comes last in "sich über jdn./etw. aufregen", unlike "rope sb./sth. together".
        let first = part(&all[0]).split(' ').next().unwrap_or("");
        let verb = matches!(first, "sich" | "zich" | "sig" | "seg") || object(first);
        let small = |b: &Atom| b.after != Sep::Item && words(b) <= 2 && !part(b).contains(char::is_uppercase);
        if verb && n + 1 == to && !part(a).contains(' ') && others.iter().all(small) {
            return true;
        }
        all.len() <= 4 && all.iter().all(|b| !marks(b) && self.item(part(b)).is_some())
    }

    /// The headword of a phrase like "jdn./etw. verbinden".
    fn last(&mut self, mut part: &str) -> Option<String> {
        // "Mangan(II)-…" is not about "Mangan-".
        part = part.trim();
        if part.ends_with('-') {
            return None;
        }
        loop {
            if let Some(word) = self.item(part) {
                return Some(word);
            }
            let (first, rest) = part.split_once(' ')?;
            if !labels::article(first) && !(first.ends_with('.') && first.starts_with(char::is_lowercase)) {
                return None;
            }
            part = rest.trim_start();
        }
    }

    /// The headword that a link means: its address, or else its text.
    fn target(&mut self, address: &str, text: &str) -> Option<String> {
        if !address.is_empty() && (self.known)(address) {
            // "commercial-bank" and "the-mayflower" are names of pages, on the page stands the word.
            let named = address != text && letters(address) == letters(text) && (self.known)(text);
            let page = address != text && address.contains('-') && !address.contains(|c: char| c == ' ' || c.is_uppercase());
            return Some(if named { text.to_string() } else if page { address.replace('-', " ") } else { address.to_string() });
        }
        if let Some(word) = with_reading(text).and_then(|words| words.into_iter().find(|w| (self.known)(w))) {
            return Some(word.to_string());
        }
        // "{Weak, or regular, conjugation}" are two names.
        let ends = text.rsplit_once(',').filter(|_| text.contains(", or "));
        let mut names = ends.into_iter().flat_map(|(names, end)| names.split(',').map(move |n| format!("{}{end}", joined(n.trim()))));
        self.item(text).or_else(|| names.find_map(|n| self.item(&n)))
    }

    fn address(&self, text: &str, a: &Atom) -> String {
        if a.look.link == BRACES { text[a.from..a.to].to_string() } else { self.links[a.look.link as usize - 1].clone() }
    }
    fn link(&mut self, text: &str, a: &Atom) -> Option<String> {
        let address = self.address(text, a);
        self.target(&address, &text[a.from..a.to])
    }

    /// "Usage: {Glad}, {Merry}, {Gay}. Merry goes further than glad": a word is compared with its
    /// synonyms.
    fn compared(&mut self, text: &str, atoms: &[Atom]) {
        let end = atoms.iter().take(12).position(|a| a.look.link == 0 && !conjunction(&text[a.from..a.to])).unwrap_or(atoms.len().min(12));
        let end = atoms[..end].iter().position(|a| a.after != Sep::Item && a.after != Sep::Look).filter(|i| atoms[*i].after == Sep::Stop);
        let Some(list) = end.map(|i| &atoms[..=i]) else { return };
        let words: Vec<String> = list.iter().filter(|a| a.look.link > 0).filter_map(|a| self.link(text, a)).collect();
        let (own, others): (Vec<_>, Vec<_>) = words.into_iter().partition(|w| crate::fold(w) == self.own);
        if !own.is_empty() {
            self.facts.rels.extend(others.into_iter().map(|word| Rel { kind: Kind::Syn, word, sense: self.sense }));
        }
    }

    /// A headword in a piece of a list, without what may stand around it.
    fn item(&mut self, part: &str) -> Option<String> {
        self.item_of(part, true, false)
    }

    /// `bare`: small words before it do not count. `letters`: "back II" is about "back".
    fn item_of(&mut self, part: &str, bare: bool, letters: bool) -> Option<String> {
        // "Cf. Goth. us-" is not about the word "us", but "pter-" may have an article too.
        if part.trim_end().ends_with(['-', '‑', '–']) && !self.affix {
            let part = part.trim().trim_start_matches(|c: char| !is_word(c));
            return Some(part.to_string()).filter(|p| p.len() <= 80 && (self.known)(p));
        }
        let part = part.trim_matches(|c: char| !is_word(c) && !unicode_normalization::char::is_combining_mark(c));
        // Letters of an alphabet by themselves are marks: "n", "p.", "I".
        if part.is_empty() || part.len() > 80 || (part.len() <= 2 && part.chars().count() == 1) {
            return None;
        }
        // "<a>jdn./etw. befördern</a>"
        if part.len() <= 4 && part.starts_with(char::is_lowercase) && is_object(&crate::fold(part)) {
            return None;
        }
        if (self.known)(part) {
            return Some(part.to_string());
        }
        // "to rejoice", "das Glück": an article before the word.
        if let Some((first, rest)) = part.split_once(' ').filter(|_| bare) {
            let rest = rest.trim();
            if labels::article(first) && rest.chars().count() > 2 && (self.known)(rest) {
                return Some(rest.to_string());
            }
            // "1 glad"
            if first.chars().all(|c| c.is_ascii_digit()) && rest.contains(is_letter) && (self.known)(rest) {
                return Some(rest.to_string());
            }
        }
        // "bank1", "glad (2)", but not "Smith 1924", "AK-47" and "24/7".
        let bare = part.trim_end_matches(|c: char| c.is_numeric());
        let number = (1..=2).contains(&part[bare.len()..].chars().count()) && bare.ends_with(|c: char| is_word(c) || c.is_whitespace() || matches!(c, '(' | '[' | ',' | '.' | '_' | '·' | '・'));
        let mut word = if number { bare.trim_end_matches(|c: char| !is_word(c)) } else { "" };
        if word.chars().count() > 1 && (self.known)(word) {
            return Some(word.to_string());
        }
        // "мазать в 1 знач.", but "come in 2" is about "come in".
        word = labels::numbered(part, letters)?;
        while word.chars().count() > 1 {
            if (self.known)(word) {
                return Some(word.to_string());
            }
            word = word.rsplit_once(' ').filter(|p| labels::of_meaning(p.1))?.0.trim_end_matches(|c: char| !is_word(c));
        }
        None
    }

    /// The words of a piece that is one or several of them and nothing else, unlike
    /// "large and powerful dogs".
    fn every(&mut self, part: &str) -> Option<Vec<String>> {
        let part = labels::so_on(part);
        self.item_of(part, true, true).map(|word| vec![word]).or_else(|| self.both(part, true))
    }

    /// "Glad or merry", when all of them are headwords.
    fn both(&mut self, part: &str, bare: bool) -> Option<Vec<String>> {
        let part = labels::so_on(part);
        let join = JOINS.iter().find(|j| part.contains(**j))?;
        // "Espèce de santoline ou de <i>semen-contra</i>"
        part.split(join).filter(|p| !labels::article(p)).map(|p| self.item_of(p, bare, false)).collect::<Option<Vec<_>>>().filter(|words| !words.is_empty())
    }

    fn items(&mut self, kind: Kind, part: &str, letters: bool) -> Vec<String> {
        let part = labels::so_on(if kind == Kind::See { also(part) } else { part });
        let letters = letters || kind == Kind::See;
        if let Some(w) = self.item_of(part, kind != Kind::See, letters) {
            return vec![w];
        }
        match JOINS.iter().find(|j| part.contains(**j)) {
            Some(join) => part.split(join).filter_map(|p| self.item(p)).collect(),
            None => vec![],
        }
    }

    /// The word of the article itself. Some files write "redletter" for "red-letter" over it.
    fn is_own(&self, text: &str) -> bool {
        let text = text.trim();
        // Most lines are longer than any word.
        if text.len() > self.own.len() * 2 + 12 {
            return false;
        }
        let key = crate::fold(text);
        key == self.own || (key.len() > self.own.len() && key.len() < self.own.len() + 4 && key.chars().filter(|c| is_word(*c)).eq(self.own.chars()))
    }

    /// How many pieces at the beginning of a line are the word of the article, when it has
    /// several: "Ach, daher weht der Wind!"
    fn own_pieces(&self, text: &str, atoms: &[Atom]) -> usize {
        if !self.own.contains(' ') {
            return 0;
        }
        let mut key = String::new();
        for (i, a) in atoms.iter().enumerate().take_while(|(_, a)| a.look.link == 0) {
            key += &crate::fold(&text[a.from..a.to]);
            if key == self.own {
                return i + 1;
            }
            // Its last piece may say more: "auf jds. Rat hören /ˌaʊf …/ to follow sb.'s advice".
            if i > 0 && key.strip_prefix(self.own.as_str()).is_some_and(|t| t.starts_with(' ')) {
                return i;
            }
            key.push(' ');
            if !self.own.starts_with(&key) {
                break;
            }
        }
        0
    }

    /// A subject that the word belongs to: a page with its words, or only a name that stands
    /// in their articles too.
    fn subject(&mut self, page: &str, name: &str) {
        let name = name.trim_matches(|c: char| !is_word(c));
        // "↑Feelings": the arrow is a piece of its own.
        if name.is_empty() {
            return;
        }
        if !page.is_empty() && (self.known)(page) {
            self.facts.pages.push((page.to_string(), name.to_string()));
        } else if name.contains(is_letter) && name.split_whitespace().count() <= 5 {
            self.facts.topics.push(name.to_string());
        }
    }

    fn tag(&mut self, part: &str) {
        if let Some(p) = pos(part) {
            self.pos = Some(p);
            if !self.facts.pos.contains(&p) {
                self.facts.pos.push(p);
            }
        }
    }

    /// A part of speech in a text where it looks like all other words: "Glad, a. Merry",
    /// "1. _v.", "n 1: a house". Only the word and its forms, or a number, are before it, and
    /// none was `named` in the line yet.
    fn plain_mark<'t>(&self, text: &'t str, atoms: &[Atom], n: usize, named: bool) -> Option<&'t str> {
        let a = &atoms[n];
        if a.look != Look::default() || a.depth > 0 {
            return None;
        }
        let mut mark = &text[a.from..a.to];
        let dotted = |a: &Atom| text[..a.to].ends_with('.') || text[a.to..].starts_with('.');
        if self.line <= 3 {
            // "glad a.", "glad n 1:", "Glad \Glad\ a.", "= glad _a."
            let last = mark.rsplit_once(' ').filter(|(before, last)| before.ends_with(['\\', '/', '|']) || last.starts_with('_')).map(|l| l.1);
            let word = || mark.match_indices(' ').take(4).find(|(i, _)| self.is_own(&mark[..*i])).map(|(i, _)| &mark[i + 1..]);
            mark = last.or_else(word).filter(|m| pos(m).is_some()).unwrap_or(mark);
        }
        let long = mark.chars().filter(|c| is_letter(*c)).count();
        // "Part" is a translation where nothing else is in a line.
        let ends = dotted(a) || (n == 0 && text[a.to..].trim_start().starts_with(':')) || (a.after == Sep::End && long > 2 && !(self.translates(mark) && labels::is_everyday(mark)));
        if !ends || long > 8 || !mark.trim_start_matches('_').starts_with(char::is_lowercase) || pos(mark).is_none() {
            return None;
        }
        let before = || atoms[..n].iter().filter(|b| b.look.role == Role::Text && b.depth == 0).map(|b| (&text[b.from..b.to], dotted(b)));
        let counts = |s: &str| s.chars().filter(|c| is_word(*c)).all(|c| c.is_ascii_digit() || matches!(c, 'I' | 'V' | 'X'));
        // "v. t.", "1. n.", "_colloq. _n."
        let first = n <= 12 && before().all(|(s, _)| counts(s) || s.starts_with('_') || pos(s).is_some());
        let head = !named && self.line <= 3 && self.facts.count == 0 && before().count() <= 8 && before().all(|(s, dot)| s.split(' ').count() <= 3 && !dot);
        // "a. To go; b. to walk" are not adjectives.
        (first && (mark != "a" || n > 0 || self.line <= 2) || head).then_some(mark)
    }

    /// Whether a word of the text is sure to be in another language than the headwords are.
    fn translates(&self, word: &str) -> bool {
        self.custom.foreign || writing(word) != writing(&self.own)
    }

    /// "\"mit jdm. Mitleid haben\" - have pity on sb.": what stands in quotes at the beginning
    /// of a line has its translation behind a dash, and neither is a meaning of the word.
    fn is_example(&self, text: &str) -> bool {
        let Some(quoted) = text.trim_start().strip_prefix(['"', '“', '„', '«']) else { return false };
        let rest = quoted.split_once(['"', '”', '“', '»']).filter(|(inner, _)| !self.is_own(inner)).map(|t| t.1.trim_start());
        rest.is_some_and(|r| r.starts_with("- ") || r.starts_with("– ") || r.starts_with("— "))
    }

    /// Whether a line stands under the translations of a sense. They are told by their numbers, if
    /// there are more senses than one. So are explanations: "1. tomber", "1. ramla omkull", "2.
    /// rouler", "2. rulla". And where translations have more of them the numbers of the next ones
    /// stand alone or end a line: "1. anatomie 2.", "die Lehre vom Körperbau", "3.", "der Körperbau".
    fn is_under(&mut self, text: &str) -> bool {
        let number = |w: Option<&str>| w?.strip_suffix(['.', ')']).filter(|w| w.len() < 3)?.parse::<u32>().ok();
        let mut words = text.split_whitespace();
        let (first, last) = (number(words.next()), number(words.next_back()));
        let only = text.split_whitespace().nth(1).is_none();
        let next = std::mem::replace(&mut self.next, last.is_some() || (only && first.is_some()));
        let begins = first == Some(self.translated.0 + 1) && !next && !only;
        if begins {
            self.translated = (self.translated.0 + 1, self.facts.count);
        } else if self.translated.0 == 0 && self.facts.count > self.translated.1 {
            // The first one had no number, so there are no others.
            self.translated.0 = u32::MAX - 1;
        }
        self.facts.count > self.translated.1
    }

    /// Short pieces of a line that is not a list of a group: translations and one-word
    /// definitions. What captions and marks have `taken` is none of them.
    fn pieces(&mut self, text: &str, atoms: &[Atom], taken: &[bool], indent: u16, listed: bool) {
        let had = self.facts.pieces.len();
        let plain = |i: usize| atoms[i].look.role == Role::Text && !atoms[i].look.table && !taken[i];
        let (mut i, mut from, mut alone, mut place) = (0, self.facts.pieces.len(), true, if self.number { Place::Sense } else { Place::Line });
        // Where the sentence begins, and whether it has only short pieces so far.
        let (mut start, mut whole) = (from, true);
        // The sentence before was one word.
        let mut one_word = false;
        // Something was said in the line before.
        let mut said = false;
        let under = self.custom.told && self.is_under(text);
        // "--J. Fletcher": whose words were before.
        let mut cited = false;
        // The last piece ended where a bracket opened.
        let mut open = false;
        // And the phrase goes on behind the bracket; which piece it began with.
        let (mut goes_on, mut held) = (false, None);
        // "Glad; (coll.) merry" are two.
        let joined = |gap: &str| !gap.contains([',', ';', ':', '，', '；', '،', '؛']);
        // "Used in directing soldiers; as, aim; fire; shoulder arms": the word stands with these.
        let mut example = false;
        // "HAPPY, happier, happiest, adj.": forms of the word, up to the first full stop.
        // But "{Marsh fever}, ague" under "marsh" tells what it is.
        let entry = self.other && self.own.contains(' ') && atoms.first().is_some_and(|a| a.look.link > 0 || a.look.style != 0);
        let mut head = !self.headed && !entry && atoms.iter().find(|a| a.look.role == Role::Text).is_some_and(|a| self.is_own(&text[a.from..a.to]));
        // A translation may be the same word: "cadence: cadence, rhythm".
        let mut heading = !self.headed && self.line <= 2 && !self.is_own(text) && crate::fold(text).strip_prefix(self.own.as_str()).is_some_and(|t| t.is_empty() || t.starts_with(' '));
        self.headed |= heading;
        // Pieces that stand right before this one, and which are names cut short: "Plaut. Mil. ii. 3".
        let mut near: Vec<bool> = Vec::new();
        // The number of the piece after the last of them.
        let mut beside = usize::MAX;
        // "1", "II", "1°"
        let counts = |s: &str| s.len() <= 4 && s.chars().all(|c| c.is_ascii_digit() || matches!(c, 'I' | 'V' | 'X' | '°'));
        // How many pieces of the group are too long for a word or a translation.
        let mut longer = 0;
        let is_list = |short: usize, longer: usize| longer == 0 || short >= LIST * longer;
        // Where the text goes on behind the last mark in a phrase.
        let mut whole_from = 0;
        while i < atoms.len() {
            let mut j = i + 1;
            // "Operador <i>m</i> del sistema": such a mark stands in a phrase and is no part of it.
            let mut whole_phrase = String::new();
            while j < atoms.len() {
                if behind_gender(text, atoms, j) && plain(j - 1) && plain(j + 1) && !(whole_phrase.is_empty() && self.is_own(&text[atoms[i].from..atoms[j - 1].to])) {
                    let before = if whole_phrase.is_empty() { atoms[i].from } else { whole_from };
                    whole_phrase += &text[before..atoms[j - 1].to];
                    whole_phrase.push(' ');
                    whole_from = atoms[j + 1].from;
                    j += 2;
                } else if atoms[j - 1].after == Sep::Look && plain(j - 1) && plain(j) && !counts(&text[atoms[j - 1].from..atoms[j - 1].to]) {
                    j += 1;
                } else {
                    break;
                }
            }
            let last = &atoms[j - 1];
            if !whole_phrase.is_empty() {
                whole_phrase += &text[whole_from..last.to];
            }
            let part = if whole_phrase.is_empty() { &text[atoms[i].from..last.to] } else { &whole_phrase };
            let part = bare(part.trim_matches(|c: char| !is_word(c)), j == atoms.len() && text[last.to..].starts_with('.'));
            // "1.", "a)", "II.", "1°" or a number in bold.
            let marked = matches!(last.after, Sep::Stop | Sep::Bracket | Sep::Colon) || last.look.style != 0 || text[..last.to].ends_with('°');
            // "Suet. Aug. 36" is no sense of the word: they are counted from one.
            let digits = part.parse::<u32>().ok();
            let strays = digits.is_some_and(|n| n != 1 && !(self.counted + 1..=self.counted + 2).contains(&n));
            let number = marked && counts(part) && !strays;
            if let Some(n) = digits.filter(|_| number) {
                self.counted = n;
            }
            let letter = part.chars().count() == 1;
            // "/kˈɒp/", or its end: a file has "/atˈe<sup>j</sup>ista/" with tags as text. And the
            // beginning of "tschüs /tʃy(ː)s/".
            let begun = || text[atoms[i].from..last.to].rsplit_once('/').is_some_and(|(before, t)| before.is_empty() || (before.ends_with(' ') && !t.starts_with(' ')));
            let sound = part.contains(['ˈ', 'ˌ', 'ː']) || text[..last.to].ends_with('/') || begun();
            // Lists of some files leave out the hyphens of "je-m’en-foutisme /ʒ(ə.)mɑ̃.fu.tism/".
            heading |= sound && self.line == 1;
            // A full stop in the middle of a sentence: "книжн. радостный".
            let short_form = text[last.to..].starts_with('.') && text[last.to + 1..].trim_start_matches(|c: char| !is_word(c)).starts_with(char::is_lowercase);
            // So it is before a comma: "чешск., польск. dom".
            let short_form = short_form || (text[..last.to].ends_with('.') && text[last.to..].starts_with([',', ';']));
            // "Part, share" are words.
            let everyday = || atoms[i].look.style == 0 && !text[..last.to].ends_with('.') && !text[last.to..].starts_with('.') && labels::is_everyday(part) && (atoms.len() > 1 || self.translates(part));
            let named = pos(part).is_some() && !everyday();
            // "<i>L. Girard</i>"
            let name = i > 0 && atoms[i].look.style != 0 && atoms[i].look.style == atoms[i - 1].look.style && atoms[i - 1].after == Sep::Stop && is_initial(&text[atoms[i - 1].from..atoms[i - 1].to]);
            if atoms[i].depth == 0 && i > 0 {
                let gap = &text[atoms[i - 1].to..atoms[i].from];
                let new = gap.contains(';');
                // "According to, as, by" are translations.
                let phrase = || atoms.get(j).is_some_and(|b| text[b.from..b.to].contains(' '));
                example |= part == "as" && text[last.to..].starts_with(',') && (new || (gap.contains(',') && phrase()));
                // "As, a clean face; hence, honest".
                example &= !(new && labels::another(part));
            }
            if atoms[i].depth == 0 {
                if atoms[i].before == Sep::Dash && (said || from < self.facts.pieces.len()) {
                    alone &= is_list(self.facts.pieces.len() - from, longer);
                    longer = 0;
                    self.facts.pieces[from..].iter_mut().for_each(|p| p.alone = alone);
                    self.facts.pieces[start..].iter_mut().for_each(|p| p.whole = whole);
                    from = self.facts.pieces.len();
                    (start, cited) = (from, true);
                    self.part += 1;
                    self.sentence += 1;
                    near.clear();
                }
                // "To make (somebody) glad" is longer than "to make" and "glad".
                goes_on = open && atoms[i].before == Sep::Bracket && text[atoms[i - 1].to..atoms[i].from].rsplit([')', ']']).next().is_some_and(joined);
                alone &= !cited && !head && !goes_on;
                goes_on &= plain(i) && !number && !letter && !named;
                if let Some(first) = held.take().filter(|_| goes_on) {
                    self.facts.pieces.truncate(first);
                    (from, start, beside) = (from.min(first), start.min(first), usize::MAX);
                    near.clear();
                }
                let opens = || text[last.to..atoms.get(j).map_or(text.len(), |a| a.from)].split_once(['(', '[']).is_some_and(|gap| joined(gap.0));
                open = last.after == Sep::Bracket && plain(i) && !number && !letter && opens();
            }
            // "Martial, xi. 24"
            let place_cited = || lower_numeral(part) && text[last.to..].trim_start_matches(['.', ',', ' ']).starts_with(|c: char| c.is_ascii_digit());
            if atoms[i].depth == 0 && plain(i) && ((strays && near.last() == Some(&true)) || place_cited()) {
                // The name before it is not a meaning. "Obstinate. --Ex. xxxii. 9": it may have been
                // left out already.
                let last = (!strays && beside == i) as usize;
                let names = near.iter().rev().skip(last).take_while(|cut| **cut).count() + last;
                let left = self.facts.pieces.len() - names;
                self.facts.pieces.truncate(left);
                (from, start) = (from.min(left), start.min(left));
                near.clear();
            } else if atoms[i].depth == 0 && plain(i) && !number && !letter && !sound && !example {
                let count = part.split_whitespace().count();
                // "Give sth. to sb." has two words of its own.
                let objects = if count > 1 { part.split_whitespace().filter(|w| object(w)).count() } else { 0 };
                let sign = |(i, c): (usize, char)| matches!(c, ' ' | '-' | '‐' | '‑' | '\'' | '’' | '/') || (c == '.' && part[i + 1..].starts_with(' ')) || unicode_normalization::char::is_combining_mark(c);
                // "Рукопашная, ой, ж.": an ending after a form of the word, with its gender.
                let ending = i > 0 && atoms[i].before == Sep::Item && part.chars().count() <= 3 && {
                    let gender = |b: &Atom| text[b.to..].starts_with('.') && pos(&text[b.from..b.to]).is_some();
                    atoms.get(j).is_some_and(gender) && is_form(&crate::fold(&text[atoms[i - 1].from..atoms[i - 1].to]), &self.own)
                };
                // "The kingdom of God" has three words, but in "a village in Iclod, Romania" it goes on.
                let comma = |gap: &str| gap.contains([',', '，', '،']);
                let only = || (i == 0 || !comma(&text[atoms[i - 1].to..atoms[i].from])) && atoms.get(j).is_none_or(|b| !comma(&text[last.to..b.from]));
                let small = (count == 4 && only() && part.split(' ').next().is_some_and(labels::article)) as usize;
                let short = !ending && !goes_on && (1..=3).contains(&count.saturating_sub(objects + small)) && part.chars().count() > 1 && part.char_indices().all(|c| is_letter(c.1) || sign(c)) && !named;
                // A colon after it makes it a mark, not a meaning.
                let mark = last.after == Sep::Colon || (short_form && count < 3) || name || labels::formula(part).is_some_and(|f| f.0 & labels::FORM > 0);
                // "See --Matt. xxiii. 27"
                let mark = mark || (last.after == Sep::Dash && matches!(labels::mark(part), Some(Mark::Group(Kind::See))));
                // "Same as <a>Locomotive</a>, 2, above".
                let refers = |n: usize| i >= n && taken[i - n] && atoms[i - n].look.link > 0;
                let follows = refers(1) || (refers(2) && counts(&text[atoms[i - 1].from..atoms[i - 1].to]));
                let mark = mark || (follows && count == 1 && labels::elsewhere(part, &text[last.to..]));
                // "Обмаслить что; -ся, быть обмасливаему": an ending is no word, though "-heit" is "-ness".
                let ends_another = || {
                    let begins = atoms[i].from + text[atoms[i].from..].find(is_word).unwrap_or(0);
                    text[..begins].ends_with('-') && !text[..begins].ends_with("--")
                };
                let mark = mark || (i > 0 && count == 1 && !self.affix && part.chars().count() <= 4 && ends_another());
                // "То, что пролито; тот, кто поёт": what the clause belongs to means nothing alone.
                let clause = short && !mark && atoms[i].before == Sep::Item && labels::clause(part);
                if clause && beside == i {
                    let left = self.facts.pieces.len() - 1;
                    self.facts.pieces.truncate(left);
                    (from, start, beside, held) = (from.min(left), start.min(left), usize::MAX, None);
                    near.clear();
                }
                let mark = mark || clause;
                let look = atoms[i..j].iter().any(|a| a.look.style != 0);
                self.facts.plain += if look { 0 } else { count as u32 };
                self.facts.count += if head || cited { 0 } else { count as u32 };
                if short && !mark {
                    beside = j;
                    held = Some(self.facts.pieces.len());
                    near.push(count <= 2 && part.rsplit(' ').next().is_some_and(|w| w.starts_with(char::is_uppercase)) && text[last.to..].starts_with('.'));
                    let cut = objects > 0 && text[last.to..].starts_with('.') && object(part);
                    // "Honour/honor" are two, "km/h" and "I/O-bound" are not.
                    let both = part.split_once('/').filter(|(a, b)| !part.contains([' ', '-']) && !b.contains('/') && a.chars().count().min(b.chars().count()) > 2);
                    let (one, other) = both.map_or((part, None), |(a, b)| (a, Some(b)));
                    for word in std::iter::once(one).chain(other) {
                        self.facts.pieces.push(Piece { text: if cut { format!("{word}.") } else { word.to_string() }, pos: self.pos, alone: true, place, plain: !look, whole: true, indent, line: self.line, part: self.part, sentence: self.sentence });
                    }
                } else if !mark && part.chars().any(is_letter) {
                    alone &= count <= 5 && self.facts.pieces.len() - from >= 2 && !part.split(' ').next().is_some_and(conjunction);
                    longer += 1;
                    whole = false;
                    near.clear();
                }
            }
            i = j;
            let between = &text[last.to..atoms.get(i).map_or(text.len(), |a| a.from)];
            let part_ends = between.contains(['|', '‖', '¦', '•', '■', '♦', '◆', '▪', '●']);
            // "a prefix of adverbs, e. g. at once, from afar": the sentence goes on.
            let inside = short_form && (from < self.facts.pieces.len() || !alone);
            // "Of wine, cider, etc.: sparkling" has come to an end there.
            let inside = inside && !(last.after == Sep::Colon && labels::ends(part));
            let stops = i >= atoms.len() || part_ends || matches!(last.after, Sep::Stop | Sep::Colon | Sep::Dash) && !inside;
            if last.after == Sep::Colon && last.depth == 0 && plain(j - 1) && !number && !letter && from < self.facts.pieces.len() {
                // "Physik, Medizin: Methode, die...": all that stands there may be marks. "To crown,
                // to coronate: to declare king" is the same in another dictionary, so they are not
                // sure. "Praise, glorify: "extol the virtues"" are, and so are "обходный, окольный,
                // преимущ. в выражении: кружным путём".
                let example = atoms.get(i).is_some_and(|a| a.look.role == Role::Example) || text[last.to..].trim_start_matches([':', ' ', '\n']).starts_with(['"', '“', '„', '«', '‘']);
                if !example && !labels::of_phrases(part) {
                    self.facts.pieces[from..].iter_mut().for_each(|p| p.alone = false);
                    from = self.facts.pieces.len();
                    said = true;
                }
            }
            if stops || between.contains([';', '；', '؛']) {
                // "Record, state, note, register, make a memorandum of" is a list of words, "legs,
                // arms, or wings of unusual size" and "glad, a thing that brings joy" are not.
                alone &= is_list(self.facts.pieces.len() - from, longer);
                longer = 0;
                said |= from < self.facts.pieces.len() || !alone;
                self.facts.pieces[from..].iter_mut().for_each(|p| p.alone = alone);
                (from, alone) = (self.facts.pieces.len(), true);
                self.part += 1;
            }
            // "Of somebody. To cover; to hide": after one word the definition may still come.
            let short = !one_word && whole && start + 1 == from && !part.contains(' ');
            if stops {
                self.facts.pieces[start..].iter_mut().for_each(|p| p.whole = whole);
                one_word = short;
                (start, whole, head, example) = (from, true, false, false);
                self.sentence += 1;
            }
            // In a line with a list only the first sentence surely tells what the word means.
            let over = listed && (place == Place::Later || part_ends);
            if number || (letter && marked && !cited) {
                self.facts.numbered |= number;
                (head, cited, example) = (false, false, false);
                place = Place::Sense;
            } else if part_ends {
                place = Place::Line;
                cited = false;
            } else if last.after == Sep::Stop && !short_form && !(stops && short) {
                place = Place::Later;
            }
            if over {
                place = Place::Later;
            }
        }
        self.number = place == Place::Sense && from == had && !said;
        if heading {
            self.translated.1 = self.facts.count;
        }
        if self.custom.told || self.facts.pieces[had..].iter().any(|p| !p.alone) {
            self.facts.mixed.push(Line { number: self.line, under, text: text.to_string() });
        }
        let one = atoms.iter().filter(|a| a.depth == 0).count() == 1 && self.facts.pieces.len() == had + 1;
        self.facts.tail = one && atoms.last().is_some_and(|a| a.depth == 0 && a.before == Sep::Bracket && a.after == Sep::End);
    }
}

/// A piece without marks and numbers that are no part of it: "*ANAT* сустав", "клевок _II". A
/// number at the very end of a line, "souffle 2.", belongs to the next one.
fn bare(mut part: &str, ends: bool) -> &str {
    let mark = |w: &str| w.contains(is_letter) && !w.contains(char::is_lowercase);
    while let Some((_, rest)) = part.split_once(' ').filter(|(first, _)| first.ends_with('*') && mark(first)) {
        part = rest.trim_start_matches(|c: char| !is_word(c));
    }
    while let Some((rest, last)) = part.rsplit_once(' ') {
        let roman = || last.strip_prefix('_').is_some_and(|n| !n.is_empty() && n.chars().all(|c| matches!(c, 'I' | 'V' | 'X')));
        let next = || ends && last.len() <= 2 && last.chars().all(|c| c.is_ascii_digit()) && last != "1" && rest.contains(is_letter);
        if !(last.starts_with('*') && mark(last) || roman() || next()) {
            break;
        }
        part = rest.trim_end_matches(|c: char| !is_word(c));
    }
    part
}

/// Whether the piece `n` is a mark of gender and the phrase goes on behind it: "casa <i>f</i> de
/// campo". In "casa <i>f</i> hogar <i>m</i>" each word has its own.
fn behind_gender(text: &str, atoms: &[Atom], n: usize) -> bool {
    let (Some(before), Some(a), Some(after)) = (n.checked_sub(1).map(|n| &atoms[n]), atoms.get(n), atoms.get(n + 1)) else { return false };
    if !labels::gender(&text[a.from..a.to]) {
        return false;
    }
    // Nothing but a space and brackets of its own.
    let left = |gap: &str| gap.starts_with(char::is_whitespace) && gap.trim_start().len() <= 1 && !gap.contains(is_word) && gap.trim_start().chars().all(|c| "([<{".contains(c));
    let right = |gap: &str| gap.ends_with(char::is_whitespace) && matches!(gap.trim_end().trim_start_matches('.'), "" | ")" | "]" | ">" | "}");
    let word = |c: char| is_letter(c) || matches!(c, ' ' | '-' | '\'' | '’');
    let (open, close) = (&text[before.to..a.from], &text[a.to..after.from]);
    let marked = before.depth == after.depth && (a.look.role == Role::Label || a.look.style != before.look.style || open.trim_start() != "");
    let own = atoms.get(n + 2).is_some_and(|b| labels::gender(&text[b.from..b.to]) && left(&text[after.to..b.from]));
    marked && !own && left(open) && right(close) && text[before.from..before.to].chars().all(word) && text[after.from..].starts_with(char::is_lowercase)
}

/// "From Proto-Slavic *voda, see water": what follows a form that nobody has written down is
/// about where that one comes from, not about the word of the article.
fn of_origin(before: &str) -> bool {
    let last = before.split_whitespace().next_back().unwrap_or("");
    last.trim_start_matches(['(', '[', '«']).strip_prefix('*').is_some_and(|form| form.starts_with(is_letter))
}

/// Whether a word in a phrase is this one with another ending: "отказать от дома" has "дом".
fn begins(word: &str, of: &str) -> bool {
    let (same, long) = (word.chars().zip(of.chars()).take_while(|(a, b)| a == b).count(), of.chars().count());
    same >= if long < 3 { long } else { (long - 1).min(3) } && same * 2 >= long
}

/// The same for a word that has to be this one: "green" is "greenest", but "stored" is not "storehouse".
fn is_form(word: &str, of: &str) -> bool {
    let same = word.chars().zip(of.chars()).take_while(|(a, b)| a == b).count();
    word == of || (of.chars().count() > 2 && begins(word, of) && word.chars().count().max(of.chars().count()) <= same + 3)
}

/// "ant.", "see also fast"
fn captioned(text: &str) -> bool {
    mark(text).is_some() || labels::lead(text).is_some()
}

/// "{Air port}, {Bridle port}, etc. See under {Air}, {Bridle}": phrases of one word, none of
/// which tells what another is.
fn one_by_one(text: &str, atoms: &[Atom]) -> bool {
    let part = |a: &Atom| &text[a.from..a.to];
    let see = |a: &Atom| part(a).split(' ').next().is_some_and(|w| matches!(mark(w), Some(Mark::Group(Kind::See))));
    let list: Vec<&Atom> = atoms.iter().filter(|a| a.depth == 0).take(LISTED).collect();
    // "And", "etc."
    let names = list.iter().take_while(|a| a.look.link > 0 || part(a).len() < 5).count();
    names > 1 && list[1].look.link > 0 && list.get(names).is_some_and(|a| see(a))
}

/// The link that goes on a list of them: from `n` on nothing but "or" stands before it, or a mere
/// comma where `commas` do. In "opposed to {light}, {dark} colours" the second one only begins
/// a phrase.
fn next_link(text: &str, atoms: &[Atom], n: usize, commas: bool) -> Option<usize> {
    let part = |a: &Atom| &text[a.from..a.to];
    let last = &atoms[n - 1];
    let next = n + atoms.get(n).is_some_and(|a| a.look.link == 0 && conjunction(part(a))) as usize;
    let a = atoms.get(next).filter(|a| a.look.link > 0 && (a.look.link != last.look.link || a.look.link == BRACES) && a.depth == last.depth && a.look.kind.is_none())?;
    let gap = text[last.to..a.from].trim_matches([' ', ',', '{', '}']);
    let listed = if gap.is_empty() { commas && text[last.to..a.from].contains(',') } else { conjunction(gap) };
    let ends = a.after != Sep::Look || atoms.get(next + 1).is_some_and(|b| b.look.link == 0 && conjunction(part(b)));
    (listed && ends).then_some(next)
}

/// The link in "10^{2} = 100" and "x^{n}", while "{C}" is a language and the word "a" may be linked in a wiki.
fn is_power(text: &str, link: u32) -> bool {
    let mut chars = text.chars();
    let first = chars.next().filter(|_| chars.next().is_none());
    first.is_some_and(|c| c.is_ascii_digit() || (link == BRACES && c.is_ascii_lowercase()))
}

/// The "J" of "J. Fletcher".
fn is_initial(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(char::is_uppercase) && chars.next().is_none()
}

/// "i", "xi", "vii" and others below a hundred.
fn lower_numeral(text: &str) -> bool {
    let (tens, ones) = text.split_at(text.find(['i', 'v']).unwrap_or(text.len()));
    ["", "x", "xx", "xxx", "xl", "l", "lx", "lxx", "lxxx", "xc"].contains(&tens) && ["", "i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix"].contains(&ones)
}

fn kind_of(a: &Atom) -> Option<Kind> {
    a.look.kind
}

/// Signs that stand for "see" and "the same as".
fn is_sign(c: char) -> bool {
    matches!(c, '→' | '⇒' | '➔' | '⇨' | '↑' | '↗' | '➡' | '☞' | '=' | '≈' | '≠')
}

/// A phrase goes on after another word for this piece: "a Scottish (or Scotch) reel".
fn broken(text: &str, a: &Atom) -> bool {
    let inner = start(&text[a.to..], 80).trim_start().strip_prefix(['(', '[']);
    let Some((word, rest)) = inner.and_then(|t| t.split_once([')', ']'])) else { return false };
    word.split(' ').next().is_some_and(conjunction) && rest.trim_start().starts_with(is_word)
}

/// A part of speech in brackets: "house (n.)", "rule <v>", and not a sound "h[a^]" or
/// the first item of a list "(a)".
fn in_brackets(text: &str, a: &Atom) -> bool {
    let part = &text[a.from..a.to];
    let beside = |c: Option<char>| c.is_some_and(is_word);
    a.depth > 0
        && part.chars().all(|c| is_letter(c) || c.is_whitespace() || matches!(c, '.' | '&' | '-' | '/'))
        && (part != "a" || a.after == Sep::Stop)
        && !beside(text[..a.from].trim_end_matches(is_bracket).chars().next_back().filter(|_| text[..a.from].ends_with(is_bracket)))
        && !beside(text[a.to..].trim_start_matches(is_bracket).chars().next().filter(|_| text[a.to..].starts_with(is_bracket)))
        && pos(part).is_some()
}
fn is_bracket(c: char) -> bool {
    matches!(c, '(' | '[' | '<' | ')' | ']' | '>')
}

/// What comes after a bracket is a letter with its mark or two in one: "^u]te", "=a]ge", "94]l",
/// "ae]sar". A note is a number and no part of the word: "glad[2], merry".
fn letter_in_brackets(text: &str) -> bool {
    let b = text.as_bytes();
    let n = b.iter().take(4).position(|c| *c == b']').unwrap_or(0);
    let sign = |c: &u8| matches!(c, b'^' | b'\'' | b'`' | b'"' | b'=' | b'~' | b'.' | b',' | b'*' | b'-' | b'/' | b':');
    let code = |c: &u8| c.is_ascii_hexdigit() && !c.is_ascii_lowercase();
    match n {
        2 | 3 if b[..n].iter().filter(|c| sign(c)).count() == n - 1 => b[..n].iter().any(u8::is_ascii_alphabetic),
        2 => matches!(&b[..2], b"ae" | b"oe" | b"AE" | b"OE") || (b[..2].iter().all(code) && b.get(3).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'[')),
        _ => false,
    }
}

/// "Aussi glad" without the "also".
fn also(part: &str) -> &str {
    part.split_once(' ').filter(|p| labels::also(p.0)).map_or(part, |p| p.1.trim_start())
}

/// The first bytes of a text: nothing may look through all of a long line for each piece of it.
fn start(text: &str, most: usize) -> &str {
    let end = (0..=text.len().min(most)).rev().find(|i| text.is_char_boundary(*i));
    &text[..end.unwrap_or(0)]
}

/// "▪ I. can … ▪ II. can …": what follows the number of the first part, when an article has some.
pub fn first_part(text: &str) -> Option<&str> {
    let text = text.trim_start_matches(|c: char| !is_word(c)).strip_prefix(['I', '1'])?;
    let rest = text.strip_prefix(['.', ')']).unwrap_or(text);
    // Not in "I can" and "1.5".
    let ends = rest.is_empty() || rest.starts_with('\n') || (rest.len() < text.len() && rest.starts_with(char::is_whitespace));
    ends.then(|| rest.trim_start())
}

/// How few brackets are open somewhere between two pieces, when so many are after the first.
fn lowest(between: &str, mut depth: u8) -> u8 {
    let mut least = depth;
    for c in between.chars().filter(|c| is_bracket(*c)) {
        depth = if matches!(c, '(' | '[' | '<') { depth.saturating_add(1) } else { depth.saturating_sub(1) };
        least = least.min(depth);
    }
    least
}

/// A line that begins as a list: a short piece and a comma after it.
fn lead(text: &str, atoms: &[Atom]) -> bool {
    let mut it = atoms.iter().filter(|a| a.look.role == Role::Text && a.depth == 0);
    it.next().is_some_and(|a| text[a.from..a.to].split_whitespace().count() <= ITEM && matches!(a.after, Sep::Item | Sep::End | Sep::Bracket))
}

/// What stands before a colon in a list is a mark of the words after it: "<i>colloq., dated:</i>
/// glad". Answers the number of the piece that comes next.
fn label(text: &str, atoms: &[Atom], n: usize) -> Option<usize> {
    let style = atoms[n].look.style;
    let mut words = 0;
    for (i, a) in atoms.iter().enumerate().skip(n) {
        let part = &text[a.from..a.to];
        words += part.split_whitespace().count();
        if words > 8 {
            return None;
        }
        // It looks the same up to its colon. In a plain text a comma may as well part words of the list.
        let goes = match a.after {
            Sep::Colon => return Some(i + 1),
            Sep::Look => true,
            Sep::Item | Sep::Bracket | Sep::Dash => style != 0 && !text[a.to..].trim_start().starts_with([';', '；', '؛']),
            Sep::Stop => style != 0 && !part.contains(' ') && part.chars().count() <= 8,
            Sep::End => false,
        };
        if !goes || atoms.get(i + 1).is_none_or(|b| b.look.style != style) {
            return None;
        }
    }
    None
}

/// "MAISON", but not "Maison" and "A".
fn in_capitals(word: &str) -> bool {
    word.chars().count() > 1 && !word.contains(char::is_lowercase) && word.contains(char::is_uppercase)
}

/// "Ср. Вундт, "Логика"", "ср. "Мята, ее разведение"": a writer or a book, and no word.
fn cites(text: &str, a: &Atom) -> bool {
    let quote = ['"', '«', '„', '“', '”', '»'];
    let (part, after) = (&text[a.from..a.to], &text[a.to..]);
    // "(см. "по" в 4 знач.)" and "called also "the river of Egypt,"" name a word.
    if text[..a.from].ends_with(quote) || part.starts_with(quote) {
        return !after.trim_start_matches([',', '.']).starts_with(quote) && !part.trim_start_matches(quote).contains(quote);
    }
    part.rsplit(' ').next().is_some_and(|w| w.starts_with(char::is_uppercase)) && after.strip_prefix(',').is_some_and(|t| t.trim_start().starts_with(quote))
}

/// "彼・あれ・1": some dictionaries of Japanese name a word, how it is read and the number of its meaning.
fn with_reading(text: &str) -> Option<[&str; 2]> {
    let kana = |text: &str| text.chars().all(|c| matches!(c, '\u{3040}'..='\u{30ff}'));
    let mut parts = text.split('・');
    let words = [parts.next()?, parts.next()?];
    // "ジョン・スミス" is a name.
    (kana(words[1]) && !kana(words[0]) && parts.all(|p| p.bytes().all(|b| b.is_ascii_digit()))).then_some(words)
}

/// Words between two names of one thing.
fn either(text: &str) -> bool {
    matches!(text, "or" | "ou" | "oder" | "или" | "o" | "czyli")
}
/// Words that join the parts of a list.
fn conjunction(text: &str) -> bool {
    text.len() <= 8 && matches!(crate::fold(text).as_str(), "and" | "or" | "und" | "oder" | "et" | "ou" | "y" | "o" | "e" | "и" | "или" | "a" | "i" | "also" | "auch" | "тж")
}

/// The last word of a list without "and" before it: "and sad", "а также дом".
fn joined(text: &str) -> &str {
    let and = |word: &str| matches!(&*word.to_lowercase(), "and" | "or" | "nor" | "und" | "oder" | "et" | "ou" | "и" | "или" | "а") || labels::also(word);
    let mut rest = text;
    while let Some((_, tail)) = rest.split_once(' ').filter(|p| and(p.0)) {
        rest = tail.trim_start();
    }
    // "<a>glad</a>, and also <a>merry</a>"
    if and(rest) { text } else { rest }
}

/// The last two words of a text, folded.
fn last_words(text: &str) -> String {
    let mut words: Vec<&str> = text.rsplit(|c: char| !is_word(c)).filter(|w| !w.is_empty()).take(2).collect();
    words.reverse();
    crate::fold(&words.join(" "))
}

/// A link with other words on either side and nothing between.
fn in_sentence(atoms: &[Atom], n: usize) -> bool {
    let before = n > 0 && atoms[n].before == Sep::Look && atoms[n - 1].look.role == Role::Text;
    let after = atoms[n].after == Sep::Look && atoms.get(n + 1).is_some_and(|a| a.look.role == Role::Text);
    before || after
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rels(html: &str, words: &str) -> String {
        let words: Vec<String> = words.split(' ').map(|w| w.replace('_', " ")).collect();
        let mut known = |w: &str| words.iter().any(|x| crate::fold(x) == crate::fold(w));
        let facts = read(html, "word", Custom::default(), &mut known);
        facts.rels.iter().map(|r| format!("{:?}:{}", r.kind, r.word)).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn pieces_between_commas() {
        let facts = read("<i>adj</i> счастливый; довольный, весёлый; очень рад видеть вас, рад<br>2) <i>n</i> радость", "word", Custom::default(), &mut |_| false);
        let said: Vec<_> = facts.pieces.iter().map(|p| (p.text.as_str(), p.pos, p.alone)).collect();
        let (a, n) = (Some(Pos::Adjective), Some(Pos::Noun));
        assert_eq!(said, [("счастливый", a, true), ("довольный", a, true), ("весёлый", a, true), ("рад", a, false), ("радость", n, true)]);
        // An ending with the gender behind it, and a word as short as that.
        let texts = |html: &str, word: &str| read(html, word, Custom::default(), &mut |_| false).pieces.into_iter().filter(|p| p.alone).map(|p| p.text).collect::<Vec<_>>();
        assert_eq!(texts("2. в знач. сущ. рукопашная, ой, ж. Драка", "рукопашный"), ["Драка"]);
        assert_eq!(texts("Cave, den, grot.", "cavern"), ["Cave", "den", "grot"]);
        assert_eq!(texts("Glad. Mirth (or) Plaut. ii. 3, 24", "word"), ["Glad"]);
        assert_eq!(texts("/ata/ /atˈe&lt;sup&gt;j&lt;/sup&gt;ista/ &lt;n&gt;<br>atheist", "ateista"), ["atheist"]);
        // The end of an article may be its only translation, or the next headword.
        assert_eq!(texts("Trenner /tʁɛnɐ/ &lt;n, masc&gt;<br>separator &lt;n&gt;", "trenner"), ["separator"]);
        assert_eq!(texts("Glad. [1913 Webster]<br>[1913 Webster] Happily", "word"), ["Glad"]);
        // A mark of gender inside of a phrase, or behind each of two words.
        assert_eq!(texts("operador <i>m</i> del sistema, técnico <i>m</i>; casa (f) de campo", "word"), ["operador del sistema", "técnico", "casa de campo"]);
        assert_eq!(texts("casa <i>f</i> hogar <i>m</i> (pl. casas); fiesta (f), feria", "word"), ["casa", "hogar", "fiesta", "feria"]);
    }

    /// A list before a colon tells what the text after it is about, but not always.
    #[test]
    fn pieces_before_a_colon() {
        let texts = |html: &str| read(html, "word", Custom::default(), &mut |_| false).pieces.into_iter().map(|p| format!("{}{}", p.text, if p.alone { "" } else { "?" })).collect::<Vec<_>>().join(", ");
        assert_eq!(texts("Physik, Medizin: Methode"), "Physik?, Methode");
        assert_eq!(texts("of wine, cider, etc.: sparkling, fizzy"), "of wine?, cider?, sparkling, fizzy");
        assert_eq!(texts("то же, рука в знач.: власть, влияние"), "то же?, власть, влияние");
        // An example, an expression, and a colon that is not about the list.
        assert_eq!(texts("praise, glorify, or honor: \"extol the virtues\""), "praise, glorify, extol the virtues");
        assert_eq!(texts("обходный, окольный, преимущ. в выражении: кружным путём"), "обходный, окольный, кружным путём");
        assert_eq!(texts("красноречивый, сладкоречивый (собственно: источающий мёд)"), "красноречивый, сладкоречивый");
        // What a clause belongs to means nothing without it.
        assert_eq!(texts("то, что пролито; избыток, излишек, который остался"), "избыток");
        assert_eq!(texts("taki, który cieszy się; radosny"), "radosny");
    }

    /// "A" may be an adjective, "part" a participle, "с" a noun and "opposite" a caption, but
    /// among translations they are words.
    #[test]
    fn marks_that_are_words() {
        let texts = |html: &str| read(html, "word", Custom { foreign: true, ..Custom::default() }, &mut |_| false).pieces.into_iter().filter(|p| p.alone).map(|p| p.text).collect::<Vec<_>>().join(", ");
        assert_eq!(texts("a spiderweb, serial number; с двойным дном"), "a spiderweb, serial number, с двойным дном");
        assert_eq!(texts("Part, share<br>part"), "Part, share, part");
        assert_eq!(texts("A, n. glad<br>noun<br>merry, adj.; <b>part</b> gone"), "glad, merry, gone");
        // "V:" is "see" before a word, and a verb where it stands above the translations.
        assert_eq!(texts("v:<br>glad, merry"), "glad, merry");
        assert_eq!(rels("v:<br>glad, merry<br>ср.<br>joy<br>ср.: day", "glad merry joy day"), "See:day");
        assert_eq!(rels("opposite<br>glad, merry", "glad merry"), "");
        assert_eq!(rels("Synonyms<br>glad, merry", "glad merry"), "Syn:glad Syn:merry");
    }

    /// What dictionaries write into a piece that is no part of it, and what makes one word.
    #[test]
    fn signs_in_pieces() {
        let of = |html: &str, word: &str| read(html, word, Custom::default(), &mut |_| false).pieces.into_iter().filter(|p| p.alone).map(|p| p.text).collect::<Vec<_>>().join(", ");
        let texts = |html: &str| of(html, "word");
        assert_eq!(texts("*ANAT* сустав, *PL* дни; клевок _II"), "сустав, дни, клевок");
        assert_eq!(texts("1. souffle 2.<br>2. bruit, vent"), "souffle, bruit, vent");
        assert_eq!(texts("apple‐tree, non‑stop; honour/honor; km/h, I/O‐bound, a glad/merry day"), "apple‐tree, non‑stop, honour, honor, km/h, I/O‐bound, a glad/merry day");
        // An ending is no word, but in the article of an affix.
        assert_eq!(texts("трясти, -ся; glad, -ness"), "трясти, glad");
        assert_eq!(of("-er, -or; -ness", "-dor"), "er, or, ness");
    }

    /// One long expression does not spoil a list of words, but words before the end of a sentence
    /// are no list.
    #[test]
    fn long_pieces_in_lists() {
        let texts = |html: &str| read(html, "word", Custom::default(), &mut |_| false).pieces.into_iter().filter(|p| p.alone).map(|p| p.text).collect::<Vec<_>>().join(", ");
        assert_eq!(texts("Record, state, note, register, make a memorandum of"), "Record, state, note, register");
        assert_eq!(texts("Glad, merry, on top of the world, gay, happy"), "Glad, merry, gay, happy");
        assert_eq!(texts("legs, arms, or wings of unusual size"), "");
        assert_eq!(texts("Record, state, note, register, and all that is told"), "");
        assert_eq!(texts("Record, state, and that is all of it, note, register"), "");
        // An article and three marks of objects leave no word at all.
        assert_eq!(texts("s jdn jdm etw"), "");
        // An article is not counted, unless the sentence goes on.
        assert_eq!(texts("a source of income; glad"), "a source of income, glad");
        assert_eq!(texts("a village in Iclod, Cluj County, Romania; glad"), "glad");
    }

    /// "Chanteur", and below it "jemand, der singt".
    #[test]
    fn explanations_under_translations() {
        struct German;
        impl Manner for German {
            fn own(&self) -> bool {
                false
            }
            fn apart(&self) -> bool {
                false
            }
            fn prose(&self) -> bool {
                false
            }
            fn known(&self, w: &str) -> Known {
                match w {
                    "laufen" | "rennen" | "jemand" | "mut" | "person" => Known::Headword,
                    "der" => Known::Usual,
                    _ => Known::No,
                }
            }
        }
        let of = |html: &str, told: bool| {
            let facts = read(html, "Wort", Custom { told, foreign: true, ..Custom::default() }, &mut |_| false);
            [facts.meanings("Wort", &German), facts.explained("Wort", &German)].map(|m| m.into_iter().map(|m| m.text).collect::<Vec<_>>().join(", ")).join(" | ")
        };
        let run = "Wort /vɔʁ(ə)t/ /vɔːt/ &lt;n&gt;<br>courir, galoper<br>laufen, rennen, eilen";
        assert_eq!(of(run, true), "courir, galoper | laufen, rennen");
        assert_eq!(of(run, false), "courir, galoper, laufen, rennen, eilen | ");
        assert_eq!(of("chanteur<br>jemand, der singt; Person, die singt", true), "chanteur | ");
        // A translation may be a word of both languages.
        assert_eq!(of("1. courage<br>Mut<br>2. confiance, person<br>Mut, Person", true), "courage, confiance, person | Mut, Person");
        // One translation for two meanings.
        assert_eq!(of("1. anatomie 2.<br>Mut<br>3.<br>Lehre, Person<br>2. corps", true), "anatomie, corps | Mut, Person");
        // Explanations with numbers of their own.
        assert_eq!(of("1. tomber<br>1. rennen<br>2. rouler<br>2. laufen<br>3. aller 2.<br>4. Person", true), "tomber, rouler, aller | rennen, laufen, Person");
        assert_eq!(of("tomber<br>2. rennen", true), "tomber | rennen");
        assert_eq!(of("Wor-t /vɔʁ(ə)t/ &lt;n&gt;<br>tomber<br>rennen", true), "tomber | rennen");
        assert_eq!(of("<ol><li>tomber<br>rennen</li><li>rouler<br>laufen</li></ol>", true), "tomber, rouler | rennen, laufen");
    }

    #[test]
    fn meanings_of_a_word() {
        let of_linked = |html: &str, word: &str, own: bool, links: &str| {
            struct Small(bool);
            impl Manner for Small {
                fn own(&self) -> bool {
                    self.0
                }
                fn apart(&self) -> bool {
                    false
                }
                fn prose(&self) -> bool {
                    false
                }
                fn known(&self, w: &str) -> Known {
                    match w {
                        "glad" | "merry" | "wood" | "metal" => Known::Headword,
                        "as" => Known::Usual,
                        _ => Known::No,
                    }
                }
            }
            let facts = read(html, word, Custom::default(), &mut |w| w == links);
            facts.meanings(word, &Small(own)).into_iter().map(|m| m.text).collect::<Vec<_>>().join("|")
        };
        let of = |html: &str, word: &str, own: bool| of_linked(html, word, own, "");
        assert_eq!(of("счастливый; happy man; ради кого-л.; что-л., книжн. удачный", "happy", false), "счастливый|удачный");
        assert_eq!(of("heureux, content; happy birthday", "happy", false), "heureux|content");
        assert_eq!(of("vlk, krk; jmd", "Wolf", false), "vlk|krk");
        assert_eq!(of("n: <i>die pl.</i> <b>maisons</b>", "Häuser", false), "maisons");
        assert_eq!(of("heureux; content, Plaut. Mil. ii. 3, 24; joyeux, Martial, xi. 24", "happy", false), "heureux|content|joyeux");
        assert_eq!(of("чешск., польск. дом, жилище; в.-луж., н.-луж. dom; чешск. dům", "house", false), "дом|жилище");
        assert_eq!(of("<i style=\"color:blue\">Ils se répandent souvent à la surface</i>, <i style=\"color:red\">L. Girard</i>, <i style=\"color:green\">Journ. offic.</i>. heureux", "happy", false), "heureux");
        assert_eq!(of("carve sth. out; provide for sb.; sth. new; give sth. to sb.", "schnitzen", false), "carve sth. out|provide for sb.|new|give sth. to sb.");
        assert_eq!(of("Glad, bien sûr! /ɡlˈad/<br>heureux", "glad bien sur", false), "heureux");
        assert_eq!(of("Happy /hˈapi/<br>happy, joyeux", "happy", false), "joyeux");
        assert_eq!(of("baker<br>glad, merry wood that is of metal", "happy", false), "baker");
        assert_eq!(of("heureux<br>Note: content", "happy", false), "heureux");
        assert_eq!(of("glad, merry; a thing of wood, metal", "happy", true), "glad|merry");
        assert_eq!(of("of the kind of; as, glad, merry", "happy", true), "");
        assert_eq!(of("a thing, e. g. wood, metal; glad", "happy", true), "glad");
        // Examples go on to the end of the sentence or to another meaning. A translation has no
        // sentence for them.
        assert_eq!(of("used of people; as, wood; metal; a glad day.<br>Merry", "happy", true), "Merry");
        assert_eq!(of("glad; as, a house of wood; metal; hence, merry", "happy", true), "glad|merry");
        assert_eq!(of("glad, as, a glad house; metal", "happy", true), "glad");
        assert_eq!(of("glad, as, merry", "happy", false), "glad|merry");
        // Whose words were before: the name may look like a mark, and stands after a dash.
        assert_eq!(of("made well; glad. --Ex. xxxii. 9.<br>merry. --Martial, xi. 24", "happy", true), "glad|merry");
        assert_eq!(of("Glad. --Prov. xi. 15<br>xi. 24. Merry", "happy", true), "Glad");
        assert_eq!(of("wood (kept) metal; glad (old); merry", "happy", true), "glad|merry");
        assert_eq!(of("wood, metal, taken from somewhere; merry", "happy", true), "merry");
        assert_eq!(of("1. Glad. Merry. Wood. 2. Metal.<br>wood", "happy", true), "Glad|Merry|Metal");
        assert_eq!(of("<b>1°</b> glad. Wood<br>Metal. Merry", "happy", true), "glad|Wood");
        // In a line with a list what comes after the first sentence is often about something else.
        let listed = |html: &str, own: bool| of_linked(html, "happy", own, "metal");
        assert_eq!(listed("glad, merry. See metal.", true), "glad|merry");
        assert_eq!(listed("glad, merry | wood. See metal.", true), "glad|merry");
        assert_eq!(listed("glad, merry | wood.", true), "glad|merry|wood");
        assert_eq!(listed("heureux, content. Joyeux. See metal.", false), "heureux|content|Joyeux");
        assert_eq!(listed("See metal. Glad, merry.", true), "");
        // An example with its translation, but not the word itself in quotes.
        assert_eq!(of("\"happy birthday\" - joyeux, content<br>\"happy\" - heureux", "happy", false), "heureux");
        // A phrase may go on behind a bracket.
        assert_eq!(of("boire (un coup) vite, heureux; content (fam.); triste; (fam.) gai", "happy", false), "heureux|content|triste|gai");
        // What is no sense of the word: where it came from, examples told by the name of their part.
        let list = "<p><b>Meaning</b></p><ol><li>glad, merry</li><ol><li><i>syn.:</i> metal</li></ol><li>a word more</li></ol><p>From wood, metal.</p>";
        assert_eq!(of(list, "happy", true), "glad|merry");
        assert_eq!(of("<div class=\"content hidden\" id=examples_happy_1><p>metal, wood</div><div class=hidden id=grammar_happy_1>merry</div>", "happy", true), "merry");
        assert_eq!(of("<div id=\"example_1\">merry</div>", "example", true), "merry");
        assert_eq!(of("glad and no word more<br><font color=red>metal</font><div class=\"m3\">wood</div>merry", "happy", true), "merry");
        let line = "<div class=\"pre\">A word that is long enough to be cut in two at the very end of some line,\nglad, merry\nto see.\nmerry</div>";
        assert_eq!(of(line, "happy", true), "merry");
    }

    #[test]
    fn four_ways_to_tell_a_group() {
        for (html, words, want) in [
            // Classes.
            ("<div class=\"xr syn\"><div class=\"ref\">froh</div></div>", "froh", "Syn:froh"),
            ("<span class=\"xr-g\" xt=\"nsyn\"><a href=\"entry://glad\">glad</a></span>", "glad", "Syn:glad"),
            // A caption on the line.
            ("<div class=\"m2\">Syn: Courageous; gallant; stout-hearted. See <a href=\"entry://Gallant\">Gallant</a>.</div>", "courageous gallant stout_hearted", "Syn:Courageous Syn:gallant Syn:stout-hearted See:Gallant"),
            ("<li><i>син.:</i> жилище, жильё, жилплощадь</li>", "жилище жилье", "Syn:жилище Syn:жильё"),
            ("<p>Synonyme de citharède.</p>", "citharede", "Syn:citharède"),
            ("Веселье. (см. радость)", "радость", "See:радость"),
            ("[syn: {felicitous}, {happy}] [ant: {unhappy}]", "felicitous happy unhappy", "Syn:felicitous Syn:happy Ant:unhappy"),
            ("adj 1: showing joy [syn: <a href=\"entry://felicitous\">felicitous</a>] [ant: <a href=\"entry://unhappy\">unhappy</a>]", "felicitous unhappy joy", "Syn:felicitous Ant:unhappy"),
            ("power grids, nets Synonyms: <a href=\"entry://glad\">glad</a>, <a href=\"entry://merry\">merry</a>", "glad merry nets", "Syn:glad Syn:merry"),
            // A caption on a line of its own.
            ("<p><b>Synonymes</b></p><ol><li>béat</li><li>bienheureux</li></ol><p><b>Traductions</b></p><ol><li>happy</li></ol>", "beat bienheureux happy", "Syn:béat Syn:bienheureux"),
            // Marks in a list.
            (
                "<p style=\"font-weight:bold;\">Synonyme:</p><dl><dd>[1, 2] <i><a href=\"umgangssprachlich\">umgangssprachlich</a></i><sup><a href=\"#n9\">[9]</a></sup><i>:</i> <a href=\"Winde\">Winde</a></dd>\
                 <dd>[3] <a href=\"Heim\">Heim</a>; <i>fachsprachlich, <a href=\"Amtssprache\">Amtssprache</a>, sonst veraltet:</i> <a href=\"Obdach\">Obdach</a>; <a href=\"veraltet\"><i>veraltet:</i></a> Logement</dd></dl>",
                "umgangssprachlich winde heim fachsprachlich amtssprache veraltet obdach logement",
                "Syn:Winde Syn:Heim Syn:Obdach Syn:Logement",
            ),
            ("<li><i>син.:</i> малинник; <i>книжн., устар.</i>: рубус; <i>частичн.</i>: хата</li>", "малинник книжн устар рубус частичн хата", "Syn:малинник Syn:рубус Syn:хата"),
            ("<b>Synonyms:</b> glad, merry, informal: jolly", "glad merry informal jolly", "Syn:glad Syn:merry Syn:jolly"),
            ("<li><i>син.:</i> богат, дом — полная чаша, при деньгах</li>", "богат дом при_деньгах", "Syn:богат Syn:при деньгах"),
            ("<p><b>Wortbildungen:</b></p><ul><li><a href=\"Wörtchen\">Wörtchen</a></li><li><i>selten (<a href=\"Jargon\">Jargon</a> der <a href=\"Spieler\">Spieler</a>)</i> <a href=\"Wörtlein\">Wörtlein</a></li></ul>", "wortchen jargon spieler wortlein", "Family:Wörtchen Family:Wörtlein"),
            ("<p><b>Synonymes</b></p><ol><li>air méphitique, air phlogistique <i>(Vieilli)</i> ou <i>(Histoire)</i></li><li>soit, ou, et</li></ol>", "air_méphitique air_phlogistique ou soit et", "Syn:air méphitique Syn:air phlogistique Syn:soit Syn:ou Syn:et"),
            ("<li><i>син.:</i> <i>устар.</i> длань, рука</li>", "устар длань рука", "Syn:длань Syn:рука"),
            // What stands after a list on the level of its caption.
            ("<p><b>Synonymes</b></p><ol><li>logis</li></ol><p><i>(Vers 980)</i> Du moyen français <i>maison</i>, de l’ancien français</p>", "logis moyen_français", "Syn:logis"),
            // Types of references.
            (
                "<div class=\"sr\"><span class=\"com\">=</span> <a href=\"entry://glad\" data-rel=\"synonym\">glad</a> <span class=\"com\">→</span> <a href=\"entry://wheel\" data-rel=\"holonym\">wheel</a>, <a href=\"entry://x\">x</a></div>",
                "glad wheel x",
                "Syn:glad Whole:wheel See:x",
            ),
            ("<table class=grammar><tr><th>Grammar<td>glad<tr><th>Antonym<td>asukha, dukkha<tr><th>Synonym<td>nikāma, phāsu<tr><th>Sanskrit<td>sukha</table>", "glad asukha dukkha nikama phasu sukha", "Ant:asukha Ant:dukkha Syn:nikāma Syn:phāsu"),
            // What goes with the word is no kind of it.
            ("<div><i>Types</i></div><div>a <b>rescue</b> <b>coup</b> word</div>", "a rescue coup word", ""),
            ("<div><i>Types</i></div><div><b>rescue</b> <b>coup</b> words</div>", "a rescue coup word", ""),
            ("<div><i>Types</i></div><div>rescue, coup</div>", "a rescue coup word", "Narrower:rescue Narrower:coup"),
            // A phrase with this word is described at another word of it.
            ("Word. 1. a building. white word (see white). Word of joys (see <a href=\"entry://joy\">joy</a>). 2. a home; see house. Black words - see black; see also hut", "white joy house black hut", "See:house See:hut"),
            // Names of pages.
            ("<p>See also: <a href=\"entry://give-up\">give up</a>, <a href=\"entry://the-mayflower\">Mayflower</a>, <a href=\"entry://well-off\">well-off</a></p>", "give_up the_mayflower the-mayflower give-up well-off", "See:give up See:the mayflower See:well-off"),
        ] {
            assert_eq!(rels(html, words), want, "{html}");
        }
    }

    /// In some wikis each word of a list is a link to its own page.
    #[test]
    fn phrases_made_of_links() {
        let list = |items: &str| {
            let (mut out, mut open) = (String::from("<p><b>Synonyme:</b></p><dl><dd>[1] "), false);
            for part in items.split_inclusive(['[', ']']) {
                let (text, sign) = part.split_at(part.len() - part.ends_with(['[', ']']) as usize);
                let (target, shown) = text.split_once('|').unwrap_or((text, text));
                out += &if open { format!("<a href=\"{target}\">{shown}</a>") } else { text.into() };
                open = sign == "[";
            }
            out + "</dd></dl>"
        };
        let known = "ausser haus nicht daheim reise fort familie freund glad merry jolly alte olle sich freuen haus_und_hof hof ire gehen word";
        for (items, want) in [
            ("[ausser] [haus], auf [reise|Reisen], [nicht] [daheim], nicht [daheim], [fort]", "Syn:fort"),
            ("[freund], Freund der [familie], Freund des [haus|Hauses]", "Syn:freund"),
            ("[ausser] <i>word</i>, [fort]", "Syn:fort"),
            ("der [alte], der Olle, im Haus, [sich] [freuen], sich [freuen]", "Syn:alte Syn:Olle Syn:freuen Syn:freuen"),
            ("[haus] und [hof], [haus] und [fort]", "Syn:haus und hof Syn:haus Syn:fort"),
            ("[glad]/[merry] or [jolly]", "Syn:glad Syn:merry Syn:jolly"),
            ("[glad]/[merry]/Jolly, [fort]", "Syn:glad Syn:merry Syn:fort"),
            ("[glad] <i>colloq.</i>, [merry] n., [jolly] 1", "Syn:glad Syn:merry Syn:jolly"),
            ("[glad] [merry] [jolly]", "Syn:glad Syn:merry Syn:jolly"),
            ("[ire] – gehen", "Syn:ire"),
        ] {
            assert_eq!(rels(&list(items), known), want, "{items}");
        }
        let broader = list("[glad] [Reise], [Reise] [familie], [Familie] [Freund], [Fort]").replace("Synonyme", "Oberbegriffe");
        assert_eq!(rels(&broader, known), "Broader:Reise Broader:Fort");
        // The other sex may have a word of its own.
        let pair = "<p><b>Weibliche Wortformen:</b></p><dl><dd>[1] <a href=\"wordin\">wordin</a>, <a href=\"glad\">glad</a></dd></dl>";
        assert_eq!(rels(pair, "wordin glad"), "Family:wordin Near:glad");
        // Links in the letters of old pages.
        assert_eq!(rels("<P><B>Syn:</B> <A HREF=\"glad\">glad</A>, <A HREF=\"merry\">merry</A></P><UL><LI>jolly</LI></UL>", known), "Syn:glad Syn:merry");
    }

    /// Some articles are books: each piece of them should be looked at a few times, not once
    /// for every other piece.
    #[test]
    fn long_articles() {
        struct Counts(std::cell::Cell<usize>);
        impl Manner for Counts {
            fn own(&self) -> bool {
                true
            }
            fn apart(&self) -> bool {
                false
            }
            fn prose(&self) -> bool {
                false
            }
            fn known(&self, w: &str) -> Known {
                self.0.set(self.0.get() + 1);
                if w.len() % 7 == 3 { Known::Usual } else { Known::Headword }
            }
        }
        const MANY: usize = 5000;
        let word = |i: usize| ["ba", "ke", "li", "mo", "nu", "pa", "re"].iter().enumerate().map(|(n, s)| if i >> (n * 2) & 3 == 0 { "" } else { *s }).collect::<String>() + "x";
        for (what, one) in [("sentences", "_ _ _. "), ("a list", "_, "), ("semicolons", "_, _; "), ("lines", "_, a thing of _<br>"), ("links", "<a href=\"entry://_\">_</a> ")] {
            let html: String = (0..MANY).map(|i| one.replace('_', &word(i))).collect();
            let facts = read(&html, "word", Custom::default(), &mut |_| true);
            let counts = Counts(Default::default());
            facts.meanings("word", &counts);
            assert!(counts.0.get() <= facts.pieces.len() * 8, "{what}: {} for {}", counts.0.get(), facts.pieces.len());
        }
        // Looking through all of the line for each piece of it would take ten seconds here.
        for one in ["ant. _; ", "Syn. _; ant. _. ", "= _; ", "(_ ", "[_ ", "{_ ", "{cf. _ ", "n. {word_}, ", "of {_} (syn. {_}) ", "Note: {_}. ", "_) ", "_ (_) ", "_ (f) ", "_ <i>m</i> ", "word (f) ", "a _ of _, ", "_/_, ", "_-_, -_; ", "word_, _, n. ", "\"_\" ", "_   "] {
            let html: String = (0..).map(|i| one.replace('_', &word(i))).scan(0, |size, s| { *size += s.len(); (*size < 200_000).then_some(s) }).collect();
            let begun = std::time::Instant::now();
            read(&format!("<div class=\"pre\">{html}</div>"), "word", Custom { wrapped: true, cut: true, stuck: true, ..Custom::default() }, &mut |_| true);
            assert!(begun.elapsed().as_secs() < 4, "{one}: {:?}", begun.elapsed());
        }
    }

    /// "…; opposed to glad" after a meaning names an opposite, at its beginning it is the meaning.
    #[test]
    fn meanings_beside_references() {
        let text = |html: &str| read(html, "happy", Custom::default(), &mut |_| true).pieces.iter().filter(|p| p.alone).map(|p| p.text.clone()).collect::<Vec<_>>().join(", ");
        assert_eq!(text(r#"<div>In a merry mood of some kind; gladness. See <a href="entry://joy">joy</a>.</div>"#), "gladness");
        assert_eq!(text(r#"<div>In a merry mood of some kind; gladness; -- called also <a href="entry://joy">joy</a>.</div>"#), "gladness");
        assert_eq!(text(r#"<div>Syn: glad, merry</div>"#), "");
    }

    #[test]
    fn opposites_in_definitions() {
        let known = "glad merry joy the that idealist night coin something in effect с черный ночной spirituel gai antonym of";
        for (html, want) in [
            ("To rejoice; -- opposed to <a href=\"entry://glad\">glad</a>; as, a merry day.", "Ant:glad"),
            ("One who acts, as opposed to an <a href=\"entry://idealist\">idealist</a>.", "Ant:idealist"),
            ("To act; -- called also {merry}, and opposed to {glad} and contrasted with {joy}. To go and opposed to the night.", "Syn:merry Ant:glad Ant:joy"),
            // Lists of links. "Dextrous, Dextrously. Same as {Dexterous}, {Dexterously}" is said of two words.
            ("To act; -- opposed to {glad}, {merry}, or {joy}; as, a day; contrasted with {night}, {coin} collections", "Ant:glad Ant:merry Ant:joy Ant:night"),
            ("To act; -- opposed to {gladly}, {merry}, {merrily} and {joy}; opposed to {gladly}", "Ant:merry Ant:joy"),
            ("To act; -- opposed to {glad} and <a href=\"entry://merry\">merry</a>, <a href=\"entry://joy\">joy</a>. Same as {Night}, {Coin}, etc.", "Ant:glad Ant:merry Ant:joy Syn:Night"),
            ("Opposed to joy or merry.", ""),
            ("A person opposed to joy, opposed to the merry men, opposed to the", ""),
            ("The time of light, as distinguished from the night; contrasted with merry. The opposite of joy.", "Near:night Ant:merry Ant:joy"),
            ("Цвета снега или мела; противоп. черный. Дневной (противоп. ночной). Имея; противоп. \"с\", без", "Ant:черный Ant:ночной"),
            ("Opposite in effect. The reverse of a coin; the reverse of joy.", "Ant:joy"),
            ("The reverse of any men or joy. The opposite of something.", ""),
            ("Moved by nothing. Opposite of <a href=\"entry://glad\">glad</a> or <a href=\"entry://merry\">merry</a>; joy, he kept it. Contrary to joy; opposite to.", "Ant:glad Ant:merry"),
            ("Qui a un corps, par opposition à spirituel. Le contraire de gai.", "Ant:spirituel Ant:gai"),
            ("<b>Antonyms:</b> <a href=\"entry://antonym%28s%29%20of\">antonym(s) of</a>, <a href=\"entry://joy\">joy</a>", "Ant:joy"),
        ] {
            assert_eq!(rels(html, known), want, "{html}");
        }
    }

    /// Definitions name words of the same meaning and wider ones.
    #[test]
    fn words_named_in_definitions() {
        let known = "glad merry joy bread cheese large small dog a_kind_word city soft";
        for (html, want) in [
            ("A bird; -- called also {glad}, {merry}, and the {joy}. The {city}.", "Syn:glad Syn:merry Syn:joy"),
            ("The same; written also <a href=\"entry://glad\">glad</a>; same as the {merry}.", "Syn:glad Syn:merry"),
            // Of another person of the sentence.
            ("A man, commonly called a merry, may go. A thing. Formerly called joy.", "Syn:joy"),
            ("The music of a dance; often called a merry (or a joy) dance.", ""),
            ("A kind of bread. A type of bread or cheese.", "Broader:bread Broader:bread Broader:cheese"),
            ("A type of small, soft bread. A breed of large and powerful dogs. A type of bread that is soft.", ""),
            ("A type of bread, Panis albus. A type of a kind.", "Broader:bread"),
            ("A type of {small} and {large} {dog}. A kind of {dog} that is soft.", "Broader:dog"),
        ] {
            assert_eq!(rels(html, known), want, "{html}");
        }
        let usual = ["often".to_string()];
        let named = |html: &str, custom| read(html, "word", custom, &mut |w| ["city", "joy", "cheese", "soft"].contains(&w)).rels.into_iter().map(|r| r.word).collect::<Vec<_>>();
        // A word that many definitions have does not go on with a list of adjectives.
        assert_eq!(named("A type of cheese, often white. A type of soft, white cheese.", Custom { usual: &usual, ..Custom::default() }), ["cheese"]);
        // In an Italian dictionary with English definitions "city" is an Italian word.
        assert_eq!(named("Rural, as opposed to city. A kind of city. Synonym of joy.", Custom { foreign: true, ..Custom::default() }), ["joy"]);
    }

    /// A star stands for more than a form that nobody has written down.
    #[test]
    fn references_after_other_stars() {
        for html in ["\\Le`ga*tu\"ra\\ (l[asl]`g[.a]*t[=oo]\"r[.a]), n. [It. See ligature.]", "<i>/los'*j/</i> n. See ligature", "*Glad, merry. See ligature"] {
            assert_eq!(rels(html, "ligature"), "See:ligature", "{html}");
        }
    }

    /// What an article says of a phrase inside it is not about its word.
    #[test]
    fn entries_inside_an_entry() {
        let line = |level: u8, text: &str| format!("<div class=\"m{level}\">{text}</div>");
        let [green, plant, syn] = [
            "<a href=\"entry://emerald%20green\">Emerald green</a> (Chem.), a pigment; -- called also <a href=\"entry://glad\">glad</a>. See <a href=\"entry://joy\">Joy</a>.",
            "(b) A plant; -- called also <a href=\"entry://merry\">merry</a>.",
            "Syn: Jolly.",
        ];
        let words = "glad joy merry jolly emerald_green";
        let of = |html: String, own: &str| {
            let words: Vec<String> = words.split(' ').map(|w| w.replace('_', " ")).collect();
            let f = read(&html, own, Custom::default(), &mut |w| words.contains(&crate::fold(w)));
            let list = |all: Vec<String>| all.join(" ");
            (list(f.rels.iter().map(|r| format!("{:?}:{}", r.kind, r.word)).collect()), list(f.links.iter().map(|l| l.word.clone()).collect()))
        };
        let all = line(1, "Green, a. Having the color of grass.") + &line(1, green) + &line(2, plant) + &line(1, syn);
        assert_eq!(of(all, "green"), ("Syn:Jolly".into(), "Emerald green glad Joy merry".into()));
        // The same lines tell of the phrase when it has an article of its own, and a word may stand with its article.
        assert_eq!(of(line(1, green), "emerald green").0, "Syn:glad See:Joy");
        let two = "<b>Green leaf</b>, or <b>Green gold</b>, a kind of brass; -- called also <a href=\"entry://glad\">glad</a>.";
        assert_eq!((of(line(1, two), "green").0, of(line(1, two), "greenest").1), (String::new(), "glad".into()));
        assert_eq!(of(line(1, "<b>to green</b>, to make green. Syn.: jolly"), "green").0, "Syn:jolly");
        assert_eq!(of(line(1, "<b>See merry</b> [web]"), "merri").0, "See:merry");
        // Definitions have words of one root with the word, or the word itself.
        let def = |text: &str, more: &str| format!("<span class=\"def\">{text}</span>{more}");
        let list = "<span class=\"xrefs\" xt=\"nsyn\"><span class=\"prefix\">synonym</span> <a href=\"entry://glad\">glad</a></span>";
        assert_eq!(of(def("a building where things are stored", " <b>syn.</b> <a href=\"entry://glad\">glad</a>"), "storehouse").0, "Syn:glad");
        assert_eq!(of(def("at a slow speed", list), "slow").0, "Syn:glad");
        let over = "<div><span class=\"pv\">hold something <span class=\"pvarr\"/> over</span> <span class=\"grammar\">[usually passive]</span></div>";
        assert_eq!(of(format!("{over}<ol><li>{}</li></ol>", def("to do something later", list)), "hold-over").0, "Syn:glad");
        let quote = "<i>We do like green, it is said</i>, <b>Voltaire</b>.";
        assert_eq!(of(line(1, quote) + &line(2, "Something green. Syn.: jolly"), "green").0, "Syn:jolly");
        // A list of synonyms may begin with a phrase.
        assert_eq!(of(line(1, "Syn:") + &line(1, "<a href=\"entry://emerald%20green\">emerald green</a>, <a href=\"entry://glad\">glad</a>"), "green").0, "Syn:emerald green Syn:glad");
    }

    /// What stands under a phrase inside an article is told of that phrase.
    #[test]
    fn entries_of_phrases() {
        let linked = |text: &str| text.split('{').enumerate().map(|(i, t)| t.split_once('}').filter(|_| i > 0).map_or(t.to_string(), |(w, t)| format!("<a href=\"entry://{w}\">{w}</a>{t}"))).collect::<String>();
        let of = |own: &str, lines: &str| {
            let html: String = lines.split('\n').map(|l| if l.starts_with('<') { l.to_string() } else { format!("<p>{}</p>", linked(l)) }).collect();
            let all = read(&html, own, Custom::default(), &mut |w| !w.starts_with("and ") && !w.starts_with("or "));
            let list = |key: &str, f: &Facts| {
                let rels = f.rels.iter().map(|r| format!("{:?}:{}", r.kind, r.word));
                rels.chain(f.pieces.iter().filter(|p| p.alone && !key.starts_with(&crate::fold(&p.text))).map(|p| p.text.clone())).collect::<Vec<_>>().join(", ")
            };
            let phrases = all.phrases().into_iter().map(|(key, f)| format!("; {key} = {}", list(&key, &f)));
            list(own, &all) + &phrases.collect::<String>()
        };
        let marsh = "Marsh, n. A tract of soft wet land, covered with water. See {Mere}.\n\
                     {Marsh hawk}. (Zool.)\n(a) A hawk native of America and Europe. Called also {hen harrier}, and {mouse hawk}.\n(b) The bird of a marsh.\n\
                     {Marsh tea}. (Bot.) Same as {Labrador tea}.\n{Marsh fever}, ague; malaria.\nIt has a long history in England.";
        let phrases = "marsh fever = ague, malaria; marsh hawk = Syn:hen harrier, Syn:mouse hawk; marsh tea = Syn:Labrador tea";
        assert_eq!(of("marsh", marsh), format!("See:Mere; {phrases}"));
        // So it is in a copy of the article that the file has for the phrase.
        assert!(of("marsh hawk", marsh).ends_with("; marsh hawk = Syn:hen harrier, Syn:mouse hawk"));
        // An article that begins with its word is about nothing else.
        assert_eq!(of("marsh hawk", "Marsh hawk, a bird that lives there.\n{Marsh hawk}, a hawk; -- called also {mouse hawk}."), "Syn:mouse hawk, a hawk");

        for (own, lines, want) in [
            // Meanings may stand below the phrase. Alone in an article it is a reference.
            ("green", "The colour of growing grass.\n{Green vitriol}\n(a) Sulphate of iron.\n(b) Same as {copperas}.\nSee {Blue}.", "See:Blue, Green vitriol; green vitriol = Syn:copperas, Sulphate of iron"),
            ("layer", "layer\n{protocol layer}", "protocol layer"),
            // Two names of one thing, and one name with a half of another.
            ("dutch", "Of the people of Holland.\n{Dutch leaf}, or {Dutch gold}, a kind of brass in thin leaves. See {Orsedew}.", "; dutch gold = Syn:Dutch leaf, See:Orsedew; dutch leaf = Syn:Dutch gold, See:Orsedew"),
            ("line", "A thread, or a mark of a pen.\n{Adiabatic line} or {curve}, a curve of the relation of two things. See {Heat}.", "; adiabatic line = See:Heat"),
            ("marsh", "A tract of soft wet land.\n{Marsh St. John's-wort} (Bot.), an American herb with small leaves; -- called also {water herb}.", "; marsh st johns wort = Syn:water herb"),
            // A word that is a caption in other places.
            ("ant", "An insect that lives in the ground.\n{Ant bird}, a bird that lives on ants. Called also {ant shrike}.", "; ant bird = Syn:ant shrike"),
            ("wren", "<div class=\"heads\"><h3>Ant wren</h3><h3>Wren</h3></div>\nWren, a small bird that sings. See {Kinglet}.\n{Ant wren}, a bird of South America.", "See:Kinglet; ant wren = "),
            // Where something is told of is no meaning of it.
            ("corn", "The seeds of some plants.\n{Corn weevil}. See {Grain weevil}, under {Weevil}.\n{Corn bug}. Same as {Chinch}, 2, above.", "; corn bug = Syn:Chinch; corn weevil = See:Grain weevil"),
            // A list of phrases that are explained elsewhere, and a real meaning.
            ("port", "A place where ships come in.\n{Air port}, {Bridle port}, etc. See under {Air}, {Bridle}.\n{Port bar}, boom. See {Harbor}.", "; air port = ; port bar = See:Harbor, boom"),
            // The next headword may stick to the end of an article.
            ("jujube", "A sweet fruit of some trees.\n{Jujube paste}, the dried jelly of the fruit.\n<ul><li>[1913 Webster] Jujutsu</li><li>Jujitsu</li></ul>", "; jujube paste = "),
        ] {
            assert_eq!(of(own, lines), want, "{lines}");
        }
    }

    #[test]
    fn ends_of_other_forms() {
        for (word, want) in [("Ogival, ale", "Ogival"), ("amigo, ga", "amigo"), ("neuf, euve.2", "neuf"), ("accusateur, trice", "accusateur"), ("TAQUINÉ, ÉE", "TAQUINÉ")] {
            assert_eq!(without_end(word), Some(want));
        }
        for word in ["later, tater", "Church, Alonzo", "glad, glad", "hello, wall", "ice cream, m", "glad"] {
            assert_eq!(without_end(word), None, "{word}");
        }
    }

    /// The second half of a long article: it begins with a phrase, and the others follow.
    #[test]
    fn halves_of_articles() {
        let link = |text: &str| text.split('{').map(|t| t.split_once('}').map_or(t.to_string(), |(w, t)| format!("<a href=\"entry://{w}\">{w}</a>{t}"))).collect::<String>();
        let links = |lines: &str| lines.split('\n').map(|l| format!("<p>{}</p>", link(l))).collect::<String>();
        let white = links("{White elm} (Bot.), a tall tree ({Ulmus}), the timber of which is hard.\n{White flag}. See {Truce}.\n{White moth}, a fair moth; -- called also {ermine moth}.");
        let of = |own: &str, html: &str, unknown: &str| {
            let all = read(html, own, Custom::default(), &mut |w| w != unknown);
            let rels = |f: &Facts| f.rels.iter().map(|r| format!("{:?}:{}", r.kind, r.word)).collect::<Vec<_>>().join(" ");
            (rels(&all), all.phrases().iter().map(|(key, f)| format!("{key} = {}", rels(f))).collect::<Vec<_>>().join("; "))
        };
        assert_eq!(of("white elm", &white, ""), ("".into(), "white flag = See:Truce; white moth = Syn:ermine moth".into()));
        // A word that is in the first of them only has nothing to do with the others.
        assert_eq!(of("ulmus", &white, "").0, "");
        assert_eq!(of("white moth", &white, "").1, "white flag = See:Truce; white moth = Syn:ermine moth");
        // Two translations, which are no headwords.
        let year = read("<p><b>financial year</b> (econ.)</p><p><b>fiscal year</b> (econ.)</p>", "fiskalni rok", Custom::default(), &mut |w| w != "financial year");
        assert_eq!((year.pieces.len(), year.inside.len()), (2, 0));
    }

    /// Words of one phrase may look different, and the first of them alone is not meant.
    #[test]
    fn formulas_before_two_words() {
        for (html, want) in [
            ("a type of light <a href=\"entry://perfume_1\">perfume</a>", ""),
            ("<span class=\"def\">a type of light <a href=\"entry://perfume_1\"><span class=\"ndv\">perfume</span></a></span>", ""),
            ("Abbreviation of English <i><b>Sa</b>n<b>d</b>awe</i>.", ""),
            ("same as eau <i>de cologne</i>", "Syn:eau de cologne"),
            ("A smell (<span class=\"com\"><i>opposed to light</i> or <i>perfume</i></span>).", "Ant:light"),
            ("A species of light <i>Lux mycteria</i> in the genus <i>Lux</i>", "Broader:light"),
            ("Espèce de light ou de <i>semen-contra</i>", "Broader:light"),
            ("Plural of light <i>n.</i>", "Family:light"),
        ] {
            assert_eq!(rels(html, "light perfume english eau_de_cologne eau de"), want, "{html}");
        }
    }

    /// "Of the family Merry (syn. glad)" tells of the family when that is a link.
    #[test]
    fn other_names_of_other_words() {
        for (line, want) in [
            ("a herb of the family {Merry} (syn. {glad}), common here", ""),
            ("a herb of the family {Merry} (syn. {glad}).", ""),
            ("including {quick} (also called {swift} and {fast}); {sad}", ""),
            ("including the {word} (also called {swift} and {fast})", "Syn:swift Syn:fast"),
            ("yielding one kind of {merry}. [Written also {glad}.]", "Syn:glad"),
            ("{merry} (syn. {glad})", "Syn:glad"),
            ("a happy mood (syn. {glad})", "Syn:glad"),
        ] {
            let html = line.replace('{', "<a href=\"").replace('}', "</a>");
            let html = html.split("<a href=\"").enumerate().map(|(i, t)| if i == 0 { t.into() } else { format!("<a href=\"{}\">{t}", t.split('<').next().unwrap()) }).collect::<String>();
            for text in [line, &html] {
                assert_eq!(rels(text, "quick swift glad merry sad fast"), want, "{text}");
            }
        }
    }

    /// Forms of a word are no other words.
    #[test]
    fn forms_at_the_beginning() {
        let of = |word: &str, html: &str| {
            let facts = read(html, word, Custom::default(), &mut |_| true);
            (facts.forms.join(" "), facts.form, facts.links.iter().map(|l| l.word.as_str()).collect::<Vec<_>>().join(" "))
        };
        let battle = "<h3>Battle</h3>Battle \\Bat&quot;tle\\, v. i. [imp. &amp; p. p. {Battled} (-tl'd); p. pr. &amp; vb. n. {Battling}.] [F. batailler. See {Battel}, n.]<br>1. To {fight}, etc. {Battles}.";
        assert_eq!(of("battle", battle), ("battled battling".into(), false, "fight Battles".into()));
        assert_eq!(of("battled", battle), ("battling".into(), true, "fight Battles".into()));
        assert_eq!(of("faculties", "Faculty, n.; pl. {Faculties}. See {Facility}"), ("".into(), true, "".into()));
        assert_eq!(of("sheep", "Sheep, n. pl. {Sheep}."), ("".into(), false, "".into()));
        // "One who battles", "from fame".
        assert_eq!(of("battler", "Battler, n. One who {battles}"), ("".into(), false, "battles".into()));
        assert_eq!(of("famous", "Famous, a. fr. {fame}. Known, etc. -- {Famously}"), ("".into(), false, "fame Famously".into()));
    }

    /// Webster and WordNet have links in braces, and letters in brackets.
    #[test]
    fn links_in_braces() {
        let words = "ant see bush george_w._bush george_w a._absinthium absinthium 2 n c h[ae]mal ae mal glad merry sad inc news \
            glad_systems,_inc. canton china canton_or_china_matting glad,_merry merry,_sad_or_glad here_goes,_nowhere merry_day";
        let known: Vec<String> = words.split(' ').map(|w| crate::fold(&w.replace('_', " "))).collect();
        for (html, rels, links) in [
            ("a man {George W. Bush} and {A. absinthium}, {C}", "", "George W. Bush, A. absinthium, C"),
            ("[syn: {George W. Bush}, {glad}]", "Syn:George W. Bush Syn:glad", ""),
            ("10^{2} = 100, x^{n}; {H[ae]mal}, {glad, merry}", "", "H[ae]mal, glad, merry"),
            ("The {Ant.} See {See}", "See:See", "Ant"),
            ("sadness _n. and so on {cf. sad 1}; {glad}", "See:sad", "glad"),
            // Commas in names and in lists.
            ("made by {Glad Systems, Inc.}, {Sad Systems, Inc.} and {Bush}", "", "Glad Systems, Inc, Bush"),
            ("{Canton, or China, matting}; {glad, merry}; {merry, sad, or glad}", "", "Canton, or China, matting, glad, merry, merry, sad, glad"),
            ("{Here goes, nowhere}, {glad, nowhere}", "", "Here goes, nowhere, glad"),
            ("to go; -- opposed to {sad, or merry, day} and called also {glad, or sad, news}", "Ant:merry day", ""),
            ("{Glad, or merry, {news}, a thing", "", "Glad, merry, news"),
            ("told in {news:comp.lang.c} and {news}", "", "news"),
        ] {
            let facts = read(html, "word", Custom::default(), &mut |w| known.contains(&crate::fold(w)));
            let got: Vec<_> = facts.rels.iter().map(|r| format!("{:?}:{}", r.kind, r.word)).collect();
            let to: Vec<_> = facts.links.iter().map(|l| l.word.as_str()).collect();
            assert_eq!((got.join(" "), to.join(", ")), (rels.into(), links.into()), "{html}");
        }
    }

    /// Links in a note are words of the article, and the rest of it is no definition.
    #[test]
    fn notes() {
        let words = "quick swift glad merry sad fast word h[ae]mal ae green";
        let of = |html: &str| {
            let mut known = |w: &str| words.split(' ').any(|x| crate::fold(x) == crate::fold(w));
            let facts = read(html, "word", Custom::default(), &mut known);
            (facts.rels.iter().map(|r| format!("{:?}:{}", r.kind, r.word)).collect::<Vec<_>>().join(" "), facts.links.iter().map(|l| l.word.as_str()).collect::<Vec<_>>().join(" "), facts.pieces.len())
        };
        for (html, rels, links) in [
            ("Note: The common species are {glad}, green, sad, including {quick} (also called {swift}); {fast}, green.", "", "glad quick swift fast"),
            ("Usage: {Word}, {Glad}, {Merry}. {Sad} is the opposite.", "Syn:Glad Syn:Merry", "Word Glad Merry Sad"),
            ("Usage: {Word}, {Glad} and {Merry}. All of them are used", "Syn:Glad Syn:Merry", "Word Glad Merry"),
            ("Usage: {Glad}, {Merry}. All of them are used", "", "Glad Merry"),
            ("Usage: {Word} is used with {glad}, {merry}.", "", "Word glad merry"),
            ("Etymology: {glad}, {merry}", "", ""),
            ("Note: See {H[ae]mal}, {h[ae]m}", "See:H[ae]mal", ""),
        ] {
            assert_eq!(of(html), (rels.into(), links.into(), 0), "{html}");
        }
    }

    /// Without any look and links only the words themselves tell what is a list.
    #[test]
    fn lines_of_plain_text() {
        let words = "quick swift glad gladsome merry sad fast froh traurig gai triste joyeux радостный весёлый грустный colloq sin ant ant_hill hill nest";
        for (line, want) in [
            ("Syn. glad, merry. Ant. sad.", "Syn:glad Syn:merry Ant:sad"),
            ("syn. glad, merry; ant. sad", "Syn:glad Syn:merry Ant:sad"),
            ("SYN glad, merry; ANT sad", "Syn:glad Syn:merry Ant:sad"),
            ("a happy mood. synonyms: glad, merry. antonyms: sad.", "Syn:glad Syn:merry Ant:sad"),
            ("a happy mood (syn. glad, merry; ant. sad)", "Syn:glad Syn:merry Ant:sad"),
            ("fröhlich. Syn. froh, glad. Ant. traurig.", "Syn:froh Syn:glad Ant:traurig"),
            ("Gai. Syn. joyeux, gai. Ant. triste. Voy. merry.", "Syn:joyeux Syn:gai Ant:triste See:merry"),
            ("чувство; син. радостный, весёлый; ант. грустный", "Syn:радостный Syn:весёлый Ant:грустный"),
            ("Syn. glad and merry. Ant. sad and quick.", "Syn:glad Syn:merry Ant:sad Ant:quick"),
            // Where a list ends, and where a mark stands in it.
            ("Syn. quick, swift. see also fast", "Syn:quick Syn:swift See:fast"),
            ("Syn: glad, merry. usu. with at", "Syn:glad Syn:merry"),
            ("Syn.: colloq. glad, obs. gladsome", "Syn:glad Syn:gladsome"),
            ("См. грустный. веселый, веселого", "See:грустный"),
            // An insect, a sin, a name, and "antiquated".
            ("Syn. glad, ant. sad", "Syn:glad"),
            ("Syn: Emmet; glad; ant. See Merry", "Syn:glad Syn:ant See:Merry"),
            ("a mound; ant hill; nest", ""),
            ("Crime; glad; sin. See Merry.", "See:Merry"),
            ("Mood. Ant. Glad", ""),
            ("adj. ant. Triste.", ""),
            // Signs.
            ("= glad", "Syn:glad"),
            ("→ glad", "See:glad"),
            ("[ˈtæfı] _n. _ам. 1: = glad 2: _разг. quick", "Syn:glad"),
            ("n. = glad or merry", "Syn:glad Syn:merry"),
            ("in 100 glad = merry", ""),
            ("* = glad or more characters", ""),
            ("a function, w(n) = merry", ""),
            ("joint (= glad)", ""),
        ] {
            assert_eq!(rels(line, words), want, "{line}");
        }
    }

    /// Old files cut words at the end of their lines too, and few of the hyphens there are real.
    #[test]
    fn words_cut_in_two() {
        let html = "<div class=\"pre\">backup file\n        резервный файл, <i>резервная</i> копия фа-\n        йла; запасной ва-\n        риант; север-\n        Юг</div>";
        let text = |cut| read(html, "backup file", Custom { wrapped: true, cut, ..Custom::default() }, &mut |_| false).pieces.iter().map(|p| p.text.clone()).collect::<Vec<_>>();
        assert_eq!(text(true), ["резервный файл", "резервная копия файла", "запасной вариант", "север", "Юг"]);
        assert_eq!(text(false)[1..3], ["резервная копия фа- йла", "запасной ва- риант"]);
        // Each number begins a line, "12:30" does not.
        let html = "<div class=\"pre\">hoar\n   1. _n.\n      1: иней, изморозь\n      2: густой туман в\n      12:30 утра\n      3: седина</div>";
        let facts = read(html, "hoar", Custom { wrapped: true, ..Custom::default() }, &mut |_| false);
        assert_eq!(facts.pieces.iter().filter(|p| p.alone).map(|p| p.text.as_str()).collect::<Vec<_>>(), ["иней", "изморозь", "седина"]);
        let lines = |end: &str, others: usize| {
            let mut lines = Lines::default();
            for i in 0..10 {
                let long = "a line of the text that goes on in the one below it\n".repeat(others);
                lines.add(&format!("<div class=\"heads\">word {i}</div><div class=\"pre\">{long}a line that ends with ha{end}\n  lf of a word</div>"), "word");
            }
            (lines.wrapped(), lines.cuts())
        };
        assert_eq!((lines("-", 3), lines("-", 20), lines("", 3), lines("", 0)), ((true, true), (true, false), (true, false), (false, false)));
        // There a line that has room for the next word ends on purpose, but not in a word.
        let html = "<div class=\"pre\">copy\n        копия, точный по-\n        втор всего, что было в файле или на\n        диске; Ср. original\n        = duplicate\n        дубль</div>";
        let facts = read(html, "copy", Custom { wrapped: true, cut: true, ..Custom::default() }, &mut |w| w == "original" || w == "duplicate");
        assert_eq!(facts.rels.iter().map(|r| format!("{:?}:{}", r.kind, r.word)).collect::<Vec<_>>(), ["See:original", "Syn:duplicate"]);
        assert_eq!(facts.pieces.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(), ["copy", "копия", "точный повтор всего", "дубль"]);
    }

    /// Some files have the entries between two articles at the end of the first one.
    #[test]
    fn entries_after_the_end() {
        let html = |end: &str| format!("<div class=\"pre\">ПРИЗОВОЙ, призовая. Прил. к приз. См. премия.{end}</div><div class=\"pre\">приз, см. награда</div>");
        let found = |end: &str, stuck| {
            let facts = read(&html(end), "призовой", Custom { wrapped: true, stuck, ..Custom::default() }, &mut |_| true);
            facts.rels.iter().filter(|r| r.kind == Kind::See).map(|r| r.word.as_str()).collect::<Vec<_>>().join(" ")
        };
        let next = "   призову, призовёшь. Буд. вр. от призвать. См. звать.\nпризрак. См. дух.";
        assert_eq!((found(next, true), found(next, false)), ("премия награда".into(), "премия звать дух награда".into()));
        assert_eq!(found("  \nпризрак. См. дух.", true), "премия награда");
        // The word itself, a sentence of the article, other words than the next ones.
        assert_eq!(found("   призовой. См. суд.   Прибыль. См. доход.", true), "премия суд доход награда");
        assert_eq!(found("   как приз. См. игра.", true), "премия игра награда");
        let learned = |text: &str| {
            let mut lines = Lines::default();
            (0..4).for_each(|_| lines.add(&html(text), "призовой"));
            lines.stuck()
        };
        assert_eq!((learned(next), learned(""), learned("   то   же,   что   приз   в   игре")), (true, false, false));
    }

    /// Places in the text are no words, and "somebody" is a part of a phrase.
    #[test]
    fn references_to_no_word() {
        let words = "glad merry sad above below also aussi oben ниже также радостный jdn etw befördern see_red ant bee as it dial and with sw choose";
        for (line, want) in [
            ("A house. See below.", ""),
            ("a house (see above)", ""),
            ("siehe oben, glad", ""),
            ("дом, см. ниже", ""),
            ("See {glad}; also, a picture", "See:glad"),
            ("See {glad}; also, {merry}, {sad}", "See:glad See:merry See:sad"),
            ("дом, см. также ниже", ""),
            ("дом, см. также радостный", "See:радостный"),
            ("Voy. aussi glad", "See:glad"),
            // Here they are words.
            ("See also: above, glad", "See:above See:glad"),
            ("see <a href=\"below\">below</a>", "See:below"),
            ("a mood, see glad", "See:glad"),
            ("be angry, see red", ""),
            ("ant, bee", ""),
            // Where a word comes from.
            ("[F. Jesuite; cf. It. Gesuita.]", ""),
            ("[Cf. AS. [thorn][=o]den a whirlwind]", ""),
            ("[OE. dusc; cf. dial. Sw. duska to drizzle]", ""),
            ("[Gr. ?; sy`n with + ? a course]", ""),
            ("[See Choose. Cf. Merry.]", "See:Choose See:Merry"),
            ("[See Glad.] A mood", "See:Glad"),
            ("called also {glad}, and, less often, happy", "Syn:glad"),
            ("Synonyms: <a href=\"x\">jdn./etw. befördern</a>, <a href=\"glad\">glad</a>", "Syn:befördern Syn:glad"),
        ] {
            assert_eq!(rels(line, words), want, "{line}");
        }
    }

    /// Links to phrases that are no headwords.
    #[test]
    fn links_in_pieces() {
        let words = "glad merry sad st dass zeigen aufregen together behalten great_northern_glad re joke riff nerves";
        for (link, want) in [
            ("glad, merry", "Syn:glad Syn:merry"),
            ("glad / gladdish", "Syn:glad"),
            ("glad, sad glad, great northern glad", "Syn:glad Syn:great northern glad"),
            ("1. glad", "Syn:glad"),
            ("riff. See also Thesaurus:joke", "Syn:riff Syn:joke"),
            ("riff. joke", "Syn:riff Syn:joke"),
            ("jdn./etw. zeigen", "Syn:zeigen"),
            ("sich über jdn./etw. aufregen", "Syn:aufregen"),
            // The end or the beginning of a phrase.
            ("die Kontrolle über jdn./etw. behalten", ""),
            ("in Anbetracht der Tatsache, dass", ""),
            ("glad, where nobody else is", ""),
            ("rope sb./sth. together", ""),
            ("got on sb.'s nerves", ""),
            ("John A. Glad", ""),
            ("St. Thomas of Guyana", ""),
            ("Amp?re", ""),
        ] {
            assert_eq!(rels(&format!("Synonyms: <a href=\"x\">{link}</a>"), words), want, "{link}");
        }
    }

    /// Some words are captions of other articles, or stand in formulas.
    #[test]
    fn captions_that_are_words() {
        let words = "see voir clair glad joy syn marnotrawny magic";
        for (own, line, want) in [
            ("voir", "voir clair", ""),
            ("see", "to see joy", ""),
            ("see", "see also joy", "See:joy"),
            ("syn", "syn marnotrawny", ""),
            ("ojciec", "syn marnotrawny", ""),
            ("ojciec", "SYN glad", "Syn:glad"),
            ("kind", "a kind of magic", ""),
            ("trick", "a kind of magic", "Broader:magic"),
        ] {
            let facts = read(line, own, Custom::default(), &mut |w| words.split(' ').any(|x| x == crate::fold(w)));
            let got: Vec<_> = facts.rels.iter().map(|r| format!("{:?}:{}", r.kind, r.word)).collect();
            assert_eq!(got.join(" "), want, "{own}: {line}");
        }
    }

    /// References to one meaning of a word, or to one of the words that are written alike.
    #[test]
    fn numbers_of_meanings() {
        let words = "glad merry back bail come_in дом сад азиат haus maison sol film";
        for (line, want) in [
            ("См. дом 1 и 2.", "See:дом"),
            ("См. дом 2 в 1 знач.", "See:дом"),
            ("Ставить пласты (см. дом в 1 и 2 знач.) на ребро.", "See:дом"),
            ("житель (ср. азиат во 2 знач.; устар.).", "See:азиат"),
            ("сходно с чем-н. (см. \"дом\" в 4 знач).", "See:дом"),
            ("То же, что дом 2 во 2 знач.", "Syn:дом"),
            ("Прил. к дом во 2 знач.", "Family:дом"),
            ("See glad (2).", "See:glad"),
            ("See glad, 2.", "See:glad"),
            ("See glad in sense 2.", "See:glad"),
            ("See come in 2.", "See:come in"),
            ("Siehe Haus 2.", "See:Haus"),
            ("Voir maison (sens 2).", "See:maison"),
            ("см. back II, 3", "See:back"),
            ("= bail III вычерпывать воду (из лодки)", "Syn:bail"),
            ("= back I и II", "Syn:back"),
            ("Syn. glad, merry 2, back (1).", "Syn:glad Syn:merry Syn:back"),
            // Names, years, verses and a pronoun.
            ("Syn. Sol III, film X, back-47.", ""),
            ("See glad 1924.", ""),
            ("See glad 5 May.", ""),
            ("See glad 5:1.", ""),
            ("See how I am glad.", ""),
        ] {
            assert_eq!(rels(line, words), want, "{line}");
        }
    }

    /// "See page 12", "see usage notes", "Ср. Милль, "Система логики"": what is no word.
    #[test]
    fn places_and_books() {
        let words = "glad merry note noun next sense figure page usage_notes дом сад рис милль логика мята ее";
        for (line, want) in [
            ("See sense 2.", ""),
            ("See figure 1.", ""),
            ("A mood (see page 12).", ""),
            ("(see noun sense 1)", ""),
            ("A mood (see usage notes).", ""),
            ("See next.", ""),
            ("см. next 2", "See:next"),
            ("Cf. note, glad.", "See:note See:glad"),
            ("См. рис. 3.", ""),
            ("Дом с садом (см. рис.)", ""),
            ("Плов. См. рис.", "See:рис"),
            ("Note: at glad or merry", ""),
            ("Наука о мысли. Ср. Милль, \"Система логики\"; Дом, \"Логика\".", ""),
            ("Трава. Ср. \"Мята, ее разведение\".", ""),
            ("cf. \"glad,\" \"merry\"", "See:glad See:merry"),
        ] {
            assert_eq!(rels(line, words), want, "{line}");
        }
    }

    #[test]
    fn lists_without_a_colon() {
        let words = "glad merry sad дом сад рис maison plante";
        for (line, want) in [
            ("See also glad, merry, sad.", "See:glad See:merry See:sad"),
            ("A mood (see glad, merry). It is good.", "See:glad See:merry"),
            ("See glad, merry, etc.", "See:glad See:merry"),
            ("See glad, merry, for it is so.", "See:glad"),
            ("See дом (dom), сад (sad).", "See:дом See:сад"),
            ("Voy. MAISON, plante.", "See:MAISON"),
            ("Syn. glad, merry, and sad.", "Syn:glad Syn:merry Syn:sad"),
            ("См. дом, сад, а также рис.", "See:дом See:сад See:рис"),
            ("См. дом и сад.", "See:дом See:сад"),
            ("См. дом 2 и дом 3.", "See:дом See:дом"),
            ("See glad and happy.", ""),
            ("См. дом и т. д.", "See:дом"),
            ("Syn. glad, merry etc.", "Syn:glad Syn:merry"),
            ("(см. тж. дом)", "See:дом"),
            ("Called also glad, or, merry, sad.", "Syn:glad"),
            ("[Cf. glad, F. merry, and It. sad slice]", "See:glad See:merry"),
            // The neuter gender, and "compare".
            ("ОКНО, окна, ср. Дом.", ""),
            ("ОКНО, окна, ср. дом, сад.", ""),
            ("Отверстие. Ср. дом, сад.", "See:дом See:сад"),
            ("Отверстие с двумя крыльями, ср. дом. Окно.", "See:дом"),
            ("Канат и пр. см. дом.", "See:дом"),
        ] {
            assert_eq!(rels(line, words), want, "{line}");
        }
    }

    /// Whole articles that are a reference: nothing may stand between the word and the caption.
    #[test]
    fn nothing_but_a_reference() {
        for (own, line, want) in [
            ("чепрак", "ЧЕПРАК см. чапрак.", "See:чапрак"),
            ("backgammon", "backgammon See bignum.", "See:bignum"),
            ("hard disk", "hard disk See bignum.", "See:bignum"),
            ("предместье", "ПРЕДМЕСТЬЕ ср. чапрак, порошок", ""),
            ("you", "you see bignum", ""),
            // The word is known from this phrase only.
            ("доверов", "ДОВЕРОВ порошок. См. порошок.", "See:порошок"),
            ("house", "House. Bignum house (see bignum)", ""),
        ] {
            let mut known = |w: &str| ["чапрак", "порошок", "bignum"].contains(&&*crate::fold(w));
            let facts = read(line, own, Custom::default(), &mut known);
            assert_eq!(facts.rels.iter().map(|r| format!("{:?}:{}", r.kind, r.word)).collect::<Vec<_>>().join(" "), want, "{line}");
        }
    }

    /// The words of a reference are not always links, they may only look different.
    #[test]
    fn words_set_off() {
        for (line, want) in [
            ("A mood; see <b>glad</b>.", "See:glad"),
            ("A mood; see also <b>glad</b>, <b>merry</b> and <b>sad</b>.", "See:glad See:merry See:sad"),
            ("A mood. See <i>glad</i> 2. It is <i>sad</i>.", "See:glad"),
            ("A mood; see <b>glad</b>, a <b>sad</b> thing", "See:glad"),
            ("Compare <b>glad</b> with it.", ""),
            ("He came to see <b>glad</b>.", ""),
            ("A mood; see <b>word</b>.", ""),
        ] {
            assert_eq!(rels(line, "glad merry sad"), want, "{line}");
        }
    }

    /// "On wheels: see on, wheels" names no other word.
    #[test]
    fn phrases_taken_apart() {
        let words = ["on", "wheels", "wheeled", "nie", "brać", "jeniec", "just", "minute", "так", "ведь", "fiori", "arancio", "mettere", "il", "mano", "rimettere", "ci", "abide", "merry"];
        for (own, line, want) in [
            ("on wheels", "Used literally: see on, wheels. (Having wheels; synonym of wheeled).", "Syn:wheeled"),
            ("nie brać jeńców", "Used literally: see nie, brać, jeniec.", "See:jeniec"),
            ("just a minute", "Used literally: see just, a, minute: wait", ""),
            ("так ведь", "Used literally: see так (tak) and ведь (vedʹ); usually means", ""),
            ("fiori d'arancio", "Used literally: see fiori, d', arancio.", ""),
            ("mettere le mani", "Used literally: see mettere, il, mano.", "See:mano"),
            ("rimetterci", "Used literally: see rimettere, ci.", "See:rimettere"),
            ("abide by", "See abide, 2.", "See:abide"),
            ("abide by", "See abide, merry.", "See:abide See:merry"),
        ] {
            let mut known = |w: &str| words.iter().any(|x| crate::fold(x) == crate::fold(w));
            let facts = read(line, own, Custom::default(), &mut known);
            assert_eq!(facts.rels.iter().map(|r| format!("{:?}:{}", r.kind, r.word)).collect::<Vec<_>>().join(" "), want, "{own}: {line}");
        }
    }

    /// Entries that only name a form of another word.
    #[test]
    fn names_of_forms() {
        for (line, want) in [
            ("word [wə:d]<br>1. _p-p. от glad", "Family:glad"),
            ("[wə:d] _p. и _p-p. от glad", "Family:glad"),
            ("*PT&PPT* от glad", "Family:glad"),
            ("1: _разг. _сокр. от glad", "Syn:glad"),
            ("WORD, words. Мн. ч. от дом.", "Family:дом"),
            ("simple past tense and past participle of glad", "Family:glad"),
            // Files may have the next entry at the end of an article.
            ("WORD, words. Хозяин сада. дома, домов. Мн. ч. от дом.", ""),
            ("Сов. к дом. - Сад!", "Family:дом"),
            ("Сов. к дом в 1, 2 и 3 знач. - сад.", "Family:дом Family:сад"),
            ("Abkürzung für glad: merry", ""),
        ] {
            assert_eq!(rels(line, "glad merry дом сад"), want, "{line}");
        }
    }

    /// "彼・あれ・1": a word, how it is read, and the number of its meaning.
    #[test]
    fn links_with_a_reading() {
        let links = |words: &[&str]| words.iter().map(|w| format!("<a href=\"entry://{w}\">{w}</a>")).collect::<Vec<_>>().join(", ");
        assert_eq!(rels(&format!("See also: {}", links(&["彼・あれ・1", "其れ・1", "何の・どの", "ジョン・スミス"])), "彼 あれ 其れ どの ジョン スミス"), "See:彼 See:其れ See:どの");
    }

    /// Links that say nothing of the word: out of the dictionary, under pictures, in tables of forms.
    #[test]
    fn links_of_no_use() {
        let links = |html: &str| read(html, "verkrustet", Custom::default(), &mut |_| true).links.into_iter().map(|l| l.word).collect::<Vec<_>>().join(" ");
        let link = |to: &str, word: &str| format!("<a href=\"{to}\">{word}</a>");
        let [salt, tense, person] = [link("Salz", "Salz"), link("http://de.wiktionary.org/wiki/Hilfe:Tempus", "Zeitform"), link("Person", "Person")];
        assert_eq!(links(&format!("Mit {salt} bedeckt, siehe {tense}.")), "Salz");
        assert_eq!(links(&format!("<figure><img><figcaption>Mit {salt} bedeckt</figcaption></figure><p>In {person}</p>")), "Person");
        let table = |cell: &str| format!("<table><tr><{cell}>{person}</{cell}><td>{salt}</td></tr><tr><td>{salt}</td></tr></table>");
        assert_eq!((links(&table("th")), links(&table("td"))), (String::new(), "Person Salz Salz".into()));
        assert_eq!(links(&format!("{}<p>{salt}</p>", table("th"))), "Salz");
        assert_eq!(rels(&format!("Syn.: {tense}"), "zeitform"), "Syn:Zeitform");
    }

    /// A link that leads to no page has its words in its text.
    #[test]
    fn links_with_brackets() {
        let known = "cyganić ocyganić Zornausbruch Zorn keep_abreast_of keep of US colorful colourful Drehung Motte morir fallecer bizcocho queque verbinden schnäuzen laut sich antonym s bane";
        for (text, want) in [
            ("cyganić (imperfective) ocyganić", "Syn:cyganić Syn:ocyganić"),
            ("cyganić (imperfective", "Syn:cyganić"),
            ("Zorn(es)ausbruch", "Syn:Zornausbruch"),
            ("keep (someone) abreast of", "Syn:keep abreast of"),
            ("colorful (US) / colourful", "Syn:colorful Syn:colourful"),
            ("Drehung[nomen actionis]], thus also laut&gt;", "Syn:Drehung"),
            ("morir(se), fallecer", "Syn:morir Syn:fallecer"),
            ("(Spain) bizcocho, (Canary Islands) queque", "Syn:bizcocho Syn:queque"),
            ("jdn./etw. (miteinander) verbinden", "Syn:verbinden"),
            ("sich (laut) schnäuzen", "Syn:schnäuzen"),
            ("antonym(s) of", ""),
            ("Zorn (laut) of", ""),
        ] {
            assert_eq!(rels(&format!("<b>Synonyms:</b> <a href=\"entry://x\">{text}</a>, <a href=\"entry://bane\">bane</a>"), known), format!("{want} Syn:bane").trim(), "{text}");
        }
        assert_eq!(rels("A thing. Same as <a href=\"entry://x\">morir (se)</a>.", known), "Syn:morir");
    }

    /// Boxes of learners' dictionaries have a list of words, and notes about it.
    #[test]
    fn a_list_ends_where_sentences_begin() {
        let list = "<span class=\"unbox\" unbox=\"synonyms\"><span class=\"box_title\">Synonyms <span class=\"closed\">glad</span></span><span class=\"body\"><ul class=\"inline\"><li class=\"li\">merry</li><li class=\"li\">jolly</li></ul>";
        let notes = "<span class=\"p\">These words all say that somebody feels well.</span><ul class=\"deflist\"><li><span class=\"dt\">jolly</span> <span class=\"dd\">happy</span></li></ul>\
                     <span class=\"patterns\">Patterns</span><ul class=\"bullet\"><li class=\"li\">merry/\u{200b}jolly <span class=\"eb\">for</span> somebody</li></ul></span></span>";
        let words = "glad merry jolly for somebody happy noun joy to_make_merry good_word collocate form";
        assert_eq!(rels(&format!("{list}{notes}<p>See <a href=\"entry://joy\">joy</a></p>"), words), "Syn:glad Syn:merry Syn:jolly See:joy");
        for (kind, want) in [("wordfinder", "Field:joy"), ("wordfamily", "Family:joy"), ("snippet", ""), ("mlt", "")] {
            assert_eq!(rels(&format!("<div unbox=\"{kind}\"><ul><li><a href=\"entry://joy\">joy</a> <span class=\"wfp\">noun</span></li></ul></div>"), words), want, "{kind}");
        }
        // Synonyms of an idiom are not those of its word.
        let idioms = "<div class=\"idioms\"><span class=\"idm\">give one's word</span> <span class=\"xrefs\" xt=\"syn\">synonym <a href=\"entry://glad\">glad</a></span></div>";
        assert_eq!(rels(&format!("<div class=\"xrefs\" xt=\"syn\">synonym <a href=\"entry://joy\">joy</a></div>{idioms}"), words), "Syn:joy");
        // No space stands between a reference and what comes after it.
        let label = "<span class=\"xrefs\" xt=\"cp\"><span class=\"prefix\">compare</span> <span class=\"xr-g\"><span class=\"xh\">joy</span></span></span>";
        let topic = "<span class=\"topic-g\"><span class=\"prefix\">Topics </span><a href=\"entry://@topic\">Joy</a></span>";
        assert_eq!(rels(&format!("{label}{topic}"), "compare joy topics"), "See:joy");
        assert_eq!(rels(&label.replace("joy", "sadness"), "compare joy"), "");
        assert_eq!(rels("<ul class=\"collocs_list\"><li>collocate</li><li>to make merry</li><li>good word</li></ul>", words), "Phrase:good word");
    }

    #[test]
    fn what_is_not_a_group() {
        for (html, words) in [
            ("I see <a href=\"entry://x\">x</a> it", "i it"),
            ("<i>v.</i> glad", "glad"),
            ("Translations: glad, merry", "glad merry"),
            ("Qui donne, se rend maître ; et qui reçoit, se livre ; les princes", "livre"),
            // Where a word came from, in other languages.
            ("Glad [AS. glad; cf. Goth. us-, G. er- out]", "goth us er out"),
            ("Glad [cf. OF. merry, joyful]", "of merry joyful"),
            ("Glad [cf. OF. gladde, F. mer[^u]ry, Icel. [94]l]", "of gladde f mer ry u icel l"),
            ("Glad [cf. Dan. gladnod] (Bot.) A nut", "dan bot"),
            ("От лат. hydr- (hydro-), далее из др.-греч. ὕδωρ «вода», восходит к праиндоевр. *ap-. см. вода.", "вода"),
            ("From Proto-Germanic *gladaz; see <a href=\"entry://glass\">glass</a>", "glass"),
            ("From Proto-Slavic (*voda), see glass", "glass"),
        ] {
            assert_eq!(rels(html, words), "", "{html}");
        }
    }
}
