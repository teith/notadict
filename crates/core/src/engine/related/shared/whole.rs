//! Dictionaries that have words of all languages, each under its name: whole Wiktionaries. The headings of their articles are read once, and
//! a file beside the others of the dictionary keeps of which languages each entry is. See [`sections`].

use super::*;
use super::steps::{claim, Notes};
use crate::{common, io::Source, related::sections};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// How the name of such a file ends. An empty one says that the dictionary is none of these.
const KIND: &str = "langs";
const MAGIC: &[u8; 8] = b"DICTLNG1";
/// One with fewer headwords is not looked at. So many articles tell whether it is a dictionary like that, by so much of their texts of which
/// language these are, and so many are read in one step.
const LARGE: u32 = 20_000;
const LOOKED: u32 = 200;
const BEGINS: usize = 2000;
const SOME: usize = 40_000;
/// A language has so many words in it to get a web, or so many where other dictionaries are of that language too.
const ENOUGH: [usize; 2] = [1000, 100];

#[derive(Serialize, Deserialize)]
struct Head {
    /// The level of the headings that name languages, and the language that it explains them in.
    level: u8,
    to: String,
    langs: Vec<String>,
    /// Which of them an entry may be of, and in how many entries it is so.
    sets: Vec<(Vec<u16>, u32)>,
    /// How many entries have nothing but a link to another one: other spellings, and forms in some.
    links: u32,
}
/// An entry that only leads to another one, and that.
type Link = (u32, u32);
/// What a file of this kind tells.
pub(super) struct Whole {
    head: Head,
    file: Source,
    /// Where the numbers of the sets begin, two bytes for each entry. The links come after these.
    from: u64,
    /// How many entries each language has.
    sizes: Vec<usize>,
}
impl Whole {
    fn open(file: Source) -> Option<Whole> {
        let mut begin = [0; 12];
        file.read_at(0, &mut begin).ok()?;
        let len = u32::from_le_bytes(begin[8..].try_into().ok()?) as u64;
        if begin[..8] != MAGIC[..] || 12 + len > file.len() {
            return None;
        }
        let mut head = vec![0; len as usize];
        file.read_at(12, &mut head).ok()?;
        let head: Head = serde_json::from_slice(&head).ok()?;
        let mut sizes = vec![0; head.langs.len()];
        head.sets.iter().for_each(|(of, n)| of.iter().for_each(|l| sizes[*l as usize] += *n as usize));
        Some(Whole { head, file, from: 12 + len, sizes })
    }
    fn set(&self, number: [u8; 2]) -> &[u16] {
        self.head.sets.get(u16::from_le_bytes(number) as usize).map_or(&[], |s| &s.0[..])
    }
    /// The languages of an entry.
    pub(super) fn of(&self, entry: u32) -> impl Iterator<Item = &str> {
        let mut number = [255; 2];
        let _ = self.file.read_at(self.from + 2 * entry as u64, &mut number);
        self.set(number).iter().map(|l| &self.head.langs[*l as usize][..])
    }
    pub(super) fn has(&self, entry: u32, lang: &str) -> bool {
        self.of(entry).any(|l| l == lang)
    }
    fn link(&self, i: u32) -> Option<Link> {
        let entries: u64 = self.head.sets.iter().map(|s| s.1 as u64).sum();
        let mut two = [0; 8];
        self.file.read_at(self.from + 2 * entries + 8 * i as u64, &mut two).ok()?;
        let [from, to] = [0, 4].map(|at| u32::from_le_bytes(two[at..at + 4].try_into().unwrap()));
        Some((from, to))
    }
    /// The entry that another one only leads to.
    fn leads(&self, entry: u32) -> Option<u32> {
        let (mut from, mut to) = (0, self.head.links);
        while from < to {
            let mid = from + (to - from) / 2;
            let link = self.link(mid)?;
            match link.0.cmp(&entry) {
                std::cmp::Ordering::Equal => return Some(link.1),
                std::cmp::Ordering::Less => from = mid + 1,
                std::cmp::Ordering::Greater => to = mid,
            }
        }
        None
    }
    fn links(&self) -> Vec<Link> {
        let entries: u64 = self.head.sets.iter().map(|s| s.1 as u64).sum();
        let mut all = vec![0; 8 * self.head.links as usize];
        if self.file.read_at(self.from + 2 * entries, &mut all).is_err() {
            return vec![];
        }
        all.chunks_exact(8).map(|two| (u32::from_le_bytes(two[..4].try_into().unwrap()), u32::from_le_bytes(two[4..].try_into().unwrap()))).collect()
    }
    /// How many entries a language has.
    pub(super) fn size(&self, lang: &str) -> usize {
        self.head.langs.iter().position(|l| l == lang).map_or(0, |i| self.sizes[i])
    }
}
/// A dictionary whose headings are being read.
pub(super) struct Pages {
    level: u8,
    to: String,
    /// Where its articles are, and the entries that each belongs to.
    places: Vec<((u64, u64), u32)>,
    at: usize,
    sets: Vec<(Vec<&'static str>, u32)>,
    /// The set of each entry.
    of: Vec<u16>,
    /// Entries that lead to a word and tell nothing else, by the key of that word.
    links: Vec<(u64, u32)>,
}
impl Pages {
    pub(super) fn part(&self) -> f64 {
        self.at as f64 / self.places.len().max(1) as f64
    }
}

pub(super) fn file_of(d: &Of) -> String {
    Engine::cache_name(&d.info, KIND)
}

impl Engine {
    pub(super) fn whole_of(&self, info: &Info) -> Option<Arc<Whole>> {
        self.related.web.whole.get(&Self::cache_name(info, KIND), |name| self.store.get(name).and_then(Whole::open))
    }
    /// Whether nobody has looked yet if it is a dictionary of all languages.
    pub(super) fn is_unseen(&self, d: &Of) -> bool {
        d.only.is_none() && d.live.words().count >= LARGE && self.store.get(&file_of(d)).is_none()
    }
    /// It is an ordinary one, or cannot be read.
    pub(super) fn is_ordinary(&self, d: &Of) -> Result<()> {
        self.store.put(&file_of(d), &[])
    }
    /// Begins to read a dictionary of all languages. Nothing if it is an ordinary one.
    pub(super) fn begin_pages(&self, d: &Of) -> Result<Option<Pages>> {
        let (words, dict) = (d.live.words(), d.live.dict()?);
        let n = LOOKED.min(words.count);
        let some: Vec<String> = (0..n).filter_map(|k| words.get((k as u64 * words.count as u64 / n as u64) as u32).ok()?).filter_map(|e| match dict.article(&e.word, e.loc) {
            Ok(Article::Html(html)) => Some(html),
            _ => None,
        }).collect();
        let headings: Vec<Vec<_>> = some.iter().map(|html| sections::headings(html).iter().map(|h| (h.level, h.language())).collect()).collect();
        let Some(level) = sections::level(&headings) else { return Ok(None) };
        let texts: Vec<String> = some.iter().map(|html| crate::text::plain(html).chars().take(BEGINS).collect()).collect();
        let to = common::of_texts(&texts.iter().map(|t| &t[..]).collect::<Vec<_>>()).map_or_else(|| d.to.clone(), String::from);
        let mut places = Vec::new();
        words.places(|n, loc| places.push((loc, n)))?;
        places.sort_unstable();
        Ok(Some(Pages { level, to, places, at: 0, sets: vec![(vec![], 0)], of: vec![0; words.count as usize], links: vec![] }))
    }
    /// Reads on, and makes the file in the end. Answers whether there is more to read.
    pub(super) fn read_pages(&self, d: &Of, p: &mut Pages, threads: usize) -> Result<bool> {
        let (words, dict) = (d.live.words(), d.live.dict()?);
        // An article is not cut in two.
        let mut end = (p.at + SOME).min(p.places.len());
        end += p.places[end..].iter().take_while(|x| x.0 == p.places[end - 1].0).count();
        let articles: Vec<&[((u64, u64), u32)]> = p.places[p.at..end].chunk_by(|a, b| a.0 == b.0).collect();
        let found = gather(share(threads, articles.len(), 32, Vec::new, |out, i| {
            let (loc, n) = articles[i][0];
            let Ok(Some(e)) = words.get(n) else { return };
            if let Ok(Article::Html(html)) = dict.article(&e.word, loc) {
                let mut of = sections::languages(&html, p.level);
                of.sort_unstable();
                let link = if of.is_empty() { sections::leads_to(&html).map(|w| text(Space::Said, &crate::fold(&w))) } else { None };
                out.push((i, of, link));
            }
        }));
        for (i, of, link) in found {
            let set = p.sets.iter().position(|s| s.0 == of).unwrap_or_else(|| {
                p.sets.push((of, 0));
                p.sets.len() - 1
            });
            // What is of more languages than anybody can count is of none.
            let set = if set < u16::MAX as usize { set } else { 0 };
            p.sets[set].1 += articles[i].len() as u32;
            for x in articles[i] {
                p.of[x.1 as usize] = set as u16;
            }
            p.links.extend(link.into_iter().flat_map(|w| articles[i].iter().map(move |x| (w, x.1))));
        }
        p.at = end;
        if p.at < p.places.len() {
            return Ok(true);
        }
        // Other spellings and forms are of the languages of their word.
        let mut links = std::mem::take(&mut p.links);
        links.sort_unstable();
        let mut there: Vec<Link> = Vec::new();
        words.walk(0, |n, e| {
            let w = text(Space::Said, e.fold);
            there.extend(links[links.partition_point(|l| l.0 < w)..].iter().take_while(|l| l.0 == w).map(|l| (l.1, n)));
            true
        })?;
        there.retain(|(n, word)| p.of[*word as usize] != 0 && n != word);
        there.sort_unstable();
        there.dedup_by_key(|l| l.0);
        for (n, word) in &there {
            let (from, to) = (p.of[*n as usize] as usize, p.of[*word as usize]);
            p.of[*n as usize] = to;
            p.sets[from].1 -= 1;
            p.sets[to as usize].1 += 1;
        }
        let langs: Vec<&str> = p.sets.iter().flat_map(|s| s.0.iter().copied()).collect::<BTreeSet<_>>().into_iter().collect();
        let number = |l: &&str| langs.binary_search(l).unwrap() as u16;
        let head = Head { level: p.level, to: p.to.clone(), langs: langs.iter().map(|l| l.to_string()).collect(), sets: p.sets.iter().map(|(of, n)| (of.iter().map(number).collect(), *n)).collect(), links: there.len() as u32 };
        let text = serde_json::to_vec(&head).unwrap();
        let mut file = [&MAGIC[..], &(text.len() as u32).to_le_bytes(), &text].concat();
        p.of.iter().for_each(|x| file.extend(x.to_le_bytes()));
        there.iter().flat_map(|l| [l.0, l.1]).for_each(|x| file.extend(x.to_le_bytes()));
        done(&format!("  all languages: {} | {} entries, explained in {:?}, {} languages, {} sets, {} entries of none, {} that lead to others", d.info.meta.name, p.of.len(), p.to, langs.len(), p.sets.len(), p.sets[0].1, there.len()));
        self.store.put(&file_of(d), &file)?;
        self.related.web.whole.clear();
        Ok(false)
    }
    /// All at once, for trials.
    pub(super) fn look_for_languages(&self, dicts: &[Of], threads: usize) {
        for d in dicts.iter().filter(|d| self.is_unseen(d)) {
            let Ok(Some(mut p)) = self.begin_pages(d) else {
                let _ = self.is_ordinary(d);
                continue;
            };
            while self.read_pages(d, &mut p, threads).unwrap_or(false) {}
        }
    }
    /// Such dictionaries become as many as they have languages, for each of these with a part of the keys of its words.
    pub(super) fn by_sections(&self, dicts: &mut Vec<Of>, part: u64) -> Vec<(String, Vec<u64>)> {
        let others: BTreeSet<String> = dicts.iter().map(|d| d.from.clone()).collect();
        let (mut out, mut more) = (Vec::with_capacity(dicts.len()), Vec::new());
        for d in dicts.drain(..) {
            let Some(whole) = self.store.get(&file_of(&d)).and_then(Whole::open) else {
                out.push(d);
                continue;
            };
            let to = if d.to.is_empty() { &whole.head.to } else { &d.to };
            let sizes = &whole.sizes;
            let enough = |l: &usize| {
                let lang = &whole.head.langs[*l];
                sizes[*l] >= ENOUGH[(others.contains(lang) || lang == to) as usize]
            };
            let langs: Vec<usize> = (0..sizes.len()).filter(enough).collect();
            let n = d.live.words().count as usize;
            let mut numbers = vec![0; 2 * n];
            if whole.file.read_at(whole.from, &mut numbers).is_err() {
                out.push(d);
                continue;
            }
            let of = |entry: usize| whole.set([numbers[2 * entry], numbers[2 * entry + 1]]);
            let links = Arc::new(whole.links());
            let mut masks = vec![vec![0u64; n.div_ceil(64)]; langs.len()];
            for entry in 0..n {
                of(entry).iter().filter_map(|l| langs.binary_search(&(*l as usize)).ok()).for_each(|i| masks[i][entry / 64] |= 1 << (entry % 64));
            }
            let mut keys = vec![Vec::new(); langs.len()];
            let _ = d.live.words().walk(0, |entry, e| {
                if let Some(k) = tongues::key(e.fold).filter(|k| k % part == 0) {
                    of(entry as usize).iter().filter_map(|l| langs.binary_search(&(*l as usize)).ok()).for_each(|i| keys[i].push(k));
                }
                true
            });
            done(&format!("  apart: {} | {}", d.info.meta.name, langs.iter().map(|l| format!("{} {}", whole.head.langs[*l], sizes[*l])).collect::<Vec<_>>().join(", ")));
            for ((l, mask), keys) in langs.into_iter().zip(masks).zip(keys) {
                let lang = &whole.head.langs[l];
                out.push(Of { level: whole.head.level, links: links.clone(), ..d.part(lang, to, Some(Arc::new(mask))) });
                more.push((lang.clone(), once(keys)));
            }
        }
        *dicts = out;
        more
    }

    /// What such a dictionary has for a word. Nothing if it is an ordinary one.
    fn page_of(&self, a: &Asked) -> Option<Page> {
        let (info, live) = self.live(&a.id).ok()?;
        let whole = self.whole_of(&info)?;
        let mut entries = a.keys.iter().find_map(|k| live.words().some(k, SAME).ok().filter(|e| !e.is_empty()))?;
        let mut langs: Vec<(String, bool)> = Vec::new();
        for (n, e) in &entries {
            let same = a.shown.as_ref() == Some(&e.word);
            for lang in whole.of(*n) {
                match langs.iter_mut().find(|l| l.0 == lang) {
                    Some(l) => l.1 |= same,
                    None => langs.push((lang.into(), same)),
                }
            }
        }
        // A form that only leads to its word has what that has.
        let to: Vec<u32> = entries.iter().filter_map(|(n, _)| whole.leads(*n)).collect();
        let mut about = None;
        if to.len() == entries.len() {
            entries = to.into_iter().filter_map(|n| Some((n, live.words().get(n).ok()??))).collect();
            about = entries.first().map(|(_, e)| e.fold.clone());
        }
        Some(Page { whole, live, langs, about, entries: entries.into_iter().map(|(n, e)| (n, e.word, e.loc)).collect() })
    }
    /// What these dictionaries tell of the languages of the word that they have.
    pub(super) fn tongues_of<'n>(&self, notes: &'n Notes, all: &[Asked], among: &HashSet<String>) -> Told<'n> {
        let mut told = Told::default();
        for a in all {
            let (mut own, page) = (notes.of(&a.id), self.page_of(a));
            own.retain(|l| page.as_ref().is_none_or(|p| p.langs.iter().any(|x| x.0 == *l)));
            for l in &own {
                let same = page.as_ref().is_some_and(|p| p.langs.iter().any(|x| x.0 == *l && x.1)) as usize;
                match told.langs.iter_mut().find(|x| x.0 == *l) {
                    Some(x) => x.1 = [x.1[0] + 1, x.1[1] + same, x.1[2]],
                    None => told.langs.push((l, [1, same, notes.among(l, among)])),
                }
            }
            told.of.push((own, page));
        }
        told.langs.sort_by(|a, b| claim(b.0, b.1[0] as f32, b.1[2]).total_cmp(&claim(a.0, a.1[0] as f32, a.1[2])).then(b.1[1].cmp(&a.1[1])).then(a.0.cmp(b.0)));
        told
    }
}
/// What a dictionary of all languages has for a word.
pub(super) struct Page {
    whole: Arc<Whole>,
    live: Arc<Live>,
    /// Its languages, and whether it is written there as it was asked for: "gift", and not "Gift".
    langs: Vec<(String, bool)>,
    /// The folded word that it only leads to.
    pub about: Option<String>,
    entries: Vec<(u32, String, (u64, u64))>,
}
impl Page {
    /// Whether it is written as it was asked for as a word of this language.
    pub(super) fn writes(&self, lang: &str) -> bool {
        self.langs.iter().any(|l| l.0 == lang && l.1)
    }
    /// The language that explains the words.
    pub(super) fn to(&self) -> &str {
        &self.whole.head.to
    }
    /// Leaves of the lists of an article what is of one of its languages: words that the dictionary has are of those that it says, and all
    /// others stand in that part of the article.
    pub(super) fn only(&self, groups: &mut Vec<Group>, lang: &str) {
        let of = |n: u32| self.whole.has(n, lang);
        let html = |(_, word, loc): &(u32, String, (u64, u64))| match self.live.dict().ok()?.article(word, *loc) {
            Ok(Article::Html(html)) => Some(sections::only(&html, self.whole.head.level, lang)),
            _ => None,
        };
        let own: String = self.entries.iter().filter(|e| of(e.0)).filter_map(html).map(|html| fold(&crate::text::plain(&html)) + "\n").collect();
        let keep = |kind: &str, word: &String| {
            let key = fold(word);
            match self.live.words().some(&key, SAME) {
                Ok(found) if !found.is_empty() => found.iter().any(|e| of(e.0)) || kind == "link" && found.iter().any(|e| self.whole.has(e.0, self.to())) && own.contains(&key),
                _ => own.contains(&key),
            }
        };
        for g in groups.iter_mut() {
            g.parts.iter_mut().for_each(|p| p.1.retain(|w| keep(g.kind, w)));
            g.parts.retain(|p| !p.1.is_empty());
        }
        groups.retain(|g| !g.parts.is_empty());
    }
}
/// Of which languages a word is.
#[derive(Default)]
pub(super) struct Told<'n> {
    /// For each dictionary the languages with a web that it has the word in, and what it has for it if it is one of all languages.
    pub of: Vec<(Vec<&'n str>, Option<Page>)>,
    /// All of them, those first that have the best claim to it: how many dictionaries these are, how many of all languages write the word in the same
    /// way there, and how many dictionaries of the language the reader searches in.
    pub langs: Vec<(&'n str, [usize; 3])>,
}

/// Those that are open, by the names of their files.
#[derive(Default)]
pub(super) struct Open(Mutex<HashMap<String, Arc<OnceLock<Option<Arc<Whole>>>>>>);
impl Open {
    pub(super) fn get(&self, name: &str, open: impl FnOnce(&str) -> Option<Whole>) -> Option<Arc<Whole>> {
        let one = self.0.lock().unwrap_or_else(|e| e.into_inner()).entry(name.into()).or_default().clone();
        one.get_or_init(|| open(name).map(Arc::new)).clone()
    }
    pub(super) fn clear(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}
