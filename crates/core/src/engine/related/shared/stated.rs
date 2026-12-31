//! What dictionaries of one language state of where words come from: a file for each, made of its articles once. Everything else of the
//! webs is made of files that are there already. See [`origins`].

use super::*;
use crate::related::origins::{Stated, Told};

/// The end of the names of such files.
pub(in crate::engine) const KIND: &str = "from";
/// So many articles are read in one step.
const SOME: usize = 40_000;

/// A dictionary that is being read.
pub(super) struct Book {
    /// Where its articles are, and a number of a word of each.
    places: Vec<((u64, u64), u32)>,
    at: usize,
    readers: Vec<Reader>,
}
impl Book {
    /// How much of it is read.
    pub(super) fn part(&self) -> f64 {
        self.at as f64 / self.places.len().max(1) as f64
    }
}

impl Engine {
    /// Whether the articles of a dictionary could state origins and nobody has asked them yet.
    pub(super) fn is_unread(&self, d: &Of) -> bool {
        !d.from.is_empty() && d.from == d.to && d.only.is_none() && self.store.get(&Self::cache_name(&d.info, KIND)).is_none()
    }
    /// One that states nothing is not asked again.
    pub(super) fn leave_unread(&self, d: &Of) -> Result<()> {
        self.store.put(&Self::cache_name(&d.info, KIND), &origins::Marks::default().write())
    }
    pub(super) fn begin_book(&self, d: &Of) -> Result<Book> {
        let mut places = Vec::new();
        d.live.words().places(|n, loc| places.push((loc, n)))?;
        places.sort_unstable();
        places.dedup_by_key(|x| x.0);
        Ok(Book { places, at: 0, readers: vec![] })
    }
    /// Reads on, and makes the file in the end. Answers whether there is more to read.
    pub(super) fn read_book(&self, d: &Of, b: &mut Book, threads: usize) -> Result<bool> {
        let (words, dict) = (d.live.words(), d.live.dict()?);
        let (all, some) = (b.places.len(), b.at..(b.at + SOME).min(b.places.len()));
        let left = Mutex::new(std::mem::take(&mut b.readers));
        let places = &b.places[some.clone()];
        let long = origins::long(all - some.start, lock(&left).iter().map(Reader::items).sum());
        b.readers = share(threads, places.len(), 32, || lock(&left).pop().unwrap_or_default(), |r, i| {
            let (loc, n) = places[i];
            let Ok(Some(e)) = words.get(n) else { return };
            let Some(head) = net::letters(bare(&net::headword(&d.from, &e.word, &e.fold))) else { return };
            if let Ok(Article::Html(html)) = dict.article(&e.word, loc) {
                r.read((some.start + i) as u32, long, &net::plain(&head), &crate::text::plain(&html));
            }
        });
        b.readers.append(&mut lock(&left));
        b.at = some.end;
        if b.at < all {
            return Ok(true);
        }
        let texts = Texts::new(std::mem::take(&mut b.readers));
        let marks = origins::marks(&texts, threads);
        let file = marks.write();
        done(&format!(
            "{} | {}: {all} articles, {} items; {} marks of {} words, chance {:.4}, best {:.3}, {} bytes",
            d.info.id, d.info.meta.name, texts.items(), marks.all.len(), marks.names.len(), marks.chance, marks.best, file.len()
        ));
        self.store.put(&Self::cache_name(&d.info, KIND), &file)?;
        Ok(false)
    }
    pub(super) fn stated(&self, info: &Info) -> Option<Stated> {
        Stated::open(self.store.get(&Self::cache_name(info, KIND))?).ok()
    }
    /// All that dictionaries of a language state, as far as they were read.
    pub(super) fn told_by(&self, dicts: &[Of], lang: &str, t: &Tongue) -> Told {
        let mut told = Told::default();
        dicts.iter().filter(|d| d.from == lang && d.to == lang).filter_map(|d| self.stated(&d.info)).for_each(|s| told.add(t, &s));
        told
    }
}
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
