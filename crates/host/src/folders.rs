//! What there is in the folders of the reader. Android needs a few milliseconds to tell about one
//! file, and next to dictionaries there may be thousands of pictures and sounds. So a folder is
//! looked into again only when the time of its last change is another one, and what was found is
//! kept in a form that a start need not take apart to find a few files.

use serde::{Deserialize, Serialize};
use std::{cell::Cell, cmp::Ordering, time::Instant};

/// Whoever knows the folders. In milliseconds are all times here.
pub trait System {
    /// The folders that the reader has chosen, their names and addresses.
    fn roots(&self) -> Result<Vec<(String, String)>, String>;
    /// When something was put into a folder or taken out of it, or 0 when that is not known.
    fn changed(&self, folder: &str) -> Result<i64, String>;
    fn look(&self, folder: &str) -> Result<Vec<Entry>, String>;
    /// Whether a folder is where nothing changes without such a time.
    fn is_exact(&self, folder: &str) -> bool;
    /// Whether everything in a folder is told at once.
    fn is_told_whole(&self, folder: &str) -> bool;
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
    name: String,
    uri: String,
    /// The time of its last change, or 0 when it has to be looked into again whatever that is.
    changed: i64,
    /// `name/size/address` on a line for each, in the order of their names in lower case, and those that are the same
    /// then as they are. An address that begins with that of the folder goes without it, and then there is no `/` in it.
    files: String,
    folders: Vec<Folder>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
struct Root {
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

/// What the documents of Android call a folder that lies there: `/storage/emulated/0/Dicts` is `primary:Dicts`.
pub fn folder_id(path: &str) -> Option<String> {
    let path = path.trim_end_matches('/');
    let (volume, rest) = match path.strip_prefix("/storage/emulated/0") {
        Some(rest) => ("primary", rest),
        None => path.strip_prefix("/storage/").map(|p| p.split_at(p.find('/').unwrap_or(p.len())))?,
    };
    (rest.is_empty() || rest.starts_with('/')).then(|| format!("{volume}:{}", rest.trim_start_matches('/')))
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

/// The name of a file, its size and its address, as they are on its line.
fn parts(line: &str) -> Option<(&str, u64, &str)> {
    let mut parts = line.splitn(3, '/');
    Some((parts.next()?, parts.next()?.parse().ok()?, parts.next()?))
}

impl Folder {
    /// `above` is where the folder is, with `/` at the end.
    fn list(&self, above: &str, all: &mut Vec<(String, u64)>) {
        let here = format!("{above}{}/", self.name);
        all.extend(self.files.lines().filter_map(parts).map(|(name, size, _)| (format!("{here}{name}"), size)));
        self.folders.iter().for_each(|f| f.list(&here, all));
    }

    /// `path` begins with the name of this folder. Unless it has to be `exact`, it is in lower case.
    fn find(&self, above: &str, path: &str, exact: bool) -> Option<File> {
        let rest = if exact { path.strip_prefix(&self.name) } else { path.strip_prefix(&self.name.to_lowercase()) };
        let rest = rest?.strip_prefix('/')?;
        let here = format!("{above}{}/", self.name);
        if rest.contains('/') {
            return self.folders.iter().find_map(|f| f.find(&here, rest, exact));
        }
        let (name, size, address) = parts(self.line(rest, exact)?)?;
        let uri = if address.contains('/') { address.into() } else { format!("{}{address}", self.uri) };
        Some(File { path: here + name, uri, size })
    }

    /// What is written about a file.
    fn line(&self, name: &str, exact: bool) -> Option<&str> {
        let place = |name| (str::to_lowercase(name), exact.then_some(name));
        let wanted = place(name);
        let mut rest = &self.files[..];
        while !rest.is_empty() {
            // The line in the middle of what is left.
            let middle = rest.len() / 2;
            let from = rest.as_bytes()[..middle].iter().rposition(|b| *b == b'\n').map_or(0, |n| n + 1);
            let (line, after) = rest[from..].split_once('\n')?;
            match place(line.split('/').next()?).cmp(&wanted) {
                Ordering::Less => rest = after,
                Ordering::Equal => return Some(line),
                Ordering::Greater => rest = &rest[..from],
            }
        }
        None
    }
}

impl Folders {
    /// The paths of all files and their sizes.
    pub fn list(&self) -> Vec<(String, u64)> {
        let mut all = self.files.iter().map(|f| (f.path.clone(), f.size)).collect();
        self.roots.iter().for_each(|r| r.folder.list("", &mut all));
        all
    }

    /// A file by its path. When there is none with this very path, the case of its letters does not matter.
    pub fn find(&self, path: &str) -> Option<File> {
        let look = |path: &str, exact| self.roots.iter().find_map(|r| r.folder.find("", path, exact));
        let old = |path: &str| self.files.iter().find(|f| f.path == path).or_else(|| self.files.iter().find(|f| f.path.to_lowercase() == path.to_lowercase())).cloned();
        look(path, true).or_else(|| look(&path.to_lowercase(), false)).or_else(|| old(path))
    }

    /// What there is now. With `all` folders that seem to be the same are looked into too. Beside it is whether that is
    /// everything: only then has a file been deleted that is not there any more.
    pub fn look(&self, system: &dyn System, all: bool, now: i64) -> Result<(Folders, bool), String> {
        let failed = Cell::new(false);
        let root = |(name, uri): (String, String)| {
            let known = self.roots.iter().find(|r| r.folder.uri == uri);
            let same = known.filter(|r| {
                let rest = if system.is_exact(&uri) { WEEK } else { r.took * PART };
                !all && (r.looked..r.looked + rest).contains(&now)
            });
            let begun = Instant::now();
            let changed = system.changed(&uri).ok()?;
            let folder = Walk { system, now, failed: &failed }.look(name, uri, changed, same.map(|r| &r.folder)).ok()?;
            let took = begun.elapsed().as_millis() as i64;
            Some(match same {
                Some(r) => Root { folder, looked: r.looked, took: r.took.max(took) },
                None => Root { folder, looked: now, took },
            })
        };
        // A folder may be deleted, and a memory card taken out. The others are still there.
        let wanted = system.roots()?;
        let count = wanted.len();
        let wanted_uris: Vec<_> = wanted.iter().map(|r| r.1.clone()).collect();
        let roots: Vec<_> = wanted.into_iter().filter_map(root).collect();
        // A card that is being taken out may look empty.
        let sure = |f: &Folder| system.is_told_whole(&f.uri) && (system.is_exact(&f.uri) || !f.files.is_empty() || !f.folders.is_empty());
        // One that the reader has let go of, or the system has: its files are where they were.
        let left = self.roots.iter().any(|r| !wanted_uris.contains(&r.folder.uri));
        let whole = count > 0 && !left && roots.len() == count && !failed.get() && roots.iter().all(|r| sure(&r.folder));
        Ok((Folders { roots, files: vec![] }, whole))
    }
}

struct Walk<'a> {
    system: &'a dyn System,
    now: i64,
    /// A folder in another one could not be read.
    failed: &'a Cell<bool>,
}
impl Walk<'_> {
    /// `changed` was asked for before anything else: what comes meanwhile is found the next time.
    fn look(&self, name: String, uri: String, changed: i64, known: Option<&Folder>) -> Result<Folder, String> {
        let mut last = changed;
        let (mut files, mut inner) = (String::new(), vec![]);
        match known.filter(|k| changed != 0 && k.changed == changed) {
            Some(same) => {
                files.clone_from(&same.files);
                inner.extend(same.folders.iter().map(|f| (f.name.clone(), f.uri.clone(), self.system.changed(&f.uri))));
            }
            None => {
                let mut found = self.system.look(&uri)?;
                // Only a cloud can have such names, and here they would be two files.
                found.iter_mut().filter(|e| e.name.contains(['/', '\n'])).for_each(|e| e.name = e.name.replace(['/', '\n'], "_"));
                found.sort_by_cached_key(|e| (e.name.to_lowercase(), e.name.clone()));
                for e in found {
                    match e.size {
                        Some(size) => {
                            last = last.max(e.changed);
                            let address = e.address.strip_prefix(&uri).filter(|a| !a.contains('/')).unwrap_or(&e.address);
                            files.push_str(&format!("{}/{size}/{address}\n", e.name));
                        }
                        None => inner.push((e.name, e.address, Ok(e.changed))),
                    }
                }
            }
        }
        let mut folder = Folder { name, uri, changed: if last < self.now - SETTLED { changed } else { 0 }, files, folders: vec![] };
        for (name, uri, changed) in inner {
            let known = known.and_then(|k| k.folders.iter().find(|f| f.uri == uri));
            match changed.and_then(|changed| self.look(name, uri, changed, known)) {
                Ok(f) => folder.folders.push(f),
                // Nobody knows why, so it is worth another try.
                Err(_) => {
                    folder.changed = 0;
                    self.failed.set(true);
                }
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
            *known = serde_json::from_slice::<Folders>(&serde_json::to_vec(known).unwrap()).unwrap().look(self, all, now).unwrap().0;
            let files = known.list();
            // Whoever knows only the path finds the same.
            for (path, size) in &files {
                assert_eq!(known.find(path), Some(File { path: path.clone(), uri: path.clone(), size: *size }));
                assert!(known.find(&path.to_uppercase()).is_some());
            }
            (files.iter().map(|f| format!("{} {}", f.0, f.1)).collect(), self.asked.take())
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
        fn is_told_whole(&self, _: &str) -> bool {
            true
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
        let ids = ["/storage/emulated/0/Dicts/New", "/storage/emulated/0", "/storage/1A2B-3C4D/a/", "/storage/1A2B-3C4D", "/data/a"].map(folder_id);
        assert_eq!(ids.each_ref().map(|i| i.as_deref()), [Some("primary:Dicts/New"), Some("primary:"), Some("1A2B-3C4D:a"), Some("1A2B-3C4D:"), None]);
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
    fn a_card_that_is_out_is_not_a_deleted_file() {
        struct Phone(Disk, Vec<&'static str>, Cell<&'static str>);
        impl System for Phone {
            fn roots(&self) -> Result<Vec<(String, String)>, String> {
                Ok(self.1.iter().map(|r| (r.trim_end_matches('/').into(), r.to_string())).collect())
            }
            fn changed(&self, folder: &str) -> Result<i64, String> {
                self.0.changed(folder)
            }
            fn look(&self, folder: &str) -> Result<Vec<Entry>, String> {
                if folder == self.2.get() { Err("no".into()) } else { System::look(&self.0, folder) }
            }
            fn is_exact(&self, _: &str) -> bool {
                !self.0.card
            }
            fn is_told_whole(&self, _: &str) -> bool {
                true
            }
        }
        let mut phone = Phone(disk().0, vec!["d/"], Cell::new(""));
        let whole = |phone: &Phone| Folders::default().look(phone, false, HOUR).unwrap().1;
        assert!(whole(&phone));
        // One folder in it cannot be read.
        phone.2.set("d/b/res/");
        assert!(!whole(&phone));
        phone.2.set("");
        phone.0.all.borrow_mut().remove("d/a.dsl");
        assert!(whole(&phone));
        // Another folder is not there at all.
        phone.1.push("card/");
        assert!(!whole(&phone));
        phone.0.all.borrow_mut().insert("card/".into(), (1, 1));
        assert!(whole(&phone));
        phone.0.card = true;
        assert!(!whole(&phone));
        // One of them is not wanted any more. Whoever looks at that time is told, and later there is nothing to tell.
        phone.0.card = false;
        let known = Folders::default().look(&phone, false, HOUR).unwrap().0;
        phone.1.pop();
        let (known, first) = known.look(&phone, false, HOUR).unwrap();
        assert!(!first && known.look(&phone, false, HOUR).unwrap().1);
        // The system has forgotten which ones were chosen.
        phone.1.clear();
        assert!(!whole(&phone));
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
    fn a_file_is_found_among_thousands() {
        let folder = "content://d.documents/tree/primary%3AD/document/primary%3AD";
        // Of all lengths and in every script, with an address that may have nothing to do with the name.
        let names: Vec<_> = (0..3000u32).map(|i| format!("{}{}.wav", ["", "Б", "ё", "É", "_", "z"][i as usize % 6].repeat(i as usize % 5), i.wrapping_mul(2654435761) % 5000)).collect();
        let address = |i: usize| if i % 7 == 0 { format!("content://d.documents/tree/primary%3AD/document/{i}") } else { format!("{folder}%2F{i}") };
        struct Sounds<F>(F);
        impl<F: Fn() -> Vec<Entry>> System for Sounds<F> {
            fn roots(&self) -> Result<Vec<(String, String)>, String> {
                Ok(vec![("D".into(), "content://d.documents/tree/primary%3AD/document/primary%3AD".into())])
            }
            fn changed(&self, _: &str) -> Result<i64, String> {
                Ok(1)
            }
            fn look(&self, _: &str) -> Result<Vec<Entry>, String> {
                Ok(self.0())
            }
            fn is_exact(&self, _: &str) -> bool {
                true
            }
            fn is_told_whole(&self, _: &str) -> bool {
                true
            }
        }
        let entries = || names.iter().enumerate().map(|(i, name)| Entry { name: name.clone(), address: address(i), size: Some(i as u64), changed: 1 }).collect();
        let known = Folders::default().look(&Sounds(entries), false, HOUR).unwrap().0;
        assert_eq!(known.list().len(), names.len());
        for name in &names {
            let found = known.find(&format!("d/{}", name.to_uppercase())).unwrap();
            // Several may have the same name.
            assert!(names[found.size as usize] == *name && found.path == format!("D/{name}") && found.uri == address(found.size as usize), "{found:?}");
            assert_eq!(known.find(&format!("D/{name}x")), None);
        }
        for path in ["", "D", "D/", "D/.wav0", "/0.wav", "D/D/0.wav", "E/0.wav"] {
            assert_eq!(known.find(path), None, "{path}");
        }
    }

    /// To delete one of them must not delete the other.
    #[test]
    fn names_that_differ_only_in_the_case_of_their_letters() {
        let (disk, mut known) = disk();
        let twins = ["d/B/", "d/B/b.mdx", "d/B/B.mdx", "d/B/res/", "d/B/res/1.PNG", "d/b/RES/", "d/b/RES/1.png", "d/b/B.MDX", "d/A.DSL", "d/A.dsl", "d/a.DSL"];
        for (path, size) in twins.iter().zip(10..) {
            disk.put(path, size, 1);
        }
        let old = Folders { files: disk.look(&mut known, false, HOUR).0.iter().map(|f| f.rsplit_once(' ').unwrap()).map(|(path, size)| File { path: path.into(), uri: path.into(), size: size.parse().unwrap() }).collect(), ..Default::default() };
        let all = known.list();
        assert_eq!(all.len(), 12);
        for (path, size) in all {
            for known in [&known, &old] {
                assert_eq!(known.find(&path), Some(File { path: path.clone(), uri: path.clone(), size }));
            }
        }
        for known in [&known, &old] {
            assert!(known.find("D/b/Res/1.Png").is_some() && known.find("d/a.Dsl").is_some() && known.find("d/c.dsl").is_none());
        }
    }

    #[test]
    fn names_that_only_a_cloud_can_have() {
        let (disk, mut known) = disk();
        disk.look(&mut known, false, HOUR);
        struct Cloud<'a>(&'a Disk);
        impl System for Cloud<'_> {
            fn roots(&self) -> Result<Vec<(String, String)>, String> {
                self.0.roots()
            }
            fn changed(&self, folder: &str) -> Result<i64, String> {
                self.0.changed(folder)
            }
            fn look(&self, folder: &str) -> Result<Vec<Entry>, String> {
                let mut all = System::look(self.0, folder)?;
                all.push(Entry { name: "En/Ru\n1.dsl".into(), address: "cloud/7".into(), size: Some(7), changed: 1 });
                Ok(all)
            }
            fn is_exact(&self, folder: &str) -> bool {
                self.0.is_exact(folder)
            }
            fn is_told_whole(&self, _: &str) -> bool {
                false
            }
        }
        let known = known.look(&Cloud(&disk), true, HOUR).unwrap().0;
        assert_eq!(known.find("d/en_ru_1.dsl"), Some(File { path: "d/En_Ru_1.dsl".into(), uri: "cloud/7".into(), size: 7 }));
        assert_eq!(known.find("d/a.dsl").unwrap().size, 1);
    }

    #[test]
    fn the_list_of_an_older_version_will_do() {
        let old = r#"{"files":[{"path":"d/a.dsl","uri":"content://a","size":3}]}"#;
        let known: Folders = serde_json::from_str(old).unwrap();
        assert_eq!(known.list(), [("d/a.dsl".into(), 3)]);
        assert_eq!(known.find("D/A.dsl"), Some(File { path: "d/a.dsl".into(), uri: "content://a".into(), size: 3 }));
        let (disk, _) = disk();
        assert_eq!(known.look(&disk, false, HOUR).unwrap().0.list().len(), 4);
    }
}
