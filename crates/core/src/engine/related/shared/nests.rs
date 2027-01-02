//! A list of relatives as a nest: which of them each word is made of. See [`crate::related::nest`].

use super::answer::key;
use super::*;
use crate::{crew::each, related::nest::{Member, Nest, NONE}, related::origins::Stated};

/// What a dictionary states of an origin says something from here on.
const STATES: f32 = 0.2;
/// Nobody reads more of them at once.
const MOST: usize = 300;
/// A change that so many pairs of words show is told.
const OFTEN: f32 = 10.0;

/// The words of a nest one below another: each with how deep it stands. What is made of a word comes behind it, and that first which has the
/// word with the lowest number in it. `from`: the word that each is made of.
fn order(from: &[Option<usize>]) -> Vec<(usize, usize)> {
    let n = from.len();
    let mut best: Vec<usize> = (0..n).collect();
    for i in 0..n {
        let mut at = i;
        while let Some(a) = from[at].filter(|a| best[*a] > i) {
            best[a] = i;
            at = a;
        }
    }
    let mut below: Vec<Vec<usize>> = vec![vec![]; n];
    let mut left: Vec<usize> = Vec::new();
    for i in 0..n {
        from[i].map_or(&mut left, |a| &mut below[a]).push(i);
    }
    // The last one of these is the next one.
    for all in below.iter_mut().chain([&mut left]) {
        all.sort_by_key(|i| std::cmp::Reverse(best[*i]));
    }
    let mut left: Vec<(usize, usize)> = left.into_iter().map(|i| (i, 0)).collect();
    let mut out = Vec::with_capacity(n);
    while let Some((i, deep)) = left.pop() {
        out.push((i, deep));
        left.extend(below[i].iter().map(|b| (*b, deep + 1)));
    }
    out
}

impl Engine {
    /// What is known of words of a language, as its web has them, for a [`Nest`](crate::related::nest::Nest).
    pub fn members(&self, lang: &str, words: &[String]) -> Vec<Member> {
        let Some(web) = self.web_of(lang) else { return vec![] };
        let notes = self.notes();
        let books: Vec<Stated> = self.active().into_iter().filter(|d| notes.has(lang, &d.0.id)).filter_map(|d| self.stated(&d.0)).filter(|s| !s.lists_forms() && !s.own).collect();
        let plain: Vec<String> = words.iter().map(|w| net::plain_text(w)).collect();
        let at: HashMap<&str, usize> = plain.iter().enumerate().map(|(i, w)| (&w[..], i)).collect();
        let mut names: HashMap<String, u32> = HashMap::new();
        let stated = each(books.iter().collect(), |b: &Stated| plain.iter().map(|w| b.of(w, &[])).collect::<Vec<_>>());
        web.among(words).into_iter().zip(words).enumerate().map(|(i, (m, word))| {
            let (heard, row) = m.unwrap_or_default();
            let mut new = Member { word: word.encode_utf16().collect(), heard, row, ..Member::default() };
            for marks in stated.iter().map(|b| &b[i]).filter(|m| m.iter().any(|m| m.1 >= STATES)) {
                new.books += 1.0;
                for (name, rate) in marks.iter().filter(|m| m.1 >= STATES) {
                    match at.get(&name[..]) {
                        Some(a) if *a == i => {}
                        Some(a) => match new.names.iter_mut().find(|n| n.0 == *a) {
                            Some(n) => (n.1, n.2) = (n.1.max(*rate), n.2 + 1.0),
                            None => new.names.push((*a, *rate, 1.0)),
                        },
                        None => {
                            let next = names.len() as u32;
                            let id = *names.entry(name.clone()).or_insert(next);
                            match new.origin.iter_mut().find(|o| o.0 == id) {
                                Some(o) => o.1 = o.1.max(*rate),
                                None => new.origin.push((id, *rate)),
                            }
                        }
                    }
                }
            }
            new.origin.sort_unstable_by_key(|o| o.0);
            new
        }).collect()
    }
    /// Words of one family of a language, the one that is asked for first, as a nest: each with how deep it stands, and, if many words of the
    /// language are made so, with what is there instead of what, whether that is at the end, and how many pairs of words show it. Nothing if no web
    /// knows the word.
    pub(in crate::engine) fn related_nest(&self, lang: &str, words: &Value) -> Result<Value> {
        let words: Vec<&str> = words.as_array().into_iter().flatten().filter_map(Value::as_str).take(MOST).collect();
        // "Essen" and "essen" are one word there.
        let (mut keys, mut shown): (Vec<String>, Vec<Vec<&str>>) = Default::default();
        for w in words {
            let k = key(lang, w);
            match keys.iter().position(|x| *x == k) {
                Some(i) => shown[i].push(w),
                None => {
                    keys.push(k);
                    shown.push(vec![w]);
                }
            }
        }
        let Some(changes) = self.web_of(lang).filter(|web| keys.first().is_some_and(|k| web.number(k).is_some())).and_then(|web| web.changes()) else { return Ok(json!([])) };
        let all = self.members(lang, &keys);
        let nest = Nest::new(&all, &changes);
        let from = nest.grow(&Trees::own()[6], NONE);
        let text = |x: &[u16]| String::from_utf16_lossy(x);
        let rows = order(&from).into_iter().flat_map(|(i, deep)| {
            let by = from[i].map(|a| nest.change(a, i)).filter(|c| c.1 >= OFTEN).map(|((end, gone, put), n)| json!({ "gone": text(gone), "put": text(put), "end": end, "often": n as u32 }));
            shown[i].iter().map(move |w| json!({ "word": w, "deep": deep, "by": by }))
        });
        Ok(rows.collect::<Vec<Value>>().into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nests_one_word_below_another() {
        // 0 is asked for: it is made of 3, that of 4, and 2 is made of 4 too. 1 stands alone, 5 is made of 0, and 6 of 1.
        let from = [Some(3), None, Some(4), Some(4), None, Some(0), Some(1)];
        assert_eq!(order(&from), [(4, 0), (3, 1), (0, 2), (5, 3), (2, 1), (1, 0), (6, 1)]);
        assert_eq!(order(&[None, None, None]), [(0, 0), (1, 0), (2, 0)]);
        assert!(order(&[]).is_empty());
    }
}
