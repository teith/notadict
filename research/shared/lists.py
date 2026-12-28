"""The common lists out of the answers of the app: a line for each word and set of dictionaries, words only.

lists.py <answers folder> <out.tsv.gz>
Columns: language, word, set, number of dictionaries, milliseconds, then a column "kind=word|word" for each group.
"""
import glob, gzip, json, sys

src, out = sys.argv[1:3]
n = 0
with gzip.open(out, "wt", encoding="utf-8") as f:
    for path in sorted(glob.glob(src + "/*.jsonl.gz")):
        for line in gzip.open(path, "rt", encoding="utf-8"):
            row = json.loads(line)
            for name, s in row["sets"].items():
                groups = [g["kind"] + "=" + "|".join(w.replace("\t", " ") for p in g["parts"] for w in p["words"]) for g in s["groups"] or []]
                f.write("\t".join([row["lang"], row["word"], name, str(s["n"]), f"{s['ms']:.1f}"] + groups) + "\n")
                n += 1
print(n, "lines")
