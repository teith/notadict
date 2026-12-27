<div align="center">

<img src="ui/public/icon.svg" width="104" alt="">

# notadict

**Your dictionaries, all in one place, offline.**

A fast, open-source dictionary app for Android that opens MDict, Lingvo, StarDict, Babylon and other dictionary files exactly as they are. No conversion, no account, no ads.

[![Release](https://img.shields.io/github/v/release/teith/notadict?color=12655f&label=release)](https://github.com/teith/notadict/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/teith/notadict/total?color=12655f)](https://github.com/teith/notadict/releases)
![Android 5+](https://img.shields.io/badge/Android-5%2B-12655f)
[![Licence: GPL v3 or later](https://img.shields.io/badge/licence-GPL--3.0--or--later-12655f)](LICENSE)

**[Download](https://github.com/teith/notadict/releases/latest)** · [Features](#features) · [Formats](#supported-formats) · [Privacy](#privacy) · [Changelog](CHANGELOG.md)

<br>

<img src="docs/images/hero.webp" width="920" alt="Three screens of notadict: the words of a dictionary beside an article, an article, and the dark theme">

</div>

## Why notadict

- **One search, every dictionary.** Type a word and read the answers of all your dictionaries on one page.
- **Works offline.** Your dictionaries stay in the folder you choose, and nothing is copied or converted.
- **Follows you into other apps.** Select a word in a browser or a book reader, and its article opens in a small window over the page.
- **Yours to arrange.** Colours, buttons, gestures, even the CSS and JavaScript of every single dictionary.

## Install

1. Download an APK from the [latest release](https://github.com/teith/notadict/releases/latest):

   | File | For |
   |---|---|
   | `notadict-…-arm64.apk` | nearly all phones and tablets since 2016 |
   | `notadict-…-arm.apk` | older devices and many e-readers; take it if the first one does not install |

2. Open the app and choose the folder with your dictionaries. No dictionaries come with the app.

Runs on Android 5 and newer. Android 5 and 6 need an updated Android System WebView, because the one they came with is too old; the app has not been tested on them yet. From Android 7 on nothing else is needed.

## Features

### Look up

<table>
  <tr>
    <td align="center" width="33%"><img src="docs/images/search.webp" alt="Suggestions while a word is typed"></td>
    <td align="center" width="33%"><img src="docs/images/article.webp" alt="The article lighthouse, found by the word lighthouses"></td>
    <td align="center" width="33%"><img src="docs/images/texts.webp" alt="Search results inside articles"></td>
  </tr>
  <tr>
    <td align="center" valign="top"><b>Search as you type</b><br><sub>Suggestions from all dictionaries at once</sub></td>
    <td align="center" valign="top"><b>Any form of a word</b><br><sub><code>lighthouses → lighthouse</code></sub></td>
    <td align="center" valign="top"><b>Inside articles</b><br><sub>Words and exact phrases in definitions and examples</sub></td>
  </tr>
</table>

- Search by the beginning of a word, inside phrases, by mask (`*ing`, `w?rd`) and with typos.
- Forms of words and phrases (`took out → take out`) come from [Hunspell](https://hunspell.github.io) dictionaries placed next to yours, for any language that has one.
- Open words in tabs and switch between them without loading anything again.
- Tap a word in an article to look it up, or hold it to open it in a new tab.
- Listen to the recordings of your dictionaries, or to the speech engine of the phone.

### Explore

<table>
  <tr>
    <td align="center" width="33%"><img src="docs/images/words.webp" alt="The list of words beside an article"></td>
    <td align="center" width="33%"><img src="docs/images/related.webp" alt="Related words beside an article"></td>
    <td align="center" width="33%"><img src="docs/images/popup.webp" alt="A small window with an article above a book"></td>
  </tr>
  <tr>
    <td align="center" valign="top"><b>Word list</b><br><sub>Swipe right and leaf through the dictionary</sub></td>
    <td align="center" valign="top"><b>Related words</b><br><sub>Synonyms, antonyms, word families, phrases</sub></td>
    <td align="center" valign="top"><b>Over any app</b><br><sub>Translate a word without leaving the book</sub></td>
  </tr>
</table>

- The side panel opens at the word you are reading. Tap another word, and its article opens next to the list.
- Related words are taken from the dictionary itself, so each of them has an article to open.
- Words arrive from the menu of selected text, from "Share", and from book readers that support GoldenDict or ColorDict.
- The small window stands at the top or at the bottom of the screen, clear of the word you selected.

### Learn

<table>
  <tr>
    <td align="center" width="33%"><img src="docs/images/progress.webp" alt="Statistics of looked up words"></td>
    <td align="center" width="33%"><img src="docs/images/review.webp" alt="A card for spaced repetition"></td>
    <td align="center" width="33%"><img src="docs/images/dictionaries.webp" alt="The list of dictionaries in groups"></td>
  </tr>
  <tr>
    <td align="center" valign="top"><b>Progress</b><br><sub>What you look up, and which words keep coming back</sub></td>
    <td align="center" valign="top"><b>Spaced repetition</b><br><sub>Starred words return the next day, then less and less often</sub></td>
    <td align="center" valign="top"><b>Groups</b><br><sub>A set of dictionaries for each language or purpose</sub></td>
  </tr>
</table>

- Keep favourites in folders, and add your own translations and notes to words.
- Paste a text and read it word by word.
- Export your words as a table for Anki.

### Make it yours

<table>
  <tr>
    <td align="center" width="33%"><img src="docs/images/look.webp" alt="Settings of the appearance"></td>
    <td align="center" width="33%"><img src="docs/images/amoled.webp" alt="The first screen on a black background"></td>
    <td align="center" width="33%"><img src="docs/images/own.webp" alt="Settings for the look of one dictionary"></td>
  </tr>
  <tr>
    <td align="center" valign="top"><b>Colours</b><br><sub>Eight accents or your own, light and dark</sub></td>
    <td align="center" valign="top"><b>AMOLED black</b><br><sub>With any accent you like</sub></td>
    <td align="center" valign="top"><b>Every dictionary by itself</b><br><sub>Its own colours, text size, CSS and JavaScript</sub></td>
  </tr>
</table>

<table>
  <tr>
    <td align="center" width="33%"><img src="docs/images/bars.webp" alt="Arranging buttons on a model of the screen"></td>
    <td align="center" width="33%"><img src="docs/images/reader.webp" alt="The mode for e-readers"></td>
    <td align="center" width="33%"><img src="docs/images/home.webp" alt="The first screen with tabs and recent words"></td>
  </tr>
  <tr>
    <td align="center" valign="top"><b>Buttons</b><br><sub>Choose what stands on the bars, and in which order</sub></td>
    <td align="center" valign="top"><b>E-readers</b><br><sub>High contrast, no animation, arrows to turn pages</sub></td>
    <td align="center" valign="top"><b>A calm start</b><br><sub>Search, open tabs and recent words, nothing else</sub></td>
  </tr>
</table>

- Write [CSS and JavaScript](docs/STYLES.md) for all articles or for one dictionary.
- Dictionaries made for white paper are recoloured for the dark theme, so they stay readable.
- On Android 12 and newer, take the colours from your wallpaper.
- Turn pages with the volume keys.
- Use the app in 30 languages, right-to-left ones included.
- Save settings, groups, favourites, notes and statistics into one file, and load them on another device.

## Supported formats

| Format | Files | What is read |
|---|---|---|
| DSL | `.dsl`, `.dsl.dz`, `.files.zip` | UTF-8, UTF-16, Windows-125x; headword variants, subentries, pictures, sound |
| LSD | `.lsd` | Lingvo 11, 12, x3, x5, x6, pictures inside the file |
| MDict | `.mdx`, `.mdd` | versions 1.x and 2.x, zlib and LZO, hidden index; styles, scripts, pictures, sound |
| StarDict | `.ifo`, `.idx`, `.dict(.dz)`, `.syn` | text, HTML, XDXF |
| Babylon | `.bgl` | encodings, word forms, pictures inside the file |
| dictd | `.index`, `.dict(.dz)` | links; lines broken for a terminal are joined |
| XDXF | `.xdxf`, `.xdxf.dz` | both the visual and the logical markup; abbreviations, optional parts of words, sound |
| Slob (Aard 2) | `.slob` | lzma2, bz2 and zlib; styles, scripts and pictures inside the file; pictures and recordings on the sites of wikis, on request |
| ZIM (Kiwix) | `.zim`, `.zimaa`, `.zimab`… | versions 5 and 6, xz and zstd; styles, pictures and sound inside the file; files in parts |
| Aard | `.aar` | both kinds of articles, links, redirects |
| SDict | `.dct` | zlib and bz2 |
| Lingoes | `.ld2`, `.ldx` | word forms, links, colours, pictures and sound inside the file; not the name in it |
| EPWING, Electronic Book | `CATALOGS` or `CATALOG` with the folders beside it | all books of a disc; pictures, sound, letters of the book itself and `.map` files for them; ebzip, EPWING and S-EBXA compression; films in MPEG-1, which the app plays itself |
| GLS | `.gls`, `.gls.dz` | sources of Babylon dictionaries |
| Folders of recordings | ten or more `.mp3`, `.ogg`, `.wav`… | the word is taken from the file name, as Forvo, Wiktionary and Lingua Libre write it; other dictionaries use them too |
| Archives of recordings | `.zip`, `.zips` | the same |
| Lingvo LSA | `.lsa` | recordings of words, also for dictionaries that have none |

<details>
<summary><b>Files next to a dictionary that are used too</b></summary>

- Abbreviations: `_abrv.dsl`, `_abrv.lsd`, `_abrv.ifo`
- Word forms: Hunspell `.aff` and `.dic`
- Descriptions: `.ann`
- Icons: a `.png`, `.bmp`, `.ico` or `.jpg` with the name of the dictionary
- Speex sound: `.spx`

</details>

Not supported yet: MDict 3.0 and MDX files locked with a registration key.

## Privacy

- **No accounts, ads or analytics.** Favourites, notes, history and statistics stay on your device. Statistics can be turned off and erased.
- **The internet is used for one thing only:** pictures and recordings in articles of wiki dictionaries (Slob), and only when you ask for them or allow it.
- **Articles are isolated.** Each dictionary runs in a frame of its own, without access to the network, to the app or to other dictionaries.
- **Your files are safe.** Dictionaries are only read. They are deleted only when you do it in the app.

## For developers

The core is written in Rust, the interface in Svelte, and Tauri 2 puts them together. The same code also runs in the browser through WebAssembly; iOS, Windows, macOS and Linux are planned.

```sh
npm ci
npm run dev:web                                          # in the browser, http://localhost:1420
npm run tauri android build -- --apk --target aarch64    # an unsigned APK
```

| Document | What it tells |
|---|---|
| [Developing](docs/DEVELOPING.md) | How the code is arranged, how to build and test it |
| [Styles](docs/STYLES.md) | CSS of dictionaries, your own CSS and JavaScript |
| [Translating](docs/TRANSLATING.md) | Texts of the interface and new languages |
| [Plan](docs/PLAN.md) | Decisions, what is next, known limits |

Found a mistake, or a dictionary that does not open? [Open an issue](https://github.com/teith/notadict/issues).

## Licence

notadict is free software under the GNU General Public License, [version 3](LICENSE) or any later version, and comes without any warranty. Other people's work inside it is listed in [THIRD_PARTY.md](THIRD_PARTY.md). Dictionaries have licences of their own.

<sub>The screenshots show free dictionaries: WordNet, Webster's Unabridged of 1913, Wiktionary, FreeDict and others. Photos in the dark one: kingfisher by Marek Szczepanek, butterfly by Algirdas, both from Wikimedia Commons, [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/).</sub>
