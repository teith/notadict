"""What linguists say of families of words. It is there to teach and to measure, nothing of it goes into the app.

linguists.py wiktionary <folder>: what the English Wiktionary (as wiktextract has it) tells of families, one file a language
linguists.py families <folder> <language>…: these and Universal Derivations 1.1 (<folder>/uder/UDer-1.1-*.tsv.gz) joined to
    families, <folder>/<language>.families, the words that the editors name at a word, <folder>/<language>.editors, and those
    that a word is made of, <folder>/<language>.made
linguists.py made <folder> <words.tsv> <out.tsv.gz> <language>…: the last ones for single words (language and word in a line)
linguists.py akin <folder> <words.tsv> <out.tsv.gz> <language>…: everything that the lists hold together with single words
linguists.py common <akin.tsv.gz> <out.tsv.gz> <language>…: those of them that are common words, once in a million or oftener, as
    wordfreq counts (pip install wordfreq)
linguists.py halves <words.tsv> <out.tsv.gz> <akin.tsv.gz>…: puts the words of each language into two halves, 0 and 1, and never two of a
    family into different ones: trees that one half has taught are judged by the other
"""
import collections, glob, gzip, json, os, pickle, re, sys, unicodedata, urllib.request, zlib

from lines import lines

SOURCE = "https://huggingface.co/datasets/DataDock/wiktextract/resolve/main/2026-10-01.jsonl.gz"
CODE = dict(ara="ar", ces="cs", deu="de", ell="el", eng="en", fin="fi", fra="fr", hun="hu", ita="it", lat="la", nld="nl", pol="pl", por="pt", rus="ru", spa="es", swe="sv", tur="tr")
NAMED = ("derived", "related")
WORD = re.compile(r"^[^\W\d_]+(['’][^\W\d_]+)?$")


def fold(s):
    """A word as the lists of the app have it: small letters without marks."""
    out = []
    for c in unicodedata.normalize("NFKD", s):
        if unicodedata.category(c)[0] == "M":
            continue
        for d in c.lower():
            if d.isalnum():
                out.append(d)
            elif d.isspace() or d in "-_/" or "\u2010" <= d <= "\u2015":
                out.append(" ")
    return " ".join("".join(out).split())


def written(w, lang):
    """A word as it is written, without the marks of stress and quantity that only dictionaries have."""
    w = unicodedata.normalize("NFD", w.strip().lower())
    if lang == "rus":
        w = w.replace("\u0301", "")
    if lang == "lat":
        w = "".join(c for c in w if c not in "\u0304\u0306\u0308")
    return unicodedata.normalize("NFC", w).replace("ё", "е").replace("’", "'")


def wiktionary(folder):
    """Reads some 2.5 GB from the net."""
    out = {}
    with urllib.request.urlopen(SOURCE) as net, gzip.open(net, "rt", encoding="utf-8") as lines:
        for line in lines:
            d = json.loads(line)
            code = d.get("lang_code")
            if code not in CODE.values() or not d.get("word"):
                continue
            kept, senses = {"w": d["word"]}, d.get("senses", [])
            for k in NAMED:
                words = {x["word"] for of in [d, *senses] for x in of.get(k) or [] if x.get("word")}
                if words:
                    kept[k] = sorted(words)
            how = [[t.get("name"), {k: v for k, v in (t.get("args") or {}).items() if len(str(v)) < 80}] for t in d.get("etymology_templates") or []][:12]
            if how:
                kept["et"] = how
            if any(s.get("form_of") or s.get("alt_of") for s in senses):
                kept["form"] = True
            if code not in out:
                out[code] = gzip.open(os.path.join(folder, f"wiktionary-{code}.jsonl.gz"), "wt", encoding="utf-8")
            out[code].write(json.dumps(kept, ensure_ascii=False) + "\n")
    for f in out.values():
        f.close()


class Union:
    def __init__(self):
        self.up = {}

    def find(self, x):
        top = x
        while self.up.setdefault(top, top) != top:
            top = self.up[top]
        while self.up[x] != top:
            self.up[x], x = top, self.up[x]
        return top

    def join(self, a, b):
        self.up[self.find(a)] = self.find(b)


def bases(name, args, code):
    """Which words a template of an etymology says a word is made of, and whether it is a compound."""
    if args.get("1") != code:
        return [], False
    parts = [args[k] for k in sorted((k for k in args if k.isdigit() and k != "1"), key=int) if args[k]]
    if name in ("ety", "etymon"):
        if not parts or not parts[0].startswith((":af", ":com", ":surf", ":deverbal", ":dvb", ":back", ":bf")):
            return [], False
        rest = []
        for x in parts[1:]:
            if x.startswith(":"):
                break
            rest.append(x)
        parts, name = rest, "af"
    clean = []
    for x in parts:
        x = re.sub(r"[\[\]*()]", "", x.split("<")[0].strip())
        if ":" in x:
            other, x = x.split(":", 1)
            if other != code:
                return [], False
        clean.append(x.strip())
    whole = [x for x in clean if x and not x.startswith("-") and not x.endswith("-")]
    if name in ("af", "affix", "surf", "surface analysis"):
        return whole, False
    if name in ("suffix", "suf"):
        return clean[:1], False
    if name in ("prefix", "pre"):
        return clean[-1:], False
    if name == "confix":
        return clean[1:2] if len(clean) > 2 else [], False
    if name in ("deverbal", "back-formation", "backformation"):
        return clean[:1] and [clean[0].split(",")[0].strip()], False
    return (whole, True) if name in ("compound", "com", "com+") else ([], False)


def families(folder, lang):
    code = CODE[lang]
    made, listed = Union(), Union()
    parts, direct, editors, base = (collections.defaultdict(set) for _ in range(4))
    known = set()
    for path in glob.glob(os.path.join(folder, "uder", f"UDer-1.1-{code}-*.tsv.gz")):
        first, names, above = {}, {}, []
        for line in gzip.open(path, "rt", encoding="utf-8"):
            f = line.rstrip("\n").split("\t")
            if len(f) < 4 or not WORD.match(w := written(f[2], lang)):
                continue
            listed.join(w, first.setdefault(f[0].split(".")[0], w))
            names[f[0]] = fold(w)
            if len(f) > 6 and f[6]:
                above.append((f[0], f[6]))
        for x, y in above:
            if y in names and names[x] != names[y]:
                base[names[x]].add(names[y])
    for line in gzip.open(os.path.join(folder, f"wiktionary-{code}.jsonl.gz"), "rt", encoding="utf-8"):
        d = json.loads(line)
        w = written(d["w"], lang)
        if not WORD.match(w):
            continue
        named = {x for k in NAMED for x in (written(x, lang) for x in d.get(k, [])) if WORD.match(x) and x != w}
        editors[fold(w)] |= {fold(x) for x in named if fold(x) != fold(w) and len(fold(x)) > 2}
        if d.get("form") and not named and not d.get("et"):
            continue
        for x in named:
            direct[w].add(x)
            direct[x].add(w)
        if named:
            known.add(w)
        for name, args in d.get("et", []):
            of, compound = bases(name, args, code)
            of = [x for x in (written(x, lang) for x in of) if WORD.match(x) and x != w]
            if of:
                known.add(w)
                base[fold(w)] |= {fold(x) for x in of if fold(x) != fold(w)}
            if len(of) == 1 and not compound:
                made.join(w, of[0])
            elif len(of) > 1:
                parts[w].update(of)
    all_ = [{w: u.find(w) for w in list(u.up)} for u in (made, listed)]
    known = known.union(*all_)
    sizes = [collections.Counter(f.values()) for f in all_]
    print(lang, *(f"{len(s)} families of {len(f)} words;" for f, s in zip(all_, sizes)), len(parts), "compounds,", len(known), "words")
    with open(os.path.join(folder, f"{lang}.families"), "wb") as f:
        pickle.dump(dict(fams=all_, sizes=sizes, parts=dict(parts), rel=dict(direct), known=known), f)
    with open(os.path.join(folder, f"{lang}.editors"), "wb") as f:
        pickle.dump({w: x for w, x in editors.items() if x}, f)
    with open(os.path.join(folder, f"{lang}.made"), "wb") as f:
        pickle.dump({w: x for w, x in base.items() if x}, f)


def common(a, b):
    """How long the longest piece is that both have."""
    best, before = 0, [0] * (len(b) + 1)
    for x in a:
        now = [0]
        for j, y in enumerate(b):
            now.append(before[j] + 1 if x == y else 0)
        best, before = max(best, *now), now
    return best


class Judge:
    """Whether the lists hold two folded words together: 2 for a family, 1 for a compound and what it is made of, 0 if not, None if they know one of them only."""

    def __init__(self, folder, lang, hard):
        with open(os.path.join(folder, f"{lang}.families"), "rb") as f:
            g = pickle.load(f)
        self.sizes, self.fams = g["sizes"], [collections.defaultdict(set) for _ in g["fams"]]
        for f, m in zip(self.fams, g["fams"]):
            for w, k in m.items():
                f[fold(w)].add(k)
        self.rel, self.parts, self.hard = (collections.defaultdict(set) for _ in range(3))
        for into, of in ((self.rel, g["rel"]), (self.parts, g["parts"])):
            for w, r in of.items():
                into[fold(w)] |= {fold(x) for x in r}
        self.known = {fold(w) for w in g["known"]}
        if os.path.exists(path := os.path.join(hard, f"{lang}.txt")):
            for i, line in enumerate(open(path, encoding="utf-8")):
                for w in line.replace(":", " ").split():
                    self.hard[fold(w)].add(i)

    def same(self, a, b):
        """Families that etymologies have grown too large count only where the letters agree."""
        return any(z[k] <= 60 or common(a, b) >= 4 for f, z in zip(self.fams, self.sizes) for k in f.get(a, set()) & f.get(b, set()))

    def __call__(self, a, b):
        none = frozenset()
        if self.hard.get(a, none) & self.hard.get(b, none) or self.same(a, b):
            return 2
        if b in self.parts.get(a, none) or a in self.parts.get(b, none):
            return 1
        if b in self.rel.get(a, none) or a in self.rel.get(b, none):
            return 2
        for x, y in ((a, b), (b, a)):
            if any(self.same(p, y) or any(q == p or self.same(p, q) for q in self.parts.get(y, none)) for p in self.parts.get(x, none)):
                return 1
        return 0 if a in self.known and b in self.known else None

    def akin(self, a):
        """All words that this holds together with one."""
        if not hasattr(self, "within"):
            # Who is in a family, and which compounds have a word in them.
            self.within = [collections.defaultdict(set) for _ in self.fams]
            for f, of in zip(self.fams, self.within):
                for w, keys in f.items():
                    for k in keys:
                        of[k].add(w)
            self.into, self.back, self.lines = (collections.defaultdict(set) for _ in range(3))
            for to, from_ in ((self.into, self.parts), (self.back, self.rel), (self.lines, self.hard)):
                for w, of in from_.items():
                    for x in of:
                        to[x].add(w)
        none = frozenset()
        family = lambda w: {w}.union(*(of[k] for f, of in zip(self.fams, self.within) for k in f.get(w, none)))
        parts = self.parts.get(a, none)
        near = family(a).union(parts, *(family(p) for p in parts))
        maybe = near.union(self.rel.get(a, none), self.back.get(a, none), *(self.into.get(w, none) for w in near), *(self.lines[i] for i in self.hard.get(a, none)))
        return {b for b in maybe if b != a and self(a, b)}


if __name__ == "__main__":
    if sys.argv[1] == "wiktionary":
        wiktionary(sys.argv[2])
    elif sys.argv[1] == "made":
        folder, words, out, *langs = sys.argv[2:]
        asked = sorted({tuple(line.rstrip("\n").split("\t")[:2]) for line in open(words, encoding="utf-8")})
        with gzip.open(out, "wt", encoding="utf-8") as f:
            for lang in langs:
                with open(os.path.join(folder, f"{lang}.made"), "rb") as g:
                    base = pickle.load(g)
                f.writelines(f"{lang}\t{w}\t{'|'.join(sorted(base[w]))}\n" for l, w in asked if l == lang and w in base)
    elif sys.argv[1] == "akin":
        folder, words, out, *langs = sys.argv[2:]
        asked = sorted({tuple(line.rstrip("\n").split("\t")[:2]) for line in open(words, encoding="utf-8")})
        with gzip.open(out, "wt", encoding="utf-8") as f:
            for lang in langs:
                judge = Judge(folder, lang, os.path.join(os.path.dirname(os.path.abspath(__file__)), "hard"))
                f.writelines(f"{lang}\t{w}\t{'|'.join(sorted(judge.akin(w)))}\n" for l, w in asked if l == lang)
    elif sys.argv[1] == "common":
        import wordfreq
        akin, out, *langs = sys.argv[2:]
        often = {}
        for lang in langs:
            often[lang] = count = collections.Counter()
            for w, f in wordfreq.get_frequency_dict(CODE[lang], "best").items():
                count[fold(w)] += f
        with gzip.open(akin, "rt", encoding="utf-8") as f, gzip.open(out, "wt", encoding="utf-8") as g:
            for lang, w, all_ in (line.rstrip("\n").split("\t") for line in f):
                some = [x for x in all_.split("|") if often.get(lang, {}).get(x, 0) >= 1e-6]
                if len(some) >= 3:
                    g.write(f"{lang}\t{w}\t{'|'.join(some)}\n")
    elif sys.argv[1] == "halves":
        words, out, *lists = sys.argv[2:]
        head = {tuple(line.rstrip("\n").split("\t")[:2]): None for line in lines(words)}

        def first(w):
            while head[w]:
                w = head[w]
            return w

        for lang, w, all_ in (line.rstrip("\n").split("\t") for path in lists for line in lines(path)):
            for x in all_.split("|") if (lang, w) in head else ():
                if (lang, x) in head and (a := first((lang, w))) != (b := first((lang, x))):
                    head[a] = b
        of = collections.defaultdict(list)
        for w in sorted(head):
            of[first(w)].append(w)
        # The large ones first, each to the half that has less.
        size = collections.Counter()
        with gzip.open(out, "wt", encoding="utf-8") as f:
            for family in sorted(of.values(), key=lambda all_: (-len(all_), zlib.crc32(all_[0][1].encode()))):
                lang = family[0][0]
                half = int(size[lang, 1] < size[lang, 0])
                size[lang, half] += len(family)
                f.writelines(f"{lang}\t{w}\t{half}\n" for _, w in family)
        print(*(f"{lang} {n}" for (lang, half), n in sorted(size.items())))
    else:
        for lang in sys.argv[3:]:
            families(sys.argv[2], lang)
