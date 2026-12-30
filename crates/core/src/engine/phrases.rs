//! The index of words inside phrases. It has a phrase once more for each of its words, so it was the largest file of
//! all, though most readers search no deeper than the second word. Now it goes only as deep as they do, and is packed.
//! Related words show every phrase with the word, however deep, so for those who use them it has everything.
//! Files of older versions are made over from what is there: no dictionary has to be read again.

use super::*;
use std::time::Instant;

impl Engine {
    /// Makes over the indexes that go deeper into phrases than the reader does, or not as deep. One after another, each
    /// in a file of its own that takes the place of the old one when it is complete: the app may be closed at any
    /// moment, and goes on here after the next start. Without room on the disk everything stays as it is.
    pub(super) fn fit(&self) {
        // Older ones were never made for less than everything in a browser, which has no thread for this either.
        if cfg!(target_family = "wasm") {
            return;
        }
        let _one = self.fitting.lock().unwrap_or_else(|e| e.into_inner());
        let ids: Vec<String> = self.slots.read().unwrap().iter().map(|s| s.info.id.clone()).collect();
        let mut changed = false;
        let all = self.has_related();
        for id in ids {
            let since = Instant::now();
            match self.fit_one(&id, all, &mut changed) {
                Ok(true) => {
                    // The reader comes first: the disk is theirs for at least as long.
                    std::thread::sleep(since.elapsed().min(std::time::Duration::from_secs(5)));
                }
                Ok(false) => {}
                Err(_) => break,
            }
        }
        if changed {
            self.save_outlines();
        }
    }

    /// Whether related words were prepared for any dictionary.
    fn has_related(&self) -> bool {
        self.store.names().iter().any(|name| name.ends_with(".kin"))
    }
    /// How deep the index of a dictionary goes that is made now.
    pub(super) fn deep_now(&self) -> u8 {
        if self.has_related() { DEEPEST as u8 } else { self.deep() }
    }

    /// The related words of a dictionary are ready, and all phrases belong to them.
    pub(super) fn fit_related(&self, info: &Info, live: &Live) {
        // Those that are prepared for nothing get theirs with the next `fit`.
        let short = live.inner().is_some_and(|i| i.deep.is_some_and(|d| (d as usize) < DEEPEST));
        if short && self.store.get(&Self::cache_name(info, "kin")).is_some() {
            // Without room on the disk there are only fewer phrases.
            let _ = self.fit_one(&info.id, true, &mut false);
        }
    }

    /// `all`: whatever the reader searches.
    fn fit_one(&self, id: &str, all: bool, changed: &mut bool) -> Result<bool> {
        // Nobody indexes it anew meanwhile.
        let _work = self.works.begin(id);
        let slot = self.slots.read().unwrap().iter().find(|s| s.info.id == id).cloned();
        let Some((info, live)) = slot.and_then(|s| Some((s.info, s.live?))) else { return Ok(false) };
        let (deep, old) = (if all { DEEPEST as u8 } else { self.deep() }, live.inner());
        if old.as_ref().is_some_and(|i| i.deep == Some(deep)) {
            return Ok(false);
        }
        if !std::mem::replace(changed, true) {
            self.drop_outlines_of(&["inner"]);
        }
        let name = Self::cache_name(&info, "inner");
        // Older files have everything.
        let enough = old.filter(|i| i.deep.is_none_or(|d| d > deep));
        let shorter = enough.is_some_and(|old| self.store.write(&name, &mut |out| old.pack(out, deep)).is_ok());
        if !shorter {
            let mut lists = Builders::new(self.store.clone(), LEAST, deep);
            live.words().walk(0, |_, e| {
                lists.phrase(e.fold, e.word);
                lists.make_room();
                true
            })?;
            self.store.write(&name, &mut |out| lists.inner.pack(out, deep))?;
        }
        let new = self.store.get(&name).and_then(|file| Index::open(file).ok()).map(Arc::new);
        *live.inner.lock().unwrap_or_else(|e| e.into_inner()) = Some(new);
        Ok(true)
    }
}
