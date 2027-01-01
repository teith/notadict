//! Fonts that lie next to dictionaries. On a computer the reader installs them, a phone has no
//! place for them. Articles ask for a font by its name, and for letters that the phone cannot draw
//! those from the folder are tried.

use super::*;
use crate::font::{self, Font};

const SAVED: &str = "fonts.json";
/// In one folder. Somebody may keep a whole collection there.
const MOST: usize = 32;
/// So many are tried for letters that no other font has.
const SPARE: usize = 8;

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub(super) struct Known {
    path: String,
    size: u64,
    /// None when a browser could not read it either.
    font: Option<Font>,
}

/// Where fonts of a dictionary may be, next to the folders of its other files.
pub(super) fn folder(dir: &str) -> String {
    format!("{dir}fonts/")
}

fn is_font(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, e)| ["ttf", "otf", "ttc"].iter().any(|k| e.eq_ignore_ascii_case(k)))
}

impl Engine {
    /// Files that are the same are not opened again.
    pub(super) fn meet_fonts(&self, files: &Files) {
        let dirs: HashSet<String> = self.slots.read().unwrap().iter().flat_map(|s| dirs_of(&s.info.path)).map(|d| d.to_lowercase()).collect();
        let mut found: Vec<_> = files.real().iter().filter(|(name, _)| is_font(name) && dirs.contains(&name[..name.rfind('/').map_or(0, |n| n + 1)])).map(|(_, f)| f.clone()).collect();
        found.sort();
        let mut count: HashMap<String, usize> = HashMap::new();
        found.retain(|f| {
            let n = count.entry(f.0.rsplit_once('/').map_or(String::new(), |p| p.0.into())).or_default();
            *n += 1;
            *n <= MOST
        });
        let old = self.fonts();
        let fonts: Vec<Known> = found
            .into_iter()
            .filter_map(|(path, size)| {
                let same = old.iter().find(|k| k.path == path && k.size == size).cloned();
                // One that could not be opened is tried again the next time.
                same.or_else(|| Some(Known { font: font::read(&*files.open(&path).ok()?).ok()?, path, size }))
            })
            .collect();
        if fonts != **old {
            let _ = self.store.put(SAVED, &serde_json::to_vec(&fonts).unwrap());
            *self.fonts.lock().unwrap() = Some(Arc::new(fonts));
        }
    }

    fn fonts(&self) -> Arc<Vec<Known>> {
        let recall = || self.store.get(SAVED).and_then(|s| serde_json::from_slice(&io::read_all(&*s).ok()?).ok()).unwrap_or_default();
        self.fonts.lock().unwrap().get_or_insert_with(|| Arc::new(recall())).clone()
    }

    /// The fonts of a dictionary as the first style of its page: one that the dictionary brings
    /// under the same name wins over them. The page loads only what it needs.
    pub(super) fn add_own_fonts(&self, live: &Live, articles: &mut [String]) {
        let Some(first) = articles.first_mut() else { return };
        let fonts = self.fonts();
        let mut mine = Vec::new();
        for known in fonts.iter() {
            let Some(font) = &known.font else { continue };
            // As `look_for` finds them.
            let name = live.dirs.iter().find_map(|d| known.path.get(..d.len()).filter(|p| p.to_lowercase() == d.to_lowercase()).map(|_| &known.path[d.len()..]));
            if let Some(name) = name.filter(|n| !n.contains('/')) {
                mine.push((name, font));
            }
        }
        if mine.is_empty() {
            return;
        }
        let (mut css, mut spare) = (String::from("<style>"), Vec::new());
        // Upright ones of common weight first.
        mine.sort_by_key(|(_, f)| (f.italic, f.weight.abs_diff(400)));
        for (i, (name, font)) in mine.iter().enumerate() {
            let url = formats::dsl::url_encode(name);
            let mut face = |family: &str, more: &str| css.push_str(&format!("@font-face{{font-family:\"{family}\";src:url({url}){more}}}"));
            let style = if font.italic { "italic" } else { "normal" };
            font.families.iter().for_each(|f| face(f, &format!(";font-weight:{};font-style:{style}", font.weight)));
            let other = |f: &&String| !font.families.iter().any(|n| n.to_lowercase() == f.to_lowercase());
            font.full.iter().filter(other).for_each(|f| face(f, ""));
            if i < SPARE {
                let family = format!("notadict-own-{i}");
                // Text in other fonts is there meanwhile.
                face(&family, ";font-display:swap");
                spare.push(family);
            }
        }
        css.push_str(&format!(":root{{--notadict-own:{}}}</style>", spare.join(",")));
        first.insert_str(0, &css);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    /// Files in memory, and how many fonts were opened.
    struct Shelf(Vec<(&'static str, Vec<u8>)>, AtomicUsize);
    impl Vfs for Shelf {
        fn list(&self, _: Look) -> Vec<(String, u64)> {
            self.0.iter().map(|f| (f.0.into(), f.1.len() as u64)).collect()
        }
        fn open(&self, path: &str) -> Result<Source> {
            self.1.fetch_add(is_font(path) as usize, SeqCst);
            Ok(Arc::new(self.0.iter().find(|f| f.0 == path).ok_or(Error::Io(std::io::ErrorKind::NotFound.into()))?.1.clone()))
        }
    }
    #[derive(Default)]
    struct Mem(Mutex<HashMap<String, Vec<u8>>>);
    impl Store for Mem {
        fn get(&self, name: &str) -> Option<Source> {
            Some(Arc::new(self.0.lock().unwrap().get(name)?.clone()))
        }
        fn put(&self, name: &str, data: &[u8]) -> Result<()> {
            self.0.lock().unwrap().insert(name.into(), data.into());
            Ok(())
        }
        fn remove(&self, name: &str) {
            self.0.lock().unwrap().remove(name);
        }
    }

    #[test]
    fn fonts_next_to_a_dictionary_are_in_its_pages() {
        let font = |name: &str, weight| font::testing::made(&[(1, name), (4, name)], weight, false);
        let dsl = |name: &str| format!("#NAME \"{name}\"\n#INDEX_LANGUAGE \"English\"\n#CONTENTS_LANGUAGE \"English\"\n\ncat\n\t[m1]\u{e001}[/m]\n").into_bytes();
        let files = Shelf(
            vec![
                ("d/a.dsl", dsl("a")),
                ("d/My (1).TTF", font("My Font", 700)),
                ("d/Fonts/b.otf", font("Other", 400)),
                ("d/broken.ttf", b"this is not a font at all".to_vec()),
                ("e/b.dsl", dsl("b")),
                ("e/far/c.ttf", font("Far", 400)),
            ],
            AtomicUsize::new(0),
        );
        let (files, store) = (Arc::new(files), Arc::new(Mem::default()));
        let start = || {
            let e = Engine::new(files.clone(), store.clone());
            let ids: Vec<String> = e.call("refresh", &Value::Null).unwrap().as_array().unwrap().iter().map(|d| d["id"].as_str().unwrap().into()).collect();
            ids.iter().for_each(|id| _ = e.call("index", &json!({ "id": id })).unwrap());
            (e, ids)
        };
        let page = |e: &Engine, id: &str| String::from_utf8_lossy(&e.serve("http://x", &format!("/page/{id}/cat?")).unwrap().1).into_owned();
        let (e, ids) = start();
        let (a, b) = (page(&e, &ids[0]), page(&e, &ids[1]));
        let url = |name: &str| format!("http://x/file/{}/n/{name}", ids[0]);
        assert!(a.contains(&format!("@font-face{{font-family:\"My Font\";src:url({});font-weight:700;font-style:normal}}", url("My%20%281%29.TTF"))), "{a}");
        assert!(a.contains(":root{--notadict-own:notadict-own-0,notadict-own-1}") && !a.contains("broken"), "{a}");
        // The one of common weight is tried first.
        assert!(a.contains(&format!("\"notadict-own-0\";src:url({})", url("b.otf"))), "{a}");
        assert!(!b.contains("@font-face"), "{b}");
        for name in ["My%20%281%29.TTF", "b.otf"] {
            let (mime, data) = e.serve("http://x", &url(name)["http://x".len()..]).unwrap();
            assert!(mime.starts_with("font/") && data.starts_with(&[0, 1, 0, 0]));
        }
        // After another start the names are known.
        let opened = files.1.load(SeqCst);
        let (e, ids) = start();
        assert_eq!((page(&e, &ids[0]), files.1.load(SeqCst)), (a, opened));
    }
}
