"""How much of the lists is right, also where nobody has written down the origins. See README.md.

blind.py words <usual.tsv.gz> <out> [seen.tsv …]      words to ask, 50 of each language, none of those that stand in the other files (language, word, …)
blind.py codes <gold> <pack> <shown.tsv>              what the judge says of each pair of the lists, into <shown.tsv>.g
blind.py draw <shown.tsv> <out> <seed> [had.tsv …]    pairs to read that the judge does not know and that no other lists had: printed without the belief
blind.py join <drawn> <readings> <out>                the readings beside the pairs: a line "de 110?…" for each language, 1 akin, 0 strangers, ? not decided
blind.py move <eye.tsv> <shown.tsv> <out>             pairs that were read before, with the beliefs of newer lists
blind.py measure <shown.tsv> <eye.tsv>[=had.tsv] …    the share of right ones, with intervals. Each file of read pairs speaks for those pairs of the lists that
                                                      stand in its `had`; the last one, without a `had`, for all others
<shown.tsv> is what `shared shown` writes: language, word asked, other word, belief, list or maybe or old or out, place, how it is written."""
import sys, os, collections, gzip, math, random, subprocess
import numpy as np

LEAST, PER_LANGUAGE, WORDS = .65, 1.0, 50
STEPS = ((.65, .8, 4), (.8, .9, 3), (.9, .93, 2), (.93, .96, 2), (.96, .98, 2), (.98, 1.1, 2))
LIMITS = (.98, .96, .95, .94, .93, .92, .91, .9, .88, .85, .82, .8, .78, .75, .72, .7, .65)
PACK = {'no': 'nb', 'hr': 'sh', 'bs': 'sh', 'sr': 'sh'}

read = lambda p: [l.rstrip('\n').split('\t') for l in open(p, encoding='utf-8')]


def words(usual, out, *seen):
    """As a reader meets them: every step of the logarithm of the rank as often."""
    no = {(c[0], x) for f in seen for c in read(f) for x in c[1:3]}
    by = collections.defaultdict(list)
    for line in gzip.open(usual, 'rt', encoding='utf-8'):
        c = line.rstrip('\n').split('\t')
        by[c[0]].append(c[1])
    rng = random.Random(20270101)
    with open(out, 'w', encoding='utf-8') as f:
        for lang, ws in sorted(by.items()):
            ws = [w for w in ws if len(w) > 2 and w.isalpha()][:15000]
            if len(ws) < 1000: continue
            got = []
            while len(got) < WORDS:
                w = ws[int(math.exp(rng.uniform(math.log(150), math.log(len(ws))))) - 1]
                if (lang, w) not in no and w not in got: got.append(w)
            f.writelines(f'{lang}\t{w}\n' for w in got)


def codes(gold, pack, shown):
    rows = read(shown)
    by = collections.defaultdict(list)
    for i, r in enumerate(rows):
        if r[2] and r[4] in ('list', 'maybe'): by[r[0]].append(i)
    out = [''] * len(rows)
    for lang, ix in by.items():
        asked = ''.join(f'{rows[i][1]}\t{rows[i][2]}\n' for i in ix).encode()
        said = subprocess.run([gold, 'ask', pack, PACK.get(lang, lang)], input=asked, capture_output=True, env=dict(os.environ, STRICT='1')).stdout.split()
        if len(said) != len(ix):
            print('the judge is silent about', lang, len(ix))
            continue
        for i, x in zip(ix, said): out[i] = x.decode()
    open(shown + '.g', 'w').writelines(x + '\n' for x in out)
    said = [int(x) for x in out if x]
    print(len(said), 'pairs,', f'{100 * sum(x >= 2 or x < 0 for x in said) / max(1, len(said)):.1f} % known')


def draw(shown, out, seed, *had):
    """One pair of a word and a step of belief, as many of each step."""
    code = [l.strip() for l in open(shown + '.g')]
    no = {(r[0], r[1], r[2]) for f in had for r in read(f) if r[2] and r[4] in ('list', 'maybe') and float(r[3]) >= LEAST}
    by = collections.defaultdict(list)
    for r, g in zip(read(shown), code):
        if r[2] and r[4] in ('list', 'maybe') and float(r[3]) >= LEAST and g in ('0', '1') and (r[0], r[1], r[2]) not in no:
            by[r[0]].append((r[1], r[2], float(r[3]), r[6] if len(r) > 6 and r[6] else r[2], r[4]))
    rng = random.Random(int(seed))
    with open(out, 'w', encoding='utf-8') as f:
        for lang in sorted(by):
            some, seen = [], set()
            for a, b, many in STEPS:
                of = collections.defaultdict(list)
                for q in by[lang]:
                    if a <= q[2] < b and q[:2] not in seen: of[q[0]].append(q)
                for w in rng.sample(sorted(of), min(round(many * PER_LANGUAGE), len(of))):
                    some.append(rng.choice(of[w]))
                    seen.add(some[-1][:2])
            rng.shuffle(some)
            print('==', lang, len(some))
            for i in range(0, len(some), 8): print(', '.join(f'{x[0]} ~ {x[3]}' for x in some[i:i + 8]))
            f.writelines(f'{lang}\t{i + 1}\t{q[0]}\t{q[1]}\t{q[2]:.4f}\t{q[4]}\n' for i, q in enumerate(some))


def join(drawn, readings, out):
    by = collections.defaultdict(list)
    for c in read(drawn): by[c[0]].append(c)
    with open(out, 'w', encoding='utf-8') as f:
        for line in open(readings):
            if not line.strip(): continue
            lang, rest = line.split(None, 1)
            said = [x for x in rest if x in '01?']
            assert len(said) == len(by[lang]), (lang, len(said), len(by[lang]))
            f.writelines('\t'.join((lang, c[2], c[3], {'?': '-1'}.get(x, x), c[4], c[5])) + '\n' for c, x in zip(by[lang], said))


def move(eye, shown, out):
    new = {(r[0], r[1], r[2]): (float(r[3]), r[4]) for r in read(shown) if r[2] and r[4] in ('list', 'maybe', 'out')}
    with open(out, 'w', encoding='utf-8') as f:
        for e in read(eye):
            x = new.get((e[0], e[1], e[2]))
            if x and x[0] >= LEAST: f.write('\t'.join((*e[:4], f'{x[0]:.4f}', x[1])) + '\n')


def fit(x, y):
    """Logistic regression with a prior of variance 1 for all weights but the first (Newton's method)."""
    x = np.concatenate([np.ones((len(x), 1)), x], 1)
    w, hold = np.zeros(x.shape[1]), np.eye(x.shape[1])
    hold[0, 0] = 0
    for _ in range(40):
        p = 1 / (1 + np.exp(-x @ w))
        step = np.linalg.solve((x * (p * (1 - p))[:, None]).T @ x + hold, x.T @ (y - p) - hold @ w)
        w += step
        if abs(step).max() < 1e-7: break
    return lambda z: 1 / (1 + np.exp(-(w[0] + z @ w[1:])))


def measure(shown, *eyes, times=200):
    rows, code = read(shown), [l.strip() for l in open(shown + '.g')]
    had, pairs = [], []
    for k, e in enumerate(eyes):
        path, _, where = e.partition('=')
        had.append({(r[0], r[1], r[2]) for r in read(where) if r[2] and r[4] in ('list', 'maybe') and float(r[3]) >= LEAST} if where else None)
        pairs += [(*c[:5], k) for c in read(path) if c[3] != '-1']
    langs = sorted({e[0] for e in pairs})
    at = {l: i for i, l in enumerate(langs)}

    def told(p, l, g):
        """The belief, bent at one half and at .95, whose readings speak for the pair, and the language."""
        p = np.clip(p, .02, .998)
        z = np.log(p / (1 - p))
        own = np.zeros((len(z), len(langs)))
        own[np.arange(len(z)), l] = .7
        which = [x for k in range(1, len(eyes)) for x in ((g == k) * 1., (g == k) * (z - 2) * .5)]
        return np.concatenate([np.stack([z, np.minimum(z, 0), np.maximum(z - 3, 0), *which], 1), own], 1)

    ep, el = np.array([float(e[4]) for e in pairs]), np.array([at[e[0]] for e in pairs])
    ey, eg = np.array([float(e[3]) for e in pairs]), np.array([e[5] for e in pairs])
    asked = collections.defaultdict(set)
    for r in rows: asked[r[0]].add(r[1])
    of = collections.defaultdict(list)
    for r, g in zip(rows, code):
        if g and r[4] in ('list', 'maybe') and r[0] in at:
            key = (r[0], r[1], r[2])
            which = next((k for k, h in enumerate(had) if h is None or key in h), len(had) - 1)
            of[r[4], r[0]].append((float(r[3]), int(g), r[1], which))
    lists = {}
    for (place, l), v in of.items():
        if len(v) < 30: continue
        p, g, w, k = (np.array(x) for x in zip(*v))
        u, wi = np.unique(w, return_inverse=True)
        lists[place, l] = (p, (g >= 2) | (g < 0), (g > 0) * 1., wi, len(u), len(asked[l]), k)

    def once(rng):
        """The lists of all languages, each pair with how likely it is right, and how often its word was drawn."""
        i = np.arange(len(pairs)) if rng is None else np.concatenate([rng.choice(ix, len(ix)) for l in range(len(langs)) for k in range(len(eyes)) for ix in [np.flatnonzero((el == l) & (eg == k))] if len(ix)])
        m = fit(told(ep[i], el[i], eg[i]), ey[i])
        out = {}
        for (place, l), (p, known, right, wi, nw, na, k) in lists.items():
            c = np.ones(nw) if rng is None else np.bincount(rng.integers(0, nw, nw), minlength=nw) * 1.
            v = np.where(known, right, m(told(p, np.full(len(p), at[l]), k)))
            out[place, l] = (p, v, c[wi] / c.sum() * nw / na, known)
        return out

    share = lambda v, w, s: (v * w)[s].sum() / max(w[s].sum(), 1e-9) if s.any() else np.nan
    def of_lists(o):
        r = {key: (share(v, w, p > -9), share(v, w, known), share(v, w, ~known), (v * w).sum(), w.sum()) for key, (p, v, w, known) in o.items()}
        for place in ('list', 'maybe'):
            a = np.array([x for (q, l), x in r.items() if q == place])
            if len(a): r[place, 'all'] = tuple(np.nanmean(a, 0))
        return r
    def of_limits(o):
        out = np.full((len(LIMITS), 2, len(langs)), np.nan)
        for l in langs:
            x = [o[place, l] for place in ('list', 'maybe') if (place, l) in o]
            if not x: continue
            p, v, w = (np.concatenate([y[i] for y in x]) for i in range(3))
            for j, c in enumerate(LIMITS):
                if (p >= c).any(): out[j, 0, at[l]], out[j, 1, at[l]] = share(v, w, p >= c), (v * w)[p >= c].sum()
        return np.nanmean(out, 2)

    rng = np.random.default_rng(5)
    first, more = once(None), [once(rng) for _ in range(times)]
    one, many = of_lists(first), [of_lists(o) for o in more]
    for place in ('list', 'maybe'):
        print(f'== {place}: right of all in % (its interval of 95 %) | of those with known origins | of the others | known in % | right words in a list, of so many')
        for l in sorted([l for q, l in one if q == place], key=lambda l: (l != 'all', -one[place, l][0])):
            o = one[place, l]
            lo, hi = np.percentile([m[place, l][0] for m in many if (place, l) in m], [2.5, 97.5])
            known = np.mean([lists[place, x][1].mean() for x in langs if (place, x) in lists and l in (x, 'all')])
            print(f'{l:4} {100 * o[0]:5.1f} ({100 * lo:.1f} to {100 * hi:.1f}) | {100 * o[1]:5.1f} | {100 * o[2]:5.1f} | {100 * known:3.0f} | {o[3]:.2f} of {o[4]:.2f}')
    # Learn then Test (Angelopoulos et al. 2021, arXiv 2110.01052): from the strictest limit on, as long as the lower end stays above what is promised
    o, m = of_limits(first), np.array([of_limits(x)[:, 0] for x in more])
    print('== all that is shown from a limit on: right in %, at least (95 %, one-sided) | right words')
    for j, c in enumerate(LIMITS): print(f'{c:.2f}: {100 * o[j, 0]:5.1f} {100 * np.percentile(m[:, j], 5):5.1f} | {o[j, 1]:.1f}')


if __name__ == '__main__':
    if len(sys.argv) < 3 or sys.argv[1] not in ('words', 'codes', 'draw', 'join', 'move', 'measure'): sys.exit(__doc__)
    globals()[sys.argv[1]](*sys.argv[2:])
