"""Words of one meaning against thesauri: those of the app and those of the web.

meaning.py <lists.tsv.gz of the app> <set> <folder of the web> <thesauri.tsv.gz> [<lang>,…] [<word>,…]
For words with three synonyms or more: shares among the first 5, 10, 20 and 40, nDCG of the first 20, how many of the first 5 and
10 are right. Then how well the meanings are parted (B-cubed precision, recall and F, beside those of one single group), and
how many are right by the number of languages that say so. Then the first words of both for single words.
"""
import collections, gzip, math, os, sys
from measure import fold, surely

lists, which, web, thesauri = sys.argv[1:5]
langs = sys.argv[5].split(",") if len(sys.argv) > 5 else sorted(f[:3] for f in os.listdir(web) if f.endswith(".same.tsv"))
show = [fold(w) for w in sys.argv[6].split(",")] if len(sys.argv) > 6 else []
truth, known = collections.defaultdict(dict), {}
for line in gzip.open(thesauri, "rt", encoding="utf-8"):
    lang, word, meanings = line.rstrip("\n").split("\t")
    if word == "*":
        known[lang] = set(meanings.split("|"))
    else:
        truth[lang][word] = [set(m.split("|")) for m in meanings.split("||")]
app = {}
for line in gzip.open(lists, "rt", encoding="utf-8", errors="replace"):
    f = line.rstrip("\n").split("\t")
    if len(f) < 5 or f[2] != which or f[0] not in langs:
        continue
    word, groups = fold(f[1]), dict(g.split("=", 1) for g in f[5:] if "=" in g)
    rows = {}
    for kind in ("syn", "near", "same"):
        rows[kind] = [w for w in dict.fromkeys(fold(x) for x in groups.get(kind, "").split("|")) if w.isalpha() and w != word]
    if sum(map(len, rows.values())) >= sum(map(len, app.get((f[0], word), {}).values())):
        app[f[0], word] = rows


def score(row, right):
    hits, n = [w in right for w in row[:40]], len(right)
    best = sum(1 / math.log2(i + 2) for i in range(min(20, n)))
    return [sum(hits[:k]) / min(k, n) for k in (5, 10, 20, 40)] + [sum(1 / math.log2(i + 2) for i, h in enumerate(hits[:20]) if h) / best, sum(hits[:5]) / 5, sum(hits[:10]) / 10]


def parted(rows, meanings, group):
    """Precision and recall of the groups, for those words that the thesaurus has."""
    rows = [r for r in rows if any(r[0] in m for m in meanings)]
    if len(rows) < 4 or sum(any(r[0] in m for r in rows) for m in meanings) < 2:
        return None
    p = q = 0
    for a in rows:
        mine = [b for b in rows if group(a) == group(b)]
        right = [b for b in rows if any(a[0] in m and b[0] in m for m in meanings)]
        both = sum(b in right for b in mine)
        p, q = p + both / len(mine), q + both / len(right)
    return p / len(rows), q / len(rows)


def mean(rows):
    return [sum(x) / len(rows) for x in zip(*rows)]


over = collections.defaultdict(list)
for lang in langs:
    rows = collections.defaultdict(list)
    for line in open(os.path.join(web, lang + ".same.tsv"), encoding="utf-8"):
        w, other, languages, named, sense = line.rstrip("\n").split("\t")
        other = fold(other)
        if other.isalpha() and other != fold(w):
            rows[fold(w)].append((other, int(languages), named == "1", int(sense)))
    words = sorted(w for w, m in truth[lang].items() if len(set().union(*m)) >= 3 and (lang, w) in app)
    if not words:
        continue
    right = {w: set().union(*truth[lang][w]) for w in words}
    print(f"== {lang}: {len(words)} words with {sum(map(len, right.values())) / len(words):.1f} synonyms; first 5, 10, 20, 40, nDCG, right of 5, of 10")
    of = {}
    for name, at in (
        ("0.8.2 same translation", lambda w: app[lang, w]["same"]),
        ("0.8.2 synonyms, then these", lambda w: list(dict.fromkeys(app[lang, w]["syn"] + app[lang, w]["near"] + app[lang, w]["same"]))),
        ("web", lambda w: [r[0] for r in rows[w]]),
        ("web without unsure ones", lambda w: [r[0] for r in rows[w] if r[1] > 1 or r[2]]),
    ):
        of[name] = [score(at(w), right[w]) for w in words]
        m = mean(of[name])
        over[name].append(m)
        print(f"  {name:28s}", " ".join(f"{x:.3f}" for x in m), f" {sum(len(at(w)) for w in words) / len(words):.0f} words in a list")
    print("  gain of the web among the first 5", *(f"over {name}: {surely([b[0] - a[0] for a, b in zip(rows_, of['web'])])}" for name, rows_ in of.items() if name.startswith("0.8.2")))
    for name, group in (("meanings of the web", lambda r: r[3]), ("all in one", lambda r: 0)):
        found = [x for w in words if (x := parted(rows[w], truth[lang][w], group))]
        if found:
            p, q = mean(found)
            print(f"  {name:28s} precision {p:.3f}, recall {q:.3f}, F {2 * p * q / (p + q):.3f} ({len(found)} words)")
    count = collections.defaultdict(lambda: [0, 0])
    for w in words:
        for other, languages, named, _ in rows[w]:
            if other in known[lang]:
                c = count[named, min(languages, 6)]
                c[0] += 1
                c[1] += other in right[w]
    for named in (False, True):
        print(f"  {'named by dictionaries' if named else 'not named':28s}", ", ".join(f"{k} languages {count[named, k][1] / count[named, k][0]:.2f} of {count[named, k][0]}" for k in range(7) if count[named, k][0]))
    for w in show:
        if w in rows:
            senses = collections.defaultdict(list)
            for other, languages, named, sense in rows[w][:24]:
                senses[sense].append(f"{other} {languages}{'*' if named else ''}")
            old = app.get((lang, w), {})
            print(f"  {lang} {w}: 0.8.2: {', '.join((old.get('syn', []) + old.get('same', []))[:12])}\n  {lang} {w}: web: {' / '.join(', '.join(s) for s in senses.values())}")
for name, m in over.items():
    print(f"all {name:28s}", " ".join(f"{x:.3f}" for x in mean(m)))
