"""words.py <gold> <folder with .words> <words of the test> <usual.tsv.gz> <per language> <out> <test out> <test per language>: words to teach with, half of them usual ones and none of the test; and words of the test that the gold knows, or others if there are too few"""
import collections, gzip, os, random, re, sys

gold, webs, test, usual, n, out, tout, tn = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4], int(sys.argv[5]), sys.argv[6], sys.argv[7], int(sys.argv[8])
here = os.path.dirname(os.path.abspath(__file__))
code = dict(re.findall(r'\{"(\w{3})", "(\w+)"\}', open(os.path.join(here, "..", "gold.hpp"), encoding="utf-8").read()))
asked, often = collections.defaultdict(list), collections.defaultdict(list)
for r in open(test, encoding="utf-8"):
    l, w = r.rstrip("\n").split("\t")[:2]
    asked[l].append(w)
for r in gzip.open(usual, "rt", encoding="utf-8"):
    l, w = r.rstrip("\n").split("\t")
    often[l].append(w)
with open(out, "w", encoding="utf-8") as f, open(tout, "w", encoding="utf-8") as t:
    for name in sorted(os.listdir(webs)):
        if not name.endswith(".words"):
            continue
        l = name[:-6]
        c = code.get(l, l)
        path = f"{gold}/{c}.gold.gz"
        if not os.path.exists(path):
            print(l, "no gold")
            continue
        rng = random.Random(l)
        have = set(open(f"{webs}/{name}", encoding="utf-8").read().split("\n"))
        words, known = set(), set()
        no = set(asked[l])
        for x in gzip.open(path, "rt", encoding="utf-8"):
            if x[0] == "W":
                w = x.split("\t")
                if w[2][:1] != "f" and w[1] in have and len(w[1]) > (1 if c in ("ja", "zh", "ko") else 2):
                    (known if w[1] in no else words).add(w[1])
        if len(known) < tn:
            more = set(rng.sample(sorted(words), min(tn - len(known), len(words) // 5)))
            known |= more
            words -= more
        usual_ = [w for w in often[{"nb": "nb", "nn": "nb"}.get(c, c)] if w in words]
        take = set(rng.sample(usual_, min(n // 2, len(usual_))))
        rest = sorted(words - take)
        take |= set(rng.sample(rest, min(n - len(take), len(rest))))
        f.writelines(f"{l}\t{w}\n" for w in sorted(take))
        some = sorted(rng.sample(sorted(known), min(tn, len(known))))
        t.writelines(f"{l}\t{w}\n" for w in some)
        print(l, len(have), "in the list,", len(words), "with an origin,", len(usual_), "of them usual, taken", len(take), "and", len(some), "for the test")
