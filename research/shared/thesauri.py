"""Synonyms by meanings out of the thesauri of LibreOffice, for the words that are asked for.

thesauri.py <folder of unpacked mythes-* packages> <asked words> <out.tsv.gz>
Columns: language, folded word, its meanings with "||" between them, "|" between the words of one. Beside "*" stand all words that
the thesaurus has.
"""
import collections, glob, gzip, re, sys
from measure import fold

FILES = {"ces": "cs_CZ", "deu": "de_DE", "eng": "en_US", "spa": "es_ES", "fra": "fr", "hun": "hu_HU", "ita": "it_IT", "pol": "pl_PL", "por": "pt_PT", "rus": "ru_RU", "swe": "sv_SE"}
# Labels of words that are no synonyms: wider and narrower terms, opposites, others that are only related.
NOT = re.compile(r"\((generic term|related term|similar term|antonym|poj.cie nadrz.dne|poj.cie podrz.dne|antonim|oberbegriff|unterbegriff|ant.{1,3}nimo|kateg.ria|antonym[a-z]*)\)", re.I)


def load(path):
    code, _, body = open(path, "rb").read().partition(b"\n")
    lines = [l.rstrip("\r") for l in body.decode(code.strip().decode(), "replace").split("\n")]
    out, i = collections.defaultdict(list), 0
    while i < len(lines):
        word, _, n = lines[i].rpartition("|")
        i += 1
        if not n.strip().isdigit():
            continue
        word = fold(re.sub(r"\([^)]*\)", "", word))
        for line in lines[i:i + int(n)]:
            words = {fold(re.sub(r"\([^)]*\)", "", x)) for x in line.split("|")[1:] if not NOT.search(x)}
            words = {w for w in words if w.isalpha() and w != word}
            if words and word.isalpha():
                out[word].append(sorted(words))
        i += int(n)
    return out


if __name__ == "__main__":
    folder, asked, out = sys.argv[1:4]
    want = collections.defaultdict(set)
    for line in open(asked, encoding="utf-8"):
        lang, word = line.rstrip("\n").split("\t")[:2]
        want[lang].add(fold(word))
    with gzip.open(out, "wt", encoding="utf-8") as f:
        for lang, name in FILES.items():
            path = glob.glob(f"{folder}/**/th*_{name}*.dat", recursive=True)[0]
            all_ = load(path)
            found = sorted(w for w in want[lang] if w in all_)
            f.write(f"{lang}\t*\t{'|'.join(sorted(all_))}\n")
            f.writelines(f"{lang}\t{w}\t{'||'.join('|'.join(m) for m in all_[w])}\n" for w in found)
            print(lang, len(all_), "words,", len(found), "of the", len(want[lang]), "that are asked for")
