//! Search in the text of articles: building the index bit by bit, and asking it.

use super::*;
use crate::fulltext::{Part, PartBuilder, Query};

/// Bytes of articles read in one call, so that others get their turn.
const STEP: usize = 3 << 20;

/// An index that is being built.
pub(super) struct Job {
    id: String,
    /// Places of articles with the first entry that leads there, in the order of the file.
    docs: Vec<((u64, u64), u32)>,
    at: usize,
    part: PartBuilder,
    parts: usize,
    size: usize,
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
            *job = Some(Job { id: id.into(), docs, at: 0, part: Default::default(), parts: 0, size: 0 });
        }
        let j = job.as_mut().unwrap();
        let mut read = 0;
        while j.at < j.docs.len() && read < STEP && !j.part.full() {
            let (loc, n) = j.docs[j.at];
            j.at += 1;
            // One damaged article should not leave the others unfound.
            let Some(e) = live.words().get(n)? else { continue };
            if let Ok(Article::Html(html)) = live.dict()?.article(&e.word, loc) {
                read += html.len() + 200;
                j.part.add(n, &text::plain(&html));
            }
        }
        let end = j.at == j.docs.len();
        if (end || j.part.full()) && !j.part.is_empty() {
            let (words, lists) = std::mem::take(&mut j.part).build();
            j.size += words.len() + lists.len();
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
        let (first, mut skip) = (from[0].as_u64().unwrap_or(0) as usize, from[1].as_u64().unwrap_or(0) as usize);
        let mut hits = Vec::new();
        let mut next = Value::Null;
        // Quoted words may be scattered in most articles: reading has to stop somewhere.
        let mut left = 2000;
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
            for (k, n) in found.into_iter().enumerate().skip(std::mem::take(&mut skip)) {
                if hits.len() == limit || left == 0 {
                    next = json!([i, k]);
                    break 'all;
                }
                left -= 1;
                let Some(e) = live.words().get(n)? else { continue };
                let Ok(Article::Html(html)) = live.dict()?.article(&e.word, e.loc) else { continue };
                if let Some(s) = query.snippet(&text::plain(&html)) {
                    hits.push(json!({ "id": info.id, "name": info.meta.name, "word": e.word, "text": s }));
                }
            }
        }
        let missing: Vec<_> = dicts.iter().filter(|d| d.1.texts().is_none()).map(|d| &d.0.id).collect();
        Ok(json!({ "hits": hits, "next": next, "missing": missing }))
    }
}
