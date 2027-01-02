//! What the common list of the side panel takes from the webs, for each language apart. They know which words belong together, the
//! dictionaries that have the word tell which of these can be opened and how they are written.

use super::*;
use super::{steps::claim, verdicts, whole::{Page, Told}};
use crate::{fold_marks, has_letter_marks, related::{syllables, web::{Alike, Near, SURE}}};

/// Words that are [`SURE`] stand in the list. With so many of them there is enough to read.
const ENOUGH: usize = 10;
/// This is enough for a word that the dictionaries themselves have in their lists.
const AGREED: f32 = 0.9;
/// What a list of the dictionaries themselves has and no web can judge: phrases, words of a new dictionary.
const UNKNOWN: f32 = 0.7;
/// How much the place in the list of the web counts, and that in the list of the dictionaries.
const PLACES: [f32; 2] = [1.0, 0.5];
const AT: f32 = 10.0;
/// Of what is only possible every eighth word is a stranger, so little of it is shown: of one root those that are this likely, more so
/// where there is enough without them, and no more than so many, or a third of those that stand in the list if that is more, and so many of
/// the same meaning.
const POSSIBLE: [f32; 2] = [0.75, 0.8];
const FAMILY: [usize; 2] = [10, 3];
const NEAR: [usize; 2] = [20, usize::MAX];
/// So many relatives are looked at beyond those that are shown, for some have no article.
const MORE: usize = 100;
/// Another language is asked too if its claim to the word is at least such a part of the first one's, and so many languages are at most.
const OTHERS: f32 = 0.3;
pub(super) const LANGUAGES: usize = 3;
/// How the part with words that are only possible is called. The interface has a name for it.
pub(super) const MAYBE: &str = "?";

/// A word of a list that is put together.
struct Word {
    /// As it is written.
    shown: String,
    likely: f32,
    score: f32,
    sense: usize,
    /// A web knows it.
    judged: bool,
}
/// What two words of a language are compared by: how the webs have them.
pub(super) fn key(lang: &str, word: &str) -> String {
    let word = net::headword(lang, word, &fold_marks(word)).into_owned();
    let word = bare(&word);
    net::letters(word).map_or_else(|| word.to_string(), |l| String::from_utf16_lossy(&l))
}

/// Whether what no web knows may be a word at all, or a phrase: not two in one, nor a damaged one. `key`: as the webs would have it.
fn is_whole(word: &str, key: &str) -> bool {
    !net::is_joined(word) && !net::is_torn(&net::coded(key).collect::<Vec<_>>())
}

impl Asked {
    /// The same as a dictionary of this language, which may be that of its translations. `page`: what one of all languages has for the word.
    fn of_language(&self, lang: &str, page: Option<&Page>) -> Asked {
        let mut own = self.clone();
        if own.from != lang {
            let from = std::mem::replace(&mut own.from, lang.to_string());
            if own.to == lang {
                own.to = from;
            }
        }
        if let Some(page) = page {
            own.to = page.to().into();
            page.about.iter().for_each(|about| own.keys[1] = about.clone());
            page.only(&mut own.groups, lang);
        }
        own
    }
    /// The word that its article is about, as the webs have it. Folded words do not tell the marks that are letters in some scripts.
    pub(super) fn about(&self) -> String {
        let own = self.shown.as_deref().filter(|w| self.keys[0] == self.keys[1] && (syllables::apart(&self.from) || has_letter_marks(w)));
        key(&self.from, own.unwrap_or_else(|| bare(&self.keys[1])))
    }
    /// How this dictionary writes a word of the web, if it has an article about it. `ways`: which marks it may have, `large`: rather
    /// "Essen" than "essen", if there are both.
    fn writes(&self, word: &str, ways: &[Marks], large: bool) -> Option<String> {
        let open = self.open.as_deref()?;
        let letters: Vec<u16> = word.encode_utf16().collect();
        let (entire, mut word) = (word, net::plain(&letters));
        let marked = net::is_marked(&letters, &word);
        if marked {
            word = fold(&word);
        }
        // "ß" is "ss" there.
        let sharp = word.contains("ss").then(|| word.replace("ss", "ß"));
        for key in std::iter::once(&word[..]).chain(sharp.as_deref()) {
            if !open.roots.filter.maybe(key) {
                continue;
            }
            let found = self.live.words().some(key, SAME).ok()?;
            let same = |w: &str| if marked { self::key(&self.from, w) == entire } else { ways.is_empty() || twins::marks(w, &letters).is_some_and(|m| ways.contains(&m)) };
            let fits = |e: &&(u32, Entry)| open.roots.mains.has(e.0) && same(&e.1.word);
            let shown = |(n, e): &(u32, Entry)| match open.large.get(*n as usize) {
                Some(&bits) if bits != 0 && bits != OTHERWISE => with_capitals(&e.word, bits),
                _ => e.word.clone(),
            };
            // "Bank", not "bank-".
            if let Some(w) = found.iter().filter(fits).map(shown).min_by_key(|w| (!whole(w), w.starts_with(char::is_uppercase) != large)) {
                return Some(w);
            }
        }
        None
    }
}
/// As most of a few dictionaries write it.
pub(super) fn written(answers: &[&Asked], word: &str, ways: &[Marks], large: bool) -> Option<String> {
    const FEW: usize = 3;
    let mut all: Vec<(String, usize)> = Vec::new();
    for w in answers.iter().filter_map(|a| a.writes(word, ways, large)).take(FEW) {
        match all.iter_mut().find(|x| x.0 == w) {
            Some(x) => x.1 += 1,
            None => all.push((w, 1)),
        }
    }
    all.into_iter().rev().max_by_key(|x| x.1).map(|x| x.0)
}
fn score(set: usize, at: usize) -> f32 {
    PLACES[set] / (AT + at as f32)
}
/// Both lists as one: those that are sure, and those that are only possible. `least`: how likely these have to be below a few sure ones,
/// and beside enough of them, `some`: how many of them there may be, or which part of the sure ones. The most likely ones are taken, and
/// stand where they belong.
fn parted(mut all: Vec<Word>, least: [f32; 2], some: [usize; 2]) -> [Vec<Word>; 2] {
    all.sort_by(|a, b| b.score.total_cmp(&a.score));
    let (sure, mut maybe): (Vec<Word>, Vec<Word>) = all.into_iter().partition(|w| w.likely >= SURE);
    let (least, some) = (least[(sure.len() >= ENOUGH) as usize], some[0].max(sure.len() / some[1]));
    maybe.retain(|w| !w.judged || w.likely >= least);
    let mut best: Vec<usize> = (0..maybe.len()).filter(|i| maybe[*i].judged).collect();
    best.sort_by(|a, b| maybe[*b].likely.total_cmp(&maybe[*a].likely));
    let (out, mut at) = (best.into_iter().skip(some).collect::<HashSet<_>>(), 0..);
    maybe.retain(|_| !at.next().is_some_and(|i| out.contains(&i)));
    [sure, maybe]
}
fn words(all: Vec<Word>) -> Vec<String> {
    all.into_iter().map(|w| w.shown).collect()
}

/// What a dictionary has words of the same meaning under: a translation that they share, its language, and one of them.
pub(in crate::engine::related) struct Name {
    by: String,
    lang: String,
    key: String,
}
pub(in crate::engine::related) fn names_of_meanings(answers: &[Asked]) -> Vec<Name> {
    let mut out = Vec::new();
    for a in answers {
        for (by, words) in a.groups.iter().filter(|g| ["near", "same"].contains(&g.kind)).flat_map(|g| &g.parts).filter(|p| !p.0.is_empty()) {
            out.extend(words.iter().map(|w| Name { by: by.clone(), lang: a.to.clone(), key: key(&a.from, w) }));
        }
    }
    out
}
/// How meanings are called: `of` has names with the number of the meaning that their word has. All in one language as far as that goes, the one
/// that the reader has, or else the one that has names for most of them.
fn called<'a>(meanings: &[usize], of: impl Iterator<Item = (usize, &'a Name)>, reads: &str) -> Vec<String> {
    let mut all: HashMap<(usize, &str), Vec<(&str, usize)>> = HashMap::new();
    for (meaning, n) in of.filter(|n| meanings.contains(&n.0)) {
        let own = all.entry((meaning, &n.lang)).or_default();
        match own.iter_mut().find(|x| x.0 == n.by) {
            Some(x) => x.1 += 1,
            None => own.push((&n.by, 1)),
        }
    }
    let mut langs: Vec<(&str, usize)> = Vec::new();
    for (_, lang) in all.keys() {
        match langs.iter_mut().find(|l| l.0 == *lang) {
            Some(l) => l.1 += 1,
            None => langs.push((lang, 1)),
        }
    }
    langs.sort_unstable_by_key(|l| (l.0 != reads, std::cmp::Reverse(l.1), l.0));
    let mut used = HashSet::new();
    meanings.iter().map(|m| {
        // The first one that most of its words have.
        let best = langs.iter().filter_map(|l| all.get(&(*m, l.0))).find_map(|own| own.iter().rev().filter(|n| !used.contains(n.0)).max_by_key(|n| n.1));
        let by = best.map_or("", |n| n.0);
        used.insert(by);
        by.to_string()
    }).collect()
}

impl Engine {
    /// The dictionaries by the languages that they have the word in, those first that have the best claim to it, and not at all where hardly
    /// any others have it. One that goes both ways is in the webs of two languages, and these know of which the word is: "house" of one,
    /// "gift" and "Gift" of both.
    pub(in crate::engine::related) fn by_language(&self, answers: Vec<Asked>, among: &HashSet<String>) -> Vec<(String, Vec<Asked>)> {
        let notes = self.notes();
        let told = self.tongues_of(&notes, &answers, among);
        let langs: Vec<&str> = told.langs.iter().map(|l| l.0).collect();
        let mut asked: HashMap<(usize, &str), bool> = HashMap::new();
        let of: Vec<Vec<usize>> = answers.iter().zip(&told.of).map(|(a, own)| {
            let all: Vec<usize> = (0..langs.len()).filter(|l| own.0.contains(&langs[*l])).collect();
            // One of all languages has said that itself.
            let Some(word) = a.shown.as_deref().filter(|_| all.len() > 1 && own.1.is_none()) else { return all };
            let knows = |l: &usize| *asked.entry((*l, word)).or_insert_with(|| self.web_of(langs[*l]).is_some_and(|w| w.number(&key(langs[*l], word)).is_some()));
            let own: Vec<usize> = all.iter().copied().filter(knows).collect();
            if own.is_empty() { all[..1].to_vec() } else { own }
        }).collect();
        let many = |l: usize| answers.iter().zip(&of).filter(|(a, of)| a.shown.is_some() && of.contains(&l)).count();
        let mut most: Vec<(f32, usize)> = (0..langs.len()).map(|l| (claim(langs[l], many(l) as f32, told.langs[l].1[2]), l)).filter(|l| l.0 > 0.0).collect();
        most.sort_by(|a, b| b.0.total_cmp(&a.0));
        let Some(&(first, _)) = most.first() else { return vec![(String::new(), answers)] };
        most.retain(|l| l.0 >= first * OTHERS);
        self.with_most_relatives(&mut most, &told, &answers);
        most.truncate(LANGUAGES);
        // One that no web has yet may say its language itself.
        let new = |a: &Asked| most.iter().position(|l| langs[l.1] == a.from).unwrap_or(0);
        most.iter().enumerate().map(|(i, (_, l))| {
            let there = answers.iter().zip(&of).zip(&told.of).filter(|((a, of), _)| of.contains(l) || of.is_empty() && new(a) == i);
            (langs[*l].to_string(), there.map(|((a, _), (_, page))| a.of_language(langs[*l], page.as_ref())).collect())
        }).collect()
    }
    /// A whole Wiktionary has "amor" in ten languages. Where nothing else tells which of them matter to a reader, those come first whose webs
    /// have the most relatives for it. `most`: the claim of each language to the word, and its place among all.
    fn with_most_relatives(&self, most: &mut [(f32, usize)], told: &Told, answers: &[Asked]) {
        /// So many are looked at.
        const LOOKED: usize = 8;
        let rank = |l: &(f32, usize)| (l.0, told.langs[l.1].1[1]);
        if most.len() <= LANGUAGES {
            return;
        }
        let Some(word) = told.of.iter().zip(answers).find_map(|(o, a)| o.1.as_ref().map(|p| p.about.clone().unwrap_or_else(|| a.about()))) else { return };
        let last = rank(&most[LANGUAGES - 1]);
        let (from, to) = (most.partition_point(|l| rank(l) > last), most.partition_point(|l| rank(l) >= last));
        let some = &mut most[from..to.min(from + LOOKED)];
        let mut all: Vec<(f32, (f32, usize))> = some.iter().map(|l| {
            let lang = told.langs[l.1].0;
            let kin = self.web_of(lang).and_then(|w| w.kin(w.number(&key(lang, &word))?)).unwrap_or_default();
            (kin.iter().map(|r| r.1).filter(|p| *p >= 0.5).sum(), *l)
        }).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        some.iter_mut().zip(all).for_each(|(l, x)| *l = x.1);
    }
    /// The lists of the dictionaries of one language with what the web of it knows. As they are where that does not have the word. `langs`: all that
    /// have it, those first that most dictionaries are of, `names`: what these call the meanings, `reads`: the language that the reader likes best
    /// for that.
    pub(in crate::engine::related) fn with_webs(&self, lang: &str, langs: &[String], answers: &[Asked], mut list: Vec<Group>, names: &[Name], reads: &str) -> Vec<Group> {
        let notes = self.notes();
        let key = |word: &str| key(lang, word);
        let [_, two, three, ..] = Trees::own();
        // The word as most of them have it: "befinden" for "befindet".
        let mut all: Vec<(String, &Asked, usize)> = Vec::new();
        for a in answers.iter().filter(|a| a.shown.is_some() && notes.has(lang, &a.id)) {
            let word = a.about();
            match all.iter_mut().find(|x| x.0 == word) {
                Some(x) => x.2 += 1,
                None => all.push((word, a, 1)),
            }
        }
        let Some(web) = self.web_of(lang) else { return list };
        // Dictionaries that go both ways have words of both languages in their lists.
        let both = |l: &&String| *l != lang && answers.iter().any(|a| notes.has(l, &a.id));
        let others: Vec<(&String, Arc<Web>)> = langs.iter().filter(both).filter_map(|l| Some((l, self.web_of(l)?))).collect();
        if !others.is_empty() {
            let has = |web: &Web, lang: &str, word: &str, forms: bool| {
                let key = self::key(lang, word);
                let mut parts = key.split(' ').filter_map(|w| net::letters(w)).map(|l| String::from_utf16_lossy(&l)).peekable();
                parts.peek().is_some() && parts.all(|w| if forms { web.number(&w).is_some() } else { web.knows(&w) })
            };
            let own = |w: &String| has(&web, lang, w, true) || !others.iter().any(|(l, web)| has(web, l, w, false));
            list.iter_mut().flat_map(|g| &mut g.parts).for_each(|p| p.1.retain(own));
            list.iter_mut().for_each(|g| g.parts.retain(|p| !p.1.is_empty()));
            list.retain(|g| !g.parts.is_empty());
        }
        let Some((word, a, _)) = all.into_iter().rev().max_by_key(|x| x.2) else { return list };
        // By a rule for forms another language would find something for any word.
        if langs.first().is_some_and(|l| l != lang) && !web.knows(&word) {
            return list;
        }
        let marks = a.shown.as_ref().and_then(|w| twins::marks(w, &word.encode_utf16().collect::<Vec<_>>()));
        let mut near: Vec<Near> = web.near(&word, marks, two, Some(three), LAST).unwrap_or_default();
        let said = self.said_of(lang);
        verdicts::heed(&said, &web, &word, &mut near);
        let gone: HashSet<String> = verdicts::others(&said, &web, &word).into_iter().filter(|w| !w.1).map(|w| w.0).collect();
        let same: Vec<Alike> = web.same(&word, marks).unwrap_or_default();
        if near.is_empty() && same.is_empty() {
            return list;
        }
        let mut own: HashSet<String> = answers.iter().flat_map(|a| a.keys.iter().map(|k| self::key(&a.from, k)).chain([a.about()])).collect();
        own.insert(word.clone());
        // A noun has nouns of its meaning.
        let large = answers.iter().find_map(|a| a.shown.as_ref()).is_some_and(|w| w.starts_with(char::is_uppercase));
        let there: Vec<&Asked> = answers.iter().filter(|a| a.open.is_some()).collect();
        let unknown = |word: &str| !web.knows(word);
        // A phrase is of the language of its words.
        let foreign = |key: &str| {
            let parts: Vec<String> = key.split(' ').filter_map(|w| net::letters(w)).map(|l| String::from_utf16_lossy(&l)).collect();
            parts.is_empty() || parts.iter().any(|w| unknown(w))
        };
        let mut out = list;
        let mut take = |kinds: &[&str]| -> Vec<(String, Vec<String>)> {
            let (mine, rest) = std::mem::take(&mut out).into_iter().partition::<Vec<Group>, _>(|g| kinds.contains(&g.kind));
            out = rest;
            mine.into_iter().flat_map(|g| g.parts).collect()
        };
        let (family, close) = (take(&["family"]), take(&["near", "same"]));

        // Words of one root.
        let mut all: Vec<Word> = Vec::new();
        let mut at: HashMap<String, usize> = HashMap::new();
        // What the webs think of words that no dictionary has under just this name: it may be "umziehen (1)" there. Nor are those looked up that
        // are not likely enough to be shown.
        let (likely, rest): (Vec<&Near>, Vec<&Near>) = near.iter().partition(|r| r.likely >= POSSIBLE[0]);
        let mut unwritten: HashMap<&str, f32> = rest.iter().map(|r| (&r.word[..], r.likely)).collect();
        for r in likely.into_iter().take(SHOWN + MORE) {
            if own.contains(&r.word) || at.contains_key(&r.word) {
                continue;
            }
            if let Some(shown) = written(&there, &r.word, &r.ways, false) {
                let i = all.len();
                at.insert(r.word.clone(), i);
                // The first one stays there: that is the word it is made of, more often than not.
                all.push(Word { shown, likely: r.likely, score: if i == 0 { 1.0 } else { score(0, i) }, sense: 0, judged: true });
            } else {
                unwritten.insert(&r.word, r.likely);
            }
        }
        let alone = all.is_empty() && !rest.iter().take(MORE).any(|r| !own.contains(&r.word) && written(&there, &r.word, &r.ways, false).is_some());
        for (j, w) in family.into_iter().flat_map(|p| p.1).enumerate() {
            let k = key(&w);
            // Nobody else would know it of a phrase.
            if !gone.is_empty() && gone.contains(&verdicts::main_of(&web, &k)) {
                continue;
            }
            let i = match at.get(&k) {
                Some(i) => *i,
                None => {
                    let (likely, judged) = match unwritten.get(&k[..]) {
                        Some(likely) => (*likely, true),
                        None if alone => (LAST, false),
                        None if unknown(&k) && is_whole(&w, &k) => (UNKNOWN, false),
                        None => continue,
                    };
                    at.insert(k, all.len());
                    all.push(Word { shown: w, likely, score: 0.0, sense: 0, judged });
                    all.len() - 1
                }
            };
            let w = &mut all[i];
            w.score += score(1, j);
            if w.judged && w.likely >= AGREED {
                w.likely = w.likely.max(SURE);
            }
        }
        let family = parted(all, POSSIBLE, FAMILY);

        // Those of the same meaning. What articles call synonyms has a group of its own.
        let named: HashSet<String> = out.iter().filter(|g| ["syn", "ant"].contains(&g.kind)).flat_map(|g| &g.parts).flat_map(|p| &p.1).map(|w| key(w)).collect();
        let (mut all, mut at): (Vec<Word>, HashMap<String, usize>) = Default::default();
        for o in same.iter().take(SHOWN) {
            if own.contains(&o.word) || named.contains(&o.word) || at.contains_key(&o.word) {
                continue;
            }
            if let Some(shown) = written(&there, &o.word, &o.ways, large) {
                let i = all.len();
                at.insert(o.word.clone(), i);
                all.push(Word { shown, likely: if o.named || o.languages > 1 { 1.0 } else { LAST }, score: score(0, i), sense: o.sense as usize, judged: true });
            }
        }
        for (j, w) in close.into_iter().flat_map(|p| p.1).enumerate() {
            match at.get(&key(&w)) {
                Some(i) => all[*i].score += score(1, j),
                // Dictionaries that go both ways have words of the other language there.
                None if !same.is_empty() && foreign(&key(&w)) => {}
                None => all.push(Word { shown: w, likely: LAST, score: score(1, j), sense: usize::MAX, judged: true }),
            }
        }
        let meanings: HashMap<String, usize> = at.into_iter().map(|(k, i)| (k, all[i].sense)).collect();
        let [sure, near] = parted(all, [0.0; 2], NEAR);
        let mut senses: Vec<(usize, Vec<String>)> = Vec::new();
        for w in sure {
            match senses.iter_mut().find(|s| s.0 == w.sense) {
                Some(s) => s.1.push(w.shown),
                None => senses.push((w.sense, vec![w.shown])),
            }
        }
        // With one meaning there is nothing to tell apart.
        let parts: Vec<(String, Vec<String>)> = if senses.len() > 1 {
            let of = names.iter().filter_map(|n| Some((*meanings.get(&n.key)?, n)));
            called(&senses.iter().map(|s| s.0).collect::<Vec<_>>(), of, reads).into_iter().zip(senses).map(|(by, s)| (by, s.1)).collect()
        } else {
            senses.into_iter().map(|s| (String::new(), s.1)).collect()
        };

        // What is only possible stands below the others, or apart where there is enough without it.
        let [sure, maybe] = family;
        let mut apart = Vec::new();
        for (kind, mut parts, maybe) in [("near", parts, near), ("family", vec![(String::new(), words(sure))], maybe)] {
            parts.retain(|p| !p.1.is_empty());
            let few = parts.iter().map(|p| p.1.len()).sum::<usize>() < ENOUGH;
            if !maybe.is_empty() {
                if few { parts.push((MAYBE.into(), words(maybe))) } else { apart.insert(0, (kind.to_string(), words(maybe))) }
            }
            if !parts.is_empty() {
                out.push(Group { kind, parts });
            }
        }
        if !apart.is_empty() {
            out.push(Group { kind: "maybe", parts: apart });
        }
        out.sort_by_key(|g| ORDER.iter().position(|k| *k == g.kind));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_no_web_knows_has_to_be_a_word() {
        let is_whole = |word: &str| is_whole(word, &key("de", word));
        assert_eq!(["Zugluft", "Zug um Zug", "fly;flyvemaskine", "новини<новина", "gro괞ziehen"].map(is_whole), [true, true, false, false, false]);
    }

    #[test]
    fn of_what_is_only_possible_the_likeliest_stays() {
        let word = |i: usize, likely: f32, judged: bool| Word { shown: i.to_string(), likely, score: score(0, i), sense: 0, judged };
        let names = |all: Vec<Word>| words(all).join(" ");
        // Few are sure: more may be possible, and what no web can judge stays too.
        let few = vec![word(0, 0.97, true), word(1, 0.76, true), word(2, 0.94, true), word(3, 0.7, true), word(4, UNKNOWN, false), word(5, 0.79, true)];
        let [sure, maybe] = parted(few, POSSIBLE, [2, 3]);
        assert_eq!((names(sure), names(maybe)), ("0".into(), "2 4 5".into()));
        // With enough of them more is asked of the others, and a third of many may be more than ten. Of equal ones the first stay.
        let many = |n: usize| (0..n).map(|i| word(i, if i % 2 == 0 { 0.96 } else if i % 4 == 1 { 0.78 } else { 0.9 }, true)).collect::<Vec<_>>();
        let [sure, maybe] = parted(many(60), POSSIBLE, FAMILY);
        assert_eq!((sure.len(), names(maybe)), (30, "3 7 11 15 19 23 27 31 35 39".into()));
        let [sure, maybe] = parted(many(160), POSSIBLE, FAMILY);
        assert_eq!((sure.len(), maybe.len(), maybe.last().unwrap().shown.as_str()), (80, 26, "103"));
    }

    #[test]
    fn meanings_have_names_in_one_language() {
        let name = |by: &str, lang: &str| Name { by: by.into(), lang: lang.into(), key: String::new() };
        let all = [(1, name("pull", "en")), (1, name("move", "en")), (1, name("move", "en")), (1, name("ход", "ru")), (2, name("train", "en")), (2, name("поезд", "ru")), (3, name("drag", "en")), (3, name("move", "en")), (3, name("move", "en")), (5, name("coup", "fr"))];
        let of = |reads: &str| called(&[2, 1, 3, 4], all.iter().map(|(meaning, n)| (*meaning, n)), reads);
        assert_eq!(of("ru"), ["поезд", "ход", "move", ""]);
        // Two meanings never have the same name.
        assert_eq!(of("de"), ["train", "move", "drag", ""]);
        assert_eq!(of("fr"), of(""));
    }
}
