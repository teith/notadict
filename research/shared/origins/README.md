# Origins

What two words of a language come from, for 84 languages, out of the English Wiktionary, and out of the German, French, Russian and Spanish ones where that says
nothing: the judge of all lists, and the teacher of the trees.
See “What is a relative” in [docs/SHARED.md](../../../docs/SHARED.md).

```sh
pip install orjson wordfreq pyarrow
# Everything: reads 3 GB from the net and keeps 450 MB of it. A quarter of an hour on four cores, 5 GB of memory. `split` has to be that of GNU.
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
- **`native.py`** reads what the German, the French, the Russian and the Spanish edition say of origins.
- **`origins.cpp`** follows all parents back to where nobody knows more, and writes down what words may share: ancestors, roots of languages that nobody
  has written down, affixes. Strangers are only words of which everything is followed to an end.

## Ancestors are words, not spellings

Until 2027 the judge followed an ancestor by its letters. But *meat* and *meet* are both Middle English `mete`, *bear* and *beer* are `bere`, *sweet* and
*sweat* are `swete`, and there are two old roots `*men-`, “to think” and “small”. So just those strangers that look most alike were called akin, and the
trees learned to forgive them. The [textbook](../textbook) showed it: of 523 pairs that linguists warn of 117 were near relatives to the judge. Now 18
are, most of them rightly, by a homograph: `mensis` is a form of `mensa` too.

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

## What only the eye found

A judge that is wrong in the same way each time is not seen in numbers. So pairs that the web was sure of and the judge called strangers were read one by
one, and what was behind each mistake was mended for all languages:

- **Texts that name two parts.** *Erlkönig* “from Erle + König” has no template, and only the word after “from” was taken. Now both are parts. Where the text
  names a part that no template has, the word is left open.
- **Two words without a number.** *Mehr* is “more” and, far to the south, “carrot”; each has an entry with an origin of its own, but the etymologies are
  not numbered. Entries of one word that name different parents are several words.
- **Affixes that nobody explains.** *злодей* is `*zъlъ` and an affix `*-dějь`, of which nothing is said that it is “to do” itself. A word with such a rare
  affix is not followed to its end.
- **Branches of a family.** *езда* goes back to a Balto-Slavic word, and the steps behind are told of no one: then its branch is no end.
- **Small words.** Prepositions stand among the affixes of what they make, with all that they come from, but they are not taken away from the words that
  are made of nothing else (*średni* and *bezpośredni*).
- **A word is not made of a form of itself**, though *incrementar* “from incremento” could mean its own “I increase”.
- **Words of English in texts about others.** Only what has no entry in English is taken for a word of the language that the text speaks of.
- **Parts that are only shown.** *живопись* is “живой + -о- + -пись”, where the last one has no entry and the template does not name it. So nobody noticed that
  it was lacking, and *подписание* was a stranger. The same where the text begins with a part that no template has: “From centro and Ancient Greek μέρος”, “From
  νέος + λόγος + -isme”. Now these words are left open.
- **Origins that are too short.** Other editions often name one part and forget the rest: *odorífico* of `odor`, *astronyme* of `ἀστήρ`. A word that is more than
  half as long again as all that it is said to be made of is left open.
- **Reconstructed words that begin alike.** *юнец* goes back to `*jȗnъ` and *юноша* to `*junoxa`, and nobody explains either of these. Where the chains of both
  break off at words that begin alike, or end in old words with the same first three consonants (`*kʷetwores`, `*kʷetwr̥tos`), nothing is known of the two.
- **Names of languages.** “From Picard or Norman” names no parent, though *Picard* has an entry. A word with a capital is no parent of one without, unless
  both begin alike, or all nouns of the language are written so.

Of the pairs at a belief of 0.8 and more that were strangers by the judge before, 27 % are none any more. It was checked with a collection that nobody here has
made: [Universal Derivations](https://ufal.mff.cuni.cz/universal-derivations) 1.1 joins the words of one root to trees, by hand or half so, and of its
pairs in ten languages the judge had called 2.1 % strangers and calls 1.2 % so now. (Some of these trees are not free, so nothing of them is used or kept here.)

## What other editions know

An edition explains best what is its own. Of the German pairs that the web is surest of, the English Wiktionary knew nothing about 84 %, of the French ones
about 80 %, of the Russian and Spanish ones about 68 and 62 %: compounds and derived words have an entry there, but no origin. Only 93 to 94 % of these unknown
pairs were right when 495 of them were read by eye, against 98 to 99 % of the known ones, so a judge who keeps silent flatters. And it keeps silent about just
those strangers that matter: *einbüßen* ~ *Busfahren*, *befestigen* ~ *Weinfest*, *überschauen* ~ *Schneeschauer*, *fermentable* ~ *refermer*, *insuffler* ~
*insuffisant*.

Other editions write origins as sentences, nearly always the same ones: “Determinativkompositum aus den Substantiven Weste und Tasche sowie dem Fugenelement
-n”, “Dérivé de roder, avec le suffixe -oir”, “Происходит от гл. рисовать, далее от …”, “De titular y el sufijo -ción”. `native.py` knows the words of grammar in
them, and takes a sentence only if nothing is left over when these, the affixes and the parts are taken out, and if the parts can be seen in the word. So 444,000
of 569,000 are understood. They speak for 315,000 words of which the English edition says nothing; where it says something, it is asked first.

- Where two editions explain one word, they mostly name the same parts: 23,404 times in German, 843 times some of them, 507 times others, most of which are right
  as well (*Unabhängigkeit* of *unabhängig*, or of *un-* and *Abhängigkeit*). In Russian it is 8,391, 874 and 2,081 (*оскорблять* of *скорбь*, or of
  *оскорбить*), in Spanish 10,057, 140 and 1,042.
- [Glawinette](http://redac.univ-tlse2.fr/lexiques/glawinette.html) ([Hathout et al. 2020](https://aclanthology.org/2020.lrec-1.478/)) has 63,684 pairs of 15,735
  French families, made from the definitions and the lists of derived words of the French Wiktionary, where they form regular patterns, and not from its origins.
  The judge knows 61 % of them as relatives now, 40 % before, and calls 0.09 % of those it knows strangers, 0.22 % before.
- Lists of derived words in these editions are less careful than those in the English one: *cordonnier* stands under *corde*, *Maulwurf* under *Maul*. They only make
  a stranger “not known”.
- Of the pairs at 0.95 and more now 63 % are not known in German, 68 in French, 60 in Russian and 53 in Spanish. Those that are known are 99.1, 97.9, 99.8 and
  98.9 % right.

Dictionaries that are made from any Wiktionary have to stay out of the webs that are taught or judged, or the judge would be asked about itself.

The judge is careful, not complete. Of hard pairs it often says “not known”, and these are not counted, so a list may be a little worse than its numbers.

The dump of October 2026 is made by [wiktextract](https://github.com/tatuylonen/wiktextract) ([Ylonen 2022](https://aclanthology.org/2022.lrec-1.140/)), the German edition by the same
([cstr](https://huggingface.co/datasets/cstr/de-wiktionary-extracted-full), [yuanxin112](https://huggingface.co/datasets/yuanxin112/wiktionary-morph)), the French one of December 2023 by
[OpenLLM-France](https://huggingface.co/datasets/OpenLLM-France/wiktionary), the Russian and the Spanish one of December 2026 by [reader.dict](https://www.reader-dict.com). The text of Wiktionary is under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), written by its editors. Nothing of this is in the app.
