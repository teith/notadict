# What other languages say of two words that look alike

Spanish *hombre* (a man) and *hombro* (a shoulder) differ in one letter, and no rule of Spanish keeps them apart. Whoever compares languages asks
what became of both elsewhere: French has *homme* beside the one and *humérus* beside the other, Portuguese *homem* and *ombro*, and nobody would
take these for one root. If two words are akin their relatives in the next language are akin as well. If they only look alike the accident hardly
ever happens twice.

The app does this once all webs are there: [`elsewhere.rs`](../../../crates/core/src/related/elsewhere.rs) is the method,
[`shared/elsewhere.rs`](../../../crates/core/src/engine/related/shared/elsewhere.rs) gets the translations out of the dictionaries.

```sh
# Everything on the reader's own dictionaries, some twenty minutes. The webs have to be there.
./round.sh <name> build words sheet teach webs lists
./round.sh <name> app
```

1. **Words of one origin in other languages.** A translation whose letters go together, by the [table](../abroad) that the app has for that. Two
   words that dictionaries only translate by the same words of a third language are found too: they need better letters, and less so the more
   translations they share. The three best of each language are kept for each word.
2. **Families.** A word stands there with up to six of its surest relatives, those that are not relatives of the other word as well.
3. **Only the part in question.** *Flächenstaat* and *Staat* have *staat* in common, and that is what is asked about. But the relatives of
   *Flächenstaat* elsewhere go with its beginning: *flat*, *vlak*. These say that it is no relative of *Staat*, and they are wrong. So where two words
   have a stretch of at least three letters in common that is half of the shorter one, only those relatives speak that go with at least half of this stretch.
4. **The question.** For each other language: how likely are the best two of these relatives akin, one of either side, as the web of that language
   has it? A relative that the letters are not sure of has less of a say.
5. **The answer.** 21 numbers, two of them what dictionaries state of the two words themselves, and trees that add something to the belief that the web has already or take something from it. They have never seen
   the language that they judge nor a near one (`teach.cpp`), and they can only go one way: more languages in which the two families
   meet never make a pair less likely.

## Texts that one article alone has

The files that the app makes of each dictionary leave out what a single article says: that joins no two words of one language. Here it is just
what is needed. *absorber* is *абсорбер* in one article of one book, and that is all that is said of it. A third of all pairs was missing for that
reason. New dictionaries keep these words in a small file beside the others (`.lone`). Of those that were prepared before, the app reads the ones
that have something to tell once more in the background: a sixteenth of the words is looked up, and a dictionary is read if words that no other one
has translated are a fiftieth of its articles. Out of 287 free ones that were 189, read in two and a half minutes on four cores, 17 MB in all.

## What words come from

*œil* and *oculaire* share two letters, and nothing translates them alike. But dictionaries say that the one comes from *oculus* and the other from *ocularis*,
and the web of Latin has these two in one family. So what a word comes from is one more relative in another language, found by what is stated and not by
letters, and two words that come from akin ones are laid beside each other even if nothing else has brought them together. The file of a web keeps up to
16 such names for each word until the other languages have been asked; each name is looked up in the webs of all of them.

Most names in an article are no sources. How sure it is that a name is one, in the logarithm of the odds (`comes` and `come` in `related/elsewhere.rs`):

| | it begins with | the place | the letters | the length of the word | its own dictionaries that have the name | the other language's |
|---|---|---|---|---|---|---|
| no dictionary of the language has the name | 3.3 | 0.19 | 0.20 | −1.6 | | |
| some have it | 0.7 | 0.17 | 0.13 | −1.5 | −0.85 | +0.57 |

The place counts as the logarithm of its odds, the letters by the [table for cognates](../abroad), the rest as logarithms of the number of letters and of the part of the
dictionaries. All but the first column is measured against the English Wiktionary (`sources.py`; without what is rounded there the two other languages teach the third one the same).
The first numbers are higher than what comes out there, by 1.0 and 2.2: Wiktionary lacks many a true source. They were chosen by reading, and by how often two
words are akin that only akin sources have laid beside each other. With 2.8 and 0.2 that was about as often as the numbers promised, and more often where these were low (free
dictionaries, the sources of one of the two being less likely than that, 9,000 pairs of known origin in French, 4,700 in Spanish, 36,000 in English). So names count from 0.15 on, and
sources as akin from 0.2 on. With 3.3 and 0.7 a quarter of the strangers from a belief of 0.5 on are gone, with 2.8 and 0.2 it was 22 of a hundred, and without sources 20:

| as likely as the sources are and as they are akin | 0.15 to 0.25 | to 0.35 | to 0.45 | to 0.55 | to 0.65 | to 0.75 | more |
|---|---|---|---|---|---|---|---|
| akin, French | 0.36 | 0.35 | 0.42 | 0.39 | 0.47 | 0.61 | 0.75 |
| Spanish | 0.36 | 0.41 | 0.42 | 0.39 | 0.56 | 0.56 | 0.82 |
| English | 0.49 | 0.58 | 0.61 | 0.61 | 0.64 | 0.69 | 0.87 |

What makes no difference: in which kind of place the name stands, how many books have it, and which language it is a word of.

## How much it helps

On 287 free dictionaries, every language judged by trees that saw neither it nor a near one, and in lists as a reader has them (what `near` tells of
a word). 400 words that are in use of each of 18 languages were asked for, and the [origins](../origins) know something of 4,832 of these lists. Strangers are
counted when the lists have as many right words as before:

| with a belief of | 0.95 | 0.9 | 0.8 | 0.65 | 0.5 |
|---|---|---|---|---|---|
| right before → now, % | 97.7 → 98.0 | 96.0 → 96.7 | 93.8 → 94.8 | 90.7 → 92.4 | 87.6 → 89.7 |
| right words for each asked | 12.9 → 13.6 | 15.5 → 16.0 | 17.7 → 18.1 | 19.4 → 19.7 | 20.5 → 20.8 |
| strangers at as many right ones | −23 % | −25 % | −23 % | −25 % | −26 % |
| the same where half of the words are rare ones | −9 | −17 | −24 | −22 | −22 |
| each language alike | −18 | −27 | −25 | −24 | −18 |
| German | −45 | −30 | −25 | −32 | −44 |
| English | −26 | −30 | −27 | −30 | −32 |
| Spanish | −20 | −36 | −35 | −30 | −15 |
| French | −21 | −27 | −19 | −22 | −23 |
| Italian | −55 | −35 | −17 | −36 | −34 |
| Portuguese | −43 | −56 | −68 | −50 | −46 |
| Polish | −18 | −24 | −30 | −16 | −16 |
| Russian | +4 | −14 | −22 | −13 | −18 |
| Dutch | −16 | −14 | −16 | −24 | −15 |
| Swedish | −21 | −26 | −5 | −13 | −8 |
| Finnish | +14 | −53 | −14 | −12 | −5 |
| Latin | +11 | −18 | −16 | −20 | +5 |
| Greek | +22 | +31 | +6 | +15 | +16 |

Greek gains nothing. Why was not looked into.

On the 1,353 dictionaries of one reader the webs are better to begin with, and what the look adds is less, but goes the same way. 400 words of each language, 10,279
lists of 48 languages:

| with a belief of | 0.95 | 0.9 | 0.8 | 0.65 | 0.5 |
|---|---|---|---|---|---|
| right before → now, % | 98.2 → 98.2 | 96.9 → 97.1 | 94.7 → 95.3 | 91.9 → 93.1 | 89.0 → 90.7 |
| right words for each asked | 5.31 → 5.53 | 6.51 → 6.60 | 7.49 → 7.53 | 8.18 → 8.22 | 8.63 → 8.65 |
| strangers at as many right ones | −12 % | −12 % | −15 % | −18 % | −18 % |
| each language alike | +12 | −9 | −16 | −10 | −6 |
| German | −8 | −18 | −20 | −17 | −23 |
| English | +12 | +8 | +8 | −3 | −9 |
| Spanish | +6 | −5 | −19 | −25 | −21 |
| French | −18 | −18 | −13 | −15 | −13 |
| Italian | −13 | −18 | −30 | −35 | −37 |
| Portuguese | −62 | −59 | −44 | −28 | −30 |
| Polish | −59 | −31 | −24 | −20 | −24 |
| Ukrainian | −53 | −35 | −32 | −21 | −22 |
| Russian | −8 | −15 | −8 | −15 | −21 |
| Dutch | −15 | −4 | −13 | −27 | −25 |
| Swedish | −10 | +8 | −31 | −15 | +8 |
| Latin | −48 | −17 | −20 | −15 | −16 |
| Czech | −17 | −20 | −19 | −16 | −8 |
| Greek | −9 | +8 | −5 | +3 | +1 |

The languages alike have a plus at 0.95 because of small ones with one stranger or two in all their lists. English has one because of a single word of 318:
*transmogrification*, that nobody knows the origin of, brings 38 of the 83 strangers that are new there (*transformational*, *transmute*); without it there are 265 instead of 272 at as many right words. As the app shows them, 2,311 words: main lists 97.8 →
97.9 % right with 4.06 → 4.17 right words each, possible ones 83.8 → 85.1 %. It took 9 minutes to gather the numbers (20 million pairs of akin words, 13 million
relatives in other languages, 886 MB at most), 7 seconds to teach and 4 minutes for the webs. The trees in the app are these.

Of the pairs in the webs 25, 25, 21, 19 and 12 % fewer are strangers from these beliefs on. Something is known about two thirds of the pairs: 3.1 million pairs of
translations give 3.7 million relatives in other languages. It takes a minute and a half on four cores. The largest web, English with 125 MB, needs 340 MB
while it is looked at.

The words of single articles also help the [relatives in other languages](../abroad) that the app shows: 9,349 for 1,943 words where 1,870 had 8,522,
and as many of them are right (96.2 %).

## Which words to teach it by

Those that have relatives in another language, 3,000 of each, spread over all of its words. Trees that were taught by random words of the lists of origins
left 22 to 18 % fewer strangers instead of 26 to 23. How much all pairs of a language weigh together and how large the trees are makes hardly any difference
(60 to 240 rounds, 5 to 15 leaves).

## What did not help

- **How well known a word is**: in how many languages it has relatives, how many it has at home. It says which dictionaries somebody has. Trees
  that knew it did well with languages like those that they were taught by and badly with others: up to twice as many strangers in German.
- **Relatives by their letters alone**, without a dictionary that translates the one by the other. There are too many look-alikes among languages too.
- **A second round** with the webs that came out of the first one: 3 to 7 % more strangers at as many right ones.
- **Asking when a list is shown**, for the words that only a third word brings: the pairs that matter are in the file already.
- **A web that knows no relative of a word is no witness**: where one of two words has none at all there, nothing was said instead of "not akin". It left a
  little more strangers (−30 % instead of −32 from 0.5 on, free dictionaries).
- **Whether the same accident has only been repeated.** *Series* and *serious* are *série* and *sérieux* in French, as alike there as at home. So it was counted in how many
  languages the two families are akin though their letters go together less than at home, where as alike words are known to be no relatives, and where dictionaries of that language
  state it, for the families and for the two words alone. With these six numbers pairs of known origins had 1 % fewer strangers, pairs that were read by eye and
  taken by chance 6, 6, 0, 2 and 1 % from the five beliefs on (free dictionaries). Every relative would need a byte more.
- **Pairs read by eye** to teach with beside those of known origins: more strangers among both.
- **The four surest sources by their place alone**: half of the gain, for the letters tell better.
- **Vectors of meaning** out of all translations of all languages (random projections of the graph) as another witness: they tell synonyms from others, not
  relatives.
- **How alike the letters of the two families are elsewhere** instead of what the web there believes.
- **Teaching the step through a third word** ([`deep`](../deep), trees 2) once more on the new webs.
- **Without the texts of single articles** a third of the pairs of translations is missing, and with them half of the gain.

What is nearest to it in the literature: [Snyder and Barzilay (2008)](https://pages.cs.wisc.edu/~bsnyder/papers/SnyderB-acl08.pdf) cut words into morphemes in
two languages at once, out of a translated text. When these are akin, Hebrew and Arabic, up to a quarter of the errors goes away.
