//! What the reader has said of two words: that they are of one root, or that they are not. It stands above all that the webs believe, and it holds for
//! the families of both: whoever parts "amare" from "amaro" has parted "amante" from "amarezza" too. The settings keep it, so a backup has it.

use super::answer::{key, written};
use super::*;
use crate::related::web::{Near, SURE};

/// Two words of a language and what was said of them, as [`key`] has them: a web that is made later may know more of their forms.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(in crate::engine) struct Verdict {
    lang: String,
    one: String,
    other: String,
    akin: bool,
}
/// A word goes with one of two others if they are this likely to be akin, and the odds of that are so much better than those of the other one (as a
/// natural logarithm). A compound of both goes with neither. Out of free dictionaries 130 words were asked that have a stranger in their list: told of
/// the best known one the list loses a third of the others by itself, and one of a hundred right words. With [`CLEAR`] at 1 that is two fifths and two.
const SIDE: f32 = 0.9;
const CLEAR: f32 = 1.5;
/// What the reader has said himself is as sure as that.
const TOLD: f32 = 1.0;

/// As far as beliefs can be told apart.
fn odds(p: f32) -> f32 {
    let p = p.clamp(0.03, 0.997);
    (p / (1.0 - p)).ln()
}
fn goes_with(p: f32, rather_than: f32) -> bool {
    p >= SIDE && odds(p) - odds(rather_than) >= CLEAR
}
/// The word as a web has it, a form as its word.
pub(super) fn main_of(web: &Web, word: &str) -> String {
    web.number(word).and_then(|w| web.word(w)).unwrap_or_else(|| word.to_string())
}

/// The relatives of a word as they are after what the reader has said.
pub(super) fn heed(said: &[Verdict], web: &Web, word: &str, near: &mut Vec<Near>) {
    if said.is_empty() {
        return;
    }
    let word = main_of(web, word);
    let before: HashMap<String, f32> = near.iter().map(|n| (n.word.clone(), n.likely)).collect();
    let row = |w: &str| -> HashMap<u32, f32> { web.number(w).and_then(|w| web.kin(w)).into_iter().flatten().collect() };
    for v in said {
        let two = [&v.one, &v.other].map(|w| main_of(web, w));
        let own = two.iter().position(|w| *w == word);
        let [p, q] = [0, 1].map(|i| if own == Some(i) { TOLD } else { before.get(&two[i]).copied().unwrap_or(0.0) });
        let [mine, theirs] = match own {
            Some(i) => [i, 1 - i],
            None if goes_with(p, q) => [0, 1],
            None if goes_with(q, p) => [1, 0],
            None => continue,
        }.map(|i| &two[i]);
        if mine == theirs {
            continue;
        }
        let far = row(theirs);
        if !v.akin {
            let close = if own.is_none() { row(mine) } else { HashMap::new() };
            for n in near.iter_mut() {
                let w = web.number(&n.word);
                let of = |row: &HashMap<u32, f32>| w.and_then(|w| row.get(&w)).copied();
                if n.word == *theirs || goes_with(of(&far).unwrap_or(0.0), of(&close).unwrap_or(n.likely)) {
                    n.likely = 0.0;
                }
            }
            continue;
        }
        // The whole family of the other one comes along, as sure as it is there.
        let much = p.max(q);
        let mut more: Vec<(String, f32)> = far.into_iter().filter(|r| r.1 >= SURE).filter_map(|(w, p)| Some((web.word(w)?, p * much))).collect();
        more.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        more.insert(0, (theirs.clone(), much));
        for (w, p) in more.into_iter().filter(|m| m.0 != word) {
            match near.iter_mut().find(|n| n.word == w) {
                Some(n) => n.likely = n.likely.max(p),
                None => near.push(Near { word: w, likely: p, place: 0.0, x: Default::default(), ways: vec![] }),
            }
        }
        // Of a long list only the beginning is shown, and what he has said himself has to be there. The first one is the word that it is made of.
        if let Some(i) = near.iter().position(|n| own.is_some() && n.word == *theirs).filter(|i| *i > 1) {
            near[1..=i].rotate_right(1);
        }
    }
}
/// The other word of each pair that has this one, as [`main_of`] has it, and what was said of the two.
pub(super) fn others(said: &[Verdict], web: &Web, word: &str) -> Vec<(String, bool)> {
    if said.is_empty() {
        return vec![];
    }
    let word = main_of(web, word);
    said.iter().filter_map(|v| {
        let [one, other] = [&v.one, &v.other].map(|w| main_of(web, w));
        (one == word).then(|| other.clone()).or((other == word).then_some(one)).map(|w| (w, v.akin))
    }).collect()
}
/// The pairs that he has parted, each both ways.
pub(super) fn parted(said: &[Verdict], web: &Web) -> HashSet<[String; 2]> {
    said.iter().filter(|v| !v.akin).map(|v| [&v.one, &v.other].map(|w| main_of(web, w))).flat_map(|[a, b]| [[b.clone(), a.clone()], [a, b]]).collect()
}

impl Engine {
    /// What the reader has said of words of a language.
    pub(super) fn said_of(&self, lang: &str) -> Vec<Verdict> {
        self.settings.lock().unwrap().akin.iter().filter(|v| v.lang == lang).cloned().collect()
    }
    /// The words that he has called akin to the one that these dictionaries have, and those that he has parted from it, as they write them. All of
    /// them, for he has to be able to take that back.
    pub(in crate::engine::related) fn said_at(&self, lang: &str, answers: &[Asked]) -> [Vec<String>; 2] {
        let (said, mut out) = (self.said_of(lang), [vec![], vec![]]);
        let Some((web, word)) = Some(said.is_empty()).filter(|none| !none).and_then(|_| self.web_of(lang)).zip(answers.iter().find(|a| a.shown.is_some()).map(|a| a.about())) else { return out };
        let there: Vec<&Asked> = answers.iter().filter(|a| a.open.is_some()).collect();
        for (w, akin) in others(&said, &web, &word) {
            out[!akin as usize].push(written(&there, &w, &[], false).unwrap_or(w));
        }
        out
    }
    /// The reader says whether two words of a language are akin, or takes that back.
    pub(in crate::engine) fn related_judge(&self, lang: &str, word: &str, other: &str, akin: Option<bool>) -> Result<Value> {
        let [one, other] = [word, other].map(|w| key(lang, w));
        let web = self.web_of(lang);
        let of = |w: &str| web.as_ref().map_or_else(|| w.to_string(), |web| main_of(web, w));
        let two = [of(&one), of(&other)];
        if lang.is_empty() || two.iter().any(|w| w.is_empty()) || two[0] == two[1] {
            return bad("no two words");
        }
        let mut s = self.settings.lock().unwrap();
        s.akin.retain(|v| {
            let own = [of(&v.one), of(&v.other)];
            v.lang != lang || own != two && (&own[0], &own[1]) != (&two[1], &two[0])
        });
        s.akin.extend(akin.map(|akin| Verdict { lang: lang.into(), one, other, akin }));
        self.store.put("settings.json", &serde_json::to_vec(&*s).unwrap())?;
        Ok(Value::Null)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_reader_says_holds_for_both_families() {
        let names = ["amante", "amare", "amarezza", "amaro", "amaretto", "amore", "essen", "aas", "aasgeier", "haus", "haustuer", "tuer"];
        let mut names = names.to_vec();
        names.sort_unstable();
        // One word is the verb and the plural of the adjective.
        let web = web::small(&names, &[
            ("amare", "amante", 0.98), ("amare", "amore", 0.97), ("amare", "amaro", 0.96), ("amare", "amarezza", 0.9), ("amare", "amaretto", 0.97), ("amante", "amore", 0.97),
            ("amaro", "amarezza", 0.99), ("amaro", "amaretto", 0.98), ("amaro", "amore", 0.6), ("amaro", "amante", 0.8), ("aas", "aasgeier", 0.98),
            ("haus", "haustuer", 0.99), ("tuer", "haustuer", 0.99), ("haus", "tuer", 0.9),
        ]);
        let list = |said: &[(&str, &str, bool)], word: &str| {
            let said: Vec<Verdict> = said.iter().map(|(a, b, akin)| Verdict { lang: "it".into(), one: a.to_string(), other: b.to_string(), akin: *akin }).collect();
            let mut near: Vec<Near> = web.kin(web.number(word).unwrap()).unwrap().into_iter().map(|(w, p)| Near { word: web.word(w).unwrap(), likely: p, place: 0.0, x: Default::default(), ways: vec![] }).collect();
            heed(&said, &web, word, &mut near);
            let mut left: Vec<String> = near.into_iter().filter(|n| n.likely >= 0.5).map(|n| n.word).collect();
            left.sort_unstable();
            left.join(" ")
        };
        let lists = |said: &[(&str, &str, bool)], words: &[&str]| words.iter().map(|w| list(said, w)).collect::<Vec<_>>();
        assert_eq!(list(&[], "amare"), "amante amaretto amarezza amaro amore");
        // "Amarezza" goes with the word that was parted from it, and "amaretto" is as close to both: the reader has to say that himself.
        for said in [("amare", "amaro", false), ("amaro", "amare", false)] {
            assert_eq!(list(&[said], "amare"), "amante amaretto amore");
            // Their relatives are parted as well, and nobody has to say that of each.
            assert_eq!(lists(&[said], &["amante", "amarezza", "haus"]), ["amare amore", "amaro", "haustuer tuer"]);
        }
        // A compound of both keeps both.
        assert_eq!(lists(&[("haus", "tuer", false)], &["haus", "haustuer", "tuer"]), ["haustuer", "haus tuer", "haustuer"]);
        // And what nobody would have thought of comes with its family.
        assert_eq!(list(&[], "essen"), "");
        assert_eq!(lists(&[("essen", "aas", true)], &["essen", "aas", "aasgeier"]), ["aas aasgeier", "aasgeier essen", "aas essen"]);
        // No word is parted from itself.
        assert_eq!(list(&[("amare", "amare", false)], "amare"), list(&[], "amare"));
    }
}
