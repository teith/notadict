# The textbook

What a linguist would type first into a tool for related words: the pairs of the textbooks. 1,620 of them in 13 languages, picked by hand,
[`pairs.txt`](pairs.txt):

- 1,052 that are akin and hardly look it: vowels that take turns (*ziehen ~ Zug*, *звать ~ зов*), consonants that changed (*ziehen ~ Zucht*), two stems of
  one verb (*hacer ~ hecho*, *agere ~ actio*), words that came twice, once by mouth and once out of books (*ojo ~ ocular*, *hoja ~ folio*), and old
  families (*Mehl ~ mahlen*, *ведать ~ свидетель*);
- 523 that look akin and are not: *Leid* and *Lied*, *hombre* and *hombro*, *female* and *male*, *свидетель* and *видеть*;
- 45 that the speakers have joined themselves (*Hängematte*, *Friedhof*): neither right nor wrong, only counted.

```sh
python3 textbook.py pairs pairs.txt > pairs.tsv
shared paronyms <cache> pairs.tsv <out>       # see crates/core/examples/shared.rs
python3 textbook.py judge <out>               # how many are in the lists, which ones are lacking, which strangers are believed in
cut -f4,5 pairs.tsv | gold ask <folder>/pack de   # what the judge itself says of them, language by language
```

The list tries two things. The **judge**, which is made of the English Wiktionary ([origins](../origins)): it called 117 of the 523 strangers near
relatives, and was mended by that. And the **webs**: these pairs are much harder than the usual words of a dictionary, so the shares are far below those of
the lists in [docs/SHARED.md](../../../docs/SHARED.md). Nothing is ever taught on them.

Pairs about which the literature quarrels are left out, and so are those of one spelling (German *Bank*, a bench and a bank): a list of words cannot tell
them apart.
