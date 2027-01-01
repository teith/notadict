"""sample.py <judge> <gold> <folder of bare pairs> <out> [per stratum]: labels pairs by origins and takes some of each word, of each label and of each step of belief"""
import collections, os, random, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

judge, gold, folder, out = sys.argv[1:5]
k = int(sys.argv[5]) if len(sys.argv) > 5 else 3
langs = sorted(f[:-4] for f in os.listdir(folder) if f.endswith(".tsv"))


def step(p, best):
    if p < 0.05:
        # From 1 on other forms of one of the two have led there, and from 3 on a dictionary names the one where it speaks of the other.
        return 7 if best >= 3 else 5 if best >= 1 else 0 if best >= 0.25 else 9
    # Below 0.2 the first look only keeps a pair for the next one.
    return 6 if p < 0.2 else 1 if p < 0.5 else 2 if p < 0.8 else 3 if p < 0.95 else 4


def one(l):
    rng = random.Random(l)
    path = f"{folder}/{l}.tsv"
    r = subprocess.run([judge, "ask", gold, l], stdin=open(path, "rb"), capture_output=True).stdout.split()
    by = collections.defaultdict(list)
    for line, g in zip(open(path, encoding="utf-8"), r):
        g = int(g)
        if g in (0, 1):
            continue
        a, b, p, best = line.rstrip("\n").split("\t")
        by[a, g > 0, step(float(p), float(best))].append((b, g))
    rows = []
    for (a, y, s), all_ in by.items():
        take = (min(1, len(all_)) if rng.random() < 0.3 else 0) if s == 9 else min(k, len(all_))
        rows += [(a, b, g, min(5.0, len(all_) / max(1, take))) for b, g in rng.sample(all_, take)]
    rows.sort()
    return l, rows, len(r)


with ThreadPoolExecutor(6) as e, open(out, "w", encoding="utf-8") as f:
    for l, rows, n in e.map(one, langs):
        f.writelines(f"{l}\t{a}\t{b}\t{g}\t{w:.2f}\n" for a, b, g, w in rows)
        y = sum(r[2] > 0 for r in rows)
        print(l, "pairs", n, "taken", len(rows), "right", y, "strangers", len(rows) - y)
