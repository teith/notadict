"""How many of the words that the editors of Wiktionary name with a word are in the lists: those of the app and those of the web.

measure.py <lists.tsv.gz of the app> <set> <folder of the web> <editors.tsv.gz> [<lang>,…] [<word>,…]
Prints shares among the first 10, 20, 40 and 80, and nDCG of the first 20; then the first words of both for single words.
"""
import collections, gzip, math, os, sys, unicodedata


def fold(s):
    out = []
    for c in unicodedata.normalize("NFKD", s):
        if unicodedata.category(c)[0] == "M":
            continue
        for d in c.lower():
            if d.isalnum():
                out.append(d)
            elif d.isspace() or d in "-_/" or "\u2010" <= d <= "\u2015":
                out.append(" ")
    return " ".join("".join(out).split())


lists, which, web, editors = sys.argv[1:5]
langs = sys.argv[5].split(",") if len(sys.argv) > 5 else sorted(f[:3] for f in os.listdir(web) if f.endswith(".top.tsv"))
show = sys.argv[6].split(",") if len(sys.argv) > 6 else []
app, every, took = {}, {}, collections.defaultdict(list)
for line in gzip.open(lists, "rt", encoding="utf-8", errors="replace"):
    f = line.rstrip("\n").split("\t")
    if len(f) < 5 or f[2] != which or f[0] not in langs:
        continue
    took[f[0]].append(float(f[4]))
    key, a, b = (f[0], fold(f[1])), [], set()
    for g in f[5:]:
        kind, _, words = g.partition("=")
        for w in map(fold, words.split("|")):
            if w and w != key[1] and " " not in w and len(w) >= 3:
                b.add(w)
                if kind == "family" and w not in a:
                    a.append(w)
    if key not in app or len(a) > len(app[key]):
        app[key], every[key] = a, b
named = collections.defaultdict(set)
for line in gzip.open(editors, "rt", encoding="utf-8"):
    lang, word, words = line.rstrip("\n").split("\t")
    if lang in langs:
        named[lang, word] = set(words.split("|"))


def score(row, right):
    hits, n = [w in right for w in row], len(right)
    best = sum(1 / math.log2(i + 2) for i in range(min(20, n)))
    return [sum(hits[:k]) / min(k, n) for k in (10, 20, 40, 80)] + [sum(1 / math.log2(i + 2) for i, h in enumerate(hits[:20]) if h) / best]


both = collections.defaultdict(list)
for lang in langs:
    rows = collections.defaultdict(list)
    for line in open(os.path.join(web, lang + ".top.tsv"), encoding="utf-8"):
        w, c, p = line.split("\t")[:3]
        if float(p) >= 0.25:
            rows[w].append(c)
    words = sorted(w for (l, w), e in named.items() if l == lang and len(e) >= 3 and (l, w) in app and w in rows)
    if not words:
        continue
    for name, at in (("0.8.2", lambda w: app[lang, w]), ("web", lambda w: rows[w])):
        all_ = [score(at(w), named[lang, w]) for w in words]
        mean = [sum(x) / len(words) for x in zip(*all_)]
        both[name].append(mean)
        long = sum(len(at(w)) for w in words) / len(words)
        print(f"{lang} {name:6s} {len(words):4d} words ", " ".join(f"{x:.3f}" for x in mean), f" {long:.0f} words in a list")
    new = sum(len(set(rows[w][:40]) - every[lang, w]) for w in words) / len(words)
    t = sorted(took[lang])
    print(f"{lang} words among the first 40 of the web that no group of 0.8.2 has: {new:.1f}; 0.8.2 took {t[len(t) // 2]:.0f} ms, {t[len(t) * 9 // 10]:.0f} ms for one of ten")
    for w in show:
        if w in rows or (lang, w) in app:
            print(f"  {lang} {w}: 0.8.2: {', '.join(app.get((lang, w), [])[:24])}\n  {lang} {w}: web: {', '.join(rows[w][:24])}")
for name, m in both.items():
    print(f"all {name:6s}            ", " ".join(f"{sum(x) / len(m):.3f}" for x in zip(*m)))
