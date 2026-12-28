//! For experiments: words of one root as all dictionaries together show them, made of the files that each dictionary
//! has already. No article is read. See [`net`] and docs/SHARED.md.

use super::*;
use crate::related::shared::{self as net, done, fact, fill, gather, share, text_of, Far, Hint, Item, Keys, Kins, Masks, Pairs, Rows, Tongue, Trees, Voice};
use std::{collections::BTreeSet, fmt::Write as _, path::Path};

/// Dictionaries that say what others say count for less, and from here on not at all.
const COUNTS: f32 = 0.3;
/// From here on the first look believes in a pair, and a list has a word.
const FIRST: f32 = 0.1;
const LAST: f32 = 0.2;
/// Relatives of a word that are kept between the two looks, and at the end.
const KEEP: usize = 150;
const LISTED: usize = 80;
const NONE: u32 = u32::MAX;

/// A dictionary, the languages it is of, and how much is given for what it says.
struct Of {
    info: Info,
    live: Arc<Live>,
    from: String,
    to: String,
    weight: f32,
}
/// What a dictionary says of the words of a language; `own`: it is one of that language, not one that leads there.
struct Says {
    voice: Voice,
    weight: f32,
    to: String,
    own: bool,
}
struct Ready {
    tongue: Tongue,
    all: Vec<Says>,
}
/// Relatives in a language by the texts that stand for its words in dictionaries: as translations, and as relations.
struct Akin {
    said: Kins,
    named: Kins,
}

/// 37 bits of the key of a text, as the files have them.
fn text(space: Space, fold: &str) -> u64 {
    ties::key(space, fold) >> 27
}
fn pair(a: u32, b: u32) -> u64 {
    (a.min(b) as u64) << 32 | a.max(b) as u64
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
    /// All that its articles say of the words, and the pairs of words that they state.
    fn own_facts(&self, d: &Of, t: &Tongue, all: &[u64], named: &Keys) -> (Vec<u64>, Vec<u64>) {
        let ids: Vec<u32> = all.iter().map(|h| if *h == 0 { NONE } else { t.by_hash(*h).unwrap_or(NONE) }).collect();
        let (mut facts, mut stated) = (Vec::new(), Vec::new());
        let parts = self.open_files(&d.info, &d.live).and_then(|o| Arc::into_inner(o)?.ties).unwrap_or_default();
        for part in parts {
            let read = part.all(|key, entry, note| {
                let Some(&id) = ids.get(entry as usize).filter(|i| **i != NONE) else { return };
                let (text, note) = (key >> 1, note & 31);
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
            if read.is_err() {
                break;
            }
        }
        (facts, stated)
    }
    /// The same of a dictionary that leads to the language: the words are its translations, the texts its headwords.
    fn turned_facts(&self, d: &Of, said: &Keys) -> Option<Vec<u64>> {
        let mut found: Vec<u64> = Vec::new();
        for part in Arc::into_inner(self.open_files(&d.info, &d.live)?)?.ties? {
            part.all(|key, entry, note| {
                if let Some(id) = said.get(key >> 1) {
                    found.push(fact(entry as u64, id, note & 31));
                }
            }).ok()?;
        }
        found.sort_unstable();
        let numbers: Vec<u32> = found.chunk_by(|a, b| text_of(*a) == text_of(*b)).map(|r| text_of(r[0]) as u32).collect();
        let mut texts = vec![0u64; numbers.len()];
        d.live.words().these(&numbers, |i, e| texts[i] = text(Space::Said, bare(e.fold))).ok()?;
        let low = |f: u64| f & ((1 << 27) - 1);
        Some(found.chunk_by(|a, b| text_of(*a) == text_of(*b)).zip(texts).flat_map(|(run, t)| run.iter().map(move |f| t << 27 | low(*f))).collect())
    }

    /// Everything that is known of a language without the others.
    fn prepare(&self, dicts: &[Of], lang: &str, threads: usize) -> Option<Ready> {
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
            let (d, facts) = match i.checked_sub(own.len()) {
                None => {
                    let (facts, pairs) = self.own_facts(own[i], &t, &hashes[i], &named);
                    stated.push(pairs);
                    (own[i], facts)
                }
                Some(j) => (turned[j], self.turned_facts(turned[j], &said).unwrap_or_default()),
            };
            let voice = Voice::new(facts, n);
            // A handful of facts tells nothing of how rare they are.
            if voice.facts.len() >= 50 {
                all.push((i, Says { voice, weight: d.weight, to: if i < own.len() { d.to.clone() } else { d.from.clone() }, own: i < own.len() }));
            }
        });
        drop((said, named, hashes));
        let (mut all, mut stated) = (vec![], vec![]);
        for (a, s) in parts {
            all.extend(a);
            stated.extend(s);
        }
        all.sort_by_key(|a: &(usize, Says)| a.0);
        let mut all: Vec<Says> = all.into_iter().map(|a| a.1).collect();
        done(&format!("{lang}: {} sources with {} facts", all.len(), all.iter().map(|a| a.voice.facts.len()).sum::<usize>()));

        let names: Vec<String> = all.iter().map(|a| a.to.clone()).collect::<BTreeSet<_>>().into_iter().collect();
        let sketches: Vec<(usize, Vec<u64>)> = all.iter().map(|a| (names.binary_search(&a.to).unwrap(), a.voice.sketch())).collect();
        net::weigh(&sketches).into_iter().zip(&mut all).for_each(|(w, a)| a.weight = a.weight.min(w));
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

    /// What other languages can learn from this one.
    fn akin(&self, r: &Ready, threads: usize) -> Akin {
        let t = &r.tongue;
        let mut used = vec![0u64; t.words.len().div_ceil(64)];
        r.all.iter().filter(|a| a.weight >= COUNTS).for_each(|a| used.iter_mut().zip(&a.voice.seen).for_each(|(u, s)| *u |= s));
        let kins = t.kins(&used, threads);
        let by = |space: Space| {
            let keys = fill(threads, t.words.len(), |i| text(space, &t.text(i as u32)));
            let mut all: Kins = kins.iter().map(|(a, b, p)| (keys[*a as usize], keys[*b as usize], *p)).map(|(a, b, p)| (a.min(b), a.max(b), p)).collect();
            all.sort_unstable_by_key(|k| (k.0, k.1));
            all
        };
        Akin { said: by(Space::Said), named: by(Space::Named) }
    }

    /// Makes the webs of some languages. `dicts`: `{ id, from, to, weight }` for all that are there. Writes for each
    /// language what is known of the pairs with the words that are asked for, or their lists where there are models.
    pub(in crate::engine) fn web(&self, args: &Value) -> Result<Value> {
        let name = |v: &Value| v.as_str().unwrap_or("").to_string();
        let dicts: Vec<Of> = args["dicts"].as_array().into_iter().flatten().filter_map(|d| {
            let (info, live) = self.live(d["id"].as_str()?).ok()?;
            let complete = info.words < MOST && self.complete(&info);
            complete.then(|| Of { info, live, from: name(&d["from"]), to: name(&d["to"]), weight: d["weight"].as_f64().unwrap_or(1.0) as f32 })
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
        for lang in langs {
            if let Some(r) = self.prepare(&dicts, lang, threads) {
                let a = self.akin(&r, threads);
                done(&format!("{lang}: {} pairs for others", a.said.len()));
                akin.insert(lang, a);
            }
        }
        done("== first round");
        let mut told = Vec::new();
        for lang in wanted.into_iter().filter(|l| akin.contains_key(l)) {
            let Some(r) = self.prepare(&dicts, lang, threads) else { continue };
            let asked: HashSet<u32> = words.lines().filter_map(|l| l.split_once('\t')).filter(|l| l.0 == lang).filter_map(|l| r.tongue.find(&letters(l.1.split('\t').next()?)?)).collect();
            let made = self.weave(&r, lang, &akin, [1, 2, 3].map(|n| models(lang, n)), &asked, out, threads)?;
            told.push(json!({ "lang": lang, "words": r.tongue.words.len(), "sources": r.all.len(), "made": made }));
        }
        Ok(json!(told))
    }

    /// Both looks at all words of a language.
    #[allow(clippy::too_many_arguments)]
    fn weave(&self, r: &Ready, lang: &str, akin: &HashMap<&str, Akin>, [one, two, three]: [Option<Trees>; 3], asked: &HashSet<u32>, out: &Path, threads: usize) -> Result<Value> {
        let (t, n) = (&r.tongue, r.tongue.words.len());
        let hints: Vec<Hint> = gather(share(threads, r.all.len(), 1, Vec::new, |out, i| {
            let a = &r.all[i];
            if a.weight < COUNTS {
                return;
            }
            let mut of: Vec<&Kins> = akin.get(&a.to[..]).map(|k| &k.said).into_iter().collect();
            if a.own {
                of.push(&akin[lang].named);
            }
            out.extend(net::hints(t, &a.voice, i, &of));
        }));
        done(&format!("{lang}: {} hints", hints.len()));
        let names: Vec<&str> = r.all.iter().map(|a| &a.to[..]).collect::<BTreeSet<_>>().into_iter().collect();
        let told = net::told(n, hints, &r.all.iter().map(|a| (a.weight, names.binary_search(&&a.to[..]).unwrap())).collect::<Vec<_>>());
        done(&format!("{lang}: {} pairs told of", told.len()));

        // The first look. A pair with a word asked for may be found by the other one.
        type Seen = (Vec<u64>, Vec<(u64, Item)>);
        let parts = share(threads, n, 64, Seen::default, |(pairs, sheet), w| {
            let w = w as u32;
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
        let (pairs, sheets): (Vec<_>, Vec<_>) = parts.into_iter().unzip();
        let mut sheet: HashMap<u64, Item> = HashMap::new();
        for (key, item) in sheets.into_iter().flatten() {
            // The one that knows more of the letters.
            if sheet.get(&key).is_none_or(|s| s.x[1] < item.x[1]) {
                sheet.insert(key, item);
            }
        }
        let first = Rows::new(n, gather(pairs), KEEP, threads);
        done(&format!("{lang}: {} relatives after the first look", first.len()));
        let mut asked: Vec<u32> = asked.iter().copied().collect();
        asked.sort_unstable();
        if one.is_none() || two.is_none() {
            sheets(t, lang, &told, &first, one.is_some(), sheet, &asked, out)?;
            return Ok(json!({ "first": first.len() }));
        }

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
        let last = Rows::new(n, gather(pairs.into_iter().map(|p| p.0).collect()), LISTED, threads);
        done(&format!("{lang}: {} relatives after the second look", last.len()));
        // Their order, and how it is written down.
        let ordered = |w: u32| -> Vec<(u32, f32, f32)> {
            let mut row: Vec<(u32, f32, f32)> = last.of(w).map(|(c, p)| {
                let shape = t.shape(w, c);
                let before = first.of(w).find(|x| x.0 == c).map_or(0.03, |x| x.1);
                let x = [p, before, shape[0], shape[1], shape[2], shape[3], shape[4], shape[5]];
                (c, p, three.as_ref().map_or(p, |m| m.part(&x)))
            }).collect();
            row.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
            row
        };
        let rows: Vec<Vec<(u32, f32)>> = fill(threads, n, |w| ordered(w as u32).into_iter().map(|x| (x.0, x.1)).collect());
        done(&format!("{lang}: put in order"));
        let file = net::save(&t.words, &rows);
        std::fs::write(out.join(format!("{lang}.web")), &file)?;
        done(&format!("{lang}: a file of {} bytes", file.len()));
        let mut lines = String::new();
        for w in &asked {
            for (c, p, place) in ordered(*w) {
                let before = first.of(*w).find(|x| x.0 == c).map_or(0.0, |x| x.1);
                let _ = writeln!(lines, "{}\t{}\t{p:.3}\t{before:.3}\t{place:.4}", t.text(*w), t.text(c));
            }
        }
        std::fs::write(out.join(format!("{lang}.top.tsv")), lines)?;
        Ok(json!({ "first": first.len(), "last": last.len(), "bytes": file.len() }))
    }
}

/// What the trees learn from: a line for each pair of a word asked for, with numbers beside it.
#[allow(clippy::too_many_arguments)]
fn sheets(t: &Tongue, lang: &str, told: &Pairs<net::Told>, first: &Rows, ways: bool, mut sheet: HashMap<u64, Item>, asked: &[u32], out: &Path) -> Result<()> {
    let mut by: HashMap<u32, Vec<u32>> = HashMap::new();
    for key in sheet.keys() {
        let (a, b) = ((key >> 32) as u32, *key as u32);
        by.entry(a).or_default().push(b);
        by.entry(b).or_default().push(a);
    }
    let (mut lines, mut numbers) = (String::new(), Vec::<u8>::new());
    for w in asked {
        let mut far: HashMap<u32, [f32; 6]> = HashMap::new();
        if ways {
            t.further(*w, first, &mut Default::default(), &mut |f: Far| _ = far.insert(f.word, f.x));
        }
        let mut all = by.remove(w).unwrap_or_default();
        all.extend(far.keys());
        all.sort_unstable();
        all.dedup();
        for c in all {
            let item = sheet.entry(pair(*w, c)).or_insert_with(|| t.judge(*w, c, told));
            let _ = writeln!(lines, "{}\t{}\t{}", t.text(*w), t.text(c), item.from);
            item.x.iter().for_each(|x| numbers.extend(x.to_le_bytes()));
            if ways {
                // Those that no list has are not believed in.
                far.get(&c).unwrap_or(&[0.03, 0.0, 0.0, 0.0, 0.0, 0.0]).iter().for_each(|x| numbers.extend(x.to_le_bytes()));
            }
        }
    }
    std::fs::write(out.join(format!("{lang}.tsv")), lines)?;
    std::fs::write(out.join(format!("{lang}.x")), numbers)?;
    let names = net::NAMES.iter().chain(net::WAYS.iter().filter(|_| ways)).fold(String::new(), |all, n| all + n + "\n");
    Ok(std::fs::write(out.join("names"), names)?)
}
