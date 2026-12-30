# CSS of dictionaries, your own CSS and JavaScript

## What a dictionary brings

Articles in MDX, MDD, Slob, ZIM and Aard are web pages with styles, pictures and scripts of their own. They are shown as they are: each dictionary in an isolated frame that sees neither the app, nor other dictionaries, nor the network.

- A `.css` file next to the dictionary wins over the one with the same name inside the MDD, as in GoldenDict.
- A `.css` file next to an MDX and named like it (`name.css` for `name.mdx`) is applied even when the articles do not mention it.
- Addresses such as `/img/x.png` or `../x.png` and `@import` are looked up inside the dictionary. Styles from the internet are not loaded.
- Pictures from the internet, which wikis in Slob files have, are loaded when you choose it in the menu of an article, or at once if you turn that on in Settings → Articles. The second way is for the sites of Wikimedia only and for 40 pictures of an article at most. The app loads them, not the article, and keeps up to 200 MB of them, so that none is loaded twice. They go away when the dictionary is deleted in the app.
- Recordings from the internet, as in Wiktionary, are loaded by a tap only and kept together with the pictures. In place of an `<audio>` that has its files on sites there is a `button[data-notadict-sound]`; a link right to a recording on `upload.wikimedia.org` plays it as well.
- `media="print"` and alternate style sheets are not applied on the screen.
- `prefers-color-scheme` follows the theme of the app, not that of the system.

DSL, LSD, StarDict and the other formats have no CSS. Their markup is turned into HTML and gets the styles of the app (`crates/core/assets/markup.css`).

## Dark theme

Most dictionaries are drawn for white paper. In the dark theme the app keeps the hues of their colours and changes the lightness until the text can be read. This includes CSS variables, inline styles and SVG. PNG and GIF drawings in dark ink on a transparent background, such as signs and formulas, get light. Photos, pictures in several colours and animations stay as they are.

"Adapt text colours" in the settings of articles chooses where this happens: nowhere, in the dark theme, or in both. "Lighten dark images" under it leaves drawings, SVG included, as they are when it is off.

## Your own CSS

- For all articles: Settings → Articles, separately for the light and the dark theme.
- For one dictionary: the menu of an article → About this dictionary → Article appearance. You can also set the text size, adapt colours and lighten images there.

Your CSS comes after the styles of the dictionary, and that for one dictionary comes last. Conditions work in it:

```css
a { color: #304ffe }
@media (prefers-color-scheme: dark) {
  a { color: #9fc2ff }
}
```

The app sets these variables on the root of every article:

| Variable | What it colours |
|---|---|
| `--notadict-fg` | text |
| `--notadict-dim` | less important text |
| `--notadict-link` | links |
| `--notadict-accent` | notes and labels |
| `--notadict-line` | lines between articles |

`--notadict-font` is the font of the system, on Android 12 and newer. A dictionary with a font of its own keeps it.

Attributes of the root element tell more: `data-theme` (`light` or `dark`) and `data-format` (`mdx`, `dsl` and so on).

## Your own JavaScript

Off until you turn it on: Settings → Articles → Custom JavaScript for articles. There is one script for all articles, and one for each dictionary under "Article appearance". Loading a backup turns scripts off again, because the file may come from someone else.

Scripts run at the end of the page, the common one first, before `DOMContentLoaded`. A mistake is shown above the article with its line. For example, to open everything a dictionary has folded:

```js
document.querySelectorAll('details').forEach((d) => (d.open = true));
```

Links inside a dictionary can be followed as in GoldenDict: `location.href = 'entry://word'`. `entry://word#name` leads to the element with that `id` or `name`, and so does a link to an entry such as `x-ab-12` when the article has an element named `x-ab-12` or `ab-12`. If a script takes the article to any other address, the app brings the article back.

A script has the same rights as the scripts of the dictionary, no more. It can read and change its own article. It cannot:

- call the app, read your files, favourites or notes;
- see articles of other dictionaries;
- load anything from the internet by usual means, or take its frame to a site;
- show system dialogs or keep data: `localStorage`, `sessionStorage` and cookies work, but only as long as the article is open;
- open a site in the browser on its own, unless you have touched that article a moment before.

The Android app has access to the internet since it can load pictures and recordings. Its pages do not: network loads are turned off for the whole WebView, and these files come through code of their own, over HTTPS, without redirects. This and the policy of pages do not cover WebRTC, so the app removes it from articles, and frames inside articles too, because they would have it anew.

It can still look up words and get in the way: a script that never ends freezes the app. Then start the app again and turn scripts off before opening an article. Paste only code you trust.
