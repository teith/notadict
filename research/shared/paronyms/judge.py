"""judge.py <what `shared paronyms` wrote> [<language>,… or - [<how many strangers>]]: how many of the pairs that look alike the lists call akin, of strangers and of
relatives, from a belief of 0.95 (the main list), 0.8 and 0.65 (the possible ones) on; and the strangers that they are surest of."""
import collections, sys

want = set(sys.argv[2].split(",")) - {"-"} if len(sys.argv) > 2 else set()
show = int(sys.argv[3]) if len(sys.argv) > 3 else 40
CUTS = (0.95, 0.8, 0.65)
n = collections.defaultdict(lambda: [0] * (1 + len(CUTS)))
wrong, lacking = [], 0
for line in open(sys.argv[1], encoding="utf-8"):
    lang, kind, akin, a, b, p, own = line.rstrip("\n").split("\t")
    if want and lang not in want:
        continue
    if p == "-":
        lacking += 1
        continue
    p = float(p)
    if akin == "1" and p == 1:
        continue  # forms of one word
    for k in ((lang, akin), (kind, akin), ("all", akin)):
        n[k][0] += 1
        for i, c in enumerate(CUTS):
            n[k][1 + i] += p >= c
    if akin == "0":
        wrong.append((p, lang, a, b, own))
print(lacking, "pairs with a word that no web has")
print("%-6s %s" % ("", "".join("%38s" % t for t in ("strangers, of them from .95 .8 .65", "relatives, of them from .95 .8 .65"))))
for k in [k for k in ("all", "more", "ends", "one")] + sorted({k for k, _ in n} - {"all", "more", "ends", "one"}):
    print("%-6s" % k, "".join("%14d %7.1f %7.1f %7.1f" % (n[k, x][0], *(100 * v / max(1, n[k, x][0]) for v in n[k, x][1:])) for x in "01"))
wrong.sort(reverse=True)
print("; ".join(f"{l} {a}/{b} {p:.2f} ({own})" for p, l, a, b, own in wrong[:show]))
