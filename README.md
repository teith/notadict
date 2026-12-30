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

- **One search, every dictionary.** Type a word and see results from all your dictionaries on one page.
- **Works offline.** Your dictionaries stay in the folder you choose. Nothing is copied or converted.
- **Works in other apps.** Select a word in a browser or book reader, and its article opens in a pop-up window over the page.
- **Yours to customise.** Change the colours, buttons and gestures, and even the CSS and JavaScript of each dictionary.

## Install

1. Download an APK from the [latest release](https://github.com/teith/notadict/releases/latest):

   | File | For |
   |---|---|
   | `notadict-…-arm64.apk` | almost all phones and tablets made since 2016 |
   | `notadict-…-arm.apk` | older devices and many e-readers; use it if the other one doesn't install |

2. Open the app and choose the folder where you keep your dictionaries. The app doesn't come with any.

Requires Android 5 or later. On Android 5 and 6 you'll need to update Android System WebView, because the original version is too old; the app hasn't been tested on these versions yet. Android 7 and later need nothing else.

## Features

### Look up

<table>
  <tr>
    <td align="center" width="33%"><img src="docs/images/search.webp" alt="Suggestions while typing a word"></td>
    <td align="center" width="33%"><img src="docs/images/article.webp" alt="The article for lighthouse, found by searching for lighthouses"></td>
    <td align="center" width="33%"><img src="docs/images/texts.webp" alt="Search results inside articles"></td>
  </tr>
  <tr>
    <td align="center" valign="top"><b>Search as you type</b><br><sub>Suggestions from all dictionaries at once</sub></td>
    <td align="center" valign="top"><b>Any form of a word</b><br><sub><code>lighthouses → lighthouse</code></sub></td>
    <td align="center" valign="top"><b>Inside articles</b><br><sub>Find words and exact phrases in definitions and examples</sub></td>
  </tr>
</table>

- Search by the beginning of a word, within phrases or with wildcards (`*ing`, `w?rd`). Typos are fine too.
- Look up any form of a word or phrase (`took out → take out`) by placing a [Hunspell](https://hunspell.github.io) dictionary for the language next to your own.
- Open words in tabs and switch between them without reloading.
- Tap a word in an article to look it up, or long-press it to open it in a new tab.
- Listen to your dictionaries' recordings or your phone's text-to-speech voice.

### Explore

<table>
  <tr>
    <td align="center" width="33%"><img src="docs/images/words.webp" alt="The list of words beside an article"></td>
    <td align="center" width="33%"><img src="docs/images/related.webp" alt="Related words beside an article"></td>
    <td align="center" width="33%"><img src="docs/images/popup.webp" alt="A pop-up window with an article over a book"></td>
  </tr>
  <tr>
    <td align="center" valign="top"><b>Word list</b><br><sub>Swipe right to browse the dictionary</sub></td>
    <td align="center" valign="top"><b>Related words</b><br><sub>Synonyms, antonyms, word families, phrases</sub></td>
    <td align="center" valign="top"><b>Over any app</b><br><sub>Look up a word without leaving your book</sub></td>
  </tr>
</table>

- The side panel opens at the word you're reading. Tap another word to open its article next to the list.
- Related words come from the dictionary itself, so every one of them has an article you can open. [How it works](docs/RELATED.md).
- Send words to notadict from the text selection menu, from "Share", or from book readers that support GoldenDict or ColorDict.
- The pop-up window opens at the top or bottom of the screen, so it doesn't cover the word you selected.

### Learn

<table>
  <tr>
    <td align="center" width="33%"><img src="docs/images/progress.webp" alt="Statistics on words looked up"></td>
    <td align="center" width="33%"><img src="docs/images/review.webp" alt="A card for spaced repetition"></td>
    <td align="center" width="33%"><img src="docs/images/dictionaries.webp" alt="The list of dictionaries in groups"></td>
  </tr>
  <tr>
    <td align="center" valign="top"><b>Progress</b><br><sub>See what you look up and which words you keep coming back to</sub></td>
    <td align="center" valign="top"><b>Spaced repetition</b><br><sub>Starred words come up the next day, then less and less often</sub></td>
    <td align="center" valign="top"><b>Groups</b><br><sub>A set of dictionaries for each language or purpose</sub></td>
  </tr>
</table>

- Keep favourites in folders, and add your own translations and notes to words.
- Paste a text and tap any word in it to look it up.
- Turn your words into flashcards for Anki, ReWord and Quizlet.

### Make it yours

<table>
  <tr>
    <td align="center" width="33%"><img src="docs/images/look.webp" alt="Appearance settings"></td>
    <td align="center" width="33%"><img src="docs/images/amoled.webp" alt="The home screen with a black background"></td>
    <td align="center" width="33%"><img src="docs/images/own.webp" alt="Appearance settings for one dictionary"></td>
  </tr>
  <tr>
    <td align="center" valign="top"><b>Colours</b><br><sub>Eight accents or your own, light and dark</sub></td>
    <td align="center" valign="top"><b>AMOLED black</b><br><sub>With any accent you like</sub></td>
    <td align="center" valign="top"><b>Per-dictionary settings</b><br><sub>Separate colours, text size, CSS and JavaScript</sub></td>
  </tr>
</table>

<table>
  <tr>
    <td align="center" width="33%"><img src="docs/images/bars.webp" alt="Arranging toolbar buttons on a preview of the screen"></td>
    <td align="center" width="33%"><img src="docs/images/reader.webp" alt="E-reader mode"></td>
    <td align="center" width="33%"><img src="docs/images/home.webp" alt="The home screen with tabs and recent words"></td>
  </tr>
  <tr>
    <td align="center" valign="top"><b>Buttons</b><br><sub>Choose which buttons to show and in what order</sub></td>
    <td align="center" valign="top"><b>E-readers</b><br><sub>High contrast, no animations, page-turning arrows</sub></td>
    <td align="center" valign="top"><b>A simple home screen</b><br><sub>Search, open tabs and recent words, nothing else</sub></td>
  </tr>
</table>

- Add your own [CSS and JavaScript](docs/STYLES.md) for all articles or a single dictionary.
- Dictionaries designed for a white background are recoloured in the dark theme, so they stay readable.
- Use colours from your wallpaper on Android 12 and later.
- Turn pages with the volume keys.
- Use the app in 30 languages, including right-to-left ones.
- Back up settings, groups, favourites, notes and statistics to one file and restore them on another device.

## Supported formats

| Format | Files | What's supported |
|---|---|---|
| DSL | `.dsl`, `.dsl.dz`, `.files.zip` | UTF-8, UTF-16, Windows-125x; headword variants, subentries, images, audio |
| LSD | `.lsd` | Lingvo 7, 9, 11, 12, x3, x5, x6; embedded images |
| MDict | `.mdx`, `.mdd` | versions 1.x and 2.x, zlib and LZO, encrypted index; styles, scripts, images, audio |
| StarDict | `.ifo`, `.idx`, `.dict(.dz)`, `.syn` | text, HTML, XDXF |
| Babylon | `.bgl` | encodings, word forms, embedded images |
| dictd | `.index`, `.dict(.dz)` | links; hard-wrapped lines are rejoined |
| XDXF | `.xdxf`, `.xdxf.dz` | visual and logical markup; abbreviations, optional parts of words, audio |
| Slob (Aard 2) | `.slob` | lzma2, bz2 and zlib; embedded styles, scripts and images; images and recordings from wiki sites on request |
| ZIM (Kiwix) | `.zim`, `.zimaa`, `.zimab`… | versions 5 and 6, xz and zstd; embedded styles, images and audio; split files |
| Aard | `.aar` | both article types, links, redirects |
| SDict | `.dct` | zlib and bz2 |
| Lingoes | `.ld2`, `.ldx` | word forms, links, colours, embedded images and audio; the dictionary name stored in the file isn't read |
| EPWING, Electronic Book | `CATALOGS` or `CATALOG` with the folders next to it | all books on a disc; images, audio, custom characters and their `.map` files; ebzip, EPWING and S-EBXA compression; MPEG-1 video with a built-in player |
| GLS | `.gls`, `.gls.dz` | Babylon source files |
| Audio folders | ten or more `.mp3`, `.ogg`, `.wav`… | words are taken from file names in the Forvo, Wiktionary and Lingua Libre styles; other dictionaries can use the recordings too |
| Audio archives | `.zip`, `.zips` | same as audio folders |
| Lingvo LSA | `.lsa` | word recordings, also available to dictionaries without audio |

<details>
<summary><b>Other files used when placed next to a dictionary</b></summary>

- Abbreviations: `_abrv.dsl`, `_abrv.lsd`, `_abrv.ifo`
- Word forms: Hunspell `.aff` and `.dic`
- Descriptions: `.ann`
- Icons: a `.png`, `.bmp`, `.ico` or `.jpg` with the same name as the dictionary
- Speex audio: `.spx`

</details>

Not supported yet: MDict 3.0 and MDX files locked with a registration key.

## Privacy

- **No accounts, ads or analytics.** Favourites, notes, history and statistics stay on your device. You can turn statistics off and delete them.
- **The internet is used for two things only.** Once a day, the app checks this page on GitHub for a new version; it sends nothing about you or your device, and you can turn this off in Settings → History and data. A new version is downloaded only when you tap "Update". Images and recordings in wiki dictionaries (Slob) are loaded only when you request or allow it.
- **Articles are isolated.** Each dictionary runs in its own frame, with no access to the network, the app or other dictionaries.
- **Your files are safe.** The app only reads your dictionaries. It never deletes them unless you tell it to.

## For developers

The core is written in Rust and the interface in Svelte, with Tauri 2 connecting them. The same code also runs in the browser through WebAssembly; iOS, Windows, macOS and Linux are planned.

```sh
npm ci
npm run dev:web                                          # in the browser, http://localhost:1420
npm run tauri android build -- --apk --target aarch64    # an unsigned APK
```

| Document | Contents |
|---|---|
| [Developing](docs/DEVELOPING.md) | Code structure, building and testing |
| [Styles](docs/STYLES.md) | Dictionary CSS, custom CSS and JavaScript |
| [Translating](docs/TRANSLATING.md) | Interface text and adding languages |
| [Related words](docs/RELATED.md) ([in Russian](docs/RELATED.ru.md)) | How related words are found, tested and kept fast |
| [Plan](docs/PLAN.md) | Decisions, next steps and known limitations |

Found a bug or a dictionary that won't open? [Open an issue](https://github.com/teith/notadict/issues).

## Licence

notadict is free software under the GNU General Public License, [version 3](LICENSE) or any later version, and comes with no warranty. Third-party components are listed in [THIRD_PARTY.md](THIRD_PARTY.md). Dictionaries have their own licences.

<sub>The screenshots show free dictionaries, including WordNet, Webster's Unabridged (1913), Wiktionary and FreeDict. Photos in the dark theme screenshot: kingfisher by Marek Szczepanek, butterfly by Algirdas, both from Wikimedia Commons, [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/).</sub>
