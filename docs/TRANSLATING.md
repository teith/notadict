# Texts of the interface and translations

The language is taken from the system or from the settings (`prefs.lang`, the list is in `ui/src/lib/languages.ts`) and changes at once, without a restart.

## Adding a text

1. Write the key into `ui/src/lib/i18n.ts` twice: in `ru` and in `en`. That is enough: other languages show English until they are translated.
2. In the markup: `{t('key')}`; with a value `{t('key', name)}` (its place in the text is `{0}`); with a number `{count('key', n)}`.
3. For numbers English has two forms separated by a bar, `'{0} word|{0} words'`, and Russian has three. `languages.ts` knows how many the other languages have.

The engine and Android tell about errors in English. `problem(e)` in `i18n.ts` turns them into texts by the list `PROBLEMS`: a new message that the reader may see needs a line there.

Before each release all languages are complete: `npm run i18n release`.

For a text to change together with the language:

- call `t()` in the markup or inside `$derived`, not in a plain constant of a component or a module;
- write numbers through `number(n)` and dates through `date(d, { … })` from `i18n.ts`, not `toLocaleString()`;
- do not build phrases from pieces: the order of words differs;
- do not check the language in code, add another text instead.

## Right to left

Styles are written as usual, with `left` and `right`: during the build `postcss-rtlcss` adds mirrored ones for `[dir=rtl]` (Arabic, Hebrew, Persian). Only what is set outside CSS needs care: `style:left={…}` and horizontal movement in scripts. Icons with a direction are listed in `Icon.svelte` (`sided`). Articles are not affected, they are documents of their own.

`t()` puts marks around Latin words in these languages. Do not use the isolates U+2068 and U+2069: WebView 83 draws the letters around them backwards.

## Long texts

German, Greek and Hungarian are up to one and a half times longer than English. Do not give texts and buttons a fixed width; let them wrap or end with an ellipsis.

## Translations

`ui/public/locales/<code>.json`; only the one in use is loaded.

| Command | What it does |
|---|---|
| `npm run i18n` | shows what is missing and finds mistakes: values, number forms, extra keys |
| `npm run i18n release` | the same before a release: fails when a language lacks a text or an English one has changed since |
| `npm run i18n todo` | prints the texts to translate, or to translate again |
| `npm run i18n take de file` | adds lines of the form `key=text` to a language |
| `npm run i18n done` | remembers the English texts, to notice later which have changed |

A new language is a line in `languages.ts` and a file next to the others.

The translations have not been read by native speakers yet.
