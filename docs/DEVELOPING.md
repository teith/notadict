# Developing

## How the code is arranged

| Folder | What is there |
|---|---|
| `crates/core` | The core in Rust: formats, index, search, morphology, pages of articles. It does not know where it runs |
| `crates/wasm` | The same core for the browser |
| `crates/host` | What is needed from the system: choosing a folder, speech, windows, links (Kotlin on Android) |
| `src-tauri` | The Tauri 2 app. Its name is in `tauri.conf.json` and `strings.xml` |
| `ui` | The interface in Svelte, the same everywhere |
| `scripts` | Tools: translations, test files, the emulator |

The app serves articles and their files from the address `http://dict.localhost`; the browser version puts them into the page.

Places to know in `ui/src/lib`:

- `options/options.svelte.ts`: every setting is a line there, and the search finds it by itself;
- `bars.svelte.ts`: buttons that can stand on the bars; what they do is in `act()` in `App.svelte`;
- `i18n.ts`: texts, see [TRANSLATING.md](TRANSLATING.md);
- `backend.ts`: the only place that knows whether this is an app or a browser.

## The start on Android

The browser inside the app takes a second or so of the main thread on a slow phone, so everything else goes on beside it. The order is described in `Start.kt` in `crates/host`:

- from the first moment of the process other threads load the library, open the dictionaries (`engine/start.rs`) and read the code of the browser and the fonts that it looks into (`Ahead.kt`);
- the window draws its first frame without a page, and only then the browser gets the main thread and Tauri its plugins, see `PageActivity.kt`;
- what the page would ask for before its own first frame comes inside it, as `window.first`;
- whatever the first frame can do without waits in `later()`;
- screens and sheets are not even read before that: they are in `more.ts`, which is a script of its own. One `import` of such a part from what the first frame needs would bring it back into the first script.
- no file of a dictionary is opened: the list of them comes from the last time, in `catalogue.json`. Some seconds later the folders that have changed since are looked into (`folders.rs` in `crates/host`), and new dictionaries are offered for indexing.

Until the page is there, the window shows the first screen as `cover.ts` has described it the last time and `Sketch.kt` draws it. A popup shows its word and all that is around the article. The description is taken from the screen itself, so changes of styles need nothing. Two things do: a kind of drawing that `trace` does not know, such as a picture or a second shadow, for then there is no cover and the console tells why, and another part of the screen that depends on something new, which has to be added to `of` in `cover()` or `coverWord()`.

A cheap phone needs a second before there is even a process that could draw. On phones with few points and Android 10 or 11 the system shows `drawable/start.xml` for so long: the field for a word and the bar with the sections, without anything in them. They have to stand where `App.svelte` puts them. Elsewhere the system shows nothing before the app does, since it does not know the theme chosen in the app (`values/bools.xml`).

The page of a popup outlives its window (`Spare.kt`). It loads itself anew, with `waits` in `window.first.start`, and puts everything in its place that does not depend on the word: bars, cards, and frames for articles. The next popup hands it the word, even before it has a window: the page draws the articles while Android makes that. The browser takes no part in the first frame of the window, for the system shows nothing before that frame is done.

While a page waits, nobody sees it and another window may be open. So it must not tell the system anything, and settings that the other window changes have to reach it: listen to `storage`.

An address is slow in that moment: a frame can only go to one while the main thread of Android is free. So the first articles come with the word, and are written into frames that wait with an open document. Those have already read what every article begins with, `blank` in `render.rs`; what `frame.js` does on its first run must not depend on the article.

For Android and for Rust a page that waits still belongs to the closed window that it was made for: a command of the plugin finds the one where the page is now with `window(invoke)`, not with `invoke.activity`.

To measure a start, stop the app (`adb shell am force-stop`) and open it with `adb shell am start -W`: that tells the time of the first frame, and "Fully drawn" in `adb logcat` that of the page.

## Very long articles

A browser reads a page in one go and draws nothing until then, which takes a slow phone many seconds for an article of some megabytes. So a page above 300 KB is sent as text inside a small one (`in_parts` in `render.rs`) and written piece by piece (`parts.js`). `frame.js` says `begun` once more than a screen is there, and the card shows it; `ready` still means that the whole article has come, and only then can something be searched in it. Such a frame loads twice.

After each load the card asks the frame whether there is an article in it, as a script may have led it away to another address. The answer of a busy article comes late, see `onload` in `Card.svelte`.

## Building

You need Rust 1.95 or newer, Node 22, and `wasm-bindgen-cli` of the version in `crates/wasm/Cargo.toml`. For Android also JDK 17 or newer, the SDK and the NDK.

```sh
npm ci
npm run dev:web        # the browser version at http://localhost:1420
npm run build:web      # a static site in dist/web
npm run tauri android build -- --apk --target aarch64   # armv7 for 32 bits
```

The APK is not signed. Android accepts an update only with the same key as before; keys do not belong in the repository.

After a change of dependencies run `node scripts/licenses.mjs`: it collects the texts of licences for the app and refuses what does not fit the GPL 3.

The icon is drawn in `src-tauri/icons/source`. After a change copy `icon.svg` there to `ui/public/icon.svg` and run `npx tauri icon src-tauri/icons/source/icon.json`: it makes all sizes, for Android in `src-tauri/gen/android`.

## Checking

```sh
cargo test             # the core
npm run check          # types of the interface, after `npm run wasm`
npm run i18n           # translations
npm run i18n release   # before each release: fails when a text is not translated into all languages
cargo run --release --example dictcli -p dict-core -- <folder> <cache> suggest '{"query":"horse"}'
FREE=300 cargo run --release --example dictcli -p dict-core -- <folder> <cache> dicts     # index like a phone with 300 MB of free memory
cargo run --release --example related -p dict-core -- <folder> <cache> happy sail     # related words of these
cargo run --release --example related -p dict-core -- <folder> <cache> --new 300      # of 300 random ones, with times of the index and of the reading
```

`cargo test --workspace` also builds the desktop app and needs GTK on Linux.

## Indexes of dictionaries that are gone

Each look into the folders also clears away the files that were made for dictionaries that are not there any more, or that have another size now (`sweep` in `engine.rs`), also those that versions up to 0.8.1 have left behind. It happens only when everything could be read (`Vfs::whole`): with a card out nothing is deleted. Dictionaries that went missing in such a look, or together with a folder that is no longer chosen, are written down in `away.json` and keep their files for 30 days, for to index them again may take long.

## The index and the memory of the phone

A dictionary of 12 million words needs several hundred megabytes while its words are sorted (`index.rs`). On a phone that has them, all of it stays in the memory. `Builders` in `engine.rs` asks the system every 4 MB how much is free (`Store::free`, `/proc/meminfo` on Android), and when the index has more than a third of that and of its own part together, the words so far are sorted and go to a file without a name (`Store::scratch`); at the end all parts are read side by side. 32 MB are always allowed, 256 MB are the most for a process of 32 bits, and when the disk is full everything stays in the memory. The files of the index are the same byte for byte in every case, so an index never has to be made anew because of this.

Several dictionaries are indexed at a time. When their lists have more than 64 MB together, and more than a third of the memory that is free, only the one that began first goes on (`Works` in `engine.rs`).

Formats read their lists of words in pieces (`in_pieces` in `io.rs`), not whole: such a list may have hundreds of megabytes too.

The index of words inside phrases (`.inner`) goes only as deep as the reader searches ("Search inside phrases" in the settings, `Engine::deep`), unless related words were prepared for any dictionary: they show all phrases with a word (`phrases` in `engine/related.rs`), so then it has everything. Its blocks are packed with LZ4: it was larger than all the others together. When the setting changes, or the file is of a version up to 0.8.2, `fit` in `engine/phrases.rs` makes it over, one dictionary after another, some time after a start (`tidy`). A less deep one comes out of the old file and a deeper one out of `.words`, so no dictionary is read. Every new file is written beside the old one and takes its place at the end. The index of words is not packed, for `Index::having` looks through it as it lies in the file.

## What dictionaries are prepared for

Looking words up needs the index of words. Two more things need work of their own: related words, and the search in the text of articles. They do not depend on each other, and neither is made for somebody who does not use it. Each has a switch on the Dictionaries screen (`Prepared.svelte`), where one also sees how far it is. The first switch leaves a side panel that was turned off as it is (`tiedApart`): the popup has related words too. Opening "Related" for the first time turns the first one on, and "Prepare" on the screen of the search in texts the second.

The same place tells how much room all of it takes (`room` in `engine.rs`, by the ends of the names of our files, `purpose`) and deletes either of the two for all dictionaries (`clear`). A new kind of file has to be named in `purpose`, or it will be missing in both.

`ui/src/lib/prepare.svelte.ts` is the one queue for both. One dictionary is worked on at a time. A dictionary whose related words somebody looks at goes before everything (`prepare`), then the kind that was asked for last, then the other. Neither goes on while words are indexed or within two seconds after a touch, unless the Dictionaries screen or the search in texts is open. Nothing of it may happen in the first seconds after a start.

Out of sight Android would stop the app after a while, so long work (this and the index of words) asks before each step, `turn` in `away.ts`. In `Away.kt` a service with a notification begins when the window goes away in the middle of such work, and ends when it is seen again. When the reader has stopped it, when the system does not allow it, or in the popup, the answer is no, and the work waits until the app is seen. What is not finished is kept in the settings, so the service also begins when somebody leaves in the first seconds after a start, before the page has come to that work. The page does the work in both cases; when it goes, the service goes too.

## Languages and groups of dictionaries

A dictionary that does not tell its languages gets them from its name or its file (`of_names` in `lang.rs`). Where a name has only one language, only `from` is set, and the interface takes it for both. After a change there raise the number in `VERSION` in `engine/start.rs`, or dictionaries that are known already keep what they had.

The row of languages on the Dictionaries screen is counted by `langsOf` in `groups.svelte.ts` and is only a view of all dictionaries. So is `lang:?`, the dictionaries that lack one or both languages, which the line of numbers leads to. When one is searched in, its dictionaries are kept in `prefs.inLang`, as a start needs them before the list is there.

A group with conditions has a `rule` (`rules.ts`, `GroupBuild.svelte`). `dicts` holds what came of it, so searching knows nothing of conditions, and `keepRules` looks for new dictionaries after each look into the folders. `own` and `out` are what the reader put in or took out by hand. What a dictionary is about is guessed from its name by the lists of words in `kinds.ts`: a word that is missing goes there.

A group or a language can have an icon on the home screen (`Pins.kt`, from Android 8 on). It opens the app with the id of the group in the intent, which reaches the page as `group` of `Start`, once like a word; `use` in `App.svelte` then chooses the group. Until the page is there the sketch leaves out the name of the group, for it knows only the last one. The Dictionaries screen keeps names of the icons up to date and turns off those of deleted groups.

## Cards for other apps

`engine/card.rs` finds the transcription of a word and a few short translations. It reads articles with the reader of related words, but needs nothing prepared: the languages of a dictionary tell which pieces are translations. A dictionary that explains words in their own language gives a definition instead (`defs.rs`). It is used when no dictionary translates the word, or, with `strict`, when it stands before those that do: so the reader's own order counts (`prefs.cards`, chosen in `Cards.svelte`).

`defs.rs` leaves out menus, links inside the article, examples, labels and grammar. Then it takes what the dictionary marks as a definition by its class (`is_def`; a name that is missing is one more line there), or else lines behind numbers, or else the first line that looks like a sentence. When nothing does, the card has the beginning of the article.

What the apps take, in `favorites.svelte.ts`:

- ReWord: a CSV file in UTF-8 without a heading, seven fields in quotes with semicolons between them (word, transcription, translation, two examples with translations). Readers have imported ours.
- Anki: text with `#separator:tab` and `#html:true` at the top (since 2.1.54), fields in quotes. The back has the whole article. The first field tells a note from the others, so a second import updates it.
- Quizlet: no files, only pasted text, by default a tab inside a card and a new line between cards.

## Related words

- `related.rs` in the core reads one article: which words it names and what they are to its own word.
- `related/labels.rs` has what dictionaries call such relations and parts of speech: "Syn.", "син.", "то же, что", `class="syn"`. A name that is missing is one more line there.
- `related/family.rs` learns from a list of headwords how words of one root are made. Endings and prefixes of languages are not built in, and must not be. A pair that it is not sure of needs the help of its two articles (`Near::family` in `engine/related.rs`): one of them has the other word, or both explain alike. A word that surely takes three beginnings gets the others that are usual in this dictionary (`family::usual`): "an" stands before so many words that it tells little beside any one of them. Words with another vowel in the root ("finden" and "Fund", `family::vowels`) are never sure by their letters: only what the articles say counts, and a word of the other language that looks the same ("Hölle", "hell") does not. Where the articles of "befinden" and "Befund" say nothing, those of "finden" and "Fund" are asked, and "Befund" is looked for in the whole article of "befinden" (`family::without_beginning`). A word with a usual beginning also gets the family of the word behind it, under that word's name (`Near::root`): "erfinden" and "empfinden" for "befinden". That an explanation uses a word is weak evidence, as "sich in Feindschaft befinden" for "befeinden": it does not count where the words without their beginning tell of different roots (`family::apart`, `family::parted`). Two words should find each other from both ends, so whatever judges a pair has to give the same answer when they change places: `Near::speeches` reads as much of the other word's articles as of the asked one's, and `family::vowels` allows for a last consonant that is an ending ("Geburt") or stands twice ("Griff"). Compounds may still know a word that does not name them back. All of this is worked out when a word is asked for, so it needs no new files.
- `related/roots.rs` and `related/ties.rs` are the two files of a dictionary: `.kin` is made from its headwords, `.ties` from all its articles. When the same dictionary has to get other files after a change, raise `VERSION` in one of them: all dictionaries are then read again.
- `engine/related.rs` makes these files a step at a time and puts an answer together. Large dictionaries take minutes on slow phones, so what was read is kept with every file that is full and when the app goes out of sight (`Reading::save`, `.tiesat`), and the work goes on from there after a start. Articles are read on several threads (`together`), and the files are the same whatever their number is.
- `ui/src/lib/WordPanel.svelte` takes them from the dictionary being read: `page.reached` is the one that the reader has gone to by hand (`Page.svelte`), and the list follows it (`keepUp`).
- "All dictionaries" in the side panel (`panelAllTied`, `panelAllWords`) asks those that have the word looked up, `sources` in `WordPanel.svelte`; they stay the same while words are opened from the list. `related_all` puts the answers together (`joined`), from the same files as for one dictionary. Among words of one root a place near the beginning of one dictionary's list counts as well as the number of dictionaries: otherwise the compounds that all know would bury "brechen" at "Bruch". Lists with every form of a word would fill the words of one root with "befindest" and "befindendem": `engine/alike.rs` takes those away. It compares how often each dictionary has the same pair of endings (`Rules::turns`), so it needs no Hunspell file and knows no language. A word that one dictionary of twelve or more counts to the root goes too, unless its letters show the root (`without_outvoted`): the others have it and know better. `RelatedAll.svelte` shows them. What is found later waits behind a button. `leaf` (`engine/leaf.rs`) makes the common list of words a piece at a time without any file; the number of a row is how many entries of all these dictionaries stand before it. The example `related` with `--all` tells the times of both.
- A word may be several in a dictionary: "Macht" and, by the files with forms, "machen" for "macht". `lookup` tells them as `names`, the likeliest first, and the side panel shows a button for each above the list. Their lists are not mixed, as the files call "Montage" a form of "Montag" too. With all dictionaries together there is one button for each word that any of them has, and first comes the one that most of them put first (`variants` in `related.svelte.ts`). What was chosen (`leaning` in `App.svelte`) holds for the word in all dictionaries, until another word is opened.
- The popup has no side panel. There `RelatedWords.svelte` takes the place of the article (`tied` and `listing` in `App.svelte`), with `once`: words of one root first (`rootsFirst`), whole, and those that end with the word itself by the alphabet. A word that is chosen closes the list, and "back" brings it back as it was. For a form it shows the list of the main word that the Hunspell files name, if the articles agree (`mainOf`). Only the dictionary that is looked at is prepared from there. The button puts it there at once, a finger brings it in over the article with the same code and settings as the side panel (`swipe`, `settle`, `reach` in `App.svelte`); until it is out it is `half`, and nothing is prepared.
- `ui/src/lib/prepare.svelte.ts` tells when, see below. Which dictionary is next the core says (`relate_next`): one that was begun, then the others in the order of the reader, those above 64 MB last. One that fails, or with which the app went down five times before anything of it was kept (`try_again`), is left alone.

Some dictionaries list every form of every word. StarDict keeps forms in `.syn` (`Dictionary::mains`), in others entries that only lead to others are taken for forms when there are many of them (`Habits::leads`). Then only main words are learned from and shown, and a form is answered with what belongs to its main word. A few say nothing of it, and every second word is a form. Such a list is known by a look at some pieces of it with the reader's Hunspell files, and forms are left out of the words of one root (`without_forms`). In other lists nothing is left out: rules of Hunspell make "Gewöhnung" and "kindness" too. An irregular form with an article of its own gets the family of its word, if the Hunspell file names that word ("fand st:finden", `bases`). Of several Hunspell files the one is taken that has the most words of a sample of the list (`speller_of`): few dictionaries name their language.

Wikis have a page for each form. What stands there before the link to the main word ("genitive singular of"), and what else such pages say, is learned from a thousand articles before all are read (`Forms`). Only a page that says next to nothing else is one: "Made from the verb to glad" stands in real articles as well.

Wikis also link the words of a phrase one by one. Links side by side in a list are one item, "außer Haus" and not "außer" and "Haus" (`Reader::phrase`): the phrase is shown if it is a headword, otherwise nothing is.

Definitions name words too: "called also glad", "opposed to sad", "a kind of bread", "то же, что". Such formulas are one table in `labels.rs` (`FORMULAS`), each with where it may stand. A word after one counts when it is a link, or when all of the piece is headwords: "a kind of bread" is told, "a breed of large and powerful dogs" is not. In a bilingual dictionary a word of the definition is of the other language, even if it looks like a headword ("city" in an Italian dictionary), so there only formulas about the form of the word are read (`Custom::foreign`).

Articles have entries inside: "**Emerald green**, a pigment, called also Paris green" stands under "green". A line that begins with a phrase apart from the text after it, and the lines set deeper under it, tell of that phrase (`Reader::names`, `Reader::is_longer`), so nothing they say goes to the word itself. A short definition with a style of its own looks much the same ("a building where things are stored" under "storehouse"), so the phrase has to have the word itself, and an explanation has to follow it. What is said there is kept for the phrase (`Facts::phrases`). When it is a headword too, its own answer comes from there, whether it leads to the article of the word or the file has a copy of that article for it. A list of phrases that are explained elsewhere ("{Air port}, {Bridle port}, etc. See under {Air}") gives none of them a meaning (`one_by_one`). Some files cut a long article in two, and the second half of "white" begins with "{White elm}, a tree": the phrases below that one are entries as well (`Reader::is_beside`). The number of a part ("▪ I. can … ▪ II. can …", `first_part`) is not the word that an article begins with.

Many old dictionaries are plain text: "A happy mood. Syn. glad, merry; ant. sad", "2: _n. = alignment", "{Glad}". Without a look only the place of a caption tells it from a word ("ant" is an insect, "adj. ant." is "antiquated"), see `Reader::begins_list` and `Reader::signed`. Names in braces are whole whatever is in them: "{George W. Bush}", "{H[ae]mal}". "Of the family {Cruciferae} (syn. {Brassicaceae})" says something of the family and not of the word. References have more than the word: a number of its meaning ("см. дом во 2 знач.", `labels::numbered`), a place in the text instead ("see page 12", "см. ниже", `labels::elsewhere`) or a book ("Ср. Милль, "Система логики"", `cites`). The forms that an article begins with ("Battle, v. i. [imp. & p. p. {Battled}]") are no words close to it, and where a file has a copy of the article for each form, only that of the word itself counts for others (`Reader::names_form`).

Some files are cut into lines of one width, a few of them in the middle of words ("фа-", "йла"), and some have the next entries stuck to the end of an article ("The finest hall.   halves. See half."). One article is too short to show it, so `Lines` looks at some of the whole dictionary, and `Custom` tells the reader. A line that begins with "2:", "3)" or "(b)" is a new one even there. Articles of dictd files get their lines put together before that, unless the file never broke them, as newer ones do (`Dictd::wrapped`).

Meanings may stand in one line with a list: "Lively, nimble; see spry". In a dictionary of one language only the first sentence of such a line surely has them. A line that begins with a phrase in quotes and goes on behind a dash is an example with its translation (`Reader::is_example`). Brackets inside a phrase do not divide it, "lamp(-house) man" is neither a lamp nor a man, but "glad; (coll.) merry" are two words. Neither does a mark of gender between two words of it (`behind_gender`). One long expression does not spoil a list of short ones: "disheartened, discouraged, down in the mouth" (`LIST`).

What looks like a translation may tell when one is meant: "Physik, Medizin: Dichte", "то, что пролито" (`labels::clause`). A list before a colon counts only together with another piece that two words share. The other way round, a mark may be a word: "a spider", "с трудом" and "spare part" begin or end like marks of a part of speech, so among translations such names are words (`labels::EVERYDAY`).

Dictionaries made from Wiktionary have an explanation in the language of the headword under each translation: "chanteur", and below it "jemand, der singt". No line shows by itself which of the two it is, so that habit is learned from the sample too (`Habits::told`): the lower lines consist of headwords, the upper ones do not. There a line under a translation is none itself. `Reader::is_under` finds them by their place and their numbers, which may stand at the end of the line before ("anatomie 2."). A short piece of such a line that is a headword is a word of a close meaning: "laufen, rennen" under "joggen" (`Facts::explained`).

Links out of the dictionary, under pictures and in tables with headings (forms of verbs) are not shown, unless a caption makes them synonyms or the like.

A link that leads nowhere and has a bracket in its text is one phrase or several words (`Reader::unfold`): "Zorn(es)ausbruch", but "cyganić (imperfective) ocyganić".

Words that differ by marks or by a capital letter alone are different words: "schon" and "schön", "Mutter" and "mutter". `fold` makes them one, so each pair in `.ties` keeps how the text was written (`spelled`). Lists with small letters only have it from their articles (`capitals`). The number of a homonym is no part of the word (`bare`): "bank 1", "LIVRE.2" and "buy_1" are answered as "bank", "LIVRE" and "buy", but "March 17" is not "march". Neither is the end of another form ("OGIVAL, ALE", `without_end`).

Files are made with little memory whatever the size of the dictionary, and nothing in an answer grows with it: every list that is read has a limit. Try a change on a dictionary with millions of entries too.

Some articles have 400 KB. Nothing that is done for one piece of an article may go through all of the others: the test `long_articles` counts it.

While a dictionary is read for the first time more words are found for the list on the screen. Nothing that is seen there may move (`grow` in `related.svelte.ts`): new words go to the unseen end of a long part or behind a number beside the name of their group, new groups come last.

A word is shown only if it is a headword of the same dictionary. A group that is empty is better than a group with a wrong word in it: look at many random words of several dictionaries (the example `related`) after every change.

## Old WebViews

The app has to work in WebView 52, which came with Android 7.

- JavaScript is compiled for Chrome 51 into plain scripts, put together in `vite.config.ts`: one that the app begins with, and one for each `import()`. What is missing at run time comes from `ui/src/old.ts`: `lib` in `ui/tsconfig.json` allows only what is there.
- CSS is not compiled. `gap` in flex rows does nothing before Chrome 84: rows that need it have margins under `.nogap` in `app.css`. `inset`, `:is()` and `aspect-ratio` are missing too.
- Files in `crates/core/assets` go into articles as they are, without any compilation.
- WebView 83 and older do not tell the page about the theme of the system, so the app asks Android.

## Emulator without KVM

Where there is no hardware virtualisation the app shows a white page in the emulator because of a mistake in the emulator itself. `scripts/patch_emulator.py` fixes it in the emulator 37.3.10; phones do not have it. Start Android 7 with two cores, with four it hangs.
