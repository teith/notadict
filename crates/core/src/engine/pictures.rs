//! Pictures and recordings of articles that are on sites and not in the dictionary, as in Slob files
//! made from wikis. The core has no network: it says which ones an article lacks, the
//! interface loads them when the reader asks, and the core keeps them.

use super::*;

/// The oldest ones go when all together take more.
const LIMIT: usize = 200 << 20;
const LIST: &str = "pictures.json";

#[derive(Serialize, Deserialize)]
pub(super) struct Kept {
    /// Hash of the address, also in the name of the file.
    name: String,
    /// The dictionary it was loaded for.
    dict: String,
    size: usize,
}

pub(super) fn list(store: &dyn Store) -> Vec<Kept> {
    let saved = store.get(LIST).and_then(|s| io::read_all(&*s).ok());
    saved.and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn file(name: &str) -> String {
    format!("{name}.picture")
}

impl Engine {
    /// Addresses of pictures that are neither in the dictionary nor loaded yet.
    pub(super) fn pictures(&self, id: &str, word: &str) -> Result<Value> {
        let all = render::remote_pictures(&self.live(id)?.1.articles(word)?.join(""));
        let kept = self.kept();
        Ok(json!(all.into_iter().filter(|u| !kept.iter().any(|k| k.name == hash(u))).collect::<Vec<_>>()))
    }

    /// `data` is in base64.
    pub(super) fn keep_picture(&self, id: &str, url: &str, data: &str) -> Result<Value> {
        let Ok(data) = base64::engine::general_purpose::STANDARD.decode(data) else { return bad("base64") };
        if render::picture_mime(&data).or(render::sound_mime(&data)).is_none() || data.len() > LIMIT / 4 {
            return bad("neither a picture nor a sound");
        }
        let name = hash(url);
        let mut kept = self.kept();
        self.store.put(&file(&name), &data)?;
        kept.retain(|k| k.name != name);
        kept.push(Kept { name, dict: id.into(), size: data.len() });
        let mut all: usize = kept.iter().map(|k| k.size).sum();
        while all > LIMIT {
            let old = kept.remove(0);
            self.store.remove(&file(&old.name));
            all -= old.size;
        }
        self.save_kept(&kept)
    }

    /// A recording from a site, null when it was not loaded yet. Scripts of an article can ask
    /// for anything, so it must be one that the article has.
    pub(super) fn far_sound(&self, id: &str, word: &str, url: &str) -> Result<Value> {
        if !render::remote_sounds(&self.live(id)?.1.articles(word)?.join("")).iter().any(|u| u == url) {
            return bad("not in the article");
        }
        let name = hash(url);
        if !self.kept().iter().any(|k| k.name == name) {
            return Ok(Value::Null);
        }
        let Some(data) = self.store.get(&file(&name)).and_then(|s| io::read_all(&*s).ok()) else { return Ok(Value::Null) };
        let Some(mime) = render::sound_mime(&data) else { return Ok(Value::Null) };
        Ok(match sound::speex_to_wav(&data) {
            Some(wav) => packed("audio/wav", &wav),
            None => packed(mime, &data),
        })
    }

    /// The dictionary is no longer used.
    pub(super) fn drop_pictures(&self, id: &str) -> Result<Value> {
        self.retain_pictures(|dict| dict != id)
    }
    /// All other dictionaries are gone.
    pub(super) fn keep_pictures_of(&self, ids: &HashSet<String>) {
        // The next look tries again.
        let _ = self.retain_pictures(|dict| ids.contains(dict));
    }
    fn retain_pictures(&self, stays: impl Fn(&str) -> bool) -> Result<Value> {
        let mut kept = self.kept();
        let before = kept.len();
        kept.retain(|k| {
            let stays = stays(&k.dict);
            if !stays {
                self.store.remove(&file(&k.name));
            }
            stays
        });
        if kept.len() == before {
            return Ok(Value::Null);
        }
        self.save_kept(&kept)
    }

    /// Where a page finds a loaded picture: by address, or right inside.
    pub(super) fn kept_address(&self, url: &str, by_address: bool, look: &render::Look) -> Option<String> {
        let name = hash(url);
        if !self.kept().iter().any(|k| k.name == name) {
            return None;
        }
        if by_address {
            return Some(format!("/picture/{}/{name}", letter(look)));
        }
        let (mime, data) = self.kept_picture(&name, look.adapt(), look.light_pictures())?;
        Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(data)))
    }

    pub(super) fn kept_picture(&self, name: &str, adapt: Adapt, light: bool) -> Option<(&'static str, Vec<u8>)> {
        // The name comes from a page: only what is on the list may be read.
        if !self.kept().iter().any(|k| k.name == name) {
            return None;
        }
        let data = io::read_all(&*self.store.get(&file(name))?).ok()?;
        let mime = render::picture_mime(&data)?;
        // Changes the colours of drawings only.
        let as_file = if mime == "image/svg+xml" { "x.svg" } else { "x.png" };
        Some((mime, render::served(as_file, data, adapt, light, adapt == Adapt::Dark, "")))
    }

    fn kept(&self) -> std::sync::MutexGuard<'_, Vec<Kept>> {
        self.pictures.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save_kept(&self, kept: &[Kept]) -> Result<Value> {
        self.store.put(LIST, &serde_json::to_vec(kept).unwrap())?;
        Ok(Value::Null)
    }
}
