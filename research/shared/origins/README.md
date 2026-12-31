# Origins

What two words of a language come from, for 84 languages, out of the English Wiktionary: the judge of all lists, and the teacher of the later trees.
See “What is a relative” in [docs/SHARED.md](../../../docs/SHARED.md).

```sh
pip install orjson wordfreq
c++ -O2 -std=c++20 -pthread origins.cpp -o origins
mkdir -p <folder>/raw
# Reads some 2.5 GB from the net and keeps 300 MB of it. A few minutes to a quarter of an hour.
python3 extract.py https://huggingface.co/datasets/DataDock/wiktextract/resolve/main/2026-10-01.jsonl.gz <folder>
# Who comes from whom, in four parts at once. Two minutes, 150 MB.
for i in 0 1 2 3; do python3 parents.py <folder> $i 4 & done; wait
# All that each word comes from. A minute, 5 GB of memory.
./origins <folder> de,en,fr,ko,vi
gzip <folder>/gold/*.gold
# The same for words of different languages, 144 of them: <folder>/abroad, for ../abroad.
./origins <folder> de,en,fr,la,ang,goh abroad
```

`<folder>/gold` is what [`gold.cpp`](../gold.cpp), [`shown.py`](../shown.py) and [`deep/round.sh`](../deep/round.sh) ask for (`$W/gold4/pack` there): `gold ask <folder>/gold deu` tells of
each line with two words whether they are akin (3 near relatives, 2 of one old root that both have inherited), of one old root in some other way (1),
not known (0), or strangers (−2, or −1 where not everything is followed to its end).

- **`extract.py`** keeps of each entry its templates of etymologies, its roots, the words that it is a form of, the text of its etymology, and which
  words the editors name as derived from it or related to it.
- **`parents.py`** reads the templates of all languages: inherited, borrowed, made of parts, of an affix, of a root. A word that was translated part by
  part is no relative. Where the templates say nothing, a word named after “from” in the text is taken, if it has an entry of its own. In Korean and
  Vietnamese the signs of Chinese that a word is written with are its parents; those in more than one of 125 such words (人, 的, 化) are nearly affixes,
  and who shares only these is neither akin nor a stranger.
- **`origins.cpp`** follows all parents back to where nobody knows more, and writes down what words may share: ancestors, roots of languages that nobody
  has written down, affixes. Strangers are only words of which everything is followed to an end.

The dump of October 2026 is made by [wiktextract](https://github.com/tatuylonen/wiktextract) ([Ylonen 2022](https://aclanthology.org/2022.lrec-1.140/)). The text of Wiktionary is under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), written by its [editors](https://en.wiktionary.org/). Nothing of this is in the app.
