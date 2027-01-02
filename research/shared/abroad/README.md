# Words of one origin in other languages

house: Haus, huis, hus. What “Cognates in other languages” shows, learned from pairs of words that dictionaries translate by one another and
judged by the lists of [`../origins`](../origins). How the app uses it is in [`abroad.rs`](../../../crates/core/src/engine/related/shared/abroad.rs).

```sh
# Everything on the reader's own dictionaries: some minutes for the pairs, less than one for the table.
./round.sh <name> build pairs teach app
./round.sh <name> build ask judge
```

By hand, with the lists of `../origins/origins <folder> <languages> abroad` in `<folder>/abroad`:

```sh
c++ -O3 -std=c++20 -pthread letters.cpp -o letters && c++ -O3 -std=c++20 -pthread judge.cpp -o judge
cargo run --release -p dict-core --example shared -- translations <dictionaries> <cache> pairs.tsv
./letters pairs.tsv <out>                                          # <out>/letters.txt for people, <out>/letters.bin for the app
./judge letters <folder>/abroad pairs.tsv <out>/letters.bin        # how many relatives the letters find
cargo run --release -p dict-core --example shared -- abroad <dictionaries> <cache> words.tsv shown.tsv
./judge answers <folder>/abroad shown.tsv 60                       # how right the app is, and the strangers it is surest of
```

## The table of letters

Words that are translated by one another either come from one word or do not, and nobody has to say which: `letters.cpp` tells both apart in turns,
as [Sajjad, Fraser and Schmid (2012)](https://aclanthology.org/P12-1049/) did for names in two scripts. In the first case letters stand side by side that go together (t and z,
т and t, ρ and r), some are lost and the endings differ, which is the model of [Mackay and Kondrak (2005)](https://aclanthology.org/W05-0606/). In the second each word has its letters by
itself. What comes out is one number for each two letters: how many times oftener than by chance they stand beside each other in words of one origin.

One table does for all languages and scripts. It is as good as one for each two languages, and does for those that nobody has a dictionary of.
18 KB in the app.

On free dictionaries: how many of the related translations are found where so many of a hundred are right. “Near” relatives have one near ancestor,
as house and Haus or телефон and téléphone, the others only an old root, as ten and десять.

| 1.16 million judged pairs, 127 pairs of languages | 99 % | 98 % | 97 % | 95 % | 90 % |
|---|---|---|---|---|---|
| near relatives | 59.6 | 74.5 | 80.5 | 86.1 | 91.6 |
| the same, the mean of all pairs of languages | 60.1 | 71.3 | 77.3 | 82.7 | 89.6 |
| words that share only an old root | 9.3 | 13.7 | 17.3 | 23.2 | 34.2 |

At 97 % between English and French 89, Spanish and Italian 95, Greek and English 88, Russian and English 84, Polish and Russian 74, German and English 56.
Learned from the pairs that `shared translations` finds in 287 dictionaries (1.8 million) the table is as good as from every line of them (4.4 million).

## What the app makes of it

A word that dictionaries translate the one by the other is shown if the letters alone are sure enough. An article of the word's own language may
also name words of others with the name of the language in front: “akin to Dutch *dier*, German *Tier*”. There the letters hardly have to say anything,
because the book does. Whether an article tells of origins or only translates into many languages is told by how much the words that it names are
alike. Forms of one word (huis, huizen) are shown once, written as the dictionaries of that language write them, and what these know only as a form
gives way to its word: таблица, though the page of table has таблице.

2,128 words of 29 languages, 287 free dictionaries: 12,033 relatives, 96.2 % of the 5,448 that the lists know are right (98.4 % where a book names the word
and another translates it, 96.1 and 95.7 % where only one of the two is so). A third or more of the “strangers” are relatives whose origin the lists do
not follow far enough (хмурый and chmura, tripod and trípode).

What none of the dictionaries of a language has is no word of it only if they are many:

| headwords of a language in all its dictionaries | relatives that none of them has | known to the lists | right of these |
|---|---|---|---|
| up to 50,000 (Bulgarian, Turkish, Czech, Portuguese …) | 1,311 | 18 % | 94.6 % |
| 50,000 to 500,000 (Latin, Italian, Finnish, Swedish, Polish …) | 419 | 35 % | 92.4 % |
| more (English, Spanish, Russian, French, German) | 671 | 0.3 % | |
| those that one of its dictionaries has | 9,469 | 54 % | 96.1 % |

So a word has to be in a dictionary where they have half a million headwords together, and elsewhere it only must not be one of the language that was
asked for. Before that rule 9,473 relatives were found, as many of a hundred right.

## What did not help

- **A table of its own for each two languages** beside the common one: 0.8 points more of the near relatives at 97 %, nothing for old roots. But it
  finds by itself what is in the textbooks: German t for Swedish d and z for t (Tag and dag, zehn and tio), German t for Dutch d and f for v, Spanish d for
  Italian t (vida and vita), Polish c for Russian т, y for ы and h for г. This could be told as a reason.
- **What the other translations of a word look like**: if ten languages have a word like it, an eleventh is hardly surer. Trees with nine such
  numbers found as many relatives as the letters alone.
- **A table taught out of a reader's 1,353 dictionaries** (5.5 million pairs) instead of the 287 free ones: at 99, 98, 97, 95 and 90 % right it finds 17.8, 37.9,
  47.7, 60.3 and 75.1 % of the near relatives, the one in the app 29.1, 48.0, 57.7, 68.9 and 80.1 %. Why was not looked into.
- **How long the words are** as a part of the model: 12 points fewer of the near relatives at 97 %.
- **Names of languages farther from the word**: what follows “German” directly is a German word in 94 to 100 of a hundred cases, what stands two to five
  words behind it in 45 to 80. So only a name directly before a word counts, or a list of names: “Swedish and Danish hus”.
