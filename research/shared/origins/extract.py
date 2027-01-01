"""extract.py <folder> <part>: keeps of the English Wiktionary what tells of origins, in all languages. One of several readers that share the lines of
wiktextract's dump on the standard input, see round.sh: eleven million entries take two and a half minutes with four of them.

told.<part>.gz has entries that say something of their origin or are forms of others, as JSON: l language, w word, p part of speech, n number of the
etymology, t its templates, c roots, f words that it is a form of (after "p" a participle, "v" another spelling, else "f"), e the text of the
etymology, m no sense of it is in common use, g words of its glosses where there are several etymologies, i names of etymologies and senses, x how
many translations it has, h the word with its marks as the head of the entry has it. silent.<part>.gz has the rest: a word that has such a reading is
not known for sure. editors.<part>.tsv has the words that the editors name as derived from a word or related to it, and heirs.<part>.gz those that they
name as its descendants in younger languages."""
import gzip, re, sys

import orjson

from names import fold

NAMED = set("bg ca cs da de el en eo es fi fr hu it la nb nl pl pt ro ru sh sk sl sv tr uk".split())
RARE = {"obsolete", "archaic", "rare", "dialectal", "misspelling", "nonstandard", "pronunciation-spelling", "uncommon", "abbreviation", "initialism", "acronym"}
WORDS = re.compile(r"[^\W\d_]{3,}")
COMMON = set("the and for with from that this which who whose was are has have had not any all one two its his her their them they used especially something someone somebody form forms plural singular past present participle person third tense simple "
             "first second genitive dative accusative nominative alternative spelling letter word act state being made make making made particular kind type such like other into upon over also more most very than etc often usually where when what".split())
folder, part = sys.argv[1:3]
told = gzip.open(f"{folder}/told.{part}.gz", "wb", compresslevel=2)
silent = gzip.open(f"{folder}/silent.{part}.gz", "wt", encoding="utf-8", compresslevel=2)
editors = open(f"{folder}/editors.{part}.tsv", "w", encoding="utf-8")
heirs = gzip.open(f"{folder}/heirs.{part}.gz", "wt", encoding="utf-8", compresslevel=2)


def below(all_, out, deep=0):
    """Descendants and theirs. One that is translated part by part is none."""
    for x in all_:
        if len(out) > 400:
            return
        if any("calque" in t or "semantic" in t or "influence" in t or "analog" in t or "translation" in t or "matching" in t for t in (x.get("raw_tags") or []) + (x.get("tags") or [])):
            continue
        if x.get("word") and x.get("lang_code") and len(x["word"]) < 60:
            out[x["lang_code"] + "~" + re.sub(r"[|~\t\n\r]", " ", x["word"])] = True
        if deep < 6:
            below(x.get("descendants") or [], out, deep + 1)


n = k = bad = 0
for line in sys.stdin.buffer:
    n += 1
    try:
        d = orjson.loads(line)
    except orjson.JSONDecodeError:
        bad += 1
        continue
    w, l = d.get("word"), d.get("lang_code")
    if not w or not l:
        continue
    senses, text = d.get("senses") or [], d.get("etymology_text") or ""
    if l in NAMED and (a := fold(l, w)) and " " not in a:
        words = {fold(l, x["word"]) for of in [d, *senses] for key in ("derived", "related") for x in of.get(key) or [] if x.get("word") and len(x["word"]) < 60}
        if words := sorted(b for b in words if b and b != a and " " not in b):
            editors.write(f"{l}\t{a}\t{d.get('pos')}\t{d.get('etymology_number') or ''}\t{'|'.join(words)}\n")
    if d.get("descendants"):
        below(d["descendants"], found := {})
        if found:
            heirs.write(f"{l}\t{w}\t{d.get('etymology_number') or ''}\t{d.get('pos')}\t{'|'.join(found)}\n")
    templates = [[x.get("name"), {k: v[:120] for k, v in (x.get("args") or {}).items() if isinstance(v, str)}] for x in d.get("etymology_templates") or []]
    names = [c if isinstance(c, str) else c.get("name", "") for c in (d.get("categories") or []) + [c for s in senses for c in s.get("categories") or []]]
    roots = sorted({c for c in names if " root" in c or "derived from" in c and "Proto" in c})
    # A participle is nearly a word of its own, and so is a word that is only spelled in another way.
    forms = {}
    for s in senses:
        tags = set(s.get("tags") or [])
        for f in s.get("form_of") or []:
            if f.get("word"):
                forms.setdefault(f["word"], "p" if "participle" in tags else "f")
        for f in s.get("alt_of") or []:
            if f.get("word"):
                forms.setdefault(f["word"], "v")
    forms = [kind + word for word, kind in sorted(forms.items())]
    number = d.get("etymology_number")
    minor = bool(senses) and all(RARE & set(s.get("tags") or []) for s in senses)
    if not templates and not any(s.get("form_of") or s.get("alt_of") for s in senses):
        silent.write(f"{l}\t{w}\t{d.get('pos')}\t" + text[:80].replace("\t", " ").replace("\n", " ") + f"\t{number or ''}\t{int(minor)}\n")
    if templates or roots or forms or text:
        r = {"l": l, "w": w, "p": d.get("pos")}
        glosses, ids = [], []
        if number or l.endswith("-pro"):
            for s in senses[:4]:
                glosses += [x for x in WORDS.findall(" ".join(s.get("glosses") or [])[:120].lower()) if x not in COMMON]
        for s in senses:
            i = s.get("senseid") or []
            ids += [i] if isinstance(i, str) else i
        head = next((f["form"] for f in d.get("forms") or [] if "canonical" in (f.get("tags") or []) and f.get("form")), "")
        for key, value in ("n", number), ("h", head if head != w else ""), ("t", templates[:24]), ("c", roots[:12]), ("f", forms[:6]), ("e", text[:500]), ("m", int(minor)), ("g", " ".join(dict.fromkeys(glosses[:14]))), ("i", [x for x in ids if isinstance(x, str)][:8]), ("x", len(d.get("translations") or []) + sum(len(s.get("translations") or []) for s in senses)):
            if value:
                r[key] = value
        told.write(orjson.dumps(r) + b"\n")
        k += 1
told.close(), silent.close(), editors.close(), heirs.close()
print(part, n, "entries,", k, "told,", bad, "broken", file=sys.stderr)
