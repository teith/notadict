//! Scripts of dictionaries follow links by themselves: `location.href = 'entry://word'`.
//! Programs for dictionaries catch such addresses, a web view shows an error in place of
//! the article. A page cannot replace its `location`, so it gets another name in scripts,
//! `notadictPlace`, which frame.js defines.

use std::borrow::Cow;

const WORD: &str = "location";
const PLACE: &str = "notadictPlace";

fn in_name(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '$')
}

/// Where `window.` or the like begins, when the text ends with it.
fn owner(before: &str) -> Option<usize> {
    let object = before.trim_end().strip_suffix('.')?.trim_end();
    ["window", "self", "top", "parent", "document", "globalThis"].iter().find_map(|name| {
        let rest = object.strip_suffix(name)?;
        (!rest.ends_with(|c| in_name(c) || c == '.')).then_some(rest.len())
    })
}

/// `= value`, but neither a comparison nor an arrow.
fn assigned(s: &str) -> Option<&str> {
    s.trim_start().strip_prefix('=').filter(|v| !v.starts_with(['=', '>']))
}

/// Sends changes of the address through the app. Reading it stays as it is.
pub fn jumps(js: &str) -> Cow<'_, str> {
    let mut out = String::new();
    let (mut from, mut at) = (0, 0);
    while let Some(n) = js[at..].find(WORD) {
        let start = at + n;
        at = start + WORD.len();
        let (before, after) = (&js[from..start], &js[at..]);
        if after.starts_with(in_name) {
            continue;
        }
        let owner = owner(before);
        if owner.is_none() && before.ends_with(|c| in_name(c) || c == '.') {
            continue;
        }
        let member = after.trim_start().strip_prefix('.').map(str::trim_start);
        let name = match member {
            Some(m) => {
                if let Some(value) = m.strip_prefix("href").filter(|m| assigned(m).is_some()) {
                    at = js.len() - value.len();
                    ".href"
                } else if ["assign", "replace"].iter().any(|f| m.strip_prefix(f).is_some_and(|m| m.trim_start().starts_with('('))) {
                    ""
                } else {
                    continue;
                }
            }
            None => {
                let Some(value) = assigned(after) else { continue };
                // Without an owner it may be a variable, unless the value says what it is.
                let value = value.trim_start().trim_start_matches("&quot;").trim_start_matches("&#39;").trim_start_matches(['"', '\'', '`']);
                let declared = ["var", "let", "const"].iter().any(|d| before.trim_end().ends_with(d));
                if owner.is_none() && (declared || !["entry:", "bword:", "sound:"].iter().any(|s| value.starts_with(s))) {
                    continue;
                }
                ".href"
            }
        };
        out.push_str(&before[..owner.unwrap_or(before.len())]);
        out.push_str(PLACE);
        out.push_str(name);
        from = at;
    }
    if from == 0 {
        return js.into();
    }
    out.push_str(&js[from..]);
    out.into()
}

#[cfg(test)]
mod tests {
    use super::jumps;

    #[test]
    fn changes_of_the_address() {
        for (js, want) in [
            ("location.href='entry://a'", "notadictPlace.href='entry://a'"),
            ("x;window . location . href = b;y", "x;notadictPlace.href = b;y"),
            ("if(a)window.location=b.href", "if(a)notadictPlace.href=b.href"),
            ("location.replace(a);document.location.assign (b)", "notadictPlace.replace(a);notadictPlace.assign (b)"),
            ("location = \"entry://\" + w", "notadictPlace.href = \"entry://\" + w"),
            ("location=&quot;bword://a&quot;", "notadictPlace.href=&quot;bword://a&quot;"),
            ("ё=location.href;location.href='ё'", "ё=location.href;notadictPlace.href='ё'"),
        ] {
            assert_eq!(jumps(js), want);
        }
        for js in [
            "", "location", "a.location.href=b", "my.window.location=b", "location.href==b", "location.href.replace(a)", "location=>b",
            "var location='entry://a'", "let location = {}", "location=b", "relocation.href=a", "locations.href=a", "{location:b}",
            "location.hash='#a'", "location.reload()", "a=window.location", "window.location===b", "location.hrefs=1",
        ] {
            assert_eq!(jumps(js), js);
        }
    }
}
