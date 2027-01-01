# Origins

What two words of a language come from, for 84 languages, out of the English Wiktionary: the judge of all lists, and the teacher of the later trees.
See “What is a relative” in [docs/SHARED.md](../../../docs/SHARED.md).

```sh
pip install orjson wordfreq
# Everything: reads 2.5 GB from the net and keeps 450 MB of it. Ten minutes on four cores, 5 GB of memory. `split` has to be that of GNU.
./round.sh <folder>
```

`<folder>/pack` is what [`gold.cpp`](../gold.cpp), [`shown.py`](../shown.py) and [`deep/round.sh`](../deep/round.sh) ask for: `gold ask <folder>/pack de`
tells of each line with two words whether they are akin (3 near relatives, 2 of one old root that both have inherited), of one old root in some other
way (1), not known (0), or strangers (−2, or −1 where not everything is followed to its end). `<folder>/abroad` has the same for words of different
languages, 144 of them, for [`abroad`](../abroad), and `<folder>/made` which word is made of which, for [`nest`](../nest).

- **`extract.py`** keeps of each entry its templates of etymologies, its roots, the words that it is a form of, the text of its etymology, what it names
  as its descendants, and which words the editors name as derived from it or related to it.
- **`parents.py`** reads the templates of all languages: inherited, borrowed, made of parts, of an affix, of a root. A word that was translated part by
  part is no relative. Where the templates say nothing, a word named after “from” in the text is taken, if it has an entry of its own. In Korean and
  Vietnamese the signs of Chinese that a word is written with are its parents; those in more than one of 125 such words (人, 的, 化) are nearly affixes,
  and who shares only these is neither akin nor a stranger.
- **`origins.cpp`** follows all parents back to where nobody knows more, and writes down what words may share: ancestors, roots of languages that nobody
  has written down, affixes. Strangers are only words of which everything is followed to an end.

## Ancestors are words, not spellings

Until 2027 the judge followed an ancestor by its letters. But *meat* and *meet* are both Middle English `mete`, *bear* and *beer* are `bere`, *sweet* and
*sweat* are `swete`, and there are two old roots `*men-`, “to think” and “small”. So just those strangers that look most alike were called akin, and the
trees learned to forgive them. The [textbook](../textbook) showed it: of 523 pairs that linguists warn of 117 were near relatives to the judge. Now 16
are, nine of them rightly, by a homograph: `mensis` is a form of `mensa` too.

Each etymology of an entry is a word of its own now. Which one a parent is, is told by all that the two entries say:

| what both say | points |
| --- | --- |
| the template names the etymology or the sense (`<id:…>`) | 20 |
| the older word lists the younger one as its descendant | 10, or 3 if it lists another word that the younger one comes from |
| editors list the one as derived from the other | 8 |
| both state the same ancestor | 4, or 2 if it is one further back |
| words of the gloss | 3 or 4 |
| the word with its marks, `kōl` and `kol` | 4, or 1 if neither has marks |

The part of speech only breaks ties. A parent for which nothing speaks is another word if the chains behind both name different words of one language. If
an older word has no entry, those who name it are laid beside each other: Middle High German `bunt` is the parent of *bunt*, which goes on to Latin
`punctus`, and of *Bund*, which goes on to `*bundą`. What stays open is written down as such: two words that may have a parent in common are “not known”,
neither akin nor strangers.

Three more rules came from the same pairs. Readings that hardly anybody knows (without a sense in common use, or with less than a twentieth of the
translations that the best known one has), names, and mere forms can make two words “not known”, but not akin. Forms do not hand on what their words come
from to those who are made of a homograph. And where the lists of the editors say that two words go together, while their origins are known and differ,
nothing is known.

The dump of October 2026 is made by [wiktextract](https://github.com/tatuylonen/wiktextract) ([Ylonen 2022](https://aclanthology.org/2022.lrec-1.140/)). The text of Wiktionary is under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), written by its [editors](https://en.wiktionary.org/). Nothing of this is in the app.
