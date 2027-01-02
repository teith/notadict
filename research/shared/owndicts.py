"""Lines of `dicts` for `shared web` out of what the app knows of the dictionaries by itself. Those without languages have empty ones: the web tells them.

owndicts.py <folder of dumps> [<beginning of names>]
"""
import collections, json, os, sys

THREE = dict(zip("af ar bg ca cs cy da de el en eo es et fa fi fr ga he hi hr hu hy id is it ja ka kk ko la lt lv mk nl no pl pt ro ru sa sk sl sq sr sv sw tg th tr tt uk uz vi zh".split(),
                 "afr ara bul cat ces cym dan deu ell eng epo spa est fas fin fra gle heb hin hrv hun hye ind isl ita jpn kat kaz kor lat lit lav mkd nld nor pol por ron rus san slk slv sqi srp swe swh tgk tha tur tat ukr uzb vie zho".split()))


def line(name, meta):
    """A line of `dicts`, out of what the app tells of a dictionary."""
    langs = [meta.get(k) or "" for k in ("from", "to")]
    return "\t".join([name, *(THREE.get(l, l) for l in langs), "0", "0", "1"])


if __name__ == "__main__":
    folder, start = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else ""
    langs = collections.Counter()
    for f in sorted(os.listdir(folder)):
        if not f.endswith(".meta.json") or not f.startswith(start) or "\t" in f:
            continue
        with open(os.path.join(folder, f), encoding="utf-8") as m:
            row = line(f[:-10], json.load(m))
        langs[row.split("\t")[1] or "?"] += 1
        print(row)
    print(sum(langs.values()), "dictionaries,", langs["?"], "without languages;", ", ".join(f"{k} {n}" for k, n in langs.most_common(24)), file=sys.stderr)
