# Lists of words

Out of the English Wiktionary (dump of October 2026, as [wiktextract](https://github.com/tatuylonen/wiktextract) has it), by `linguists.py` and `twins.py`.
Text of Wiktionary is under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), written by its [editors](https://en.wiktionary.org/), and so are these files.

Each line has a language, a word and others, `word|word`:

- `akin.tsv.gz`: all that belong together with it by roots, stems and compounds. The trees learn from them.
- `editors.tsv.gz`: those that its article names as derived from it or related to it. The lists are measured by them, and the order learns from them.
- `made.tsv.gz`: those that it is made of ("decide" for "decision"), for the same.
- `twins.tsv.gz`: words that only marks tell apart, with a column more for how they are written.

The words asked for are those of `words-fold.tsv`, see [docs/SHARED.md](../../../docs/SHARED.md). Nothing of these files is in the app.
