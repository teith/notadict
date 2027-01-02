"""tables.py <judge> <lists> <table>…: how many of the pairs in tables that `shared sounds` has written (<lang>-<lang>.tsv) are of one origin, as far as the
judge of ../abroad knows."""
import os, subprocess, sys

judge, lists, *tables = sys.argv[1:]
rows, asked = [], []
for path in tables:
    a, b = os.path.basename(path)[:-4].split('-')
    for line in open(path, encoding='utf-8'):
        place, two, count, sure, pairs = line.rstrip('\n').split('\t')[:5]
        for i, pair in enumerate(pairs.split(', ')):
            words = pair.split('~')
            if len(words) == 2 and '?' not in words:
                rows.append((f'{a}-{b}', place, int(count.split('/')[0]), i < int(sure)))
                asked.append(f'{a}\t{words[0].lower()}\t{b}\t{words[1].lower()}')
codes = [int(c) for c in subprocess.run([judge, 'ask', lists], input='\n'.join(asked) + '\n', capture_output=True, text=True, check=True).stdout.split()]


def show(name, of):
    some = [c for r, c in zip(rows, codes) if of(r)]
    known = [c > 0 for c in some if c]
    print(f'{name:28} {len(some):6} pairs, {100 * len(known) / max(len(some), 1):3.0f} % known, right of these {100 * sum(known) / max(len(known), 1):5.1f} %')


show('all', lambda r: True)
show('surely of one origin', lambda r: r[3])
show('perhaps', lambda r: not r[3])
for place in ('before', 'vowel', 'after'): show(place, lambda r: r[1] == place)
for name, least, most in (('lines of 3 to 5 roots', 3, 6), ('of 6 to 19', 6, 20), ('of 20 and more', 20, 1 << 30)): show(name, lambda r: least <= r[2] < most)
for two in sorted({r[0] for r in rows}): show(two, lambda r: r[0] == two)
