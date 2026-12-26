//! Search by a pattern: `*` any letters, `?` one letter, `[abc]`, `[a-c]`,
//! `[!abc]` one of these or none of these, `\*` the sign itself.

use crate::fold::fold;

enum Part {
    Text(char),
    One,
    Any,
    Set(bool, Vec<(char, char)>),
}

pub struct Mask {
    /// What every match begins with.
    pub start: String,
    /// The longest piece that every match has somewhere.
    pub piece: String,
    parts: Vec<Part>,
}

impl Mask {
    /// None when the text has no special signs.
    pub fn new(text: &str) -> Option<Mask> {
        let one = |c: char| fold(&c.to_string()).chars().next();
        let mut parts = Vec::new();
        let mut special = false;
        let mut it = text.trim().chars().peekable();
        while let Some(c) = it.next() {
            match c {
                '\\' => parts.extend(it.next().and_then(one).map(Part::Text)),
                '*' => parts.push(Part::Any),
                '?' => parts.push(Part::One),
                '[' if it.clone().any(|c| c == ']') => {
                    let not = it.next_if(|c| matches!(c, '!' | '^')).is_some();
                    let inside: Vec<char> = it.by_ref().take_while(|c| *c != ']').filter_map(|c| if c == '-' { Some(c) } else { one(c) }).collect();
                    let mut set = Vec::new();
                    let mut rest = &inside[..];
                    while let [a, tail @ ..] = rest {
                        rest = match tail {
                            ['-', b, tail @ ..] => {
                                set.push((*a, *b));
                                tail
                            }
                            _ => {
                                set.push((*a, *a));
                                tail
                            }
                        };
                    }
                    parts.push(Part::Set(not, set));
                }
                c if c.is_whitespace() || c == '-' => {
                    if !matches!(parts.last(), None | Some(Part::Text(' '))) {
                        parts.push(Part::Text(' '))
                    }
                }
                // Keys have no punctuation.
                c => parts.extend(one(c).filter(|c| c.is_alphanumeric()).map(Part::Text)),
            }
            special |= !matches!(parts.last(), None | Some(Part::Text(_)));
        }
        let text = |p: &Part| if let Part::Text(c) = p { Some(*c) } else { None };
        let start = parts.iter().map_while(text).collect();
        let piece = parts.split(|p| text(p).is_none()).map(|run| run.iter().filter_map(text).collect::<String>()).max_by_key(String::len);
        special.then_some(Mask { start, piece: piece.unwrap_or_default(), parts })
    }

    pub fn fits(&self, key: &str) -> bool {
        let (mut p, mut rest) = (0, key.chars());
        // Where to go on from when the last `*` has to take one letter more.
        let mut back = None;
        loop {
            let from = rest.clone();
            let ok = match (self.parts.get(p), rest.next()) {
                (None, None) => return true,
                (Some(Part::Any), _) => {
                    p += 1;
                    rest = from.clone();
                    back = Some((p, from));
                    continue;
                }
                (Some(Part::Text(a)), Some(b)) => *a == b,
                (Some(Part::One), Some(_)) => true,
                (Some(Part::Set(not, set)), Some(b)) => set.iter().any(|(x, y)| (*x..=*y).contains(&b)) != *not,
                _ => false,
            };
            if ok {
                p += 1;
                continue;
            }
            let Some((after, from)) = &mut back else { return false };
            if from.next().is_none() {
                return false;
            }
            (p, rest) = (*after, from.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn masks() {
        let fits = |m: &str, k: &str| Mask::new(m).unwrap().fits(k);
        assert!(Mask::new("plain, text").is_none());
        assert!(Mask::new("what\\?").is_none());
        assert!(fits("*ing", "running") && !fits("*ing", "rings"));
        assert!(fits("b?t", "bat") && !fits("b?t", "boat"));
        assert!(fits("b[ae]t", "bet") && !fits("b[!ae]t", "bet") && fits("[а-в]*", "вода"));
        assert!(fits("C*fé*s", "cafe cafes"));
        assert!(fits("hot *", "hot dog") && !fits("hot *", "hotel"));
        assert!(fits("a*b*c", "aXbXbXc"));
        assert!(fits("*?ing", "sing") && !fits("*?ing", "ing") && fits("*", "") && !fits("?*", ""));
        assert_eq!(Mask::new("Ход*").unwrap().start, "ход");
        let piece = |m: &str| Mask::new(m).unwrap().piece;
        assert_eq!([piece("a*Tion of*b"), piece("c?t"), piece("*[ab]?")], ["tion of", "t", ""].map(String::from));
        assert!(Mask::new("[abc").is_none());
    }
}
