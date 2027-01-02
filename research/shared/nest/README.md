# Families as nests

Which word each word of a family is made of: *Erziehungsheim* of *Erziehung*, that of *erziehen*, and that of *ziehen*. Dictionaries of word formation
are written like that. The app makes such a tree of any list that it shows, see “Families as trees” in [docs/SHARED.md](../../../docs/SHARED.md).
Here is how it was taught, and how often it is right.

```sh
# What each word is made of by the English Wiktionary, 84 languages. A minute, after ../origins/README.md.
mkdir -p <folder>/made && ./origins <folder> de,en,fr,… made && gzip <folder>/made/*.tsv
# Words whose lists are asked for, and these lists.
python3 words.py <folder>/made words.tsv 200 de,en,fr,…
shared shown <dictionaries> <cache> words.tsv shown.tsv
# Numbers of each word and each other one of its list, trees out of them, and how right whole nests are.
shared nest <dictionaries> <cache> shown.tsv <folder>/made sheets
c++ -O3 -std=c++20 -pthread teach.cpp -o teach && ./teach trees sheets
shared nest <dictionaries> <cache> shown.tsv <folder>/made nests --trees=trees
```

`round.sh` does the last part with the reader's own dictionaries.

**What is right.** Wiktionary says of most words what they were made of, or which older word they go on from. “Production” goes on from Latin *productio*,
that was made of *producere*, and “produce” goes on from that one, so “production” is made of “produce”, though English never did it. “Reduce” and
“produce” are both made of *ducere*, which no English word goes on from, so neither is made of the other, and the right answer is none. Where the word
that it was made of is not in the list, the next one behind it is right: *ziehen* for *Erziehung* if *erziehen* is not there.

**What it goes by**: forty numbers for each word and each other one, see `NAMES` in [`nest.rs`](../../../crates/core/src/related/nest.rs). How likely the
two are akin, what they have in common and what is left over, how often the same change stands between akin words in the whole language and in this
family, how many dictionaries have the one and the other, and which of the two the articles of the other name where they tell of origins. No number
knows the language. Trees learn from all languages together, each language is judged by trees that saw neither it nor a near one, and the tree of the
family is the one that is the most likely as a whole.
