//! Recordings of words without a dictionary: `hello.mp3` in a folder or in a ZIP
//! archive, which GoldenDict wants to be called `.zips`.

use super::{base_name, dsl::{escape, heads_html, is_sound, url_encode}, resource_key, zip, Article, Dictionary, Meta, Sink};
use crate::{bad, engine::{Look, Vfs}, Result, Source};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Formats whose recordings serve all other dictionaries.
pub const BANKS: [&str; 3] = ["LSA", "Sounds", "ZIP"];

/// Fewer recordings do not make a folder a dictionary.
const ENOUGH: usize = 10;

/// Words that a file stands for. Recordings come under names like
/// `pronunciation_en_hello.mp3` (Forvo), `En-us-hello.ogg` (Wiktionary) and
/// `LL-Q1860 (eng)-Speaker-hello.wav` (Lingua Libre).
fn words(path: &str) -> Vec<String> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let name = name.rsplit_once('.').map_or(name, |n| n.0).replace('_', " ");
    let whole = name.trim();
    let mut out = vec![whole.to_string()];
    let lang = |s: &str| matches!(s.len(), 2 | 3) && s.bytes().all(|b| b.is_ascii_alphabetic());
    let short = if let Some((code, word)) = whole.strip_prefix("pronunciation ").and_then(|r| r.split_once(' ')) {
        lang(code).then_some(word)
    } else if whole.starts_with("LL-Q") {
        whole.splitn(4, '-').nth(3)
    } else {
        match whole.split_once('-') {
            // En-hello, En-us-hello; but not "en-suite" or "re-do".
            Some((code, rest)) if lang(code) && code.starts_with(|c: char| c.is_ascii_uppercase()) => {
                Some(rest.split_once('-').filter(|r| r.0.len() == 2 && lang(r.0)).map_or(rest, |r| r.1))
            }
            _ => None,
        }
    };
    out.extend(short.map(|s| s.trim().to_string()));
    out.retain(|w| !w.is_empty());
    out
}

fn report(sink: &mut dyn Sink, path: &str, loc: (u64, u64)) {
    words(path).iter().for_each(|w| sink.word(w, loc));
    let key = resource_key(path);
    if let Some((_, name)) = key.rsplit_once('/') {
        sink.resource(name, loc);
    }
    sink.resource(&key, loc);
}

fn article(word: &str, path: &str) -> Article {
    let mut html = heads_html(&[word]);
    html.push_str(&format!("<a class=\"snd\" href=\"sound://{}\"></a> ", url_encode(path)));
    let name = path.rsplit('/').next().unwrap_or(path);
    let name = name.rsplit_once('.').map_or(name, |n| n.0);
    // It may say whose voice it is.
    if name != word {
        html.push_str("<span class=\"com\">");
        escape(&mut html, name);
        html.push_str("</span>");
    }
    Article::Html(html)
}

/// Folders with recordings, with `/` at the end, and the size of what they hold.
/// `mains` are the files of real dictionaries: what lies next to them is theirs.
pub fn folders<'a>(files: impl IntoIterator<Item = &'a (String, u64)>, mains: &[(String, u64)]) -> Vec<(String, u64)> {
    // Folders by the number of dictionaries: right in them, and with those deeper.
    let mut dicts: HashMap<&str, (usize, usize)> = HashMap::new();
    for (path, _) in mains {
        for (i, (n, _)) in path.rmatch_indices('/').enumerate() {
            let d = dicts.entry(&path[..n + 1]).or_default();
            d.0 += (i == 0) as usize;
            d.1 += 1;
        }
    }
    let own = |dir: &str| dir.ends_with(".files/") || dir == "res/" || dir.ends_with("/res/");
    // What is in one folder shares its fate, and there may be tens of thousands.
    let mut sounds: HashMap<&str, (usize, u64)> = HashMap::new();
    for (path, size) in files.into_iter().filter(|f| is_sound(&f.0)) {
        let d = sounds.entry(&path[..path.rfind('/').map_or(0, |n| n + 1)]).or_default();
        *d = (d.0 + 1, d.1 + size);
    }
    let mut out: BTreeMap<&str, (usize, u64)> = BTreeMap::new();
    for (path, (count, size)) in sounds {
        let mut top = None;
        for (n, _) in path.match_indices('/') {
            let dir = &path[..n + 1];
            let parent = dir[..n].rfind('/').map_or("", |p| &dir[..p + 1]);
            // Sounds of the only dictionary in the folder above are its own.
            if own(dir) || dicts.get(parent).is_some_and(|d| d.0 == 1) {
                top = None;
                break;
            }
            if top.is_none() && !dicts.contains_key(dir) {
                top = Some(dir);
            }
        }
        if let Some(dir) = top {
            let d = out.entry(dir).or_default();
            *d = (d.0 + count, d.1 + size);
        }
    }
    out.into_iter().filter(|d| d.1 .0 >= ENOUGH).map(|(dir, d)| (dir.to_string(), d.1)).collect()
}

/// Whose recordings lie loose, among dictionaries with these main files. The answer is in their order.
/// `x.dsl.files/` belongs to `x.dsl`, `res/` to StarDict beside it, and the rest of a folder to its only dictionary.
pub fn beside<'a>(files: impl IntoIterator<Item = &'a str>, mains: &[&str]) -> Vec<bool> {
    let mut out = vec![false; mains.len()];
    // Those that a folder is asked about: right in it, and by the name of their own one.
    let (mut here, mut own): (HashMap<String, Vec<usize>>, HashMap<String, usize>) = Default::default();
    for (i, main) in mains.iter().enumerate().filter(|m| !m.1.ends_with('/')) {
        let main = main.to_lowercase();
        here.entry(main[..main.rfind('/').map_or(0, |n| n + 1)].to_string()).or_default().push(i);
        own.insert(format!("{}.files/", super::unpacked(&main)), i);
    }
    // There may be tens of thousands in one folder.
    let mut seen = HashSet::new();
    for path in files.into_iter().filter(|f| is_sound(f)) {
        let dir = &path[..path.rfind('/').map_or(0, |n| n + 1)];
        if !seen.insert(dir) {
            continue;
        }
        let dir = dir.to_lowercase();
        let ends = dir.rmatch_indices('/').map(|(n, _)| n + 1).chain([0]);
        for end in ends {
            let above = &dir[..end];
            if let Some(&i) = own.get(above) {
                out[i] = true;
                break;
            }
            let Some(all) = here.get(above) else { continue };
            let res = dir[end..].starts_with("res/");
            all.iter().filter(|&&i| all.len() == 1 || res && mains[i].to_lowercase().ends_with(".ifo")).for_each(|&i| out[i] = true);
            break;
        }
    }
    out
}

pub struct Folder {
    meta: Meta,
    /// Paths inside the folder by what stands for them in the index.
    files: HashMap<u64, String>,
}

/// Unlike a number in the list it stays the same when files are added.
fn mark(path: &str) -> u64 {
    path.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

impl Folder {
    pub fn open(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let name = path.trim_end_matches('/').rsplit('/').next().unwrap_or(path);
        let files: HashMap<_, _> = vfs
            .list(Look::Known)
            .into_iter()
            .filter_map(|f| f.0.strip_prefix(path).filter(|p| is_sound(p)).map(|p| (mark(p), p.to_string())))
            .collect();
        if files.is_empty() {
            return bad("no sounds in the folder");
        }
        Ok(Folder { meta: Meta { name: name.into(), format: "Sounds".into(), ..Meta::default() }, files })
    }
}

/// The engine reads the files itself, as it does for things next to dictionaries.
impl Dictionary for Folder {
    fn meta(&self) -> &Meta {
        &self.meta
    }

    fn scan(&self, sink: &mut dyn Sink) -> Result<()> {
        self.files.iter().for_each(|(&id, path)| report(sink, path, (id, 0)));
        Ok(())
    }

    fn article(&self, word: &str, loc: (u64, u64)) -> Result<Article> {
        self.files.get(&loc.0).map_or_else(|| bad("no such sound"), |p| Ok(article(word, p)))
    }

    fn path_of(&self, loc: (u64, u64)) -> Option<&str> {
        self.files.get(&loc.0).map(String::as_str)
    }
}

pub struct Archive {
    src: Source,
    meta: Meta,
}

impl Archive {
    pub fn open(vfs: &dyn Vfs, path: &str) -> Result<Self> {
        let src = vfs.open(path)?;
        zip::directory(&*src)?;
        Ok(Archive { src, meta: Meta { name: base_name(path).into(), format: "ZIP".into(), ..Meta::default() } })
    }
}

impl Dictionary for Archive {
    fn meta(&self) -> &Meta {
        &self.meta
    }

    fn scan(&self, sink: &mut dyn Sink) -> Result<()> {
        let (mut sounds, mut dict) = (0, false);
        zip::list(&*self.src, |name, loc| {
            if is_sound(name) {
                sounds += 1;
                report(sink, name, loc);
            }
            dict |= super::is_main_file(name);
        })?;
        match (sounds, dict) {
            (0, true) => bad("a dictionary has to be taken out of the archive first"),
            (0, false) => bad("no sounds in the archive"),
            _ => Ok(()),
        }
    }

    fn article(&self, word: &str, loc: (u64, u64)) -> Result<Article> {
        Ok(article(word, &zip::name_at(&*self.src, loc.0)?))
    }

    fn resource_at(&self, loc: (u64, u64)) -> Result<Vec<u8>> {
        zip::unpack(&*self.src, loc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        let last = |s: &str| words(s).pop().unwrap();
        assert_eq!(last("a/b/ice_cream.mp3"), "ice cream");
        assert_eq!(last("pronunciation_en_hello.mp3"), "hello");
        assert_eq!(last("En-us-hello.ogg"), "hello");
        assert_eq!(last("De-Haus.ogg"), "Haus");
        assert_eq!(words("en-suite.ogg"), ["en-suite"]);
        assert_eq!(last("LL-Q1860 (eng)-Some One-well-known.wav"), "well-known");
    }

    #[test]
    fn whose_recordings() {
        let files = ["a/One/audio/x/1.mp3", "a/X.dsl.files/2.wav", "a/res/3.ogg", "a/4.mp3", "a/y.dsl.files/5.png", "b/res/6.wav"];
        let mains = ["a/one/one.mdx", "a/x.dsl.dz", "a/s.ifo", "a/y.dsl", "b/z.dsl", "c/", "one.dsl"];
        assert_eq!(beside(files, &mains), [true, true, true, false, true, false, false]);
    }

    #[test]
    fn which_folders() {
        let mut files: Vec<(String, u64)> = Vec::new();
        let mut add = |dir: &str, n: usize| (0..n).for_each(|i| files.push((format!("{dir}{i}.mp3"), 1)));
        add("d/Forvo/a/", 6);
        add("d/Forvo/b/", 6);
        add("d/one/audio/", 20);
        add("d/x.dsl.files/", 20);
        add("d/star/res/", 20);
        add("d/few/", 9);
        add("", 20);
        add("d/", 20);
        let mains: Vec<_> = ["d/x.dsl", "d/y.dsl", "d/one/one.mdx", "d/star/s.ifo"].iter().map(|p| (p.to_string(), 1)).collect();
        assert_eq!(folders(&files, &mains), [("d/Forvo/".to_string(), 12)]);
        // Nothing but recordings.
        assert_eq!(folders(&vec![files[0].clone(); 12], &[]), [("d/".to_string(), 12)]);
    }
}
