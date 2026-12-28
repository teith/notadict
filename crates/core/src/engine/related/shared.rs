//! For experiments: words of one root as all dictionaries together show them, made of the files that each dictionary
//! has already. No article is read. See [`net`] and docs/SHARED.md.

use super::*;
use crate::related::{
    says::Says,
    shared::{self as net, done, fact, fill, gather, share, text_of, Far, Hint, Item, Keys, Kins, Masks, Pairs, Rows, Tongue, Trees, Voice},
};
use std::{collections::BTreeSet, fmt::Write as _, path::Path};

/// Dictionaries that say what others say count for less, and from here on not at all.
const COUNTS: f32 = 0.3;
/// From here on the first look believes in a pair, and a list has a word.
const FIRST: f32 = 0.1;
const LAST: f32 = 0.2;
/// Relatives of a word that are kept between the two looks, those that are put in order, and those that are written down.
const KEEP: usize = 150;
const LISTED: f32 = 200.0;
const WRITTEN: f32 = 100.0;
/// Relatives of a word, and how likely they are, that other languages are told of when a web is there.
const TOLD: usize = 16;
const LIKELY: f32 = 0.3;
const NONE: u32 = u32::MAX;

/// A dictionary, the languages it is of, and how much is given for what it says.
struct Of {
    info: Info,
    live: Arc<Live>,
    from: String,
    to: String,
    weight: f32,
    /// For trials: its articles stand with other words, so many entries away.
    shift: u32,
}
/// What a dictionary says of the words of a language; `own`: it is one of that language, not one that leads there.
struct Voiced {
    voice: Voice,
    weight: f32,
    to: String,
    own: bool,
}
struct Ready {
    tongue: Tongue,
    all: Vec<Voiced>,
}
/// Relatives in a language by the texts that stand for its words in dictionaries: as translations, and as relations.
struct Akin {
    said: Kins,
    named: Kins,
    /// All that `said` has, in order.
    texts: Vec<u64>,
}

/// 37 bits of the key of a text, as the files have them.
fn text(space: Space, fold: &str) -> u64 {
    ties::key(space, fold) >> 27
}
fn pair(a: u32, b: u32) -> u64 {
    (a.min(b) as u64) << 32 | a.max(b) as u64
}

/// The keys of the words of a phrase, as far as `inner` has them.
fn parts<'a>(phrase: &'a str, inner: &'a [u64]) -> impl Iterator<Item = u64> + 'a {
    let word = move |w: &&str| !inner.is_empty() && w.len() < phrase.len() && w.chars().count() >= SHORT && w.chars().all(char::is_alphabetic);
    phrase.split(' ').filter(word).map(|w| text(Space::Said, w)).filter(move |k| inner.binary_search(k).is_ok())
}

impl Engine {
    /// The words of a dictionary in order, and the hash of the word of each entry, 0 where it has none.
    fn single(&self, d: &Of) -> Option<(Words, Vec<u64>)> {
        let open = self.open_files(&d.info, &d.live)?;
        let index = d.live.words();
        let (mut words, mut all) = (Words::default(), vec![0u64; index.count as usize]);
        index.walk(0, |n, e| {
            if let Some(w) = letters(bare(e.fold)) {
                all[n as usize] = net::hashed(&w);
                if open.roots.mains.has(n) && (words.is_empty() || words.get(words.len() - 1) < &w[..]) {
                    words.push(&w);
                }
            }
            true
        }).ok()?;
        Some((words, all))
    }
    /// All that a dictionary says, whichever files it has: the key of a text as [`text`] makes it, an entry, its note.
    /// Words inside of longer texts come without a note, those of `inner` only, and only where the texts are kept.
    fn heard(&self, d: &Of, inner: &[u64], f: &mut dyn FnMut(u64, u32, Option<u16>)) -> Option<()> {
        if let Some(file) = self.store.get(&Self::cache_name(&d.info, "says")) {
            let says = Says::open(file).ok()?;
            let mut w = says.walk();
            while w.step().ok()? {
                let key = ties::key_of(w.text.iter().copied()) >> 27;
                w.of.iter().for_each(|(entry, note)| f(key, *entry, Some(*note)));
                if w.text[0] == Space::Said as u8 {
                    for key in parts(std::str::from_utf8(&w.text[1..]).ok()?, inner) {
                        w.of.iter().for_each(|(entry, _)| f(key, *entry, None));
                    }
                }
            }
            return Some(());
        }
        for part in Arc::into_inner(self.open_files(&d.info, &d.live)?)?.ties? {
            part.all(|key, entry, note| f(key >> 1, entry, Some(note))).ok()?;
        }
        Some(())
    }
    /// All that its articles say of the words, and the pairs of words that they state.
    fn own_facts(&self, d: &Of, t: &Tongue, all: &[u64], named: &Keys, inner: &[u64]) -> (Vec<u64>, Vec<u64>, Vec<u64>) {
        let ids: Vec<u32> = all.iter().map(|h| if *h == 0 { NONE } else { t.by_hash(*h).unwrap_or(NONE) }).collect();
        let (mut facts, mut inside, mut stated) = (Vec::new(), Vec::new(), Vec::new());
        self.heard(d, inner, &mut |text, entry, note| {
            let Some(&id) = ids.get((entry + d.shift) as usize).filter(|i| **i != NONE) else { return };
            let Some(note) = note else { return inside.push(fact(text, id, 0)) };
            let note = note & 31;
            facts.push(fact(text, id, note));
            if let Some(other) = named.get(text).filter(|o| *o != id) {
                let kind = match note as u8 {
                    FORM => 1,
                    n if near(n) => 2,
                    _ => 4,
                };
                stated.push(pair(id, other) << 3 | kind);
            }
        });
        (facts, inside, stated)
    }
    /// The same of a dictionary that leads to the language: the words are its translations, the texts its headwords.
    fn turned_facts(&self, d: &Of, said: &Keys, inner: &[u64]) -> Option<(Vec<u64>, Vec<u64>)> {
        let mut found: Vec<u64> = Vec::new();
        self.heard(d, &[], &mut |text, entry, note| {
            if let Some(id) = said.get(text) {
                found.push(fact((entry + d.shift) as u64, id, note.unwrap_or(0) & 31));
            }
        })?;
        found.sort_unstable();
        let numbers: Vec<u32> = found.chunk_by(|a, b| text_of(*a) == text_of(*b)).map(|r| text_of(r[0]) as u32).collect();
        let mut texts = vec![(0u64, vec![]); numbers.len()];
        d.live.words().these(&numbers, |i, e| texts[i] = (text(Space::Said, bare(e.fold)), parts(bare(e.fold), inner).collect())).ok()?;
        let low = |f: u64| f & ((1 << 27) - 1);
        let (mut facts, mut inside) = (Vec::with_capacity(found.len()), Vec::new());
        for (run, (whole, parts)) in found.chunk_by(|a, b| text_of(*a) == text_of(*b)).zip(texts) {
            facts.extend(run.iter().map(|f| whole << 27 | low(*f)));
            parts.iter().for_each(|t| inside.extend(run.iter().map(|f| t << 27 | low(*f))));
        }
        Some((facts, inside))
    }

    /// Everything that is known of a language without the others. `akin`: what these will tell, to know what to look for.
    fn prepare(&self, dicts: &[Of], lang: &str, akin: &HashMap<&str, Akin>, threads: usize) -> Option<Ready> {
        let mut own: Vec<&Of> = dicts.iter().filter(|d| d.from == lang).collect();
        own.sort_by_key(|d| std::cmp::Reverse(d.live.words().count));
        let mut lists: Vec<(usize, (Words, Vec<u64>))> = gather(share(threads, own.len(), 1, Vec::new, |out, i| out.extend(self.single(own[i]).map(|l| (i, l)))));
        lists.sort_by_key(|l| l.0);
        let own: Vec<&Of> = lists.iter().map(|l| own[l.0]).collect();
        let (lists, hashes): (Vec<Words>, Vec<Vec<u64>>) = lists.into_iter().map(|l| l.1).unzip();
        done(&format!("{lang}: {} lists are read", own.len()));
        let (mut words, mut known) = net::merge(&lists);
        // There is no end of words in lists of all forms and of names.
        let mut least = 2;
        while words.len() >= net::WORDS {
            let (mut fewer, mut their) = (Words::default(), Vec::new());
            (0..words.len()).filter(|i| known[*i] >= least).for_each(|i| {
                fewer.push(words.get(i));
                their.push(known[i]);
            });
            (words, known, least) = (fewer, their, least + 1);
        }
        drop(lists);
        if words.len() < 300 {
            return None;
        }
        let mut t = Tongue::new(words, known, own.len(), threads);
        let n = t.words.len();
        done(&format!("{lang}: {n} words are joined"));
        let keys = |space: Space| {
            let all = fill(threads, n, |i| text(space, &t.text(i as u32)));
            Keys::new(all.iter().copied())
        };
        let (said, named) = (keys(Space::Said), keys(Space::Named));
        let turned: Vec<&Of> = dicts.iter().filter(|d| d.to == lang && d.from != lang).collect();
        let work = own.len() + turned.len();
        let parts = share(threads, work, 1, || (vec![], vec![]), |(all, stated), i| {
            let d = i.checked_sub(own.len()).map_or_else(|| own[i], |j| turned[j]);
            let inner = akin.get(if i < own.len() { &d.to[..] } else { &d.from[..] }).map_or(&[][..], |a| &a.texts[..]);
            let (facts, inside) = if i < own.len() {
                let (facts, inside, pairs) = self.own_facts(d, &t, &hashes[i], &named, inner);
                stated.push(pairs);
                (facts, inside)
            } else {
                self.turned_facts(d, &said, inner).unwrap_or_default()
            };
            let voice = Voice::new(facts, inside, n);
            // A handful of facts tells nothing of how rare they are.
            if voice.facts.len() >= 50 {
                all.push((i, Voiced { voice, weight: d.weight, to: if i < own.len() { d.to.clone() } else { d.from.clone() }, own: i < own.len() }));
            }
        });
        drop((said, named, hashes));
        let (mut all, mut stated) = (vec![], vec![]);
        for (a, s) in parts {
            all.extend(a);
            stated.extend(s);
        }
        all.sort_by_key(|a: &(usize, Voiced)| a.0);
        let mut all: Vec<Voiced> = all.into_iter().map(|a| a.1).collect();
        done(&format!("{lang}: {} sources with {} facts", all.len(), all.iter().map(|a| a.voice.facts.len()).sum::<usize>()));

        let names: Vec<String> = all.iter().map(|a| a.to.clone()).collect::<BTreeSet<_>>().into_iter().collect();
        let sketches: Vec<(usize, Vec<u64>)> = all.iter().map(|a| (names.binary_search(&a.to).unwrap(), a.voice.sketch())).collect();
        if net::knob("copies", 1.0) > 0.0 {
            net::weigh(&sketches).into_iter().zip(&mut all).for_each(|(w, a)| a.weight = a.weight.min(w));
        }
        t.masks = Masks::new(n, &all.iter().filter(|a| a.weight >= COUNTS).map(|a| (a.weight, &a.voice.seen[..])).collect::<Vec<_>>());
        let links = share(threads, all.len(), 1, Vec::new, |out, i| {
            if all[i].weight >= COUNTS {
                out.extend(all[i].voice.links());
            }
        });
        t.links = net::joined(n, gather(links));
        let mut stated = gather(stated);
        stated.sort_unstable();
        t.stated = Pairs::new(n, || stated.chunk_by(|a, b| a >> 3 == b >> 3).map(|r| ((r[0] >> 35) as u32, (r[0] >> 3) as u32, r.iter().fold(0u8, |k, x| k | (x & 7) as u8))));
        drop(stated);
        done(&format!("{lang}: {} linked pairs, {} stated ones", t.links.len(), t.stated.len()));
        t.learn(threads);
        done(&format!("{lang}: {} rules", t.turns.len()));
        Some(Ready { tongue: t, all })
    }

    /// What other languages can learn from this one, before its web is there.
    fn akin(&self, r: &Ready, threads: usize) -> Akin {
        let t = &r.tongue;
        let mut used = vec![0u64; t.words.len().div_ceil(64)];
        r.all.iter().filter(|a| a.weight >= COUNTS).for_each(|a| used.iter_mut().zip(&a.voice.seen).for_each(|(u, s)| *u |= s));
        self.by_texts(t, t.kins(&used, threads), threads)
    }
    /// The same from the web.
    fn akin_of(&self, t: &Tongue, rows: &Rows, threads: usize) -> Akin {
        let mut all = gather(share(threads, t.words.len(), 1024, Vec::new, |out, w| {
            let w = w as u32;
            out.extend(rows.of(w).take(TOLD).take_while(|x| x.1 >= LIKELY).map(|(c, p)| (w.min(c), w.max(c), p)));
        }));
        all.sort_unstable_by_key(|x| (x.0, x.1));
        all.dedup_by_key(|x| (x.0, x.1));
        self.by_texts(t, all, threads)
    }
    fn by_texts(&self, t: &Tongue, kins: Vec<(u32, u32, f32)>, threads: usize) -> Akin {
        let by = |space: Space| {
            let keys = fill(threads, t.words.len(), |i| text(space, &t.text(i as u32)));
            let mut all: Kins = kins.iter().map(|(a, b, p)| (keys[*a as usize], keys[*b as usize], *p)).map(|(a, b, p)| (a.min(b), a.max(b), p)).collect();
            all.sort_unstable_by_key(|k| (k.0, k.1));
            all
        };
        let said = by(Space::Said);
        let mut texts: Vec<u64> = said.iter().flat_map(|k| [k.0, k.1]).collect();
        texts.sort_unstable();
        texts.dedup();
        Akin { said, named: by(Space::Named), texts }
    }

    /// Makes the webs of some languages. `dicts`: `{ id, from, to, weight }` for all that are there. Writes for each
    /// language what is known of the pairs with the words that are asked for, or their lists where there are models.
    pub(in crate::engine) fn web(&self, args: &Value) -> Result<Value> {
        let name = |v: &Value| v.as_str().unwrap_or("").to_string();
        let dicts: Vec<Of> = args["dicts"].as_array().into_iter().flatten().filter_map(|d| {
            let (info, live) = self.live(d["id"].as_str()?).ok()?;
            let complete = info.words < MOST && self.complete(&info);
            complete.then(|| Of { info, live, from: name(&d["from"]), to: name(&d["to"]), weight: d["weight"].as_f64().unwrap_or(1.0) as f32, shift: d["shift"].as_u64().unwrap_or(0) as u32 })
        }).filter(|d| d.weight > 0.0).collect();
        let threads = args["threads"].as_u64().unwrap_or(4) as usize;
        let out = Path::new(args["out"].as_str().unwrap_or("."));
        let wanted: Vec<&str> = args["langs"].as_array().into_iter().flatten().filter_map(|l| l.as_str()).collect();
        let models = |lang: &str, n: usize| {
            let dir = Path::new(args["models"].as_str()?);
            [lang, "all"].iter().find_map(|l| std::fs::read_to_string(dir.join(format!("{l}.{n}.txt"))).ok()).and_then(|t| Trees::read(&t))
        };
        let words = args["asked"].as_str().map_or(Ok(String::new()), std::fs::read_to_string)?;
        let langs: BTreeSet<&str> = dicts.iter().map(|d| &d.from[..]).collect();
        done(&format!("{} dictionaries of {} languages", dicts.len(), langs.len()));

        let mut akin: HashMap<&str, Akin> = HashMap::new();
        for lang in &langs {
            if let Some(r) = self.prepare(&dicts, lang, &HashMap::new(), threads) {
                let a = self.akin(&r, threads);
                done(&format!("{lang}: {} pairs for others", a.said.len()));
                akin.insert(*lang, a);
            }
        }
        done("== first round");
        // Webs are better teachers than what was guessed at first.
        for _ in 1..args["rounds"].as_u64().unwrap_or(1) {
            let mut next = HashMap::new();
            for lang in langs.iter().filter(|l| akin.contains_key(*l)) {
                let Some(r) = self.prepare(&dicts, lang, &akin, threads) else { continue };
                if let (_, Some(rows)) = self.weave(&r, lang, &akin, [1, 2, 3].map(|n| models(*lang, n)), &HashSet::new(), None, threads)? {
                    next.insert(*lang, self.akin_of(&r.tongue, &rows, threads));
                }
            }
            akin = next;
            done("== next round");
        }
        let mut told = Vec::new();
        for lang in wanted.into_iter().filter(|l| akin.contains_key(l)) {
            let Some(r) = self.prepare(&dicts, lang, &akin, threads) else { continue };
            let asked: HashSet<u32> = words.lines().filter_map(|l| l.split_once('\t')).filter(|l| l.0 == lang).filter_map(|l| r.tongue.find(&letters(l.1.split('\t').next()?)?)).collect();
            let made = self.weave(&r, lang, &akin, [1, 2, 3].map(|n| models(lang, n)), &asked, Some(out), threads)?.0;
            told.push(json!({ "lang": lang, "words": r.tongue.words.len(), "sources": r.all.len(), "made": made }));
        }
        Ok(json!(told))
    }

    /// Both looks at all words of a language. Nothing is written without `out`.
    #[allow(clippy::too_many_arguments)]
    fn weave(&self, r: &Ready, lang: &str, akin: &HashMap<&str, Akin>, [one, two, three]: [Option<Trees>; 3], asked: &HashSet<u32>, out: Option<&Path>, threads: usize) -> Result<(Value, Option<Rows>)> {
        let (t, n) = (&r.tongue, r.tongue.words.len());
        let names: Vec<&str> = r.all.iter().map(|a| &a.to[..]).collect::<BTreeSet<_>>().into_iter().collect();
        let sources: Vec<(f32, usize)> = r.all.iter().map(|a| (a.weight, names.binary_search(&&a.to[..]).unwrap())).collect();
        // A pair with a word asked for may be found by the other one.
        type Seen = (Vec<u64>, Vec<(u64, Item)>);
        let (mut pairs, mut seen, mut told) = (Vec::new(), Vec::new(), Pairs::default());
        // Some words at a time, where memory is short.
        let parts = net::knob("parts", 1.0).max(1.0) as usize;
        for i in 0..parts {
            let among = (n * i / parts) as u32..(n * (i + 1) / parts) as u32;
            let hints: Vec<Hint> = gather(share(threads, r.all.len(), 1, Vec::new, |out, i| {
                let a = &r.all[i];
                if a.weight < COUNTS {
                    return;
                }
                let mut of: Vec<&Kins> = akin.get(&a.to[..]).map(|k| &k.said).into_iter().collect();
                if a.own {
                    of.extend(akin.get(lang).map(|k| &k.named));
                }
                out.extend(net::hints(t, &a.voice, i, &of, &among));
            }));
            done(&format!("{lang}: {} hints", hints.len()));
            told = net::told(n, hints, &sources);
            done(&format!("{lang}: {} pairs told of", told.len()));
            let found = share(threads, among.len(), 64, Seen::default, |(pairs, sheet), w| {
                let w = among.start + w as u32;
                t.look(w, &told, &mut |item| {
                    let p = one.as_ref().map(|m| m.part(&item.x));
                    if let Some(p) = p.filter(|p| *p >= FIRST) {
                        pairs.push(Rows::pack(w, item.word, p));
                    }
                    if asked.contains(&w) || asked.contains(&item.word) {
                        sheet.push((pair(w, item.word), item));
                    }
                });
            });
            for (p, s) in found {
                pairs.push(p);
                seen.push(s);
            }
        }
        let mut sheet: HashMap<u64, Item> = HashMap::new();
        for (key, item) in seen.into_iter().flatten() {
            // The one that knows more of the letters.
            if sheet.get(&key).is_none_or(|s| s.x[1] < item.x[1]) {
                sheet.insert(key, item);
            }
        }
        let mut first = Rows::new(n, gather(pairs), KEEP, threads);
        if one.is_some() {
            first.mark(t, threads);
        }
        done(&format!("{lang}: {} relatives after the first look", first.len()));
        let mut asked: Vec<u32> = asked.iter().copied().collect();
        asked.sort_unstable();
        if one.is_none() || two.is_none() {
            if let Some(out) = out.filter(|_| parts == 1) {
                sheets(t, lang, &told, &first, one.is_some(), sheet, &asked, out, threads)?;
            }
            return Ok((json!({ "first": first.len() }), None));
        }
        drop(told);

        // The second one, through a third word.
        let two = two.unwrap();
        let pairs = share(threads, n, 64, || (vec![], Default::default()), |(pairs, ways), w| {
            t.further(w as u32, &first, ways, &mut |far: Far| {
                let p = two.part(&far.x);
                if p >= LAST {
                    pairs.push(Rows::pack(w as u32, far.word, p));
                }
            });
        });
        let last = Rows::new(n, gather(pairs.into_iter().map(|p| p.0).collect()), net::knob("listed", LISTED) as usize, threads);
        done(&format!("{lang}: {} relatives after the second look", last.len()));
        let Some(out) = out else { return Ok((Value::Null, Some(last))) };
        // Their order, and how it is written down.
        let ordered = |w: u32| -> Vec<(u32, f32, [f32; 9])> {
            let mut row: Vec<(u32, f32, [f32; 9])> = last.of(w).map(|(c, p)| {
                let shape = t.shape(w, c);
                let before = first.of(w).find(|x| x.0 == c).map_or(0.03, |x| x.1);
                let x = [p, before, shape[0], shape[1], shape[2], shape[3], shape[4], shape[5], shape[6]];
                (c, three.as_ref().map_or(p, |m| m.part(&x)), x)
            }).collect();
            row.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            row
        };
        let written = net::knob("written", WRITTEN) as usize;
        let rows: Vec<Vec<(u32, f32)>> = fill(threads, n, |w| ordered(w as u32).into_iter().take(written).map(|x| (x.0, x.2[0])).collect());
        done(&format!("{lang}: put in order"));
        let file = net::save(&t.words, &rows);
        std::fs::write(out.join(format!("{lang}.web")), &file)?;
        done(&format!("{lang}: a file of {} bytes", file.len()));
        let mut lines = String::new();
        for w in &asked {
            for (c, place, x) in ordered(*w) {
                let _ = write!(lines, "{}\t{}\t{:.3}\t{place:.4}", t.text(*w), t.text(c), x[0]);
                x[1..].iter().for_each(|x| _ = write!(lines, "\t{x:.4}"));
                lines.push('\n');
            }
        }
        std::fs::write(out.join(format!("{lang}.top.tsv")), lines)?;
        Ok((json!({ "first": first.len(), "last": last.len(), "bytes": file.len() }), Some(last)))
    }
}

/// What the trees learn from: a line for each pair of a word asked for, with numbers beside it.
#[allow(clippy::too_many_arguments)]
fn sheets(t: &Tongue, lang: &str, told: &Pairs<net::Told>, first: &Rows, ways: bool, sheet: HashMap<u64, Item>, asked: &[u32], out: &Path, threads: usize) -> Result<()> {
    /// Those that no list has are not believed in.
    const NOWHERE: [f32; 7] = [0.03, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let mut by: HashMap<u32, Vec<u32>> = HashMap::new();
    for key in sheet.keys() {
        let (a, b) = ((key >> 32) as u32, *key as u32);
        by.entry(a).or_default().push(b);
        by.entry(b).or_default().push(a);
    }
    let parts = share(threads, asked.len(), 1, || (vec![], Default::default()), |(parts, kept), i| {
        let w = asked[i];
        let mut far: HashMap<u32, [f32; 7]> = HashMap::new();
        if ways {
            t.further(w, first, kept, &mut |f: Far| _ = far.insert(f.word, f.x));
        }
        let mut all = by.get(&w).cloned().unwrap_or_default();
        all.extend(far.keys());
        all.sort_unstable();
        all.dedup();
        // The list of a word with many relatives is cut, but they still have it in theirs.
        let cut = first.of(w).count() >= KEEP;
        let (mut lines, mut numbers) = (String::new(), Vec::<u8>::new());
        for c in all {
            let new;
            let item = match sheet.get(&pair(w, c)) {
                Some(x) => x,
                None => {
                    new = t.judge(w, c, told);
                    &new
                }
            };
            let _ = writeln!(lines, "{}\t{}\t{}", t.text(w), t.text(c), item.from);
            item.x.iter().for_each(|x| numbers.extend(x.to_le_bytes()));
            if ways {
                let mut x = far.get(&c).copied();
                if x.is_none() && cut {
                    t.further(c, first, kept, &mut |f: Far| {
                        if f.word == w {
                            x = Some(f.x);
                        }
                    });
                }
                x.unwrap_or(NOWHERE).iter().for_each(|x| numbers.extend(x.to_le_bytes()));
            }
        }
        parts.push((i, lines, numbers));
    });
    let mut parts: Vec<(usize, String, Vec<u8>)> = parts.into_iter().flat_map(|p| p.0).collect();
    parts.sort_by_key(|p| p.0);
    std::fs::write(out.join(format!("{lang}.tsv")), parts.iter().map(|p| &p.1[..]).collect::<String>())?;
    std::fs::write(out.join(format!("{lang}.x")), parts.iter().map(|p| &p.2[..]).collect::<Vec<_>>().concat())?;
    let names = net::NAMES.iter().chain(net::WAYS.iter().filter(|_| ways)).fold(String::new(), |all, n| all + n + "\n");
    Ok(std::fs::write(out.join("names"), names)?)
}
