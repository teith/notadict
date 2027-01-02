"""few.py <dictionaries> <cache> <how many> <seed> <dictionaries to> <cache to>: a small collection out of a large one that is prepared already, to teach with.

Of each language it gets so many dictionaries, by chance but the same ones for the same seed. Both folders are made of links, so nothing is prepared
anew; the webs are not taken along. $LEAVE: dictionaries whose path matches are left out, and so are those with fewer than 3000 words."""
import collections, json, os, random, re, sys

own, cache, many, seed, own_to, cache_to = sys.argv[1:]
LEAST, leave = 3000, re.compile(os.environ.get("LEAVE", "^$"))
catalogue = json.load(open(f"{cache}/catalogue.json"))
by = collections.defaultdict(list)
for d in catalogue["dicts"]:
    if d["state"] == "ready" and d["enabled"] and d["words"] >= LEAST and d["from"] and not leave.search(d["path"]) and not leave.search(d["name"]):
        by[d["from"]].append(d)
some = [d for lang, all in sorted(by.items()) for d in random.Random(f"{seed} {lang}").sample(sorted(all, key=lambda d: d["path"]), min(int(many), len(all)))]
files = collections.defaultdict(list)
for f in os.listdir(cache):
    if not f.startswith("web"):
        files[re.split(r"[-.]", f, maxsplit=1)[0]].append(f)
os.makedirs(own_to), os.makedirs(cache_to)
for d in some:
    top = d["path"].split("/")[0]
    if not os.path.lexists(f"{own_to}/{top}"):
        os.symlink(os.path.realpath(f"{own}/{top}"), f"{own_to}/{top}")
    for f in files[d["id"]]:
        os.link(f"{cache}/{f}", f"{cache_to}/{f}")
json.dump({**catalogue, "dicts": some}, open(f"{cache_to}/catalogue.json", "w"), ensure_ascii=False)
print(len(some), "dictionaries of", len(by), "languages")
