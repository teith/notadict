//! Turns article HTML into a self-contained page for a sandboxed frame.
//!
//! Every dictionary gets its own frame, so styles and scripts of one cannot
//! touch another or the app, and the page policy forbids any network access.
//! Resources are links to the app itself where the host can serve them, see
//! `Engine::serve`, and are embedded as `data:` URLs elsewhere.

use crate::{adapt::{self, Adapt}, formats::dsl::{escape, url_encode}, ink, script};
use base64::Engine as _;
use serde::Deserialize;

pub type Resolver<'a> = dyn Fn(&str) -> Option<Vec<u8>> + 'a;

const FRAME_JS: &str = include_str!("../assets/frame.js");
const PARTS_JS: &str = include_str!("../assets/parts.js");
const FRAME_CSS: &str = include_str!("../assets/frame.css");
/// For the markup that we make ourselves, see `own_markup`.
const MARKUP_CSS: &str = include_str!("../assets/markup.css");
/// Enough for any sane article; keeps a broken one from eating all memory.
const EMBED_LIMIT: usize = 24 << 20;

/// How the reader wants articles to look.
#[derive(Deserialize)]
#[serde(default)]
pub struct Look {
    pub dark: bool,
    /// Font size in percent.
    pub scale: u32,
    /// No margins, tighter lines.
    pub condensed: bool,
    /// Show optional parts (usually examples) without asking.
    pub extra: bool,
    /// Mark stressed vowels with colour instead of an accent.
    pub stress: bool,
    /// Whose text colours to use: 0 the dictionary's, 1 adapted in the dark
    /// theme, 2 always adapted.
    pub colors: u8,
    /// Dark drawings get light where text does in the dark theme.
    pub pictures: bool,
    /// Tapping a word looks it up.
    pub tap: bool,
    /// Holding a word opens it in a new tab.
    pub hold: bool,
    /// The user's own style sheet, last in the page.
    pub css: String,
    /// The user's own scripts, after everything else. Each one stands alone, so
    /// that a mistake in one does not stop the next.
    pub js: Vec<String>,
}
impl Default for Look {
    fn default() -> Self {
        Look { dark: false, scale: 100, condensed: false, extra: true, stress: false, colors: 1, pictures: true, tap: false, hold: false, css: String::new(), js: vec![] }
    }
}

impl Look {
    pub fn adapt(&self) -> Adapt {
        match self.colors {
            1 | 2 if self.dark => Adapt::Dark,
            2 => Adapt::Light,
            _ => Adapt::No,
        }
    }
    pub fn light_pictures(&self) -> bool {
        self.pictures && self.adapt() == Adapt::Dark
    }
}

/// Whether articles are converted from markup of the format. Others are pages by
/// themselves: their classes only look like ours, `ex` or `def` say.
fn own_markup(format: &str) -> bool {
    !matches!(format, "mdx" | "slob" | "zim" | "aard")
}

/// Where pages take pictures, styles and scripts from.
pub enum Files<'a> {
    Embedded(&'a Resolver<'a>),
    /// The origin of the app and the folder of the dictionary on it.
    Served(&'a str, String),
}

/// Finds the address for the page of a picture that was loaded from the internet.
pub type Kept<'a> = dyn Fn(&str) -> Option<String> + 'a;

/// What every page begins with. A frame may have read this long before there is an article for it.
pub fn blank(origin: &str) -> String {
    let policy = format!(
        "default-src 'none'; style-src 'unsafe-inline' {origin}; script-src 'unsafe-inline' {origin}; \
         img-src data: {origin}; font-src data: {origin}; media-src data:"
    );
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{policy}\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <style>{FRAME_CSS}</style><script>{FRAME_JS}</script>"
    )
}

pub fn page(format: &str, articles: &[String], look: &Look, files: Files, kept: &Kept) -> String {
    let mut page = blank(if let Files::Served(origin, _) = &files { origin } else { "" });
    let mut inliner = Inliner { files, kept, left: EMBED_LIMIT, adapt: look.adapt(), pictures: look.light_pictures(), dark: look.dark, depth: 0 };
    let mut body = String::new();
    for a in articles {
        body.push_str("<article class=\"mdict\">");
        body.push_str(&without_shadows(&inliner.html(a)));
        body.push_str("</article>");
    }
    let theme = if look.dark { "dark" } else { "light" };
    let format = format.to_lowercase();
    let mut attrs = format!("data-theme=\"{theme}\" data-format=\"{format}\" data-colors=\"{}\"", look.colors);
    for (on, name) in [(look.condensed, "condensed"), (look.extra, "extra"), (look.stress, "stress"), (look.tap, "tap"), (look.hold, "hold")] {
        if on {
            attrs.push_str(&format!(" data-{name}"));
        }
    }
    let markup = if own_markup(&format) { MARKUP_CSS } else { "" };
    if !markup.is_empty() {
        attrs.push_str(" data-markup");
    }
    let user = match look.css.trim() {
        "" => String::new(),
        css => format!("<style>{}</style>", adapt::scheme(css, look.dark).replace("</", "<\\/")),
    };
    let zoom = look.scale.clamp(25, 500);
    // The root is there already, and gets what it lacks from the second tag.
    page.push_str(&format!("<html {attrs}><style>{markup}</style></head><body style=\"zoom:{zoom}%\">{body}{user}"));
    for js in look.js.iter().filter(|js| !js.trim().is_empty()) {
        // The name tells the page whose mistakes to show, and where the script begins.
        let above = page.matches('\n').count() + 1;
        page.push_str(&own_script(js, above));
    }
    page + "</body></html>"
}

/// A long page shows its beginning before the browser has read all of it, see parts.js.
pub fn in_parts(page: String) -> String {
    const LONG: usize = 300_000;
    if page.len() < LONG {
        return page;
    }
    let text = serde_json::Value::from(page).to_string();
    // These would end the script, or hide its end. Line ends of JSON did not fit into older scripts.
    let text = text.replace("</", "<\\/").replace("<!--", "<\\!--").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
    format!("<!doctype html><meta charset=\"utf-8\"><script>({})({text})</script>", PARTS_JS.trim_end())
}

/// About how many letters a page shows.
pub fn letters(page: &str) -> usize {
    let mut tag = false;
    let mut seen = |c: char| {
        tag = c == '<' || tag && c != '>';
        !tag && c != '>' && !c.is_whitespace()
    };
    let body = page.find("<body").unwrap_or(0);
    page[body..].chars().filter(|&c| seen(c)).count()
}

/// Shadows made by the parser are hidden from the guard in frame.js.
fn without_shadows(html: &str) -> String {
    const NAME: &str = "shadowrootmode";
    let (mut out, mut rest) = (String::with_capacity(html.len()), html);
    while let Some(at) = find_ci(rest, NAME) {
        out.push_str(&rest[..at]);
        out.push_str("data-shadow");
        rest = &rest[at + NAME.len()..];
    }
    out + rest
}

/// A script of the user, with so many lines of the page above it.
fn own_script(js: &str, above: usize) -> String {
    let mut out = String::from("<script>\n");
    let js = script::jumps(js);
    let mut rest = &js[..];
    // These would end the element, or hide its end.
    while let Some(at) = rest.find('<') {
        let (before, tail) = rest.split_at(at);
        out.push_str(before);
        let starts = |s: &str| tail.get(..s.len()).is_some_and(|t| t.eq_ignore_ascii_case(s));
        out.push_str(if starts("</script") || starts("<!--") { "<\\" } else { "<" });
        rest = &tail[1..];
    }
    out + rest + &format!("\n//# sourceURL=user-{above}.js\n</script>")
}

pub fn mime(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "css" => "text/css",
        "js" => "text/javascript",
        "png" => "image/png",
        "jpg" | "jpeg" | "jfif" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "tif" | "tiff" => "image/tiff",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" | "oga" | "spx" | "opus" => "audio/ogg",
        "m4a" | "aac" => "audio/mp4",
        "flac" => "audio/flac",
        "mp4" => "video/mp4",
        _ => "application/octet-stream",
    }
}

/// The address of a picture on a site, always over HTTPS. None for all other links.
fn remote(url: &str) -> Option<String> {
    let url = url.trim();
    let starts = |s: &str| url.get(..s.len()).is_some_and(|u| u.eq_ignore_ascii_case(s));
    let rest = ["https://", "http://", "//"].iter().find(|s| starts(s)).map(|s| &url[s.len()..])?;
    let rest = rest.split('#').next().unwrap();
    let host = rest.split(['/', '?']).next().unwrap();
    // Neither a name in the local network, nor a port, nor a password.
    let sane = host.contains('.') && host.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')) && !host.ends_with(|c: char| c.is_ascii_digit());
    (sane && !rest.contains(char::is_whitespace)).then(|| format!("https://{rest}"))
}

/// How large a picture will be that is not here yet, so that the text does not jump later.
fn room(tag: &Tag, url: &str) -> (u32, u32) {
    let size = |k: &str| {
        let value = tag.attrs.iter().find(|a| a.0.eq_ignore_ascii_case(k)).and_then(|a| a.1)?;
        value.trim().trim_end_matches("px").parse::<f32>().ok().map(|n| n as u32).filter(|n| (1..5000).contains(n))
    };
    // Wikis write the width into the name of a smaller copy: `250px-Cat.jpg`.
    let named = || {
        let (before, _) = url.rsplit('/').next()?.split_once("px-")?;
        before.rsplit('-').next()?.parse().ok().filter(|n| (1..5000).contains(n))
    };
    match (size("width"), size("height")) {
        (Some(w), Some(h)) => (w, h),
        (None, Some(h)) => (named().unwrap_or(h * 3 / 2), h),
        (w, None) => {
            let w = w.or_else(named).unwrap_or(180);
            // Small ones are signs, mostly square.
            (w, if w > 60 { w * 2 / 3 } else { w })
        }
    }
}

/// Pictures of an article that are not in the dictionary but on a site.
pub fn remote_pictures(html: &str) -> Vec<String> {
    remote_files(html, |tag, _| (tag.name == "img").then(|| remote(&entities(tag.attr("src")?))).flatten())
}

/// Recordings of an article that are not in the dictionary but on a site.
pub fn remote_sounds(html: &str) -> Vec<String> {
    remote_files(html, |tag, rest| match tag.name.as_str() {
        "a" => sound_link(tag),
        "audio" => player(tag, rest).map(|p| p.0),
        _ => None,
    })
}

/// A link right to a recording, which the German Wiktionary has instead of a player.
/// Links to other sites open in the browser, as all links do.
fn sound_link(tag: &Tag) -> Option<String> {
    let url = remote(&entities(tag.attr("href")?)).filter(|u| u.starts_with("https://upload.wikimedia.org/"))?;
    mime(url.split('?').next().unwrap()).starts_with("audio/").then_some(url)
}

/// The recording of an `<audio>` that has it on sites only, and where the element ends in
/// what follows its tag. Of several copies it is the MP3, which plays everywhere.
fn player(tag: &Tag, rest: &str) -> Option<(String, usize)> {
    let end = find_ci(rest, "</audio")?;
    let mut urls = Vec::new();
    let mut add = |src: &str| {
        let url = remote(&entities(src));
        let here = url.is_none();
        urls.extend(url);
        here
    };
    if tag.attr("src").is_some_and(&mut add) {
        return None;
    }
    let mut inner = &rest[..end];
    while let Some(at) = inner.find('<') {
        inner = &inner[at..];
        let Some(source) = parse_tag(inner) else {
            inner = &inner[1..];
            continue;
        };
        inner = &inner[source.len..];
        if source.name == "source" && source.attr("src").is_some_and(&mut add) {
            return None;
        }
    }
    let mp3 = urls.iter().position(|u| mime(u.split('?').next().unwrap()) == "audio/mpeg");
    let len = end + rest[end..].find('>')? + 1;
    (!urls.is_empty()).then(|| (urls.swap_remove(mp3.unwrap_or(0)), len))
}

/// Addresses that `find` sees in tags, each once. It is given the tag and what follows it.
fn remote_files(html: &str, find: impl Fn(&Tag, &str) -> Option<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        if rest.starts_with("<!--") {
            rest = &rest[rest.find("-->").map_or(rest.len(), |n| n + 3)..];
            continue;
        }
        let Some(tag) = parse_tag(rest) else {
            rest = &rest[1..];
            continue;
        };
        rest = &rest[tag.len..];
        if matches!(tag.name.as_str(), "script" | "style") {
            rest = &rest[find_ci(rest, &format!("</{}", tag.name)).unwrap_or(rest.len())..];
        } else {
            let url = find(&tag, rest).filter(|u| !out.contains(u));
            out.extend(url);
        }
    }
    out
}

/// What kind of picture this is, by its content: addresses on sites may say nothing.
pub fn picture_mime(data: &[u8]) -> Option<&'static str> {
    Some(match data {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xff, 0xd8, ..] => "image/jpeg",
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        _ => {
            let head = String::from_utf8_lossy(&data[..data.len().min(4096)]);
            let head = head.trim_start_matches('\u{feff}').trim_start();
            let xml = head.starts_with("<?xml") || head.starts_with("<!") || head.starts_with("<svg");
            return (xml && head.contains("<svg")).then_some("image/svg+xml");
        }
    })
}

/// What kind of recording this is, by its content.
pub fn sound_mime(data: &[u8]) -> Option<&'static str> {
    Some(match data {
        [b'O', b'g', b'g', b'S', ..] => "audio/ogg",
        [b'I', b'D', b'3', ..] => "audio/mpeg",
        [0xff, b, ..] if b & 0xe0 == 0xe0 => "audio/mpeg",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'A', b'V', b'E', ..] => "audio/wav",
        [b'f', b'L', b'a', b'C', ..] => "audio/flac",
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => "audio/mp4",
        _ => return None,
    })
}

/// The resource name behind a link, or None for links that lead elsewhere.
pub fn local_name(url: &str) -> Option<String> {
    let url = url.trim();
    let path = match url.split_once(':') {
        Some((scheme, rest)) if scheme.len() > 1 && scheme.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+') => {
            match scheme.to_ascii_lowercase().as_str() {
                "file" | "sound" => rest.trim_start_matches('/'),
                _ => return None,
            }
        }
        _ => url,
    };
    if path.starts_with("//") || path.starts_with('#') || path.is_empty() {
        return None;
    }
    let path = path.split(['?', '#']).next().unwrap();
    Some(url_decode(path))
}

pub fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match (b[i], b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (c, ..) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

struct Inliner<'a> {
    files: Files<'a>,
    kept: &'a Kept<'a>,
    left: usize,
    adapt: Adapt,
    /// Dark drawings get light.
    pictures: bool,
    dark: bool,
    /// Style sheets that import one another.
    depth: u32,
}

struct Tag<'a> {
    name: String,
    /// Name as written, and the raw value without quotes.
    attrs: Vec<(&'a str, Option<&'a str>)>,
    /// Bytes from `<` to `>` inclusive.
    len: usize,
}

impl<'a> Tag<'a> {
    fn attr(&self, name: &str) -> Option<&'a str> {
        self.attrs.iter().find(|a| a.0.eq_ignore_ascii_case(name)).and_then(|a| a.1)
    }
}

fn parse_tag(s: &str) -> Option<Tag<'_>> {
    let b = s.as_bytes();
    let mut i = 1;
    while i < b.len() && (b[i].is_ascii_alphanumeric() || matches!(b[i], b'-' | b':' | b'/') && i > 1 || b[i] == b'/' && i == 1) {
        if b[i] == b'/' && i > 1 {
            break;
        }
        i += 1;
    }
    let name = s[1..i].to_ascii_lowercase();
    if name.is_empty() || name == "/" {
        return None;
    }
    let mut attrs = Vec::new();
    loop {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'/') {
            i += 1;
        }
        if i >= b.len() {
            return None;
        }
        if b[i] == b'>' {
            return Some(Tag { name, attrs, len: i + 1 });
        }
        let start = i;
        i += 1;
        while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'=' | b'>' | b'/') {
            i += 1;
        }
        let key = &s[start..i];
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() || b[i] != b'=' {
            attrs.push((key, None));
            continue;
        }
        i += 1;
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let quote = b.get(i).copied().filter(|q| matches!(q, b'"' | b'\''));
        let start = i + quote.is_some() as usize;
        i = start;
        while i < b.len() && quote.map_or(!b[i].is_ascii_whitespace() && b[i] != b'>', |q| b[i] != q) {
            i += 1;
        }
        if i >= b.len() {
            return None;
        }
        attrs.push((key, Some(&s[start..i])));
        i += quote.is_some() as usize;
    }
}

/// What becomes of an attribute, see [`with_attributes`].
pub(crate) enum Attribute {
    Same,
    Gone,
    New(String),
}

/// Goes through the attributes of a page, without looking into its scripts and styles. `f` is
/// given the name of a tag, of an attribute, both in small letters, and the value.
pub(crate) fn with_attributes(html: &str, mut f: impl FnMut(&str, &str, &str) -> Attribute) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = memchr::memchr(b'<', rest.as_bytes()) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if rest.starts_with("<!--") {
            rest = rest.find("-->").map_or("", |n| &rest[n + 3..]);
            continue;
        }
        let Some(tag) = parse_tag(rest) else {
            out.push('<');
            rest = &rest[1..];
            continue;
        };
        let source = &rest[..tag.len];
        rest = &rest[tag.len..];
        // Mostly nothing changes, and then the tag stays as it is written.
        let mut new: Option<String> = None;
        for (i, (key, value)) in tag.attrs.iter().enumerate() {
            let what = value.map_or(Attribute::Same, |v| f(&tag.name, &key.to_ascii_lowercase(), &entities(v)));
            if new.is_none() && !matches!(what, Attribute::Same) {
                let mut begin = format!("<{}", tag.name);
                tag.attrs[..i].iter().for_each(|a| write_attribute(&mut begin, a.0, a.1));
                new = Some(begin);
            }
            let Some(new) = &mut new else { continue };
            match what {
                Attribute::Same => write_attribute(new, key, *value),
                Attribute::Gone => {}
                Attribute::New(v) => {
                    let mut safe = String::new();
                    escape(&mut safe, &v);
                    write_attribute(new, key, Some(&safe));
                }
            }
        }
        match new {
            Some(new) => {
                out.push_str(&new);
                out.push_str(if source.ends_with("/>") { "/>" } else { ">" });
            }
            None => out.push_str(source),
        }
        if matches!(tag.name.as_str(), "script" | "style") {
            let (inside, after) = rest.split_at(find_ci(rest, &format!("</{}", tag.name)).unwrap_or(rest.len()));
            out.push_str(inside);
            rest = after;
        }
    }
    out + rest
}
fn write_attribute(out: &mut String, key: &str, value: Option<&str>) {
    out.push(' ');
    out.push_str(key);
    if let Some(v) = value {
        out.push_str("=\"");
        out.push_str(&v.replace('"', "&quot;"));
        out.push('"');
    }
}

/// Tells frame.js that a tap here plays a recording from a site.
fn far_sound(url: &str) -> String {
    let mut out = String::from(" data-notadict-sound=\"");
    escape(&mut out, url);
    out + "\""
}

fn find_ci(s: &str, needle: &str) -> Option<usize> {
    s.as_bytes().windows(needle.len()).position(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

impl Inliner<'_> {
    fn load(&mut self, name: &str) -> Option<Vec<u8>> {
        let Files::Embedded(resolve) = &self.files else { return None };
        let data = resolve(name)?;
        self.left = self.left.checked_sub(data.len())?;
        Some(data)
    }

    /// The address of a file for the page.
    fn url(&mut self, name: &str) -> Option<String> {
        if let Files::Served(_, folder) = &self.files {
            return Some(format!("{folder}{}", url_encode(&join("", name))));
        }
        let mut data = self.load(name)?;
        if self.pictures {
            data = dark_picture(name, data);
        }
        Some(format!("data:{};base64,{}", mime(name), base64::engine::general_purpose::STANDARD.encode(data)))
    }

    fn html(&mut self, s: &str) -> String {
        let mut out = String::with_capacity(s.len() * 2);
        let mut rest = s;
        while let Some(at) = rest.find('<') {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            if rest.starts_with("<!--") {
                let end = rest.find("-->").map_or(rest.len(), |n| n + 3);
                rest = &rest[end..];
                continue;
            }
            let Some(tag) = parse_tag(rest) else {
                out.push('<');
                rest = &rest[1..];
                continue;
            };
            let source = &rest[..tag.len];
            rest = &rest[tag.len..];
            let attr = |k: &str| tag.attrs.iter().find(|a| a.0.eq_ignore_ascii_case(k)).and_then(|a| a.1);
            match tag.name.as_str() {
                "link" => {
                    let rel = attr("rel").unwrap_or("stylesheet").to_ascii_lowercase();
                    let mut kinds = rel.split_ascii_whitespace();
                    // Not an icon of the page and not a style to choose instead.
                    let wanted = rel.contains("stylesheet") && !kinds.any(|k| k == "alternate");
                    if let Some(name) = attr("href").filter(|_| wanted).and_then(|h| local_name(&entities(h))) {
                        let media = self.media(attr("media"));
                        if let Files::Served(..) = self.files {
                            out.push_str(&format!("<link rel=\"stylesheet\"{media} href=\"{}\">", self.url(&name).unwrap()));
                        } else if let Some(css) = self.load(&name) {
                            let css = self.css(&adapt::decode(&css), &name);
                            out.push_str(&format!("<style{media}>{}</style>", css.replace("</", "<\\/")));
                        }
                    }
                }
                "script" | "style" => {
                    let close = format!("</{}", tag.name);
                    let end = find_ci(rest, &close).unwrap_or(rest.len());
                    let inner = &rest[..end];
                    rest = rest[end..].split_once('>').map_or("", |r| r.1);
                    if tag.name == "style" {
                        let media = self.media(attr("media"));
                        out.push_str(&format!("<style{media}>{}</style>", self.css(inner, "")));
                    } else if let Some(src) = attr("src") {
                        let name = local_name(&entities(src));
                        if let Files::Served(..) = self.files {
                            let url = name.and_then(|n| self.url(&n));
                            out.extend(url.map(|u| format!("<script src=\"{u}\"></script>")));
                        } else if let Some(js) = name.and_then(|n| self.load(&n)) {
                            let js = script::jumps(&String::from_utf8_lossy(&js)).replace("</script", "<\\/script");
                            out.push_str(&format!("<script>{js}</script>"));
                        }
                    } else {
                        out.push_str(source);
                        out.push_str(&script::jumps(inner));
                        out.push_str("</script>");
                    }
                }
                "svg" if self.pictures => {
                    let end = find_ci(rest, "</svg>").unwrap_or(0);
                    out.push_str(&adapt::svg(&format!("{source}{}", &rest[..end]), false));
                    rest = &rest[end..];
                }
                // A player cannot reach the site, so there is a button: the app loads and plays it.
                "audio" => match player(&tag, rest) {
                    Some((url, len)) => {
                        rest = &rest[len..];
                        out.push_str(&format!("<button type=\"button\" aria-label=\"▶\"{}></button>", far_sound(&url)));
                    }
                    None => self.tag(&mut out, &tag, source),
                },
                "a" => {
                    let from = out.len();
                    self.tag(&mut out, &tag, source);
                    if let Some(url) = sound_link(&tag) {
                        out.insert_str(from + 2, &far_sound(&url));
                    }
                }
                // The policy blocks these anyway; without them there is less to go wrong.
                "base" | "meta" | "iframe" | "/iframe" => {}
                _ => self.tag(&mut out, &tag, source),
            }
        }
        out.push_str(rest);
        out
    }

    fn tag(&mut self, out: &mut String, tag: &Tag, source: &str) {
        let adapt = self.adapt;
        let runs = |k: &str, v: &str| k.get(..2).is_some_and(|on| on.eq_ignore_ascii_case("on")) || v.trim_start().get(..11).is_some_and(|s| s.eq_ignore_ascii_case("javascript:"));
        let needs_work = tag.attrs.iter().any(|(k, v)| {
            v.is_some_and(|v| v.contains("location") && runs(k, v))
                || v.is_some() && ["src", "srcset", "poster", "background"].iter().any(|n| k.eq_ignore_ascii_case(n))
                || k.eq_ignore_ascii_case("style") && v.is_some_and(|v| adapt != Adapt::No || v.contains("url("))
                || adapt != Adapt::No && v.is_some() && ["color", "bgcolor", "bordercolor", "text"].iter().any(|n| k.eq_ignore_ascii_case(n))
        });
        if !needs_work {
            out.push_str(source);
            return;
        }
        out.push('<');
        out.push_str(&tag.name);
        for (key, value) in &tag.attrs {
            let lower = key.to_ascii_lowercase();
            let Some(value) = value else {
                out.push_str(&format!(" {key}"));
                continue;
            };
            let new = match lower.as_str() {
                "src" | "poster" | "background" => {
                    let value = entities(value);
                    if let Some(url) = remote(&value).filter(|_| tag.name == "img" && lower == "src") {
                        let mut safe = String::new();
                        escape(&mut safe, &(self.kept)(&url).unwrap_or_else(|| {
                            let (w, h) = room(tag, &url);
                            format!("data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}'/>")
                        }));
                        if safe.starts_with("data:image/svg+xml,&lt;svg") {
                            // Its place is kept, frame.js shows what becomes of it.
                            safe.push_str("\" data-notadict-far=\"");
                            escape(&mut safe, &url);
                        }
                        out.push_str(&format!(" {key}=\"{safe}\""));
                        continue;
                    }
                    let found = match local_name(&value) {
                        Some(name) => self.url(&name).or_else(|| Some(format!("missing:{name}"))),
                        None if self.pictures => adapt::data_picture(&value),
                        None => None,
                    };
                    let mut safe = String::new();
                    escape(&mut safe, &found.unwrap_or(value));
                    safe
                }
                "srcset" => continue,
                "style" => {
                    let value = entities(value);
                    let v = if adapt == Adapt::No { value } else { adapt::style(&value, adapt) };
                    self.urls(&v, "").replace('"', "'")
                }
                "color" | "bgcolor" | "bordercolor" | "text" if adapt != Adapt::No => {
                    adapt::attribute(&lower, value, adapt).unwrap_or_else(|| value.replace('"', "&quot;"))
                }
                _ if runs(key, value) => script::jumps(value).replace('"', "&quot;"),
                _ => value.replace('"', "&quot;"),
            };
            out.push_str(&format!(" {key}=\"{new}\""));
        }
        out.push('>');
    }

    fn media(&self, media: Option<&str>) -> String {
        media.map_or(String::new(), |m| format!(" media=\"{}\"", adapt::scheme(m, self.dark).replace('"', "&quot;")))
    }

    fn css(&mut self, css: &str, file: &str) -> String {
        let css = adapt::scheme(css, self.dark);
        let (imports, rest) = self.imports(&css, file);
        imports + &self.urls(&adapt::css(rest, self.adapt), file)
    }

    /// What a style sheet takes from others, and the rest of it. Only the first
    /// rules may do that.
    fn imports<'a>(&mut self, css: &'a str, file: &str) -> (String, &'a str) {
        let mut out = String::new();
        let mut rest = css;
        loop {
            let rule = rest.trim_start();
            if rule.starts_with("/*") {
                let Some(end) = rule.find("*/") else { return (out, rest) };
                rest = &rule[end + 2..];
                continue;
            }
            let end = adapt::piece(rule, b";{}");
            let lower = |n: usize| rule.get(..n).map(str::to_ascii_lowercase);
            let import = lower(7).as_deref() == Some("@import");
            if rule.as_bytes().get(end) != Some(&b';') || !import && lower(8).as_deref() != Some("@charset") {
                return (out, rest);
            }
            rest = &rule[end + 1..];
            if !import {
                continue;
            }
            let what = rule[7..end].trim();
            let (address, media) = if what.get(..4).is_some_and(|u| u.eq_ignore_ascii_case("url(")) {
                address(&what[4..])
            } else {
                let Some(quote) = what.chars().next().filter(|q| matches!(q, '"' | '\'')) else { continue };
                what[1..].split_once(quote).unwrap_or((&what[1..], ""))
            };
            let Some(name) = local_name(address) else { continue };
            let name = join(file.rsplit_once('/').map_or("", |f| f.0), &name);
            if let Files::Served(..) = self.files {
                out.push_str(&format!("@import url({}) {};", self.url(&name).unwrap(), media.trim()));
            } else if self.depth < 8 {
                let Some(sheet) = self.load(&name) else { continue };
                self.depth += 1;
                let sheet = self.css(&adapt::decode(&sheet), &name);
                self.depth -= 1;
                out.push_str(&if media.trim().is_empty() { sheet } else { format!("@media {media}{{{sheet}}}") });
            }
        }
    }

    /// Finds what stands in `url(...)`.
    fn urls(&mut self, css: &str, file: &str) -> String {
        let dir = file.rsplit_once('/').map_or("", |f| f.0);
        let mut out = String::with_capacity(css.len());
        let mut rest = css;
        while let Some(at) = find_ci(rest, "url(") {
            out.push_str(&rest[..at]);
            let tail = &rest[at + 4..];
            let (url, after) = address(tail);
            let found = match local_name(url) {
                Some(n) => {
                    let near = join(dir, &n);
                    self.url(&near).or_else(|| if near != n { self.url(&n) } else { None })
                }
                None if self.pictures => adapt::data_picture(url),
                None => None,
            };
            match found {
                Some(data) => out.push_str(&format!("url({data})")),
                None => out.push_str(&rest[at..rest.len() - after.len()]),
            }
            rest = after;
        }
        out.push_str(rest);
        out
    }
}

/// The address after `url(` and what follows the bracket. In quotes it may have
/// brackets of its own.
fn address(s: &str) -> (&str, &str) {
    let inner = s.trim_start();
    if let Some(quote) = inner.chars().next().filter(|q| matches!(q, '"' | '\'')) {
        if let Some((url, after)) = inner[1..].split_once(quote) {
            if let Some(after) = after.trim_start().strip_prefix(')') {
                return (url.trim(), after);
            }
        }
    }
    let (url, after) = s.split_once(')').unwrap_or((s, ""));
    (url.trim().trim_matches(['"', '\'']), after)
}

/// Characters that an attribute cannot have as they are.
pub(crate) fn entities(s: &str) -> String {
    if !s.contains('&') {
        return s.into();
    }
    s.replace("&quot;", "\"").replace("&#34;", "\"").replace("&apos;", "'").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// A file as the page that links to it expects it. `folder` is where the page
/// takes files of the dictionary from.
pub fn served(name: &str, data: Vec<u8>, adapt: Adapt, pictures: bool, dark: bool, folder: &str) -> Vec<u8> {
    match mime(name) {
        "text/css" => {
            let files = Files::Served("", folder.into());
            Inliner { files, kept: &|_| None, left: 0, adapt, pictures, dark, depth: 0 }.css(&adapt::decode(&data), &join("", name)).into_bytes()
        }
        "text/javascript" => match std::str::from_utf8(&data).map(script::jumps) {
            Ok(std::borrow::Cow::Owned(js)) => js.into_bytes(),
            _ => data,
        },
        _ if pictures => dark_picture(name, data),
        _ => data,
    }
}

/// A drawing in dark ink gets light for the dark theme; other files stay.
fn dark_picture(name: &str, data: Vec<u8>) -> Vec<u8> {
    match mime(name) {
        "image/svg+xml" => adapt::svg(&String::from_utf8_lossy(&data), true).into_owned().into_bytes(),
        "image/png" | "image/gif" => ink::light(&data).into_owned(),
        _ => data,
    }
}

pub(crate) fn join(dir: &str, name: &str) -> String {
    let mut parts: Vec<&str> = if name.starts_with('/') { vec![] } else { dir.split('/').filter(|p| !p.is_empty()).collect() };
    for p in name.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_drawings_may_stay() {
        let svg = b"<svg><path/></svg>".to_vec();
        let page = |pictures| {
            let look = Look { dark: true, pictures, ..Look::default() };
            page("mdx", &["<svg><path/></svg><img src=\"data:image/svg+xml,%3Csvg%3E%3C/svg%3E\"><img src=\"a.svg\"><font color=\"black\">".into()], &look, Files::Embedded(&|_| Some(svg.clone())), &|_| None)
        };
        let (light, same) = (page(true), page(false));
        // Text is adapted either way.
        assert!(light.contains("<font color=\"#dedede\">") && same.contains("<font color=\"#dedede\">"));
        assert!(!light.contains("<svg><path/></svg>") && same.contains("<svg><path/></svg><img src=\"data:image/svg+xml,%3Csvg%3E%3C/svg%3E\">"));
        assert_eq!(served("a.svg", svg.clone(), Adapt::Dark, false, true, "/"), svg);
        assert_ne!(served("a.svg", svg.clone(), Adapt::Dark, true, true, "/"), svg);
        assert!(!Look { dark: true, colors: 0, ..Look::default() }.light_pictures() && !Look::default().light_pictures());
    }

    fn inline(html: &str) -> String {
        let files = |n: &str| match n.trim_start_matches('/') {
            "a.png" | "i/b c.png" => Some(b"PNG".to_vec()),
            "css/s.css" => Some(b"p{background:url(../a.png)} q{src:url('http://x/y')}".to_vec()),
            "css/i.css" => Some(b"@charset \"utf-8\"; /* ; */ @import 's.css'; @import url(\"print.css\") print; @import \"i.css\"; b{c:d}".to_vec()),
            "css/print.css" => Some(b"i{j:k}".to_vec()),
            "j.js" => Some(b"let a='</script>'".to_vec()),
            _ => None,
        };
        Inliner { files: Files::Embedded(&files), kept: &|u| u.ends_with("/k.png").then(|| "/kept".into()), left: EMBED_LIMIT, adapt: Adapt::No, pictures: false, dark: false, depth: 0 }.html(html)
    }

    #[test]
    fn long_pages_come_in_parts() {
        assert_eq!(in_parts("<p>short</p>".into()), "<p>short</p>");
        let page = format!("<!-- a --><script>1</script>\u{2028}{}", "<p>long</p>".repeat(40_000));
        let all = in_parts(page.clone());
        let text = all.rsplit_once("})(").unwrap().1.strip_suffix(")</script>").unwrap();
        assert!(!text.contains("</") && !text.contains("<!--") && !text.contains('\u{2028}'));
        assert_eq!(serde_json::from_str::<String>(&text.replace("\\!", "!")).unwrap(), page);
    }
    #[test]
    fn serves_resources() {
        let html = |adapt| Inliner { files: Files::Served("http://x", "/r/1/d/".into()), kept: &|_| None, left: 0, adapt, pictures: adapt == Adapt::Dark, dark: false, depth: 0 }
            .html("<link href='a b.css'><script src=j.js>x</script><img src='/i/é.png'><font color=black style='background:url(q.png)'>");
        let same = "<link rel=\"stylesheet\" href=\"/r/1/d/a%20b.css\"><script src=\"/r/1/d/j.js\"></script><img src=\"/r/1/d/i/%C3%A9.png\">";
        assert_eq!(html(Adapt::No), format!("{same}<font color=\"black\" style=\"background:url(/r/1/d/q.png)\">"));
        assert_eq!(html(Adapt::Dark), format!("{same}<font color=\"#dedede\" style=\"background:url(/r/1/d/q.png)\">"));
        assert_eq!(served("a.css", b"i{color:#000}".to_vec(), Adapt::Dark, true, true, "/"), b"i{color:#dedede}");
    }

    #[test]
    fn embeds_resources() {
        assert_eq!(inline("<img class=x src=a.png>"), "<img class=\"x\" src=\"data:image/png;base64,UE5H\">");
        assert_eq!(inline("<IMG SRC='/i/b%20c.png' />"), "<img SRC=\"data:image/png;base64,UE5H\">");
        assert_eq!(
            inline("<link rel=stylesheet href=\"css/s.css\">"),
            "<style>p{background:url(data:image/png;base64,UE5H)} q{src:url('http://x/y')}</style>"
        );
        assert_eq!(inline("<script src=\"j.js\"></script>x"), "<script>let a='<\\/script>'</script>x");
        assert_eq!(inline("<img src=\"no.png\">"), "<img src=\"missing:no.png\">");
    }

    #[test]
    fn style_sheets_find_their_files() {
        let sheet = |css: &str| String::from_utf8(served("css/a.css", css.into(), Adapt::No, false, false, "/f/")).unwrap();
        assert_eq!(sheet("a{b:url(x.png) URL( '/i/y (1).png' )}"), "a{b:url(/f/css/x.png) url(/f/i/y%20%281%29.png)}");
        assert_eq!(sheet("a{b:url(../../z.ttf?#iefix)}"), "a{b:url(/f/z.ttf)}");
        assert_eq!(sheet("@import \"b.css\" screen;a{}"), "@import url(/f/css/b.css) screen;a{}");
        // Pictures inside the sheet may have brackets.
        let picture = "a{b:url(\"data:image/svg+xml,<svg><g transform='rotate(45)'/></svg>\") red}";
        assert_eq!(sheet(picture), picture);
        let imported = inline("<link rel=stylesheet href=css/i.css>");
        assert!(imported.contains("p{background:url(data:") && imported.contains("@media  print{i{j:k}}") && imported.ends_with(" b{c:d}</style>"), "{imported}");
    }

    #[test]
    fn links_keep_their_conditions() {
        assert_eq!(inline("<link rel=stylesheet media=print href='css/print.css'>"), "<style media=\"print\">i{j:k}</style>");
        assert_eq!(inline("<style media='print'>a{}</style>"), "<style media=\"print\">a{}</style>");
        assert_eq!(inline("<link rel='alternate stylesheet' href='css/print.css'><link rel=icon href=a.png>"), "");
        assert_eq!(inline("<p style='background:url(&quot;a.png&quot;)'>"), "<p style=\"background:url(data:image/png;base64,UE5H)\">");
    }

    #[test]
    fn classes_of_the_dictionary_are_its_own() {
        let nothing = |_: &str| None;
        let page = |format| page(format, &[], &Look::default(), Files::Embedded(&nothing), &|_| None);
        assert!(page("DSL").contains(".opt{display:none}") && page("DSL").contains(" data-markup"));
        assert!(!page("MDX").contains(".opt{display:none}") && !page("MDX").contains(" data-markup"));
        let look = Look { dark: true, css: "@media (prefers-color-scheme:dark){a{b:c}}".into(), ..Look::default() };
        assert!(super::page("MDX", &[], &look, Files::Embedded(&nothing), &|_| None).contains("@media (min-width:0){a{b:c}}"));
    }

    #[test]
    fn no_shadows_from_text() {
        assert_eq!(without_shadows("я<template ShadowRootMode=open>x"), "я<template data-shadow=open>x");
        assert_eq!(without_shadows("a.shadowRoot"), "a.shadowRoot");
    }

    #[test]
    fn scripts_of_the_user() {
        let nothing = |_: &str| None;
        let page = |js: &[&str]| {
            let look = Look { js: js.iter().map(|s| s.to_string()).collect(), ..Look::default() };
            super::page("MDX", &["x".into()], &look, Files::Embedded(&nothing), &|_| None)
        };
        assert_eq!(page(&[]), page(&[" "]));
        assert!(!page(&[]).contains("sourceURL"));
        let two = page(&["a<b", "c"]);
        let above = two.split("<script>\na<b").next().unwrap().matches('\n').count() + 1;
        let own = |above| format!("\n//# sourceURL=user-{above}.js\n</script>");
        assert!(two.ends_with(&format!("x</article><script>\na<b{}<script>\nc{}</body></html>", own(above), own(above + 4 - 1))), "{two}");
        assert!(page(&["'</SCRIPT><!--ё'"]).contains("<script>\n'<\\/SCRIPT><\\!--ё'"));
    }

    #[test]
    fn scripts_follow_links_through_the_app() {
        assert_eq!(inline("<b onclick=\"location.href='entry://x'\">"), "<b onclick=\"notadictPlace.href='entry://x'\">");
        assert_eq!(inline("<script>location.assign(a)</script>"), "<script>notadictPlace.assign(a)</script>");
        assert_eq!(served("a.js", b"top.location = a".to_vec(), Adapt::No, false, false, "/"), b"notadictPlace.href = a");
        assert_eq!(served("a.js", b"\xff location.href = a".to_vec(), Adapt::No, false, false, "/"), b"\xff location.href = a");
    }

    #[test]
    fn leaves_the_rest_alone() {
        for s in [
            "a < b and <b>bold</b>", "<a href=\"entry://x#y\">x</a>", "<script>if (a<b) '<img src=q>'</script>",
            "<img src=\"data:image/png;base64,AA\">", "2 <", "<p title=\"a>b\">x</p>", "жизнь <i>ё</i>",
        ] {
            assert_eq!(inline(s), s);
        }
    }

    #[test]
    fn pictures_on_sites() {
        let html = "<img src=\"//u.org/a.png?x=1&amp;y=2\"><IMG src='http://u.org/b.svg#z'><img src=c.png><img src=//u.org/a.png?x=1&y=2>\
                    <!-- <img src=//u.org/d.png> --><script>'<img src=//u.org/e.png>'</script><img src=https://192.168.0.1/f.png>\
                    <img src=https://router/g.png><img src=https://me@u.org/h.png><video src=//u.org/i.mp4>";
        assert_eq!(remote_pictures(html), ["https://u.org/a.png?x=1&y=2", "https://u.org/b.svg"]);
        // Those that were loaded are shown, the others have a place of the right size.
        assert_eq!(inline("<img src=\"//u.org/k.png\">"), "<img src=\"/kept\">");
        let place = |w, h, url: &str| format!("src=\"data:image/svg+xml,&lt;svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}'/&gt;\" data-notadict-far=\"https://u.org/{url}\"");
        assert_eq!(inline("<img src=//u.org/a.png?x&amp;y width=30 height=20>"), format!("<img {} width=\"30\" height=\"20\">", place(30, 20, "a.png?x&amp;y")));
        assert_eq!(inline("<img src=//u.org/250px-a.png>"), format!("<img {}>", place(250, 166, "250px-a.png")));
        assert_eq!(inline("<video src=\"//u.org/k.png\">"), "<video src=\"//u.org/k.png\">");
        assert_eq!(picture_mime(b"<?xml version='1.0'?>\n<svg/>"), Some("image/svg+xml"));
        assert_eq!(picture_mime(b"<!doctype html><p>no such page"), None);
    }

    #[test]
    fn sounds_on_sites() {
        // Wiktionary: Russian, English and German.
        let ru = "<audio id=\"p\" controls=\"\"><source src=\"//upload.wikimedia.org/t/%28a%29.wav.ogg\" type=\"audio/ogg; codecs=&quot;vorbis&quot;\" />\
                  <source src=\"//upload.wikimedia.org/t/%28a%29.wav.mp3\" type=\"audio/mpeg\" /></audio>";
        let en = "<audio controls><source src=\"http://u.org/b.ogg\" type='audio/ogg; codecs=\"vorbis\"'></source></audio>";
        let de = "<a href=\"http://upload.wikimedia.org/c/De-c.ogg\" class=\"internal\">c</a>";
        let rest = "<a href=\"http://u.org/d.ogg\">d</a><a href=\"http://de.wiktionary.org/wiki/Datei:De-c.ogg\">Info</a>\
                    <audio src=\"e.mp3\"></audio><audio><source src=\"//u.org/f.mp3\">";
        let urls = ["https://upload.wikimedia.org/t/%28a%29.wav.mp3", "https://u.org/b.ogg", "https://upload.wikimedia.org/c/De-c.ogg"];
        assert_eq!(remote_sounds(&format!("{ru}{en}{de}{ru}{rest}")), urls);
        let button = |url| format!("<button type=\"button\" aria-label=\"▶\" data-notadict-sound=\"{url}\"></button>");
        assert_eq!(inline(&format!("{ru}(x){en}")), format!("{}(x){}", button(urls[0]), button(urls[1])));
        assert_eq!(inline(de), format!("<a data-notadict-sound=\"{}\" {}", urls[2], &de[3..]));
        assert!(!inline(rest).contains("data-notadict-sound"));
        assert_eq!(sound_mime(b"\xff\xfb\x90"), Some("audio/mpeg"));
        assert_eq!(sound_mime(b"\xff\xd8\xff"), None);
        assert_eq!(sound_mime(b"<!doctype html>"), None);
    }

    #[test]
    fn names() {
        assert_eq!(local_name("file://a%20b.jpg?x").as_deref(), Some("a b.jpg"));
        assert_eq!(local_name("sound://us/a.mp3").as_deref(), Some("us/a.mp3"));
        assert_eq!(local_name("https://x/y.css"), None);
        assert_eq!(local_name("//x/y.css"), None);
        assert_eq!(join("css/a", "../f.ttf"), "css/f.ttf");
    }
}
