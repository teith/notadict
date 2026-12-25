# notadict

An open-source offline dictionary for Android and the browser. iOS, Windows, macOS and Linux can follow from the same code.

It reads dictionary files as they are, without conversion, and works without the internet. The app goes online for one thing only, and only when you allow it: to load the pictures of articles from wikis.

| | | |
|---|---|---|
| ![An article](docs/images/article.png) | ![Dictionaries and groups](docs/images/dictionaries.png) | ![Dark theme](docs/images/dark.png) |

## Installing

Take an APK from [Releases](https://github.com/teith/notadict/releases):

- `arm64` for nearly all phones and tablets since 2016;
- `arm` for older devices and many e-readers. If the first one does not install, take this one.

Then choose the folder with your dictionaries in the app.

## What it does

- **Searches all dictionaries at once**: by the beginning of a word, inside phrases, by mask, in the text of articles, with typos, and by word forms (`went` → `go`) through Hunspell dictionaries.
- **Keeps words in tabs.** Going back to them loads nothing again.
- **Sorts dictionaries into groups**, each with an order of its own.
- **Shows words over other apps**: from the menu of selected text, "Share", and requests of book readers. The small window can stand at the top or at the bottom, so that it does not cover the word.
- **Helps to learn**: favourites, your own translations and notes, spaced repetition, reading a text word by word, statistics, cards for Anki.
- **Fits the hand**: buttons on the bars can be added, removed and moved; every dictionary can have its own colours, text size, CSS and JavaScript.
- **Works on e-readers**: a black and white mode without animation, with arrows at the sides and volume keys to turn pages.
- **Speaks 30 languages**, right-to-left ones included.
- **Saves** favourites, notes, statistics and settings into one file.

## Android versions

| Android | What it needs |
|---|---|
| 7 and newer | Nothing, the built-in WebView is enough |
| 5 and 6 | An updated Android System WebView: the one they came with is too old |
| 4.4 and older | Not supported: neither Rust nor a suitable WebView exists for them |

## Your data

Everything stays on the device. When you load pictures from the internet, with the button in the menu of an article or by the setting, the sites that hold these pictures see what any site you open sees: your address on the network, the name of the app, and which pictures were asked for. Statistics can be turned off and erased. Dictionaries are read from the folder you choose, and are changed only when you delete them in the app.

## Formats

| Format | Files | What is read |
|---|---|---|
| DSL | `.dsl`, `.dsl.dz`, `.files.zip` | UTF-8, UTF-16, Windows-125x; headword variants, subentries, pictures, sound |
| LSD | `.lsd` | Lingvo 11, 12, x3, x5, x6, pictures inside the file |
| MDict | `.mdx`, `.mdd` | versions 1.x and 2.x, zlib and LZO, hidden index; styles, scripts, pictures, sound |
| StarDict | `.ifo`, `.idx`, `.dict(.dz)`, `.syn` | text, HTML, XDXF |
| Babylon | `.bgl` | encodings, word forms, pictures inside the file |
| dictd | `.index`, `.dict(.dz)` | links; lines broken for a terminal are joined |
| XDXF | `.xdxf`, `.xdxf.dz` | both the visual and the logical markup; abbreviations, optional parts of words, sound |
| Slob (Aard 2) | `.slob` | lzma2, bz2 and zlib; styles, scripts and pictures inside the file; pictures on the sites of wikis, on request |
| GLS | `.gls`, `.gls.dz` | sources of Babylon dictionaries |
| Folders of recordings | ten or more `.mp3`, `.ogg`, `.wav`… | the word is taken from the file name, as Forvo, Wiktionary and Lingua Libre write it; other dictionaries use them too |
| Archives of recordings | `.zip`, `.zips` | the same |
| Lingvo LSA | `.lsa` | recordings of words, also for dictionaries that have none |

Also: abbreviations from `_abrv.dsl`, `_abrv.lsd` and `_abrv.ifo`; Hunspell morphology (`.aff` and `.dic` next to the dictionaries); Speex sound (`.spx`); the icon of a dictionary from a file of the same name (`.png`, `.bmp`, `.ico`, `.jpg`).

## Documents

- [docs/DEVELOPING.md](docs/DEVELOPING.md): how the code is arranged, how to build and test it
- [docs/STYLES.md](docs/STYLES.md): how the CSS of dictionaries and your own CSS work
- [docs/TRANSLATING.md](docs/TRANSLATING.md): texts of the interface
- [docs/PLAN.md](docs/PLAN.md): decisions, what is next, known limits
- [CHANGELOG.md](CHANGELOG.md)
- [THIRD_PARTY.md](THIRD_PARTY.md): other people's work and licences

## Licence

notadict is free software: you can redistribute it and change it under the terms of the GNU General Public License, [version 3](LICENSE) or any later version. It comes without any warranty.

Other people's work inside it is listed in [THIRD_PARTY.md](THIRD_PARTY.md). No dictionaries come with the app; those you add have licences of their own.
