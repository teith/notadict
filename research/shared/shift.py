"""Why the trees believe less, or more, of the same pairs in one collection than in another. Only what comes with Python is needed.

shift.py <sheets of one> <sheets of the other> <folder of models> <editors.tsv.gz> <languages> [<pair>,…]
Takes pairs that are in both sheets: right ones, that editors or the hard families name, and all others that begin alike. Prints how
the belief of the first look differs, and which numbers are to blame: the log odds change by so much when a pair of the first
collection gets this one number from the second. A pair is written "ziehen/zug": all its numbers in both.
"""
import collections, gzip, math, mmap, os, random, struct, sys

from linguists import fold

HERE = os.path.dirname(os.path.abspath(__file__))


def trees(path):
    with open(path) as f:
        base, n = f.readline().split()
        return float(base), [[(int(a), float(b), int(c), int(d), float(e)) for a, b, c, d, e in (f.readline().split() for _ in range(int(f.readline())))] for _ in range(int(n))]


def odds(model, x):
    z = model[0]
    for t in model[1]:
        i = 0
        while (n := t[i])[0] >= 0:
            i = n[2] if x[n[0]] <= n[1] else n[3]
        z += n[4]
    return z


def likely(z):
    return 1 / (1 + math.exp(-z))


class Sheet:
    def __init__(self, folder, lang):
        self.names = open(f"{folder}/names").read().split()
        self.size = 4 * len(self.names)
        self.at = {tuple(line.split("\t", 2)[:2]): i for i, line in enumerate(open(f"{folder}/{lang}.tsv", encoding="utf-8", errors="replace"))}
        self.file = open(f"{folder}/{lang}.x", "rb")
        self.x = mmap.mmap(self.file.fileno(), 0, access=mmap.ACCESS_READ)

    def __getitem__(self, pair):
        return list(struct.unpack_from(f"<{len(self.names)}f", self.x, self.size * self.at[pair]))


def rows(names, a, b):
    return " ".join(f"{n}={x:.3g}|{y:.3g}" for n, x, y in zip(names, a, b) if x or y)


if __name__ == "__main__":
    one, other, models, editors, langs = sys.argv[1:6]
    single = [tuple(p.split("/")) for p in sys.argv[6].split(",")] if len(sys.argv) > 6 else []
    named = collections.defaultdict(set)
    for line in gzip.open(editors, "rt", encoding="utf-8"):
        lang, w, words = line.rstrip("\n").split("\t")
        named[lang] |= {(w, x) for x in words.split("|")}
    for lang in langs.split(","):
        a, b, model = Sheet(f"{one}", lang), Sheet(f"{other}", lang), trees(f"{models}/{lang}.1.txt")
        path = os.path.join(HERE, "hard", lang + ".txt")
        right = set(named[lang])
        for line in open(path, encoding="utf-8") if os.path.exists(path) else ():
            family = [fold(w) for w in line.replace(":", " ").split()]
            right |= {(x, y) for x in family for y in family if x != y}
        both = [p for p in a.at if p in b.at]
        print(f"== {lang}: {len(a.at)} and {len(b.at)} pairs, {len(both)} in both; right ones {sum(p in a.at for p in right)} and {sum(p in b.at for p in right)}")
        akin = [p for p in both if p in right]
        others = [p for p in both if p not in right and p[0][:2] == p[1][:2] and p[0] not in p[1] and p[1] not in p[0]]
        rng = random.Random(1)
        for what, some in ("right", akin), ("others that begin alike", others):
            some = rng.sample(some, min(2500, len(some)))
            if len(some) < 20:
                continue
            of = [(p, a[p], b[p]) for p in some]
            z = [(odds(model, x), odds(model, y)) for _, x, y in of]
            print(f"{what}, {len(some)} pairs: mean log odds {sum(v[0] for v in z) / len(z):.2f} and {sum(v[1] for v in z) / len(z):.2f}; believed by half and more"
                  f" {sum(v[0] > 0 for v in z) / len(z):.3f} and {sum(v[1] > 0 for v in z) / len(z):.3f}, by 0.2 {sum(likely(v[0]) > 0.2 for v in z) / len(z):.3f} and {sum(likely(v[1]) > 0.2 for v in z) / len(z):.3f}")
            # The ones that lose, or win where they should not.
            sign = 1 if what == "right" else -1
            worse = [(o, v) for o, v in zip(of, z) if sign * (v[1] - v[0]) >= 1]
            worse = rng.sample(worse, min(600, len(worse)))
            if len(worse) < 10:
                continue
            blame = []
            for i, name in enumerate(a.names):
                d = []
                for (_, x, y), v in worse:
                    if x[i] != y[i]:
                        k, x[i] = x[i], y[i]
                        d.append(odds(model, x) - v[0])
                        x[i] = k
                blame.append((sum(d) / len(worse), name, sum(x[i] for (_, x, _), _ in worse) / len(worse), sum(y[i] for (_, _, y), _ in worse) / len(worse)))
            blame.sort(key=lambda m: -sign * m[0])
            print(f"  {len(worse)} of them differ by more than one ({sum(v[0] for _, v in worse) / len(worse):.2f} and {sum(v[1] for _, v in worse) / len(worse):.2f}). To blame:")
            print("  " + "; ".join(f"{n} {d:+.2f} (mean {x:.3g} and {y:.3g})" for d, n, x, y in blame[:16]))
            print("  the other way:", "; ".join(f"{n} {d:+.2f} ({x:.3g} and {y:.3g})" for d, n, x, y in blame[-6:]))
        for p in single:
            for q in (p, p[::-1]):
                if q in a.at and q in b.at:
                    x, y = a[q], b[q]
                    print(f"{q[0]}/{q[1]} {likely(odds(model, x)):.2f} and {likely(odds(model, y)):.2f}: {rows(a.names, x, y)}")
                    break
                elif q in a.at or q in b.at:
                    x = a[q] if q in a.at else b[q]
                    print(f"{q[0]}/{q[1]} only in {'the first' if q in a.at else 'the second'} {likely(odds(model, x)):.2f}: {rows(a.names, x, x)}")
                    break
