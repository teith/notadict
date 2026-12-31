"""limits.py <gold> <folder of the gold> <what `shared shown` wrote> [<language>,…]: what other limits would make of the lists that a reader sees. The main list has the
words from a belief on, and those from a lesser one that the list of 0.8.2 has too; what is left from `possible` on stands apart, ten words at most. For each choice:
how many of a hundred judged words are right, and how many right ones a word has, in the main list, in its first ten and among those that are only possible."""
import collections, os, re, subprocess, sys

here = os.path.dirname(os.path.abspath(__file__))
three = dict(re.findall(r'\{"(\w{3})", "(\w+)"\}', open(os.path.join(here, "..", "gold.hpp"), encoding="utf-8").read()))
short = {"no": "nb", "sr": "sh", "hr": "sh"}
gold, pack, file = sys.argv[1:4]
only = set(sys.argv[4].split(",")) if len(sys.argv) > 4 else None
rows = collections.defaultdict(list)
for r in open(file, encoding="utf-8"):
    c = r.rstrip("\n").split("\t")
    if len(c) == 7 and (not only or c[0] in only):
        rows[c[0]].append(c)
words = {}
for lang, rs in rows.items():
    out = subprocess.run([gold, "ask", pack, short.get(lang, lang)], input="".join(f"{c[1]}\t{c[2]}\n" for c in rs), capture_output=True, text=True).stdout.split()
    assert len(out) == len(rs), lang
    for c, g in zip(rs, out):
        words.setdefault((lang, c[1]), []).append((c[4], int(c[5]), c[2], float(c[3]), 1 if int(g) >= 2 else -1 if int(g) < 0 else 0))
ENOUGH = 10
def shown(sure, agreed, less, possible, more):
    """`less`: enough for one of the first ten where there are ten sure ones, `more`: for the possible ones there."""
    n = collections.Counter()
    for rs in words.values():
        old = {w for place, _, w, _, _ in rs if place == "old"}
        all = sorted((r for r in rs if r[0] in ("list", "maybe")), key=lambda r: (r[0] == "maybe", r[1]))
        many = sum(r[3] >= sure for r in all) >= ENOUGH
        main = [r for r in all if r[3] < 0 and r[0] == "list" or r[3] >= sure or r[3] >= agreed and r[2] in old or many and r[0] == "list" and r[1] < ENOUGH and r[3] >= less]
        rest = [r for r in all if r not in main and r[3] >= (more if len(main) >= ENOUGH else possible)][:10]
        for name, some in (("main", main), ("first", main[:10]), ("few" if len(main) < ENOUGH else "many", rest), ("maybe", rest)):
            n.update((name, r[4]) for r in some)
    part = lambda k: f"{100 * n[k, 1] / max(1, n[k, 1] + n[k, -1]):5.1f} {n[k, 1] / len(words):5.2f}"
    print(f"{sure:5} {agreed:4} {less:4} {possible:4} {more:4} | " + " | ".join(part(k) for k in ("main", "first", "maybe", "few", "many")))
print(f"{len(words)} words\nsure agreed less possible more | main list right, per word | first ten | possible right, per word | those below fewer than ten sure ones | those beside more")
for sure in (.9, .925, .95, .97):
    for agreed in (.5, .8, .9):
        for possible in (.65, .8):
            shown(sure, agreed, 1, possible, possible)
for agreed in (.5, .8):
    for less in (.9, 1):
        for possible, more in ((.5, .65), (.5, .8), (.65, .8), (.65, .9)):
            shown(.95, agreed, less, possible, more)
