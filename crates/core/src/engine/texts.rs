//! Search in the text of articles: building the index bit by bit, and asking it.

use super::*;
use crate::{
    crew::{cores, together},
    fulltext::{self, Part, PartBuilder, Query, PART},
};
use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    time::{Duration, Instant},
};

/// Bytes of articles read in one call, so that others get their turn.
const STEP: usize = 3 << 20;
/// So many threads read them. One is left for the reader, who may go on meanwhile.
const HANDS: usize = 4;

/// A search comes back after that time with what it has found, once it has read so many articles.
const PATIENCE: Duration = Duration::from_millis(150);
const ENOUGH: usize = 500;
/// It reads as many of them together as take about so long.
const TURN: Duration = Duration::from_millis(400);
const MOST: usize = 50_000;

/// An index that is being built.
pub(super) struct Job {
    id: String,
    /// Places of articles with the first entry that leads there, in the order of the file.
    docs: Vec<((u64, u64), u32)>,
    at: usize,
    /// Each thread has its own.
    part: Vec<PartBuilder>,
    parts: usize,
}

/// All parts of the index, when it is complete. `own` is how the names of the files begin.
pub(super) fn open(store: &dyn Store, own: &str) -> Option<Vec<Part>> {
    let done = store.get(&format!("{own}texts"))?;
    let n: usize = String::from_utf8(io::read_all(&*done).ok()?).ok()?.parse().ok()?;
    let part = |i| Some(Part { words: Index::open(store.get(&format!("{own}text{i}"))?).ok()?, lists: store.get(&format!("{own}list{i}"))? });
    (0..n).map(part).collect()
}

impl Engine {
    pub(super) fn drop_texts(&self, info: &Info) {
        self.store.remove(&Self::cache_name(info, "texts"));
        // Parts of an unfinished index have no list of their own.
        for i in 0.. {
            let names = [format!("text{i}"), format!("list{i}")].map(|k| Self::cache_name(info, &k));
            if names.iter().all(|n| self.store.get(n).is_none()) {
                break;
            }
            names.iter().for_each(|n| self.store.remove(n));
        }
    }

    /// Goes on with the index of a dictionary. Answers how much is done, from 0 to 1.
    pub(super) fn index_text(&self, id: &str, again: bool) -> Result<Value> {
        let mut job = self.job.lock().unwrap_or_else(|e| e.into_inner());
        let (info, live) = self.live(id)?;
        if again || job.as_ref().is_none_or(|j| j.id != id) {
            if live.texts().is_some() && !again {
                return Ok(json!({ "done": 1 }));
            }
            self.drop_texts(&info);
            let mut docs = Vec::new();
            live.words().walk(0, |n, e| {
                docs.push((e.loc, n));
                true
            })?;
            docs.sort_unstable();
            docs.dedup_by_key(|d| d.0);
            *job = Some(Job { id: id.into(), docs, at: 0, part: vec![], parts: 0 });
        }
        let j = job.as_mut().unwrap();
        let dict = live.dict()?;
        // The next article, how much has been read, and how large the part is.
        let state = Mutex::new((j.at, 0, j.part.iter().map(PartBuilder::size).sum::<usize>()));
        let free = Mutex::new(std::mem::take(&mut j.part));
        let hands = cores().saturating_sub(1).clamp(1, HANDS);
        together(hands, || {
            let mut part = free.lock().unwrap().pop().unwrap_or_default();
            let (mut read, mut size) = (0, part.size());
            loop {
                let mut now = state.lock().unwrap();
                now.1 += read;
                now.2 += part.size() - size;
                if now.1 >= STEP * hands || now.2 >= PART {
                    break;
                }
                let Some(&(loc, n)) = j.docs.get(now.0) else { break };
                now.0 += 1;
                drop(now);
                (read, size) = (200, part.size());
                let Ok(Some(e)) = live.words().get(n) else { continue };
                // One damaged article should not leave the others unfound.
                if let Ok(Ok(Article::Html(html))) = catch_unwind(AssertUnwindSafe(|| dict.article(&e.word, loc))) {
                    read += html.len();
                    part.add(n, &text::plain(&html));
                }
            }
            free.lock().unwrap().push(part);
        });
        let (at, _, size) = state.into_inner().unwrap();
        (j.at, j.part) = (at, free.into_inner().unwrap());
        let end = j.at == j.docs.len();
        if size > 0 && (end || size >= PART) {
            let (words, lists) = fulltext::build(std::mem::take(&mut j.part));
            self.store.put(&Self::cache_name(&info, &format!("list{}", j.parts)), &lists)?;
            self.store.put(&Self::cache_name(&info, &format!("text{}", j.parts)), &words)?;
            j.parts += 1;
        }
        if !end {
            return Ok(json!({ "done": j.at as f64 / j.docs.len() as f64 }));
        }
        self.store.put(&Self::cache_name(&info, "texts"), j.parts.to_string().as_bytes())?;
        *job = None;
        self.reopen(id)?;
        Ok(json!({ "done": 1 }))
    }

    pub(super) fn forget_text(&self, id: &str) -> Result<Value> {
        let (info, _) = self.live(id)?;
        self.drop_texts(&info);
        self.reopen(id)?;
        Ok(self.dicts())
    }

    pub(super) fn clear_texts(&self) {
        // Whoever makes one right now ends that step first.
        let mut job = self.job.lock().unwrap_or_else(|e| e.into_inner());
        *job = None;
        self.files_for("texts").for_each(|name| self.store.remove(&name));
        for slot in self.slots.write().unwrap().iter_mut().filter(|s| s.info.texts) {
            slot.info.texts = false;
            slot.live = slot.live.as_ref().map(|old| Arc::new(self.live_as(&slot.info, old.outlines.clone())));
        }
        self.save_catalogue();
    }

    /// Opens a dictionary anew after its files of ours have changed.
    fn reopen(&self, id: &str) -> Result<()> {
        let (mut info, old) = self.live(id)?;
        let live = Arc::new(self.live_as(&info, old.outlines.clone()));
        info.texts = live.texts().is_some();
        if let Some(slot) = self.slots.write().unwrap().iter_mut().find(|s| s.info.id == id) {
            *slot = Slot { info: Info { enabled: slot.info.enabled, ..info }, live: Some(live) };
        }
        self.save_catalogue();
        Ok(())
    }

    /// Articles with all the words. `from` is what the previous answer called `next`.
    pub(super) fn texts(&self, query: &str, dicts: &Dicts, from: &Value, limit: usize) -> Result<Value> {
        let query = Query::new(query);
        let number = |i: usize| from[i].as_u64().unwrap_or(0) as usize;
        let (first, mut skip) = (number(0), number(1));
        let mut hits = Vec::new();
        let mut next = Value::Null;
        // A browser has no clock for us.
        let since = (!cfg!(target_family = "wasm")).then(Instant::now);
        let mut read = 0;
        // Mostly each of them fits. But quoted words may be scattered in most articles, and the more of these are read
        // together, the less has to be unpacked twice.
        let mut many = number(2).max(limit);
        'all: for (i, (info, live)) in dicts.iter().enumerate().skip(first) {
            let Some(parts) = live.texts() else { continue };
            if query.is_empty() {
                break;
            }
            let mut found = Vec::new();
            for p in parts {
                found.extend(p.find(&query)?);
            }
            found.sort_unstable();
            let mut at = std::mem::take(&mut skip);
            while at < found.len() {
                if read > 0 {
                    let wanted = if hits.len() == limit { limit } else { limit - hits.len() };
                    let turn = since.map_or(u128::MAX, |t| read as u128 * TURN.as_micros() / t.elapsed().as_micros().max(1));
                    many = (wanted * (read + 1) / (hits.len() + 1)).min(5 * read).min(turn.min(MOST as u128) as usize).max(1);
                }
                if hits.len() == limit || read >= ENOUGH && since.is_none_or(|t| t.elapsed() > PATIENCE) {
                    next = json!([i, at, many]);
                    break 'all;
                }
                let some = &found[at..found.len().min(at + many.min(MOST))];
                for passage in passages(live, some, &query)? {
                    if hits.len() == limit {
                        break;
                    }
                    (at, read) = (at + 1, read + 1);
                    if let Some((word, text)) = passage {
                        hits.push(json!({ "id": info.id, "name": info.meta.name, "word": word, "text": text }));
                    }
                }
            }
        }
        let missing: Vec<_> = dicts.iter().filter(|d| d.1.texts().is_none()).map(|d| &d.0.id).collect();
        Ok(json!({ "hits": hits, "next": next, "missing": missing }))
    }
}

/// Reads articles and finds the place where the words stand, for each its headword and that. Nothing where quoted words
/// are not side by side.
fn passages(live: &Live, numbers: &[u32], query: &Query) -> Result<Vec<Option<(String, Vec<String>)>>> {
    let dict = live.dict()?;
    let mut all = Vec::with_capacity(numbers.len());
    live.words().these(numbers, |i, e| all.push((e.loc, i, e.word.to_string())))?;
    // In the order of the file, so that each packed part of it is unpacked once.
    all.sort_unstable();
    // What is packed as a whole can only be read in turn.
    let hands = if dict.packed().is_some() { 1 } else { cores() };
    let (rest, seen) = (Mutex::new(&all[..]), Mutex::new(vec![None; numbers.len()]));
    together(hands, || loop {
        let mut left = rest.lock().unwrap();
        let Some(first) = left.first() else { break };
        // Neighbours go to the same thread.
        let (mine, others) = left.split_at(left.iter().take(16).take_while(|e| e.0 .0 - first.0 .0 <= 64 << 10).count());
        *left = others;
        drop(left);
        for (loc, i, word) in mine {
            let Ok(Article::Html(html)) = dict.article(word, *loc) else { continue };
            if let Some(text) = query.snippet(&text::plain(&html)) {
                seen.lock().unwrap()[*i] = Some((word.clone(), text));
            }
        }
    });
    Ok(seen.into_inner().unwrap())
}
