"""words.py <gold> <usual.tsv.gz> <per language> <out>: words to judge lists by, of those whose origins are known, half of them usual ones"""
import collections, glob, gzip, os, random, sys

gold, usual, n, out = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
SAME = {"nb": ["no"], "sh": ["sr", "hr", "bs"]}
often = collections.defaultdict(set)
for line in gzip.open(usual, "rt", encoding="utf-8"):
    l, w = line.rstrip("\n").split("\t")[:2]
    often[l].add(w)
rng = random.Random(5)
with open(out, "w", encoding="utf-8") as f:
    for path in sorted(glob.glob(f"{gold}/*.gold.gz")):
        lang = os.path.basename(path)[:-8]
        known = set()
        for x in gzip.open(path, "rt", encoding="utf-8"):
            if x[0] == "W":
                w = x.split("\t")
                if w[2][:1] != "f" and len(w[1]) > (1 if lang in ("ja", "zh", "ko") else 2):
                    known.add(w[1])
        first = sorted(known & often[lang])
        rest = sorted(known - set(first))
        rng.shuffle(first), rng.shuffle(rest)
        some = first[: n // 2]
        some += rest[: n - len(some)]
        for l in SAME.get(lang, [lang]):
            f.writelines(f"{l}\t{w}\n" for w in sorted(some))
