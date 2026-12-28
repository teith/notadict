"""Teaches the trees that decide in the web of related words. It reads the sheets that `shared web` writes without models
(sheets.sh), the lists of linguists.py, and what was judged by eye (eye/<language>.tsv: word, other word, 1 akin, 0 not, -1 unknown).

teach.py first <linguists> <out> <sheets of all dictionaries> [<sheets of smaller collections>…] [+ <the same of others>]…
teach.py second <linguists> <out> <sheets of all dictionaries> [<sheets of smaller collections>…] [+ <the same of others>]…
teach.py order <linguists> <out> <lists>…        (folders with <language>.top.tsv or <language>.list)

Sheets and lists may also come without their words, as wordless.py makes them.

Each step writes <language>.<step>.txt, taught by the other languages only, and all.<step>.txt.
"""
import collections, os, pickle, sys, warnings

import numpy as np
from sklearn.ensemble import HistGradientBoostingClassifier

from linguists import Judge

HERE = os.path.dirname(os.path.abspath(__file__))
LANGS = "deu fra pol fin eng spa nld".split()
MORE = "ces hun lat tur".split()  # with the ones above for the order of lists
WAYS = "p1 best second sum ways inside over".split()
ORDER = "p p1 dc own ln inside start least voices rel pop vop".split()
# More of these never makes a pair less likely, more of those never makes it more likely. In how many dictionaries and
# languages two words have a common translation is not among them: synonyms have it in nearly all, relatives in some.
UP = set("z front start su al whole rare trust r1 l1 r2 l2 rt nw fw aw mw mw2 nk fk ak mk pk family p1 best second sum ways over".split())
DOWN = set("none none_of".split())
# How common the words are and how they begin helps inside of a language and misleads in the next one. That an article
# names the other word says little as long as it is not known why.
LEFT_OUT = set("dfw dfc pa pb samep named".split())
# What a word is made of counts so much more than what the editors name beside it.
BASE = 2
BELIEFS = np.array([0, 0.03, 0.1, 0.25, 0.5, 0.75, 1.01])


class Sheet:
    """Pairs of a language with what the prototype knows of them."""

    def __init__(self, folder, lang):
        self.names = open(f"{folder}/names").read().split()
        self.x = np.fromfile(f"{folder}/{lang}.x", dtype=np.float32).reshape(-1, len(self.names))
        if os.path.exists(f"{folder}/{lang}.tsv"):
            self.pairs = [tuple(line.rstrip("\n").split("\t")[:2]) for line in open(f"{folder}/{lang}.tsv", encoding="utf-8", errors="replace")]
            assert len(self.pairs) == len(self.x)
        else:
            self.pairs, self.who = None, np.fromfile(f"{folder}/{lang}.who", dtype=np.int32).reshape(len(self.x), 4)

    def __getitem__(self, name):
        return self.x[:, self.names.index(name)]


class Taught:
    """The sheet of a language with what is right: 1, 0 or -1 if nobody knows, and weights that make up for how the pairs were picked."""

    def __init__(self, linguists, folder, lang):
        self.sheet = Sheet(folder, lang)
        if self.sheet.pairs is None:
            self.listed, self.eye = self.sheet.who[:, 1] >= 0, self.sheet.who[:, 2]
        else:
            judge, seen = Judge(linguists, lang, os.path.join(HERE, "hard")), {}
            for line in open(os.path.join(HERE, "eye", f"{lang}.tsv"), encoding="utf-8"):
                a, b, v = line.split("\t")[:3]
                seen[min(a, b), max(a, b)] = int(v)
            self.listed = np.array([(judge(a, b) or 0) > 0 for a, b in self.sheet.pairs])
            self.eye = np.array([seen.get((min(p), max(p)), -2) for p in self.sheet.pairs])
        self.holds = (self.sheet["after"] > 0) | (self.sheet["before"] > 0)
        # Of what kind the pairs are, for the weights: two of them were judged apart. Words that share a usual beginning
        # and little else, and words whose texts agree much better than their letters.
        self.kind = self.holds.astype(int)
        if "cut" in self.sheet.names:
            cut, surprise = self.sheet["cut"] > 0, self.sheet["su"]
            self.kind = np.where(cut & (surprise < 4), 2, np.where(~cut & (surprise < 5.5) & (self.sheet["mw"] >= 6), 3, self.kind))
            # And three that no text speaks for, where letters agree by chance most often: one word ends or begins with the other
            # behind something unknown, a beginning is left out of one of them, both have the same beginning.
            alone = (self.sheet["langs"] == 0) & (self.sheet["nk"] == 0) & (self.sheet["nw"] == 0)
            odd = self.holds & (self.sheet["comp"] == 0) & (self.sheet["front"] == 0)
            left = ~self.holds & (self.sheet["pa"] > 0) & (self.sheet["samep"] == 0) & (self.sheet["none_of"] >= 1)
            self.kind = np.where(alone & odd, 4, np.where(alone & left, 5, np.where(alone & ~self.holds & cut & (surprise >= 4), 6, self.kind)))

    def weigh(self, belief, far=False, most=150.0):
        """Lists do not have everything, so pairs without them count as the judged ones of the same belief say."""
        layer = np.digitize(belief, BELIEFS) - 1
        self.right = np.where(self.listed, 1, np.where(self.eye >= 0, self.eye, -1))
        self.weight = np.where(self.listed, 1.0, 0.0)
        # The sea of strangers: hardly one akin among them.
        self.sea = ~self.listed & ~self.holds & (layer == 0)
        if far:
            only_far = (self.sheet["best"] >= 0.5) & (self.sheet["over"] >= 3) & self.sea
            self.sea &= ~only_far
            layer = np.where(only_far, len(BELIEFS), layer)
        self.right[self.sea & (self.eye < 0)] = 0
        self.weight[self.sea] = 1.0
        for kind in np.unique(self.kind):
            for one in np.unique(layer):
                all_ = ~self.listed & ~self.sea & (self.kind == kind) & (layer == one)
                judged = all_ & (self.eye >= 0)
                if judged.any():
                    self.weight[judged] = min(2 * most if one == len(BELIEFS) else most, all_.sum() / judged.sum())


class Smaller:
    """The same pairs seen through a smaller collection."""

    def __init__(self, folder, lang, whole):
        self.sheet = Sheet(folder, lang)
        if self.sheet.pairs is None:
            j = self.sheet.who[:, 3]
        else:
            at = {p: i for i, p in enumerate(whole.sheet.pairs)}
            j = np.array([at.get(p, -1) for p in self.sheet.pairs])
        self.right, self.weight = np.where(j >= 0, whole.right[j], -1), np.where(j >= 0, whole.weight[j], 0.0)
        self.listed, self.sea = (j >= 0) & whole.listed[j], (j >= 0) & whole.sea[j]


def trees(names, n, leaves, rate=0.08, calm=2.0, least=30):
    return HistGradientBoostingClassifier(max_iter=n, learning_rate=rate, max_leaf_nodes=leaves, l2_regularization=calm, min_samples_leaf=least, early_stopping=False, random_state=0, monotonic_cst=[(x in UP) - (x in DOWN) for x in names])


def fit(model, names, teachers):
    """Every language weighs the same, whatever it has."""
    x, y, weights = [], [], []
    for t in teachers:
        rng, k = np.random.default_rng(0), np.where((t.right >= 0) & (t.weight > 0))[0]
        w = t.weight[k].copy()
        for group, most in ((t.sea[k], 5000), (t.listed[k], 3000)):
            i = np.where(group)[0]
            if len(i) > most:
                w[i] *= len(i) / most
                w[rng.permutation(i)[most:]] = 0
        k, w = k[w > 0], w[w > 0]
        x.append(t.sheet.x[k][:, [t.sheet.names.index(n) for n in names]])
        y.append(t.right[k])
        weights.append(w * 3000 / max(1.0, w[t.right[k] == 1].sum()))
    return model.fit(np.vstack(x), np.concatenate(y), sample_weight=np.concatenate(weights))


def believe(model, sheet, names):
    return model.predict_proba(sheet.x[:, [sheet.names.index(n) for n in names]])[:, 1]


def precision(t, belief):
    """Mean precision over all pairs that are akin, without the sea."""
    k = (t.right >= 0) & (t.weight > 0) & ~t.sea
    at = np.argsort(-belief[k], kind="stable")
    y, w = t.right[k][at], t.weight[k][at]
    hits = np.cumsum(w * y)
    return float((hits / np.cumsum(w) * w * y).sum() / hits[-1])


def export(model, path, numbers=None):
    """Trees as `Trees::read` reads them. `numbers`: where the values stand that they ask for."""
    with open(path, "w") as f:
        f.write(f"{model._baseline_prediction.ravel()[0]:.6f} {len(model._predictors)}\n")
        for [t] in model._predictors:
            f.write(f"{len(t.nodes)}\n")
            for n in t.nodes:
                of = n["feature_idx"] if numbers is None else numbers[n["feature_idx"]]
                f.write(f"-1 0 0 0 {n['value']:.6f}\n" if n["is_leaf"] else f"{of} {n['num_threshold']:.7g} {n['left']} {n['right']} 0\n")


def decide(step, linguists, out, folders):
    """The first two steps: whether two words are akin. `folders`: for each kind of dictionaries the sheets of all and of smaller collections."""
    all_ = {(i, l): Taught(linguists, f[0], l) for i, f in enumerate(folders) for l in LANGS if os.path.exists(f"{f[0]}/{l}.x")}
    far = step == 2
    known = next(iter(all_.values())).sheet.names
    # The numbers of the first look stand before those of the second one.
    names = WAYS if far else [n for n in known[: known.index("p1") if "p1" in known else None] if n not in LEFT_OUT]
    numbers = None if far else [known.index(n) for n in names]
    make = lambda: trees(names, 80, 8) if far else trees(names, 150, 15)
    # What the pairs stand for depends on what is believed of them, so that is learned in turns.
    for t in all_.values():
        t.weigh(t.sheet["p1"] if far else np.where(t.sheet["any"] + t.sheet["named"] > 0, 0.5, 0.05), far)
    for _ in range(2 if far else 3):
        models = {l: fit(make(), names, [t for (_, o), t in all_.items() if o != l]) for l in LANGS}
        for (_, l), t in all_.items():
            t.weigh(believe(models[l], t.sheet, names), far)
    small = [(l, Smaller(f, l, t)) for (i, l), t in all_.items() for f in folders[i][1:] if os.path.exists(f"{f}/{l}.x")]
    for l in [*LANGS, "all"]:
        model = fit(make(), names, [t for (_, o), t in all_.items() if o != l] + [s for o, s in small if o != l])
        export(model, f"{out}/{l}.{step}.txt", numbers)
        if l != "all":
            print(f"{l} mean precision", *(f"{precision(t, believe(model, t.sheet, names)):.3f}" for (_, o), t in all_.items() if o == l), flush=True)


class Lists:
    """Lists of a language, and which words of them should stand first: those that the editors of the English Wiktionary name,
    and above all the one that the word is made of."""

    def __init__(self, folder, lang, editors, made):
        of = collections.defaultdict(list)
        if os.path.exists(path := f"{folder}/{lang}.top.tsv"):
            lines = [line.rstrip("\n").split("\t") for line in open(path, encoding="utf-8")]
            words, numbers = [f[0] for f in lines], np.array([[*map(float, f[2:])] for f in lines], dtype=np.float32)
            named, base = (np.array([f[1] in all_.get(f[0], ()) for f in lines]) for all_ in (editors, made))
        else:
            asked = [line.split("\t")[1].strip() for line in open(f"{folder}/words.tsv", encoding="utf-8")]
            x = np.fromfile(f"{folder}/{lang}.list", dtype=np.float32).reshape(-1, 5 + len(ORDER))
            words, numbers, named, base = [asked[int(i)] for i in x[:, 0]], x[:, 4:], x[:, 1] >= 0, x[:, 2] >= 0
        likely = numbers[:, 0] >= 0.2
        for i, w in enumerate(words):
            if likely[i] and (len(editors.get(w, ())) >= 3 or w in made):
                of[w].append(i)
        weights = np.zeros((2, len(words)))
        for w, i in of.items():
            if len(editors.get(w, ())) >= 3:
                weights[0, i] = 1 / np.sqrt(max(1, named[i].sum()))
            if base[i].any():
                weights[1, i] = 1 / np.sqrt(len(i))
        weights *= np.array([[1e4], [BASE * 1e4]]) / np.maximum(weights.sum(1, keepdims=True), 1e-9)
        # Each list is there twice, once for each question. The second number is the place that it had.
        self.x, self.y, self.weight = np.tile(np.delete(numbers, 1, 1), (2, 1)), np.concatenate([named, base]).astype(int), weights.ravel()
        k = self.weight > 0
        self.x, self.y, self.weight = self.x[k], self.y[k], self.weight[k]


def order(linguists, out, folders):
    """The third step: which relatives stand first."""
    lists = {}
    for l in LANGS + MORE:
        editors, made = (pickle.load(open(os.path.join(linguists, f"{l}.{what}"), "rb")) for what in ("editors", "made"))
        for folder in folders:
            if os.path.exists(f"{folder}/{l}.top.tsv") or os.path.exists(f"{folder}/{l}.list"):
                lists[folder, l] = Lists(folder, l, editors, made)
    for l in [*LANGS, *MORE, "all"]:
        t = [x for (_, o), x in lists.items() if o != l and len(x.y)]
        model = trees(ORDER, 200, 15, 0.06, 5.0, 60)
        model.set_params(monotonic_cst=[n in ("p", "p1") for n in ORDER])
        export(model.fit(np.vstack([x.x for x in t]), np.concatenate([x.y for x in t]), sample_weight=np.concatenate([x.weight for x in t])), f"{out}/{l}.3.txt")


if __name__ == "__main__":
    warnings.filterwarnings("ignore")
    step, linguists, out, *folders = sys.argv[1:]
    os.makedirs(out, exist_ok=True)
    if step == "order":
        order(linguists, out, folders)
    else:
        decide({"first": 1, "second": 2}[step], linguists, out, [f.split() for f in " ".join(folders).split(" + ")])
