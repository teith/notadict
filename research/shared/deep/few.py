"""few.py <judge> <gold> <folder>: how right the lists of webs are by the number of dictionaries that these were made of. The folder has lists out of
all dictionaries and folders inside with those out of a few, see round.sh. For the belief of the main list, and for two steps below it: how many of
a hundred words are right by their origins, and how many right ones each word asked for has"""
import collections, os, re, subprocess, sys

judge, gold, folder = sys.argv[1:4]
STEPS = [(0.95, 2), (0.8, 0.95), (0.65, 0.8)]
sets = {"all": [folder]}
for name in sorted(os.listdir(folder)):
    if m := re.match(r"(\d+|m)[a-z0-9]$", name):
        sets.setdefault({"m": "one, of one language"}.get(m[1], m[1]), []).append(f"{folder}/{name}")


def lang(path, l):
    n = collections.Counter()
    rows = [r.split("\t") for r in open(f"{path}/{l}.top.tsv", encoding="utf-8")]
    said = subprocess.run([judge, "ask", gold, l], input="".join(f"{r[0]}\t{r[1]}\n" for r in rows), capture_output=True, text=True).stdout.split()
    if len(said) != len(rows):
        return None
    for r, g in zip(rows, map(int, said)):
        for i, (a, b) in enumerate(STEPS):
            if a <= float(r[2]) < b:
                n[i, "right" if g >= 2 else "wrong" if g < 0 else "unknown"] += 1
    n["words"] = len({r[0] for r in rows})
    return n


def line(name, n):
    parts = []
    for i in range(len(STEPS)):
        a, b = n[i, "right"], n[i, "wrong"]
        parts.append((f"{100 * a / (a + b):5.1f}" if a + b >= 20 else "    –") + f" {a / max(1, n['words']):6.2f}")
    print(f"{name:22} {n['words']:6}  " + " | ".join(parts))


print("dictionaries            words  " + " | ".join(f"from {a:<7}" for a, _ in STEPS))
own = {}
for size in sorted(sets, key=lambda s: (s != "all", not s.isdigit(), int(s) if s.isdigit() else 0)):
    total = collections.Counter()
    for path in sets[size]:
        for name in sorted(os.listdir(path)):
            if name.endswith(".top.tsv") and (n := lang(path, name[:-8])):
                total.update(n)
                if size == "all":
                    own[name[:-8]] = n
    line(size, total)
print()
for l, n in own.items():
    line(l, n)
