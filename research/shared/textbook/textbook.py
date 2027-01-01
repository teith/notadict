"""textbook.py pairs <pairs.txt>: writes the pairs as `shared paronyms` reads them.
textbook.py judge <what `shared paronyms` wrote> [<language>,…]: how many of the akin ones the lists have, and how many of the strangers, from a belief of 0.95 (the main list),
0.8 and 0.65 (the possible ones) on, and how many of those that folk etymology has joined; then the akin ones that are lacking and the strangers that are believed in."""
import collections, sys

def pairs(path):
    for line in open(path, encoding="utf-8"):
        if line.startswith("# ") or len(line) < 6:
            continue
        lang, sign, rest = line.rstrip("\n").split(" ", 2)
        for pair in rest.split(", "):
            a, b = pair.split(" ")
            yield lang, sign, a, b

def judge(path, want):
    cuts = (0.95, 0.8, 0.65)
    n, lacking, missed, wrong = collections.defaultdict(lambda: [0] * 4), 0, collections.defaultdict(list), collections.defaultdict(list)
    for line in open(path, encoding="utf-8"):
        lang, kind, akin, a, b, p, own = line.rstrip("\n").split("\t")
        akin = "~" if kind == "folk" else akin
        if want and lang not in want:
            continue
        if p == "-":
            lacking += 1
            continue
        p = float(p)
        for k in (lang, "all"):
            row = n[k, akin]
            row[0] += 1
            for i, c in enumerate(cuts):
                row[1 + i] += p >= c
        if akin == "1" and p < cuts[2]:
            missed[lang].append(f"{a} {b} {p:.2f}")
        if akin == "0" and p >= cuts[2]:
            wrong[lang].append(f"{a} {b} {p:.2f}")
    print(f"{lacking} pairs with a word that no dictionary has")
    print("%-5s%34s%34s%34s" % ("", "akin, of them from .95 .8 .65 on", "strangers, of them from there on", "folk etymologies, of them"))
    for k in ["all"] + sorted({k for k, _ in n} - {"all"}):
        print("%-5s" % k + "".join("%10d%8.1f%8.1f%8.1f" % (r[0], *(100 * v / max(1, r[0]) for v in r[1:])) for r in (n[k, "1"], n[k, "0"], n[k, "~"])))
    for name, all in (("lacking", missed), ("believed in", wrong)):
        for lang in sorted(all):
            print(f"{name}, {lang}: " + ", ".join(all[lang]))

if sys.argv[1] == "pairs":
    for lang, sign, a, b in pairs(sys.argv[2]):
        print(lang, "folk" if sign == "~" else "taught", int(sign == "="), a, b, sep="\t")
else:
    judge(sys.argv[2], set(sys.argv[3].split(",")) if len(sys.argv) > 3 else set())
