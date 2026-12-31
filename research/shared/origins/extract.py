"""extract.py <wiktextract.jsonl.gz or its address> <folder>: keeps of the English Wiktionary what tells of origins, in all languages.

all.jsonl.gz has entries with templates of etymologies, roots, or a word that they are a form of; bare.tsv.gz has those that say nothing of an
origin: a word that has such a reading is not known for sure; editors/<language>.tsv has the words that the editors name as derived from a word or
related to it. Eleven million entries take a quarter of an hour."""
import collections, gzip, os, subprocess, sys

import orjson

from names import fold

# Where signs of Chinese make the words, all that share a sign are named, and where few editors work, hardly any.
NAMED = set("bg ca cs da de el en eo es fi fr hu it la nb nl pl pt ro ru sh sk sl sv tr uk".split())

source, folder = sys.argv[1:3]
read = ["curl", "-sL", "--retry", "8", source] if source.startswith("http") else ["cat", source]
first = subprocess.Popen(read, stdout=subprocess.PIPE)
second = subprocess.Popen(["gzip", "-dc"], stdin=first.stdout, stdout=subprocess.PIPE, bufsize=1 << 22)
told, silent = gzip.open(f"{folder}/all.jsonl.gz", "wb", compresslevel=3), gzip.open(f"{folder}/bare.tsv.gz", "wt", encoding="utf-8", compresslevel=3)
named = collections.defaultdict(list)
n = k = 0
for line in second.stdout:
    n += 1
    if n % 1000000 == 0:
        print(n, k, flush=True)
    try:
        d = orjson.loads(line)
    except orjson.JSONDecodeError:
        continue
    w, l = d.get("word"), d.get("lang_code")
    if not w or not l:
        continue
    senses, text = d.get("senses") or [], d.get("etymology_text") or ""
    if l in NAMED and (a := fold(l, w)) and " " not in a:
        words = {fold(l, x["word"]) for of in [d, *senses] for key in ("derived", "related") for x in of.get(key) or [] if x.get("word") and len(x["word"]) < 60}
        if words := sorted(b for b in words if b and b != a and " " not in b):
            named[l].append(f"{a}\t{'|'.join(words)}\n")
    templates = [[x.get("name"), {k: v[:120] for k, v in (x.get("args") or {}).items() if isinstance(v, str)}] for x in d.get("etymology_templates") or []]
    names = [c if isinstance(c, str) else c.get("name", "") for c in (d.get("categories") or []) + [c for s in senses for c in s.get("categories") or []]]
    roots = sorted({c for c in names if " root" in c or "derived from" in c and "Proto" in c})
    forms = sorted({f.get("word") for s in senses for f in (s.get("form_of") or []) + (s.get("alt_of") or []) if f.get("word")})
    if not templates and not any(s.get("form_of") or s.get("alt_of") for s in senses):
        silent.write(f"{l}\t{w}\t{d.get('pos')}\t" + text[:80].replace("\t", " ").replace("\n", " ") + "\n")
    if templates or roots or forms or text:
        r = {"l": l, "w": w, "p": d.get("pos")}
        for key, value in ("n", d.get("etymology_number")), ("t", templates[:24]), ("c", roots[:12]), ("f", forms[:6]), ("e", text[:500]):
            if value:
                r[key] = value
        told.write(orjson.dumps(r) + b"\n")
        k += 1
told.close(), silent.close()
os.makedirs(f"{folder}/editors", exist_ok=True)
for l, lines in named.items():
    with open(f"{folder}/editors/{l}.tsv", "w", encoding="utf-8") as out:
        out.writelines(lines)
print(n, "entries,", k, "with an origin; gzip says", second.wait())
