"""pairs.py <gold> <folder of the gold> <usual.tsv.gz> <out> [<common words> <words asked>]: pairs of common words that look alike, and whether they are akin.

"hombre" and "hombro", "Leber" and "Leder", "fate" and "fat": what a reader looks for first who wants to know if a list can be trusted. Kinds:
  more   one is the other with up to three letters more at its end
  ends   three letters or more at the beginning are the same, and each has up to two others behind them
  one    one letter is another one, is missing or is one too many, not at the end
Lines: language, kind, 1 for akin and 0 for strangers, the two words. Each word that is asked for brings all its pairs."""
import collections, gzip, random, subprocess, sys, unicodedata

gold, pack, usual, out = sys.argv[1:5]
common, asked = (int(sys.argv[5]), int(sys.argv[6])) if len(sys.argv) > 6 else (12000, 1500)

def fold(w):
    w = unicodedata.normalize("NFD", w.lower()).replace("ß", "ss")
    return unicodedata.normalize("NFC", "".join(c for c in w if unicodedata.category(c) != "Mn"))

words = collections.defaultdict(dict)
for line in gzip.open(usual, "rt", encoding="utf-8"):
    lang, _, w = line.rstrip("\n").partition("\t")
    if len(words[lang]) < common:
        w = fold(w)
        if len(w) >= 3 and w.isalpha():
            words[lang].setdefault(w)

def pairs(all):
    """Each kind, without a comparison of all with all."""
    known, heads, holes = set(all), collections.defaultdict(list), collections.defaultdict(list)
    for w in all:
        for n in range(max(3, len(w) - 2), len(w) + 1):
            heads[w[:n]].append(w)
        for i in range(len(w)):
            holes[w[:i] + "_" + w[i + 1:]].append(w)
    found = {}
    def add(a, b, kind):
        if a != b:
            found.setdefault((min(a, b), max(a, b)), kind)
    for w in all:
        for n in range(1, 4):
            if len(w) - n >= 3 and w[:-n] in known:
                add(w, w[:-n], "more")
    for some in heads.values():
        for i, a in enumerate(some):
            for b in some[i + 1:]:
                add(a, b, "ends")
    for some in holes.values():
        for i, a in enumerate(some):
            for b in some[i + 1:]:
                add(a, b, "one")
    for w in all:
        for i in range(len(w) - 1):
            if len(w) > 3 and w[:i] + w[i + 1:] in known:
                add(w, w[:i] + w[i + 1:], "one")
    return found

rng = random.Random(1)
with open(out, "w", encoding="utf-8") as to:
    for lang, own in sorted(words.items()):
        own = list(own)
        some = set(rng.sample(own, min(asked, len(own))))
        found = [(a, b, k) if a in some else (b, a, k) for (a, b), k in sorted(pairs(own).items()) if a in some or b in some]
        ask = "".join(f"{a}\t{b}\n" for a, b, _ in found)
        said = subprocess.run([gold, "ask", pack, lang], input=ask, capture_output=True, text=True, encoding="utf-8").stdout.split()
        n = collections.Counter()
        for (a, b, k), r in zip(found, said):
            if r != "0":
                n[k, int(r) > 0] += 1
                to.write(f"{lang}\t{k}\t{int(int(r) > 0)}\t{a}\t{b}\n")
        print(lang, len(own), "words,", len(found), "pairs,", ", ".join(f"{k} {n[k, True]} akin {n[k, False]} strangers" for k in ("more", "ends", "one")))
