"""The same measures for several webs side by side.

variants.py <lists.tsv.gz of the app> <set> <editors.tsv.gz> <languages> <words> <folder of a web>…
Tables with a line for each language and a column for the app and for each web: editors' words among the first 10, nDCG, pairs of hard
families among the first 40 and anywhere, words with another form of the root among the first 12, and the first 10 of words with more
than 200 relatives. Then the first words of each web for single words (a language and a word: "deu:ziehen,eng:repel").
"""
import collections, os, re, subprocess, sys

from lines import lines

HERE = os.path.dirname(os.path.abspath(__file__))
WHAT = ["first 10", "nDCG", "hard, first 40", "hard, anywhere", "hard, another form", "first 10, 200 relatives and more"]

if __name__ == "__main__":
    lists, which, editors, langs, words, *webs = sys.argv[1:]
    table = collections.defaultdict(dict)
    for i, web in enumerate(webs):
        out = subprocess.run([sys.executable, os.path.join(HERE, "measure.py"), lists, which, web, editors, langs], capture_output=True, text=True)
        print(out.stderr[-2000:], end="", file=sys.stderr)
        for line in out.stdout.splitlines():
            f = re.match(r"(\w+) (0\.8\.2|web)\s+(?:\d+ words)?( of hard families:)?\s*([\d. ]+)", line)
            many = re.match(r"(\w+)\s+\d+ words with 200 relatives and more: .* ([\d.]+) [\d.]+ -> ([\d.]+)", line)
            if many:
                table[WHAT[5]][many[1], 0], table[WHAT[5]][many[1], i + 1] = many[2], many[3]
            elif f and f[1] not in ("made", "common"):
                at, v = (0 if f[2] == "0.8.2" else i + 1), f[4].split()
                hard = f[3] or f[1] == "hard"
                lang = "mean" if f[1] in ("all", "hard") else f[1]
                for what, k in ((WHAT[2], 1), (WHAT[3], 2), (WHAT[4], 3)) if hard else ((WHAT[0], 0), (WHAT[1], 4)):
                    table[what][lang, at] = v[k]
    names = ["0.8.2", *(os.path.basename(w) for w in webs)]
    for what in WHAT:
        print(f"== {what}\n     " + " ".join(f"{n[-7:]:>7s}" for n in names))
        for lang in [*langs.split(","), "mean"]:
            if (lang, 0) in table[what]:
                print(f"{lang:4s} " + " ".join(f"{table[what].get((lang, i), '-'):>7s}" for i in range(len(names))))
    for lang, word in (w.split(":") for w in words.split(",") if w):
        for web in webs:
            rows = (line.split("\t", 3) for line in lines(os.path.join(web, lang + ".top.tsv")))
            print(f"{word}, {os.path.basename(web)}:", ", ".join([r[1] for r in rows if r[0] == word][:24]))
