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
cargo run --release --example dictcli -p dict-core -- <folder> <cache> suggest '{"query":"horse"}'
```

`cargo test --workspace` also builds the desktop app and needs GTK on Linux.

## Old WebViews

The app has to work in WebView 52, which came with Android 7.

- JavaScript is compiled for Chrome 51 into plain scripts, put together in `vite.config.ts`: one that the app begins with, and one for each `import()`. What is missing at run time comes from `ui/src/old.ts`: `lib` in `ui/tsconfig.json` allows only what is there.
- CSS is not compiled. `gap` in flex rows does nothing before Chrome 84: rows that need it have margins under `.nogap` in `app.css`. `inset`, `:is()` and `aspect-ratio` are missing too.
- Files in `crates/core/assets` go into articles as they are, without any compilation.
- WebView 83 and older do not tell the page about the theme of the system, so the app asks Android.

## Emulator without KVM

Where there is no hardware virtualisation the app shows a white page in the emulator because of a mistake in the emulator itself. `scripts/patch_emulator.py` fixes it in the emulator 37.3.10; phones do not have it. Start Android 7 with two cores, with four it hangs.
