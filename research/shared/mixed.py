# The lists as the app would show them: the web's words in its order, the places of 0.8.2 counted for half, the web's first word kept. mixed(web, app), and lists(folder of top.tsv, languages, {(language, word): list of 0.8.2}).
import collections
def mixed(a, b, at=10, wt=.5):
    if not a: return a
    p = {c: 1 / (at + i) for i, c in enumerate(a)}
    for i, c in enumerate(b):
        if c in p: p[c] += wt / (at + i)
    return a[:1] + sorted(a[1:], key=lambda c: -p[c])
def shown(near):
    # (In the app a word with .5 is as sure if 0.8.2 has it too.) Of [(word, belief)] in their order those that stand in the main list, the others are "possible".
    many = sum(p >= .8 for _, p in near) >= 10
    return [c for i, (c, p) in enumerate(near) if p >= .8 or many and i < 10 and p >= .65]
def lists(folder, langs, fam, least=None):
    out = {}
    for l in langs:
        top = collections.defaultdict(list)
        for x in open(f"{folder}/{l}.top.tsv", encoding="utf-8"):
            f = x.split("\t", 4); w, c = f[0].replace("ß", "ss"), f[1].replace("ß", "ss")
            if float(f[2]) >= .2: top[w].append((-float(f[3]), c, float(f[2])))
        for w, r in top.items():
            o = mixed(list(dict.fromkeys(c for _, c, _ in sorted(r))), fam.get((l, w), [])); p = {c: q for _, c, q in r}
            out[l, w] = shown([(c, p[c]) for c in o]) if least is None else [c for c in o if p[c] >= least]
    return out
