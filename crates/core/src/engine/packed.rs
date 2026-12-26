//! Dictionaries that are packed as a whole: Babylon files, and others in a plain gzip. Without a note of the places
//! where unpacking can start, an article waits until everything before it is unpacked.

use super::*;

/// The kind of our own file with these places.
const PLACES: &str = "gzip";

/// The files of a dictionary with what is known about them.
struct Remembered<'a> {
    files: &'a Files,
    live: &'a Live,
}
impl Vfs for Remembered<'_> {
    fn list(&self, how: Look) -> Vec<(String, u64)> {
        self.files.list(how)
    }
    fn open(&self, path: &str) -> Result<Source> {
        let file = self.files.open(path)?;
        let end = path.to_lowercase();
        let places = [".dz", ".gz", ".bgl"].iter().any(|e| end.ends_with(e)).then(|| self.live.places()).flatten();
        Ok(match places {
            Some(places) => Arc::new(io::Known { file, places }),
            None => file,
        })
    }
    fn later(&self, path: &str) -> Result<Source> {
        self.files.later(path)
    }
}

impl Live {
    pub(super) fn open(&self, files: &Files) -> Result<Box<dyn Dictionary>> {
        let dict = formats::open(&Remembered { files, live: self }, &self.path)?;
        // Some formats go through all of it to learn how long it is.
        if dict.packed().is_some_and(io::Gzip::is_unpacked) {
            self.keep_places(&*dict);
        }
        Ok(dict)
    }

    fn places(&self) -> Option<Source> {
        self.store.get(&format!("{}{PLACES}", self.own))
    }

    fn recall_places(&self, dict: &dyn Dictionary) {
        if let Some((gzip, file)) = dict.packed().and_then(|gzip| Some((gzip, self.places()?))) {
            gzip.recall(file);
        }
    }

    /// For the next time, and from now on they need not be in the memory.
    fn keep_places(&self, dict: &dyn Dictionary) {
        let Some(places) = dict.packed().and_then(io::Gzip::places) else { return };
        if self.store.put(&format!("{}{PLACES}", self.own), &places).is_ok() {
            self.recall_places(dict);
        }
    }

    /// The dictionary has been opened by somebody else, or even gone through for its index.
    pub(super) fn opened(&self, dict: &dyn Dictionary) {
        if dict.packed().is_some_and(io::Gzip::is_unpacked) {
            self.keep_places(dict);
        } else {
            self.recall_places(dict);
        }
    }
}

impl Engine {
    /// Makes the notes that an older version did not have. For that it goes through whole dictionaries, though only once.
    pub(super) fn find_places(&self) {
        for (_, live) in self.active() {
            let used = live.dict.get();
            // Which others are packed as a whole nobody knows before they are opened, and those are rare.
            let packed = used.map_or(live.path.to_lowercase().ends_with(".bgl"), |d| d.packed().is_some());
            if !packed || live.places().is_some() {
                continue;
            }
            // Opened once more, for otherwise a reader would have to wait for this.
            let files = self.files.read().unwrap().clone();
            let Ok(dict) = formats::open(&*files, &live.path) else { continue };
            live.keep_places(&*dict);
            if let Some(used) = used {
                live.recall_places(&**used);
            }
        }
    }

    /// The dictionary is no longer used.
    pub(super) fn drop_places(&self, id: &str) {
        if let Some(slot) = self.slots.read().unwrap().iter().find(|x| x.info.id == id) {
            self.store.remove(&Self::cache_name(&slot.info, PLACES));
        }
    }
}
