"""sources.py <shared> <cache> <told> <language>…: which of the names that dictionaries state of a word are words that it comes from, what tells these
from the others, and how well. Trees are not needed for that, a line in the logarithm of the odds will do: [`comes`] in related/elsewhere.rs.

<shared>: the example of the core. <cache>: prepared files with webs of all languages. <told>: lines of JSON as ../origins/extract.py has made them out
of the English Wiktionary, packed or not, with commas between several files. What it says in its templates is taken for the truth. It does not know
everything: of 50 names that it lacked and that looked most like sources 40 were some.

Two kinds of names are told apart: those that no dictionary of the language has as a word, and those that some have, like "mater" in English ones."""
import collections, glob, gzip, json, os, re, struct, subprocess, sys, unicodedata, zlib

import numpy as np

shared, cache, told, *langs = sys.argv[1:]
FROM = {"inh", "der", "bor", "lbor", "inh+", "bor+", "der+", "slbor", "ubor", "obor", "inh-lite", "der-lite", "bor-lite"}
BESIDE = {"cog", "ncog", "cog-lite"}
FORMS = 0.25  # A book above that lists forms, see related/origins.rs.


def fold(word):
    word = "".join(c for c in unicodedata.normalize("NFD", word.lower()) if not unicodedata.combining(c))
    return unicodedata.normalize("NFC", word)


def clean(word):
    return fold(re.sub(r"<[^>]*>|\[\[|\]\]", "", word or "").strip()).strip("*-")


def same(a, b):
    """Whether two names are one word, but for the end: oculus and oculum. Only asked of names that the language has not: "insule" is no form of insularis."""
    both = len(os.path.commonprefix([a, b]))
    return a == b or both >= max(3, 0.6 * min(len(a), len(b))) and max(len(a), len(b)) - both <= 4


def truth():
    """For each language its words, with those that they come from or that are said to be akin to them, of those of which something is said."""
    out = {l: collections.defaultdict(lambda: [set(), set()]) for l in langs}
    for file in told.split(","):
        with (gzip.open if file.endswith(".gz") else open)(file, "rb") as lines:
            for line in lines:
                if (d := json.loads(line)).get("l") in out:
                    for name, args in d.get("t") or ():
                        place, word = (0, args.get("3")) if name in FROM else (1, args.get("2")) if name in BESIDE else (0, None)
                        if word := clean(word):
                            out[d["l"]][fold(d["w"])][place].add(word)
    return {l: {w: a | b for w, (a, b) in all_.items() if a} for l, all_ in out.items()}


def stated(path):
    """What the file of a book that explains in its own language states: headwords, and names with how sure the place is."""
    data = open(path, "rb").read()
    if data[:8] != b"DICTFRO3":
        return
    chance, _, own, heads, firsts, places = struct.unpack("<ffIIII", data[8:32])
    if own or chance >= FORMS:
        return
    blocks = (heads + 31) // 32
    at = [struct.unpack("<II", data[32 + 8 * i : 40 + 8 * i])[1] for i in range(blocks)]
    rest = data[32 + 8 * blocks + firsts + places :]
    for a, b in zip(at, at[1:] + [len(rest)]):
        for line in zlib.decompress(rest[a:b], -15).decode().split("\n"):
            head, _, marks = line.partition("\t")
            for m in marks.split(" ") if marks else ():
                if len(m) > 3:
                    yield head, m[2:], (ord(m[0]) - 48) / 63


def better(right, x):
    """How often a true one stands before another one."""
    order = np.empty(len(x))
    order[np.argsort(x, kind="stable")] = np.arange(len(x))
    return (order[right].mean() - order[~right].mean()) / len(x) + 0.5


def line(x, right, rounds=30):
    """The best line in the logarithm of the odds."""
    x = np.c_[np.ones(len(x)), x]
    w = np.zeros(x.shape[1])
    for _ in range(rounds):
        p = 1 / (1 + np.exp(-np.clip(x @ w, -30, 30)))
        w += np.linalg.solve(x.T @ (x * (p * (1 - p))[:, None]) + 1e-6 * np.eye(len(w)), x.T @ (right - p))
    return w


notes = json.load(open(f"{cache}/webs.json"))["langs"]
known = {}
for l, v in notes.items():
    if os.path.exists(web := f"{cache}/web-{l}.web"):
        rows = (r.rsplit("\t", 1) for r in subprocess.run([shared, "words", web], capture_output=True, text=True, check=True).stdout.splitlines())
        size = len(v["with"]) + 1
        known[l] = {w: (int(n) + 0.5) / size for w, n in rows}
everywhere = {l: max_ for l in langs for max_ in [collections.defaultdict(float)]}
for l in langs:
    for other, words in known.items():
        if other != l:
            for w, share in words.items():
                everywhere[l][w] = max(everywhere[l][w], share)
origins, all_ = truth(), {0: {}, 1: {}}
for l in langs:
    best = {}
    for id_ in notes[l]["own"]:
        for path in glob.glob(f"{cache}/{id_}-*.from"):
            for head, name, place in stated(path):
                if head in origins[l] and name != head and name in everywhere[l]:
                    best[head, name] = max(best.get((head, name), 0), place)
    with open("/tmp/between.tsv", "w", encoding="utf-8") as f:
        f.writelines(f"{a}\t{b}\n" for a, b in best)
    letters = [float(r.rsplit("\t", 1)[1]) for r in subprocess.run([shared, "between", "/tmp/between.tsv"], capture_output=True, text=True, check=True).stdout.splitlines()]
    place = np.clip([*best.values()], 0.02, 0.98)
    right = np.array([name in origins[l][head] or name not in known[l] and any(same(name, o) for o in origins[l][head]) for head, name in best])
    here = np.array([known[l].get(name, 0) for _, name in best])
    there = np.array([everywhere[l][name] for _, name in best])
    x = np.c_[np.log(place / (1 - place)), np.clip(letters, -12, 20), -np.log([len(h) for h, _ in best]), np.log(there), -np.log(np.maximum(here, 1e-9))]
    for own, kind in enumerate(("no dictionary of the language has it", "some have it too")):
        i = (here > 0) == own
        all_[own][l] = (x[i], right[i])
for own, kind in enumerate(("no dictionary of the language has it", "some have it too")):
    print(f"== {kind}")
    names = ["the place", "the letters", "a short word", "who has it elsewhere", "who has it here"][: 3 + 2 * own]
    for l, (x, right) in all_[own].items():
        others = [all_[own][o] for o in langs if o != l] or [(x, right)]
        use = list(range(len(names)))
        w = line(np.concatenate([o[0] for o in others])[:, use], np.concatenate([o[1] for o in others]))
        told_ = x[:, use] @ w[1:] + w[0]
        print(f"{l}: {len(right)} names, {100 * right.mean():.1f} % true; by", ", ".join(f"{n} {better(right, x[:, k]):.3f}" for k, n in enumerate(names)), f"; all, taught on the others {better(right, told_):.3f}: {' '.join(f'{v:.2f}' for v in w)}")
