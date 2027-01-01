# Pairs of words judged by eye

What the [judge of origins](../origins) cannot say, somebody has to: half of all pairs in the lists are words of whose origins nobody has written, and the
web is right less often there than where they are known.

| file | what | akin | strangers | not decided |
|---|---|---|---|---|
| `deu` `eng` `fin` `fra` `nld` `pol` `spa` `.tsv` | pairs out of the lists of the first trials, of all steps of belief, many of them of the kinds that were wrong most often | 2,101 | 3,013 | 263 |
| `webs.tsv` (Czech, Dutch, French, Italian, Polish, Portuguese, Russian, Spanish, Swedish) | pairs out of the lists of finished webs, of whose origins the judge knows nothing: one for a word and a step of belief | 1,092 | 395 | 122 |

Each line has two words without their marks, and 1 if they are akin, 0 if not, -1 if that could not be decided; `webs.tsv` has the language in front. All words
are from free dictionaries.

Akin are words that have a root in common, inherited or borrowed: *Haus ~ Hausfrau*, *unilatéral ~ latéral*, *père ~ paternel*. Two compounds with the same
part are akin, two words with the same affix are not (*weerklinken ~ weerstreven*), and a name is akin to the word that it is made of.

`pairs.py` gives them in the form that [`../webs`](../webs) wants, where the last stage of the web is taught by them. Those of the first table row get a `*`:
they were not taken by chance, so more of them are strangers than a list has at the same belief.
