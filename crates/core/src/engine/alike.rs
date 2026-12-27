//! What the words of one root in the common list of several dictionaries tell about each other.
//!
//! Forms: lists for pronunciation or frequency have "befindet", "befindest" and "befindendem" as words of their own,
//! and "Befund" would be lost among them.
//!
//! No list tells that it is full of forms, and the reader may have no Hunspell file. But every dictionary has shown
//! how often one ending takes the place of another in it. "-en" and "-est" do so all over a list with forms and hardly
//! ever in others, while "-en" and "-ung" do in all of them: "Verwirrung" is a word by itself, also where only a list
//! with forms has it.

use super::related::Asked;
use super::*;
use crate::related::family::letters;

/// So many pairs of words among 40 thousand, so many times more often than in the other dictionaries. Read by eye
/// in five languages: from ten times on there are hardly any but forms, from three on a few derived words too,
/// which no dictionary with articles had.
const PAIRS: f32 = 10.0;
const AMONG: f32 = 40_000.0;
const TIMES: f32 = 10.0;
/// Where a list is known to be full of forms.
const LESS: f32 = 3.0;
/// No form has so many letters after the whole main word.
const LONG: usize = 6;
/// So many forms of one word a list full of them has at least.
const FORMS: usize = 3;

/// Takes words of one root away that are only forms of others there.
pub(super) fn without_forms(all: &mut [Asked]) {
    struct Word {
        letters: Vec<u16>,
        /// Dictionaries that have it as a word of one root, or `None` for the word that all this is about.
        of: Option<Vec<usize>>,
    }
    let mut words: HashMap<String, Word> = HashMap::new();
    for (i, a) in all.iter().enumerate() {
        for key in a.keys() {
            words.extend(letters(key).map(|letters| (key.clone(), Word { letters, of: None })));
        }
        for key in a.family().map(|w| fold(w)) {
            let Some(letters) = letters(&key) else { continue };
            if let Some(of) = &mut words.entry(key).or_insert(Word { letters, of: Some(vec![]) }).of {
                if of.last() != Some(&i) {
                    of.push(i);
                }
            }
        }
    }
    // "Hand" is in English dictionaries too, but there it has other words of its root.
    let one_language = |i: usize, of: &[usize]| {
        let has = |dict: usize| move |w: &&Word| w.of.as_ref().is_some_and(|of| of.contains(&dict));
        let own = words.values().filter(has(i));
        let (shared, others): (Vec<_>, Vec<_>) = own.partition(|w| of.iter().any(|d| has(*d)(w)));
        shared.len() * 3 >= others.len() && !shared.is_empty()
    };
    let rate = |i: usize, a: &Word, b: &Word| {
        let (times, among) = all[i].rules().map_or((0.0, 0.0), |r| r.turns(&a.letters, &b.letters));
        (times, among, times / among.max(1.0))
    };
    let is_form = |form: &Word, of: &[usize], main: &Word, wanted: f32| {
        // "Telefon" and "Telefonsystem": a compound.
        if form.letters.len() >= main.letters.len() + LONG && form.letters.starts_with(&main.letters) {
            return false;
        }
        let mut least = f32::MAX;
        for i in of {
            least = least.min(rate(*i, main, form).2);
            // This one has it, and is not full of such forms.
            if least * AMONG < PAIRS {
                return false;
            }
        }
        // Lists with forms do not have all of them, so the word may be missing in one.
        let (mut like, mut unlike, mut times, mut among) = (0, 0, 1.0, 0.0);
        for i in (0..all.len()).filter(|i| !of.contains(i) && main.of.as_ref().map_or_else(|| one_language(*i, of), |m| m.contains(i))) {
            let (t, n, r) = rate(i, main, form);
            if r * 2.0 >= least {
                like += 1;
            } else {
                (unlike, times, among) = (unlike + 1, times + t, among + n);
            }
        }
        like < unlike && least * among >= wanted * times
    };
    // Those that most dictionaries have come first: what is a form itself says nothing of others.
    let many = |w: &Word| w.of.as_ref().map_or(usize::MAX, Vec::len);
    let mut order: Vec<(&String, &Word)> = words.iter().collect();
    order.sort_by_key(|(key, w)| (std::cmp::Reverse(many(w)), w.letters.len(), *key));
    let find = |wanted: f32, among: &dyn Fn(&[usize]) -> bool| {
        let (mut kept, mut found): (Vec<&Word>, Vec<(&String, &[usize])>) = Default::default();
        for (key, w) in &order {
            match &w.of {
                Some(of) if among(of) && kept.iter().any(|main| is_form(w, of, main, wanted)) => found.push((key, of)),
                _ => kept.push(w),
            }
        }
        found
    };
    // One or two take little room, and may be derived words that no other dictionary has.
    let sure = find(TIMES, &|_| true);
    let full: Vec<bool> = (0..all.len()).map(|i| sure.iter().filter(|g| g.1.contains(&i)).count() >= FORMS).collect();
    // What only lists full of forms have needs less.
    let gone: HashSet<&String> = find(LESS, &|of| of.iter().all(|i| full[*i])).into_iter().map(|g| g.0).collect();
    if !gone.is_empty() {
        all.iter_mut().for_each(|a| a.keep_in_family(|w| !gone.contains(&fold(w))));
    }
}

/// Takes words of one root away that hardly any dictionary puts there, though many have them. One of a hundred
/// dictionaries is always wrong: "befeinden" is explained as "sich in Feindschaft befinden".
pub(super) fn without_outvoted(all: &mut [Asked]) {
    /// One of so many. In German dictionaries every second word that one of eight puts there is right yet, as
    /// "Fund" beside "befinden".
    const PART: usize = 12;
    // "Username" and "usable" show what they come from, though many a dictionary misses it for so short a word as "use".
    let keys: HashSet<&String> = all.iter().flat_map(|a| a.keys()).filter(|k| !k.is_empty()).collect();
    let shows = |w: &str| keys.iter().any(|k| {
        let same = w.chars().zip(k.chars()).take_while(|(a, b)| a == b).count();
        same > 0 && same + 1 >= k.chars().count().min(w.chars().count()) || w.ends_with(k.as_str()) || k.ends_with(w)
    });
    // Who has nothing at all to say of the word has no voice.
    let voices: Vec<&Asked> = all.iter().filter(|a| a.family().next().is_some()).collect();
    let mut named: HashMap<String, usize> = HashMap::new();
    for a in &voices {
        for key in a.family().map(|w| fold(w)).collect::<HashSet<_>>() {
            *named.entry(key).or_default() += 1;
        }
    }
    let doubtful: Vec<(&String, usize)> = named.iter().filter(|n| n.1 * PART <= voices.len() && !shows(n.0)).map(|n| (n.0, *n.1)).collect();
    if doubtful.is_empty() {
        return;
    }
    let has: Vec<Vec<bool>> = each(voices, |a| doubtful.iter().map(|(w, _)| a.has(w)).collect());
    let gone: HashSet<&String> = doubtful.iter().enumerate()
        .filter(|(i, (_, times))| times * PART <= has.iter().filter(|h| h[*i]).count()).map(|(_, (w, _))| *w).collect();
    if !gone.is_empty() {
        all.iter_mut().for_each(|a| a.keep_in_family(|w| !gone.contains(&fold(w))));
    }
}
