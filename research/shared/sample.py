"""A folder of links to some dictionaries, picked by chance, each in a folder of its own, and the lines of `dicts` for them.

sample.py <folder of dumps> <folder of the dictionaries> <out folder> <how many> <seed>
"""
import json, os, random, re, sys
from owndicts import line

dumps, folder, out, n, seed = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), int(sys.argv[5])
all_ = []
for f in sorted(os.listdir(dumps)):
    if f.endswith(".meta.json") and "\t" not in f:
        with open(os.path.join(dumps, f), encoding="utf-8") as m:
            meta = json.load(m)
        # One file takes three quarters of an hour, which says nothing of the others.
        if meta["indexed"] + meta["read"] < 600:
            all_.append((f[:-10], meta))
for name, meta in random.Random(seed).sample(all_, n):
    at, file = os.path.split(os.path.join(folder, meta["path"]))
    stem = os.path.splitext(re.sub(r"\.dz$", "", file))[0]
    os.makedirs(os.path.join(out, name))
    for other in os.listdir(at):
        if other == file or other.startswith((stem + ".", stem + "_")):
            os.symlink(os.path.realpath(os.path.join(at, other)), os.path.join(out, name, other))
    print(line(name, meta))
