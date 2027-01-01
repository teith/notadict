#!/usr/bin/env python3
"""All pairs of this folder that somebody could decide on, as `shared heads --pairs` and `shared ways --pairs` want them: lines of a language, two words, and 1 or 0.
Those out of the lists of the first trials were not taken by chance, and say so with a "*"."""
import pathlib

NAMES = {"deu": "de", "eng": "en", "fin": "fi", "fra": "fr", "nld": "nl", "pol": "pl", "spa": "es"}
for file in sorted(pathlib.Path(__file__).parent.glob("*.tsv")):
    for line in file.read_text(encoding="utf-8").splitlines():
        *lang, a, b, akin = line.split("\t")
        if akin in "01":
            print(lang[0] if lang else NAMES[file.stem], a, b, akin + ("" if lang else "*"), sep="\t")
