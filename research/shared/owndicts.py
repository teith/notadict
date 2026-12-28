"""Lines of `dicts` for `shared web` out of what the app knows of the dictionaries by itself. Those without languages have empty ones: the web tells them.

owndicts.py <folder of dumps> [<beginning of names>]
"""
import collections, json, os, sys

THREE = dict(zip("af ar bg ca cs cy da de el en eo es et fa fi fr ga he hi hr hu hy id is it ja ka kk ko la lt lv mk nl no pl pt ro ru sa sk sl sq sr sv sw tg th tr tt uk uz vi zh".split(),
                 "afr ara bul cat ces cym dan deu ell eng epo spa est fas fin fra gle heb hin hrv hun hye ind isl ita jpn kat kaz kor lat lit lav mkd nld nor pol por ron rus san slk slv sqi srp swe swh tgk tha tur tat ukr uzb vie zho".split()))
folder, start = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else ""
left, langs = 0, collections.Counter()
for f in sorted(os.listdir(folder)):
    if not f.endswith(".meta.json") or not f.startswith(start):
        continue
    with open(os.path.join(folder, f), encoding="utf-8") as m:
        d = json.load(m)
    if "\t" in f:
        continue
    a, b = d.get("from") or "", d.get("to") or ""
    a, b = THREE.get(a, a), THREE.get(b, b)
    left += not a
    langs[a or "?"] += 1
    print(f[:-10], a, b, 0, 0, 1, sep="\t")
print(sum(langs.values()), "dictionaries,", left, "without languages;", ", ".join(f"{k} {n}" for k, n in langs.most_common(24)), file=sys.stderr)
