# One web of related words for all dictionaries

This is about the common web of related words. It is in the app behind a switch that is off (“Shared word network (trial)”). The code: [the web of a language](../crates/core/src/related/shared.rs), [what is known of two words beside that](../crates/core/src/related/deep.rs) with [pieces](../crates/core/src/related/pieces.rs), [changes of roots](../crates/core/src/related/laws.rs), [roots of consonants](../crates/core/src/related/radicals.rs), [families](../crates/core/src/related/families.rs), [stretches of letters](../crates/core/src/related/stretch.rs), [origins](../crates/core/src/related/origins.rs) and [Chinese roots](../crates/core/src/related/signs.rs), [its file](../crates/core/src/related/web.rs), [what tells forms from words](../crates/core/src/related/forms.rs), [out of which files it is made](../crates/core/src/engine/related/shared.rs), [what the reader says himself](../crates/core/src/engine/related/shared/verdicts.rs), [how roots change](../crates/core/src/related/web/grades.rs), [words of one origin in other languages](../crates/core/src/engine/related/shared/abroad.rs), [what answers to what in two languages](../crates/core/src/related/sounds.rs), [the program for trials](../crates/core/examples/shared.rs), [its scripts](../research/shared).

## Why

In 0.8.2 each dictionary finds the family of a word by itself, and the lists are joined when they are shown. “fliegen” does not find “Flug” that way, since no single dictionary has enough to say for it. The web turns this around: what all dictionaries know is gathered first, and only then it is decided which words belong together.

## What it is made of

For one language, out of the files that each dictionary has already (`.words`, `.kin`, `.ties`). No article is read for it but once, for the [origins](#origins) that it states.

0. **Whose words they are** (`tongues.rs`, `parted.rs`). Every tenth dictionary of a reader does not say its language, and many say half of the truth: the file "German-Finnish" of dict.cc has the words of both languages in one list. Taken as German it gave the German web a million Finnish, Hungarian and Russian words, spoiled its usual beginnings, and Finnish got nothing.
   - A word is of one language alone if three times more dictionaries of that have it than of any other, or three times a greater part of them (each language with three empty ones more), and if neither speaks for another. `ban` is a word of Vietnamese and of English, though fifty times more English dictionaries have it.
   - A dictionary may go both ways if a fifth of its headwords stand as translations in its own articles, or if others show that a seventh of its words are of the other language alone and hardly any of a third one. In 248 of 252 free dictionaries of one direction less than 15 % of the headwords do; the other four have words of both languages in their articles.
   - Its words are parted by what others know, by what stands in its article, by the other words of the dictionary (a translation is on the other side), and by letters: which pieces of two and three letters are whose is learned from the words that are told already, six times over. Words that nothing speaks for are left out. On FreeDict dictionaries put together 87 to 99 % of the words came to their side and 0 to 4 % were no word of the language that they were taken for.
   - It stays whole if the sides are no two languages: each must have a seventh of the words, others must not know them in the other language, and letters learned from one half of the words have to put three quarters of the other half on the right side (87 to 100 % with two languages, 0 to 40 % for one side of two Latin dictionaries that go one way). Of some languages others know hardly anything; there the letters alone decide, if they put 95 of a hundred words where they belong.
   - A side with less than seven tenths of the words of the other one has to prove that it is one. Many dictionaries of one language look as if they had two in their list: Lewis and Short, with the English of its articles, gave half of its Latin away. So the articles of the smaller side have to speak the language of the larger one, as far as others know their words, or else half of its words have to be known in its own. If it is the first side that proves to be none, the dictionary explains words of the second language. Of 147 dictionaries of one reader that looked like two in one, 8 stay whole by that, one is turned round, and 138 are as they were.
   - One that does not say its language gets the one that three times more of its words are of alone than of the next, if that knows three tenths of them, or the one that knows half of them. Encyclopedias stay out: they have names, mostly of several words. Where no dictionary of that language is there, its words are those that others translate to.
   - One without any company is told by the commonest words of 66 languages (`common.rs`): a dictionary has most of *der, die, und* among its headwords, and its texts consist of such words to a quarter. That only tells which language it is, it is no rule of any. Out of 287 free dictionaries the languages of 179 lists of headwords are told like that, none of them wrongly. Of the 1,353 of one reader 276 do not say their language; 85 are left without one.
   - What nobody can name (invented languages, dialects) gets a web of its own if it has a thousand words.
   - What a dictionary says of itself is a title in any language: “Dictionnaire français ancien”, “汉英词典”, “Древнегреческо-русский словарь Дворецкого”. `languages.txt` has the names of some 360 languages as twenty others call them, with their old stages apart (`grc` is not `el`, nor `ang` English), and `lang.rs` tells from them which pair a title names.
   - A dictionary that names its language may have many words of another one as guests: the Digital Pali Dictionary also lists 34,419 English words that lead to Pali ones. If others know enough of its words as words of another language alone, letters are learned from one half of both sides and tried on the other: they have to put 97 of a hundred guests and 92 of its own words where they belong. Then the guests speak for their own language. Nobody else has to know the language of the dictionary for that. Of 71 free dictionaries, each as the only one of its language, exactly the three with such an index were found.
   - Wiktionaries and the like have words of dozens of languages. They speak in the web of each language of whose usual words they have a tenth, or that a tenth of their words are of, with those words that other dictionaries of it have too.

1. **One list of words.** Headwords of all dictionaries of the language, folded. Articles about parts of words, `archi-` or `-ung`, are left out: they are in no family, but have something in common with a hundred of them (`archidiocèse`, `archi-`, `archichancelier`). Only where more than a twentieth of the headwords is written with hyphens, as the stems of Swahili and Sanskrit are, they stay. Two words under one headword, `fly;flyvemaskine` or `новини<новина`, are left out as well: folded they would be one long word, akin to all that either of them is. Dictionaries whose lists are nearly the same (four fifths of their words) count as one. If there are more than four million words, those that only one dictionary has are left out, then those of two, and so on.
2. **Facts.** A fact is a word and a text that goes with it: a translation, or a word that the article names. Dictionaries that lead *to* the language are turned around: there the word is the translation, and the headword is the text.
3. **Copies** (`weigh`). Of the facts of each dictionary a sixteenth is kept as a sketch. If a share *s* of a sketch is in that of a larger dictionary that leads to the same language, the dictionary counts for `1 − (s − 0.55) / 0.3`, at least 0.05 and at most 1. Those below 0.3 are not asked at all.
4. **Links.** Two words that have a rare text in common in one dictionary (`ln(words / words with that text) ≥ 4.5`).
5. **What takes turns** (`Turns`). Each linked pair with a common beginning shows two remainders of at most eight letters: `ießen` and `uss`. For each such pair of remainders all words are looked through: how many pairs differ like that and are in one dictionary, and how many of these are linked. The same for usual beginnings before one root. German has some 22,000 such rules, all learned. What a usual beginning is, is learned before that, see [below](#beginnings).
6. **Letters** (`Letters`). From linked pairs a table is learned of how much oftener two letters stand side by side than by chance, in turns with laying the words side by side (EM), as the tables of amino acids are learned from related proteins. Words are laid side by side from the beginnings of their roots. What random pairs reach gives the *surprise* of a score.
7. **The mirror** (`Akin`). Words of other languages that are already known to be akin (`fly` and `flight`) are looked up in the dictionaries between the two languages: `fliegen` has the one and `Flug` has the other. Words inside of translations of several words count too. At first the relatives of the other language are guessed from 5 and 6 alone; once its web is there, they come from the web.
8. **The first look.** For each word its candidates: neighbours in the list, words that it begins or ends with, the same root behind another beginning, whatever takes turns with a part of it, and words with a common text or a mirror text whose letters are not too far apart. 51 numbers are known of each pair, and boosted trees (255 of them) turn them into a belief. They were taught not to trust letters, see [below](#letters-are-laid-aside). Up to 1,000 relatives of each word are kept, those with a belief of 0.15 and more: what this look throws away no other one finds again. Well-known words have [more than that](#the-file).
9. **What the rows teach.** Once all words of a language have such rows, these say more than any two words can: which changes inside of roots are regular, which words make a family, what whole families have in common, and whose letters these are. That is the part that keeps strangers out, see [below](#how-strangers-are-told-from-relatives).
10. **Another look.** Each pair of the rows is judged once more by 177 numbers: those of the first look, 21 of the ways through third words, 62 of the close and the wide families of the two, 16 of what the sure relatives of either say of the other one, 2 of silence, 9 of the letters that both have, 2 of how many dictionaries there are, and 14 of the stems of the two families. If the dictionaries state origins, 22 numbers of these are laid beside the belief. Each pair is judged once, and [mere forms](#forms) are left out from here on. Two words that only other forms of them join (by a belief of 0.3 and more) are judged along, and so are those that only a third word leads to (a way of 0.35 and better), the best known words first and as long as there is room: for two million more relatives, or for a quarter of those that are there already. All that was judged stays in the new rows, also what was refused. So nobody has to ask again, and no third word brings a stranger back.
11. **The question.** What the looks have judged stands: they knew far more of two words than a question does. Other relatives of relatives are looked for when a word is asked for, so the file has no more than the rows. Sixteen relatives are asked for theirs: of those that are believed in by 0.95 the ones that most dictionaries have, for a well-known word has met many others, and its row says more than that of a rare compound. Of all that these lead to sixteen more are asked by the same rule. So `gezogen` leads to `Zug`, and `Zug` to `Umzug`. Twenty-eight numbers are known of each word that is found and that no look has laid beside the one asked for: the best way through a third word, the next best, the sum of all ways, how many there are, whether the third word is inside of both, and how many letters of the third word both have in the same place. The last one keeps `Haus` and `Tür` apart, which are both in `Haustür`: biologists do the same when they join two proteins through a third one. Then whether the shared letters are a piece of the third word or only a splinter of one (`Schmied` and `Hufschlag` are both akin to `Huf|schmied`, but have no more in common there than `sch`), what the two words show by themselves, how regular the change is, how much of either word is left over, and how large the collection is. At the very end the origins of the two families speak once more.
12. **The order.** 200 trees with fifteen numbers learned from three questions: which words the editors of Wiktionary name beside a word; with twice the weight, which word it is made of (`decide` at `decision`, `vendre` at `vendeur`), as etymologies and Universal Derivations have it; and which of its relatives are common words, for a reader has more of `beziehen` at `ziehen` than of `Ziehklinge`. The numbers are the beliefs, how long the words are and how they begin, whether an article has the one among the relatives of the other, and how common the word is. The last one is told as the part of the dictionaries that have it, against that of the word asked for, and as its rank among the others of the list, because collections are of all sizes. The belief of the trees is taken times that of the look before to the power of four: a stranger among the first words does more harm than a relative further down. Then relatives are of four kinds: the word is in them (`abfliegen`), its beginning is (`flieger`), they are in the word, or they have another form of the root (`Flug`). Each further one of a kind counts for 0.85 of what it would, so that dozens of verbs with a beginning do not keep `Flug` from the front of the list.

When the webs of all languages are there, two more stages go over them, and nothing has to be made anew for these: what [other languages](#what-became-of-them-elsewhere) say of two words, and what the [best known words](#what-the-best-known-words-settle) of their families settle for all the others.

Nothing in it is about any language. The trees are thresholds and values, no words. They have been taught on 59 languages out of the dictionaries of one reader (1,353 of them, bought by him; they never left his computer, only numbers did), without the seven among these that were made of Wiktionaries, since the origins that they are [taught with](#what-is-a-relative) come from there. So that they do not learn the ways of one collection, 16 languages out of 287 free dictionaries teach them too, and that was better for both. They are used for all languages.

What each step is worth, on those dictionaries. The pairs are sorted by belief, and as many are taken from the front as hold half of the relatives, or 70, 85, 95 %. So many in a hundred of them are strangers (mean of 47 languages, each judged by trees that have seen neither it nor a near one):

| strangers in % where the web finds … of the relatives | 50 % | 70 % | 85 % | 95 % |
| --- | --- | --- | --- | --- |
| what letters alone say | 12.7 | 23.0 | 32.5 | 41.8 |
| the first look | 20.3 | 36.7 | 47.2 | 52.6 |
| another look, at what the rows teach (10) | 3.6 | 7.1 | 15.6 | 27.9 |
| and at the origins that dictionaries state | 3.4 | 6.9 | 14.6 | 26.8 |
| *with the pairs that only a third word brings (49 languages):* | | | | |
| the look before by itself | 7.9 | 25.2 | 45.1 | 59.3 |
| through a third word (11) | 4.7 | 10.8 | 21.3 | 36.0 |
| and the origins of both families | 4.6 | 10.5 | 20.8 | 35.4 |

(These are the pairs that the first look has let through, and many more that it had refused and only origins or a third word brought back. So it cannot do well here, and it was [taught not to trust letters](#letters-are-laid-aside).) Most of it comes from one step: families are compared with families. What became of the words in other languages takes another tenth to fifth of the strangers away, see [there](#what-became-of-them-elsewhere).

**A reader with one dictionary** has the same trees. Taught on the whole collection alone they were too sure of what one to three dictionaries say: of the pairs that they believed in by 0.95 and more only 92 % were right then. So a third of the pairs of each language is also asked of one, three, ten and thirty of its dictionaries, picked by chance, and of single ones that explain the words in their own language, and the trees learn from all of that. A small collection finds fewer relatives, but those that it finds are as sure. Strangers in % after the other look:

| dictionaries of the language | 50 % | 70 % | 85 % | 95 % of the relatives that it finds |
| --- | --- | --- | --- | --- |
| all | 3.4 | 6.9 | 14.6 | 26.8 |
| thirty | 3.2 | 6.8 | 13.4 | 24.4 |
| ten | 2.6 | 6.0 | 11.9 | 21.4 |
| three | 3.4 | 7.6 | 13.0 | 20.5 |
| one | 4.4 | 8.5 | 14.7 | 23.1 |
| one that explains the words in their own language | 3.0 | 6.9 | 11.2 | 22.8 |
| the free ones | 2.4 | 5.5 | 13.0 | 23.9 |

## How strangers are told from relatives

A reader found that the web had plenty of relatives, but no hard guard against words that only look alike. He asked how linguists throw these out. They do not measure how much two words look alike and then draw a line. They ask questions, and each of them has a counterpart here:

| Linguists | The web | Code |
| --- | --- | --- |
| compare roots, not words | words are taken apart into the pieces that the whole list of words is made of; what stands before and after the common part has to be something known | `pieces.rs` |
| want every difference to be regular: a sound change counts if other roots have it too | what changes inside a root is counted by the other roots alone: `ie ~ u` in `ziehen ~ Zug` as in `fließen ~ Fluss` | `laws.rs` |
| know languages in which the consonants alone are the root | such languages show themselves in their lists of words, and so do their roots and patterns: كتب, كاتب, مكتبة | `radicals.rs` |
| do not lay a word beside a word but a family beside a family | families are gathered from the surest pairs, and all that is known of one member speaks for or against the others | `families.rs` |
| know that likeness is no proof, only the place where the question begins | the trees are taught to say what is known beyond the letters | `deep/teach.cpp` |
| compare all stems of a verb and not only the form that stands in the dictionary: `riechen`, `gerochen`, `Geruch` | forms that dictionaries lead to a word are laid beside the other one as well | `stems.rs` |
| ask how easily chance could have done it | how many other families have the same stretch of letters, and how seldom these mean anything alike | `stretch.rs` |
| wonder about silence | if both words are translated by many dictionaries and nothing is ever common, that speaks against them, the more the oftener words that differ like these have something in common | `deep.rs` |
| look up where the words come from | the dictionaries of the reader that state origins are read, and the origins of whole families are laid side by side | `origins.rs` |
| compare languages: what became of both words in the next one? | the relatives that the two have in other languages are looked up in the webs of those: `hombre` and `hombro` have `homme` and `humérus` in French, and there nothing joins them | `elsewhere.rs` |
| judge a family by its best known members | what is known of `machen` counts for `kurzmachen` as well | `heads.rs` |

Nothing of this is a rule of a language: everything is learned from the dictionaries that the reader has. All of it goes as numbers into trees that were taught with [origins](#what-is-a-relative), so that no single mark decides alone. What each of the parts looks like:

**Pieces.** The pieces of a language are those with which its whole list of words can be written down shortest (minimum description length, [Creutz and Lagus 2002](https://aclanthology.org/W02-0603/)). `antykomunista` is `anty` and `komunista`; to cut it after `antyk` would leave `omunista`, which nothing else needs.

**Laws.** Each word is taken apart into a beginning, the consonants before the vowel of the root, the vowel, the consonants after it, and an ending. A change between two words with the same consonants before the vowel counts by the roots that have both forms, without the root that is judged. Some roots begin with their vowel: `έχω` and `κατοχή`, `aptus` and `ineptus`. Then the consonants after it have to be the same. (Of 127 such pairs with known origins, in 16 languages, 64 % are relatives. When the change of their vowel is counted the error of the beliefs falls from 0.55 to 0.39, as log loss. Where the consonants change as well it tells nothing, so it is not counted there.) The changes of a language are also what the app shows as a reason: “ie ~ u, as in fließen ~ Fluss, fliegen ~ Flug”.

**Roots that stand apart.** Each word may be a root of three letters in a pattern. Both lists explain each other: roots are as usual as the words that they explain best, and so are patterns (expectation and maximization, after an idea of [Khaliq and Carroll 2013](https://aclanthology.org/I13-1137/)). Whether a language has such roots shows as well: in Arabic, Hebrew, Persian and Urdu 16 to 29 % of the words have a usual pattern and a root that others have with other letters inside, in the languages of Europe 5 % or less.

**Families.** The surest pairs are put together so that what speaks for a family has to outweigh all the pairs in it that nothing speaks for; one wrong link does not join two families. Two well-known words that dictionaries of the weight of two or more tell of, and never with anything in common, count twice as much against a family that would hold both: otherwise rare spellings (`fatest`, which some list gives for `fat`, and which looks as much like `fate`) sew two families together. There are close families and wide ones, and every word is in one of each. Then two families are compared: which texts, which languages, which relatives in other languages both have, how large both are, and how often families of that size have that much in common by chance. `relieve`, `reliever`, `relief` have hundreds of translations and `believe`, `believer`, `belief` too, and not one in common: that says more than two words can.

**Stems.** A verb has several of them, and words are often made of another one than the form that dictionaries give: Latin `actio` of `actum` and not of `agere` (Aronoff, *Morphology by Itself*, 1994; [Bonami, Boyé and Kerleroux](https://pasithee.library.upatras.gr/mmm/article/download/2384/2643) on French). `riechen` and `Geruch` have two letters in common, `gerochen` and `Geruch` nearly everything. Which forms a word has is told by the dictionaries: their headwords lead to the article of another word. What a form is akin to is no proof, `barrió` (he swept) has the letters of `barrio` (a quarter) and all its relatives. So it is told too whether the form is a word of its own and whether that one means anything that the other means. In languages that the trees had not seen 2.7, 2.7, 0.8 and 0.8 % fewer strangers came with 50, 70, 85 and 95 % of the relatives, in Spanish 9 to 22 % fewer.

**Stretches.** `interdire` and `interactif` share five letters, `connaissance` and `méconnaître` six. The first five stand before the roots of hundreds of families that mean nothing alike, the latter six belong to one. What has a different company each time is no root ([Harris 1955](https://www.jstor.org/stable/411036)); here the company are families.

**Signs.** In Chinese, Japanese and Korean one sign says as much as three letters elsewhere, and is counted so. Vietnamese writes the syllables of a word apart, “sinh viên”; each of them is a sign here too (`syllables.rs`), and “sinh” has nothing to do with “sính”.

**Chinese roots.** Most words of Korean and Vietnamese come from Chinese and are written with letters today, so roots that have nothing to do with each other look the same: `전화` (a telephone), `전용` (for one's own use) and `전시` (an exhibition) begin with 電, 專 and 展. Many dictionaries give the signs beside the headword, each in a way of its own, and those that lead to Chinese or Japanese have them as translations. So nothing is asked of how that looks (`signs.rs`): all signs at the beginning of an article are taken that belong to the syllables of its headword, and a sign belongs to a syllable when the book has the two together again and again. Two words whose common syllable stands for two different signs are two roots, however much else speaks for them. That is the one hard bar in the web. Of 400 Korean words out of free dictionaries the main lists had 1.3 right words each before (92 % right). With the signs as origins like all others they had 6.3, but only 79 % were right, and with the bar 5.9 and 94 %.

These numbers (177 with those of the first look and of the ways through third words) are taken for each pair that the first look believes in, and for each pair that a third word leads to; trees of their own judge them, and what they believe takes the place of the first look. Then families are gathered once more, out of the cleaner web.

## Letters are laid aside

Words that look alike are mostly akin. Trees that are taught with all pairs of some words find that out before anything else and then lean on it, for among thousands of pairs the exceptions cost them little. A linguist tries just these first. That is what the [textbook](../research/shared/textbook) is for, 1,620 pairs of 13 languages that stand in every introduction: relatives that hardly look like it, and look-alikes that are none. Of these look-alikes the first look believed 86 % by 0.3 and more, `rat` and `rate`, `foi` and `foie`, and `rogar` and `ruego`, `volver` and `vuelta`, for which several other languages speak, it held for unlikely.

So trees that know nothing but letters (22 of the 51 numbers) are taught before the others, and while the others are taught, what these say of a pair is laid beside as if it were known already. When the looks are asked it is not there. They learn what is known *beyond* the letters. In the same way models of language were kept from learning that two sentences with the same words say the same ([He, Zha and Wang 2019](https://aclanthology.org/D19-6115/), [Clark, Yatskar and Zettlemoyer 2019](https://aclanthology.org/D19-1418/)).

But where no dictionary has both words nobody could say anything else, and letters are all there is. Laid aside there as well, collections of a single dictionary had half as many strangers again. So what letters say is laid beside in full only where eight dictionaries have both words, and a part of it where fewer do. Out of the reader's own dictionaries, each language by trees that saw neither it nor a near one, so many of a hundred strangers are believed as much as 50, 70 and 85 of a hundred relatives:

| strangers in % that are believed in as much as … of the relatives | the textbook: 50, 70, 85 % | ordinary words: 50, 70, 85 % | with one dictionary: 50, 70, 85 % |
| --- | --- | --- | --- |
| taught as usual | 33, 69, 90 | 1.8, 6.2, 16 | 11, 32, 55 |
| letters laid aside everywhere (six tenths of what they say) | 22, 50, 80 | 3.0, 9.3, 23 | 18, 40, 62 |
| **letters laid aside where dictionaries could speak** | **11, 26, 49** | **1.8, 6.7, 23** | **11, 31, 49** |

So the look-alikes of the textbook are told from its relatives two to three times as well, and ordinary words lose nothing but at the far end, where it costs most to find the last relatives.

The same is done for the other look (10). It knows far more, so it lost less to begin with, but what it gains is the same:

| strangers in % that are believed in as much as … of the relatives | the textbook: 50, 70, 85 % | ordinary words: 50, 70, 85 % | with one dictionary: 50, 70, 85 % |
| --- | --- | --- | --- |
| half of what letters say laid aside | 16, 31, 61 | 1.0, 2.8, 7.6 | 2.3, 6.8, 13 |
| **all of it, where dictionaries could speak** | **11, 23, 47** | **0.9, 3.0, 8.2** | **2.6, 6.4, 13** |

## Origins

Many dictionaries state where words come from, each in a way of its own: “étymologie”, “[L. …]”, “Herkunft:”, “from”. No list of such signs would be complete, so they are learned from each book by itself, without a word about any language:

1. A rare word that stands in the articles of two headwords is worth as much there as the headwords mostly look like relatives where the signs around it are the same. In a dictionary the rare words behind “[lat.” go with look-alikes, those in the examples do not.
2. A small model of the twelve signs before and behind, of the nearest ones also two and three together, is taught with nothing but the letters of the headwords. Then it says of each word of each article how likely another article with that word is one of a relative.
3. **Dictionaries that translate** have origins too: “ac-cipio, [capio], *to take*”. But two articles with the same rare translation would be taken for two with the same origin, and that is where relatives meet anyway. So of these only words of their own language count, headwords of the book itself. Lewis and Short name the word that another is made of in most of their articles, and many others do here and there.
4. Up to 16 such words of each article are kept, and six more that no other article has: two words with different origins are told apart by these. That is one small file for each dictionary, made once (`.from`), so no dictionary is ever prepared anew for it.
5. Words that begin like their headword and stand in no other article of the book are its forms rather than its origin and do not count. A book in which the words that two articles share go with look-alikes wherever they stand lists forms: the paradigm by Zaliznyak has `лечу` for both `лететь` and `лечить`.

Derived words mostly have no origin stated, their families do. So words are compared with words, words with families, and families with families: whether they name the same origin, whether one names a word of the other, and how much is stated of both at all.

**Witnesses are weighed, not counted.** Three dictionaries that say the same were taken for three witnesses at first, and what each of them was sure of was added up. But dictionaries have it from each other. Whoever edits an old text from its manuscripts leaves out those that are [copies of another one](https://wiki.helsinki.fi/xwiki/bin/view/stemmatology/Eliminatio%20codicum%20descriptorum/), for they say nothing that this one does not say; and on the web a plain vote of bookshops, most of which copy from others, named the right authors of 71 % of the books, and of up to 89 % once copies were told from sources ([Dong, Berti-Équille and Srivastava 2009](https://lunadong.com/publication/dependence_vldb.pdf)). So the surest place in the surest book decides now, and no other adds to it. How well that tells relatives from others where two words do not look alike (ten languages, free dictionaries; 0.5 is chance, 1 would be without a mistake):

| words that do not look alike | all books together | the surest book |
| --- | --- | --- |
| the one article names the other word | 0.65 | **0.69** |
| both articles have a word in common | 0.69 | **0.79** |

**Not every word that stands there is an origin.** French dictionaries close an article with `hom. foi, fois`, English ones open it with a transcription that is spelled like some other word (`/ meet /`), others warn of a common mistake: *hole* or *whole*? In all these places the words look alike, so the model of signs took them for places where origins stand, and `champ` seemed to come from `chant`. Most of the look-alikes that the web was sure of came from there. A list of such signs would never be complete either. But two things tell them from origins, and the web can see both by itself:

* **Nothing else speaks for them.** Of the pairs that are named where origins stand, most are believed in for other reasons too, or a third word leads from the one to the other. Where homophones stand, next to none are.
* **They are mutual.** `foi` names `foie`, and `foie` names `foi`. To sound alike goes both ways, to come from something does not.

Neither is enough alone: a dictionary that says of `brunch` that it is made of *breakfast* and *lunch* names pairs that nothing else speaks for, but never both ways. So each place is called by the sign before the word that weighs most in the model of its book (`hom.`, `/`, `lat.`), and for each such kind of place it is counted how often there is support, and how many of the pairs without it are named back at the same kind of place. Only pairs count whose words at least three dictionaries know, for of a rare word nobody can say that nothing speaks for it.

| kind of place, free dictionaries | of the pairs without support, named back |
| --- | --- |
| anagrams | 0.72 |
| homophones | 0.34 to 0.44 |
| blends, diminutives, syllables | 0.00 to 0.01 |

What stands at a place of little worth counts for less, and it is also told as a warning of its own, which may only speak against two words. Of 1,315 kinds of places in 22 German books 6 are of this sort, of 2,593 in 65 English ones 11, and in nine of twelve languages there is none. Among look-alikes that the first look had refused this tells relatives from strangers with 0.84 instead of 0.66 in German, and as well as before in the others. Which places these are is written down with each web, so that the app does not name such words as an origin either when it says why two words are akin.

**Two words are laid beside each other because their articles say so.** `essen` and `Aas`, `three` and `third`: what a word became in a thousand years often leaves nothing that letters could show, and no list of translations has both. But both articles name *ezzan*. So pairs that origins join are judged along with all others in the second look, even if nothing else has brought them together. What they are worth, among pairs that do not look alike and that the first look had refused or not even met:

| right, of a hundred | sign of 0.3 | 0.4 | 0.5 | 0.6 | 0.8 and more |
| --- | --- | --- | --- | --- | --- |
| the one article names the other word | 15 | 23 | 26 | 28 | 39 |
| both articles have a word in common | 25 | 50 | 60 | 75 | 77 |

An old word that both have is twice as good a witness as the name of the other word, for that is mostly a synonym (`abtragen` at `verschleißen`). But there are many more such pairs. So two words that have an old one in common are laid beside each other if its sign is 0.4 or more and no more than 32 words have it, and a word beside another one that its article names if that has a sign of 0.3. Among words that look alike half to two thirds are right even with a weak sign, so there 0.2 and 0.1 are enough. Trees that were taught with such pairs decide.

Origins speak twice. First among the numbers for each pair, and then once more at the very end, when a word is asked for: relatives that only a third word leads to (`leave` → `leaves` → `leaf`) were never laid side by side before. For that the file keeps for each family how much is stated of it, and for those pairs of families that have something in common what this changes. If both have a lot to say and nothing in common, that alone speaks against them.

## What became of them elsewhere

The oldest way to tell an accident from a relation is the comparative method: whoever wants to know whether two words are of one root looks at what became of them in the next language. Spanish `hombre` and `hombro` differ in one letter. French has `homme` and `humérus` for them, Portuguese `homem` and `ombro`, and an accident hardly ever happens twice. When the webs of all languages are there, they are laid beside each other ([`elsewhere.rs`](../crates/core/src/related/elsewhere.rs)):

1. **Which words are the same in two languages.** Those that a dictionary translates by one another, if their [letters](../research/shared/abroad) go together, and those that only have translations in a third language in common, if their letters go together better than that.
2. **Families elsewhere.** Each of the two words brings its surest relatives, those that are not the other's as well, and what all of these are in the other languages.
3. **The part in question.** `Flächenstaat` has relatives elsewhere through `Fläche` (*flat*), but beside `Staat` they say nothing. So of each family only those speak that have in common with their word elsewhere what the two words have in common here.
4. **The question** to the web of each other language: how likely are the two families one there? In how many languages they are and in how many not, how surely, how the best and the mean of them stand, and the same once more for the two words alone. With what is known of [their sources](#asking-the-older-language) and what dictionaries state of the two that makes 21 numbers, and trees that add to the belief that is there already.

Dictionaries read once keep what several articles say, but `absorber` is `абсорбер` in one article only. So words that a single article has are kept in a small file of their own (`.lone`). For dictionaries that were prepared before it is made in the background, and only if they have enough to tell that no other one does.

So many strangers fewer among as many right words, in languages that the trees have not seen ([numbers by language](../research/shared/elsewhere)):

| words with a belief from … on | 0.95 | 0.9 | 0.8 | 0.65 | 0.5 |
| --- | --- | --- | --- | --- | --- |
| 1,353 dictionaries of one reader, all pairs of 3,000 words of each of 42 languages | −11 % | −13 % | −19 % | −26 % | −27 % |
| 287 free ones, 4,832 lists of 18 languages, before anybody was asked for sources | −23 % | −25 % | −23 % | −25 % | −26 % |

With all those dictionaries Spanish (−38 to −81 %), French (−42 to −80) and English (−15 to −65) win the most: many books say where their words come from, and Latin knows which of these sources are akin. Latin itself (−20 to −5) has no older language to ask.

### Asking the older language

`œil` and `oculaire` have two letters in common, and no dictionary translates them alike. An etymologist does not compare them at all. The one comes from *oculus*, the other from *ocularis*, and that these two are one family any Latin dictionary shows. French dictionaries say where their words come from, and the web of Latin is there. So

- what a word comes from counts as its relative in the other language, however little of it the letters show;
- two words that come from akin ones are laid beside each other even if nothing in their own language has brought them together;
- four more numbers say how surely the sources of both are akin, and how surely they are not, of the families and of the two words alone.

Nobody has to say which language a source is of. It is looked up in the webs of all others, so this works for a Turkish word from Arabic as it does for a French one from Latin.

**Not every name in an etymology is a source.** The article on `boire` has names of places like *Bussière*, the one on `île` has *iliaque*. Of the names that some other language has as a word only half are sources, as far as the English Wiktionary knows ([`sources.py`](../research/shared/elsewhere/sources.py), 110,368 names in articles on French, Spanish and English words). The place where a name stands says less of it than its letters do, by the [table that finds cognates](../research/shared/abroad), and how long the word is helps to read them: short words have lost the most, so *oculus* may well be behind `œil` with hardly a letter left, while a long word has to show where it comes from.

**A source may be a word of the language too.** Some French dictionaries have *oculus*, and English ones have *mater*. Without these a third of the true sources would be missing. Most such names are ordinary words, though, and only 3 to 10 % of them are sources. They are told by who has them: a word that one French dictionary of forty has and every Latin one is a Latin word.

True sources against other names, 0.5 is chance and 1 would be without a mistake. “All” was taught in each language by the two others:

| told by | French | Spanish | English |
| --- | --- | --- | --- |
| names that no dictionary of the language has: the place | 0.72 | 0.72 | 0.74 |
| the letters | 0.82 | 0.83 | 0.81 |
| all | **0.83** | **0.83** | **0.82** |
| names that some have: the place | 0.77 | 0.71 | 0.75 |
| the letters | 0.78 | 0.79 | 0.77 |
| how few of them have it | 0.75 | 0.75 | 0.79 |
| all | **0.88** | **0.86** | **0.87** |

What it is worth, with the free dictionaries, for the same words with and without it; strangers that are left among as many right words as before the other languages were asked:

| words with a belief from … on | 0.95 | 0.9 | 0.8 | 0.65 | 0.5 |
| --- | --- | --- | --- | --- | --- |
| 54 languages, translations alone | −12 % | −16 % | −18 % | −20 % | −20 % |
| and what words come from | −12 % | −18 % | −21 % | −24 % | −25 % |
| English, translations alone | +16 % | +1 % | −12 % | −14 % | −18 % |
| and what words come from | −13 % | −32 % | −46 % | −57 % | −66 % |
| French, translations alone | −35 % | −34 % | −31 % | −30 % | −32 % |
| and what words come from | −38 % | −45 % | −57 % | −66 % | −73 % |
| Spanish, translations alone | −34 % | −40 % | −39 % | −38 % | −36 % |
| and what words come from | −38 % | −47 % | −49 % | −52 % | −55 % |

Few free dictionaries of other languages name sources, so those stay as they were. Found that way: `nuit` ~ `nocturne`, `goût` ~ `déguster`, `évêque` ~ `épiscopal`, `hueso` ~ `osario`, `sure` ~ `secure`.

## What the best known words settle

Dictionaries tell a lot of `machen` and hardly anything of `kurzmachen`: two of them have it, and none says what it means elsewhere. So nothing speaks against `Machete` and `kurzmachen`, which share most of their letters, while a good deal speaks against `Machete` and `machen`. But `kurzmachen` is made of `machen`, so the one cannot be nearer to `Machete` than the other. Whoever wants to know whether two families are akin looks at those words of theirs that are known best.

At the very end, when all webs are there and have been laid beside each other, each pair is asked about once more that way ([`heads.rs`](../crates/core/src/related/heads.rs)): how likely is the better known one of the two akin to the best known relative of the other, how likely are the best known ones of both, and how likely are the four best known ones of either side, each with each? Trees add what comes of it to the belief: the nearer the best known words of two families are to each other, the nearer are all others. In the third step of the question the same idea is used for the words that are asked.

**A guess is no witness for another guess.** *Docker* and *Dockendorf* begin alike, and nobody has more to say of them. Asked in that way they spoke for *dock ~ Dockendorf*, and that spoke for them. So the same step that kept strangers away from well-known words lifted every third pair of rare ones from between 0.8 and 0.95 to 0.99, whether it was right or not. It went unseen for some time, for of such words the [judge](#what-is-a-relative) knows as little as the dictionaries do. Ten more numbers tell now how good the witnesses are: how many dictionaries and languages speak for the two words themselves and how usual the change between them is, how many letters go together and how many each word has, with how many words either one was looked at together, and how many of these are surely its relatives.

**What a dictionary says outright.** The article on `Stand` says “zu *stehen*”. The second look knows that and has weighed it along with everything else. The two stages after it only knew what had come of it, a belief, and to them `stehen` and `Stand` were two short words whose families do not always go together: 0.99 before the last stage, 0.60 after it. Of all relatives that one of the two articles surely names, 94 of a hundred had a belief of 0.9 and more before that stage, and 83 after it (the reader with the 1,353 dictionaries). So each pair in the file carries four bits: how surely the article of the one names the other, and how surely both come from a word that few others have. Both stages get to know them, and the last one also what is stated of the best known words of either family.

**Who teaches it.** The origins teach the trees what relatives look like where origins are known. This last stage is where the web finds out how sure it may be where they are not. So beside those it is taught by [pairs that were judged by eye](../research/shared/eye), with two thirds of all the weight, and every belief means about what it says for both kinds of words. What that is worth stands [below](#what-the-judge-does-not-know). Most of these pairs were once picked because the web was wrong about many of them. Trees that did not know this believed in everything less than they should, so what sets these apart is measured first and laid aside while the trees learn ([how](../research/shared/webs)).

## Together with the lists of 0.8.2

The web and 0.8.2 err in different places, so both have a say in the order: a word at place *i* of the web and *j* of 0.8.2 gets 1 / (10 + i) + ½ / (10 + j), and the web's first word stays first (`research/shared/mixed.py`). Words of the same meaning are joined in the same way, those that only 0.8.2 has included.

| editors' words among the first ten, 1,297 dictionaries | 0.8.2 | web alone | both |
| --- | --- | --- | --- |
| English | 0.424 | 0.376 | 0.476 |
| German | 0.455 | 0.454 | 0.486 |
| mean of nine languages | 0.405 | 0.459 | 0.492 |

(In this table 0.8.2 counts as much as the web; with half of it hard families lose less.) It needs the `kin` files of 0.8.2. Without them the first ten hold a point and a half less, in English five to seven.

**What is shown.** A list is only worth something to a linguist if he can trust it. So the main list has the words that the web believes in by 0.95, and those by 0.9 that the dictionaries have in their own lists too (those of 0.8.2). What is left from 0.8 (0.75, if fewer than ten are sure) on is called possible: ten words at most, or a third of the main list if that is more, the likeliest ones. Each word has its belief in the app, in per cent, with the reasons for it.

At first the limits were 0.65 for the list and 0.2 for up to 100 possible ones, and a reader saw at once that most of the latter were strangers. Now they are chosen by what can be promised. 1,250 words of 25 languages are asked for that nothing was taught with, and what the [judge](#what-the-judge-does-not-know) is silent about is read by eye, without seeing what the web believes. Then one limit after another is tried, the strictest one first, as long as the lower end of an interval of 95 % stays above the promise ([Learn then Test](https://arxiv.org/abs/2110.01052)):

| all that is believed in by … and more | right, of a hundred | at least | right words in a list |
| --- | --- | --- | --- |
| 0.98 | 98.7 | 97.8 | 18.0 |
| 0.96 | 97.9 | 97.0 | 25.6 |
| 0.95 | 97.6 | 96.7 | 27.2 |
| 0.94 | 97.1 | 96.2 | 30.0 |
| 0.92 | 96.4 | 95.5 | 33.4 |
| 0.90 | 95.3 | 94.3 | 37.0 |
| 0.85 | 93.9 | 92.6 | 38.1 |
| 0.80 | 92.8 | 91.4 | 39.7 |
| 0.76 | 92.1 | 90.7 | 39.9 |
| 0.70 | 91.2 | 89.8 | 40.2 |
| 0.65 | 90.0 | 88.6 | 40.4 |

The limits were chosen with this table. Then the webs were made anew with [other rows](#the-file), and the same words were asked once more: with 137 pairs read that had not been there before, the main list held its promise. So of a hundred words in it at least 96 are right, over all these languages together. It is no promise for each of them, see [there](#results).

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

The rules are learned from all headwords (`forms.rs`). Most forms are not among the words of the web at all, as their entries only lead to others: these get the relatives of the word that the rules lead to. Others have an article of their own. In the first look they are words like all others, and what it finds for them leads their words to relatives (`gerochen` and `Geruch`, and so `riechen`, see [stems](#how-strangers-are-told-from-relatives)). After that they are out: no other look judges them, they have no rows in the file, and no list shows them. Who asks for one gets the list of its word, with that on top.

This was not so at first. Forms stood in the file with relatives of their own, and under their word in the lists, where nobody saw them. In German 63 of a hundred pairs in the file had one (`Zuges`, `zogen`), for one of the free dictionaries lists 182,000 of them, and in the languages of Europe with fewer forms 17 to 28. So most of the time went there, and most of the room. Without them nothing is worse: on nine languages as many strangers stand among as many right words (±3 %). With the time that it saves forms may lead to relatives from a belief of 0.3 on instead of 0.5, and that is worth a good deal: in Spanish, French and Russian the main lists have 9 % more right words, and among as many right words 20 % fewer strangers.

Of 1,335,000 German headwords of the 287 free dictionaries 432,000 are told to be forms, of 1,568,000 French ones 1,197,000, of 2,041,000 Spanish ones 1,868,000. Of the words that editors name as relatives 0.6 %, 1.2 % and 4.1 % are among them, in Spanish mostly verbs in `-arse` and diminutives. In English nothing is a form: its two giant lists have `-like` and `-ness` of any word, but these do not come in tables. The usual way to tell inflection from derivation looks at how words are used in texts ([Haley, Ponti and Goldwater 2024](https://jlm.ipipan.waw.pl/index.php/JLM/article/view/351): right for 89 % of the constructions of 26 languages); this one needs nothing but the lists of words of several dictionaries.

A second mark is found in what the articles do. The entry `sells` often has no more to say than to lead to `sell`. A headword that a dictionary leads to the article of another one stands under that one as well, if it is known to at most 0.35 of the dictionaries that know the other: `resold` is there for the sake of `resell`, while `strength` is a word of its own though some dictionary leads it to `strong`. With that the editors' words in the English lists stand higher (nDCG 0.489 → 0.521), those of other languages as before.

## Words that only marks tell apart

The app finds words without their marks, and so does the web: `fordern` and `fördern` are one word in its list. But they are two, and so are `péché` and `pêche`, `sąd` and `sad`. Which of these are two words, and which relatives go with which of them, is told by the dictionaries (`twins.rs`):

- **Two words or one.** One dictionary that has both gives each an article of its own. If at least two do, and at least 0.35 of those that have the more common one, they are two. `Brüder` stands beside `Bruder` only where all forms are listed, and `élite` and `elite` are never in one dictionary. Of the free German dictionaries 2,346 pairs are two words, of the French ones 687, of the Spanish ones 177.
- **Whose relative.** In each dictionary it is known with which of the two a text stands. *Protection* stands with `Schutz` and not with `Schütz` (*contactor*), *protect* stands with `schützen`, and the mirror knows that these are akin. So `schützen` goes with `Schutz`, though the letters say otherwise. Each dictionary has one vote for each pair.
- **Marks** decide where no dictionary does, and are heard too where a single one does: in the longest piece that the two have in common they have to be the same (`Förderband` goes with `fördern`).

- **One word in two spellings.** `ß` counts as `ss`, so that `Schloß` of an old dictionary finds `Schloss` of a new one. That makes twins of 3,370 pairs in the free German dictionaries. `Schloß` and `Schloss` lead to the same texts by half and more and are one word again (263 pairs), `Maße` and `Masse` do not and stay two.

Both have one row in the file. A small table beside the rows tells for each relative of such a word with which of the two it goes. Who asks for `fordern` without saying how it is written gets both.

**Marks that are letters.** In the scripts of India, Thailand, Laos, Burma, Cambodia and Tibet most vowels are written as marks, and in Japanese the voice of a consonant is. Without them काम (*work*) and कम (*less*) are one word, and so are चलना, चलाना and चालान. The words of the web keep such marks. The files of the dictionaries do not, and nobody has to prepare a dictionary anew for it: what a file says of words that only these marks tell apart is not used, for nobody knows of which one it is said; all else is read as before. What Unicode calls one character that falls apart into a mark and a letter (the Thai `ำ`) keeps both. A consonant without any vowel sign has an “a” there that is not written. The [laws](#how-strangers-are-told-from-relatives) know that, and so they find by themselves what the Indian grammarians called guṇa and vṛddhi: `बोध ~ बुध्` as in `द्रोह ~ द्रुह्`, `मरण ~ मारण` as in `जङ्गल ~ जाङ्गल`.

500 words of each of 14 such languages (Hindi, Sanskrit, Bengali, Marathi, Tamil, Telugu, Malayalam, Thai, Lao, Burmese, Khmer, Tibetan, Japanese, Korean) out of free dictionaries: 88 % of the main lists were right before, with 0.7 right words for each asked; now 98 % with 2.5, or 98.6 % with 1.6 from a belief of 0.95 on.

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

`web-<language>.web` (`related/web.rs`) keeps what the looks have found, not the finished lists. The ways through third words need no more than the rows of sixteen relatives, so they are taken when a word is asked for. Done beforehand for all words that took 4.5 GB for English and gave a file of 308 MB.

- the scores of the letters, the rules of forms (to find the word of a form that has no article), and the changes of roots;
- all words in blocks of 32 without what they share with the one before; beside each word how many dictionaries have it, which part of the sources tell something of it, and whose form it is;
- the rows in packed blocks of 32 words, up to 1,000 relatives for each: their numbers in the list, a step of belief for each (64 of them, even in the logarithm of the odds), which piece of the word it has too, why it is there (four bits), and what [dictionaries state](#what-the-best-known-words-settle) of the two (four more). [Mere forms](#forms) have none;
- up to 40 words of the same meaning for each, with the number of languages that say so, whether a dictionary calls them synonyms, and the number of the meaning;
- the two families of each word, how much is stated of the origins of each, and for those pairs of families that have some origin in common what comes of it. For all other pairs a table of 32 × 32 says it: how much less likely two words are akin if so much is stated of both and nothing is the same. Only pairs that are not as the table says are written down, each once.

**More relatives than places.** Out of the 1,353 dictionaries of one reader 21,000 German words have more than 1,000 relatives, `ziehen` among them, and the surest ones are compounds that a single book lists: *Hebelbeziehung*, *Winkelbeziehung*. At first a place went to whoever was likelier. So `Zug` was not among the relatives of `ziehen` at all, nor `Satz` among those of `sitzen`, just the ones that everybody would look for. Now a place goes to what is worth most: how likely a pair is, times the fourth root of how many dictionaries have the other word. Tried with 200 places for each word, 351 German words out of free dictionaries: at as many strangers 8 to 12 % more right words, and 11 to 15 % if each counts by the root of its dictionaries. With the square root it is less. Half of the places for the best known ones, however likely they are, was worse than nothing: strangers took them. In the webs of those 1,353 dictionaries a tenth of the relatives of `ziehen` stand in 39 books or more now and not in nine, and `Zug` is there. `Satz` is still missing at `sitzen`.

Words that were refused are kept in a row to say that somebody looked at them: a question that comes upon one of them through a third word would judge it once more, knowing less. Every fourth to third relative in the rows is such a one, and no third word leads to most of these. They are left out when the web is written for the last time (`Heads::kept`), which makes the files smaller by a sixth and changes next to nothing: in 30,000 lists of nine languages 2 of 1.8 million words shown were not there before.

Out of the 287 free dictionaries English has 202 MB (1,360,000 words), of which the rows are 145, the origins 28, the meanings 15 and the words themselves 12; German has 100, Russian 44, French 33, Spanish 12, and all 54 webs have 620.

What each word comes from, if that is a word of some other language, stands at the end of the file until all languages have been [laid beside each other](#asking-the-older-language), packed, 2 to 7 % of the whole. After that nobody needs it, and it is cut off.

Beside it stands one small file for each dictionary that states origins (`.from`), also for those that translate: up to 22 marks for each headword, how likely each is an origin, at which kind of place it stands, and how the book behaves as a whole. It is made once and lasts as long as the dictionary.

A question reads the row of the word, those of its sixteen nearest relatives, what is known of their families, and the texts of the words it finds (`Web::near`). Out of the free dictionaries that takes 1.2 ms in French (95 of 100 within 4.1), 1.9 ms in English and 0.6 in Spanish.

## When dictionaries come and go

- **Switched off, deleted, or in another group:** a word is shown only if one of the dictionaries that are asked has it. So nothing has to be made anew, the list only gets shorter. The app checks this with the word lists it has open anyway.
- **Added:** a dictionary from X to Y touches the webs of X and Y. They are made in the background after its own preparation. It is read for origins before that, once. Until then the old webs answer, and words that only the new dictionary has get the list of 0.8.2.
- **Several at once:** the webs are made once, after the last one.
- **No web yet:** the app answers as 0.8.2 does.
- **Better over time:** when the web of a language is made, those of the other languages are its mirror. So each new web is a little better than the one before, without any work of its own.

## In the app

Behind a switch that is off, on the Dictionaries screen and in Settings → Side panel. Only the list of all dictionaries together takes from it. The list of one dictionary and the popup are as before.

- **Steps** (`engine/related/shared/steps.rs`, method `weave`). First the languages of all dictionaries are told. Before the web of a language is made, its dictionaries are read for origins, one after another and 40,000 articles at a time, if they were not before. Each language gives what others can learn from it, and then one web after another is made: its files are gathered, its words looked through some 60,000 at a time (20,000 where memory is short), the rows teach, all pairs are looked at again, its file is written. The queue can stop between any of these. If the app is closed, only the language being made is lost, and what others can learn is gathered again.
- **What is up to date.** `webs.json` keeps for each web which dictionaries it was made of. Only a dictionary that a web does not have makes it anew. Turning one off or deleting it needs no work, and neither does turning it on again.
- **Queue** (`prepare.svelte.ts`). A third kind of work, when no dictionary waits for its own files any more. Ten dictionaries added at once need one round.
- **Answer** (`engine/related/shared/answer.rs`). The webs of the languages of the dictionaries that have the word are asked, up to three. `gift` is a word of English and of German: each language has a list of its own then, under its name. Only words with an article in one of these dictionaries are shown, written as most of them write them. The order is the one of [above](#together-with-the-lists-of-082). `family` has the sure ones, `near` a part for each meaning. The others are “possible”: below the sure ones if there are fewer than ten of these, else in a group of their own. What the web cannot judge (phrases, words of a dictionary that it lacks) stays. If no web knows the word the list is that of 0.8.2.
- **Names of meanings.** A meaning is called by a translation that its words share in some dictionary. All names in a list are of one language as far as that goes: the one that the app speaks to the reader, or else the one that has names for most of them. Two meanings never have the same name.
- **Why is this word here** (`reasons.rs`). A button beside the name of a group opens it for all words of the list: how likely the two are akin, in per cent; then pairs of words in other languages that say so (*write ~ writer*: писать ~ писатель, schreiben ~ Schreiber); the change of the root with other words that have it (*ie ~ u: fließen ~ Fluss, fliegen ~ Flug*); the word that leads from one to the other; the origin that dictionaries state for both; and how many dictionaries tell of both without anything in common, if that speaks against them. Nothing is kept for it, it is looked up when somebody asks.
- **Two words compared** (`compare.rs`). A field at the list takes any other word, and the answer is how likely the two are akin, what speaks for it, and what against: no translation in common in so and so many dictionaries, relatives that are all others, another origin. Then follows what became of both elsewhere, with the languages: *fatum ~ fatalis* (Latin) for *fate* and *fatal*, *loof ≠ loven* (Dutch) for *leaf* and *leave*. That is looked up while the rest is shown already. Of words of different languages it tells which books name the one in the article about the other.
- **The reader has the last word** (`verdicts.rs`). “Mark” turns a tap on a word into a judgement: the first one says that it is not akin to the word looked up, the second one that it is, the third one takes that back. Linguists work like this with [EDICTOR](https://aclanthology.org/E17-3003/), where the machine proposes what is cognate and they correct it. What the reader says stands above all that the web believes, and it holds for both families: whoever parts *amare* (to love) from *amaro* (bitter) has parted *amante* from *amarezza* too. That a word on two things says as much of those close to them is from [Klein, Kamvar and Manning](https://people.eecs.berkeley.edu/~klein/papers/constrained_clustering-ICML_2002.pdf), who needed half as many constraints that way. Here a relative goes with one of the two if it is believed to be akin to it by .9 or more and the odds of that are 4.5 times those of the other one; a compound of both stays with both. Tried on 130 usual words of 15 languages with a stranger in their lists (free dictionaries, known origins): when the best known stranger was parted, 31 % of the others went by themselves, and with them 0.8 % of the relatives and 2.1 % of the words whose origin nobody knows. With odds of 2.7 that would be 39, 1.9 and more, so it is not done. Marks are kept with the settings and go into a backup. No web is made anew for them.
- **How roots change** in the language: a table, see [below](#how-the-roots-of-a-language-change).
- **What answers to what** in two languages: a second language is chosen in the same window, see [there](#what-answers-to-what-in-two-languages).
- **Cognates in other languages** have a section of their own below, see [there](#words-of-one-origin-in-other-languages).
- **All webs beside each other** (`shared/elsewhere.rs`). When every web is there, their beliefs are gone over once more with what other languages say, one language after another, in the files themselves. A mark in each file keeps that from happening twice. If there is no memory for it, it waits.
- **Trees.** `related/trees/*.z`, ten sets and the table of letters, 307 KB packed.
- **Time and memory.** The webs of 1,353 dictionaries (67 languages, 1.2 GB) take 47 minutes on a Mac with ten cores, all stages together, and at most 2.9 GB. Those of 69 free ones (31 languages, 112 MB) take seven minutes on four cores of a server with 700 MB of memory free, and at most 328 MB. An emulator with Android 10 and 2 GB made those of ten dictionaries, one of them with twelve million words, anew in four minutes (120 MB), with 650 MB at most.
- **A phone has less memory than a language may need.** A web takes up to 750 bytes for each word and 45 for each fact while it is made, and 30 MB however small it is. What there is room for is asked before: the dictionaries that count most come first, and those that no longer fit stay out of the web until there is more. A language for which there is not even room for the first ones is named in the settings, and the others are made all the same. With 700 MB free all 32 languages of 69 dictionaries were made with 346 MB at most, with 1.5 GB free English out of 65 with 383. Reading a dictionary for origins takes some 14 bytes for each word and sign of it: where memory is short only the beginning and the end of its longer articles are read, and where there is not even room for that the web does without them. The largest free one, 855,000 articles, takes 280 MB with 700 MB free. With less than 400 MB free nothing is begun, and what was begun is given up until the next time. A piece of work with which the app went away five times in a row is left out until a dictionary is added or the switch is turned off and on.
- **Not done yet:** phrases and the popup. Not measured on a real phone yet.

## What is a relative

Editors name some relatives of a word, never all, and hardly ever say that two words are *not* akin. For teaching and for judging, strangers have to be known as well. So a [judge of origins](../research/shared/origins) was made for 84 languages, out of the etymologies of the English Wiktionary ([wiktextract](https://aclanthology.org/2022.lrec-1.140/)) and, where that says nothing, of the German, French, Russian and Spanish ones: of what each word is made, from what it is borrowed or inherited. Two words are

- **relatives** if they share a word of their own language or an origin that is not too far back;
- **one old root** if their origins only meet in a language that nobody has written down; these are neither right nor wrong here;
- **strangers** if the origins of both are followed to their ends and never meet;
- **not known** otherwise, and wherever there is a doubt.

Mistakes of such a judge do not show in any number: trees learn them, and are then praised for having learned them. They were found by reading pairs, and each was mended for all languages.

- **Affixes are no origins.** Wiktionary writes `curieusement` as `curieux + -ment`, and so it was akin to `passivement`. In French and Spanish every fourth relative was one of these, and the trees learned from it to believe in endings. In the same way a sign of Chinese is an origin of a Korean or Vietnamese word, but not one that stands in more than one of 125 such words (人, 的).
- **Ancestors are words, not spellings.** *Meat* and *meet* both go back to a Middle English `mete`, *bear* and *beer* to `bere`. Followed by their letters, 117 of 523 pairs of the textbook that linguists warn of were near relatives, just those that look most alike, and the trees learned to forgive them. Now each etymology of an entry is a word of its own, and which one is meant is told by what both entries say. 18 are left, most of them rightly.
- **What is half explained is open.** A part that nobody can follow, an affix without an explanation of its own, a text that names one part and forgets the other: *подписание* was a stranger to *живопись* for no better reason. Such a word is no stranger to anybody now.

Two collections that it was not made of say how good it is. [Universal Derivations](https://ufal.mff.cuni.cz/universal-derivations) has the words of one root as trees, in ten languages: of its pairs 1.2 % are strangers to the judge. [Glawinette](https://aclanthology.org/2020.lrec-1.478/) has 15,735 families of French: 61 % of its pairs are known as relatives, and of those that are known 0.1 % are called strangers.

### What the judge does not know

It is silent about half of the pairs in the lists out of free dictionaries, and about 60 to 70 of a hundred in those of the reader with the 1,353: compounds, rare words and names, whose origins nobody has written down. For a long time these were left out of all numbers, as if the web were right about them as often as about all others. It is not. In the main lists 96 of a hundred of them are right, and of the pairs with known origins 99. Among the possible ones it is 81 and 96.

Doctors call that verification bias: if only those are examined closely whose test was striking, the test looks better than it is ([Cronin and Vickers 2008](https://pmc.ncbi.nlm.nih.gov/articles/PMC2600821)). Banks know who paid back a loan only of those who got one, and what is learned from these flatters the rule by which they were picked ([Banasik and Crook 2007](https://www.pure.ed.ac.uk/ws/files/11893363/BANASIK_J_Reject_Inference_Augmentation_and_Sample_Selection.pdf), [Kozodoi et al. 2024](https://arxiv.org/html/2407.13009)). What helps is a sample of the others. So pairs are drawn out of finished lists, some for each word and each step of belief, and read one by one: 1,609 of nine languages out of free dictionaries ([`eye`](../research/shared/eye)), and 1,443 of 20 out of the reader's own. They teach the [last stage](#what-the-best-known-words-settle). 1,255 more, of other words, teach nothing ([`blind`](../research/shared/blind)). With them it is told how many of *all* words in a list are right.

The origins that teach are of 59 languages, and 10,814 other words of these judge. A language is always judged by trees that have seen neither it nor a near one (Spanish without Portuguese, Italian and Catalan).

## How it was measured

- **Dictionaries:** the 1,353 of one reader, all prepared by the app itself. For trials that anybody can repeat 287 free ones of 43 languages (FreeDict, Wiktionaries of reader.dict, WordNet, GCIDE, DPD and others), and a small collection of 69 of them (`small.tsv`), which stands for a reader with two to six dictionaries a language.
- **Pairs of words** to teach with, of 59 languages, labelled by [origins](#what-is-a-relative). A language is judged by trees that have seen neither it nor a near one. What counts is how many strangers come with half of the relatives, with 70, 85 and 95 % of them.
- **Blind lists.** 50 words of each of 25 languages that nothing was taught with, asked of the app itself: every word of the main list and of the possible ones. What origins are known of is judged by these. Of the others 773 pairs were drawn, as many of each language and of each step of belief, and read without seeing that. What they say at each belief counts for all others of that belief, apart for each language as far as the pairs tell it apart. Large knowledge graphs are judged in the same way, by drawing in steps and clusters, where nobody could read all of them ([Gao et al. 2019](https://arxiv.org/abs/1907.09657)). Intervals: words and pairs drawn again 200 times. The lists of 0.8.2 for the same words were judged with 167 more pairs, drawn and read like that. The 150 commonest words of a language and those of two letters are not asked for.
- **Lists of words with known origins** (`shown.py`): 40 words of each of 59 languages that nothing was taught with, judged by the origins alone.
- **The [textbook](../research/shared/textbook)**: what a linguist would try first.
- **The order and the first look** were taught and judged before that with what editors name as relatives: the families of [Universal Derivations 1.1](https://ufal.mff.cuni.cz/universal-derivations) (DErivBase, CatVar, Démonette, DeriNet and others), derived terms of the English Wiktionary, and 645 families of hard cases written down by hand (“ziehen: Zug Bezug …”). What they do not have was judged by eye, some 6,050 pairs.

## Results

**As a reader sees it.** The 1,353 dictionaries of one reader, prepared and asked by the app itself, and 1,250 words of 25 languages that nothing was taught with (only the [limits](#together-with-the-lists-of-082) of the lists were chosen with them); in 21 of these the lists are long enough to be counted. Of 40 in a hundred pairs the origins are known and decide, of the others what was read by eye, without knowing what the web believes ([how](#how-it-was-measured)). Means of all languages, each counted alike:

| | right in a list, of a hundred | right words in it, for each word asked |
| --- | --- | --- |
| **main list** | **97.3 (96.3 to 98.3)** | **29.2** |
| possible ones | 86.2 (83.9 to 88.3) | 8.5 |
| the lists of 0.8.2 | 94.3 (92.4 to 95.8) | 15.9 |

So there are 1.8 times as many right words as in the lists of each dictionary by itself, and of a hundred 2.7 are strangers and not 5.7.

| | main list: right (interval of 95 %) | right words | possible: right | right words | 0.8.2: right | right words |
| --- | --- | --- | --- | --- | --- | --- |
| German | 96.7 (93.3 to 98.6) | 189.3 | 80 | 34.4 | 95 | 118.2 |
| English | 94.8 (91.1 to 97.4) | 102.5 | 71 | 25.9 | 90 | 64.8 |
| Russian | 98.3 (97.1 to 99.2) | 84.2 | 92 | 24.0 | 95 | 21.7 |
| Ukrainian | 98.0 (96.5 to 99.0) | 41.1 | 90 | 12.6 | 93 | 11.0 |
| Italian | 91.3 (83.4 to 96.5) | 37.3 | 76 | 12.0 | 94 | 19.4 |
| French | 96.7 (94.4 to 98.9) | 29.6 | 85 | 10.8 | 92 | 20.8 |
| Spanish | 97.9 (96.6 to 98.9) | 24.8 | 90 | 9.1 | 94 | 16.8 |
| Dutch | 95.6 (91.6 to 98.3) | 18.7 | 80 | 5.2 | 98 | 8.7 |
| Polish | 97.8 (95.9 to 99.1) | 18.6 | 85 | 8.2 | 95 | 10.7 |
| Latin | 96.8 (93.1 to 99.0) | 11.9 | 88 | 7.1 | 94 | 9.3 |
| Norwegian | 96.7 (94.1 to 98.9) | 11.6 | 81 | 4.5 | 98 | 5.8 |
| Czech | 98.2 (96.4 to 99.2) | 11.2 | 91 | 6.6 | 95 | 4.8 |
| Greek | 95.3 (91.9 to 98.0) | 8.0 | 84 | 4.9 | 92 | 5.1 |
| Finnish | 98.7 (96.9 to 99.5) | 6.1 | 91 | 3.1 | 99 | 3.6 |
| Portuguese | 98.0 (96.7 to 99.1) | 6.1 | 89 | 4.5 | 94 | 5.0 |
| Danish | 99.2 (98.4 to 99.7) | 4.2 | 93 | 2.6 | 98 | 2.0 |
| Turkish | 98.5 (97.4 to 99.3) | 3.8 | 91 | 3.1 | 92 | 3.4 |
| Hungarian | 99.1 (97.9 to 99.8) | 1.8 | 87 | 2.7 | 98 | 1.2 |
| Bulgarian | 98.3 (96.5 to 99.3) | 1.2 | 90 | 1.7 | 92 | 0.6 |
| Swedish | 97.2 (91.6 to 99.6) | 1.1 | 89 | 1.9 | 90 | 0.6 |
| Catalan | 99.1 (97.5 to 99.8) | 0.8 | 89 | 1.0 | 94 | 0.9 |

The numbers of one language stand on 14 to 46 pairs read by eye and on 50 words, so its interval counts more than its number. Weakest are Italian, English and Greek. Most of their strangers are names (*chambers ~ chambertin*), words of science (*class ~ clastic*) and rare words that happen to have the letters of a usual one (*casi ~ casoario*).

**If only the known origins are counted** the web looks better than it is: 99.4 % of the main lists are right then (3.78 right words for each of 2,311 other words of all languages), 99.5 % of their first ten, 95.3 % of the possible ones, and 98.6 % of the lists of 0.8.2 (2.12 words). [Here](#what-the-judge-does-not-know) is why these numbers flatter. Older versions of this page named only them.

**The hard cases.** Of the [textbook](../research/shared/textbook), pairs that a linguist would try first, 1,043 akin ones and 514 strangers can be asked of these dictionaries, and 45 where the people made up an origin:

| | in the main list | in one of the lists |
| --- | --- | --- |
| akin | 26 % | 63 % |
| strangers | 4 % | 14 % |
| folk etymologies | 38 % | 60 % |

So two thirds of the relatives that hardly look like it are shown, and a quarter with the sure ones. Of the look-alikes that every introduction warns of every seventh is shown too, mostly with the possible ones, and every twenty-fifth as sure: there the web errs several times as often as in a usual list.

What the later stages are good for shows here best. When Spanish was made nothing joined `fuego` and `hoguera`; other languages lifted them to 0.91, and 0.79 was left at the end. `мочь ~ помощь` went from 0.17 to 0.90, `whole ~ heal` from nothing to 0.79. And `voie ~ voix` fell from 0.69 to 0.03, `sang ~ sans` from 0.57 to 0.03, `adapt ~ adopt` from 0.76 to 0.25, `vino ~ venir` from 0.76 to 0.03. Not all of it goes well: `casco ~ cascare` and `date ~ datte` are believed in by 0.99 to the end, and `tun ~ Tat` fell from 0.96 to 0.33: English *do*, which would speak for it, has two letters, and such words are in no web yet.

**The judge errs too.** 160 strangers out of the main lists of an older round were read by eye one after another: 106 are errors of the web, 34 are akin after all (the judge does not follow their origins far enough), and 20 share nothing but a piece that begins hundreds of words, as *auto-* and *télé-* do. So two of three that it calls strangers are strangers.

**A small collection,** as most readers have one: 69 free dictionaries, webs made with 700 MB of memory free, 640 usual words of 16 languages that nothing was taught with, and 202 pairs read blind. Of the main lists 98.3 % are right (96.7 to 99.1), with 11.1 right words for each asked, and of the possible ones 87.2 % (83.7 to 90.4), with 10.1. So a few dictionaries find less, but what they find is as sure. Words that no web can judge stand among the possible ones too, and 90 of a hundred of these are right.

**Order.** Of the words that editors name as relatives the first ten held 0.42 in five languages that had not been looked at before (Russian, Greek, Swedish, Italian, Portuguese), 0.34 in 0.8.2. The word that a word is made of comes first in 67 % instead of 45 % of the lists. Synonyms of the thesauri among the first five, mean of eleven languages: 0.29 and 0.39. All this out of the free dictionaries, with the first version of the web.

**Copies.** Seven large dictionaries put in five times: 99.7 % of the first ten stay the same (86 % if each copy had a vote). Copies of them with each article moved by one word: 92 % stay, and as many are right.

**Where it is weak.**

- Words with two lives: `leaves` belongs to `leave` and to `leaf`, and what is said of a word that is written like another one is said of both.
- Borrowed words of one old root that Latin or Greek had taken far apart before, or of two that look alike: `inhiber` and `prohiber`, `policía` and `póliza`, `préface` and `face`. Even linguists would not all sort them in the same way. French has the most of them.
- Small languages where two dictionaries know the words and none states an origin.

Vietnamese and Korean depend on dictionaries that give the signs. Out of the free ones 71 of 100 Vietnamese words asked for have a list, with 3.5 right words each, but only 19 of these words have their signs told by any of the dictionaries.

## Words of one origin in other languages

`house`: Haus, huis, hus. Below the related words stand those of other languages that have the same origin, loans among them. The [table of letters](../crates/core/src/related/abroad.rs) behind it, what else was tried and how it is judged are described in [`research/shared/abroad`](../research/shared/abroad). In short:

- **What dictionaries translate a word by** means the same, so it is enough that the letters go together. Which ones do (t ~ z, т ~ ト, ρ ~ r) was learned from pairs of translations: either both words come from one or they do not, and which of the two it is comes out of the pairs themselves. One table of 18 KB does for all languages and scripts.
- **What the word's own articles name** with the name of a language in front, “akin to Dutch *dier*, German *Tier*”, needs hardly any letters to speak for it. That also gives words of languages that nobody has a dictionary of: `night` has the Old English `niht` and the Latin `nox`. A list of translations into many languages is told from what is said of origins by how much the words in it are alike.
- **What dictionaries know** of those languages has a say. A word that they have only as a form gives way to its word (*таблица* for *таблице*). One that none of them has is not shown if they have half a million headwords of the language together; if they have less that says nothing, for a Wiktionary with a thousand Bulgarian words may well lack *авантюрист*.
- Out of 287 free dictionaries 2,128 words of 29 languages have 12,033 such relatives, and 96.2 % of the 5,448 that origins are known of are right. Out of the 1,353 of one reader 1,037 words have 4,946, and 90.7 % of 2,936 are right.

## Families as trees

`machen` → Macht → mächtig → bemächtigen. A dictionary of word formation, Tikhonov's for Russian or DeriNet for Czech, puts each word below the one that it is made of. With “As a tree” the main list of a family is shown that way, with the word itself in its place. The [code](../crates/core/src/related/nest.rs) and how it was taught: [`research/shared/nest`](../research/shared/nest).

- **Every word may be made of every other one of the list.** How likely that is, [trees](../crates/core/src/related/trees) say by forty numbers: how likely the two are akin, what they have in common, what is left over, how many dictionaries have the one and the other, and which one the articles of the other name where they tell of origins: “Bruch: zu *brechen*”. In 13 to 46 of a hundred cases some dictionary names the right one there, and hardly ever a wrong one.
- **What makes words in the language** comes out of its web: “-ung” stands where “-en” was in thousands of pairs that are surely akin, and the words with “-ung” are the rarer ones. The 2,000 changes that most pairs show are kept in the file of the web. No list of endings is needed.
- **The whole tree is chosen at once**: of all trees of the family the one that is the most likely as a whole, by the algorithm of Chu and Liu and of [Edmonds](https://nvlpubs.nist.gov/nistpubs/jres/71B/jresv71Bn4p233_A1b.pdf). [Universal Derivations](https://aclanthology.org/W19-8512.pdf) made trees of the families of its sources in the same way.
- **A word may be made of none.** “Produce” and “reduce” are of one root, and neither comes from the other: both were made of *ducere*, in Latin. So a list may show several trees one after another.
- **How often it is right.** Judged by what Wiktionary states of the words in the lists of 29 languages out of the 1,353 dictionaries, each by trees that saw neither it nor a near one: 79 of a hundred words stand below the right one, 3 more below one farther up. Best are Hungarian (93), Dutch, Finnish and Afrikaans (91), Norwegian (89), Swedish and Danish (88) and German (87); French has 81, English 78, Russian 77. Worst are Arabic (59), where a word goes back to a root rather than to another word, and Czech (65), where one verb has ten others beside it with other beginnings and endings. Of the words that are made of no other one of the list 61 in a hundred stand by themselves.

## How the roots of a language change

Linguists write the changes of a language down as a table: umlaut and ablaut in a German grammar, к ~ ч and г ~ ж in a Russian one. The web has all it takes for one: it knows which words are of one root, and the laws show where the root stands in them. So the app makes such a table out of the dictionaries of the reader when somebody asks for it (“Alternations” at the words of one root): each vowel and each group of consonants that turns into another one, how many roots do that, and the words. Nothing of it is kept in a file, and no list of changes is in the app. Out of free dictionaries, the best known changes of some languages with the number of their roots:

| Language | Vowels of the root | Consonants after them |
| --- | --- | --- |
| German | a ~ ä 138 (*Sprache ~ Gespräch*), u ~ ü 87 (*Kuchen ~ Küche*), o ~ ö 63, a ~ e 28, au ~ äu 21, ei ~ i 14 | ss ~ ß 11 (*schloss ~ schließen*), f ~ ff 6 (*Greif ~ griff*), t ~ tt 5, ch ~ ck 3, mm ~ mml 3, mp ~ mpf 3 |
| Russian | а ~ о 16 (*тварь ~ творить*), е ~ о 14 (*нести ~ носить*), е ~ и 13, о ~ у 11, а ~ е 6, о ~ ы 6 | к ~ ч 38 (*знак ~ назначать*), г ~ ж 21 (*круг ~ окружность*), х ~ ш 15, ст ~ щ 11, т ~ щ 11, д ~ жд 10 |
| Czech | a ~ á 78 (*pravý ~ právo*), i ~ í 24 (*lžička ~ lžíce*), y ~ ý 14, í ~ ě 14, o ~ ů 12, ou ~ u 12 | h ~ ž 12 (*sluha ~ sloužit*), s ~ š 11 (*směs ~ směšný*), d ~ z 10, r ~ ř 10, ch ~ š 9, z ~ ž 9 |
| Polish | o ~ ó 48 (*lody ~ lód*), ia ~ ie 9 (*rozdział ~ dzielić*), a ~ o 8, a ~ ó 5, e ~ ę 4, a ~ e 3 | cz ~ k 16 (*płacz ~ płakać*), l ~ ł 16 (*bezsilny ~ siła*), c ~ ć 13, n ~ ń 12, c ~ t 11, d ~ dz 8 |
| Latin | a ~ e 10 (*scando ~ escendo*), e ~ i 9 (*feci ~ afficio*), a ~ i 4, o ~ u 3, u ~ y 3 | d ~ s 12 (*claudere ~ clausus*), ct ~ x 10 (*fructus ~ frux*), c ~ x 7, ct ~ g 6, g ~ x 6, nd ~ ns 6 |
| French | è ~ é 21 (*règle ~ régler*), e ~ é 8 (*procession ~ procéder*), a ~ ai 7, e ~ è 7, a ~ â 6, e ~ i 5 | ndr ~ nt 9 (*peindre ~ peintre*), r ~ s 6 (*luire ~ luisant*), c ~ ç 5, gn ~ n 5, r ~ rc 5, s ~ x 5 |
| English | a ~ e 18 (*tale ~ tell*), i ~ o 15 (*abide ~ abode*), a ~ o 14, a ~ ea 13, e ~ ea 13, i ~ u 13 | f ~ v 13 (*belief ~ believe*), ck ~ k 10 (*pick ~ pike*), nc ~ nt 9, l ~ ll 8, ch ~ k 6, d ~ s 6 |
| Spanish | o ~ ue 18 (*acordar ~ acuerdo*), o ~ u 10 (*fondo ~ profundidad*), e ~ ie 5, e ~ i 3 | c ~ z 9 (*cruce ~ cruz*), nc ~ nz 4 (*lance ~ lanzar*), s ~ st 3 |
| Greek | ε ~ ο 4 (*καταστρεπτικός ~ επιστροφή*) | ζ ~ σμ 10 (*ασπάζομαι ~ ασπασμός*), σμ ~ στ 5 (*αθεϊσμός ~ αθεϊστικός*), κτ ~ ξ 4, δ ~ τ 3, ζ ~ σ 3, ζ ~ στ 3 |
| Swedish | a ~ ä 65 (*kamp ~ kämpa*), o ~ ö 31 (*blod ~ blöda*), ä ~ å 20, a ~ å 17, u ~ y 8, i ~ ä 6 | m ~ mm 7 (*hamra ~ hammare*), ck ~ k 5 (*kocka ~ koka*), mm ~ mn 5, t ~ tt 4, g ~ gl 3 |

- **Which words** ([`web/grades.rs`](../crates/core/src/related/web/grades.rs)). The 6,000 best known words of a language are gone through with those relatives that are among the 60,000 best known and believed to be akin by .9 or more. Forms are left out, and words that only marks tell apart, and what the reader has [parted](#in-the-app).
- **As dictionaries write them.** The web has words without marks, and there nothing changes between `Hof` and `höflich`. So the eight largest of the dictionaries are asked how they write these words. A mark that hardly ever stands twice in a word of the language (in one of fifty that have it) tells the stress and is no change. That holds for Greek, Spanish and Italian, and not for French or Czech.
- **A root counts once**, however many words it has. Two pairs are of one root if a word of the one is of the same family as one of the other, or if what stays the same of the root is the same in both.
- **What is no root is left out.** `ποίημα` and `ποιητής` show no change of μ into τ: among their relatives many letters stand there, and usual endings begin with them. `вечный` shows к ~ ч and not к ~ чн, because “ный” is an ending and к ~ ч has more roots. `забрать` and `разобрать`, `ondergaan` and `doorgaan` only change what stands before their root, and `Zeitalter` and `Zeitung` have a word in common that is not where the change is. Each of these is told by the endings, the beginnings and the relatives that the web knows.
- **At least three roots** have to show a change.
- **How much of it is right.** 250 pairs of 12 languages were drawn at random and read by eye: of 155 that are believed in by .95 or more, as the words of a main list are, 90 of a hundred were right, and of those below 77. So the sure ones stand first in an open line, and the others under “Possibly related”. Without these *foot ~ feet* would be missing in English, and *ą ~ ę* in Polish. Most of the wrong ones are pairs of short words that differ in a vowel, in languages with few dictionaries (*spade ~ späda* in Swedish). Finnish and Hungarian have too few free ones for a table.
- **Time.** 0.1 to 1.2 seconds on four cores of a server, when somebody asks. Not measured on a phone yet.

## What answers to what in two languages

*Zunge ~ tongue, zehn ~ ten, zwei ~ two*: where a German root begins with z, the English one begins with t. Rows like this are what the comparative method stands on. Two words of two languages are of one origin if their sounds answer to each other as they do in many other words, however little they look alike; *haben* and *habere* look alike, but a German h answers to a Latin c (*hundert ~ centum*), so they are strangers. Linguists gather such rows by hand. The app makes them out of the reader's dictionaries when a second language is chosen under “Alternations”: what stands before the vowel of a root, that vowel, and what stands behind it, each with the number of roots that show it, out of all that have the same letters there. Some rows of free dictionaries:

| Languages | Before the vowel of the root | The vowel | Behind it |
| --- | --- | --- | --- |
| German and English | k ~ ch 16 of 189 (*Käse ~ cheese*), t ~ d 13 of 175 (*tanzen ~ dance*), z ~ t 13 of 56 (*Zunge ~ tongue*), pf ~ p 12 of 12 (*Pfeffer ~ pepper*), d ~ th 11 of 103 (*Durst ~ thirst*) | ei ~ i 30 (*Wein ~ wine*), o ~ u 27 (*Sonne ~ sun*), u ~ o 21 (*Mutter ~ mother*) | t ~ d 43 (*Wort ~ word*), z ~ t 25 (*Salz ~ salt*), ch ~ k 22 (*Milch ~ milk*), b ~ v 20 (*Silber ~ silver*), f ~ p 17 (*reif ~ ripe*), ch ~ gh 15 (*Licht ~ light*) |
| Spanish and Italian | h ~ ∅ 44 of 65 (*huevo ~ uovo*), h ~ f 23 of 65 (*hilo ~ filo*), j ~ g 22 of 24 (*joven ~ giovane*), pl ~ p 9 of 9 (*plaza ~ piazza*) | u ~ o 47 (*mundo ~ mondo*), ie ~ e 31 (*tiempo ~ tempo*), ue ~ o 25 (*puente ~ ponte*), ue ~ uo 9 (*bueno ~ buono*) | d ~ t 26 (*red ~ rete*), ct ~ tt 22 of 23 (*doctor ~ dottore*), b ~ p 13 (*saber ~ sapere*), x ~ ss 12 (*próximo ~ prossimo*) |
| Russian and Polish | р ~ rz 71 (*река ~ rzeka*), л ~ ł 57 (*лук ~ łuk*), г ~ h 41 (*герб ~ herb*), с ~ ś 27 (*снег ~ śnieg*), т ~ c 15 (*тихий ~ cichy*) | е ~ ie 89 (*снег ~ śnieg*), о ~ ó 50 (*стол ~ stół*), у ~ ę 26 (*пружина ~ sprężyna*), е ~ ia 23 (*сено ~ siano*) | л ~ ł 90 (*масло ~ masło*), с ~ ś 40 (*гость ~ gość*), р ~ rz 30 (*море ~ morze*), т ~ c 27 (*платить ~ płacić*), д ~ dz 23 (*видеть ~ widzieć*) |
| German and Swedish | w ~ v 87 (*warm ~ varm*), d ~ t 19 (*Durst ~ törst*), pf ~ p 17 (*Pfanne ~ panna*), t ~ d 16 (*Tag ~ dag*), z ~ t 16 (*Zunge ~ tunga*) | ei ~ i 58 (*mein ~ min*), ei ~ e 42 (*Stein ~ sten*), au ~ u 38 (*Maus ~ mus*), ü ~ y 34 (*Sünde ~ synd*), o ~ ö 29 (*Brot ~ bröd*) | ch ~ k 107 (*Buch ~ bok*), t ~ d 52 (*rot ~ röd*), b ~ v 47 (*Leber ~ lever*), f ~ p 24 (*Kupfer ~ koppar*) |
| Latin and Spanish | f ~ h 16 (*farina ~ harina*), ph ~ f 7, th ~ t 7 | u ~ o 39 (*surdus ~ sordo*), i ~ e 28 (*lingua ~ lengua*), e ~ ie 18 (*terra ~ tierra*), o ~ ue 13 (*porcus ~ puerco*) | |
| Greek and English | ∅ ~ h 53, where Greek wrote a breathing once (*άρπα ~ harp*), β ~ v 30 (*βίλα ~ villa*), φ ~ ph 18, χ ~ h 17 | ου ~ ou 19, ο ~ u 19 (*βολβός ~ bulb*), υ ~ u 15 (*κύβος ~ cube*) | γ ~ n 27 (*άγγελος ~ angel*), β ~ v 26 (*σκλάβος ~ slave*), τ ~ d 25 |

Grimm's law, the High German consonant shift and the palatals of Polish stand there without anybody having told the app of them. A table has several layers, as languages do: *Tal ~ dale* was inherited by both, *Zement ~ cement* was borrowed by both, and how often a letter goes the one way and how often the other is seen in the numbers.

- **Words of one meaning** ([`shared/sounds.rs`](../crates/core/src/engine/related/shared/sounds.rs)). The 20,000 best known words of either language that dictionaries translate by one another. Most readers have no dictionary between just these two, but several that lead from both to a third one: *llave* and *chiave* are both *ключ*. The two third languages with the most to say are taken as well.
- **Which letters go together** ([`related/sounds.rs`](../crates/core/src/related/sounds.rs)) is learned from these pairs alone. Those come first whose letters go together as they do in any two languages, by the [table for cognates](../research/shared/abroad). Each of them is laid side by side in every way there is, up to four letters with up to four; each way counts as much as is known of its parts; and what comes of that is known in the next round. Letters are fitted to sounds like that ([Jiampojamarn, Kondrak and Sherif 2007](https://aclanthology.org/N07-1047/)), and [Kondrak 2003](https://webdocs.cs.ualberta.ca/~kondrak/papers/cic03.pdf) found sound correspondences with a method made for finding translations: of those that Bloomfield had written down for Fox and Menomini, 23 of which its list of words could show, it found 21, though only a fifth of the pairs were cognates. After one round of that the pairs are chosen anew, and more rounds bring nothing.
- **Which of them are of one origin** is asked of trees with eleven numbers: what the letters of any two languages say, what those of just these two say, of the whole words and of their roots, how many dictionaries have them for one another, how long they are, and whether either of them has a better partner: *zwei* could be *way* if there were no *two*. They were taught on 443 pairs of languages out of the dictionaries of the reader and the free ones, 1.4 million pairs with known origins, a pair of languages always judged by trees that have seen nothing of its branches.

| words of one meaning in two languages | in the right order (0.5 is chance) | of those of one origin, found where 90 of a hundred are right |
| --- | --- | --- |
| all: letters of any two languages, and how many dictionaries | 0.907 | 54 % |
| and the letters of just these two, and the partners | **0.917** | **57 %** |
| those whose letters say little: as above | 0.846 | 1 % |
| and the letters of just these two, and the partners | **0.862** | **14 %** |

(The 1,353 dictionaries of one reader. With the free ones 0.930 and 0.940; where the letters say little 0.865 and 0.884, and 13 and 24 % are found.) The second half is what the method is for: words that nobody would take for cognates by their looks.

- **A root counts once.** Roots are told as in the table of [one language](#how-the-roots-of-a-language-change), and a row needs three of them. Compounds are left out. What one script has most often for a letter of the other one (*б ~ b*) is folded away: that is spelling.
- **How much of it is right.** 22 tables out of the reader's dictionaries have 21,700 pairs of words. Of 42 in a hundred the origins are known, and 242 of the others were read by eye. So 93 of a hundred are right (92 to 95), of those that the app calls sure 98 (96 to 99), and of the others, which stand under “Possibly”, 80 (76 to 84).
- **Time.** 0.3 to 4.3 seconds on a Mac, with 420 MB at most for German and English out of all 1,353 dictionaries. Not measured on a phone yet.
- **Not for every pair.** Languages that have nothing in common, neither roots nor many loans, give an empty table or a few rows of loans: German and Turkish have *z ~ ç* (*Zement ~ çimento*). Chinese and Japanese are left out, as their signs do not show sounds.

## How to repeat it

All scripts are in [`research/shared`](../research/shared). On the reader's own computer, out of his own dictionaries:

- [`whole.sh`](../research/shared/whole.sh) teaches all trees anew, in the order in which they depend on each other, makes the webs with them and has them judged: `whole.sh <name> looks webs abroad few settling judge`. For 1,353 dictionaries that takes three and a half hours on a Mac with ten cores; the webs alone take 47 minutes. It calls [`deep/round.sh`](../research/shared/deep/round.sh) for the looks at single pairs and families, [`elsewhere/round.sh`](../research/shared/elsewhere/round.sh) for what other languages say, and [`webs/round.sh`](../research/shared/webs/round.sh) for the last stage and the question.
- [`sounds/round.sh`](../research/shared/sounds/round.sh) does the same for what answers to what in two languages, in eleven minutes.
- [`blind`](../research/shared/blind) draws the words and pairs to be read by eye, and counts what comes of it. Its `small.tsv` has all that is needed to repeat that for the free dictionaries.
- `FREE=700` in the environment makes the program believe that so many MB of memory are free, as on a phone.

The lists of origins that all of these ask for are made by [`origins`](../research/shared/origins) out of six Wiktionaries. `anew.sh` prepares the dictionaries. `linguists.py` turns the English Wiktionary and Universal Derivations into families; those out of Wiktionary alone are in [`lists`](../research/shared/lists), and teach as well as all together. `eye` has the pairs judged by eye, `hard` the hard families.

`teach.cpp` teaches the order, `deep/teach.cpp`, `elsewhere/teach.cpp`, `webs/teach.cpp` and `sounds/teach.cpp` all others; they need nothing but a compiler ([`trees.hpp`](../research/shared/trees.hpp): boosting by histograms with constraints, right as often as LightGBM and scikit-learn with the same numbers). `gold.cpp` says of pairs whether they are akin, and judges webs and lists.

`harm.sh` and `cost.sh` are the trials with copies, with a dictionary out of step, and for time and memory, `why.sh` looks for what sets two collections apart, `orders.py` compares other orders of the same lists. With `--why` the program also writes for the first relatives and synonyms of each word what other languages say for them. No list of linguists goes into the app, only the trees.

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
- A third look, at what the rows of the second one teach: 15.6 % strangers instead of 16.8 with 85 % of the relatives (40 languages), and the question comes nearly as far by itself through third words, for half as much time again.
- Larger or smaller trees for the other look: 240 with 31, 24 or 15 leaves, or 120 with 24, all within 0.8 points of each other.
- The order with more numbers of the first look (.467 → .475), and which article names a relative, and how many do: that one of them does is all that counts.

- At most so many dictionaries for a language, those of the greatest worth (weight times facts, each further one of the same other language counting for less; knob `sources`). Out of 1,297 dictionaries, six languages, without a limit and with 150, 80 and 40: first ten 0.503, 0.502, 0.501, 0.501; hard families among the first forty 0.648, 0.647, 0.650, 0.635. With 40 `Zug` comes to place 19 at `ziehen`, `Gesang` does not come at all. Times could not be compared, the Mac was busy.
- Trees taught on two halves, both asked: not better than one set. Nor are five sets of trees that each see only a part of the pairs and of the numbers, drawn by chance: 2.3, 6.4, 13.8 and 25.5 % strangers after the other look instead of 2.5, 6.2, 14.2 and 26.3 (free dictionaries), for five times the trees. [Friedman 2002](https://cafri-labs.github.io/lab-manual/papers/gbm_2.pdf) gained a tenth that way with 500 examples and half of that with 5,000; here there are hundreds of thousands, and the last stage, which has the fewest, gains nothing either.
- Words as bridges. “Leaves” is a form of “leaf” and of “leave”, so whichever family it is in has much in common with the other one, and all of it hangs on this one word. Which part of what two families share a single word has, for the dictionaries and for the rows, told the trees nothing new (12 languages, 14.6 and 14.4 % strangers among as many as hold 85 % of the relatives). What helps against such words is that known ones with nothing in common hold families apart, and origins.
- The whole chain of origins. Dictionaries state where a word comes from and where that comes from, so chains were followed through all books to their ends, and two that end in different roots spoke against a pair (six languages, strangers among as many as hold 85 % of the relatives: 15.8 % instead of 16.0, among as many as hold 70 % the same). Akin words are often given different forms of one root (`completere` and `competitum`), and synonyms are taken for origins: of the pairs that the web believes in by 0.8 to 0.95 and whose chains contradict each other 64 % are akin after all in English and 85 % in German.
- A list “alike, but not akin” beside the relatives, of 900 words of German, English and French. With a belief below 0.05 there are only 54 such pairs, 90 % of them strangers in truth; without a limit 68 to 84 %. A linguist would trust neither.
- Known words with nothing in common that hold wide families apart too, not only close ones: 15.3 % strangers instead of 14.7 among as many as hold 85 % of the relatives. The wide ones are there for what no dictionary connects any more, as `fahren` and `Gefahr`.

- Trust in each book by what all else says of the pairs that it joins. Over whole books that is a good measure: where the web believes little of the pairs of a book few of them are right, and where it believes much most are (rank correlation .81, 758 books of the reader). That is how sources on the web are [told apart without knowing the truth](https://arxiv.org/abs/1502.03519). But what it tells is how alike the words are that the book joins, and that is known of each pair anyway. For the pairs in question, those that do not look alike, books weighed like that were a worse witness than what stands around the word in the article (.63 and .68).
- The signs of origins taught a second time, with what the web believes of the pairs instead of the likeness of their letters: as good, and not better (.623 and .643 for words that do not look alike).
- How many books name a word, which part of those that could, at which place in the article, and whether both articles name each other: all of it says less than the surest sign alone, and nothing beside it (.50 to .54 and .68).
- The origins of a family by its surest member instead of by all of them, how alike the letters of two stated origins are, and what one and the same book says of both words: no better.
- More weight for pairs that many dictionaries have, while the other look or the last stage are taught, and for the last stage also which place both words have among all of the language.
- How rare a word is. It seemed to explain most of the errors that are left, for these are names and rare words. But with the same belief pairs with a rare word are right as often as the others (639,000 pairs of known origin and 596 that were read by eye), so the web knows already what it does not know.
- Words that are spelled like a form of the other one, as `сорок` (forty) is like one of `сорока` (a magpie). They are the first that one thinks of, but of 580 such pairs as many are right at each belief as of the others.
- How many other roots have the same consonants around their vowel, as *b…t* has *bat, bit, but, boat* beside *bet* and *kn…t* hardly any beside *knot*. By itself that tells relatives from strangers in German (0.78, where 0.5 is chance), hardly in 14 other languages (0.32 to 0.63), and nothing beside what the web believes already.
- A root that changes in a regular way as one piece that two words have in common, *flieg* and *flug* as if they were written alike, with all that is counted for common pieces: how many words have it, what stands around it, whether words begin with it. Of pairs whose origins are known it puts 0.863 instead of 0.855 in the right order where the numbers change at all (one pair in sixty), but nothing in the [textbook](#letters-are-laid-aside) (0.722 and 0.722 of 1,091 pairs by trees of other languages). The change itself says it all already.
- Whether a likeness in another language is the same accident once more. *Series* and *serious* are *série* and *sérieux* in French, as alike there as at home, and that says little; *hombre* and *hombro* became *homme* and *humérus*. Six more numbers told the [look abroad](#what-became-of-them-elsewhere) in how many languages the relatives are less alike than at home and still akin, and where dictionaries state it. Of pairs read by eye 1 to 6 % fewer were strangers, of those with known origins 1 %, for a byte more with every relative.
- The look abroad taught with pairs read by eye beside those of known origins, as the last stage is: more strangers among both.
- Two families for words that are two, as *bear* is. The relatives of 213 words of five languages, most of them such, were put into groups by what the web believes of each two of them: *bearish* and *born* stayed together, and *Haustür* got a group for each of its halves. Which of the two a relative goes with only the dictionaries could say that number them.

## Phrases

Readers ask for `put up with` at `tolerate`. The web takes single headwords only, so there are none in it. With phrases as headwords and texts, by the same count of languages (Python, free dictionaries, not in the program, not measured in time or room): `tolerate` → `put up with` (14 languages), `postpone` → `put off` (15), `cancel` → `call off` (5), `investigate` → `look into` (5), `sterben` → `ums Leben kommen` (3). With three languages or more 9,587 English words have at least one. Of 71 such pairs of words picked at random some 7 were wrong and 11 only another spelling (`sickbay`, `sick bay`). They would stand in a group of their own.

## What else the web is good for

- **Senses.** Relatives share different translations with the word: “Strauß” with those of “ostrich” or those of “bouquet”. With a large bilingual dictionary about 40 % of the relatives get a sense.
- **Language of a dictionary:** its words tell it. Right for 263 of 267 dictionaries. And it tells when one dictionary has two (see 0).
- **Copies:** which dictionaries are editions of one another.
- **Search by translation** in all dictionaries at once, and synonyms by common translations, with the files that keep the texts.

## What others have done

What came of the literature is named where it is used. Beside that, those who asked the same questions, and what they say to them:

- **Which words of several languages are cognates.** [List 2012](https://aclanthology.org/W12-0216/) (LexStat) scores sounds for each two languages by how regularly they meet, against what shuffled lists would give; [List 2019](https://aclanthology.org/J19-1004/) looks for the patterns of whole groups of languages. [St Arnaud, Beck and Kondrak 2017](https://aclanthology.org/D17-1267/) do it with dictionaries of related languages, by letters, meanings and regular correspondences together, and then sort the words into sets. [CogNet](https://aclanthology.org/P19-1302/) follows stated etymologies. [Mackay and Kondrak 2005](https://aclanthology.org/W05-0606/) and [Jäger 2025](https://arxiv.org/abs/2507.03005) lay words side by side with the model that is used here for letters. [Uban and others 2026](https://aclanthology.org/2026.findings-emnlp.1916/) tell cognates of five Romance languages from words that are merely written alike, right in up to 96 of a hundred cases. What helps them most is meaning (vectors of sentences), above all with short words, as translations do here.
- **Who decides.** Historical linguists call it computer-assisted rather than computational: programs do the tedious part, and the expert, who sees what speaks for each pair, has the last word ([List 2017](https://aclanthology.org/E17-3003/)). So the app shows its reasons, and what it believes can be corrected.
- **Whether it could be chance.** That two languages are akin at all is tested on lists of basic words, lately by [Akavarapu and Bhattacharya 2024](https://arxiv.org/abs/2404.00284) with what biologists use for genes. Here the question is asked for families of words inside a language: how often families of that size have so much in common by chance.
- **Families of words inside a language.** [Luo, Narasimhan and Barzilay 2017](https://aclanthology.org/Q17-1025/) learn them as trees out of lists of words and vectors of meaning, with a prize for few affixes and tight families. [Lango, Ševčíková and Žabokrtský 2018](https://aclanthology.org/L18-1291/) find patterns of affixes and let a model that was taught on some judged pairs choose the word that each comes from. Both see one list of words; that dozens of dictionaries translate the words is used by neither. For German, [Zeller, Šnajder and Padó 2013](https://aclanthology.org/P13-1118/) wrote 158 rules out of grammars (DErivBase): 83 of a hundred of its pairs are right, it has 71 of a hundred of those that there are, and two thirds of the wrong ones are look-alikes, *Morse* and *Mörser*. A year later they [sorted out](https://aclanthology.org/C14-1163/) what is not akin in meaning, by what stands around the words in 880 million words of text and by how far each rule can be trusted: 86 right of a hundred instead of 73, and 94 of a hundred right ones stay.
