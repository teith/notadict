"""Sheets and lists without their words, to learn from dictionaries that may not leave the Mac. What is right is marked there, by lists that
everybody can have, and only numbers are kept. teach.py reads both kinds.

wordless.py sheets <folder> <words.tsv> <akin.tsv.gz> <out>
    <folder> has a folder for each collection as sheets.sh makes them, `all` and smaller ones. Beside the numbers themselves
    <language>.who gets four for each line: the line of the word asked for in words.tsv, the place of the other one among
    those that linguists hold together with it (akin.tsv.gz of linguists.py), what was judged by eye (-2 if nobody has), and
    the line of the same pair in the sheet of `all`. -1 where there is none.
wordless.py lists <folder> <words.tsv> <editors.tsv.gz> <made.tsv.gz> <out>
    <language>.list, for each line of <language>.top.tsv: the line of the word asked for, the places of the other one among
    the editors' words, among those that the word is made of and in its hard family (-1), and the numbers of the line. With
    a copy of words.tsv.
"""
import array, collections, gzip, os, shutil, sys

from linguists import fold

HERE = os.path.dirname(os.path.abspath(__file__))


def asked(path):
    """The line of each word in the file of the words."""
    return {tuple(line.rstrip("\n").split("\t")[:2]): i for i, line in enumerate(open(path, encoding="utf-8"))}


def places(path):
    """For each language and word the places of others in its line."""
    out = {}
    for line in gzip.open(path, "rt", encoding="utf-8"):
        lang, w, words = line.rstrip("\n").split("\t")
        out[lang, w] = {x: i for i, x in enumerate(words.split("|")) if x}
    return out


def eye(lang):
    path, out = os.path.join(HERE, "eye", lang + ".tsv"), {}
    if os.path.exists(path):
        for line in open(path, encoding="utf-8"):
            a, b, v = line.split("\t")[:3]
            out[min(a, b), max(a, b)] = int(v)
    return out


def hard(lang):
    path, out = os.path.join(HERE, "hard", lang + ".txt"), collections.defaultdict(set)
    if os.path.exists(path):
        for line in open(path, encoding="utf-8"):
            all_ = {fold(w) for w in line.replace(":", " ").split()}
            for w in all_:
                out[w] |= all_ - {w}
    return {w: {x: i for i, x in enumerate(sorted(of))} for w, of in out.items()}


def sheets(folder, words, akin, out):
    words, akin = asked(words), places(akin)
    parts = sorted((d for d in os.listdir(folder) if os.path.exists(os.path.join(folder, d, "names"))), key=lambda d: (d != "all", d))
    whole = {}
    for part in parts:
        from_, to = os.path.join(folder, part), os.path.join(out, part)
        os.makedirs(to, exist_ok=True)
        shutil.copy(os.path.join(from_, "names"), to)
        for name in sorted(os.listdir(from_)):
            if not name.endswith(".x"):
                continue
            lang, who, n = name[:-2], array.array("i"), 0
            seen = eye(lang)
            for line in open(os.path.join(from_, lang + ".tsv"), encoding="utf-8", errors="replace"):
                a, b = line.split("\t")[:2]
                if part == "all":
                    whole[lang, a, b] = n
                who.extend((words.get((lang, a), -1), akin.get((lang, a), {}).get(b, -1), seen.get((min(a, b), max(a, b)), -2), whole.get((lang, a, b), -1)))
                n += 1
            with open(os.path.join(to, lang + ".who"), "wb") as f:
                who.tofile(f)
            shutil.copy(os.path.join(from_, name), to)
            print(f"{part} {lang}: {n} pairs, {sum(x >= 0 for x in who[1::4])} listed, {sum(x >= 0 for x in who[2::4])} judged by eye, {sum(x >= 0 for x in who[3::4])} in all")


def lists(folder, words, editors, made, out):
    os.makedirs(out, exist_ok=True)
    shutil.copy(words, os.path.join(out, "words.tsv"))
    words, editors, made = asked(words), places(editors), places(made)
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".top.tsv"):
            continue
        lang, rows, n = name.split(".")[0], array.array("f"), 0
        families = hard(lang)
        for line in open(os.path.join(folder, name), encoding="utf-8"):
            f = line.rstrip("\n").split("\t")
            if (lang, f[0]) in words:
                rows.append(words[lang, f[0]])
                rows.extend(of.get(f[1], -1) for of in (editors.get((lang, f[0]), {}), made.get((lang, f[0]), {}), families.get(f[0], {})))
                rows.extend(map(float, f[2:]))
                n += 1
        with open(os.path.join(out, lang + ".list"), "wb") as f:
            rows.tofile(f)
        print(f"{lang}: {n} lines of {len(rows) // max(n, 1)} numbers")


if __name__ == "__main__":
    {"sheets": sheets, "lists": lists}[sys.argv[1]](*sys.argv[2:])
