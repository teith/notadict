# The looks

Trees 1 (the first look), 4 (another look, at what the rows teach), 5 (the same with what dictionaries state of origins), and the trees for the question, 2 and 6.
What they look at is in [docs/SHARED.md](../../../docs/SHARED.md). `../whole.sh <name> looks` runs all of it in the right order, `round.sh` has the steps:

1. `words`: 1,200 words of each language to teach with, half of them usual ones, and 200 others to judge by. `look`: all pairs that the program sees of these
   words, labelled by [origins](../origins), and trees 1 out of them.
2. `pairs`: what the first look leaves of them. Of each word, of each label and of each step of belief three pairs are taken, and each stands for as many as there are.
   `origins`: the numbers of these pairs for another look, and trees 4 and 5 (`teach`).
3. `second`, `last`: the numbers once more after another look, and trees 2 and 6. Trees 2 are taught once more at the very end, on webs as they are ([`../webs`](../webs)).

A third of the pairs of each step is also asked of one, three, ten and thirty dictionaries of the language, picked by chance, and of one that explains the words in
their own language. Trees that have only seen a large collection are too sure of what a small one says.

**`teach.cpp`** grows the trees (gradient boosting with a logarithmic loss, leaf by leaf, 31 or 15 leaves). Near languages are one fold, and each language is judged by trees that
have seen none of its fold. For trees 1, 4 and 5 it first teaches trees that know nothing but letters, each fold by the others, and while the real ones are taught, what these
say is laid beside them as if it were known already: `ASIDE × min(1, both / BOTH)` of it, where *both* is how many dictionaries tell of both words, `ASIDE` is 1 and `BOTH` is 8.
When the trees are asked it is not there. So they learn what is known beyond the letters, and where no dictionary could speak they have the letters all the same.

What was tried for that, on the textbook of [look-alikes](../textbook) and on usual words, each language by trees that had not seen it:

| laid beside | strangers of the textbook believed in as much as 50, 70, 85 % of its relatives | of usual words | with one dictionary |
| --- | --- | --- | --- |
| nothing | 32.9, 68.7, 89.8 | 1.8, 6.2, 16.2 | 10.9, 31.9, 55.3 |
| 0.6 of it everywhere | 21.5, 49.6, 79.7 | 3.0, 9.3, 22.5 | 18.1, 40.1, 61.5 |
| all of it from four dictionaries on, a part where fewer tell of both | 8.5, 22.8, 39.8 | 2.3, 8.2, 26.6 | 13.6, 34.6, 50.7 |
| **all of it from eight dictionaries on** | **11.4, 25.6, 48.8** | **1.8, 6.7, 22.9** | **11.1, 30.8, 49.1** |

What did not help: pairs that were judged by eye as more to teach with, what letters say as one more number, other weights of pairs.

**The other scripts.** `words.py`, `sample.py` and `weights.py` belong to the steps above. `few.py` tells how right the lists are by the number of dictionaries, `limits.py` what
other limits would make of the lists, and `explain.py` why the trees believe what they do of a pair.
