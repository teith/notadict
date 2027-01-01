# The last two stages

Two kinds of trees work on webs that are there already, so they are taught on what the engine writes out of these:

- **`heads`**, trees 9 ([`heads.rs`](../../../crates/core/src/related/heads.rs)): the best known words of two families settle whether all the others are
  akin. *Kurzmachen* is made of *machen*, so it cannot be nearer to *Machete* than that is.
- **`ways`**, trees 2 (`Web::near` in [`web.rs`](../../../crates/core/src/related/web.rs)): a word that only third words lead to, when a word is asked for.

```sh
# <cache>: the files of the dictionaries with webs that were made without the last stage, `shared weave … --knobs=settle:0`. One with all dictionaries, and
# some with a few: a rule that has only seen large collections is too bold in small ones.
./round.sh <shared> <gold>/pack <words> <out> <cache> [<cache> …]
```

`round.sh` writes the sheets of `heads`, teaches trees 9, goes through the webs with them, writes the sheets of `ways` out of these and teaches trees 2.
`<words>` has lines of a language and a word. Ten minutes for 43 languages. Each language is judged by trees that saw neither it nor a near one
(`<out>/heads/folds`, `<out>/ways/folds`); `all.9.txt` and `all.2.txt` go into the app. `few.py` makes the collections of a few dictionaries out of a large one.

- **Trees 9 are taught with all pairs of the rows, the refused ones too.** With only those that are believed in by 0.35 and more the lists had 1 to 6 % more strangers.
- **Trees 2 never see a pair that a look has judged**, and are not asked about one. Before they were, and spoiled it: of the pairs of a word's own row the
  belief of the looks alone had 7 to 19 % fewer strangers among as many relatives. So `<sheet>.x` has only the words that third words lead to, and
  `<sheet>.row.tsv` what the looks have laid beside the word. At the end the teacher judges both together, which is what a reader sees.

What it is worth is in [docs/SHARED.md](../../../docs/SHARED.md).
