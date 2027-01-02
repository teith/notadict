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

`round.sh` writes the sheets of `heads`, for random words and for pairs that were judged [by eye](../eye), teaches trees 9, goes through the webs with them, writes the sheets of `ways` out of these and teaches trees 2.
`<words>` has lines of a language and a word. Ten minutes for 43 languages. Each language is judged by trees that saw neither it nor a near one
(`<out>/heads/folds`, `<out>/ways/folds`); `all.9.txt` and `all.2.txt` go into the app. `few.py` makes the collections of a few dictionaries out of a large one.

- **Trees 9 are taught with all pairs of the rows, the refused ones too.** With only those that are believed in by 0.35 and more the lists had 1 to 6 % more strangers.
- **Pairs judged by eye teach them too**, and weigh twice as much as all others together. What the web believes was taught with words whose origins are
  known, and these are half of a list. Of the others, which are names, rare words and compounds, it was right in 90 % of those that it believed in by .95
  and more, not in 98. Worse, this stage took one guess by letters for the witness of another one (*docker ~ Dockendorf* for *dock ~ Dockendorf*), and
  lifted every third pair from .8 to .95 up to .99. Now beliefs say what they mean for both kinds, and at any precision the lists have 5 to 8 % more right
  words. For trees 2 the same pairs only tell how much of their odds is to be believed: there are too few of them that only third words lead to.
- **Most of the pairs judged by eye were picked**: they come out of the lists of the first trials, and many were read because something was wrong with them. Where
  the web says 0.95, 67 of a hundred of these are right and 77 of those that were taken by chance. The trees took that for something that holds for all pairs,
  and believed in every pair less: *stehen ~ Stand* fell from 0.99 to 0.60. So two numbers for either kind now say how much its belief is worth, the
  difference is laid beside the picked ones while the trees learn, and they weigh half as much. With as many right ones of a hundred shown, 96, lists have a
  tenth more right words (free dictionaries), and among as many right words there are as many strangers as before. Only pairs taken by chance tell how much of the odds
  of trees 2 is to be believed.
- **What dictionaries state of two words** goes along to the last stage: whether the article of the one names the other, whether both come from a word that
  few others have, and the same of the best known words of both families. Where an article surely names the other word 99 of a hundred are akin.
- Four pairs of a word at most and 1,000 of a language are enough beside those: with 250 or 3,000, or with half or twice the weight of the pairs judged by
  eye, all numbers stay within a tenth.
- **Trees 2 never see a pair that a look has judged**, and are not asked about one. Before they were, and spoiled it: of the pairs of a word's own row the
  belief of the looks alone had 7 to 19 % fewer strangers among as many relatives. So `<sheet>.x` has only the words that third words lead to, and
  `<sheet>.row.tsv` what the looks have laid beside the word. At the end the teacher judges both together, which is what a reader sees.

What it is worth is in [docs/SHARED.md](../../../docs/SHARED.md).
