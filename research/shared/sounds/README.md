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
