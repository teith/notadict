# Changelog

## Unreleased

**Related words across all dictionaries (trial, off by default)**
- "Shared word network" compares all of your dictionaries and finds related words that none of them connects on its own, such as "Flug" for "fliegen". Less certain words are listed under "Possibly related". Turn it on under Dictionaries or in Settings → Side panel. It runs in the background, and your dictionaries stay prepared.
- See why a word is listed, compare any two words, view a word family as a tree, or open "Alternations", a table of the vowel and consonant changes found in your dictionaries ("Tag ~ täglich", "foot ~ feet").
- In "Alternations", pick a second language to see its sound correspondences with the first one: "z ~ t" in "zehn ~ ten" and "Zunge ~ tongue", with the number of roots that show each. Both tables can be saved as CSV files for a spreadsheet.
- Related words of the same root can be saved as a CSV file too, with how likely each one is, the word it is made from, and what speaks for it.
- If a word doesn't belong, tap "Mark" above the list and then the word. A second tap marks it as related. Your marks overrule the dictionaries, apply to both word families, and are included in backups.

**Updates**
- The app checks GitHub for new versions once a day and tells you when there is one. You can turn this off in Settings → History and data → "Check for new versions", or check by hand there.
- You can read what's new in a version, then download and install it right in the app. Nothing is downloaded until you tap "Update". The app checks the file before installing it, and Android asks you to confirm. The first time, it also asks you to allow installs from notadict.

**Favorites: flashcards**
- Flashcards now show what the word means when your dictionaries explain it in its own language. Before, a card could start with the article's table of contents or grammar notes instead of the definition.
- You can choose which dictionaries translations and definitions come from, and in what order. A sample card shows the result before you save.
- New: copy your words for Quizlet. In Quizlet, create a set, choose Import, and paste. This also works with other apps that let you paste cards as text.
- Anki, ReWord and Quizlet are now behind one button in Favorites.
- Articles that start with a quotation mark no longer break the file for Anki.

**Dictionaries**
- You can rename a dictionary: open its page and tap "Rename". Only the name in the app changes, the files stay as they are. Search on the "Dictionaries" screen finds it by either name, the original name can be restored at any time, and your names are included in backups.
- With ten or more dictionaries, the Dictionaries screen has a row of languages at the top: tap one to see and search only its dictionaries.
- You can create a group by conditions, such as language or subject. New dictionaries that match are added to it automatically.
- A group or a language can have its own icon on the home screen that opens the app in it (Android 8 or newer).
- LSD dictionaries made for Lingvo 7 and 9 now open. Before, the app refused them as unsupported.
- Some older Babylon (BGL) dictionaries showed unreadable characters instead of Russian or Polish text. They are now read correctly, with their own name, languages and icon. If words with special letters still can't be found in such a dictionary, prepare it again on its page.
- MDX dictionaries now use the style sheet that has the same name as the dictionary file.
- The Dictionaries screen now shows how much space the indexes take up. "Related words" and "Search in articles" can each be deleted for all dictionaries with one tap. This turns the feature off; turn it back on to prepare the dictionaries again.
- Indexes take up much less space. The part that finds words inside phrases now goes only as deep as "Search inside phrases" is set to, and is compressed. If you use "Related words", which shows all phrases, it is only compressed. Your existing indexes are converted in the background after the update; dictionaries don't need to be indexed again. If you raise that setting, longer phrases appear in results once the indexes have been updated.

**Side panel and search in articles**
- Turning on "Related words" on the Dictionaries screen no longer turns the side panel back on if you have turned it off. The pop-up window can then still show related words.
- "Search in articles" no longer says that it will take up 1 MB when all dictionaries are ready, and the estimate is now right for StarDict, DICT and EPWING dictionaries.

**Articles**
- You can open a whole phrase in a new tab with a swipe: select a few words, put your finger on them and swipe left. This is off by default: Settings → Touch and buttons → "Swipe from selected text to open all of it". Turn on the swipe from a word first.

**Tabs**
- Swipe across the buttons below an article to switch tabs. A preview above them shows where you will land: a quick swipe goes to the next tab, a longer one skips several, and holding your finger at the edge of the screen keeps going, however many tabs are open. The phone gives a light tick for each tab; a slider in the settings makes it weaker, stronger or turns it off. Turn it off in Settings → Tabs and bars.
- "Close…" in the tab overview closes the tabs you haven't opened today, for a week or for a month, or all except the current one. "Undo" brings them back.
- The tab count always stays a square, and turns into :P from 100 tabs on.
- The tab overview can be a list instead of cards. Switch with the button at the top of that screen.

## 0.8.2

**Side panel: all dictionaries together**
- "Related" can show one list from every dictionary that has the word. "Synonyms", "Word family" and the other groups start collapsed, with the number of words beside each name; tap one to expand it. Each word appears once in a group, and words that more dictionaries agree on come first. Groups you expand stay that way for the next words.
- "Words" can also be one alphabetical list from all of these dictionaries.
- Both lists now cover all dictionaries by default. To see just one, tap "All dictionaries" at the top of the panel and choose it, or go to Settings → Side panel. The pop-up window still shows one dictionary at a time.
- Tapping a word opens it in all dictionaries. If you'd rather choose, turn on "Show dictionaries first": a tap then shows which dictionaries have the word, another one opens it there, and "Back" returns to the list.
- Some dictionaries list every form of a word ("befindest", "befindendem"). In the shared list, these no longer bury the words that are actually related.
- A wide panel is easier to make narrower. A swipe that begins near its edge now moves the edge; previously, it closed the panel if your finger was slightly off. A swipe that begins farther away still closes it.

**Related words**
- Word families now include words with the same root and other prefixes, listed under the word they share: "befinden" also shows "finden" with "erfinden", "empfinden" and "vorfinden".
- "Befund" now appears for "befinden" even if their articles have nothing in common, as long as the dictionary connects "finden" and "Fund", or mentions "Befund" anywhere in the article.
- If one word lists another as related, the other now lists it back far more often: "greifen" appears for "Griff", and "gebären" for "Geburt". Such words come first, so "brechen" is no longer hidden behind "Abbruch" and "Ausbruch".
- If what you looked up can be several words in a dictionary ("macht": "machen" or "Macht"), the side panel shows them as buttons above the list. One tap switches the list, and your choice stays when you switch to another dictionary. Main words of inflected forms require Hunspell files for the language.
- Words that only look alike are no longer listed as one family because a definition happens to use one of them ("befingern" and "befeinden" for "befinden").
- Grammar pages ("Infinitiv, substantivierter") and a dictionary's own service pages ("S132", "INDEX | HELP") no longer appear among related words.
- Your dictionaries don't need to be processed again for this.

**Pop-up window**
- Swipe right on an article to open "Related", and left to go back to the article, just as with the side panel in the main window. The swipe follows the settings of the side panel: where it may start, how far to swipe, or off.
- You can make the pop-up window taller or shorter: drag either of the marked corners, the ones nearer the middle of the screen. The height is kept for the next words. Near the usual height, it snaps back to it.

**Articles**
- A thin strip can show the icons of all dictionaries that have the word, above the article or at the bottom. Tap an icon to go to that dictionary, long-press it for its menu, and swipe sideways if there are more. Turn it on in Settings → Tabs and toolbars → "Dictionary icons"; "Names next to the icons" adds the dictionaries' names. The pop-up window doesn't have the strip.
- You can choose your own icon for any dictionary: open the dictionary's page and tap "Choose an icon". Your icons are included in backups.
- Icons in more formats are picked up automatically: JPEG, WebP and GIF files named like the dictionary, and the icons that come with XDXF dictionaries.
- You can open a word in a new tab with a swipe: put your finger on it and swipe left. The word is highlighted while you swipe, and a long press still selects text. This is off by default: Settings → Touch and buttons → "Swipe from a word to open it in a new tab".
- Tapping a word to look it up now works at text sizes other than 100% on phones with an older Android System WebView.

**Text size**
- Pinching an article now changes the text size of its dictionary only. "Apply to all" in the message that appears makes the new size the general one. If you prefer pinching to change all dictionaries, as before, or to do nothing, choose that in Settings → Touch and buttons.
- The general size, in the "More" menu and in Settings, scales every dictionary and keeps the sizes you've set for individual ones.
- A dictionary's own size is now at the top level of its page, with a button to reset it, and goes up to 300%.
- The line you're reading stays in place while the text size changes.

**Find in articles**
- Two new buttons below the search field: "Exact word" skips longer words that merely contain what you typed, so "Befund" no longer stops at "befunden", and "schon" no longer finds "schön". "Match case" tells "Befund" from "befund". Both stay as you leave them.
- You can also type it, as in the other searches: "befund" in quotes finds the exact word, befund* finds words that begin with it, and *fund finds words that end with it.
- Words that a dictionary splits into syllables, such as "be·fin·den", are now found too.

**Dictionaries**
- Groups created by language or by folder now pick up new dictionaries automatically. A dictionary you remove from such a group stays out. For groups created earlier, tap "by language" or "by folder" once more to turn this on.
- When you delete a dictionary with a file manager, the app now deletes its index too, along with indexes left over from dictionaries you deleted earlier. If a memory card is out or a folder can't be read, nothing is deleted. If you stop using a folder, its indexes are kept for 30 days in case you add it again.
- The Dictionaries screen now shows how many dictionaries you have in total, how many are ready, how many are turned off and how many have errors. In a group, the numbers are for that group and match those in the group menu. Previously, the screen also counted dictionaries whose files are no longer there.
- You can sort the list by the number of words, largest dictionaries first. As with the other sorting options, the search order doesn't change.
- Searching the list by languages, such as "ru-ru" or "fr-fr", now finds every dictionary with those languages, not just those with the pair in their name.
- Selected dictionaries stay selected when you switch groups or search the list, so you can select a group and move it in "All". If some of them aren't in the current group, the bar shows how many are, for example "3 / 74".
- A new button in the selection bar selects all dictionaries on the screen: a whole group or everything your search has found.

**Favourites**
- Save your favourites as flashcards for ReWord: the word, its transcription and a short translation. If you've written your own translation in a note, it's used first; otherwise the translation comes from your dictionaries. Open Favourites → "Save flashcards for ReWord", then import the file in ReWord.
- In long lists, a button appears while you scroll and takes you straight to the end of the list, or back to the beginning when you scroll up.

**Settings**
- The tab strip can be at the bottom, in one block with the buttons and, if you moved it there, the search bar. It hides while the keyboard is open. Turn it on in Settings → Tabs and toolbars → "Tab style on phones". On wide screens the strip stays at the top.
- Every settings screen is now divided into named groups, so options that belong together are next to each other.
- More options have an explanation, and many explanations say more about what changes when you turn an option on or off.

**Backups**
- Backups now include the order of your dictionaries, which of them are turned off, and the languages you set for them. You can load a backup before or after choosing the dictionary folder. Backups made in earlier versions don't have this, so save a new one.

**Audio**
- Pronunciations in dictionaries made from DWDS play again. The site moved its recordings, and the old links in the dictionaries stopped working.

## 0.8.1

**New formats**
- ZIM (Wikipedia and other wikis from Kiwix, including split files), Lingoes (LD2, LDX) with embedded images and audio, EPWING and Electronic Book with images, audio, video and custom characters, Aard (AAR) and SDict (DCT).

**Search**
- You can move the search bar to the bottom, next to the buttons: on the home screen, in search and in articles. It moves up with the keyboard while you type and leaves a little more room for articles. Turn it on in Settings → Tabs and bars → “Search field at the bottom”. On wide screens and in the pop-up window it stays at the top.
- Going from an article to search no longer selects the word; the cursor is placed at the end instead. To have typing replace the whole word again, turn on Settings → Search → “Select the word in the search field”. Selected text in input fields now uses the theme colours and is readable in the dark theme.
- The tips on the empty search screen and the buttons below them disappear after your first three lookups. If you've used the app before, you won't see them at all. “Random word” is in the “More” menu.
- Accented forms that have no entry of their own now open the main word first: "fährt" shows "fahren", then the similar-looking "Fahrt". The side panel opens at "fahren" too. This requires Hunspell files for the language.

**Pop-up window**
- Related words are now available in the pop-up window. Tap “Related” to show them instead of the article, starting with the word family: from "ruft" in "Er ruft seine Mutter an", it's one tap to the list and another to "anrufen". With Hunspell files for the language, a form such as "ruft" shows the list for "rufen". “Back” returns to the list, and you can choose another dictionary at the top. Turning off “Related” in Settings → Side panel also hides this button.
- The pop-up window now always has the same height, a little less than half the screen. Previously, its size varied in book readers that report the position of the word, such as Moon+ Reader. If there isn't enough room, the window opens on the other side of the word.

**Related words**
- The app recognises many more translations and synonyms. Previously, it could miss a translation at the end of a meaning or an article, one with a gender mark between its words, one that looked like a part-of-speech label ("a spider", "с трудом"), or one listed alongside a longer expression. Verbs in Czech dictionaries weren't recognised at all.
- There are fewer irrelevant results. Explanations such as "jemand, der singt" or "то, что…" and lists of subjects before a colon are no longer treated as translations. For dictionaries based on Wiktionary, which have an explanation under each translation, the synonyms in it are shown instead.
- Word families now include words with short prefixes that were often missing, such as "ankommen" and "bekommen" for "kommen" or "aanvallen" for "vallen".
- Words whose vowel changes are now recognised as related ("befinden" and "Befund", "sing" and "sang", "recordar" and "recuerdo") if the dictionary's articles confirm the connection.
- In dictionaries that list every form of each word, word families no longer get lost among the forms if you have Hunspell files for the language (`.aff` and `.dic`). Irregular forms such as "gesungen" and "fand" show the word family of their main word if those files include it.
- French and Spanish headwords with an alternative ending ("ogival, ale", "amigo, ga") now have word families and phrases. Words with two-part articles in Cambridge dictionaries ("can", "part") have their topics again. In Webster's, phrases no longer show synonyms of other phrases from the same article.
- The list in the side panel now follows the article you're reading: scroll to another dictionary and the list changes too. It stays put while you open words from it one after another, and you can still choose a dictionary by its name at the top.
- The list now updates when the new word differs only by a capital letter or an accent ("Essen" and "essen").
- If you use related words, your dictionaries will be processed again once after this update.

**Reading**
- Long-press “Contents” to collapse all dictionaries on the page into a list, and again to expand them. The dictionary you're reading stays on screen, and the next word opens as usual.
- Long-press the page buttons to jump to the beginning or end of the page, or the dictionary buttons to jump to the first or last dictionary. This works with the arrows at the sides of the screen and the buttons on the toolbars.
- Double-tap an empty spot in an article to show only that dictionary, including in search and the side panel. Double-tap there or below the article to bring the others back. This is off by default: Settings → Touch and buttons. "Only this dictionary" in an article's menu still does the same and now explains how to bring the others back. While only one dictionary is shown, the groups button displays its name.
- Drag the edge of the side panel, or the handle on it, to resize it. The width is remembered, and Settings → Side panel restores the default. In a narrow panel the text is slightly smaller. Each word now takes up one line, and long ones end with "…".

**Dictionaries**
- You can select several dictionaries and move them together. Long-press a dictionary or tap its handle to select it, then tap others to add them. Drag them, or use the arrows at the bottom to move them up, down or to either end. Dictionaries from different places are gathered together. Tap "Back" or the cross to finish. This works in "My order" and in groups.
- You can now drag a dictionary by long-pressing anywhere in its row, not just by its handle.
- A speaker icon marks dictionaries that have audio, whether it's inside their files, in an archive or folder next to them, or in a separate audio collection. Choose "Only with sound" in the sort menu to show only those. The app checks the file names once, when you first open the list, so this doesn't slow down startup.
- A button next to the path on a dictionary's page opens its folder in the file manager.

**Background work**
- Preparing related words and article search, and indexing new dictionaries, now continue when you switch apps or turn off the screen. Previously, related words stopped immediately and Android could stop the rest at any time. A notification shows which dictionary is being processed and has a Stop button; the work resumes when you open the app. On Android 13 and later, the app asks for permission to show it when you turn on either feature, but the work continues without it. Android 15 and later limit this to six hours a day. Swiping the app away from recent apps stops the work, but the progress is saved.

**Audio**
- Audio and images for DSL and XDXF dictionaries are now found in archives and folders whose names include the dictionary's ".dz": `name.dsl.dz.files.zip`, `name.dsl.dz.files`. Previously, these archives were recognised but never opened, so the audio didn't play.
- Older ADPCM `.wav` recordings, which Android and browsers can't play, now work.
- If a recording can't be played, the message explains why: it's missing, its archive is damaged, or the device doesn't support it.

**Other improvements**
- If Android reclaims the app's memory, the app now reopens the article you were reading at the same place. Previously, it returned to the home screen.
- Error messages now appear in the app's language, for example when a dictionary is damaged, storage is full or a file can't be accessed. The dictionary's page also shows the original English message for bug reports. File sizes use the units of your language.
- Words found in around a hundred dictionaries scroll with less load on the processor, and the dictionary list no longer requests icons that don't exist.

## 0.8.0

**Faster**
- The app opens faster, especially on slow phones. Android draws the home screen itself before the app's built-in browser has started, so you can type or tap a word right away. Dictionaries load in the background as they're needed, and the first search doesn't wait for all of them. After an update, dictionaries are checked as soon as the update is installed, not when you open the app.
- Words from other apps are looked up while the pop-up window is still opening. The window shows the word and its buttons immediately, without sliding in, and the articles appear together a moment later. The next words open even faster, because a closed window leaves its page ready for reuse.
- When Android reclaims memory in the background, the app no longer closes. When you return, the home screen appears immediately and only the page is reloaded.
- New dictionaries are indexed several at a time, using multiple processor cores. If they need a lot of memory, they take turns. Lingvo (DSL) dictionaries also use less processor time.
- Indexing uses much less memory and adapts to how much your phone has. If memory is short or a dictionary has millions of words, some of the data is temporarily written to storage so that Android doesn't close the app. Dictionaries that are already indexed aren't affected.
- When a word isn't in any dictionary, similar words are found faster and appear with the page, without "Nothing found" flashing first.
- The built-in browser no longer checks page addresses with Google services. All of these pages belong to the app itself, but on phones with Google services every page and article had to wait for the check.
- Tapping the search field no longer reads every word of every dictionary.

**Side panel: words**
- You can browse a dictionary's words beside an article. Swipe right on an article, or tap "Side panel" in the "More" menu. The list opens at the current word; tap another word to open it, and swipe left to close the list. You can also add the button to the bottom or top toolbar.
- Drag the handle at the edge to scroll through the whole dictionary, with the first letters shown as you go. Tap the name at the top to change the dictionary. Words you browse this way aren't added to your history, and "Previous word" returns to the one you started from.
- The panel only opens with a long, straight swipe; otherwise the page scrolls as usual. The article stays at the line you were reading when its width changes. In Settings → Side panel you can choose how far to swipe and where to start: anywhere in an article, near the left edge, on the bottom toolbar or nowhere.

**Side panel: related words**
- "Related" in the side panel shows words connected to the current one, based on the dictionary itself: synonyms, antonyms, broader and narrower words, parts, words on the same topic and cross-references. It uses the markup of each format (DSL, MDX, StarDict, Slob, XDXF, dictd, BGL, LSD, GLS) or labels in the text ("Syn.", "син.", "то же, что", "called also", "opposed to", "a kind of").
- Bilingual dictionaries also show words with the same translation, grouped by meaning. Word families are based on patterns the app learns from the dictionary's own word list, with uncertain matches checked against the articles, so no language-specific rules are built in. Phrases containing the word are listed too.
- Every word shown is in the dictionary, so tapping it always opens an article. The list stays while you read its words one after another; tap a word again to see words related to it.
- The app needs to read each dictionary once for this. It takes a few seconds for most, and minutes for the largest ones on slow phones. This starts the first time you open "Related". Other dictionaries follow while the app is open and idle. You can keep searching, startup isn't affected, and the work resumes where it left off if you close the app. If you open "Related" for a dictionary that isn't ready, it goes first, and the list grows without moving what you already see.
- You can hide groups you don't need in Settings → Side panel → "Groups of related words".
- In Settings → Side panel you can turn off the whole panel, including its swipe and button, or just "Words" or "Related". If both are on, the panel opens with the list you choose or the last one you used.

**Dictionaries**
- The Dictionaries screen has separate switches for related words and article search. Below each one you can see which dictionary is being prepared, how many are ready, or that it's waiting. The one you turned on last goes first. New dictionaries are prepared automatically for whichever features are on, and turning a switch off doesn't delete what's ready.
- Pull down on the Dictionaries screen, or tap the arrow next to its title, to find dictionaries that were added, changed or removed in your folders. Only new and changed ones are indexed. Once article search is ready for all dictionaries, you can rebuild it with a button below the list.
- You can sort the dictionary list by name or by date, newest first. This doesn't affect the search order, which you can see again with "My order".
- A dictionary's page shows its description, taken from the file itself or an `.ann` file next to it, along with the file date and the full path with a copy button.
- "All words" keeps its place: after reading a word, go back to the same position in the list with the same filter. The word opens with this dictionary first and the others below, whatever your link settings are, even if the dictionary is off or not in the selected group.
- A dictionary whose index was completed during a folder check is no longer offered for indexing again.

**Audio and scripts**
- Recordings from Wiktionary and other wikis in Slob files now play. Tap one to download and play it; it's saved so it works offline next time. Nothing is downloaded until you tap.
- "Pronounce at once" now plays the recording when you open a word. Previously, the setting did nothing.
- Buttons in dictionaries whose scripts save their settings now work, such as "Examples", "Thesaurus" and "Collocations" in Longman 6 (`lm6.js`). Previously, these scripts failed because articles aren't allowed to store data. Their settings are kept for as long as the article is open.

**Other improvements**
- The app now uses the whole screen. Articles and lists extend behind the status bar, search bar, tabs and bottom toolbar, right to the edges. With "Hide the bars while scrolling" on, an article's toolbars and tabs disappear as you scroll down and return as you scroll up.
- Phrases are found by the forms of their words, using the same Hunspell dictionaries as single words: `took out → take out`. This also works within a longer text selection.
- "Keyboard right at the start" (Settings → Search) opens the app ready for typing. It's off by default.
- "Reset settings" (Settings → History and data) restores the defaults. Dictionaries, groups, favourites, notes, history and statistics are kept.
- In newer FreeDict files (dictd), "Synonyms", "see" and examples now start on their own lines.

**Fixed**
- The "Only the same dictionary" option for links no longer sticks to a word. When you open the word from search later, all dictionaries are shown again.
- On Android 10 and earlier, articles opened from search no longer stay confined to the area above a keyboard that has already closed.
- The pop-up window keeps its toolbar at the bottom after you use the keyboard in it.

## 0.7.3

- Dictionaries made from wikis, such as Slob files of Wikipedia and Wiktionary, only contain links to their images. You can now load them for an article with "Load pictures from the internet" in its menu, or by tapping an image placeholder. The card shows the progress, and the images stay available offline. An optional setting, off by default, loads Wikimedia images automatically.
- The Android app now asks for internet access to do this and doesn't go online for anything else. Its pages, including articles and their scripts, can't load anything from the network. Frames that a script adds to an article are removed, and a script can open a site in the browser only right after you tap its own article.
- A new look by [DmitryN71](https://github.com/DmitryN71): a floating bottom toolbar, rounded lists and menus that open from the bottom.
- App colours: eight accents or your own, five palette styles, a black background for AMOLED screens, high contrast and, on Android 12 and later, colours from your wallpaper. Colours you chose earlier are kept.
- A simpler home screen with search, open tabs and recent words. "Words" and "In articles" appear when you start a search, and there's a random word button next to "Recent". "How it works" is shown until you have words in your history; after that you'll find it in Settings.
- No more white flash when the app starts in the dark theme.
- On Android 12 and later, the app and articles use the system font. Dictionaries with their own font keep it.
- In the dark theme, dark symbols, formulas and diagrams on a transparent background (PNG and GIF) are lightened so you can see them. You can turn this off in Settings → Articles → "Lighten dark drawings", or for a single dictionary.
- When you follow a link in an article, the same dictionary comes first. In Settings → Articles you can choose to show only that dictionary, with a button for the others, or keep the usual order.
- Fixed "Web page not available" appearing instead of an article when your own JavaScript or a dictionary's scripts followed links themselves (`location.href = 'entry://word'`).
- Links to a section of an article, as in Oxford dictionaries, now open that section instead of the beginning. Words found with the search inside an Oxford article now open. Previously, the article came back with that search still on top.
- "More" on the main toolbar contains everything that isn't on the toolbar, including statistics and review. If you've customised your toolbar, it keeps its buttons and gets "More" at the end.
- MDict dictionary titles no longer show codes like `&#x27;`.
- XDXF revision 34 dictionaries are displayed according to their structure: meanings are numbered, and spaces and line breaks in the file no longer leave gaps. Synonyms (=), antonyms (≠), other related words (→) and topics (#) have their own symbols. Audio and images referenced in `lctn` are found.
- Dictionaries with nested indents, such as StarDict files converted from DSL, no longer squeeze the text into a narrow column. The headword is no longer shown twice in StarDict articles in XDXF.

## 0.7.2

- You can add your own JavaScript to articles alongside your CSS: one script for all dictionaries (Settings → Articles) and one for each dictionary ("Look of articles"). Scripts are off until you turn them on, and loading a backup turns them off again. See `docs/STYLES.md` for what a script can and can't do.
- Articles can no longer navigate their frame to a website, and can open a site in the browser only right after a tap.

## 0.7.1

The first public version, released under the GNU GPL 3 or later.

- A new icon, with a monochrome version for themed icons on Android 13.
- "About the app" in Settings shows the version, the source code and the licence texts.
- The tab strip appears from the first word, with a button to open another tab. Previously, new users never saw it. An optional setting opens every word in its own tab. Backups now include open tabs.
- MDict files with LZO compression are read with a different library whose licence is compatible with GPL 3.
- Public builds are signed with a new key, so they can't be installed over earlier test builds. Save a backup in the old app, uninstall it, install the new one and load the backup.

## 0.6.1

- Toolbar button labels no longer disappear when the system font size is large.

## 0.6.0

- Article search now has a switch below the search field, "Words" and "In articles", and its own place in Settings. The screen explains quotes and the asterisk with examples you can tap.
- You can arrange the toolbars on a preview of the screen that shows where each one appears.
- Labels are now shown under all toolbar buttons or none.
- The page-turning arrows are now at the sides of the screen and have their own setting. E-reader mode no longer adds buttons.

## 0.5.1

**Before you update**
- The app's identifier is now `io.github.teith.notadict`. Android treats it as a different app, so it's installed next to 0.5 and starts empty. To move your data, go to "Settings → History and data → Backup → Save" in the old app, then choose the same dictionary folder in the new one and load the file there. After that you can uninstall the old app. Groups and the order of dictionaries are kept if the folder is the same.

**Fixed**
- Android saved backups and tables as `.json.txt` and `.csv.txt`, and sometimes wouldn't let you select such a backup. File names are now correct, and you can select any file.
- Loading a backup or favourites did nothing on Android devices with an old WebView.
- The favourites star and the bottom toolbar no longer flicker when you switch to a tab that hasn't loaded yet.
- In Moon+ Reader, the pop-up window now uses the space the reader leaves for it.

## 0.5.0

The app, formerly LutraDict, is now called notadict.

**New**
- The interface is available in 30 languages, including Arabic, Hebrew and Persian with right-to-left layout.
- You can add, remove and move toolbar buttons.
- Settings are organised into categories and searchable.
- Each dictionary can have its own colours, text size and CSS.
- Each article has its own menu: copy, share, play, show only this dictionary, or turn it off for now.
- A short guide, "How it works".

**Word forms**
- Word forms, including irregular ones, are found with Hunspell dictionaries, and the article shows the match: `went → go`.

**Pop-up window**
- It takes up half the screen and moves between the top and bottom so that the selected word stays visible.

**Navigation**
- Buttons below an article have labels. The back button shows the word it returns to.
- "Back" from an article returns to the list you chose the word from.
- Long-pressing a word selects it, as in other apps. "+" next to "Look up" opens it in a new tab. You can restore the previous behaviour in Settings.
- Long presses no longer select parts of the interface. You can close sheets by pulling them down.

**Dictionary styles**
- Classes, addresses, `@import`, conditions and encodings of styles in MDX and MDD now work the way dictionaries expect.
- The dark theme supports CSS variables and SVG.

**Fixed**
- The dictionary list in "Progress" no longer cuts off names and bars.
- The tab count is hidden when the tab strip is visible.

## 0.4.0

**Faster**
- Open words and collapsed articles stay in memory, so switching tabs and expanding articles doesn't reload anything.
- Styles and images from large MDD files are loaded when needed instead of being included in every article.

**Easier to use**
- The system Back button first closes whatever is open, then goes from the article to the list, then leaves the app.
- A new bottom toolbar, with the tab strip on by default.
- Dictionaries and groups are on one screen, with compact rows, smooth dragging and buttons to move items up and down.

**New**
- An e-reader mode. You can also turn pages with arrows and the volume keys without it.
- Your own translations and notes, shown in the article.
- Progress: words, days and dictionaries.
- Spaced repetition of starred words, reading a text word by word, and a random word.
- Backup of favourites, notes, statistics and settings in one file.

**Android**
- The minimum supported version is now Android 5.
- The app follows the system theme even when an old WebView doesn't report it.
