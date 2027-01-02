"""Collections as single readers have them, picked by chance out of a folder of dumps: `sets.json` for `shared ask` and a file of `dicts` for each.

readers.py <folder of dumps> <out folder>
"""
import collections, json, os, random, sys
from owndicts import line

# How many dictionaries of which direction. Where there are fewer, all of them.
PLANS = {
    "enru": {("eng", "rus"): 6, ("rus", "eng"): 2, ("eng", "eng"): 2},
    "deru": {("deu", "rus"): 6, ("rus", "deu"): 2, ("deu", "deu"): 2},
    "many": {("eng", "rus"): 4, ("rus", "eng"): 1, ("eng", "eng"): 1, ("deu", "rus"): 3, ("rus", "deu"): 1, ("fra", "rus"): 2, ("spa", "rus"): 2, ("ita", "rus"): 1},
}

if __name__ == "__main__":
    dumps, out = sys.argv[1:3]
    of = collections.defaultdict(list)
    for f in sorted(os.listdir(dumps)):
        if f.endswith(".meta.json") and "\t" not in f:
            with open(os.path.join(dumps, f), encoding="utf-8") as m:
                meta = json.load(m)
            row = line(f[:-10], meta)
            # Tiny ones and the one that takes three quarters of an hour are nobody's collection.
            if meta["entries"] >= 5000 and meta["indexed"] + meta["read"] < 600:
                of[tuple(row.split("\t")[1:3])].append(row)
    sets = {}
    for plan, wanted in PLANS.items():
        for seed in (1, 2, 3):
            rng, rows = random.Random(f"{plan}{seed}"), []
            for way, n in wanted.items():
                rows += rng.sample(of[way], min(n, len(of[way])))
            name = f"{plan}-{seed}"
            sets[name] = [r.split("\t")[0] for r in rows]
            os.makedirs(os.path.join(out, name), exist_ok=True)
            with open(os.path.join(out, name, "dicts.txt"), "w", encoding="utf-8") as o:
                o.write("\n".join(rows) + "\n")
            print(name, len(rows), "dictionaries")
    with open(os.path.join(out, "sets.json"), "w", encoding="utf-8") as o:
        json.dump(sets, o)
