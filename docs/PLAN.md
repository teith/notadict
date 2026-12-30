# Plan

The aim is a beautiful and convenient offline dictionary with open source that reads all common formats and works everywhere, first of all on Android and in the browser.

## Decisions

| Question | Decision | Why |
|---|---|---|
| Core | Rust | One code for apps and, as WebAssembly, for the browser; fast; reads damaged files safely |
| Interface | Svelte, web | Articles of dictionaries are HTML anyway; one interface for all platforms |
| Shell | Tauri 2 | Android, iOS, Windows, macOS, Linux; the browser does not need it. Tauri 3 is still an alpha and is not used yet |
| Articles | An isolated frame for each dictionary | Styles and scripts of dictionaries do not collide and have no network |
| Internet | For pictures and recordings of an article, when the reader asks or has allowed it, and for a look for new versions of the app once a day, which can be turned off | Dictionaries made from wikis have only links to them. The app loads them itself, so articles stay without the network |
| Speed | Articles, styles and pictures are served by address, open words stay in memory | Large dictionaries used to carry all their CSS and hidden pictures in every article |
| Start | Android draws the first screen from a description that the page has made of it | The browser needs up to a second on slow phones, and nothing may jump when the page comes |
| Files on Android | A folder chosen in the system dialog | No permission for the whole storage, nothing is copied |
| Files in the browser | A copy in the storage of the browser | Survives a restart, needs no server |
| LSD | Our own reader after lsd2dsl | lsd2dsl has the MIT licence; lingvoreader has none, so its code is not used |
| GoldenDict | Its behaviour is a model, its code is not used | A clean start |
| Licence | GPL-3.0-or-later | The app and what is made from it stay open. Libraries under GPL-2.0 alone do not fit |
| Translator tools | Only personal translations and notes | A dictionary needs no translation memory |
| Word forms | Only from Hunspell dictionaries, named in the article | Built-in rules gave wrong words; now they only suggest similar ones |

## Next

1. The other platforms: Windows, macOS, Linux, iOS; the browser version as an installable app.
2. MDict 3.0.
3. F-Droid and app stores.

Left out on purpose: watching the clipboard (Android does not allow it in the background), starting other programs, DICT servers and web sites inside articles (the app goes online only for pictures).

## Known limits

- Real dictionaries that were checked: Oxford Advanced Learner's Dictionary 10 (MDX and MDD, 1.9 GB), Cambridge Advanced Learner's Dictionary (LSD, 300 MB), Practical English Usage (BGL). LSD was also checked on the small test files of lsd2dsl for the versions 12, x3 and x5.
- XDXF, Slob and GLS were checked on files made from FreeDict and WordNet, LSA on an archive made by a test.
- ZIM was checked on two parts of Wikipedia, LD2 on the basic English and Chinese dictionary of Lingoes, EPWING on books made by EBStudio and FreePWING. Aard, Electronic Book and the packing of EPWING publishers and of Sony were checked only on files made by tests, SDict also on the test file of its author.
- Pictures inside LD2 were checked on a real dictionary. Sound there, and films in EPWING, only on files of our own: no free dictionary with them was found.
- Films in EPWING are MPEG-1, which no WebView plays: `ui/src/lib/film.ts` and `film-sound.ts` read them, `Film.svelte` shows them. Pictures and sound were compared with those of ffmpeg.
- MDX with a registration key and MDict 3.0 are recognised but not opened.
- Styles from the internet, such as `googleapis.css` in Oxford, are not loaded.
- Checked in emulators of Android 11 (WebView 83) and Android 7.0 (WebView 52). Android 5 and 6 were not checked.
- Translations of the interface have not been read by native speakers.
