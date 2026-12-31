"""weights.py <pairs> <words of the test> <sheets>…: what each pair stands for, beside the sheets. Those of words of the test stand for nothing, that is how the teacher knows them"""
import array, collections, os, sys

by, test = collections.defaultdict(dict), collections.defaultdict(set)
for r in open(sys.argv[1], encoding="utf-8"):
    l, a, b, _, w = r.rstrip("\n").split("\t")
    by[l][a, b] = max(float(w), by[l].get((a, b), 0))
for r in open(sys.argv[2], encoding="utf-8"):
    l, a = r.rstrip("\n").split("\t")[:2]
    test[l].add(a)
for folder in sys.argv[3:]:
    for name in sorted(os.listdir(folder)):
        l, end = os.path.splitext(name)
        if end != ".tsv":
            continue
        rows = [r.rstrip("\n").split("\t")[:2] for r in open(f"{folder}/{name}", encoding="utf-8")]
        of = by[l]
        array.array("f", (0.0 if a in test[l] else of.get((a, b), of.get((b, a), 1.0)) for a, b in rows)).tofile(open(f"{folder}/{l}.w", "wb"))
