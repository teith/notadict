"""How well words that only marks tell apart are kept apart: "fordern" and "fördern", "côte" and "côté".

twins.py ask <dicts.tsv> <folder of the dumps> <folder of wiktionary-*.jsonl.gz> <lang>,… <out.tsv>
    words that are written in several ways, each with an article of its own in at least two dictionaries and in 35 of a hundred of
    those that have either, and for each of them the words that the editors of Wiktionary name with it:
    language, word without marks, word, "word|word"
twins.py score <words.tsv> <lang>,… <folder of the web>…
    for each web of how many of these words are among the first ten of the word itself, and how many of the first ten are named
    with its twin alone: when the word is asked for without its marks, and as it is written
"""
import collections, gzip, json, os, sys, unicodedata

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
from linguists import CODE, NAMED, WORD, fold, written
from lines import lines


def bare(s):
    """As the web has a word: without marks, and with "ss" for "ß"."""
    return fold(s).replace("ß", "ss")


def spelled(s):
    s = unicodedata.normalize("NFC", s.strip().lower())
    return s if s and len(s) <= 40 and all(c.isalpha() or unicodedata.category(c)[0] == "M" for c in s) else None


def ask(dicts, dumps, wiktionary, langs, out):
    dicts = [l.rstrip("\n").split("\t") for l in open(dicts, encoding="utf-8")]
    with open(out, "w", encoding="utf-8") as f:
        for lang in langs:
            have, both = collections.defaultdict(collections.Counter), collections.Counter()
            for d in dicts:
                path = os.path.join(dumps, d[0] + ".heads.gz")
                if d[1] != lang or not os.path.exists(path):
                    continue
                by = collections.defaultdict(lambda: collections.defaultdict(set))
                for line in gzip.open(path, "rt", encoding="utf-8", errors="replace"):
                    x = line.rstrip("\n").split("\t")
                    if len(x) == 5 and x[1] == "1" and spelled(x[4]):
                        by[x[3].replace("ß", "ss")][spelled(x[4])].add(x[2])
                for key, ways in by.items():
                    have[key].update(ways.keys())
                    ways = sorted(ways.items())
                    both.update((a, b) for i, (a, x) in enumerate(ways) for b, y in ways[i + 1:] if x - y and y - x)
            twins = collections.defaultdict(set)
            for (a, b), n in both.items():
                if n >= 2 and n >= 0.35 * max(have[bare(a)][a], have[bare(b)][b]):
                    twins[bare(a)] |= {a, b}
            named = collections.defaultdict(set)
            for line in gzip.open(os.path.join(wiktionary, f"wiktionary-{CODE[lang]}.jsonl.gz"), "rt", encoding="utf-8"):
                d = json.loads(line)
                w = written(d["w"], lang)
                if w in twins.get(bare(w), ()):
                    named[w] |= {x for k in NAMED for x in (written(x, lang) for x in d.get(k, [])) if WORD.match(x) and bare(x) != bare(w)}
            for key in sorted(twins):
                # Those with "ß" and "ss" are most often one word in the old spelling and in the new one.
                if sum(1 for w in twins[key] if named[w]) > any("ß" in w for w in twins[key]):
                    for w in sorted(twins[key]):
                        f.write("\t".join([lang, key, w, "|".join(sorted(named[w]))]) + "\n")


def score(words, langs, webs):
    rows = collections.defaultdict(dict)
    for line in open(words, encoding="utf-8"):
        lang, key, w, names = line.rstrip("\n").split("\t")
        if lang in langs:
            rows[lang, key][w] = {bare(x) for x in names.split("|") if x}
    for web in webs:
        print(f"== {web}\n{'':6} {'words':>6} | {'named':>11}   {'its twin’s':>11}   (first ten; without marks and with them)")
        for lang in langs:
            apart, one = collections.defaultdict(list), collections.defaultdict(list)
            for line in open(os.path.join(web, lang + ".twins.tsv"), encoding="utf-8"):
                f = line.rstrip("\n").split("\t")
                if f[1] == "family":
                    apart[f[0]].append(f[2])
            for line in lines(os.path.join(web, lang + ".top.tsv")):
                w, c = line.split("\t")[:2]
                one[w].append(c)
            n, right, strange = 0, [0.0, 0.0], [0.0, 0.0]
            for (l, key), ways in rows.items():
                for w, named in ways.items() if l == lang and key in one else ():
                    if not named:
                        continue
                    others = set().union(*(x for v, x in ways.items() if v != w)) - named
                    n += 1
                    for i, row in enumerate((one[key], apart[w])):
                        right[i] += len(named & set(row[:10])) / min(10, len(named))
                        strange[i] += len(others & set(row[:10]))
            if n:
                print(f"{lang:6} {n:6} | {right[0] / n:5.3f} {right[1] / n:5.3f}   {strange[0] / n:5.2f} {strange[1] / n:5.2f}")


if __name__ == "__main__":
    if sys.argv[1] == "ask":
        ask(*sys.argv[2:5], sys.argv[5].split(","), sys.argv[6])
    else:
        score(sys.argv[2], sys.argv[3].split(","), sys.argv[4:])
