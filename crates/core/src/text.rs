//! What a reader sees in an article, without its markup.

/// Tags that do not end a line.
const INLINE: &[&str] = &[
    "a", "abbr", "acronym", "b", "bdi", "bdo", "big", "cite", "code", "del", "dfn", "em", "font", "i", "img", "ins", "kbd", "mark", "q", "rp",
    "rt", "ruby", "s", "samp", "small", "span", "strike", "strong", "sub", "sup", "tt", "u", "var", "wbr",
];

/// Text of a page. Lines end where blocks do.
pub fn plain(html: &str) -> String {
    let mut out = String::with_capacity(html.len() / 2);
    let mut rest = html;
    loop {
        let at = memchr::memchr2(b'<', b'&', rest.as_bytes()).unwrap_or(rest.len());
        put(&mut out, &rest[..at]);
        rest = &rest[at..];
        if rest.is_empty() {
            break;
        }
        if let Some(tail) = rest.strip_prefix('&') {
            match entity(tail) {
                Some((c, tail)) => {
                    put(&mut out, c.encode_utf8(&mut [0; 4]));
                    rest = tail;
                }
                None => {
                    out.push('&');
                    rest = tail;
                }
            }
            continue;
        }
        if let Some(tail) = rest.strip_prefix("<!--") {
            rest = tail.split_once("-->").map_or("", |t| t.1);
            continue;
        }
        let tag = rest[1..].strip_prefix('/').unwrap_or(&rest[1..]);
        if !tag.starts_with(|c: char| c.is_ascii_alphabetic() || c == '!' || c == '?') {
            out.push('<');
            rest = &rest[1..];
            continue;
        }
        let name = &tag[..tag.bytes().position(|b| !b.is_ascii_alphanumeric()).unwrap_or(tag.len())];
        let is = |n: &&str| n.eq_ignore_ascii_case(name);
        let opens = !rest.starts_with("</");
        rest = memchr::memchr(b'>', rest.as_bytes()).map_or("", |i| &rest[i + 1..]);
        if ["script", "style", "title"].iter().any(is) {
            if !opens {
                continue;
            }
            let end = format!("</{name}");
            let low = rest.as_bytes().windows(end.len()).position(|w| w.eq_ignore_ascii_case(end.as_bytes()));
            rest = low.map_or("", |i| &rest[i..]);
        } else if !INLINE.iter().any(is) {
            while out.ends_with(' ') {
                out.pop();
            }
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
        }
    }
    out.truncate(out.trim_end().len());
    out
}

/// Runs of spaces are one space, as on the page.
fn put(out: &mut String, text: &str) {
    let bytes = text.as_bytes();
    // Nothing is copied yet from here on.
    let mut from = 0;
    let mut at = 0;
    while at < bytes.len() {
        let as_it_is = match bytes[at] {
            b' ' => at > from && bytes[at - 1] != b' ',
            // How other spaces and signs that nobody sees may begin.
            ..b' ' | 0x7f | 0xc2 | 0xe1..=0xe3 => false,
            _ => true,
        };
        if as_it_is {
            at += 1;
            continue;
        }
        out.push_str(&text[from..at]);
        let c = text[at..].chars().next().unwrap_or(' ');
        if c.is_whitespace() {
            if !out.is_empty() && !out.ends_with([' ', '\n']) {
                out.push(' ');
            }
        } else if !c.is_control() && c != '\u{ad}' {
            out.push(c);
        }
        at += c.len_utf8();
        from = at;
    }
    out.push_str(&text[from..]);
}

/// The character of `amp;…` and what follows it.
pub fn entity(s: &str) -> Option<(char, &str)> {
    let end = s.bytes().take(10).position(|b| b == b';')?;
    let name = &s[..end];
    let c = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" | "ensp" | "emsp" | "thinsp" => ' ',
        "shy" => '\u{ad}',
        "ndash" => '–',
        "mdash" => '—',
        "hellip" => '…',
        "laquo" => '«',
        "raquo" => '»',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "middot" => '·',
        "bull" => '•',
        "times" => '×',
        "deg" => '°',
        "eacute" => 'é',
        "egrave" => 'è',
        "agrave" => 'à',
        "ccedil" => 'ç',
        "auml" => 'ä',
        "ouml" => 'ö',
        "uuml" => 'ü',
        "szlig" => 'ß',
        "ntilde" => 'ñ',
        _ => {
            let n = name.strip_prefix('#')?;
            let n = match n.strip_prefix(['x', 'X']) {
                Some(h) => u32::from_str_radix(h, 16).ok()?,
                None => n.parse().ok()?,
            };
            char::from_u32(n)?
        }
    };
    Some((c, &s[end + 1..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pages_to_text() {
        for (html, text) in [
            ("<h3>run</h3>\n<p><b>r</b>un&nbsp;fast &amp; far<br>x</p>", "run\nrun fast & far\nx"),
            ("<style>a{}</style>a<script>if(a<b)</script> b<!-- c > d --> e", "a b e"),
            ("2 < 3 &bogus; &#1103;&#x44f;", "2 < 3 &bogus; яя"),
            ("<div>  <span> a </span> b", "a b"),
            ("a <unclosed", "a"),
        ] {
            assert_eq!(plain(html), text, "{html}");
        }
    }
}
