//! The words of several dictionaries as one list, in the order of the alphabet, to leaf through. No file is made
//! for it: every piece is put together when somebody gets there.
//!
//! A row has a number, as in the list of one dictionary: how many entries of all of them stand before it.
//! So the numbers grow from row to row, and they tell how far down the list one is.

use super::*;

/// What the dictionaries have for some letters.
#[derive(Default)]
struct Row {
    /// How many entries.
    many: u64,
    /// How the words are written, and which dictionary has them so.
    written: Vec<(String, usize)>,
}
impl Row {
    /// Every word once, whatever case the dictionaries prefer. But "Polish" and "polish" are two words where one
    /// dictionary has both.
    fn words(self) -> Vec<String> {
        let mut alike: Vec<(String, Vec<(String, usize)>)> = Vec::new();
        for (word, dict) in self.written {
            let small = word.to_lowercase();
            match alike.iter_mut().find(|a| a.0 == small) {
                Some(a) => a.1.push((word, dict)),
                None => alike.push((small, vec![(word, dict)])),
            }
        }
        alike.into_iter().flat_map(|(_, all)| {
            let of = |dict: usize| all.iter().filter(move |w| w.1 == dict);
            let times = |word: &str| all.iter().filter(|w| w.0 == word).count();
            // The first of those that have most.
            match all.iter().map(|w| w.1).rev().max_by_key(|d| of(*d).count()) {
                Some(d) if of(d).count() > 1 => of(d).map(|w| w.0.clone()).collect(),
                _ => all.iter().rev().max_by_key(|w| times(&w.0)).map(|w| w.0.clone()).into_iter().collect::<Vec<_>>(),
            }
        }).collect()
    }
}
type Rows = BTreeMap<String, Row>;

struct Leaves(Vec<Arc<Live>>);
impl Leaves {
    fn count(&self) -> u64 {
        self.0.iter().map(|d| d.words().count as u64).sum()
    }
    /// Where entries that are not before the key begin in each dictionary.
    fn places(&self, key: &str) -> Result<Vec<u32>> {
        self.0.iter().map(|d| d.words().position(key)).collect()
    }
    /// The letters of the entry with this number, or of the last one.
    fn key_at(&self, n: u64) -> Result<String> {
        let mut from = vec![0; self.0.len()];
        let mut to: Vec<u32> = self.0.iter().map(|d| d.words().count).collect();
        let sum = |all: &[u32]| all.iter().map(|n| *n as u64).sum::<u64>();
        let mut last = String::new();
        loop {
            // Half of what is left of the longest list goes with every step.
            let Some(i) = (0..to.len()).filter(|i| from[*i] < to[*i]).max_by_key(|i| to[*i] - from[*i]) else { return Ok(last) };
            let Some(e) = self.0[i].words().get(from[i] + (to[i] - from[i]) / 2)? else { return Ok(last) };
            let at = self.places(&e.fold)?;
            if sum(&at) > n {
                to = at;
                continue;
            }
            // No key stands between these two.
            from = self.places(&format!("{}\0", e.fold))?;
            last = e.fold;
            if sum(&from) > n {
                return Ok(last);
            }
        }
    }
    /// What stands between two places of each dictionary, but no more than the first `most` keys of each.
    fn between(&self, from: &[u32], to: Option<&[u32]>, most: usize) -> Result<Rows> {
        let all = each((0..self.0.len()).collect(), |i| -> Result<Vec<(String, String)>> {
            let mut mine: Vec<(String, String)> = Vec::new();
            let mut keys = 0;
            self.0[i].words().walk(from[i], |n, e| {
                if to.is_some_and(|to| n >= to[i]) {
                    return false;
                }
                if mine.last().is_none_or(|w| w.0 != e.fold) {
                    keys += 1;
                    if keys > most {
                        return false;
                    }
                }
                mine.push((e.fold.into(), e.word.into()));
                true
            })?;
            Ok(mine)
        });
        let mut rows = Rows::new();
        for (i, mine) in all.into_iter().enumerate() {
            for (key, word) in mine? {
                let row = rows.entry(key).or_default();
                row.many += 1;
                if !row.written.iter().any(|w| w.1 == i && w.0 == word) {
                    row.written.push((word, i));
                }
            }
        }
        Ok(rows)
    }
    /// About so many rows from a key on, whole keys only, and the number of what comes after them.
    fn after(&self, key: &str, limit: usize) -> Result<(Vec<(u64, String)>, Option<u64>)> {
        let from = self.places(key)?;
        let mut at = from.iter().map(|n| *n as u64).sum();
        let mut out = Vec::new();
        for (_, row) in self.between(&from, None, limit)?.into_iter().take(limit) {
            if out.len() >= limit {
                break;
            }
            let many = row.many;
            out.extend(row.words().into_iter().enumerate().map(|(i, w)| (at + i as u64, w)));
            at += many;
        }
        Ok((out, Some(at).filter(|at| *at < self.count())))
    }
    /// The same before a key.
    fn before(&self, key: &str, limit: usize) -> Result<Vec<(u64, String)>> {
        let to = self.places(key)?;
        let mut at: u64 = to.iter().map(|n| *n as u64).sum();
        if at == 0 || limit == 0 {
            return Ok(vec![]);
        }
        // Many dictionaries have the same words, so rows are far fewer than entries.
        let first = self.key_at(at.saturating_sub((limit * self.0.len()) as u64))?;
        let mut out: Vec<(u64, String)> = Vec::new();
        for (_, row) in self.between(&self.places(&first)?, Some(&to), usize::MAX)?.into_iter().rev() {
            if out.len() >= limit {
                break;
            }
            at -= row.many;
            out.extend(row.words().into_iter().enumerate().map(|(i, w)| (at + i as u64, w)).rev());
        }
        out.reverse();
        Ok(out)
    }
}

impl Engine {
    /// Like [`Engine::neighbours`] for the dictionaries `ids` together: rows around `word`, around the row with the
    /// number `middle`, from the number `from` on, or those before the number `to`.
    pub(super) fn leaf(&self, args: &Value) -> Result<Value> {
        let ids = args["ids"].as_array().into_iter().flatten().filter_map(Value::as_str);
        let all = Leaves(ids.filter_map(|id| Some(self.live(id).ok()?.1)).filter(|d| d.words().count > 0).collect());
        let limit = args["limit"].as_u64().unwrap_or(200).clamp(1, 1000) as usize;
        let count = all.count();
        let (mut at, mut found) = (None, false);
        let (words, next) = if let Some(to) = args["to"].as_u64() {
            (all.before(&all.key_at(to)?, limit)?, None)
        } else if let Some(from) = args["from"].as_u64() {
            if from < count { all.after(&all.key_at(from)?, limit)? } else { (vec![], None) }
        } else {
            let word = args["word"].as_str();
            let key = match word {
                Some(word) => fold(word),
                None => all.key_at(args["middle"].as_u64().unwrap_or(0))?,
            };
            let (after, next) = all.after(&key, limit.div_ceil(2))?;
            let mut words = all.before(&key, limit / 2)?;
            let here: Vec<_> = after.iter().take_while(|w| fold(&w.1) == key).collect();
            if let Some(word) = word {
                found = !here.is_empty();
                let small = word.to_lowercase();
                let same = here.iter().find(|w| w.1 == word).or_else(|| here.iter().find(|w| w.1.to_lowercase() == small));
                at = same.copied().or(after.first()).or(words.last()).map(|w| w.0);
            }
            words.extend(after);
            (words, next)
        };
        Ok(json!({ "words": words, "next": next, "at": at, "found": found, "count": count }))
    }
}
