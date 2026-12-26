//! Dictionary file formats behind one interface.

mod bgl;
mod bits;
mod dictd;
pub mod dsl;
mod gls;
mod lsa;
mod lsd;
mod mdx;
mod slob;
pub mod sounds;
mod stardict;
mod xdxf;
pub mod zip;

use crate::{engine::Vfs, Error, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Meta {
    pub name: String,
    pub format: String,
    /// Languages as the dictionary spells them; empty when unknown.
    pub from: String,
    pub to: String,
}

/// Receives everything searchable while a dictionary is scanned.
pub trait Sink {
    fn word(&mut self, word: &str, loc: (u64, u64));
    /// A file inside the dictionary, for formats that need their own index.
    fn resource(&mut self, path: &str, loc: (u64, u64));
}

pub enum Article {
    Html(String),
    /// Show the article of another headword instead.
    Redirect(String),
}

pub trait Dictionary: Send + Sync {
    fn meta(&self) -> &Meta;
    fn scan(&self, sink: &mut dyn Sink) -> Result<()>;
    /// What the articles are read from, when it is packed as a whole.
    fn packed(&self) -> Option<&crate::io::Gzip> {
        None
    }
    fn article(&self, word: &str, loc: (u64, u64)) -> Result<Article>;
    /// Tells the headwords that articles belong to, if the file keeps them apart from forms
    /// and other names of theirs, and answers whether it does.
    fn mains(&self, _f: &mut dyn FnMut(&str, (u64, u64))) -> Result<bool> {
        Ok(false)
    }
    /// Whether an article costs the unpacking of a large piece of the file, which places with
    /// equal first numbers share.
    fn heavy(&self) -> bool {
        false
    }
    /// Finds a picture, sound, style or script by the name articles use.
    fn resource(&self, _name: &str) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }
    /// Reads what [`Sink::resource`] reported.
    fn resource_at(&self, _loc: (u64, u64)) -> Result<Vec<u8>> {
        Err(Error::Bad("no such resource".into()))
    }
    /// Where a resource lies, for a dictionary that is a folder.
    fn path_of(&self, _loc: (u64, u64)) -> Option<&str> {
        None
    }
    /// A picture of the dictionary that is kept inside it.
    fn icon(&self) -> Option<Vec<u8>> {
        None
    }
}

/// Meanings of the abbreviations a dictionary uses, from its `_abrv` file.
pub type Abbreviations = std::collections::HashMap<String, String>;

/// How resource paths are compared.
pub fn resource_key(path: &str) -> String {
    path.replace('\\', "/").trim_start_matches(['.', '/']).to_lowercase()
}

/// Files that start a dictionary. The rest are its companions. An `.index` only
/// counts with a `.dict` next to it, which is for the caller to check.
pub fn is_main_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    let name = name.strip_suffix(".dz").unwrap_or(&name);
    !name.starts_with('.')
        && [".dsl", ".lsd", ".mdx", ".ifo", ".bgl", ".index", ".lsa", ".xdxf", ".gls", ".slob", ".zip", ".zips"].iter().any(|e| name.ends_with(e))
        // Files of dictionaries, not archives of their own.
        && !name.ends_with(".files.zip") && name != "res.zip"
        && !["_abrv.dsl", "_abrv.lsd", "_abrv.ifo"].iter().any(|e| name.ends_with(e))
}

/// The path without `.dz`.
pub fn unpacked(path: &str) -> &str {
    path.strip_suffix(".dz").or(path.strip_suffix(".DZ")).unwrap_or(path)
}

/// The path without the extensions of the format.
pub fn stem(path: &str) -> &str {
    let p = unpacked(path);
    let name = p.rfind('/').map_or(0, |n| n + 1);
    p[name..].rfind('.').map_or(p, |n| &p[..name + n])
}

/// Endings of a picture next to a dictionary that serves as its icon.
pub const ICONS: [&str; 4] = [".png", ".bmp", ".ico", ".jpg"];

/// Whether a file belongs to a dictionary; `tail` is what follows their common
/// stem, in lower case.
pub fn is_companion(main: &str, tail: &str) -> bool {
    let main = main.to_lowercase();
    let tail = tail.strip_prefix("_abrv").unwrap_or(tail);
    let plain = tail.strip_suffix(".dz").or(tail.strip_suffix(".gz")).unwrap_or(tail);
    let picture = plain == ".ann" || ICONS.contains(&plain);
    let own: &[&str] = if main.ends_with(".mdx") {
        // Big ones come in parts: name.mdd, name.1.mdd...
        return picture || plain.strip_suffix(".mdd").is_some_and(|n| n.trim_start_matches('.').bytes().all(|b| b.is_ascii_digit()));
    } else if main.ends_with(".ifo") {
        &[".idx", ".dict", ".syn", ".ifo"]
    } else if main.ends_with(".index") {
        &[".dict"]
    } else if [".bgl", ".lsa", ".slob", ".zip", ".zips"].iter().any(|e| main.ends_with(e)) {
        &[]
    } else if main.ends_with(".gls") || main.ends_with(".gls.dz") {
        &[".gls", ".gls.files.zip"]
    } else if main.ends_with(".xdxf") || main.ends_with(".xdxf.dz") {
        &[".xdxf", ".xdxf.files.zip"]
    } else if main.ends_with(".lsd") {
        &[".lsd"]
    } else {
        &[".dsl", ".dsl.files.zip", ".dsl.dz.files.zip"]
    };
    picture || own.contains(&plain) || [".dsl.files/", ".dsl.dz.files/", ".gls.files/", ".xdxf.files/"].iter().any(|d| tail.starts_with(d))
}

pub fn open(vfs: &dyn Vfs, path: &str) -> Result<Box<dyn Dictionary>> {
    let p = path.to_lowercase();
    Ok(if p.ends_with('/') {
        Box::new(sounds::Folder::open(vfs, path)?)
    } else if p.ends_with(".zip") || p.ends_with(".zips") {
        Box::new(sounds::Archive::open(vfs, path)?)
    } else if p.ends_with(".slob") {
        Box::new(slob::Slob::open(vfs, path)?)
    } else if p.ends_with(".xdxf") || p.ends_with(".xdxf.dz") {
        Box::new(xdxf::Xdxf::open(vfs, path)?)
    } else if p.ends_with(".gls") || p.ends_with(".gls.dz") {
        Box::new(gls::Gls::open(vfs, path)?)
    } else if p.ends_with(".lsd") {
        Box::new(lsd::Lsd::open(vfs, path)?)
    } else if p.ends_with(".mdx") {
        Box::new(mdx::Mdx::open(vfs, path)?)
    } else if p.ends_with(".ifo") {
        Box::new(stardict::StarDict::open(vfs, path)?)
    } else if p.ends_with(".bgl") {
        Box::new(bgl::Bgl::open(vfs, path)?)
    } else if p.ends_with(".index") {
        Box::new(dictd::Dictd::open(vfs, path)?)
    } else if p.ends_with(".lsa") {
        Box::new(lsa::Lsa::open(vfs, path)?)
    } else if p.ends_with(".dsl") || p.ends_with(".dsl.dz") {
        Box::new(dsl::Dsl::open(vfs, path)?)
    } else {
        return Err(Error::Unsupported("unknown file type".into()));
    })
}

/// The part of a path without folders and dictionary extensions.
fn base_name(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    let name = name.strip_suffix(".dz").unwrap_or(name);
    name.rsplit_once('.').map_or(name, |n| n.0)
}
