// What the reader has chosen. Kept in the browser storage of the app itself.
import type { ButtonId, Place } from './bars.svelte';
import * as colors from './colors';
import { later } from './later';
import {
  applySchemeToRoot,
  applySystemFont,
  articleThemeCss,
  buildSystemFontCss,
  type M3ColorScheme,
  type SystemDynamicColors,
  type SystemFontInfo,
} from './theme';

export const load = <T,>(key: string, or: T): T => {
  try {
    return JSON.parse(localStorage.getItem(key) ?? '') ?? or;
  } catch {
    return or;
  }
};
export const store = (key: string, v: unknown) => localStorage.setItem(key, JSON.stringify(v));
/** For what only saves time: there may be no room for it. */
export function cache(key: string, v: unknown) {
  try {
    store(key, v);
  } catch {}
}

/** What the dictionaries of a group have in common, see rules.ts. An empty list asks for nothing. */
export interface Rule {
  from: string[];
  to: string[];
  /** The other direction is as good. */
  both: boolean;
  kinds: string[];
  /** Words of the name: one of the first and none of the second. */
  has: string[];
  not: string[];
  formats: string[];
  sound: boolean;
}
export interface Group {
  id: string;
  name: string;
  /** Ids in the order of search. Some may be missing for now. */
  dicts: string[];
  /** Where new favourites go while the group is in use. */
  folder?: string;
  /** Made by itself, of all dictionaries of these languages or of this folder: new ones join it, whatever its name is now. */
  auto?: { by: 'folders' | 'languages'; of: string };
  /** Conditions set by the reader: whatever meets them is in the group. */
  rule?: Rule;
  /** Ids that the reader put into a group with conditions by hand. They stay whatever the conditions are. */
  own?: string[];
  /** Ids that the reader took out of such a group. They do not come back with the next look at the folders. */
  out?: string[];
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
  pictures?: boolean;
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
  /** Dark drawings get light where text does in the dark theme. */
  pictures: true,
  colored: false,
  collapseAfter: 0,
  stopAfter: 0,
  /** After a link in an article: its dictionary comes first, or alone, or as usual. */
  linkDict: 'first' as 'first' | 'only' | '',
  autoplay: false,
  /** Pictures that articles only link to come from the internet by themselves. */
  wikiPictures: false,
  /** The reader was told once that there is such a setting. */
  picturesOffered: false,
  /** The app looks for new versions of itself. */
  updates: true,
  tapWord: true,
  /** Two taps on an empty place of an article leave only its dictionary, two more bring back the others. */
  doubleTap: false,
  /** Where a swipe that opens the words of a dictionary may begin: anywhere in an article, near the edge, on the bar at the bottom, or nowhere. */
  swipe: 'page' as 'page' | 'edge' | 'bar' | '',
  /** How far a finger has to go for it: 0, 1 or 2. */
  swipeFar: 1,
  /** The reader was told once that this can be set. */
  swipeTold: false,
  /** All words of the dictionary are one of the lists in the side panel. */
  panelWords: true,
  /** How wide the reader has made it, in pixels; 0 for as wide as the app thinks best. */
  panelWidth: 0,
  /** Which list it opens with when it has both; empty for the one that was seen last. */
  panelFirst: '' as '' | 'words' | 'related',
  /** The side panel shows related words, not all words of the dictionary. */
  panelRelated: false,
  /** Each of the two lists is that of all dictionaries that have the word, not of one. */
  panelAllWords: true,
  panelAllTied: true,
  /** A word of such a list first shows the dictionaries that have it. */
  panelAsk: false,
  /** Groups of related words that are open in it. */
  panelOpened: [] as string[],
  /** Kinds of related words that are not shown. */
  relatedOff: [] as string[],
  /** There is a side panel, and it has a list of related words. */
  panel: true,
  panelTied: true,
  /** Related words are wanted without the side panel: the popup has them too. */
  tiedApart: false,
  /** The reader has opened that list, or asked for it. Before that no dictionary is read for it. */
  tiedUsed: false,
  /** The search in the text of articles is prepared for all dictionaries, but for those with these ids. */
  textsAhead: false,
  textsNot: [] as string[],
  /** Arrows at the sides of the screen: none, between dictionaries, or by a screen. */
  arrows: (eink ? 'pages' : '') as '' | 'dicts' | 'pages',
  /** For electronic ink: no animation, no swipes, plain black on white. */
  reader: eink,
  /** The field for a word stands above the buttons at the bottom, in one block with them. */
  searchLow: false,
  /** The word in the field is selected when somebody goes there from an article: the first letter takes its place. */
  selectWord: false,
  /** The search in open articles finds only the word itself, not a part of another one. */
  findExact: false,
  /** It tells capital letters from small ones. */
  findCase: false,
  /** The app opens ready for typing. */
  keyboard: false,
  /** Volume keys turn pages. */
  volumeKeys: false,
  /** Keep count of words looked up. */
  stats: true,
  /** Bars of an article go away while it is scrolled down. Not everybody likes them to jump back and forth. */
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
  /** Ids of dictionaries that cards for other apps are made from, the first one first; empty for the order of the search. */
  cards: [] as string[],
  /** Id of the group in use; empty for all dictionaries. */
  group: '',
  /** The languages searched in last, as a group that the app makes up itself. Its id is `lang:en` or `lang:en-ru`. */
  inLang: null as Group | null,
  /** How the list of dictionaries is shown. The order of search is the reader's own in any case. */
  dictsBy: '' as '' | 'name' | 'date' | 'words',
  /** How open tabs are shown on a phone: a strip above the article or at the bottom, or a number that leads to cards. */
  tabs: 'strip' as 'cards' | 'strip' | 'low',
  /** What the screen with all open tabs looks like. */
  tabsAll: 'cards' as 'cards' | 'list',
  /** A finger that goes sideways over the buttons under an article leafs through tabs. */
  swipeTabs: true,
  /** How strongly the phone ticks when another tab is under that finger, up to 100; 0 for not at all. */
  tickPower: 20,
  /** Icons of the dictionaries that have the word, in a row above the article or at the bottom. */
  dictIcons: '' as '' | 'top' | 'low',
  /** Their names stand beside the icons. */
  dictNames: false,
  /** Every word opens in a tab of its own, not in place of the one being read. */
  eachTab: false,
  /** Holding a word in an article opens it in a new tab instead of selecting it. */
  holdTab: false,
  /** Holding a word shows its short translation; the finger selects when it goes on from there. */
  holdBrief: false,
  /** Size of its letters in pixels. */
  briefSize: 15 as 13 | 15 | 18 | 22,
  /** At most so many meanings of a word. */
  briefMost: 4 as 1 | 2 | 4,
  /** What stands there beside the translation: the word, how it sounds, the name of the dictionary. */
  briefWord: false,
  briefSound: false,
  briefDict: false,
  /** Ids of the dictionaries it comes from, the first one first; empty for the order of the search. */
  briefFrom: [] as string[],
  /** Whose text two fingers make larger or smaller: of the article under them, or of all; empty for nobody's. */
  pinch: 'one' as 'one' | 'all' | '',
  /** A swipe from a word, the way that closes the side panel, opens it in a new tab. Holding can select meanwhile. */
  swipeTab: false,
  /** The same swipe from selected text opens all of it. */
  swipePhrase: false,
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
  /** Colours from the wallpaper, Android 12 and newer. */
  useDynamicColor: false,
  /** One of the presets in theme.ts or #RRGGBB. */
  accentColor: 'teal',
  paletteStyle: 0,
  amoledBlack: false,
  highContrast: false,
};
export type Prefs = typeof defaults;

/** Grows when a default changes for those who already have the app. */
const VERSION = 10;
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

// Trial builds turned these on for everybody.
if (kept.version === 7) delete kept.hideBars;
if ((kept.version ?? 0) < 9) kept.tiedUsed = !!kept.panelRelated;
// Trial builds had it off until the reader was asked.
if ((kept.version ?? 0) < 10) delete kept.updates;

export const prefs: Prefs & { version: number } = $state({ ...defaults, theme: load('theme', ''), ...kept, version: VERSION });
/** Whether all dictionaries are to be read for related words. */
export const tiedOn = () => tiedMay() && prefs.tiedUsed;
/** A side panel that the reader has turned off stays so. */
export function setTied(on: boolean) {
  if (on) prefs.tiedUsed = true;
  if (!prefs.panel) prefs.tiedApart = on;
  if (prefs.panel || on) prefs.panelTied = on;
}
/** Whether there is a side panel. Without any list it would be empty. */
export const panelOn = () => prefs.panel && (prefs.panelWords || prefs.panelTied);
export function setPanel(on: boolean) {
  prefs.panel = on;
  prefs.tiedApart = false;
  if (on && !panelOn()) prefs.panelWords = true;
}
/** Whether related words are shown anywhere: in the side panel, and in the popup, which has a button for them. */
export const tiedMay = () => (prefs.panel || prefs.tiedApart) && prefs.panelTied;
/** Turns one of its lists on or off. With the last one the panel goes, and comes back with it. */
export function setList(name: 'panelWords' | 'panelTied', on: boolean) {
  if (!on && !prefs[name === 'panelWords' ? 'panelTied' : 'panelWords']) prefs.panel = false;
  else if (name === 'panelTied') setTied(on);
  else prefs.panelWords = on;
}
/** Which of the lists is on the screen. */
export const tiedSeen = () => prefs.panelTied && (prefs.panelRelated || !prefs.panelWords);
/** Whether that is the list of all dictionaries together. */
export const allSeen = () => (tiedSeen() ? prefs.panelAllTied : prefs.panelAllWords);
/** Everything as it comes with the app, but for what belongs to the dictionaries and to the history. */
export function resetPrefs() {
  const { groups, group, inLang, cards, briefFrom, picturesOffered, swipeTold, historySize } = prefs;
  // A shorter history would lose words with the next one.
  const kept = { groups, group, inLang, cards, briefFrom, picturesOffered, swipeTold, historySize: Math.max(historySize, defaults.historySize) };
  Object.assign(prefs, JSON.parse(JSON.stringify(defaults)), kept);
}
/** The palette of the system. The last one is kept, so that a start does not blink. */
export const systemDynamic = $state<SystemDynamicColors>(load('systemColors', { supported: false }));
export function setSystemDynamic(colors: SystemDynamicColors) {
  // It comes with every return to the app, mostly the same.
  if (JSON.stringify(colors) === JSON.stringify(load('systemColors', null))) return;
  store('systemColors', colors);
  const { supported, seed, light, dark } = colors;
  Object.assign(systemDynamic, { supported, seed, light, dark });
}
/** The font of the system, Android 12 and newer. */
export const systemFont = $state<SystemFontInfo & { baseUrl?: string }>(load('systemFont', { available: false }));
applySystemFont(systemFont, systemFont.baseUrl);
export function setSystemFont(info: SystemFontInfo, baseUrl?: string) {
  const { available, id, variable, single, cyrFallback, cyrVariable, cyrSingle } = info;
  const now = { available, id, variable, single, cyrFallback, cyrVariable, cyrSingle, baseUrl };
  // Kept like the colours: letters would change their shape a moment after the start.
  if (JSON.stringify(now) === JSON.stringify(load('systemFont', null))) return;
  cache('systemFont', now);
  Object.assign(systemFont, now);
  applySystemFont(info, baseUrl);
}
/** Cards folded for good. */
export const closed = $state<Record<string, boolean>>(load('closed', {}));

later(() => {
  $effect.root(() => {
    $effect(() => store('prefs', prefs));
  });
});
// The app and its popup may be open at the same time.
window.addEventListener('storage', (e) => {
  if (e.key === 'prefs' && e.newValue !== JSON.stringify(prefs)) Object.assign(prefs, load('prefs', {}));
});

/** The colours of both themes as they came out the last time, and what they came from. */
const counted = load<Record<string, { of: string; scheme: M3ColorScheme }>>('schemes', {});
/** Counts them; there once it was needed. */
let build = $state.raw<typeof import('./scheme').buildColorScheme>();

function schemeOf(dark: boolean) {
  const config = {
    dark,
    useDynamicColor: prefs.useDynamicColor,
    accentColor: prefs.accentColor,
    paletteStyle: prefs.paletteStyle,
    amoledBlack: prefs.amoledBlack,
    highContrast: prefs.highContrast,
    own: dark ? prefs.dark : prefs.light,
  };
  // Another version may count in another way.
  return { config, theme: dark ? 'dark' : 'light', of: JSON.stringify([__APP_VERSION__, config, prefs.useDynamicColor && systemDynamic]) };
}
/** What the colours of a theme come from. */
export const tint = (dark: boolean) => schemeOf(dark).of;
const learnColors = async () => void (build ??= (await import('./scheme')).buildColorScheme);
// Those that the app comes with need no counting.
for (const dark of [true, false]) {
  const { config, theme, of } = schemeOf(dark), own = dark ? colors.dark : colors.light;
  if (JSON.stringify(config) === JSON.stringify(own.config)) counted[theme] = { of, scheme: own.scheme };
}
/** The app starts when it has colours for both themes. */
export const colored = [true, false].every((dark) => counted[schemeOf(dark).theme]) ? Promise.resolve() : learnColors().then(() => [true, false].forEach(activeScheme));

/** The active Material 3 Expressive color scheme. */
export function activeScheme(dark: boolean) {
  const { config, theme, of } = schemeOf(dark);
  if (counted[theme]?.of !== of) {
    // The former ones will do for the moment that it takes.
    if (!build) void learnColors();
    else {
      counted[theme] = { of, scheme: build(config, systemDynamic) };
      cache('schemes', counted);
    }
  }
  return counted[theme].scheme;
}

/** The theme on the screen now. */
export const painted = $state<{ theme: 'light' | 'dark' }>({ theme: 'light' });

let applied = '';
let bg = '';
/** Applies the colours to the app; articles get the rest through `look`. */
export function paint(dark: boolean) {
  const all = [activeScheme(dark), dark, prefs.reader, dark ? prefs.dark : prefs.light] as const;
  // The same ones would have the whole page styled anew.
  if (applied === (applied = JSON.stringify(all))) return bg;
  bg = applySchemeToRoot(document.documentElement, ...all);
  // For the next start, see index.html.
  const theme = dark ? 'dark' : 'light';
  painted.theme = theme;
  const paper = load<Record<string, string>>('paper', {});
  if (paper[theme] !== bg) store('paper', { ...paper, [theme]: bg });
  return bg;
}

export function look(dark: boolean) {
  const theme = articleThemeCss(activeScheme(dark), dark, prefs.reader, dark ? prefs.dark : prefs.light);
  const font = buildSystemFontCss(systemFont, systemFont.baseUrl, '--notadict-font');
  return {
    dark,
    condensed: prefs.condensed,
    extra: prefs.extra,
    stress: prefs.stress,
    colors: prefs.colors,
    pictures: prefs.pictures,
    tap: prefs.tapWord,
    hold: prefs.holdTab,
    css: font + theme + (dark ? prefs.cssDark : prefs.cssLight),
    js: prefs.scripts && prefs.js.trim() ? [prefs.js] : [],
  };
}
/** Changes how articles of one dictionary look. Only what differs from the others is kept. */
export function setView(id: string, part: View) {
  const next: View = { ...prefs.views[id], ...part };
  if (next.colors === undefined) delete next.colors;
  if (next.pictures === undefined) delete next.pictures;
  if (!next.scale || next.scale === 100) delete next.scale;
  if (!next.css?.trim()) delete next.css;
  if (!next.js?.trim()) delete next.js;
  if (Object.keys(next).length) prefs.views[id] = next;
  else delete prefs.views[id];
}
/** The size of its text in percent of the common one. */
export const sizeOf = (id: string) => prefs.views[id]?.scale ?? 100;
/** A size of text that can be chosen. */
export const sizeNear = (percent: number) => Math.min(300, Math.max(50, Math.round(percent / 5) * 5));
/** The common look with what was chosen for one dictionary. */
export function lookOf<T extends Omit<Look, 'scale'>>(id: string, all: T): T {
  const v = prefs.views[id];
  if (!v) return all;
  return {
    ...all,
    colors: v.colors ?? all.colors,
    pictures: v.pictures ?? all.pictures,
    css: v.css ? `${all.css}\n${v.css}` : all.css,
    js: prefs.scripts && v.js ? [...all.js, v.js] : all.js,
  };
}
export type Look = ReturnType<typeof look> & { scale: number };
