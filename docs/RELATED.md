# How notadict finds related words

**English** | [Русский](RELATED.ru.md)

notadict has no built-in thesaurus, no list of prefixes and no tables of word formation. Everything in the “Related” panel is found in your own dictionaries, on your device, without the internet.

This page describes version 0.8.2. The code: [reading an article](../crates/core/src/related.rs), [word families](../crates/core/src/related/family.rs), [putting the answer together](../crates/core/src/engine/related.rs).

## What the panel shows

Words are sorted into groups. Each group has its own source, and empty groups are hidden.

| Group | Where the words come from |
|---|---|
| Synonyms, antonyms, similar meaning | Labels in the article (“Syn.”, “ant.”), markup, and definitions such as “same as” |
| Same translation | Translations compared across the whole bilingual dictionary |
| Broader, narrower, parts, whole | Labels and definitions: “a kind of bread” |
| Word family | The dictionary's list of headwords, checked against its articles |
| Phrases | Headwords of several words that contain this one |
| Same topic | Topics given by the dictionary itself |
| In the same article, see also, links in this article | A shared article, cross-references, all other links |

One rule applies to every group: a word is shown only if it is a headword of the same dictionary, so tapping it always opens an article. The second rule is that an empty group is better than a group with a wrong word in it.

For example, here is “bright” in WordNet. The words are on the left; on the right is the article whose labels supplied some of them.

<img src="images/related.webp" width="320" alt="Related words beside the article for bright in WordNet">

## Overview

Each dictionary is read once, which leaves two files: its patterns of word formation and the links between its articles. When you open a word, the app combines them with what the article itself says.

```mermaid
flowchart TD
  subgraph once["Prepared once for each dictionary"]
    heads["List of headwords"] --> rules["<b>Patterns</b><br>beginnings and endings<br>common in this dictionary"]
    all["All articles"] --> ties["<b>File of links</b><br>which article names<br>which word, and<br>its translations"]
  end
  open["The open article"]
  rules --> family["<b>Word family</b><br>doubtful pairs are checked<br>against their articles"]
  ties --> others["<b>Words from other articles</b><br>links in the other direction<br>and the same translation"]
  open --> own["<b>Words from the article itself</b><br>labels, markup,<br>definitions, links"]
  family --> check{"Is it a headword<br>of the same dictionary?"}
  others --> check
  own --> check
  check -- yes --> panel["<b>Groups in the panel</b>"]
  check -- no --> drop["The word is dropped"]
```

## Reading an article

Whatever the file format, dictionaries state relations between words in only a few ways:

- **Markup.** The class of an HTML element or the type of an XDXF reference says outright that a word is a synonym.
- **A label in the line.** “Synonyms: glad, merry”, “см. радость” (“see joy”).
- **A label on a line of its own,** with lists under it up to the next label.
- **A set phrase in a definition.** “Called also”, “opposed to”, “a kind of”.
- **A plain list of words** where there is nothing else.

These labels, the names of parts of speech and the set phrases are kept in [one table](../crates/core/src/related/labels.rs) covering many languages. It describes how dictionary editors write, not how a language works. If a dictionary labels its synonyms differently, the label has to be added there. Apart from this table, the code contains only a few small lists: articles such as “der” and “the”, abbreviations such as “smb” and “etw”, and the vowels of various alphabets.

The difficulty is that a label and an ordinary word look the same. Most of the work went into cases like these:

| In the article | The trap | The solution |
|---|---|---|
| “ant.” | The label “antonym”, or an insect | A label counts only where a label can stand |
| “a kind of bread” and “a breed of large and powerful dogs” | The set phrase may be followed by a word or by a description | The word is taken if it is a link, or if the whole piece consists of headwords |
| “a spider”, “с трудом” | They begin like the grammar labels “a.” and “с.” | Among translations these are ordinary words |
| “Physik, Medizin: Dichte” | A list of subject fields looks like translations | A list before a colon doesn't count as a translation by itself |
| “Emerald green, called also Paris green” under “green” | “Green” would get a synonym that isn't its own | What is said about a phrase stays with the phrase |
| “chanteur”, and below it “jemand, der singt” (“someone who sings”) | An explanation looks like a translation | A sample of articles shows whether the dictionary has this habit |

The last row shows a general approach. Before reading a dictionary, the app looks at articles from different parts of it and learns its habits: whether it is monolingual or bilingual, whether it breaks lines in the middle of words, and which words appear in so many articles that they mean nothing.

## What other articles say

An article doesn't know everything about its own word. If “glad” lists “joyful” as a synonym but the article for “joyful” doesn't mention it, the link should still work both ways. So the whole dictionary is read once, and for every word that is named, the app records which articles name it. The relation is reversed along the way: “a poodle is a kind of dog” puts “poodle” under “Narrower” for “dog”.

**Same translation.** Translations in bilingual dictionaries are recorded in the same way. In an English–Russian dictionary both “happy” and “lucky” are translated as “счастливый”, so they meet in the panel under that translation. Several limits keep the group useful:

- A rare shared translation counts for more than a common one. A translation shared by more than 120 words is ignored.
- The first translations in an article count for more than the last.
- If the parts of speech are given and differ, the words aren't matched: an adverb won't appear beside an adjective.
- German “schon” and “schön” remain different words, even though search treats them alike.

These words aren't called synonyms, because sharing a translation doesn't make them interchangeable. That is why the group has its own name and shows which translation is shared.

## Word families: the dictionary teaches the app

The app doesn't know that “-ness” is a suffix or that “un-” is a prefix. It works this out from the list of headwords, separately for each dictionary. This is why the group also works for languages nobody planned for. The [tests](../crates/core/tests/related.rs) check it on an invented language.

### 1. Find the patterns

If a dictionary has “happy” and “happiness”, “lazy” and “laziness”, “empty” and “emptiness”, then “y” and “iness” alternate after a shared stem. The app counts such pairs of endings. It also counts beginnings that leave another headword when removed: “un-” and “happy”.

### 2. Tell a pattern from chance

Common endings also meet by accident. So the app compares how often a pair occurs with how often it would occur by chance. Short and long stems are counted separately: three shared letters are a coincidence far more often than six.

These numbers add up to a score for how likely two words are to be related. The weight of each factor is set in the code and is the same for all languages. The weights were fitted on lists of derived words from Wiktionary in 16 languages. Each language was judged by the weights obtained from the others, so that they wouldn't be tuned to a single one.

### 3. Look for a closer relative

By its letters, “scarcity” splits into “scar” and “city”. But the dictionary also has “scarce”, which is closer, so “scarcity” doesn't appear under “city”. For compounds the app also finds the joining letters: “Klasse”, “n”, “Raum”.

### 4. Ask the articles

When letters aren't enough, the articles of both words decide. Two things count as evidence:

- the beginning of one article names the other word;
- the translations are alike: Russian “ужас” (“horror”) and “ужасный” (“horrible”) as translations support each other.

If the articles say nothing, the letters have to be more convincing.

### 5. Go one step further

“Unhappiness” is related to “happy” through “happiness”. The second step is taken only if both are reliable.

### Three cases that needed their own solution

**Short prefixes.** So many German words begin with “an” that it proves nothing by itself, and “ankommen” was missing under “kommen”. Now, if a word clearly takes three prefixes, others that are common in the same dictionary are added too.

**A different vowel in the root.** By letters alone, “befinden” and “Befund” can't be told from a chance resemblance. The app changes the vowel in the root and looks for matching headwords, but shows them only if the articles confirm the link. This is what the German reader.dict dictionary gave:

> **befinden:** Befindlichkeit, befindlich, finden, befunden, Befund, Wohlbefinden

That list was made with version 0.8.1. Since 0.8.2 there are two more ways to confirm such a pair: the dictionary connects “finden” and “Fund”, or it mentions “Befund” further down in the article. The search also works from both ends more often: if “Griff” is found for “greifen”, “greifen” is found for “Griff”.

**Other prefixes on the same root.** “Befinden” and “erfinden” share “finden”. The app takes the prefix off, looks up the word that remains, and shows its other relatives under it.

## Several dictionaries at once

By default, the side panel joins the answers of all dictionaries that have the word. Each dictionary is still asked separately, by the rules above, and a word appears only once among the words of similar meaning and once in the word family. Words that more dictionaries agree on come first. In word families, a high place in a single dictionary counts too: otherwise “brechen”, which only one dictionary may link to “Bruch”, would end up below dozens of compounds.

## Word forms

A form gets the list of its main word: “Hauses” leads to “Haus”. How the app learns about forms depends on the dictionary:

- **StarDict** can keep forms separately, in a `.syn` file.
- **Dictionaries made from wikis** have a page for each form: “genitive singular of…”. The app learns what such pages look like from the dictionary itself before reading all of it.
- **Some dictionaries** list every form as an ordinary word, and word families get lost among them. Hunspell files help here if you have added them: forms are left out when they make up about half of the list.
- **Irregular forms** such as “fand” get the family of “finden” if the Hunspell file links the two.

## Why it's fast

The heavy work is done once, while the dictionary is being prepared. After that an answer takes milliseconds. These are measurements of version 0.8.0 on a Mac; everything takes longer on a phone:

| Dictionary | Headwords | Preparation | Half of the answers within | 9 out of 10 within |
|---|---|---|---|---|
| Cambridge, LSD | 65,000 | 1.7 s | 1.4 ms | 5 ms |
| Oxford 10, MDX | 85,000 | 2 s | 1 ms | 4 ms |
| German Wiktionary, Slob | 1.2 million | 51 s | 14 ms | 23 ms |
| Russian with all forms, StarDict | 4.4 million | 6.1 s | 2.4 ms | 5 ms |
| Pali, MDX | 12 million | 56 s | 1.9 ms | 5 ms |

- **A link takes eight bytes.** Instead of the text, the app stores its hash, the number of the headword and a short note. The file of links isn't loaded into memory: a lookup needs two or three small reads in each of its parts.
- **Articles are read on several threads,** with one core left free for you.
- **Preparation stays out of the way.** It starts only when you open “Related” or turn it on in the list of dictionaries, and it pauses when you touch the screen. Interrupted work resumes where it stopped. The largest dictionaries take minutes on slow phones.
- **The list doesn't jump.** While a dictionary is still being read, new words wait behind a number next to the group's name or appear further down.

## How it was tested

The main tool was comparing results before and after each change on real dictionaries. A change that helps German can easily break French, and a couple of examples won't show it.

- **Comparison.** 9.7 million links from 85 free dictionaries were compared before and after every change to how articles are read. About 40 more dictionaries were checked on a Mac.
- **Reading by eye.** The panel was printed for thousands of random words, and the differences were reviewed by hand.
- **Lists made by people.** In 22 dictionaries, word families were compared with lists compiled by people: 72 to 94% of the words shown were correct.
- **Damage.** 8 million deliberately damaged articles and 1,340 damaged dictionaries caused no crashes or hangs. A later run of the same test found one arithmetic error, which has been fixed.

### What was rejected

| Idea | Why not |
|---|---|
| Finding the main word by Hunspell rules alone | “Montage” became a form of “Montag” |
| Hiding all forms in all dictionaries | “Gewöhnung” and “kindness” disappeared with them |
| Trusting letters when the vowel changes | There were far more chance pairs than real ones |
| Calling words with a shared translation synonyms | Such words can't always replace each other |

## What doesn't work yet

- **Chance resemblance.** Now and then a word appears that is similar only in its letters: “ordeal” and “orderly”, “Fund” and “Fundament”.
- **Small dictionaries.** They have too few words to reveal patterns and too few articles to confirm a guess, so the word family may stay empty.
- **Short words.** Words of fewer than three characters aren't analysed, so two-character Chinese and Japanese words have no word family.
- **Etymology.** If two words have drifted far apart and their articles say nothing about it, the app won't find the connection.
