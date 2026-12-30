# One web of related words for all dictionaries

This is about an experiment on the branch `claude/project-thread-edcffq`. Nothing of it is in the app. The code: [the web of a language](../crates/core/src/related/shared.rs), [its file](../crates/core/src/related/web.rs), [what tells forms from words](../crates/core/src/related/forms.rs), [out of which files it is made](../crates/core/src/engine/related/shared.rs), [files that keep the texts](../crates/core/src/related/says.rs), [the program for trials](../crates/core/examples/shared.rs), [its scripts](../research/shared).

## Why

In 0.8.2 each dictionary finds the family of a word by itself, and the lists are joined when they are shown. “fliegen” does not find “Flug” that way, since no single dictionary has enough to say for it. The web turns this around: what all dictionaries know is gathered first, and only then it is decided which words belong together.

## What it is made of

For one language, out of the files that each dictionary has already (`.words`, `.kin`, `.ties`) or out of the new ones (`.says`). No article is read.

0. **Whose words they are** (`tongues.rs`, `parted.rs`). Every tenth dictionary of a reader does not say its language, and many say half of the truth: the file "German-Finnish" of dict.cc has the words of both languages in one list. Taken as German it gave the German web a million Finnish, Hungarian and Russian words, spoiled its usual beginnings, and Finnish got nothing.
   - A word is of one language alone if three times more dictionaries of that have it than of any other, or three times a greater part of them (each language with three empty ones more), and if neither speaks for another. `ban` is a word of Vietnamese and of English, though fifty times more English dictionaries have it.
   - A dictionary may go both ways if a fifth of its headwords stand as translations in its own articles, or if others show that a seventh of its words are of the other language alone and hardly any of a third one. In 248 of 252 free dictionaries of one direction less than 15 % of the headwords do; the other four have words of both languages in their articles.
   - Its words are parted by what others know, by what stands in its article, by the other words of the dictionary (a translation is on the other side), and by letters: which pieces of two and three letters are whose is learned from the words that are told already, six times over. Words that nothing speaks for are left out. On FreeDict dictionaries put together 87 to 99 % of the words came to their side and 0 to 4 % were no word of the language that they were taken for.
   - It stays whole if the sides are no two languages: each must have a seventh of the words, others must not know them in the other language, and letters learned from one half of the words have to put three quarters of the other half on the right side (87 to 100 % with two languages, 0 to 40 % for one side of two Latin dictionaries that go one way). Of some languages others know hardly anything; there the letters alone decide, with 97 %.
   - One that does not say its language gets the one that three times more of its words are of alone than of the next, if that knows three tenths of them, or the one that knows half of them. Encyclopedias stay out: they have names, mostly of several words.
   - Wiktionaries and the like have words of dozens of languages. They speak in the web of each language of whose usual words they have a tenth, or that a tenth of their words are of, with those words that other dictionaries of it have too.

1. **One list of words.** Headwords of all dictionaries of the language, folded. Dictionaries whose lists are nearly the same (four fifths of their words) count as one. If there are more than four million words, those that only one dictionary has are left out, then those of two, and so on. A dictionary that does not say its language gets it from the words that it shares with the others (`tell_languages`): the one that has at least half of its words.
2. **Facts.** A fact is a word and a text that goes with it: a translation, or a word that the article names. Dictionaries that lead *to* the language are turned around: there the word is the translation, and the headword is the text.
3. **Copies** (`weigh`). Of the facts of each dictionary a sixteenth is kept as a sketch. If a share *s* of a sketch is in that of a larger dictionary that leads to the same language, the dictionary counts for `1 − (s − 0.55) / 0.3`, at least 0.05 and at most 1. Those below 0.3 are not asked at all.
4. **Links.** Two words that have a rare text in common in one dictionary (`ln(words / words with that text) ≥ 4.5`).
5. **What takes turns** (`Turns`). Each linked pair with a common beginning shows two remainders of at most eight letters: `ießen` and `uss`. For each such pair of remainders all words are looked through: how many pairs differ like that and are in one dictionary, and how many of these are linked. The same for usual beginnings before one root. German has some 22,000 such rules, all learned. What a usual beginning is, is learned before that, see [below](#beginnings).
6. **Letters** (`Letters`). From linked pairs a table is learned of how much oftener two letters stand side by side than by chance, in turns with laying the words side by side (EM), as the tables of amino acids are learned from related proteins. Words are laid side by side from the beginnings of their roots. What random pairs reach gives the *surprise* of a score.
7. **The mirror** (`Akin`). Words of other languages that are already known to be akin (`fly` and `flight`) are looked up in the dictionaries between the two languages: `fliegen` has the one and `Flug` has the other. Words inside of translations of several words count too. At first the relatives of the other language are guessed from 5 and 6 alone; once its web is there, they come from the web.
8. **The first look.** For each word its candidates: neighbours in the list, words that it begins or ends with, the same root behind another beginning, whatever takes turns with a part of it, and words with a common text or a mirror text whose letters are not too far apart. 51 numbers are known of each pair, and boosted trees (150 of them, 77 KB) turn them into a belief. Up to 300 relatives of each word are kept, those with a belief of 0.2 and more; with 80 the file is a tenth smaller, but words with hundreds of compounds lose a third of what editors name.
9. **The second look** (`further`). Up to 16 relatives are asked for theirs. Thirteen numbers: the first belief, the best way through a third word, the next best, the sum of all ways, how many there are, whether the third word is inside of both, and how many letters of the third word both have in the same place. The last one keeps `Haus` and `Tür` apart, which are both in `Haustür`: biologists do the same when they join two proteins through a third one. Then what the two words show by themselves: whether the longer one begins or ends with the other, how long that is and which part of it both begin with. And why the first look believed in the pair, in two steps of four: how many languages and dictionaries speak for it, and how often words that differ in the same way are linked. Without these it trusted a chain of three compounds as much as `erziehen` at `ziehen`. Another 200 small trees.
10. **The order.** 200 trees with fifteen numbers learned from three questions: which words the editors of Wiktionary name beside a word; with twice the weight, which word it is made of (`decide` at `decision`, `vendre` at `vendeur`), as etymologies and Universal Derivations have it; and which of its relatives are common words, for a reader has more of `beziehen` at `ziehen` than of `Ziehklinge`. The numbers are the beliefs, how long the words are and how they begin, whether an article has the one among the relatives of the other, the two hints of the second look, and how common the word is. The last one is told as the part of the dictionaries that have it, against that of the word asked for, and as its rank among the others of the list, because collections are of all sizes. The word that a word is made of is the first one in 68 % of the lists and among the first three in 86 % (0.8.2: 50 and 70 %). With the third question 50 % instead of 47 % of the common relatives are among the first ten (0.8.2: 32 %), and hard ones like `Zug` at `ziehen` gain as much, since they are common words. The belief of the trees is taken times that of the second look to the power of four: a stranger among the first words does more harm than a relative further down. Then relatives are of four kinds: the word is in them (`abfliegen`), its beginning is (`flieger`), they are in the word, or they have another form of the root (`Flug`). Each further one of a kind counts for 0.85 of what it would, so that dozens of verbs with a beginning do not keep `Flug` from the front of the list. For 75 % of the words one with another form of the root is among the first 12 (74 % with the trees alone, 70 % with the power alone), and 1.2 of these 12 are strangers instead of 1.7.

Nothing in it is about any language. The trees of the two looks have been taught on German, French, Polish, Finnish, English, Spanish and Dutch, those of the order on Czech, Hungarian, Latin and Turkish too, and they are used for all languages. They are in [`trees`](../research/shared/trees): thresholds and values, no words.

## Together with the lists of 0.8.2

The web and 0.8.2 err in different places, so both have a say in the order: a word at place *i* of the web and *j* of 0.8.2 gets 1 / (10 + i) + ½ / (10 + j), and the web's first word stays first (`research/shared/mixed.py`). Words of the same meaning are joined in the same way, those that only 0.8.2 has included.

| editors' words among the first ten, 1,297 dictionaries | 0.8.2 | web alone | both |
| --- | --- | --- | --- |
| English | 0.424 | 0.376 | 0.476 |
| German | 0.455 | 0.454 | 0.486 |
| mean of nine languages | 0.405 | 0.459 | 0.492 |

(In this table 0.8.2 counts as much as the web; with half of it hard families lose less.) It needs the `kin` files of 0.8.2. Without them the first ten hold a point and a half less, in English five to seven.

**What is shown.** The list has the words with a belief of 0.8 and more; where ten words and more are that sure, 0.65 is enough for one among the first ten of the order. Those from 0.5 on, ten at most, stand folded under “possible”, and open if the list has fewer than ten words.

At first the limits were 0.65 for the list and 0.2 for up to 100 possible ones, and a reader saw at once that most of the latter were strangers. So 460 pairs were judged by eye as five languages show them for usual words, without looking at the belief:

| Belief | right |
|---|---|
| 0.2 to 0.3 | 21 % |
| 0.3 to 0.5 | 54 % |
| 0.5 to 0.65 | 56 % |
| 0.65 to 0.8 | 60 % |
| 0.8 to 0.94 | 85 % |

Below 0.8 the belief hardly tells right from wrong any more (AUC 0.55), and neither does any other number of the web. Two things do, and make a word as sure as one with 0.8:

- **A sure relative is in it**, from its beginning or to its end, and the first look believes in these two by 0.9: `Abschluss` has `Schluss`, which belongs to `schließen`. Of these and 240 older pairs 25 below 0.8 were like that, 24 of them right.
- **The dictionaries have it in their own lists** (those of 0.8.2), and the web believes in it by 0.5: 28 of 34 right.

In a new sample with the new limits alone 93 % of the words in the first twenty of the list were right and 65 % of the possible ones (before: 51 %). The price, with the two rules: of the hard families the list holds 0.51 instead of 0.54, and with the possible ones 0.60 instead of 0.68.

## Beginnings

`refuse`, `reject` and `revolt` are no relatives of `repel`, but all begin alike. What is more than its letters shows itself in two ways:

- **Its rests are words.** `ver` leaves a word far oftener than `vel` does. Short rests are words by chance more often than long ones, so each length has its own chance, and what all lengths say is put together as Mantel and Haenszel do it with strata.
- **Its rests keep company.** `con` often leaves no word, but `ceive` and `duct` stand behind `re`, `de` and `in` too. Nothing like that is behind `st` or `ch`. The company are the 150 beginnings that are the surest by the first mark.

| logarithm of the odds | rests are words | rests keep company |
| --- | --- | --- |
| German ver, ent, be, ge | 1.2, 1.5, 0.5, 0.2 | 1.1, 1.5, 0.5, 0.2 |
| German sch, st, tr | −1.1, −1.4, −1.5 | −1.7, −2.1, −2.0 |
| French re, con, en | 2.4, 0.4, 0.9 | 1.2, 0.4, 0.7 |
| Polish po, na, ob | 0.9, 0.7, 0.7 | 0.8, 1.1, 0.7 |

A beginning is usual if both together are 0.4 and more; the 300 with the most words are kept. With the first mark alone `ge` was missing, and `Gesang` stood at place 151 for `singen`.

## Forms

A dictionary that lists all forms fills the family of a verb with a hundred of them. Hunspell files know forms, but not every reader has them, and there should be no rules for languages in the app. The dictionaries themselves show it:

> Whether a dictionary has a *form* depends on the dictionary. Whether it has a *derived word* depends on the word.

The German dictionaries that list all forms have nearly all words in `-st`, and the others none of them. Words in `-ung` are in many dictionaries or in few, as they are common or rare. So for each change of the end (`en` → `st`), with all words that begin like one of the 5,000 most common ones, it is counted in how many dictionaries each such word is. If each dictionary had them by its own part of them and nothing else mattered, these numbers would vary by Σ r(1−r). Forms do vary like that, derived words two to ten times as much:

| | forms | derived words |
| --- | --- | --- |
| German | -t 1.2, -st 1.2, -en → -te 1.3, -s 1.5, -es 1.5 | -ung 6.5, -lich 6.1, -isch 5.0, -in 4.2, -chen 3.3 |
| French | -s 1.0, -ais 1.0, -e → -ons 1.0 | -e → -age 3.1, -tte 3.6, -ment 3.6, -e → -ier 6.4 |
| Polish, Finnish, Dutch (lists without forms) | none | 1.9 to 10, but for one rare rule each |

A rule of forms has less than 1.5, is in at least 80 % of the cases in one dictionary, and goes one way (`fliegen` → `fliegst`, not back). At least three others come with it wherever it is: forms come in tables. The tables show which dictionaries list all forms (they have at least half of them). A rule holds if the other dictionaries, all together, have such words no more than ten times for each hundred of them. A word is a form if a rule leads to it from a word that is at least as common, most of its table is there, and no dictionary without forms has it. So `betäubt`, which a bilingual dictionary lists as an adjective, stays a word.

The rules are learned from all headwords (`forms.rs`). Most forms are not among the words of the web at all, as their entries only lead to others: these get the relatives of the word that the rules lead to. Of those that have an article of their own the file knows whose form they are, and in a list they stand under their word, if it is there. They do not leave the web: a rule may be wrong (`vinzellois` is no form of `vinzel`), and so nothing is lost.

Of 1,335,000 German headwords of the 287 free dictionaries 432,000 are told to be forms, of 1,568,000 French ones 1,197,000, of 2,041,000 Spanish ones 1,868,000. Of the words that editors name as relatives 0.6 %, 1.2 % and 4.1 % are among them, in Spanish mostly verbs in `-arse` and diminutives. In English nothing is a form: its two giant lists have `-like` and `-ness` of any word, but these do not come in tables. The usual way to tell inflection from derivation looks at how words are used in texts ([Haley, Ponti and Goldwater 2024](https://jlm.ipipan.waw.pl/index.php/JLM/article/view/351): right for 89 % of the constructions of 26 languages); this one needs nothing but the lists of words of several dictionaries.

A second mark is found in what the articles do. The entry `sells` often has no more to say than to lead to `sell`. A headword that a dictionary leads to the article of another one stands under that one as well, if it is known to at most 0.35 of the dictionaries that know the other: `resold` is there for the sake of `resell`, while `strength` is a word of its own though some dictionary leads it to `strong`. With that the editors' words in the English lists stand higher (nDCG 0.489 → 0.521), those of other languages as before.

## Words that only marks tell apart

The app finds words without their marks, and so does the web: `fordern` and `fördern` are one word in its list. But they are two, and so are `péché` and `pêche`, `sąd` and `sad`. Which of these are two words, and which relatives go with which of them, is told by the dictionaries (`twins.rs`):

- **Two words or one.** One dictionary that has both gives each an article of its own. If at least two do, and at least 0.35 of those that have the more common one, they are two. `Brüder` stands beside `Bruder` only where all forms are listed, and `élite` and `elite` are never in one dictionary. Of the free German dictionaries 2,346 pairs are two words, of the French ones 687, of the Spanish ones 177.
- **Whose relative.** In each dictionary it is known with which of the two a text stands. *Protection* stands with `Schutz` and not with `Schütz` (*contactor*), *protect* stands with `schützen`, and the mirror knows that these are akin. So `schützen` goes with `Schutz`, though the letters say otherwise. Each dictionary has one vote for each pair.
- **Marks** decide where no dictionary does, and are heard too where a single one does: in the longest piece that the two have in common they have to be the same (`Förderband` goes with `fördern`).

- **One word in two spellings.** `ß` counts as `ss`, so that `Schloß` of an old dictionary finds `Schloss` of a new one. That makes twins of 3,370 pairs in the free German dictionaries. `Schloß` and `Schloss` lead to the same texts by half and more and are one word again (263 pairs), `Maße` and `Masse` do not and stay two.

Both have one row in the file. A small table beside the rows tells for each relative of such a word with which of the two it goes. Who asks for `fordern` without saying how it is written gets both.

## Words of the same meaning

0.8.2 shows words with the same translation in one dictionary. Where most dictionaries of a language lead to English, English decides: `Umzug` gets `Schachzug`, `Schritt` and `Spielzug`, as all are *move*. No other language makes that mistake with them. So the web (`same.rs`) asks in how many *languages* two words are one, and only then how rare the translations are that they share. That is simpler than all else that was tried, and as good or better: than the number of dictionaries, than the cosine of the translations, and than trees that were taught on the synonyms of other languages.

| Synonyms that editors name, nDCG of the first 20 | German | French | Spanish | English |
| --- | --- | --- | --- | --- |
| number of dictionaries | 0.364 | 0.348 | 0.324 | 0.407 |
| trees with ten numbers, taught on the other languages | 0.435 | 0.372 | 0.345 | 0.418 |
| **number of languages** | **0.434** | **0.373** | **0.353** | **0.439** |
| the same out of the files that are there already | 0.432 | 0.367 | 0.353 | 0.438 |

Ten words of each language, chosen by chance, the first ten of 0.8.2 and of the web mixed and judged by eye: right were 27 % and 60 % in German, 40 % and 69 % in French, 39 % and 77 % in Spanish, 70 % and 91 % in English (words that could not be decided are left out, a seventh of all). The idea is that of the semantic mirrors of [Dyvik](https://clara.w.uib.no/files/2011/06/semmirrors.pdf); [van der Plas and Tiedemann](https://aclanthology.org/www.mt-archive.info/Coling-ACL-2006-vanderPlas.pdf) found the same with translated texts, where the translations into several languages gave better synonyms than the neighbours of a word did (F-score 10.0 against 3.9).

The thesauri of LibreOffice were not used for any choice of these. Of the synonyms that they have, the first five of 0.8.2 and of the web hold: German 0.217 and 0.428, French 0.265 and 0.473, Spanish 0.154 and 0.382, Polish 0.226 and 0.261, Czech 0.033 and 0.279, Hungarian 0.281 and 0.365. How likely a word is to be a synonym grows with the languages: in French from 9 % with one to 33, 44, 60, 66 and 74 % with six and more, in German from 1 to 33 %. (Both words have translations into eight languages or more there, and thesauri are never complete.) So what only one language says, though more could, may be shown apart, as unsure.

**Synonyms that articles name.** Each dictionary that calls two words synonyms counts as two languages more. That was the best of the ways tried: of the thesauri's synonyms among the first five, German 0.436 → 0.489, French 0.484 → 0.505, Spanish 0.392 → 0.417; to put the named ones before all others, as 0.8.2 does with its groups, gives 0.334 in German. What dictionaries call opposites is left out: of 333 such pairs that had come in, 20 were synonyms after all.

**Meanings.** `Zug` is *train* with `Eisenbahn`, a draught with `Durchzug`, a move with `Schachzug`: words that share different translations with the word asked for belong to different meanings of it. Two words are as much alike as the weights of the texts that both share with it (the lesser one of each) are of all that the one with fewer shares; groups are joined as long as their words are alike by 0.12 on average (average linkage). No article has to number its senses for that. Against the meanings that people have parted in the thesauri (B-cubed F; words with four synonyms or more in two meanings or more):

| | German | English | Spanish | Polish | Hungarian |
| --- | --- | --- | --- | --- | --- |
| all in one group | 0.701 | 0.586 | 0.770 | 0.647 | 0.733 |
| by the translation that most of them share, as the headings of 0.8.2 | 0.727 | 0.777 | 0.787 | 0.822 | 0.720 |
| **by all that they share** | **0.809** | **0.811** | **0.833** | **0.817** | **0.791** |

So `Zug` gets: Eisenbahn, Bahn / Schluck / Umzug, Prozession / Strich / Reihe, Kette / Zugluft, Durchzug / Spielzug, Schachzug / Gesichtszug, Merkmal / Charakterzug, Eigenschaft / Trupp, Schar, Horde. The translations that a group shares would be its heading, in the language that the reader knows.

A collection whose dictionaries all lead to one language gains nothing by the languages, only by the meanings.

## The file

`<language>.web` (`related/web.rs`) keeps what the first look has found, not the finished lists. The second look needs no more than the rows of sixteen relatives, so it is taken when a word is asked for. Done beforehand for all words it took 4.5 GB for English and gave a file of 308 MB.

- the scores of the letters;
- the rules of forms, to find the word of a form that has no article;
- all words in blocks of 32 without what they share with the one before; beside each word how many dictionaries have it, which part of the sources tell something of it, and whose form it is;
- the rows in packed blocks of 32 words: the relatives by their numbers in the list, a step of belief for each (64 of them, even in the logarithm of the odds), which piece of the word it has too, and why it is there (four bits);
- up to 40 words of the same meaning for each, with the number of languages that say so, whether a dictionary calls them synonyms, and the number of the meaning.

A question reads the row of the word, those of its sixteen nearest relatives, and the texts of the words it finds (`Web::near`).

## When dictionaries come and go

- **Switched off, deleted, or in another group:** a word is shown only if one of the dictionaries that are asked has it. So nothing has to be made anew, the list only gets shorter. The app checks this with the word lists it has open anyway.
- **Added:** a dictionary from X to Y touches the webs of X and Y. They are made in the background after its own preparation. Until then the old webs answer, and words that only the new dictionary has get the list of 0.8.2.
- **Several at once:** the webs are made once, after the last one.
- **No web yet:** the app answers as 0.8.2 does.
- **Better over time:** when the web of a language is made, those of the other languages are its mirror. So each new web is a little better than the one before, without any work of its own.

## In the app

Behind a switch that is off, on the Dictionaries screen and in Settings → Side panel. Only the list of all dictionaries together takes from it. The list of one dictionary and the popup are as before.

- **Steps** (`engine/related/shared/steps.rs`, method `weave`). First the languages of all dictionaries are told, then each language gives what others can learn from it, then one web after another is made: its files are gathered, its words looked through some 60,000 at a time (20,000 where memory is short), its file written. The queue can stop between any of these. If the app is closed, only the language being made is lost, and what others can learn is gathered again.
- **What is up to date.** `webs.json` keeps for each web which dictionaries it was made of. Only a dictionary that a web does not have makes it anew. Turning one off or deleting it needs no work, and neither does turning it on again.
- **Queue** (`prepare.svelte.ts`). A third kind of work, when no dictionary waits for its own files any more. Ten dictionaries added at once need one round.
- **Answer** (`engine/related/shared/answer.rs`). The webs of the languages of the dictionaries that have the word are asked, up to three. Only words with an article in one of these dictionaries are shown, written as most of them write them. The order is the one of [above](#together-with-the-lists-of-082). `family` has the sure ones, `near` a part for each meaning, named by the translation that its words share in one dictionary. The others are "possible": below the sure ones if there are fewer than ten of these, else in a group of their own. What the web cannot judge (phrases, words of a dictionary that it lacks) stays. If no web knows the word the list is that of 0.8.2.
- **Trees.** `related/trees/*.z` are `research/shared/trees` packed, 49 KB.
- **Memory.** 280 dictionaries of 43 languages took up to 1.3 GB and three minutes on a busy Mac with four threads, 10 dictionaries less than 200 MB in the whole app on an emulator. With less than 400 MB free nothing is begun, and what was begun is given up until the next time. A piece of work with which the app went away five times in a row is left out until a dictionary is added or the switch is turned off and on.
- **Not done yet:** webs of languages without any dictionary left are not deleted, phrases, "why is this word here", the popup. Never measured on a phone.

## How it was measured

- **Dictionaries:** 287 free ones of 43 languages (FreeDict, Wiktionaries of reader.dict, WordNet, GCIDE, DPD and others), all prepared by the app itself. A small collection of 69 of them (`small.tsv`) stands for a reader with two to six dictionaries a language.
- **Words:** 8,099 of 16 languages: hard families that linguists list, common words, rare words.
- **Who is right:** the families of [Universal Derivations 1.1](https://ufal.mff.cuni.cz/universal-derivations) (DErivBase, CatVar, Démonette, DeriNet and others), etymologies and derived terms of the English Wiktionary, and 645 families of hard cases written down by hand (“ziehen: Zug Bezug …”). They say of some pairs that they are right, but are not complete. So what they do not have was judged by eye: some 6,050 pairs, picked at random by belief, by kind and from the front of the lists, with weights that make up for how they were picked.
- **Apart:** the numbers for a language come from trees that have not seen it. Russian, Italian, Swedish, Greek and Portuguese were not looked at before everything was fixed.
- **As in the app:** there the trees will know the languages that somebody has lists for, but not every word. So the words were also put into two halves, never two of a family into different ones (`linguists.py halves`), and each half was asked for with trees that only the other half has taught (`known.sh`). Whether two words are akin the trees tell as well without knowing the language (mean precision 0.789 and 0.793). The order gains, since editors name other words in each language: of what they name the first ten hold in English 0.61 instead of 0.44, in Spanish 0.61 instead of 0.57, in French 0.60 instead of 0.59, in German as before.
- **Lists:** how many of the words that the editors of the English Wiktionary name as derived or related stand among the first 10, 20, 40 and 80, and nDCG of the first 20. Then the lists of 0.8.2 and of the web mixed, shuffled and judged by eye without knowing whose they are.

## Results

Out of the files that readers have already, with the order of both. The first five languages were looked at once, when everything was fixed.

| first ten, editors' words | 0.8.2 | web |
| --- | --- | --- |
| Russian | 0.42 | 0.53 |
| Greek | 0.38 | 0.48 |
| Swedish | 0.32 | 0.42 |
| Italian | 0.30 | 0.38 |
| Portuguese (four dictionaries) | 0.28 | 0.28 |
| *mean of these* | *0.34* | *0.42* |
| French | 0.52 | 0.55 |
| Spanish | 0.39 | 0.54 |
| English | 0.45 | 0.54 |
| German | 0.43 | 0.51 |
| Dutch | 0.35 | 0.46 |
| Polish | 0.31 | 0.45 |
| Hungarian | 0.29 | 0.39 |
| Latin | 0.14 | 0.30 |
| Czech | 0.19 | 0.24 |
| Finnish | 0.19 | 0.22 |
| Turkish | 0.03 | 0.06 |

The list is taken as a reader sees it, first the sure words and then the possible ones. The sure ones alone hold 0.37 in the five languages (Russian 0.52, Swedish 0.41, Greek 0.44, Italian 0.30, Portuguese 0.20): where dictionaries are few, the web finds words that it is not sure of.

In the five languages the word that a word is made of comes first in 67 % instead of 45 % of the lists, and the first twenty hold 58 % instead of 33 % of the hard families. With the new files (`says`) the mean is 0.44, not enough to ask readers to prepare everything again. Synonyms of the thesauri among the first five, mean of eleven languages: 0.29 and 0.39.

By eye, without knowing whose list it is, nine words in each of the five: right words among the first ten 4.0 and 5.7, strangers 0.7 and 0.5.

Seven large dictionaries put in five times: 99.7 % of the first ten stay the same (86 % if each copy had a vote). Copies of them with each article moved by one word: 92 % stay, and as many are right.

**Where it is weak.** Out of 1,297 dictionaries `Zug` is not at `ziehen` at all, nor `Gesang` at `singen`, though out of 287 free ones `Zug` is the tenth and `Gesang` among what is possible. `Flug` at `fliegen` is the sixth out of the free ones, and only possible (0.32) out of all. `Schluss`, `Sprung`, `Bruch` and `Sprache` stay among the first five. English out of 1,297 dictionaries is behind 0.8.2 (0.376 and 0.424) until both orders are joined.

## How to repeat it

All scripts are in [`research/shared`](../research/shared). `anew.sh` prepares the dictionaries. `linguists.py` turns the English Wiktionary and Universal Derivations into families; those out of Wiktionary alone are in [`lists`](../research/shared/lists), and teach as well as all together. `eye` has the pairs judged by eye, `hard` the hard families.

`teach.cpp` teaches the three sets of trees, each out of what the program writes with the ones before, and needs nothing but a compiler: `teach first`, `teach second`, `teach order`. It is right as often as LightGBM and scikit-learn with the same numbers, and faster (16 instead of 40 seconds for the second step). `round.sh` does all of it in an hour on a Mac with ten cores: the sheets of all dictionaries and of smaller collections, the three steps, the lists, and the measures (`measure.py`).

`harm.sh` and `cost.sh` are the trials with copies, with a dictionary out of step, and for time and memory, `why.sh` looks for what sets two collections apart, `orders.py` compares other orders of the same lists. `night.sh` does everything in one go. With `--why` the program also writes for the first relatives and synonyms of each word what other languages say for them. No list of linguists goes into the app, only the trees.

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
- What the first look had said of pairs it had refused (.855 → .844 to .852), and in the second look more than the four bits of why a pair is there: the strength of its rule, how many words share the ending behind other beginnings, eight steps instead of four, or two small sets of trees for the languages and for the letters alone (of 44 right words at 15 % strangers one more or less).
- How common a word is by the size of the dictionaries that have it, small ones first: the order of words by their use in texts (wordfreq) is met no better than by the number of dictionaries (rank correlation .54), and hardly better (.56) with the number of articles that translate by it.
- Fewer voices where many dictionaries have a pair. The more there are, the oftener strangers have a common translation somewhere: `ziehen` and `zeichnen` are both *draw*. So a pair was judged by what a dozen dictionaries would have said of it, as ecologists compare how many species live in places that were not searched equally long (rarefaction, [Gotelli and Colwell 2001](https://www.uvm.edu/%7Engotelli/manuscriptpdfs/EcologyLetters4p379.pdf)). Out of 1,297 dictionaries the first ten held 0.452 of what editors name, without it 0.454, and the first forty 0.630 and 0.658 of the hard families; out of the free ones 0.474 and 0.475, 0.687 and 0.698.
- An order that does not know how many dictionaries there are: as good on other collections, and not better.
- The order with more numbers of the first look (.467 → .475), and which article names a relative, and how many do: that one of them does is all that counts.

- At most so many dictionaries for a language, those of the greatest worth (weight times facts, each further one of the same other language counting for less; knob `sources`). Out of 1,297 dictionaries, six languages, without a limit and with 150, 80 and 40: first ten 0.503, 0.502, 0.501, 0.501; hard families among the first forty 0.648, 0.647, 0.650, 0.635. With 40 `Zug` comes to place 19 at `ziehen`, `Gesang` does not come at all. Times could not be compared, the Mac was busy.
- Trees taught on two halves, both asked: not better than one set.

## Phrases

Readers ask for `put up with` at `tolerate`. The web takes single headwords only, so there are none in it. With phrases as headwords and texts, by the same count of languages (Python, free dictionaries, not in the program, not measured in time or room): `tolerate` → `put up with` (14 languages), `postpone` → `put off` (15), `cancel` → `call off` (5), `investigate` → `look into` (5), `sterben` → `ums Leben kommen` (3). With three languages or more 9,587 English words have at least one. Of 71 such pairs of words picked at random some 7 were wrong and 11 only another spelling (`sickbay`, `sick bay`). They would stand in a group of their own.

## What else the web is good for

- **Senses.** Relatives share different translations with the word: “Strauß” with those of “ostrich” or those of “bouquet”. With a large bilingual dictionary about 40 % of the relatives get a sense.
- **Why is this word here:** `Flug` stands at `fliegen` because English has *fly* and *flight* for them, French *voler* and *vol*, Polish *latać* and *lot*. The files that are there already hold only numbers for these texts, but the words of the other languages are in their webs, and where two of them are akin there both can be named (`engine/related/shared/why.rs`).
- **Language of a dictionary:** its words tell it. Right for 263 of 267 dictionaries; the app does not know the language of 34 of the 287. And it tells when one dictionary has two (see 0).
- **Copies:** which dictionaries are editions of one another.
- **Search by translation** in all dictionaries at once, and synonyms by common translations, with the files that keep the texts.
