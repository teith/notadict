"""words.py <folder of made> <out> <how many of each language> <languages>: words whose lists `shared shown` is to ask for. Half of them have made four
others and more, and half are any common words."""
import collections, gzip, random, sys

from wordfreq import available_languages, top_n_list

folder, out, many, langs = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4].split(",")
sys.path.insert(0, f"{sys.path[0]}/../origins")
from names import fold, norm

dice = random.Random(1)
with open(out, "w", encoding="utf-8") as f:
    for l in langs:
        of, made = {}, collections.Counter()
        for line in gzip.open(f"{folder}/{l}.tsv.gz", "rt", encoding="utf-8"):
            word, kind, _, same, up = line.rstrip("\n").split("\t")
            if kind != "n" and " " not in word and len(word) > 2:
                of[same.split(",")[0]] = word
            if not kind:
                made.update(x[:-2] for x in up.split(",") if x.endswith(":1"))
        bases = sorted({of[x] for x, n in made.items() if n >= 4 and x in of})
        code = {"no": "nb", "hr": "sh", "sr": "sh"}.get(l, l)
        own = set(of.values())
        common = sorted({fold(code, norm(code, w)) for w in top_n_list(code, 20000)} & own if code in available_languages() else own)
        some = set(dice.sample(bases, min(len(bases), many // 2)))
        common = [w for w in common if w not in some]
        some.update(dice.sample(common, min(len(common), many - len(some))))
        f.writelines(f"{l}\t{w}\n" for w in sorted(some))
        print(l, len(own), "words,", len(bases), "have made four and more,", len(some), "taken", file=sys.stderr)
