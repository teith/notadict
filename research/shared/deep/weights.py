"""weights.py <pairs.tsv> <sheets>: what each sampled pair stands for, beside the sheets"""
import array, collections, sys

by = collections.defaultdict(dict)
for r in open(sys.argv[1], encoding="utf-8"):
    l, a, b, _, w = r.rstrip("\n").split("\t")
    by[l][a, b] = max(float(w), by[l].get((a, b), 0))
for l in by:
    try:
        rows = [r.rstrip("\n").split("\t")[:2] for r in open(f"{sys.argv[2]}/{l}.tsv", encoding="utf-8")]
    except FileNotFoundError:
        continue
    array.array("f", (by[l].get((a, b), by[l].get((b, a), 1.0)) for a, b in rows)).tofile(open(f"{sys.argv[2]}/{l}.w", "wb"))
