"""Where the words that the editors of Wiktionary name stand in the lists of the app and in those of the web.

gap.py <lists.tsv.gz of the app> <set> <folder of the web> <editors.tsv.gz> <languages> [<so many examples>]
A table of places in both, of what kind the words are that only one of the two has among its first ten, how the other words of
the first ten of the web look, and single examples of what was lost: word, other word, its place in 0.8.2 and in the web, belief.
"""
import collections, gzip, os, random, sys

from measure import fold

NOWHERE = 10**6
PLACES = ["1-10", "11-40", "41+", "none"]


def place(i):
    return 0 if i < 10 else 1 if i < 40 else 2 if i < NOWHERE else 3


def look(w, c):
    return "longer" if w in c else "shorter" if c in w else "same start" if c[:3] == w[:3] else "else"


if __name__ == "__main__":
    lists, which, web, editors, langs = sys.argv[1:6]
    most = int(sys.argv[6]) if len(sys.argv) > 6 else 30
    for lang in langs.split(","):
        app, rows = {}, collections.defaultdict(list)
        for line in gzip.open(lists, "rt", encoding="utf-8", errors="replace"):
            f = line.rstrip("\n").split("\t")
            if len(f) < 5 or f[2] != which or f[0] != lang:
                continue
            key, a = fold(f[1]), []
            for g in f[5:]:
                kind, _, words = g.partition("=")
                for w in map(fold, words.split("|")):
                    if kind == "family" and w and w != key and " " not in w and len(w) >= 3 and w not in a:
                        a.append(w)
            if key not in app or len(a) > len(app[key]):
                app[key] = a
        named = {}
        for line in gzip.open(editors, "rt", encoding="utf-8"):
            l, w, words = line.rstrip("\n").split("\t")
            if l == lang:
                named[w] = set(words.split("|"))
        for line in open(os.path.join(web, lang + ".top.tsv"), encoding="utf-8"):
            f = line.split("\t", 3)
            rows[f[0]].append((f[1], float(f[2])))
        words = sorted(w for w, e in named.items() if len(e) >= 3 and w in app and w in rows)
        table, lost, by = [[0] * 4 for _ in range(4)], [], []
        out, won, why, others = (collections.Counter() for _ in range(4))
        for w in words:
            shown = [c for c, p in rows[w] if p >= 0.2]
            believed, here, there = dict(rows[w]), {c: i for i, c in enumerate(shown)}, {c: i for i, c in enumerate(app[w])}
            for c in named[w]:
                i, j = there.get(c, NOWHERE), here.get(c, NOWHERE)
                table[place(i)][place(j)] += 1
                if i < 10 <= j:
                    lost.append(f"{w} {c} {i + 1}/{'-' if j == NOWHERE else j + 1} {believed[c]:.2f}" if c in believed else f"{w} {c} {i + 1}/-")
                    out[look(w, c)] += 1
                    why["not in the row" if j == NOWHERE else "further down"] += 1
                elif j < 10 <= i:
                    won[look(w, c)] += 1
            others.update(look(w, c) for c in shown[:10] if c not in named[w])
            by.append((sum(c in named[w] for c in shown[:10]) - sum(c in named[w] for c in app[w][:10]), w))
        print(f"== {lang}: {len(words)} words; lines: place in 0.8.2, columns: place in the web\n        " + " ".join(f"{n:>6s}" for n in PLACES))
        for n, r in zip(PLACES, table):
            print(f"{n:>7s} " + " ".join(f"{x:6d}" for x in r))
        print(f"lost from the first ten: {dict(out)}, {dict(why)}\nwon: {dict(won)}\nothers among the first ten of the web: {dict(others)}")
        print("some that were lost:", "; ".join(random.Random(3).sample(lost, min(most, len(lost)))))
        by.sort()
        print("worst:", ", ".join(f"{w} {n}" for n, w in by[:20]) + "\nbest:", ", ".join(f"{w} {n:+d}" for n, w in by[-12:]))
