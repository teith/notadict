//! Which dictionaries have recordings of their own. Only the names of files are looked at, and only when somebody
//! wants to know. What takes long to find out, the lists inside of files, is gone through once and kept.

use super::*;
use formats::dsl::is_sound;

const KEPT: &str = "sounds.json";

/// By our name of a dictionary, or by the path and size of an archive next to it.
pub(super) type Known = HashMap<String, bool>;

/// The folder that a path in lower case is in, with `/` at the end.
fn folder(path: &str) -> &str {
    &path[..path.rfind('/').map_or(0, |n| n + 1)]
}

/// Folders with recordings next to dictionaries.
struct Loose<'a> {
    folders: HashSet<String>,
    /// How many dictionaries are right in a folder.
    dicts: HashMap<&'a str, usize>,
}
impl Loose<'_> {
    /// `path` is that of a dictionary, in lower case.
    fn belong_to(&self, path: &str) -> bool {
        let dir = folder(path);
        let own = formats::beside(path).map(|b| format!("{b}.files/"));
        let res = format!("{dir}res/");
        let alone = self.dicts.get(dir) == Some(&1);
        self.folders.iter().any(|f| {
            // StarDict has one folder for all dictionaries that lie together.
            own.iter().any(|o| f.starts_with(o)) || path.ends_with(".ifo") && f.starts_with(&res)
                // Of several dictionaries nobody can tell whose they are, and those further down may be of another one.
                || alone && f.starts_with(dir) && !self.closer(f, dir)
        })
    }
    /// Whether there is a dictionary, or a folder of one, between a folder and that of another dictionary above it.
    fn closer(&self, f: &str, dir: &str) -> bool {
        let below = f[dir.len()..].match_indices('/').map(|(n, _)| &f[..dir.len() + n + 1]);
        below.into_iter().any(|d| self.dicts.contains_key(d))
    }
}

impl Engine {
    /// Ids of the dictionaries that have recordings.
    pub(super) fn with_sounds(&self) -> Value {
        let slots = self.slots.read().unwrap().clone();
        let files = self.files.read().unwrap().clone();
        let (mut folders, mut archives) = (HashSet::new(), HashMap::new());
        for (path, size) in files.list(Look::Known) {
            // There may be tens of thousands in one folder.
            if is_sound(&path) {
                if !folders.contains(folder(&path)) {
                    folders.insert(folder(&path).to_string());
                }
            } else if path.len() > 10 && path.to_lowercase().ends_with(".files.zip") {
                archives.insert(path.to_lowercase(), (path, size));
            }
        }
        let folders = folders.iter().map(|f| f.to_lowercase()).collect();
        let paths: Vec<String> = slots.iter().map(|s| s.info.path.to_lowercase()).collect();
        let mut dicts = HashMap::new();
        // Folders with recordings are banks themselves.
        paths.iter().filter(|p| !p.ends_with('/')).for_each(|p| *dicts.entry(folder(p)).or_default() += 1);
        let loose = Loose { folders, dicts };

        let kept = self.known_sounds().clone();
        let found = each(slots.iter().zip(&paths).collect(), |(slot, path)| {
            let info = &slot.info;
            if is_bank(info) || loose.belong_to(path) {
                return (info.state != State::Error, vec![]);
            }
            // The answer, and what has to be kept of it.
            let mut new = Vec::new();
            let mut ask = |key: String, look: &dyn Fn() -> Result<bool>| {
                kept.get(&key).copied().unwrap_or_else(|| {
                    // What is out of reach now may be back later.
                    let Ok(has) = look() else { return false };
                    new.push((key, has));
                    has
                })
            };
            let mut beside = formats::beside(path).into_iter().filter_map(|b| archives.get(&format!("{b}.files.zip")));
            let has = beside.any(|(path, size)| ask(format!("{path} {size}"), &|| in_archive(&*files.open(path)?)))
                || slot.live.as_ref().filter(|_| info.state == State::Ready).is_some_and(|live| ask(Self::cache_name(info, ""), &|| inside(live)));
            (has, new)
        });
        let ids: Vec<_> = slots.iter().zip(&found).filter(|(_, f)| f.0).map(|(s, _)| s.info.id.clone()).collect();
        let new: Vec<_> = found.into_iter().flat_map(|f| f.1).collect();
        if !new.is_empty() {
            self.keep_sounds(|known| known.extend(new));
        }
        json!(ids)
    }

    /// The dictionary is read anew.
    pub(super) fn forget_sounds(&self, info: &Info) {
        let name = Self::cache_name(info, "");
        let known = self.known_sounds().contains_key(&name);
        if known {
            self.keep_sounds(|known| _ = known.remove(&name));
        }
    }

    fn known_sounds(&self) -> MutexGuard<'_, Known> {
        let read = || self.store.get(KEPT).and_then(|s| serde_json::from_slice(&io::read_all(&*s).ok()?).ok()).unwrap_or_default();
        self.sounds.get_or_init(|| Mutex::new(read())).lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn keep_sounds(&self, change: impl FnOnce(&mut Known)) {
        let mut known = self.known_sounds();
        change(&mut known);
        // Without it the lists are gone through once more, and that is all.
        let _ = self.store.put(KEPT, &serde_json::to_vec(&*known).unwrap());
    }
}

fn in_archive(file: &dyn io::ReadAt) -> Result<bool> {
    let mut has = false;
    formats::zip::list(file, |name, _| has |= is_sound(name))?;
    Ok(has)
}
fn inside(live: &Live) -> Result<bool> {
    let mut has = formats::may_have_sound(&live.path) && live.dict()?.has_sound();
    if let Some(files) = live.resources().filter(|_| !has) {
        files.walk(0, |_, e| {
            has = is_sound(e.fold);
            !has
        })?;
    }
    Ok(has)
}
