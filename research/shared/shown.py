"""How right the lists are as a reader sees them, by the origins of words.

shown.py <gold> <folder of the gold> <what `shared shown` wrote>: for each language how many of a hundred judged words are right, and how
many right ones a word has, in the main list, in its first ten, among those that are only possible, and in the list of 0.8.2 which knows
no webs. Then the main list and the possible ones by belief.
shown.py … own: how right the words of the list of 0.8.2 are, by what the web believes of them.
shown.py words <asked.tsv> <per language> <dictionaries.tsv or folder with webs> <out>: some words of each language to ask for"""
import collections, os, random, re, subprocess, sys

here = os.path.dirname(os.path.abspath(__file__))
three = dict(re.findall(r'\{"(\w{3})", "(\w+)"\}', open(os.path.join(here, "gold.hpp"), encoding="utf-8").read()))
# What the app calls a language that the gold has under another name.
app = {"nb": "no", "sh": "hr"}

if sys.argv[1] == "words":
    asked, n, webs, out = sys.argv[2], int(sys.argv[3]), sys.argv[4], sys.argv[5]
    by = collections.defaultdict(list)
    for r in open(asked, encoding="utf-8"):
        l, w = r.rstrip("\n").split("\t")[:2]
        c = three.get(l, l)
        by["sr" if l == "srp" else app.get(c, c)].append(w)
    rng = random.Random(7)
    with open(out, "w", encoding="utf-8") as f:
        for l in sorted(by):
            if os.path.exists(f"{webs}/web-{l}.web"):
                f.writelines(f"{l}\t{w}\n" for w in sorted(rng.sample(by[l], min(n, len(by[l])))))
    sys.exit()

gold, pack, file = sys.argv[1:4]
short = {"no": "nb", "sr": "sh", "hr": "sh"}
rows = collections.defaultdict(list)
for r in open(file, encoding="utf-8"):
    c = r.rstrip("\n").split("\t")
    if len(c) == 7:
        rows[c[0]].append(c)


def judged(lang, of):
    out = subprocess.run([gold, "ask", pack, short.get(lang, lang)], input="".join(f"{c[1]}\t{c[2]}\n" for c in of), capture_output=True, text=True).stdout.split()
    assert len(out) == len(of), (lang, len(out), len(of))
    return ["right" if int(g) >= 2 else "wrong" if int(g) < 0 else "unknown" for g in out]


def share(n, *key):
    a, b = n[(*key, "right")], n[(*key, "wrong")]
    return f"{100 * a / (a + b):5.1f}" if a + b >= 20 else "    –"


total = collections.Counter()
if sys.argv[4:] == ["own"]:
    bands = [(.95, 2), (.9, .95), (.85, .9), (.8, .85), (.7, .8), (.65, .7), (.5, .65), (.35, .5), (.2, .35), (0, .2), (-2, 0)]
    each = {}
    for lang, rs in sorted(rows.items()):
        rs = [c for c in rs if c[4] == "old"]
        n = each[lang] = collections.Counter()
        for c, g in zip(rs, judged(lang, rs)):
            n[next(i for i, (a, b) in enumerate(bands) if a <= float(c[3]) < b), g] += 1
        total.update(n)
    print("from  ", " ".join(f"{max(a, 0):9}" for a, _ in bands), "  (the last one: no web knows)")
    for lang, n in [*each.items(), ("all", total)]:
        if sum(n.values()) > 300:
            print(f"{lang:6}", " ".join(f"{share(n, i)}{n[i, 'right'] + n[i, 'wrong']:5}" for i in range(len(bands))))
    sys.exit()

bands = [(.95, 2), (.9, .95), (.85, .9), (.8, .85), (.65, .8), (.5, .65)]
places = ["list", "first", "maybe", "old", "old first"]
print("language words" + "".join(f" | {p:>10}" for p in places) + " | by belief: main list / possible, from " + " ".join(str(a) for a, _ in bands))


def line(lang, n, words):
    print(f"{lang:8} {words:5}" + "".join(f" | {share(n, p)} {n[p, 'right'] / words:5.2f}" for p in places) + " | " + " ".join(f"{share(n, 'list', i)}/{share(n, 'maybe', i)}" for i in range(len(bands))))


for lang, rs in sorted(rows.items()):
    words = len({c[1] for c in rs})
    n = collections.Counter()
    for c, g in zip(rs, judged(lang, rs)):
        n[c[4], g] += 1
        if c[4] in ("list", "old") and int(c[5]) < 10:
            n["first" if c[4] == "list" else "old first", g] += 1
        for i, (a, b) in enumerate(bands):
            if a <= float(c[3]) < b:
                n[c[4], i, g] += 1
    total.update(n)
    total["words"] += words
    if n["list", "right"] + n["list", "wrong"] >= 20:
        line(lang, n, words)
line("all", total, total["words"])
