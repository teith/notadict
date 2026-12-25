// What the reader has chosen. Kept in the browser storage of the app itself.
import type { ButtonId, Place } from './bars.svelte';

export const load = <T,>(key: string, or: T): T => {
  try {
    return JSON.parse(localStorage.getItem(key) ?? '') ?? or;
  } catch {
    return or;
  }
};
export const store = (key: string, v: unknown) => localStorage.setItem(key, JSON.stringify(v));

export interface Group {
  id: string;
  name: string;
  /** Ids in the order of search. Some may be missing for now. */
  dicts: string[];
  /** Where new favourites go while the group is in use. */
  folder?: string;
}
/** A bar arranged by the reader. */
export interface Bar {
  list: ButtonId[];
}
export interface Site {
  name: string;
  url: string;
}
export interface Palette {
  bg?: string;
  card?: string;
  accent?: string;
}
/** How articles of one dictionary differ from the rest. What is missing is as for all. */
export interface View {
  colors?: number;
  /** In percent of the common size. */
  scale?: number;
  css?: string;
  js?: string;
}
const eink = /boox|onyx|pocketbook|likebook|meebook|inkbook|tolino|kobo|kindle|nook|bigme|dasung|boyue/i.test(navigator.userAgent);
const defaults = {
  /** Of the interface, see languages.ts; empty for the language of the system. */
  lang: '',
  theme: '' as 'light' | 'dark' | '',
  scale: 100,
  condensed: false,
  /** Optional parts of articles are visible from the start. */
  extra: false,
  stress: false,
  /** 0 the dictionary's own colours, 1 adapted in the dark theme, 2 always. */
  colors: 1,
  colored: false,
  collapseAfter: 0,
  stopAfter: 0,
  autoplay: false,
  /** Pictures that articles only link to come from the internet by themselves. */
  wikiPictures: false,
  /** The reader was told once that there is such a setting. */
  picturesOffered: false,
  tapWord: true,
  /** Arrows at the sides of the screen: none, between dictionaries, or by a screen. */
  arrows: (eink ? 'pages' : '') as '' | 'dicts' | 'pages',
  /** For electronic ink: no animation, no swipes, plain black on white. */
  reader: eink,
  /** Volume keys turn pages. */
  volumeKeys: false,
  /** Keep count of words looked up. */
  stats: true,
  hideBars: false,
  popupFull: false,
  /** Bars the reader has arranged; the others are as they come. */
  bars: {} as Partial<Record<Place, Bar>>,
  /** Words under the buttons of the bars. */
  captions: true,
  historySize: 500,
  matches: 50,
  /** How many words may stand before the query in a phrase. */
  deep: 1,
  /** The reader's own sets of dictionaries. */
  groups: [] as Group[],
  /** Id of the group in use; empty for all dictionaries. */
  group: '',
  /** How open tabs are shown on a phone: a strip, or a number that leads to cards. */
  tabs: 'strip' as 'cards' | 'strip',
  /** Every word opens in a tab of its own, not in place of the one being read. */
  eachTab: false,
  /** Holding a word in an article opens it in a new tab instead of selecting it. */
  holdTab: false,
  /** New tabs wait until they are chosen. */
  tabsBehind: true,
  /** Web pages about a word; its place in the address is %GDWORD%, as in GoldenDict. */
  sites: [] as Site[],
  /** By ids of dictionaries. */
  views: {} as Record<string, View>,
  cssLight: '',
  cssDark: '',
  /** Whether scripts of the reader run in articles at all. */
  scripts: false,
  /** The one for all dictionaries. */
  js: '',
  light: {} as Palette,
  dark: {} as Palette,
};
export type Prefs = typeof defaults;

/** Grows when a default changes for those who already have the app. */
const VERSION = 6;
const kept = load<Partial<Prefs> & { version?: number }>('prefs', {});
if ((kept.version ?? 0) < 4) delete kept.tabs;
if ((kept.version ?? 0) < 5) delete kept.holdTab;
if ((kept.version ?? 0) < 6) {
  if (!kept.arrows) delete kept.arrows;
  // Arrows used to be put among the buttons.
  for (const own of Object.values(kept.bars ?? {}) as (Bar & { arrows?: string })[]) {
    if (own.arrows) own.list = own.list.filter((id) => !['pageDown', 'pageUp', 'nextDict', 'prevDict'].includes(id));
    delete own.arrows;
  }
}

export const prefs: Prefs & { version: number } = $state({ ...defaults, theme: load('theme', ''), ...kept, version: VERSION });
/** Cards folded for good. */
export const closed = $state<Record<string, boolean>>(load('closed', {}));

$effect.root(() => {
  $effect(() => store('prefs', prefs));
});
// The app and its popup may be open at the same time.
window.addEventListener('storage', (e) => {
  if (e.key === 'prefs' && e.newValue !== JSON.stringify(prefs)) Object.assign(prefs, load('prefs', {}));
});

/** Black or white, whichever is readable on the colour. */
export function ink(color: string) {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16));
  return 0.299 * r + 0.587 * g + 0.114 * b > 150 ? '#111' : '#fff';
}

/** Applies the colours to the app; articles get the rest through `look`. */
export function paint(dark: boolean) {
  const root = document.documentElement;
  const p = dark ? prefs.dark : prefs.light;
  root.dataset.theme = dark ? 'dark' : 'light';
  root.classList.toggle('reader', prefs.reader);
  const set = (name: string, v?: string) => (v ? root.style.setProperty(name, v) : root.style.removeProperty(name));
  set('--bg', p.bg);
  set('--card', p.card);
  set('--accent', p.accent);
  set('--on-accent', p.accent && ink(p.accent));
  return getComputedStyle(root).getPropertyValue('--bg').trim();
}

export function look(dark: boolean) {
  const accent = (dark ? prefs.dark : prefs.light).accent;
  return {
    dark,
    condensed: prefs.condensed,
    extra: prefs.extra,
    stress: prefs.stress,
    colors: prefs.colors,
    tap: prefs.tapWord,
    hold: prefs.holdTab,
    css: (prefs.reader ? `:root{--notadict-fg:${dark ? '#fff' : '#000'}!important;--notadict-dim:${dark ? '#ccc' : '#333'}!important}*{transition:none!important;animation:none!important}` : '') + (accent ? `:root{--notadict-link:${accent}!important}` : '') + (dark ? prefs.cssDark : prefs.cssLight),
    js: prefs.scripts && prefs.js.trim() ? [prefs.js] : [],
  };
}
/** The common look with what was chosen for one dictionary. */
export function lookOf<T extends Omit<Look, 'scale'>>(id: string, all: T): T {
  const v = prefs.views[id];
  if (!v) return all;
  return {
    ...all,
    colors: v.colors ?? all.colors,
    css: v.css ? `${all.css}\n${v.css}` : all.css,
    js: prefs.scripts && v.js ? [...all.js, v.js] : all.js,
  };
}
export type Look = ReturnType<typeof look> & { scale: number };
