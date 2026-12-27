# Changelog

## Unreleased

- Going to the search from an article no longer selects the word in the field: the cursor stands at its end. Settings → Search → “Select the word in the search field” brings the selection back, so that the first letter replaces the word. Selected words in fields have colours of the theme now and can be read in the dark one.
- The search field can stand at the bottom, in one block with the buttons there: on the start screen, in the search and in articles alike, and above the keyboard while you type, going up together with it. An article gets a little more room by that. Settings → Tabs and bars → “Search field at the bottom”. Off by default. On wide screens and in the window over other apps it stays at the top.
- Recordings and pictures of a DSL or XDXF dictionary are also found in an archive or a folder whose name has the ".dz" of the dictionary: `name.dsl.dz.files.zip`, `name.dsl.dz.files`. Before, such an archive was taken for a part of the dictionary, but never opened, and its loudspeakers were silent.
- Old recordings in ADPCM, a kind of `.wav` that Android and browsers cannot play, are heard now.
- When a recording cannot be heard, the message tells why: it is missing, its archive is damaged, or the device cannot play it.
- Related words in the popup over other apps. The button “Related” shows them in place of the article, words of one root first: on "ruft" in "Er ruft seine Mutter an" it is one tap to the list and one more to "anrufen". For a form such as "ruft" the list is that of "rufen", if there are Hunspell files for the language. “Back” returns to the list. Another dictionary can be chosen at the top of the list. The button goes away with “Related” in Settings → Side panel.
- Related words: words with a short beginning were often missing among those of one root, such as "ankommen" and "bekommen" at "kommen" or "aanvallen" at "vallen". Now a word that has several beginnings gets the others that are usual in its dictionary too.
- The small window over a book has the same height each time, a little less than half of the screen. Before, book readers that tell where the word is (Moon+ Reader) got a window as high as the room beside the word, now large, now tiny. When that room is too small, the window opens on the other side of the word.
- The empty search screen stays empty: the hint how to search and the buttons under it are there only until the first three words are found. Those who have used the app before no longer see them. “Random word” is in the “More” menu.
- A long press on “Contents” folds all dictionaries on the page, so that it becomes a list of them, and one more unfolds them. The dictionary being read stays on the screen, and the next word opens as usual.
- A long press on the buttons that turn pages goes to the very end of the page or to its start, and on those of dictionaries to the last or the first one. It works on the arrows at the sides of the screen and on the bars.
- Preparing related words, the search in the text of articles and the indexing of new dictionaries go on when you go to another app or turn the screen off. Before, related words stopped at once, and Android could stop the rest at any moment. A notification shows which dictionary it is at and has a button to stop it; stopped work goes on when you open the app. Android 13 and newer ask whether the app may show it when you turn one of the two switches on, and without that the work goes on all the same. Android 15 and newer allow six hours of it a day. Closing the app from the recent apps stops the work, and what was read is kept.
- New formats: ZIM (Wikipedia and others from Kiwix, also in parts), Lingoes (LD2, LDX) with pictures and sound inside, EPWING and Electronic Book with pictures, sound, films and letters of their own, Aard (AAR) and SDict (DCT).
- The list of dictionaries shows a loudspeaker at those that have recordings: inside their own files, in an archive or a folder next to them, and banks of recordings. "Only with sound", beside the orders of the list, leaves only them. The first look goes through the names of files once; the start of the app does nothing for it.
- The side panel can be made narrower or wider: drag its edge beside the article, or the handle on it, sideways. The width is kept. In a narrow panel the letters of the list are a little smaller. Every word of the list takes one line now, and what has no room ends with "…". Settings → Side panel brings the usual width back.
- About a dictionary: a button beside the path opens its folder in the file manager.
- A double tap on an empty place of an article leaves only its dictionary, in the search and in the side panel too, and another one, there or below the article, brings back all of them. Off by default: Settings → Touch and buttons. "Only this dictionary" in the menu of an article does the same as before, and now also tells how to bring back the others; the button of groups shows the name of the dictionary meanwhile.
- Several dictionaries can be moved at once. A long press on a dictionary, or a tap on its handle, selects it, and taps select more. Selected ones are carried together, by a long press or by the handle, or go up, down and to either end with the arrows at the bottom; those from different places gather one below the other. "Back" or the cross ends the selection. This works in "My order", in groups too.
- A dictionary can be carried by a long press anywhere in its row, not only by the handle.
- When Android takes the page away from the app to get memory, the app goes on with the article that was open, at the same place. Before, it came back with its first screen.
- A word that is in a hundred dictionaries scrolls with less work for the processor, and the list of dictionaries asks only for pictures that there are.
- Related words: many more translations and synonyms are read. Up to now a translation could be missed when it was the last one before the number of the next meaning, when it stood at the very end of an article, when a mark of gender stood between its words, when it began like the mark of a part of speech ("a spider", "с трудом"), or when a longer expression stood in the same list. Verbs of Czech dictionaries were not read at all.
- Related words: fewer that have nothing to do with the word. Explanations such as "jemand, der singt" or "то, что…" and lists of subjects before a colon are no longer taken for translations. Dictionaries made from Wiktionary have such an explanation under each translation; the synonyms in it are shown instead.
- Related words in the side panel are those of the article being read: scroll to another dictionary, and the list follows. While words of the list are read one by one it stays, and a dictionary can still be chosen by its name at the top.
- The list of related words changes at once when you go from a word to another one that differs by a capital letter or an accent alone ("Essen" and "essen"). Before, it stayed with the first one.
- A form with an accent or an umlaut that no dictionary entry has opens with its main word: "fährt" shows "fahren" and then "Fahrt", which only looks alike, and the side panel stands at "fahren". This needs Hunspell files for the language.
- Related words: some dictionaries have all forms of each word in their list. Words of one root are no longer lost among those, if there are Hunspell files for the language (`.aff` and `.dic`). Irregular forms ("gesungen", "fand") have the words of their main word, if those files know it.
- Related words: words of one root are found when its vowel changes ("befinden" and "Befund", "sing" and "sang", "recordar" and "recuerdo"), if the articles of the dictionary show that they belong together.
- Related words: French and Spanish headwords with the end of another form ("ogival, ale", "amigo, ga") have words of one root and phrases too. In Cambridge dictionaries, words with an article of two parts ("can", "part") have their subjects again. In Webster's, phrases no longer get the synonyms of other phrases from the same article.
- Dictionaries are prepared for related words anew once after this update, if you use them.
- Errors are told in the language of the app: what is wrong with a dictionary, no space on the device, no access to a file. Before, they were in English for everybody. The page of a dictionary shows the English original too, for reports. Sizes of files have the units of the language.

## 0.8.0

- The app opens faster, most of all on slow phones. Android draws the first screen itself, before the browser inside the app has started, and a word can be typed or tapped there at once. Dictionaries are made ready meanwhile, each opened only when it is needed, and the first search does not wait for them. After an update they are looked through anew, and that happens as soon as the update is there, not when the app is opened.
- A word from another app is looked up while its window is still opening. The window shows the word and its buttons at once instead of riding in from the edge of the screen, and all articles together a moment later. The words after it open faster still: a window that was closed leaves its page ready for the next one.
- When Android takes memory back from the app in the background, the app is no longer closed for that. Coming back shows the first screen at once, and only the page is made anew.
- New dictionaries are indexed several at a time, on as many cores of the phone. When they need much memory, they take turns. Those of Lingvo (DSL) take less of the processor too.
- A dictionary whose index was ready just when the app looked through the folders is no longer offered for indexing again.
- When a word is in no dictionary, those like it come together with the page, without "Nothing found" before them, and are found faster.
- The browser inside the app no longer checks the addresses of pages with the services of Google. They are all the app's own, and on phones with these services every page and every article waited for the answer.
- Indexing takes much less memory, and it looks at how much the phone has. With enough of it everything is sorted in the memory; when it is short, or a dictionary has millions of words, a part goes to the disk for a while, so that Android does not close the app. Dictionaries that are indexed already stay as they are.
- The search field no longer reads all words of all dictionaries when it is tapped.
- The app takes the whole screen. Articles and lists go on behind the clock, the search, the tabs and the bar at the bottom, down to the very edge, and melt into the background under the clock. At the beginning and at the end of a page nothing is behind the bars. The bars stay where they are; with the setting "Hide the bars while scrolling" those of an article go away while it is scrolled down, tabs included, and come back when it is scrolled up.
- The words of a dictionary beside its article. Swipe right over an article, or tap "Side panel" in the "More" menu: the list opens at the word being read, a tap opens another one next to it, and a swipe left closes the list. The button can also be put at the bottom or the top of the screen. The handle at its edge leads through the whole dictionary and shows the first letters on the way; the name on top changes the dictionary. Words read this way do not go into the history, and "Previous word" leads to the one from which the leafing began.
- A swipe to that list has to go far and straight enough; otherwise the page scrolls as always. The article gets its new width out of sight, and the line you were reading stays where it was. Settings → Side panel: whether a swipe begins anywhere in an article, near the left edge, on the bar at the bottom or nowhere, and how far a finger has to go.
- Related words beside an article: "Related" in the list of words shows what this dictionary itself says or lets one see about the word. Synonyms, antonyms, broader and narrower words, parts, words of the same subject and references, by the marks of each format (DSL, MDX, StarDict, Slob, XDXF, dictd, BGL, LSD, GLS) or by the words in the text ("Syn.", "син.", "то же, что", "called also", "opposed to", "a kind of"). In a bilingual dictionary, words with the same translation, meaning by meaning. Words of one root: the app learns how words are made from the list of the dictionary itself and checks doubtful ones with their articles; nothing about any language is built in. Phrases with the word.
- Every word shown there is a word of this dictionary, so a tap always opens its article. The list stays while you read its words one after another; a second tap on a word shows the ones related to it.
- For this the app reads each dictionary once: a second or a few for most, minutes for the largest ones on slow phones. That begins when you open "Related" for the first time; before that nothing is prepared. The other dictionaries follow while the app is open and you do not touch it. You can search meanwhile, nothing of it happens at the start of the app, and after the app was closed it goes on from where it was. If you open "Related" earlier than that, its dictionary goes first; the list grows meanwhile, and nothing that is seen in it moves. Settings → Side panel → "Groups of related words" turns off groups you do not need.
- Settings → Side panel turns the panel off as a whole, with its swipe and its button, or only one of its lists, "Words" or "Related". With both, it opens with the one you choose or with the one that was seen last.
- The Dictionaries screen has a switch for each of the two things that dictionaries can be prepared for: related words and the search in the text of articles. They do not depend on each other. Below each one stands which dictionary is being prepared, how many are ready, or that it waits for its turn; what was turned on last goes first. New dictionaries are prepared by themselves for whatever is on. What is ready stays when a switch is turned off.
- Recordings in Wiktionary and other wikis in Slob files play: a tap loads the recording from the internet, plays it and keeps it, so that the next time it plays without the internet. Nothing is loaded without a tap.
- Pull the Dictionaries screen down, or tap the arrow beside its title, to find dictionaries that were added, changed or removed in your folders. Only new and changed ones are indexed. Once the search in the text of articles is ready for all, a button under the list does it anew.
- The list of dictionaries can be shown by name or by date, the newest first. That is only for looking: the order of search stays your own and comes back with "My order".
- About a dictionary: its description, from the file itself or from an `.ann` file next to it, the date of its file, and the full path with a button that copies it.
- "Pronounce at once" in the settings plays the recording of a word that is opened. Before, it did nothing.
- "All words" of a dictionary stays where it was: after a word was read, "back" leads to the same place of the list, with the same filter, however far down it is. The word opens with this dictionary first and the others below it, whatever is set for links, and also when the dictionary is off or not in the chosen group.
- "Only the same dictionary" for links no longer stays with a word: opened from the search later, it has all dictionaries again.
- Android 10 and older: an article opened from the search no longer keeps to the part of the screen above a keyboard that is gone.
- A small window over another app keeps its bar at the bottom after the keyboard was used in it.
- "Keyboard right at the start" (Settings → Search) opens the app ready for typing. Off by default.
- "Reset settings" (Settings → History and data) sets everything back to how it came. Dictionaries, their groups, favourites, notes, history and statistics stay.
- Buttons of dictionaries whose scripts remember their settings work, such as "Examples", "Thesaurus" and "Collocations" in Longman 6 (`lm6.js`). Before, such a script stopped at its first line, because an article may not store anything. What it remembers lasts as long as the article is open.
- Newer FreeDict files (dictd): "Synonyms", "see" and examples stand on lines of their own instead of at the end of the line above.
- Phrases are found by the forms of their words, through the same Hunspell dictionaries as single words: `took out → take out`. This also works inside a longer selected text.

## 0.7.3

- Dictionaries made from wikis, such as Slob files of Wikipedia and Wiktionary, have only links to their pictures. "Load pictures from the internet" in the menu of an article gets them for that article, and so does a tap on the place of a picture; the card shows how far it is. They stay there without the internet. A setting, off by default, loads pictures of Wikimedia at once.
- For this the Android app now asks for access to the internet. It goes online for nothing else, and network loads are turned off for its pages, articles with their scripts included. Frames that a script adds to an article are removed, and a script opens a site in the browser only right after a touch in its own article.
- A new look, by [DmitryN71](https://github.com/DmitryN71): a floating bar at the bottom, rounded lists, choices that open from below.
- Colours of the app: eight accents or one of your own, five styles of the palette, a black background for AMOLED, high contrast, and on Android 12 and newer the colours of the wallpaper. Colours chosen by hand before stay.
- A calmer start: the search, open tabs and recent words. "Words" and "In articles" come when you start a search, a random word is a button beside "Recent", and "How it works" is offered until there are words in the history; later it is in the settings.
- No white screen before a dark app at the start.
- On Android 12 and newer the app and articles use the font of the system. Dictionaries with a font of their own keep it.
- Dark theme: signs, formulas and diagrams in dark ink on a transparent background (PNG and GIF) get light, so they can be seen. Settings → Articles → "Lighten dark drawings" turns it off, also for one dictionary.
- After a link in an article the dictionary of that article comes first. A setting (Settings → Articles) leaves only that dictionary on the page, with a button for the rest, or keeps the usual order.
- With your own JavaScript, or with scripts of a dictionary that follow links by themselves (`location.href = 'entry://word'`), "Web page not available" could appear in place of an article. Such addresses go through the app now.
- Links to a part of an article, as in Oxford, lead to that part and not to the beginning. Words found by the search inside an Oxford article open: before, the article came back from memory with that search still over it.
- "More" on the main bar: whatever is not on the bar is in its menu, with statistics and repetition. A bar you have arranged keeps its buttons and gets "More" as the last one.
- Titles of MDict dictionaries no longer show codes like `&#x27;`.
- XDXF of revision 34 is shown by its structure: meanings have numbers, spaces and line ends of the file no longer make gaps. Synonyms (=), antonyms (≠), other related words (→) and topics (#) have signs. Recordings and pictures named in `lctn` are found.
- Dictionaries with indents inside indents, such as StarDict files made from DSL, no longer squeeze the text into a column of letters. The headword of StarDict articles in XDXF is not shown twice.

## 0.7.2

- Your own JavaScript for articles, next to your own CSS: one script for all dictionaries (Settings → Articles) and one for each dictionary ("Look of articles"). It is off until you turn it on, and loading a backup turns it off again. What a script can and cannot do is in `docs/STYLES.md`.
- Articles can no longer take their frame to a site, and open a site in the browser only right after a touch.

## 0.7.1

The first public version, under the GNU GPL 3 or later.

- A new icon, with a single-colour layer for themed icons of Android 13.
- "About the app" in the settings: the version, the source code and the texts of licences.
- The strip of tabs is there from the first word on, with a button for another tab. Before, a new reader never saw it. A setting opens every word in a tab of its own. A backup keeps open tabs.
- MDict files with LZO are read by another library, whose licence fits the GPL 3.
- Public builds are signed with a key of their own: earlier test builds have to be replaced. Save a backup in the old app, remove it, install the new one and load the backup.

## 0.6.1

- Captions under the buttons of the bars no longer disappear when the letters of the system are large.

## 0.6.0

- Search in the text of articles is a switch under the search field, "Words" and "In articles", and has a place in the settings. The screen explains quotes and the asterisk with examples to tap.
- Bars are arranged on a model of the screen, where each one is seen in its place.
- Captions are under all buttons of the bars or under none.
- Arrows for turning pages stand at the sides of the screen and have a setting of their own. The e-reader mode no longer adds buttons.

## 0.5.1

**Before the update**
- The identifier of the app is now `io.github.teith.notadict`. Android takes it for another app, so it is installed next to 0.5 and starts empty. To move: in the old app "Settings → History and data → Backup → Save", in the new one choose the same folder with dictionaries and load the file there. Then the old app can be removed. Groups and the order of dictionaries stay if the folder is the same.

**Fixed**
- Android saved backups and tables as `.json.txt` and `.csv.txt`, and might not let such a backup be chosen for loading. The names are right now, and any file can be chosen.
- Loading a backup or favourites did nothing on Android with an old WebView.
- The star of favourites and the bottom bar no longer blink on the way to a tab that is not loaded yet.
- The window over Moon+ Reader takes the place that the reader leaves for it.

## 0.5.0

The app is now called notadict. It used to be LutraDict.

**New**
- The interface speaks 30 languages, Arabic, Hebrew and Persian from right to left.
- Buttons on the bars can be added, removed and moved.
- Settings are sorted into categories and can be searched.
- Each dictionary can have its own colours, text size and CSS.
- Each article has a menu of its own: copy, send, play, keep only this dictionary, turn it off for now.
- A short guide, "How it works".

**Word forms**
- Forms of words are found through Hunspell dictionaries, irregular ones included, and the article says so: `went → go`.

**Window over other apps**
- It takes half of the screen and moves between the top and the bottom, so that the selected word stays visible.

**Navigation**
- Buttons under an article have captions. The one that goes back shows the word it goes back to.
- "Back" from an article returns to the list the word was chosen from.
- Holding a word selects it, as in other apps. "+" next to "Look up" opens it in a new tab. The former behaviour is in the settings.
- Long presses no longer select the interface itself. Sheets close with a pull.

**Dictionary styles**
- Classes, addresses, `@import`, conditions and encodings of styles in MDX and MDD are handled the way dictionaries expect.
- The dark theme understands CSS variables and SVG.

**Fixed**
- The list of dictionaries in "Progress" no longer cuts names and bars.
- The number of tabs is not shown when the strip of tabs is.

## 0.4.0

**Faster**
- Open words and folded articles stay in memory: switching tabs and unfolding load nothing again.
- Styles and pictures of large MDD files are taken when needed instead of being put into every article.

**Easier**
- The system "back" closes what is open, then leads from the article to the list, then out of the app.
- A new bottom bar, tabs as a strip by default.
- Dictionaries and groups on one screen: compact rows, smooth dragging, buttons to move up and down.

**New**
- A mode for e-readers; arrows and volume keys to turn pages also work without it.
- Your own translations and notes, shown in the article.
- Progress: words, days, dictionaries.
- Spaced repetition of marked words, reading a text word by word, a random word.
- A backup of favourites, notes, statistics and settings in one file.

**Android**
- Android 5 is now the oldest supported version.
- The theme follows the system also where an old WebView does not tell about it.
