//! Two words that the reader has in mind: how likely it is that they are of one root, and what speaks for that and against it.

use super::*;
use super::{answer::{key, written}, steps::claim};
use crate::{crew::each, related::web::SURE, text::plain};

/// So many words that surely belong to either of them are told.
const SHOWN: usize = 4;
/// A word is of a further language if that has such a part of the claim to it that the first one has: "gift" and "Gift", but not the "Haus" of some
/// books on architecture.
const OF: f32 = 0.3;
/// A dictionary counts for so much less if it writes the word in another way than the reader has: "Hose" for whoever types "hose".
const OTHERWISE: f32 = 0.25;

impl Asked {
    /// Whether its articles about a word have the other one somewhere. Only where that is no translation.
    fn cites(&self, word: &str, other: &str) -> bool {
        let (own, key) = (self.open.as_deref().is_some_and(|o| o.roots.habits.own), fold(other));
        let has = |html: &String| plain(html).split(|c: char| !c.is_alphanumeric()).any(|w| fold(w) == key);
        own && Near::new(&self.live, self.open.as_deref(), fold(word)).own(word).is_ok_and(|o| o.html.iter().any(has))
    }
}
/// How many dictionaries translate both words, or 0 if any of all these translations is the same.
fn apart(one: &[Asked], other: &[Asked]) -> usize {
    let texts = |all: &[Asked]| -> HashMap<String, (String, Vec<String>)> {
        let own = |a: &Asked| Some((a.id.clone(), (a.to.clone(), a.gives(a.shown.as_deref()?)?.into_iter().map(|m| m.key).collect::<Vec<_>>())));
        each(all.iter().collect(), own).into_iter().flatten().filter(|t| !t.1 .1.is_empty()).collect()
    };
    let [one, other] = [one, other].map(texts);
    let said: HashSet<(&str, &str)> = one.values().flat_map(|(to, all)| all.iter().map(|t| (&to[..], &t[..]))).collect();
    if other.values().any(|(to, all)| all.iter().any(|t| said.contains(&(&to[..], &t[..])))) {
        return 0;
    }
    one.keys().filter(|id| other.contains_key(*id)).count()
}

impl Engine {
    /// The languages that a word is of, by the webs that know it, each with its claim beside that of the first one. `typed`: how the reader has written
    /// it, if that is known.
    pub(super) fn languages_of(&self, notes: &steps::Notes, all: &[Asked], among: &HashSet<String>, word: &str, typed: Option<&str>) -> Vec<(String, f32)> {
        let told = self.tongues_of(notes, all, among);
        let many = |lang: &str| -> f32 {
            let own = all.iter().zip(&told.of).filter(|(_, (langs, _))| langs.contains(&lang));
            let so = |a: &Asked, page: &Option<whole::Page>| typed.is_none_or(|t| a.shown.as_deref() == Some(t) && page.as_ref().is_none_or(|p| p.writes(lang)));
            own.map(|(a, (_, page))| if so(a, page) { 1.0 } else { OTHERWISE }).sum()
        };
        let known = told.langs.iter().filter(|l| self.web_of(l.0).is_some_and(|w| w.knows(&key(l.0, word))));
        let mut known: Vec<(String, f32)> = known.map(|l| (l.0.to_string(), claim(l.0, many(l.0), l.1[2]))).collect();
        known.sort_by(|a, b| b.1.total_cmp(&a.1));
        let most = known.first().map_or(1.0, |l| l.1);
        known.into_iter().map(|(l, n)| (l, n / most)).filter(|l| l.1 >= OF).collect()
    }
    /// `of` and `with`: the dictionaries that have the one word, and those that have the other, as [`Engine::related_all`] gets them, `typed`: how the
    /// reader has written the other one. What
    /// [`Engine::related_why`] tells of the other word, and with it `langs`: the language of either, `lang`: the one that they are compared in,
    /// if a web has both, `same`: whether they are forms of one word, `apart`: how many dictionaries translate both, and never in the same
    /// way, `kin`: words that surely belong to the one, and those of the other, if they are not the same ones.
    pub(in crate::engine) fn related_two(&self, of: &Value, with: &Value, among: &HashSet<String>, typed: Option<&str>) -> Result<Value> {
        let [one, other] = [of, with].map(|of| self.asked(of).into_iter().map(|a| a.0).collect::<Vec<_>>());
        let [Some(x), Some(y)] = [&one, &other].map(|all| all.first().and_then(|a| a.shown.as_deref())) else { return Ok(Value::Null) };
        let notes = self.notes();
        let [a, b] = [(&one, x, Some(x)), (&other, y, typed)].map(|(all, word, typed)| self.languages_of(&notes, all, among, word, typed));
        // "House" and "hose" are both in some German books, but whoever writes them like that has the English ones in mind.
        let both = a.iter().filter_map(|(l, p)| Some((&l[..], p * b.iter().find(|o| o.0 == *l)?.1))).rev().max_by(|a, b| a.1.total_cmp(&b.1)).map(|l| l.0);
        // The dictionaries that say what they say of the word as one of that language.
        let mine = |all: &[Asked]| -> Vec<Value> {
            let own = all.iter().filter(|a| both.is_none_or(|l| notes.has(l, &a.id)));
            own.map(|a| json!({ "id": a.id, "word": a.shown })).collect()
        };
        // A web only knows how words of its own language belong together.
        let mut out = self.related_why(&mine(&one).into(), among, &json!([y]), both.is_none())?[y].take();
        if both.is_none() {
            (out["likely"], out["by"], out["like"]) = (Value::Null, Value::Null, json!([]));
        }
        let web = both.and_then(|l| self.web_of(l));
        let same = both.zip(web.as_ref()).is_some_and(|(l, web)| web.number(&key(l, x)) == web.number(&key(l, y)));
        let sure = |web: &Web, lang: &str, all: &[Asked], word: &str| {
            let [_, two, three, ..] = Trees::own();
            let near = web.near(&key(lang, word), None, two, Some(three), SURE).unwrap_or_default();
            let there: Vec<&Asked> = all.iter().filter(|a| a.open.is_some() && notes.has(lang, &a.id)).collect();
            let shown: Vec<String> = near.iter().filter_map(|n| written(&there, &n.word, &n.ways, false)).filter(|w| w != word).take(SHOWN).collect();
            (near.into_iter().map(|n| n.word).collect::<HashSet<_>>(), shown)
        };
        let kin = both.zip(web.as_ref()).filter(|_| !same && out["own"] != json!(true) && out["likely"].as_f64().is_none_or(|p| p < SURE as f64)).and_then(|(l, web)| {
            let [(a, one), (b, other)] = [(&one, x), (&other, y)].map(|(all, word)| sure(web, l, all, word));
            (a.is_disjoint(&b) && !(one.is_empty() && other.is_empty())).then_some([one, other])
        });
        // Books of one language tell of words of others too: "related to Dutch huis, German Haus".
        let langs = [&a, &b].map(|l| l.first().map(|l| &l.0[..]));
        if langs[0] != langs[1] && fold(x) != fold(y) {
            let cites = |all: &[Asked], word: &str, other: &str| each(all.iter().collect(), |a: &Asked| a.cites(word, other).then(|| a.id.clone()));
            let named: BTreeSet<String> = cites(&one, x, y).into_iter().chain(cites(&other, y, x)).flatten().collect();
            out["named"] = json!(named);
        }
        let apart = if same || both.is_none() { 0 } else { apart(&one, &other) };
        let more = json!({ "langs": langs, "lang": both, "same": same, "apart": apart, "kin": kin });
        if let (Some(out), Value::Object(more)) = (out.as_object_mut(), more) {
            out.extend(more);
        }
        Ok(out)
    }
}
