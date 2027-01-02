"""Lists of the web in other orders: which words should come first.

orders.py <lists.tsv.gz of the app> <set> <folder of the web> <folder of models> <editors.tsv.gz> <languages>
For each language, how many of the words that editors name are among the first ten, nDCG of the first 20, how often the word that a word is
made of comes first, and how many of the common relatives are among the first ten: in the order of 0.8.2, in that of the web, with other
strengths of its two rules (belief to a power, each further one of a kind for less), with trees that know the language but not the word, with
the words first that articles name, and with the places in both lists put together.
"""
import multiprocessing, os, sys

from lines import lines
from measure import fold, score
from shift import odds, trees


def kind(w, c):
    if w in c:
        return 0
    n = max(3, len(w) - 2)
    if len(w) > n and w[:n] in c:
        return 1
    return 2 if c in w else 3


def ordered(row, power=4, again=0.85, named=1):
    """`row`: word, numbers, what the trees say."""
    all_ = sorted(((s * x[0] ** power * (named if x[12] else 1), c) for c, x, s in row), key=lambda r: (-r[0], r[1]))
    many, out = [0] * 4, []
    for s, c in all_:
        k = kind(WORD[0], c)
        out.append((s * again ** min(many[k], 30), c))
        many[k] += 1
    return [c for _, c in sorted(out, key=lambda r: (-r[0], r[1]))]


WORD = [""]


def both(first, second, at=10):
    place = {}
    for all_ in first, second:
        for i, c in enumerate(all_):
            place[c] = place.get(c, 0) + 1 / (at + i)
    have = set(first)
    return sorted((c for c in place if c in have), key=lambda c: -place[c])


def of(lang):
    answers, which, web, models, editors = sys.argv[1:6]
    here = os.path.dirname(editors)
    lists = [{}, {}, {}, {}]
    for name, into in zip(("editors", "made", "common", "halves"), lists):
        for line in lines(os.path.join(here, name + ".tsv.gz")):
            l, w, words = line.rstrip("\n").split("\t")
            if l == lang:
                into[w] = set(words.split("|"))
    named, made, common, half = lists
    app = {}
    for line in lines(answers):
        f = line.rstrip("\n").split("\t")
        if len(f) < 5 or f[2] != which or f[0] != lang:
            continue
        key, a = fold(f[1]), []
        for g in f[5:]:
            what, _, words = g.partition("=")
            for w in map(fold, words.split("|")):
                if what == "family" and w and w != key and " " not in w and len(w) >= 3 and w not in a:
                    a.append(w)
        if key not in app or len(a) > len(app[key]):
            app[key] = a
    rows = {}
    for line in lines(os.path.join(web, lang + ".top.tsv")):
        w, c, p, _, *more = line.rstrip("\n").split("\t")
        if w in app and float(p) >= 0.2 and (len(named.get(w, ())) >= 3 or w in made or w in common):
            rows.setdefault(w, []).append((c, [float(p), *map(float, more)]))
    left, *halves = (trees(os.path.join(models, m + ".3.txt")) for m in (lang, "half0", "half1"))
    ways = {
        "0.8.2": lambda w, r, k: app[w],
        "web": lambda w, r, k: ordered(r),
        "power 2": lambda w, r, k: ordered(r, 2),
        "power 3": lambda w, r, k: ordered(r, 3),
        "power 6": lambda w, r, k: ordered(r, 6),
        "all kinds alike": lambda w, r, k: ordered(r, again=1),
        "named x3": lambda w, r, k: ordered(r, named=3),
        "named x100": lambda w, r, k: ordered(r, named=100),
        "known": lambda w, r, k: ordered(k),
        "known, x3": lambda w, r, k: ordered(k, named=3),
        "web and 0.8.2": lambda w, r, k: both(ordered(r), app[w]),
        "known and 0.8.2": lambda w, r, k: both(ordered(k), app[w]),
    }
    sums = {name: [[], [], [], []] for name in ways}
    for w, row in rows.items():
        WORD[0] = w
        r = [(c, x, 1 / (1 + 2.718281828 ** -odds(left, x))) for c, x in row]
        k = [(c, x, 1 / (1 + 2.718281828 ** -odds(halves["1" in half.get(w, ())], x))) for c, x in row]
        for name, way in ways.items():
            all_ = way(w, r, k)
            if len(e := named.get(w, ())) >= 3:
                s = score(all_, e)
                sums[name][0].append(s[0])
                sums[name][1].append(s[4])
            if m := made.get(w, set()) & {*(c for c, _ in row), *app[w]}:
                sums[name][2].append(bool(m.intersection(all_[:1])))
            if c := common.get(w):
                sums[name][3].append(len(c.intersection(all_[:10])) / min(10, len(c)))
    return lang, {name: [sum(x) / len(x) if x else 0 for x in s] for name, s in sums.items()}


if __name__ == "__main__":
    langs = sys.argv[6].split(",")
    with multiprocessing.Pool(min(len(langs), os.cpu_count())) as pool:
        told = dict(pool.map(of, langs, chunksize=1))
    print(" " * 16 + " ".join(f"{l:^23s}" for l in [*langs, "mean"]))
    for name in told[langs[0]]:
        all_ = [told[l][name] for l in langs]
        all_.append([sum(x) / len(langs) for x in zip(*all_)])
        print(f"{name:16s}" + " ".join(" ".join(f"{x:.3f}" for x in m) for m in all_))
