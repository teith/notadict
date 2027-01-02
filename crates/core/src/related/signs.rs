//! The Chinese roots of Korean and Vietnamese words.
//!
//! Most words of these languages come from Chinese and are written with letters today, so roots that have nothing to do with each other
//! look the same: 전화 (a telephone), 전용 (for one's own use) and 전시 (an exhibition) begin with 電, 專 and 展. Many dictionaries tell the
//! signs beside the headword, each in a way of its own, "전화 [電話]", "전화(電話)", and those that translate into Chinese or Japanese
//! have them as translations. So nothing is asked of how that looks: all signs at the beginning of an article are taken that belong to the
//! syllables of its headword, and a sign belongs to a syllable when the book has the two together again and again. 電 is 전 wherever it
//! stands, while 人 for 사람 (a human) only translates it: that sign is 인 in all other words.
//!
//! What comes out is kept as other origins are, see [`super::origins`]: each sign is one. And it is a hard bar, see [`guard`]: whoever knows
//! that the one 전 is 電 and the other one 專 does not ask what else the two words have in common.

use super::{
    origins::{Mark, Marks},
    shared::{is_han, is_syllable, lists, Tongue, SIGN},
    syllables,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// So much of an article is looked at, in characters: pronunciation may stand before the signs.
const NEAR: usize = 120;
/// So many groups of signs of one article.
const GROUPS: usize = 6;
/// A sign has a syllable in this part of its words at least, and in so many of them. Some have two: 女 is 녀, and 여 at the beginning of a word.
const PART: f32 = 0.15;
const LEAST: u32 = 3;
/// How sure it is that a word with such a sign is of that root.
const RATE: f32 = 0.95;

/// Whether words of a language are written so.
pub fn speaks(lang: &str) -> bool {
    matches!(lang, "ko" | "kor") || syllables::apart(lang)
}

type Syllable = [u16; SIGN];
/// The syllables of a word as the webs have it, if it consists of nothing else.
fn syllables_of(word: &[u16]) -> Option<Vec<Syllable>> {
    let all: Vec<Syllable> = word.chunks(SIGN).map_while(|s| s.try_into().ok()).collect();
    (!all.is_empty() && word.len() % SIGN == 0 && word.iter().all(|c| is_syllable(*c) || syllables::is_unit(*c))).then_some(all)
}

/// A headword and the signs that stand near it.
pub struct Near {
    /// As the files of origins have it.
    head: Box<str>,
    word: Vec<Syllable>,
    groups: Vec<Box<str>>,
}
impl Near {
    /// `word`: the headword as the webs have it, `head`: as the files do, `raw`: as it is written, which may be with its signs.
    pub fn new(word: &[u16], head: &str, raw: &str, text: &str) -> Option<Near> {
        let word = syllables_of(word)?;
        let near = text.char_indices().nth(NEAR).map_or(text, |(at, _)| &text[..at]);
        let han = |c: char| u16::try_from(c as u32).is_ok_and(is_han);
        let mut groups: Vec<Box<str>> = Vec::new();
        for group in raw.split(|c| !han(c)).chain(near.split(|c| !han(c))) {
            let long = group.chars().count();
            if long > 0 && long <= word.len() && groups.len() < GROUPS && !groups.iter().any(|g| **g == *group) {
                groups.push(group.into());
            }
        }
        (!groups.is_empty()).then(|| Near { head: head.into(), word, groups })
    }
}

/// What a dictionary states with all of these.
pub fn marks(all: &[Near]) -> Marks {
    // Which syllable each sign has, by those that have as many of the ones as of the others.
    let mut met: HashMap<(char, Syllable), u32> = HashMap::new();
    let mut many: HashMap<char, u32> = HashMap::new();
    for n in all {
        for (c, s) in n.groups.iter().filter(|g| g.chars().count() == n.word.len()).take(1).flat_map(|g| g.chars().zip(&n.word)) {
            *met.entry((c, *s)).or_default() += 1;
            *many.entry(c).or_default() += 1;
        }
    }
    // None for a sign that says nothing: it stands nowhere else.
    let belongs = |c: char, s: &Syllable| {
        let (with, all) = (met.get(&(c, *s)).copied().unwrap_or(0), many.get(&c).copied().unwrap_or(0));
        if all < LEAST { None } else { Some(with >= LEAST.min(all) && with as f32 >= PART * all as f32) }
    };
    let mut told: BTreeMap<&str, Vec<char>> = BTreeMap::new();
    for n in all {
        for g in &n.groups {
            let signs: Vec<char> = g.chars().collect();
            let fits = n.word.windows(signs.len()).any(|part| {
                let all: Vec<Option<bool>> = signs.iter().zip(part).map(|(c, s)| belongs(*c, s)).collect();
                let known = all.iter().flatten().count();
                all.iter().flatten().all(|x| *x) && known > 0 && known * 2 >= all.len()
            });
            if fits {
                let own = told.entry(&n.head).or_default();
                signs.into_iter().for_each(|c| if !own.contains(&c) { own.push(c) });
            }
        }
    }
    let mut out = Marks { best: if told.is_empty() { 0.0 } else { RATE }, ..Marks::default() };
    for (head, signs) in told {
        let of = out.heads.id(head);
        for c in signs {
            let item = out.names.id(c.encode_utf8(&mut [0; 4]));
            out.all.push(Mark { of, item, rate: RATE, place: 0 });
        }
    }
    out
}

/// A sign of a word: its place among the syllables, its number, which dictionaries use it, a bit for each, and which part of the words with
/// that syllable have it there, up to 255.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Sign {
    pub at: u8,
    pub of: u16,
    pub books: u16,
    pub part: u8,
}
/// Signs of two dictionaries are one written in two ways, 國 and 国, if so many words have the one here and the other there, and such a part
/// of those of the rarer one.
const SAME: (u32, f32) = (3, 0.3);
/// In one dictionary they are two, unless the rarer one never comes without the other, in so many words.
const PAIRED: (u32, f32) = (20, 0.9);

/// The signs of the words of a language, as far as its dictionaries tell them.
#[derive(Default)]
pub struct Roots {
    at: Vec<u32>,
    all: Vec<Sign>,
}
impl Roots {
    /// `told`: for each dictionary words with the signs that it has for them.
    pub fn find(t: &Tongue, told: Vec<Vec<(u32, char)>>, threads: usize) -> Roots {
        let told: Vec<Vec<(u32, char)>> = told.into_iter().filter(|b| !b.is_empty()).collect();
        let mut books: HashMap<char, u16> = HashMap::new();
        let mut words: BTreeMap<u32, BTreeMap<char, u16>> = BTreeMap::new();
        for (i, book) in told.iter().enumerate() {
            for (w, c) in book {
                *books.entry(*c).or_default() |= 1 << (i % 16);
                *words.entry(*w).or_default().entry(*c).or_default() |= 1 << (i % 16);
            }
        }
        drop(told);
        let words: Vec<(u32, Vec<Syllable>, BTreeMap<char, u16>)> = words.into_iter().filter_map(|(w, signs)| Some((w, syllables_of(t.words.get(w as usize))?, signs))).collect();
        // Which place each sign has: that of the syllable that it is met with most.
        let (mut met, mut many): (HashMap<(char, Syllable), u32>, HashMap<char, u32>) = Default::default();
        for (_, word, signs) in &words {
            let once: BTreeSet<&Syllable> = word.iter().collect();
            for c in signs.keys() {
                *many.entry(*c).or_default() += 1;
                once.iter().for_each(|s| *met.entry((*c, **s)).or_default() += 1);
            }
        }
        let placed: Vec<Vec<(u8, char, u16)>> = words.iter().map(|(_, word, signs)| {
            let mut out = Vec::new();
            for (c, by) in signs {
                let with = |s: &Syllable| met[&(*c, *s)];
                let (best, all) = (word.iter().map(with).max().unwrap_or(0), many[c]);
                let own: BTreeSet<&Syllable> = word.iter().filter(|s| with(s) == best).collect();
                // With as much for one syllable as for another it is not known which it is.
                if best >= LEAST.min(all) && best as f32 >= PART * all as f32 && own.len() == 1 {
                    out.extend(word.iter().enumerate().filter(|s| own.contains(s.1)).map(|s| (s.0 as u8, *c, *by)));
                }
            }
            out
        }).collect();
        // Two signs for one syllable of a word are two words that sound alike, or one sign that two dictionaries write in two ways.
        let mut both: BTreeMap<(char, char), [u32; 2]> = BTreeMap::new();
        for own in &placed {
            for (i, a) in own.iter().enumerate() {
                for b in own[i + 1..].iter().filter(|b| b.0 == a.0) {
                    both.entry((a.1.min(b.1), a.1.max(b.1))).or_default()[(a.2 & b.2 != 0) as usize] += 1;
                }
            }
        }
        let mut signs: Vec<char> = many.keys().copied().collect();
        signs.sort_unstable();
        let place = |c: char| signs.binary_search(&c).unwrap();
        let mut of: Vec<usize> = (0..signs.len()).collect();
        fn top(of: &[usize], mut i: usize) -> usize {
            while of[i] != i {
                i = of[i];
            }
            i
        }
        for ((a, b), [two, one]) in both {
            let rarer = many[&a].min(many[&b]) as f32;
            let (n, least) = if books[&a] & books[&b] == 0 { (two, SAME) } else { (one, PAIRED) };
            if n >= least.0 && n as f32 >= least.1 * rarer {
                let [a, b] = [a, b].map(|c| top(&of, place(c)));
                of[a.max(b)] = a.min(b);
            }
        }
        // Those that are one are used by all who use one of them.
        let mut used = vec![0u16; signs.len()];
        books.iter().filter(|b| many.contains_key(b.0)).for_each(|(c, by)| used[top(&of, place(*c))] |= by);
        let sign = |at: u8, c: char| {
            let n = top(&of, place(c));
            Sign { at, of: n.min(u16::MAX as usize) as u16, books: used[n], part: 0 }
        };
        let mut known: HashMap<u32, Vec<Sign>> = HashMap::new();
        // How many words have each sign for a syllable.
        let mut stands: HashMap<Syllable, HashMap<u16, u32>> = HashMap::new();
        for (own, (w, word, _)) in placed.iter().zip(&words) {
            let mut own: Vec<Sign> = own.iter().map(|(at, c, _)| sign(*at, *c)).collect();
            own.sort_unstable();
            own.dedup();
            own.iter().for_each(|s| *stands.entry(word[s.at as usize]).or_default().entry(s.of).or_default() += 1);
            if !own.is_empty() {
                known.insert(*w, own);
            }
        }
        if known.is_empty() {
            return Roots::default();
        }
        for (w, own) in &mut known {
            let word = t.words.get(*w as usize);
            for s in own {
                let signs = &stands[&word[s.at as usize * SIGN..(s.at as usize + 1) * SIGN]];
                s.part = (255 * signs[&s.of] / signs.values().sum::<u32>()) as u8;
            }
        }
        let (at, all) = lists(threads, t.words.len(), || (), |_, w, out: &mut Vec<Sign>| {
            let word = t.words.get(w);
            let (from, n) = (out.len(), syllables_of(word).map_or(0, |s| s.len()));
            out.extend(known.get(&(w as u32)).into_iter().flatten());
            let told = |out: &[Sign], at: usize| out.iter().any(|s| s.at as usize == at);
            // A word inside of it has the same ones: 전화기 is a 기 for 전화. The longer it is the less it is there by chance. But where that is
            // two words, as 복수 is 複數 and 復讐, nobody knows which one is meant.
            for long in (2..n).rev() {
                for i in 0..=n - long {
                    if (i..i + long).all(|at| told(&out[from..], at)) {
                        continue;
                    }
                    let Some(own) = t.find(&word[i * SIGN..(i + long) * SIGN]).and_then(|w| known.get(&w)) else { continue };
                    let one = |s: &&Sign| own.iter().filter(|o| o.at == s.at).count() == 1;
                    let new: Vec<Sign> = own.iter().filter(one).map(|s| Sign { at: s.at + i as u8, ..*s }).filter(|s| !told(&out[from..], s.at as usize)).collect();
                    out.extend(new);
                }
            }
            out[from..].sort_unstable();
        });
        Roots { at, all }
    }
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
    /// How many words have a sign.
    pub fn len(&self) -> usize {
        self.at.windows(2).filter(|w| w[0] < w[1]).count()
    }
    pub fn of(&self, w: u32) -> &[Sign] {
        self.at.get(w as usize..w as usize + 2).map_or(&[], |a| &self.all[a[0] as usize..a[1] as usize])
    }
}

/// How likely two words are akin once it is asked which signs the syllables stand for that both have, each word given with its signs. One that
/// both have is known to the trees as any origin is. Two different ones are two roots, however much else speaks for the words. And one syllable
/// of which only the sign of the one word is told is never enough to be sure: many words with other signs sound like that, and so do some that
/// are no Chinese ones at all.
pub fn guard(p: f32, (a, x): (&[u16], &[Sign]), (b, y): (&[u16], &[Sign])) -> f32 {
    /// So much the odds go down with two different signs, and so likely the others are at most.
    const LESS: f32 = 40.0;
    const MOST: f32 = 0.94;
    if x.is_empty() && y.is_empty() || x.iter().any(|s| y.iter().any(|o| o.of == s.of)) {
        return p;
    }
    let (mut shared, mut two, mut most) = (0u32, !x.is_empty() && !y.is_empty(), None);
    for (i, s) in a.chunks(SIGN).enumerate().take(32) {
        for j in b.chunks(SIGN).enumerate().filter(|o| o.1 == s).map(|o| o.0) {
            let [x, y] = [(x, i), (y, j)].map(|(of, at)| of.iter().filter(move |s| s.at as usize == at));
            let known = [x.clone().next().is_some(), y.clone().next().is_some()];
            // Of 国 in one book and 會 in another one nobody knows whether they are the same: only who uses both tells them apart.
            let differ = known == [true; 2] && x.clone().all(|s| y.clone().all(|o| s.books & o.books != 0));
            // With nothing in common at all two words of signs are two roots as well.
            two = differ || two && shared > 0;
            shared |= 1 << i;
            if known[0] != known[1] {
                most = Some(x.chain(y).map(|s| s.part).max().unwrap_or(0) as f32 / 255.0);
            }
        }
    }
    if two {
        return p / (p + (1.0 - p) * LESS);
    }
    most.filter(|_| shared.count_ones() == 1 && a.len().min(b.len()) > SIGN).map_or(p, |most| p.min(most).min(MOST))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fold, related::{family::Words, shared::{letters, plain}}};

    #[test]
    fn signs_that_belong_to_syllables() {
        let book = [
            ("전화", "전화 [電話] a telephone"), ("전기", "전기(電氣) electricity"), ("전차", "전차 電車 a tram"), ("통화", "통화 [通話] a call"), ("대화", "[大話] big words"),
            ("전용", "전용 [專用] for one's own use"), ("전문", "[專門] a speciality"), ("전공", "[專攻] a major"), ("이용", "[利用] use"), ("사용", "[使用] use"), ("화가", "[畫家] a painter"),
            // Only a part of the word has signs, and the book does not tell them wherever it could.
            ("전화하다", "전화하다 [電話--] to telephone"), ("전화기", "a telephone"),
            // A translation, and a sign that stands nowhere else.
            ("사람", "사람 人間 a human"), ("인간", "[人間] a human"), ("인구", "[人口] population"), ("인류", "[人類] mankind"), ("시간", "[時間] time"), ("공간", "[空間] space"),
        ];
        let all: Vec<Near> = book.iter().filter_map(|(w, text)| {
            let word = letters(&fold(w)).unwrap();
            Near::new(&word, &plain(&word), w, text)
        }).collect();
        let m = marks(&all);
        let of = |w: &str| {
            let head = plain(&letters(&fold(w)).unwrap());
            m.all.iter().filter(|x| m.heads.get(x.of) == head).map(|x| m.names.get(x.item)).collect::<String>()
        };
        assert_eq!([of("전화"), of("전화하다"), of("전용"), of("통화"), of("인간")], ["電話", "電話", "專用", "通話", "人間"]);
        assert_eq!([of("사람"), of("전화기")], ["", ""]);
        assert!(marks(&[]).all.is_empty());
    }
    #[test]
    fn two_signs_are_two_roots() {
        let words = ["전화", "전화기", "전용", "전시", "전시회", "사전", "통화", "대전", "전나무", "나무", "전기", "전자", "전문", "전공", "국가", "외국", "국민", "애국", "강", "강도", "강변", "고전", "학자", "학생", "대학", "과학", "학문"];
        let mut all: Vec<Vec<u16>> = words.iter().map(|w| letters(&fold(w)).unwrap()).collect();
        all.sort();
        let mut list = Words::default();
        all.iter().for_each(|w| _ = list.push(w));
        let t = Tongue::new(list, vec![1; words.len()], 1, 1);
        let id = |w: &str| t.find(&letters(&fold(w)).unwrap()).unwrap();
        let told = [
            ("전화", "電話"), ("통화", "通話"), ("전용", "專用"), ("전시", "展示戰時"), ("사전", "辭典"), ("고전", "古典"), ("대전", "大戰"), ("전기", "電氣"), ("전자", "電子"), ("전문", "專門"), ("전공", "專攻"),
            ("국가", "國家"), ("외국", "外國"), ("국민", "國民"), ("강도", "强盜"), ("강변", "江邊"), ("과학", "科學"), ("학문", "學問"),
        ];
        // This one writes some signs in a way of its own. Of 学 nobody knows what it is in the other one.
        let other = [("국가", "国家"), ("외국", "外国"), ("국민", "国民"), ("애국", "爱国"), ("학자", "学者"), ("학생", "学生"), ("대학", "大学")];
        let of = |all: &[(&str, &str)]| all.iter().flat_map(|(w, signs)| signs.chars().map(|c| (id(w), c)).collect::<Vec<_>>()).collect::<Vec<_>>();
        let roots = Roots::find(&t, vec![of(&told), of(&other)], 1);
        let to = |a: &str, b: &str| {
            let of = |w: &str| (t.words.get(id(w) as usize), roots.of(id(w)));
            let p = guard(0.96, of(a), of(b));
            assert_eq!(p, guard(0.96, of(b), of(a)));
            if p == 0.96 { "one" } else if (p - 0.375).abs() < 0.001 { "two" } else { "open" }
        };
        // 電 and 電, also where it is only known of a word inside. Then 電 and 專.
        assert_eq!([to("전화", "전기"), to("전화기", "전자"), to("전화", "통화")], ["one"; 3]);
        assert_eq!([to("전화", "전용"), to("전화기", "전용"), to("전화", "사전")], ["two"; 3]);
        // Of two words that are written alike one has the sign.
        assert_eq!([to("전시", "대전"), to("전시회", "대전"), to("전시", "전용")], ["one", "one", "two"]);
        assert_eq!([to("애국", "외국"), to("국가", "애국")], ["one"; 2]);
        assert_eq!([to("과학", "학자"), to("대학", "학문"), to("학생", "학자")], ["one"; 3]);
        // Nobody tells what 전 is in the name of a tree, and it may be anything. Those of which nobody tells anything stay what they are.
        assert_eq!([to("전나무", "전화"), to("전나무", "나무"), to("강", "강도")], ["open", "one", "one"]);
        assert!(Roots::find(&t, vec![], 1).is_empty() && roots.len() == 22);
    }
    #[test]
    fn syllables_of_vietnamese() {
        let of = |word: &str| letters(&syllables::signs(word).unwrap()).unwrap();
        let book = [("sinh viên", "生員 a student"), ("học sinh", "學生 a pupil"), ("sinh vật", "生物 a being"), ("động vật", "動物 an animal"), ("nhân vật", "人物 a figure"), ("vệ sinh", "衛生 hygiene"), ("nhà", "家 a house")];
        let all: Vec<Near> = book.iter().filter_map(|(w, text)| Near::new(&of(w), w, w, text)).collect();
        let m = marks(&all);
        let names = |w: &str| m.all.iter().filter(|x| m.heads.get(x.of) == w).map(|x| m.names.get(x.item)).collect::<String>();
        assert_eq!([names("học sinh"), names("sinh vật"), names("nhà")], ["學生", "生物", ""]);
        assert!(speaks("vi") && speaks("ko") && !speaks("ja"));
    }
}
