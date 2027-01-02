"""explain.py <folder of trees> <sheets> <language> <word> <word>…: why the trees believe what they do of the first word with each of the others.

<sheets>: what `shared web … --asked=<words> --models=<trees 1, 4 and 5> --knobs=origins:1` writes. For each pair how likely it is by trees 4, and by trees 5 with
what dictionaries state of origins, then the numbers that did the most for it or against it. A number does what the way through each tree changes at
the places that ask for it, all leaves below a place counting alike. That is rough, but it shows what to look at."""
import math, struct, sys

def trees(path):
    v = open(path).read().split()
    i, out = 2, []
    for _ in range(int(v[1])):
        n = int(v[i])
        out.append([[float(x) for x in v[i + 1 + 5 * k:i + 6 + 5 * k]] for k in range(n)])
        i += 1 + 5 * n
    means = []
    for t in out:
        m = [0.0] * len(t)
        def go(k):
            m[k] = t[k][4] if t[k][0] < 0 else (go(int(t[k][2])) + go(int(t[k][3]))) / 2
            return m[k]
        go(0)
        means.append(m)
    return float(v[0]), list(zip(out, means))

def explain(model, x):
    total, by = model[0], {}
    for t, m in model[1]:
        k = 0
        total += m[0]
        while t[k][0] >= 0:
            f = int(t[k][0])
            n = int(t[k][2]) if x[f] <= t[k][1] else int(t[k][3])
            by[f] = by.get(f, 0) + m[n] - m[k]
            total += m[n] - m[k]
            k = n
    return total, by

def main():
    models, sheets, lang, asked = sys.argv[1:5]
    others = set(sys.argv[5:])
    names = open(f"{sheets}/names").read().split()
    four, five = trees(f"{models}/all.4.txt"), trees(f"{models}/all.5.txt")
    size, first = 4 * len(names), names.index("owner")
    likely = lambda odds: 1 / (1 + math.exp(-odds))
    with open(f"{sheets}/{lang}.x", "rb") as data:
        for i, line in enumerate(open(f"{sheets}/{lang}.tsv", encoding="utf-8")):
            a, b = line.rstrip("\n").split("\t")[:2]
            if a != asked or b not in others:
                continue
            data.seek(i * size)
            x = struct.unpack(f"<{len(names)}f", data.read(size))
            odds, by = explain(four, x[:first])
            all, more = explain(five, (odds, *x[first:]))
            top = lambda by, name, value, n: ", ".join(f"{name(f)}={value(f):.3g} {v:+.2f}" for f, v in sorted(by.items(), key=lambda t: -abs(t[1]))[:n])
            print(f"== {a} {b}: {likely(odds):.3f}, with origins {likely(all):.3f}")
            print("  ", top(by, lambda f: names[f], lambda f: x[f], 14))
            print("   origins:", top({f: v for f, v in more.items() if f}, lambda f: names[first + f - 1], lambda f: x[first + f - 1], 8))
main()
