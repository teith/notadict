//! What there is in the folders of the reader. Android needs a few milliseconds to tell about one
//! file, and next to dictionaries there may be thousands of pictures and sounds. So a folder is
//! looked into again only when the time of its last change is another one.

use serde::{Deserialize, Serialize};
use std::time::Instant;

/// Whoever knows the folders. In milliseconds are all times here.
pub trait System {
    /// The folders that the reader has chosen, their names and addresses.
    fn roots(&self) -> Result<Vec<(String, String)>, String>;
    /// When something was put into a folder or taken out of it, or 0 when that is not known.
    fn changed(&self, folder: &str) -> Result<i64, String>;
    fn look(&self, folder: &str) -> Result<Vec<Entry>, String>;
    /// Whether a folder is where nothing changes without such a time.
    fn is_exact(&self, folder: &str) -> bool;
}

/// A file or a folder in a folder.
pub struct Entry {
    pub name: String,
    pub address: String,
    /// None for a folder.
    pub size: Option<u64>,
    pub changed: i64,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct File {
    pub path: String,
    pub uri: String,
    pub size: u64,
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
struct Folder {
    path: String,
    uri: String,
    /// The time of its last change, or 0 when it has to be looked into again whatever that is.
    changed: i64,
    files: Vec<File>,
    folders: Vec<Folder>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
struct Root {
    #[serde(flatten)]
    folder: Folder,
    /// When everything in it was looked at, and how long that took.
    looked: i64,
    took: i64,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Folders {
    roots: Vec<Root>,
    /// All that version 0.7.3 knew.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    files: Vec<File>,
}

/// Where a document of Android lies as a file, by its address: `…/document/primary%3ADicts%2Fa.dsl`
/// is `/storage/emulated/0/Dicts/a.dsl`. None when it is not a file of the phone or of its card.
pub fn real_path(uri: &str) -> Option<String> {
    let (authority, rest) = uri.strip_prefix("content://")?.split_once('/')?;
    let id = decoded(rest.rsplit_once("document/")?.1)?;
    let (volume, path) = id.split_once(':')?;
    match (authority, volume) {
        ("com.android.externalstorage.documents", "primary") => Some(format!("/storage/emulated/0/{path}")),
        ("com.android.externalstorage.documents", "home") => Some(format!("/storage/emulated/0/Documents/{path}")),
        ("com.android.externalstorage.documents", card) => Some(format!("/storage/{card}/{path}")),
        ("com.android.providers.downloads.documents", "raw") => Some(path.into()),
        _ => None,
    }
}

/// `%D0%B0` is `а`.
fn decoded(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [b, tail @ ..] = rest {
        rest = tail;
        if *b != b'%' {
            out.push(*b);
            continue;
        }
        let code = std::str::from_utf8(tail.get(..2)?).ok()?;
        out.push(u8::from_str_radix(code, 16).ok()?);
        rest = &tail[2..];
    }
    String::from_utf8(out).ok()
}

/// A copy that has just begun changes the folder once, and the file goes on growing.
const SETTLED: i64 = 2 * 60 * 1000;
/// Even where times are exact, a file may be written anew in its place.
const WEEK: i64 = 7 * 24 * 60 * 60 * 1000;
/// Where they are not, a part of the time that is left between two looks. A computer that puts
/// files on a memory card does not write down that the folder has changed.
const PART: i64 = 1000;

impl Folders {
    pub fn files(self) -> Vec<File> {
        fn take(folder: Folder, all: &mut Vec<File>) {
            all.extend(folder.files);
            folder.folders.into_iter().for_each(|f| take(f, all));
        }
        let mut all = self.files;
        self.roots.into_iter().for_each(|r| take(r.folder, &mut all));
        all
    }

    /// What there is now. With `all` folders that seem to be the same are looked into too.
    pub fn look(&self, system: &dyn System, all: bool, now: i64) -> Result<Folders, String> {
        let root = |(path, uri): (String, String)| {
            let known = self.roots.iter().find(|r| r.folder.uri == uri);
            let same = known.filter(|r| {
                let rest = if system.is_exact(&uri) { WEEK } else { r.took * PART };
                !all && (r.looked..r.looked + rest).contains(&now)
            });
            let begun = Instant::now();
            let changed = system.changed(&uri).ok()?;
            let folder = Walk { system, now }.look(path, uri, changed, same.map(|r| &r.folder)).ok()?;
            let took = begun.elapsed().as_millis() as i64;
            Some(match same {
                Some(r) => Root { folder, looked: r.looked, took: r.took.max(took) },
                None => Root { folder, looked: now, took },
            })
        };
        // A folder may be deleted, and a memory card taken out. The others are still there.
        Ok(Folders { roots: system.roots()?.into_iter().filter_map(root).collect(), files: vec![] })
    }
}

struct Walk<'a> {
    system: &'a dyn System,
    now: i64,
}
impl Walk<'_> {
    /// `changed` was asked for before anything else: what comes meanwhile is found the next time.
    fn look(&self, path: String, uri: String, changed: i64, known: Option<&Folder>) -> Result<Folder, String> {
        let mut last = changed;
        let (mut files, mut inner) = (vec![], vec![]);
        match known.filter(|k| changed != 0 && k.changed == changed && k.path == path) {
            Some(same) => {
                files.clone_from(&same.files);
                inner.extend(same.folders.iter().map(|f| (f.path.clone(), f.uri.clone(), self.system.changed(&f.uri))));
            }
            None => {
                for e in self.system.look(&uri)? {
                    let path = format!("{path}/{}", e.name);
                    match e.size {
                        Some(size) => {
                            last = last.max(e.changed);
                            files.push(File { path, uri: e.address, size });
                        }
                        None => inner.push((path, e.address, Ok(e.changed))),
                    }
                }
            }
        }
        let mut folder = Folder { path, uri, changed: if last < self.now - SETTLED { changed } else { 0 }, files, folders: vec![] };
        for (path, uri, changed) in inner {
            let known = known.and_then(|k| k.folders.iter().find(|f| f.uri == uri));
            match changed.and_then(|changed| self.look(path, uri, changed, known)) {
                Ok(f) => folder.folders.push(f),
                // Nobody knows why, so it is worth another try.
                Err(_) => folder.changed = 0,
            }
        }
        Ok(folder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, collections::BTreeMap};

    /// Files by their paths, with sizes and times; those of folders end with a slash.
    #[derive(Default)]
    struct Disk {
        all: RefCell<BTreeMap<String, (u64, i64)>>,
        asked: RefCell<Vec<String>>,
        card: bool,
    }
    impl Disk {
        fn put(&self, path: &str, size: u64, now: i64) {
            let mut all = self.all.borrow_mut();
            all.insert(path.into(), (size, now));
            let folder = path.trim_end_matches('/').rsplit_once('/').map_or(String::new(), |p| format!("{}/", p.0));
            all.entry(folder).or_default().1 = now;
        }
        /// What is found, and which questions that takes.
        fn look(&self, known: &mut Folders, all: bool, now: i64) -> (Vec<String>, Vec<String>) {
            // As it is after another start.
            *known = serde_json::from_slice::<Folders>(&serde_json::to_vec(known).unwrap()).unwrap().look(self, all, now).unwrap();
            let files = known.clone().files().into_iter().map(|f| format!("{} {}", f.path, f.size)).collect();
            (files, self.asked.take())
        }
    }
    impl System for Disk {
        fn roots(&self) -> Result<Vec<(String, String)>, String> {
            Ok(vec![("d".into(), "d/".into())])
        }
        fn changed(&self, folder: &str) -> Result<i64, String> {
            self.asked.borrow_mut().push(format!("when {folder}"));
            Ok(self.all.borrow().get(folder).ok_or("gone")?.1)
        }
        fn look(&self, folder: &str) -> Result<Vec<Entry>, String> {
            self.asked.borrow_mut().push(format!("what {folder}"));
            let entry = |(path, (size, changed)): (&String, &(u64, i64))| {
                let name = path.strip_prefix(folder)?;
                let inner = name.strip_suffix('/');
                let name = inner.unwrap_or(name);
                (!name.is_empty() && !name.contains('/')).then(|| Entry { name: name.into(), address: path.clone(), size: inner.is_none().then_some(*size), changed: *changed })
            };
            Ok(self.all.borrow().iter().filter_map(entry).collect())
        }
        fn is_exact(&self, _: &str) -> bool {
            !self.card
        }
    }
    const HOUR: i64 = 60 * 60 * 1000;

    fn disk() -> (Disk, Folders) {
        let disk = Disk::default();
        for path in ["d/", "d/a.dsl", "d/b/", "d/b/b.mdx", "d/b/res/", "d/b/res/1.png", "d/b/res/2.png"] {
            disk.put(path, 1, 1);
        }
        (disk, Folders::default())
    }

    #[test]
    fn documents_are_files_somewhere() {
        let of = |provider: &str, id: &str| real_path(&format!("content://com.android.{provider}.documents/tree/x%3Adocument/document/{id}"));
        let own = |id: &str| of("externalstorage", id);
        assert_eq!(own("primary%3ADicts%2F%D0%90%20b%2Fc.dsl").unwrap(), "/storage/emulated/0/Dicts/А b/c.dsl");
        assert_eq!(own("primary%3Aa%3Ab%2B100%25.mdx").unwrap(), "/storage/emulated/0/a:b+100%.mdx");
        assert_eq!(own("1A2B-3C4D%3Ad.mdx").unwrap(), "/storage/1A2B-3C4D/d.mdx");
        assert_eq!(of("providers.downloads", "raw%3A%2Fstorage%2Femulated%2F0%2FDownload%2Fe.mdx").unwrap(), "/storage/emulated/0/Download/e.mdx");
        assert_eq!(of("providers.downloads", "msf%3A12"), None);
        assert_eq!(real_path("content://cloud/document/primary%3Aa"), None);
        assert_eq!(own("primary%3Aa%2"), None);
    }

    #[test]
    fn only_folders_that_changed_are_looked_into() {
        let (disk, mut known) = disk();
        let (first, asked) = disk.look(&mut known, false, HOUR);
        assert_eq!(first, ["d/a.dsl 1", "d/b/b.mdx 1", "d/b/res/1.png 1", "d/b/res/2.png 1"]);
        assert_eq!(asked, ["when d/", "what d/", "what d/b/", "what d/b/res/"]);

        assert_eq!(disk.look(&mut known, false, 2 * HOUR), (first.clone(), vec!["when d/".into(), "when d/b/".into(), "when d/b/res/".into()]));

        disk.put("d/b/c.mdx", 2, 3 * HOUR);
        let (files, asked) = disk.look(&mut known, false, 4 * HOUR);
        assert_eq!(files, ["d/a.dsl 1", "d/b/b.mdx 1", "d/b/c.mdx 2", "d/b/res/1.png 1", "d/b/res/2.png 1"]);
        // A folder tells about the folders in it.
        assert_eq!(asked, ["when d/", "when d/b/", "what d/b/"]);

        disk.all.borrow_mut().retain(|path, _| !path.starts_with("d/b/"));
        disk.put("d/a.dsl", 1, 5 * HOUR);
        assert_eq!(disk.look(&mut known, false, 6 * HOUR).0, ["d/a.dsl 1"]);
    }

    #[test]
    fn a_file_that_is_still_being_copied_is_asked_about_again() {
        let (disk, mut known) = disk();
        disk.look(&mut known, false, HOUR);
        disk.put("d/new.mdx", 5, 2 * HOUR);
        assert!(disk.look(&mut known, false, 2 * HOUR + 1).0.contains(&"d/new.mdx 5".into()));
        // The folder does not change any more.
        disk.all.borrow_mut().insert("d/new.mdx".into(), (500, 2 * HOUR + 9));
        assert!(disk.look(&mut known, false, 3 * HOUR).0.contains(&"d/new.mdx 500".into()));
        assert_eq!(disk.look(&mut known, false, 4 * HOUR).1, ["when d/", "when d/b/", "when d/b/res/"]);
    }

    #[test]
    fn everything_is_looked_at_now_and_then() {
        let (mut disk, mut known) = disk();
        disk.look(&mut known, false, HOUR);
        // Written anew in its place.
        disk.all.borrow_mut().insert("d/a.dsl".into(), (7, 2 * HOUR));
        assert_eq!(disk.look(&mut known, false, 3 * HOUR).0[0], "d/a.dsl 1");
        assert_eq!(disk.look(&mut known.clone(), true, 3 * HOUR).0[0], "d/a.dsl 7");
        assert_eq!(disk.look(&mut known.clone(), false, HOUR + WEEK).0[0], "d/a.dsl 7");
        // The clock was wrong the last time.
        assert_eq!(disk.look(&mut known.clone(), false, 0).0[0], "d/a.dsl 7");
        // As often on a memory card as it is no burden.
        disk.card = true;
        known.roots[0].took = 5000;
        assert_eq!(disk.look(&mut known.clone(), false, HOUR + 4_999_999).0[0], "d/a.dsl 1");
        assert_eq!(disk.look(&mut known, false, HOUR + 5_000_000).0[0], "d/a.dsl 7");
    }

    #[test]
    fn the_list_of_an_older_version_will_do() {
        let old = r#"{"files":[{"path":"d/a.dsl","uri":"content://a","size":3}]}"#;
        let known: Folders = serde_json::from_str(old).unwrap();
        assert_eq!(known.clone().files(), [File { path: "d/a.dsl".into(), uri: "content://a".into(), size: 3 }]);
        let (disk, _) = disk();
        assert_eq!(known.look(&disk, false, HOUR).unwrap().files().len(), 4);
    }
}
