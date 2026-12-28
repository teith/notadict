"""How many of the words that the editors of Wiktionary name with a word are in the lists: those of the app and those of the web.

measure.py <lists.tsv.gz of the app> <set> <folder of the web> <editors.tsv.gz> [<lang>,…] [<word>,…]
Prints shares among the first 10, 20, 40 and 80, and nDCG of the first 20, also for the web with what the app has more behind it,
and for the words apart that have few and many relatives in the web; then the first words of both for single words. For languages
with hard families (folder `hard`): how many of their pairs are among the first 20, 40 and anywhere, and how often a
word with another form of the root is among the first 12. If made.tsv.gz of linguists.py lies beside the editors: how often the
word that a word is made of is the first one, and among the first 3, 5 and 10. With common.tsv.gz beside them: how many of the
relatives that are common words are among the first 10, 20 and 40.
"""
import collections, math, os, random, sys, unicodedata

from lines import lines


def surely(gains):
    """Between what the mean of such numbers lies in 95 of 100 cases, if the words had been others (bootstrap)."""
    rng = random.Random(1)
    means = sorted(sum(rng.choices(gains, k=len(gains))) / len(gains) for _ in range(1000))
    return f"{sum(gains) / len(gains):+.3f} ({means[25]:+.3f} to {means[974]:+.3f})"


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


def score(row, right):
    """Which part of the right words is among the first 10, 20, 40 and 80, and nDCG of the first 20."""
    hits, n = [w in right for w in row], len(right)
    best = sum(1 / math.log2(i + 2) for i in range(min(20, n)))
    return [sum(hits[:k]) / min(k, n) for k in (10, 20, 40, 80)] + [sum(1 / math.log2(i + 2) for i, h in enumerate(hits[:20]) if h) / best]


if __name__ == "__main__":
    answers, which, web, editors = sys.argv[1:5]
    langs = sys.argv[5].split(",") if len(sys.argv) > 5 else sorted(f[:3] for f in os.listdir(web) if f.endswith(".top.tsv"))
    show = [fold(w).replace("ß", "ss") for w in sys.argv[6].split(",")] if len(sys.argv) > 6 else []
    app, every, took = {}, {}, collections.defaultdict(list)
    for line in lines(answers):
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
    for line in lines(editors):
        lang, word, words = line.rstrip("\n").split("\t")
        if lang in langs:
            named[lang, word] |= set(words.split("|")) - {word}
    made, usual = {}, {}
    for name, of in ("made", made), ("common", usual):
        if os.path.exists(parts := os.path.join(os.path.dirname(editors), name + ".tsv.gz")):
            for line in lines(parts):
                lang, word, words = line.rstrip("\n").split("\t")
                of[lang, word] = set(words.split("|"))

    both, hard, base, often = (collections.defaultdict(list) for _ in range(4))
    for lang in langs:
        rows, many = collections.defaultdict(list), collections.Counter()
        for line in lines(os.path.join(web, lang + ".top.tsv")):
            w, c, p, _, before = line.split("\t")[:5]
            many[w] += float(before) > 0.031
            if float(p) >= 0.2:
                rows[w].append(c)
        words = sorted(w for (l, w), e in named.items() if l == lang and len(e) >= 3 and (l, w) in app and w in rows)
        if not words:
            continue
        ways = (("0.8.2", lambda w: app[lang, w]), ("web", lambda w: rows[w]), ("web+", lambda w: rows[w] + [c for c in app[lang, w] if c not in rows[w]]))
        of = {}
        for name, at in ways:
            all_ = of[name] = [score(at(w), named[lang, w]) for w in words]
            mean = [sum(x) / len(words) for x in zip(*all_)]
            both[name].append(mean)
            long = sum(len(at(w)) for w in words) / len(words)
            print(f"{lang} {name:6s} {len(words):4d} words ", " ".join(f"{x:.3f}" for x in mean), f" {long:.0f} words in a list")
        print(f"{lang} gain among the first 10 {surely([b[0] - a[0] for a, b in zip(of['0.8.2'], of['web'])])}, nDCG {surely([b[4] - a[4] for a, b in zip(of['0.8.2'], of['web'])])}")
        new = sum(len(set(rows[w][:40]) - every[lang, w]) for w in words) / len(words)
        for a, b in (0, 60), (60, 200), (200, 10**9):
            some = [w for w in words if a <= many[w] < b]
            if len(some) >= 20:
                of = [[sum(x) / len(some) for x in zip(*(score(at(w), named[lang, w]) for w in some))] for _, at in ways[:2]]
                print(f"{lang} {len(some):4d} words with {a} relatives and more: first 10 and nDCG {of[0][0]:.3f} {of[0][4]:.3f} -> {of[1][0]:.3f} {of[1][4]:.3f}")
        # Only words that one of the two lists has: many are in no dictionary.
        from_ = [(w, m) for w in rows if (lang, w) in app and (m := made.get((lang, w), set()) & {*rows[w], *app[lang, w]})]
        if len(from_) >= 20:
            of = [[sum(any(x in m for x in at(w)[:k]) for w, m in from_) / len(from_) for k in (1, 3, 5, 10)] for _, at in ways[:2]]
            for (name, _), m in zip(ways, of):
                base[name].append(m)
            print(f"{lang} {len(from_):4d} words made of another one, that first, among 3, 5, 10:", " -> ".join(" ".join(f"{x:.2f}" for x in m) for m in of))
        # The same with common relatives.
        some = [w for w in rows if (lang, w) in app and (lang, w) in usual]
        if len(some) >= 20:
            of = [[sum(len(usual[lang, w].intersection(at(w)[:k])) / min(k, len(usual[lang, w])) for w in some) / len(some) for k in (10, 20, 40)] for _, at in ways[:2]]
            for (name, _), m in zip(ways, of):
                often[name].append(m)
            print(f"{lang} {len(some):4d} words with common relatives, how many of them among the first 10, 20, 40:", " -> ".join(" ".join(f"{x:.2f}" for x in m) for m in of))
        t = sorted(took[lang])
        print(f"{lang} words among the first 40 of the web that no group of 0.8.2 has: {new:.1f}; 0.8.2 took {t[len(t) // 2]:.0f} ms, {t[len(t) * 9 // 10]:.0f} ms for one of ten")
        for w in show:
            if w in rows or (lang, w) in app:
                print(f"  {lang} {w}: 0.8.2: {', '.join(app.get((lang, w), [])[:24])}\n  {lang} {w}: web: {', '.join(rows[w][:24])}")
        families = os.path.join(os.path.dirname(os.path.abspath(__file__)), "hard", lang + ".txt")
        if os.path.exists(families):
            of = collections.defaultdict(set)
            for line in lines(families):
                all_ = {fold(w) for w in line.replace(":", " ").split()}
                for w in all_:
                    of[w] |= all_ - {w}
            of = {w: r for w, r in of.items() if (lang, w) in app and w in rows}
            for name, at in (("0.8.2", lambda w: app[lang, w]), ("web", lambda w: rows[w])):
                pairs = [(x in at(w)[:20], x in at(w)[:40], x in at(w)) for w, r in of.items() for x in r]
                far = {w: [x for x in r if x not in w and w not in x] for w, r in of.items()}
                first = [any(x in at(w)[:12] for x in r) for w, r in far.items() if r]
                if pairs and first:
                    m = [sum(x) / len(pairs) for x in zip(*pairs)] + [sum(first) / len(first)]
                    hard[name].append(m)
                    print(f"{lang} {name:6s} {len(of):4d} words of hard families:", " ".join(f"{x:.3f}" for x in m))
    for name, m in both.items():
        print(f"all {name:6s}            ", " ".join(f"{sum(x) / len(m):.3f}" for x in zip(*m)))
    for name, m in base.items():
        print(f"made {name:6s}           ", " ".join(f"{sum(x) / len(m):.3f}" for x in zip(*m)))
    for name, m in often.items():
        print(f"common {name:6s}         ", " ".join(f"{sum(x) / len(m):.3f}" for x in zip(*m)))
    for name, m in hard.items():
        print(f"hard {name:6s}           ", " ".join(f"{sum(x) / len(m):.3f}" for x in zip(*m)))
