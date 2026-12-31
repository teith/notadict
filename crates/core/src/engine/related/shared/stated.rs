//! What dictionaries of one language state of where words come from: a file for each, made of its articles once. Everything else of the
//! webs is made of files that are there already. See [`origins`].

use super::*;
use crate::related::{origins::{Stated, Told}, sections, signs::{self, Roots}};

/// The ends of the names of such files. Where words may have signs of Chinese they hold these too, so a dictionary that was read before anybody
/// looked for them is read once more.
const KINDS: [&str; 2] = ["signs", "from"];
/// So many articles are read in one step.
const SOME: usize = 40_000;

/// A dictionary that is being read.
pub(super) struct Book {
    /// Where its articles are, and a number of a word of each.
    places: Vec<((u64, u64), u32)>,
    at: usize,
    readers: Vec<Reader>,
    /// Headwords whose articles have signs of Chinese near them, where that says something.
    signs: Vec<signs::Near>,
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
        states(d) && self.store.get(&file_of(d)).is_none()
    }
    /// One that states nothing is not asked again.
    pub(super) fn leave_unread(&self, d: &Of) -> Result<()> {
        self.store.put(&file_of(d), &origins::Marks::default().write())
    }
    pub(super) fn begin_book(&self, d: &Of) -> Result<Book> {
        let mut places = Vec::new();
        d.live.words().places(|n, loc| if d.has(n) { places.push((loc, n)) })?;
        places.sort_unstable();
        places.dedup_by_key(|x| x.0);
        Ok(Book { places, at: 0, readers: vec![], signs: vec![] })
    }
    /// Reads on, and makes the file in the end. Answers whether there is more to read.
    pub(super) fn read_book(&self, d: &Of, b: &mut Book, threads: usize) -> Result<bool> {
        let (words, dict) = (d.live.words(), d.live.dict()?);
        let (all, some) = (b.places.len(), b.at..(b.at + SOME).min(b.places.len()));
        let left = Mutex::new(std::mem::take(&mut b.readers));
        let places = &b.places[some.clone()];
        let long = origins::long(all - some.start, lock(&left).iter().map(Reader::items).sum());
        // One that translates tells nothing in its words, but it may have the signs.
        let (signed, own) = (signs::speaks(&d.from), d.from == d.to);
        let read = share(threads, places.len(), 32, || (lock(&left).pop().unwrap_or_default(), vec![]), |(r, near), i| {
            let (loc, n) = places[i];
            let Ok(Some(e)) = words.get(n) else { return };
            let Some(word) = headword(&d.from, &e.word, &e.fold) else { return };
            if let Ok(Article::Html(html)) = dict.article(&e.word, loc) {
                let html = if d.level > 0 { sections::only(&html, d.level, &d.from) } else { html };
                let (head, text) = (net::plain(&word), crate::text::plain(&html));
                near.extend(signed.then(|| signs::Near::new(&word, &head, &e.word, &text)).flatten());
                if own {
                    r.read((some.start + i) as u32, long, &head, &text);
                }
            }
        });
        for (r, near) in read {
            b.readers.push(r);
            b.signs.extend(near);
        }
        b.readers.append(&mut lock(&left));
        b.at = some.end;
        if b.at < all {
            return Ok(true);
        }
        let texts = Texts::new(std::mem::take(&mut b.readers));
        let mut marks = origins::marks(&texts, threads);
        let signs = signs::marks(&std::mem::take(&mut b.signs));
        if !signs.all.is_empty() {
            done(&format!("{} words have signs of Chinese", signs.heads.len()));
            marks = marks.with(&signs);
        }
        let file = marks.write();
        done(&format!(
            "{} | {}: {all} articles, {} items; {} marks of {} words, chance {:.4}, best {:.3}, {} bytes",
            d.info.id, d.info.meta.name, texts.items(), marks.all.len(), marks.names.len(), marks.chance, marks.best, file.len()
        ));
        self.store.put(&file_of(d), &file)?;
        Ok(false)
    }
    pub(super) fn stated(&self, info: &Info) -> Option<Stated> {
        KINDS.iter().find_map(|kind| Stated::open(self.store.get(&Self::cache_name(info, kind))?).ok())
    }
    /// What the dictionaries of a language state, as far as they were read: `f` gets each of them.
    fn each_stated(&self, dicts: &[Of], lang: &str, f: impl FnMut(Stated)) {
        dicts.iter().filter(|d| d.from == lang && states(d)).filter_map(|d| self.stated(&d.info)).for_each(f);
    }
    /// All of it together.
    pub(super) fn told_by(&self, dicts: &[Of], lang: &str, t: &Tongue) -> Told {
        let mut told = Told::default();
        self.each_stated(dicts, lang, |s| told.add(t, &s, |head| of_web(lang, head)));
        told
    }
    /// Which signs of Chinese its words are made of, if it is a language of such words.
    pub(super) fn tell_signs(&self, dicts: &[Of], lang: &str, t: &mut Tongue, threads: usize) {
        if signs::speaks(lang) {
            let mut books = Vec::new();
            self.each_stated(dicts, lang, |s| {
                let mut told = Told::default();
                told.add(t, &s, |head| of_web(lang, head));
                books.push(told.signs());
            });
            t.roots = Roots::find(t, books, threads);
            done(&format!("{lang}: {} words have signs of Chinese", t.roots.len()));
        }
    }
}
/// A headword of such a file as the web of the language has it.
fn of_web(lang: &str, head: &str) -> Vec<u16> {
    net::letters(&net::headword(lang, head, head)).unwrap_or_default()
}
/// The file with what a dictionary states.
pub(super) fn file_of(d: &Of) -> String {
    Engine::cache_name(&d.info, KINDS[!signs::speaks(&d.from) as usize])
}
/// Dictionaries of one language state origins, and of some languages others too. Whole Wiktionaries do that for the language that explains
/// their words: for all others that gave no better lists.
fn states(d: &Of) -> bool {
    !d.from.is_empty() && (d.from == d.to && (d.only.is_none() || d.level > 0) || d.only.is_none() && signs::speaks(&d.from))
}
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
