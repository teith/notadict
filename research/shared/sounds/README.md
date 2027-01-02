# What answers to what in two languages

*Zunge ~ tongue, zehn ~ ten, zwei ~ two*: where German has z before the vowel of a root, English has t. “Alternations” shows such a table for any two
languages of the reader: the consonants before the vowel of a root, that vowel, the consonants after it, each with how many roots show it. How it is
counted is in [`related/sounds.rs`](../../../crates/core/src/related/sounds.rs), where the words come from in
[`shared/sounds.rs`](../../../crates/core/src/engine/related/shared/sounds.rs), and what it is good for in [`docs/SHARED.md`](../../../docs/SHARED.md).

```sh
# On the reader's own dictionaries. MORE: known.tsv of other ones, to teach with both.
NEAR=6 ./round.sh <name> build pairs teach app tables
```

`teach.cpp` teaches trees how likely two words of one meaning are of one origin, out of pairs that the lists of [`../origins`](../origins) know;
`tables.py` has the same lists judge what the tables show. In `known.tsv` there are numbers and the names of languages, no words.

## How right it is

Of 1.5 million pairs of words with known origins 0.8 million are out of the 1,353 dictionaries of one reader and 0.7 million out of 287 free ones. 1.4 million of
them, of 443 pairs of languages, taught the trees in the app: at most 8,000 of each two languages out of either. Judged by trees that have seen no pair with a
language of either branch:

| | in the right order | found where 90 of a hundred are right | where 95 are |
|---|---|---|---|
| the reader's: letters of any two languages and how many dictionaries | 0.907 | 54.2 % | 44.4 % |
| and the letters of just these two, and the partners of both words | 0.917 | 56.8 % | 49.9 % |
| where letters say little | 0.846 → 0.862 | 1.0 → 13.7 % | 0.1 → 3.0 % |
| the free ones | 0.930 → 0.940 | 67.7 → 70.6 % | 60.0 → 63.6 % |
| where letters say little | 0.865 → 0.884 | 13.4 → 23.8 % | 1.9 → 10.3 % |

Believed by 0.8 to 0.9 82 of a hundred are right, by 0.9 to 0.95 91, by 0.95 to 0.98 96, from there on 99.

22 tables of the reader have 42,075 pairs (a pair of words may stand in several rows). Of 39 in a hundred the origins are known, and of these 96.6 % are right: 98.2 of those that
the app calls sure, 90.1 of the others, 94.2 in rows of three to five roots and 96.9 in those of twenty and more. That flatters, as it does [elsewhere](../blind). So 242 of the
others were drawn, seven sure ones and four others of each table, and read without seeing which is which. With them 93.4 % of all different pairs are right (91.8 to
94.9), 97.6 % of the sure ones (95.9 to 99.0) and 79.9 % of the others (76.1 to 83.9). Most of the wrong ones are words of one meaning that begin alike: *burst ~ burzyć, abrasive ~
obraźliwy, beater ~ batteur*.

## What did not help

- More than one round of teaching the letters: the order is the same to the fourth digit after the second and the third one.
- How well known the two words are. It brings a little, and only because the lists of origins know more of well-known words.
- That two words are each other's commonest answer, as a condition for a row: β ~ b would be missing in Greek and English, for b mostly answers to μπ.
