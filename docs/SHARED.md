# One web of related words for all dictionaries

This is about an experiment on the branch `claude/project-thread-edcffq`. Nothing of it is in the app. The code: [the web of a language](../crates/core/src/related/shared.rs), [out of which files it is made](../crates/core/src/engine/related/shared.rs), [files that keep the texts](../crates/core/src/related/says.rs), [the program for trials](../crates/core/examples/shared.rs), [its scripts](../research/shared).

## Why

In 0.8.2 each dictionary finds the family of a word by itself, and the lists are joined when they are shown. “fliegen” does not find “Flug” that way, since no single dictionary has enough to say for it. The web turns this around: what all dictionaries know is gathered first, and only then it is decided which words belong together.

## What it is made of

For one language, out of the files that each dictionary has already (`.words`, `.kin`, `.ties`) or out of the new ones (`.says`). No article is read.

1. **One list of words.** Headwords of all dictionaries of the language, folded. If there are more than four million, those that only one dictionary has are left out, then those of two, and so on.
2. **Facts.** A fact is a word and a text that goes with it: a translation, or a word that the article names. Dictionaries that lead *to* the language are turned around: there the word is the translation, and the headword is the text.
3. **Copies** (`weigh`). Of the facts of each dictionary a sixteenth is kept as a sketch. If a share *s* of a sketch is in that of a larger dictionary that leads to the same language, the dictionary counts for `1 − (s − 0.55) / 0.3`, at least 0.05 and at most 1. Those below 0.3 are not asked at all.
4. **Links.** Two words that have a rare text in common in one dictionary (`ln(words / words with that text) ≥ 4.5`).
5. **What takes turns** (`Turns`). Each linked pair with a common beginning shows two remainders of at most eight letters: `ießen` and `uss`. For each such pair of remainders all words are looked through: how many pairs differ like that and are in one dictionary, and how many of these are linked. The same for usual beginnings before one root. German has some 22,000 such rules, all learned.
6. **Letters** (`Letters`). From linked pairs a table is learned of how much oftener two letters stand side by side than by chance, in turns with laying the words side by side (EM), as the tables of amino acids are learned from related proteins. Words are laid side by side from the beginnings of their roots. What random pairs reach gives the *surprise* of a score.
7. **The mirror** (`Akin`). Words of other languages that are already known to be akin (`fly` and `flight`) are looked up in the dictionaries between the two languages: `fliegen` has the one and `Flug` has the other. Words inside of translations of several words count too. At first the relatives of the other language are guessed from 5 and 6 alone; once its web is there, they come from the web.
8. **The first look.** For each word its candidates: neighbours in the list, words that it begins or ends with, the same root behind another beginning, whatever takes turns with a part of it, and words with a common text or a mirror text whose letters are not too far apart. 44 numbers are known of each pair, and boosted trees (150 of them, 77 KB) turn them into a belief. Up to 80 relatives of each word are kept, those with a belief of 0.2 and more.
9. **The second look** (`further`). Up to 16 relatives are asked for theirs. Seven numbers: the first belief, the best way through a third word, the next best, the sum of all ways, how many there are, whether the third word is inside of both, and how many letters of the third word both have in the same place. The last one keeps `Haus` and `Tür` apart, which are both in `Haustür`: biologists do the same when they join two proteins through a third one. Another 80 small trees.
10. **The order.** 200 trees with nine numbers (beliefs, in how many dictionaries the word is, how long it is) learned from which words the editors of Wiktionary name, times the belief to the power of four: a stranger among the first words does more harm than a relative further down. Then relatives are of four kinds: the word is in them (`abfliegen`), its beginning is (`flieger`), they are in the word, or they have another form of the root (`Flug`). Each further one of a kind counts for 0.85 of what it would, so that dozens of verbs with a beginning do not keep `Flug` from the front of the list. For 75 % of the words one with another form of the root is among the first 12 (74 % with the trees alone, 70 % with the power alone), and 1.2 of these 12 are strangers instead of 1.7.

Nothing in it is about any language. The trees have been taught on German, French, Polish, Finnish, English, Spanish and Dutch, and are used for all languages.

## The file

`<language>.web` (`related/web.rs`) keeps what the first look has found, not the finished lists. The second look needs no more than the rows of sixteen relatives, so it is taken when a word is asked for. Done beforehand for all words it took 4.5 GB for English and gave a file of 308 MB.

- the scores of the letters;
- all words in blocks of 32 without what they share with the one before; beside each word how many dictionaries have it and which part of the sources tell something of it;
- the rows in packed blocks of 32 words: the relatives by their numbers in the list, a step of belief for each (64 of them, even in the logarithm of the odds), and which piece of the word it has too.

A question reads the row of the word, those of its sixteen nearest relatives, and the texts of the words it finds (`Web::near`).

## When dictionaries come and go

- **Switched off, deleted, or in another group:** a word is shown only if one of the dictionaries that are asked has it. So nothing has to be made anew, the list only gets shorter. The app checks this with the word lists it has open anyway.
- **Added:** a dictionary from X to Y touches the webs of X and Y. They are made in the background after its own preparation. Until then the old webs answer, and words that only the new dictionary has get the list of 0.8.2.
- **Several at once:** the webs are made once, after the last one.
- **No web yet:** the app answers as 0.8.2 does.
- **Better over time:** when the web of a language is made, those of the other languages are its mirror. So each new web is a little better than the one before, without any work of its own.

## How it was measured

- **Dictionaries:** 287 free ones of 43 languages (FreeDict, Wiktionaries of reader.dict, WordNet, GCIDE, DPD and others), all prepared by the app itself. A small collection of 69 of them (`small.tsv`) stands for a reader with two to six dictionaries a language.
- **Words:** 8,099 of 16 languages: hard families that linguists list, common words, rare words.
- **Who is right:** the families of [Universal Derivations 1.1](https://ufal.mff.cuni.cz/universal-derivations) (DErivBase, CatVar, Démonette, DeriNet and others), etymologies and derived terms of the English Wiktionary, and 645 families of hard cases written down by hand (“ziehen: Zug Bezug …”). They say of some pairs that they are right, but are not complete. So what they do not have was judged by eye: 3,856 pairs, picked at random by belief, with weights that make up for how they were picked.
- **Apart:** the numbers for a language always come from trees that have not seen it. Russian, Italian, Swedish, Greek and Portuguese were not looked at before everything was fixed.
- **Lists:** how many of the words that the editors of the English Wiktionary name as derived or related stand among the first 10, 20, 40 and 80, and nDCG of the first 20. Then the lists of 0.8.2 and of the web mixed, shuffled and judged by eye without knowing whose they are.

## How to repeat it

All scripts are in [`research/shared`](../research/shared). `anew.sh` prepares the dictionaries, `sheets.sh` runs the program for all languages and for smaller collections and packs the numbers of each pair. `linguists.py` turns the English Wiktionary and Universal Derivations into families, `eye` has the pairs judged by eye, `hard` the hard families. `teach.py first`, `second` and `order` teach the three sets of trees, each out of what the program writes with the ones before. Teaching takes some five minutes on four cores. `harm.sh` and `cost.sh` are the trials with copies, with a dictionary out of step, and for time and memory. No list of linguists goes into the app, only the trees.

## What did not help

- Vectors of meaning made out of common translations (+.001).
- An E-value as in searches for proteins: the trees do it better out of the same numbers.
- How common the words are, and how they begin: they help inside of a language and mislead in the next one (.928 → .935 without them).
- How many of the words with the same piece of letters are relatives already (“purity of a root”): of the words it adds editors name 0 to 1.5 %.
- One cut for each word. “antykorupcyjny” is “anty” and “korupcyjny”, so it should not be akin to “antyk”. Relatives that share a piece which crosses the common one were counted against a pair: right pairs have them as often as wrong ones (.868 → .869).
- Trust in third words. Most of the errors that are left are pairs that only a third word brings together, often one like “entre” or “super”. How much of the family of the third word is known to the first one was counted, and the ways weighed by it. The mean precision did not change (.865 → .868), and of 280 pairs judged by eye where the two versions disagree both were right equally seldom.
- Analogies inside of a family: `lage` and `ablage`, since `legen` has `ablegen`. The words that have a partner like that are nearly all known already, and accidental pairs have partners too, by their endings (.430 → .436 of the editors' words among the first 20, for thousands of look-ups in the list of words).
- How many of the relatives of a word should know another one if it were akin (.878 → .877).
- 32 relatives to ask instead of 16, more neighbours, other thresholds: no difference.

## What else the web is good for

- **Senses.** Relatives share different translations with the word: “Strauß” with those of “ostrich” or those of “bouquet”. With a large bilingual dictionary about 40 % of the relatives get a sense.
- **Why is this word here:** the common translations and the words of other languages are known for each pair.
- **Language of a dictionary:** its words tell it. Right for 263 of 267 dictionaries; the app does not know the language of 34 of the 287.
- **Copies:** which dictionaries are editions of one another.
- **Search by translation** in all dictionaries at once, and synonyms by common translations, with the files that keep the texts.
