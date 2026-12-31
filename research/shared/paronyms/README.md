# Words that look alike

*hombre* and *hombro*, *Leber* and *Leder*, *fate* and *fat*: who wants to know whether a list can be trusted looks for words like these first. They are few among
all that lists hold, so the [other judges](../deep) hardly see them. This one asks for nothing else.

```sh
python3 pairs.py <gold> <folder of the gold> <usual.tsv.gz> pairs.tsv          # pairs of common words, and whether origins call them akin
shared paronyms <cache> pairs.tsv said.tsv                                     # what the webs of the cache say of them
python3 judge.py said.tsv                                                      # how many strangers the lists call akin, and how many relatives
```

`<gold>` is `gold.cpp` compiled, its folder comes from [`../origins`](../origins). The common words are those of texts in 40 languages ([wordfreq](https://github.com/rspeer/wordfreq)),
which `deep/words.py` wants too. Two words are taken if one is the other with up to three letters more at its end (`more`), if both begin alike and have up to
two other letters behind that (`ends`), or if one letter in them is another one or is missing (`one`).
