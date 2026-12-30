"""The heads of the lists of single words with what the order has seen of each relative, and where 0.8.2 has them.

look.py <lists.tsv.gz of the app> <set> <folder of the web> <editors.tsv.gz> <language> <word,…> [<so many of each>]
"""
import os, sys

from lines import lines
from measure import fold

NAMES = "belief order p1 dc own ln inside start least voices rel pop vop called voice rule".split()
SHOWN = "belief p1 dc voices ln start least called voice rule".split()


def main():
    answers, which, web, editors, lang, words = sys.argv[1:7]
    most = int(sys.argv[7]) if len(sys.argv) > 7 else 20
    asked = words.split(",")
    named, app, of = {}, {}, {}
    for line in lines(editors):
        l, w, x = line.rstrip("\n").split("\t")
        if l == lang and w in asked:
            named[w] = set(x.split("|"))
    for line in lines(answers):
        f = line.rstrip("\n").split("\t")
        if len(f) < 5 or f[2] != which or f[0] != lang or fold(f[1]) not in asked:
            continue
        key, a = fold(f[1]), []
        for g in f[5:]:
            what, _, some = g.partition("=")
            for w in map(fold, some.split("|")):
                if what == "family" and w and w != key and " " not in w and len(w) >= 3 and w not in a:
                    a.append(w)
        if len(a) > len(app.get(key, ())):
            app[key] = a
    for line in lines(os.path.join(web, lang + ".top.tsv")):
        f = line.rstrip("\n").split("\t")
        if f[0] in asked:
            of.setdefault(f[0], []).append((f[1], dict(zip(NAMES, map(float, f[2:])))))
    for w in asked:
        row, old = of.get(w, []), app.get(w, [])
        place = {c: i + 1 for i, (c, _) in enumerate(row)}
        print("==", w, len(row), "in the web,", len(old), "in 0.8.2,", len(named.get(w, ())), "named by editors;", " ".join(SHOWN))
        shown = [c for c, _ in row[:most]] + [c for c in old[:most] if place.get(c, 1e9) > most]
        have = dict(row)
        for c in shown:
            x = have.get(c)
            print(f"  {place.get(c, '-'):>4} {old.index(c) + 1 if c in old else '-':>4} {'*' if c in named.get(w, ()) else ' '} {c:20s}", " ".join(f"{x.get(n, 0):.2f}" for n in SHOWN) if x else "")


main()
