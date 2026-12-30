//! Why a word is in the list of another one: what other languages have for both. For trials, with the knob `why`.

use super::*;

/// So many words of a list are explained.
pub(super) const SHOWN: usize = 24;
/// So many reasons are told for each.
const REASONS: usize = 20;
/// So many texts of a word are looked at in each language, those that most dictionaries have.
const TEXTS: usize = 12;
/// More words than that have a text that says little of them.
const CROWD: usize = 40;

/// A text that stands for a word: how rare it is, and how many dictionaries have it.
struct Stands {
    text: u64,
    rare: f32,
    many: usize,
}
/// What a language has for two words: one text that both have, or two that are akin there.
struct Reason {
    much: f32,
    lang: usize,
    texts: [u64; 2],
    many: usize,
}

/// How likely the words of two texts are akin in their own language.
fn kin(kins: &[(u64, u64, f32)], a: u64, b: u64) -> f32 {
    let key = (a.min(b), a.max(b));
    kins.binary_search_by(|k| (k.0, k.1).cmp(&key)).map_or(0.0, |i| kins[i].2)
}

impl Engine {
    /// `pairs`: a word that is asked for and one of its list. Lines with both, a language, what stands for the first one
    /// and for the second one there, and how many dictionaries say so. What says the most comes first.
    pub(super) fn reasons(&self, r: &Ready, lang: &str, akin: &HashMap<&str, Akin>, dicts: &[Of], pairs: &[(u32, u32)], threads: usize) -> String {
        let names: Vec<&str> = r.all.iter().map(|a| &a.to[..]).filter(|l| !l.is_empty() && *l != lang).collect::<BTreeSet<_>>().into_iter().collect();
        let number = |l: &str| names.binary_search(&l).ok();
        let wanted: HashSet<u32> = pairs.iter().flat_map(|p| [p.0, p.1]).collect();
        let mut found: Vec<(u32, usize, u64, f32)> = gather(share(threads, r.all.len(), 1, Vec::new, |out, i| {
            let a = &r.all[i];
            let Some(to) = number(&a.to).filter(|_| a.weight >= COUNTS) else { return };
            let words = a.voice.seen.iter().map(|x| x.count_ones()).sum::<u32>() as f32;
            for g in a.voice.facts.chunk_by(|x, y| text_of(*x) == text_of(*y)).filter(|g| g.len() <= CROWD) {
                let rare = (words / g.len() as f32).ln();
                out.extend(g.iter().map(|f| net::word_of(*f)).filter(|w| wanted.contains(w)).map(|w| (w, to, text_of(g[0]), rare)));
            }
        }));
        found.sort_unstable_by_key(|x| (x.0, x.1, x.2));
        let mut called: HashMap<(u32, usize), Vec<Stands>> = HashMap::new();
        for same in found.chunk_by(|x, y| (x.0, x.1, x.2) == (y.0, y.1, y.2)) {
            let rare = same.iter().map(|x| x.3).sum::<f32>() / same.len() as f32;
            called.entry((same[0].0, same[0].1)).or_default().push(Stands { text: same[0].2, rare, many: same.len() });
        }
        for all in called.values_mut() {
            all.sort_by(|x, y| y.many.cmp(&x.many).then(y.rare.total_cmp(&x.rare)));
            all.truncate(TEXTS);
        }
        let reasons: Vec<Vec<Reason>> = each(threads, pairs.len(), |i| {
            let (w, c) = pairs[i];
            let mut all = Vec::new();
            for (l, name) in names.iter().enumerate() {
                let (Some(one), Some(other)) = (called.get(&(w, l)), called.get(&(c, l))) else { continue };
                let kins = akin.get(name).map_or(&[][..], |a| &a.said[..]);
                // The best one of each kind.
                let mut best: [Option<Reason>; 2] = [None, None];
                for (x, y) in one.iter().flat_map(|x| other.iter().map(move |y| (x, y))) {
                    let same = x.text == y.text;
                    let part = if same { 1.0 } else { kin(kins, x.text, y.text) };
                    let many = x.many.min(y.many);
                    let much = part * x.rare.min(y.rare) * (1.0 + (many as f32).ln());
                    let best = &mut best[same as usize];
                    if much > best.as_ref().map_or(0.0, |b| b.much) {
                        *best = Some(Reason { much, lang: l, texts: [x.text, y.text], many });
                    }
                }
                all.extend(best.into_iter().flatten());
            }
            all.sort_by(|x: &Reason, y| y.much.total_cmp(&x.much));
            all
        });

        // The files know the texts by their hashes only, but most of them are headwords somewhere.
        let needed: HashSet<(usize, u64)> = reasons.iter().flatten().flat_map(|r| r.texts.map(|t| (r.lang, t))).collect();
        let mut written: Vec<((usize, u64), String)> = gather(share(threads, dicts.len(), 1, Vec::new, |out, i| {
            let Some(l) = number(&dicts[i].from) else { return };
            // What a file that cannot be read further has told so far is right.
            let _ = dicts[i].live.words().walk(0, |n, e| {
                let key = (l, text(Space::Said, bare(e.fold)));
                if needed.contains(&key) && dicts[i].has(n) {
                    out.push((key, e.word.to_string()));
                }
                true
            });
        }));
        written.sort_unstable();
        let as_most: HashMap<(usize, u64), &str> = written.chunk_by(|x, y| x.0 == y.0).filter_map(|all| {
            let most = all.chunk_by(|x, y| x.1 == y.1).max_by_key(|g| g.len())?;
            Some((most[0].0, &most[0].1[..]))
        }).collect();
        let mut lines = String::new();
        for ((w, c), all) in pairs.iter().zip(&reasons) {
            let told = all.iter().filter_map(|r| Some((r, *as_most.get(&(r.lang, r.texts[0]))?, *as_most.get(&(r.lang, r.texts[1]))?)));
            for (why, one, other) in told.take(REASONS) {
                let _ = writeln!(lines, "{}\t{}\t{}\t{one}\t{other}\t{}", r.tongue.text(*w), r.tongue.text(*c), names[why.lang], why.many);
            }
        }
        lines
    }
}
