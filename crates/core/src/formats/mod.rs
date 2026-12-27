//! Dictionary file formats behind one interface.

mod aard;
mod bgl;
mod bits;
mod dictd;
pub mod dsl;
mod epwing;
mod gls;
mod ld2;
mod lsa;
mod lsd;
mod mdx;
mod sdict;
mod slob;
pub mod sounds;
mod stardict;
mod xdxf;
mod zim;
pub mod zip;

use crate::{engine::Vfs, lang, text, Error, Result};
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
    /// Whether there are recordings among what [`Dictionary::resource`] finds. Kinds that can have them are
    /// named in [`may_have_sound`].
    fn has_sound(&self) -> bool {
        false
    }
    /// Reads what [`Sink::resource`] reported.
    fn resource_at(&self, _loc: (u64, u64)) -> Result<Vec<u8>> {
        Err(Error::Bad("no such resource".into()))
    }
    /// Where a resource lies, for a dictionary that is a folder.
    fn path_of(&self, _loc: (u64, u64)) -> Option<&str> {
        None
    }
    /// A picture of the dictionary that is kept inside it. Kinds that have one are named in [`may_have_icon`].
    fn icon(&self) -> Option<Vec<u8>> {
        None
    }
    /// What the dictionary tells about itself: where it comes from, who made it. Lines of text.
    fn about(&self) -> Option<String> {
        None
    }
}

/// What a file tells about its dictionary, as lines of text. Many write HTML there, others do not.
fn readable(text: &str) -> String {
    let marked = text.find('<').is_some_and(|at| text[at..].contains('>'));
    if marked {
        return text::plain(text);
    }
    let lines: Vec<_> = text.lines().map(text::plain).collect();
    // Paragraphs stay apart, but not by more than one empty line.
    let mut out = String::new();
    for l in lines.iter().enumerate().filter(|(i, l)| !l.is_empty() || *i > 0 && !lines[i - 1].is_empty()) {
        out.push_str(l.1);
        out.push('\n');
    }
    out.trim().into()
}

/// Puts together what a file tells in several fields, each thing once.
fn told<'a>(fields: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    for text in fields.into_iter().map(readable) {
        if !text.is_empty() && !out.iter().any(|o| o.contains(&text)) {
            out.push(text);
        }
    }
    (!out.is_empty()).then(|| out.join("\n"))
}

/// The text of an `.ann` file. It may be there in several languages, each after a line such as
/// `#LANGUAGE "Russian"`; then the one of the reader is taken, or the English one, or the first.
pub fn annotation(data: &[u8], reader: &str) -> Option<String> {
    let (enc, bom) = dsl::detect(data);
    let all = enc.decode_without_bom_handling(&data[bom as usize..]).0;
    let mut parts = vec![("", String::new())];
    for line in all.lines() {
        match line.trim().strip_prefix("#LANGUAGE") {
            Some(name) => parts.push((lang::code(name.trim().trim_matches('"')), String::new())),
            None => parts.last_mut().unwrap().1.extend([line, "\n"]),
        }
    }
    let texts: Vec<_> = parts.iter().map(|p| (p.0, readable(&p.1))).filter(|p| !p.1.is_empty()).collect();
    let of = |code: &str| texts.iter().find(|p| !code.is_empty() && p.0 == code);
    of(reader).or_else(|| of("en")).or(texts.first()).map(|p| p.1.clone())
}

/// Meanings of the abbreviations a dictionary uses, from its `_abrv` file.
pub type Abbreviations = std::collections::HashMap<String, String>;

/// How resource paths are compared.
pub fn resource_key(path: &str) -> String {
    path.replace('\\', "/").trim_start_matches(['.', '/']).to_lowercase()
}

/// Files that start a dictionary. The rest are its companions. An `.index` only
/// counts with a `.dict` next to it, and a list of electronic books only with the books,
/// which is for the caller to check.
pub fn is_main_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    if is_book_list(&name) {
        return true;
    }
    let name = name.strip_suffix(".dz").unwrap_or(&name);
    !name.starts_with('.')
        && [".dsl", ".lsd", ".mdx", ".ifo", ".bgl", ".index", ".lsa", ".xdxf", ".gls", ".slob", ".zip", ".zips", ".zim", ".zimaa", ".aar", ".dct", ".ld2", ".ldx"].iter().any(|e| name.ends_with(e))
        // Files of dictionaries, not archives of their own.
        && !name.ends_with(".files.zip") && name != "res.zip"
        && !["_abrv.dsl", "_abrv.lsd", "_abrv.ifo"].iter().any(|e| name.ends_with(e))
}

/// The list of electronic books that a disc begins with. It has no extension.
pub fn is_book_list(path: &str) -> bool {
    matches!(path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase().as_str(), "catalogs" | "catalog")
}

/// Whether a file is one of an electronic book, by its path in lower case after the folder of
/// the list. Only what surely is: whoever deletes a dictionary deletes these.
pub fn is_of_book(tail: &str) -> bool {
    let mut parts = tail.split('/');
    let name = |n: &str, begins: &[&str]| begins.iter().any(|b| n.starts_with(b));
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(_), Some("data"), Some(file), None) => name(file, &["honmon"]),
        (Some(_), Some("gaiji"), Some(file), None) => name(file, &["ga"]),
        (Some(_), Some("start" | "start.ebz"), None, _) => true,
        _ => false,
    }
}

/// The path without `.dz`.
pub fn unpacked(path: &str) -> &str {
    path.strip_suffix(".dz").or(path.strip_suffix(".DZ")).unwrap_or(path)
}

/// What names of files next to a dictionary begin with: `name.dsl.files.zip` and `name.dsl.dz.files.zip` both
/// go with `name.dsl.dz` as well as with `name.dsl`.
pub fn beside(path: &str) -> [String; 2] {
    let plain = unpacked(path);
    [plain.to_string(), format!("{plain}.dz")]
}

/// The path without the extensions of the format. For a list of electronic books it is the
/// folder.
pub fn stem(path: &str) -> &str {
    if is_book_list(path) {
        return &path[..path.rfind('/').map_or(0, |n| n + 1)];
    }
    let p = unpacked(path);
    let name = p.rfind('/').map_or(0, |n| n + 1);
    p[name..].rfind('.').map_or(p, |n| &p[..name + n])
}

/// Endings of a picture next to a dictionary that serves as its icon.
pub const ICONS: [&str; 7] = [".png", ".bmp", ".ico", ".jpg", ".jpeg", ".webp", ".gif"];

/// Where the icon of a dictionary may be, in lower case, the best first.
pub fn icon_paths(path: &str) -> impl Iterator<Item = String> {
    let stem = stem(path).to_lowercase();
    // An XDXF dictionary has a folder of its own, and there the names of icons are fixed.
    let own = stem.strip_suffix("dict").filter(|d| d.ends_with('/') && unpacked(path).to_lowercase().ends_with(".xdxf")).map(str::to_string);
    let fixed = own.into_iter().flat_map(|dir| ["icon32.png", "icon16.png"].map(|name| format!("{dir}{name}")));
    ICONS.iter().map(move |e| format!("{stem}{e}")).chain(fixed)
}

/// Whether [`Dictionary::icon`] can give anything for this file. To ask it the file has to be
/// opened, which takes long on Android.
pub fn may_have_icon(path: &str) -> bool {
    let path = path.to_lowercase();
    [".bgl", ".lsd", ".zim", ".zimaa"].iter().any(|e| path.ends_with(e))
}

/// Whether [`Dictionary::has_sound`] can be true for this file, which has to be opened to ask it. Other kinds
/// report their files when they are scanned.
pub fn may_have_sound(path: &str) -> bool {
    is_book_list(path) || [".lsd", ".zim", ".zimaa"].iter().any(|e| path.to_lowercase().ends_with(e))
}

/// Whether a file belongs to a dictionary; `tail` is what follows their common
/// stem, in lower case.
pub fn is_companion(main: &str, tail: &str) -> bool {
    if is_book_list(main) {
        // Films have no extensions either.
        let film = matches!(tail.split('/').collect::<Vec<_>>()[..], [_, "movie", file] if !file.contains('.'));
        return is_of_book(tail) || film;
    }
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
    } else if main.ends_with(".zimaa") {
        // Large ones come in parts: name.zimaa, name.zimab...
        return picture || plain.strip_prefix(".zim").is_some_and(|n| n.len() == 2 && n.bytes().all(|b| b.is_ascii_lowercase()));
    } else if [".bgl", ".lsa", ".slob", ".zim", ".zip", ".zips", ".aar", ".dct", ".ld2", ".ldx"].iter().any(|e| main.ends_with(e)) {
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
    } else if p.ends_with(".zim") || p.ends_with(".zimaa") {
        Box::new(zim::Zim::open(vfs, path)?)
    } else if is_book_list(path) {
        Box::new(epwing::Epwing::open(vfs, path)?)
    } else if p.ends_with(".ld2") || p.ends_with(".ldx") {
        Box::new(ld2::Ld2::open(vfs, path)?)
    } else if p.ends_with(".aar") {
        Box::new(aard::Aard::open(vfs, path)?)
    } else if p.ends_with(".dct") {
        Box::new(sdict::SDict::open(vfs, path)?)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptions_become_lines() {
        assert_eq!(readable("<p>By <b>me</b><br>2020 &amp; later"), "By me\n2020 & later");
        assert_eq!(readable("\r\n One \r\n\r\n\r\n a < b\r\n"), "One\n\na < b");
        assert_eq!(told(["", "Made by me", "me", "2020"]).unwrap(), "Made by me\n2020");
        assert_eq!(told([" ", "<br>"]), None);
    }

    #[test]
    fn an_annotation_in_the_language_of_the_reader() {
        let text = "#LANGUAGE \"English\"\r\nA dictionary\r\n#LANGUAGE \"Russian\"\r\nСловарь\r\n";
        let wide: Vec<u8> = "\u{feff}".encode_utf16().chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect();
        for data in [text.as_bytes(), &wide] {
            assert_eq!(annotation(data, "ru").unwrap(), "Словарь");
            assert_eq!(annotation(data, "de").unwrap(), "A dictionary");
        }
        assert_eq!(annotation("Просто текст".as_bytes(), "en").unwrap(), "Просто текст");
        assert_eq!(annotation(b"", "en"), None);
    }
}
