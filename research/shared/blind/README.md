# How right the lists are, read blind

The [judge of origins](../origins) knows a third of the pairs in the lists of a large collection, and the web is right more often there than
elsewhere: what is easy to find has been written down by somebody. Whoever counts only those tells a flattering number. Medicine calls it
verification bias ([Cronin and Vickers 2008](https://pmc.ncbi.nlm.nih.gov/articles/PMC2600821)). So some of the other pairs are read by eye, and
the readings speak for the rest of them.

`blind.py` does all of it and needs nothing but numpy:

1. **words.** 50 words of each of 25 languages, none of which has taught or tested anything before. They come from the 15,000 commonest words of
   [wordfreq](https://github.com/rspeer/wordfreq), each step of the logarithm of the rank as often as any other: that is how a reader meets them.
   Latin, which wordfreq does not have, comes from the headwords that several of the dictionaries share.
2. **shared shown** (an example of `dict-core`) writes the lists of these words as the app shows them.
3. **codes.** What the judge says of each pair.
4. **draw.** Pairs that the judge does not know, one for a word and a step of belief, as many of each step. They are printed in an order that means
   nothing, without the belief and without the place in the list.
5. **Reading.** One line for a language, a sign for a pair: 1 akin, 0 strangers, ? not decided. Akin are words with a root in common, inherited or
   borrowed. Two compounds with the same part are akin, two words with the same affix are not, unless the word asked is that affix itself
   (*micro ~ microcline*). A name is akin to the word that it is made of. Where the eye is not sure, dictionaries are asked, and if they say nothing it
   is a ?.
6. **measure.** For each language, how often an unknown pair is right is a curve over belief (a logistic regression over all languages, pulled towards
   the common one where a language has few readings). Known pairs speak for themselves, unknown ones by that curve. The intervals come from drawing
   the words and the readings anew two hundred times, and hold 95 of 100.

A later web has other lists. Pairs that were read before stay (`move`), and only some of those that are new are drawn and read.

The first four are of 21 languages, out of the 1,353 dictionaries of one reader. He has bought them, so neither the lists nor the readings are here. The last one,
of ten languages, can be repeated: `small.tsv` has the words, what was read, and what the web believed (a - where the word is in no web and only the lists of 0.8.2
have it).

| lists | read | main list, right | right words for each asked | possible ones, right | right words |
|---|---|---|---|---|---|
| those of 0.8.2, where each dictionary finds its own | 167 | 94.3 % (92.4 to 95.8) | 15.9 | | |
| the first web that was given out | 679 | 96.1 % (94.9 to 97.2) | 34.5 | 79.5 % (76.6 to 82.4) | 3.9 |
| the web of January 2027, with stricter limits | 272, and 422 of those above | 97.3 % (96.2 to 98.1) | 28.6 | 86.2 % (84.0 to 88.4) | 7.7 |
| the same with a place in a row for whoever is worth most | 137, and 636 of those above | 97.3 % (96.3 to 98.3) | 29.2 | 86.2 % (83.9 to 88.3) | 8.5 |
| 69 free dictionaries on a phone with 700 MB free | 202 (`small.tsv`) | 98.3 % (96.7 to 99.1) | 11.1 | 87.2 % (83.7 to 90.4) | 10.1 |

Each language counts as much as any other. The limits that were chosen with these numbers are in `engine/related/shared/answer.rs`; how the share of right
ones falls with the limit, and which limit can be promised, is in [docs/SHARED.md](../../../docs/SHARED.md).
