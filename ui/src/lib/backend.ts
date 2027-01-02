// The one place that knows whether we are in an app or in a browser.
import { convertFileSrc, invoke } from '@tauri-apps/api/core';
// Left out of app builds, see vite.config.ts.
import { browser } from '#browser';
import type { Edges } from './edges.svelte.ts';
import type { Look } from './settings.svelte.ts';
import type { SystemDynamicColors, SystemFontInfo } from './theme';

/** How many bytes the files for each purpose take. */
export type Room = Record<'words' | 'related' | 'texts' | 'web', number>;

export interface Dict {
  id: string;
  name: string;
  format: string;
  /** Language codes; empty when unknown. */
  from: string;
  to: string;
  /** The dictionary's own languages, when the user chose others. */
  own: [string, string] | null;
  /** What the dictionary calls itself, when the user gave it another name. */
  title: string | null;
  path: string;
  size: number;
  /** The size of the files with its articles: the main one may only tell about them. 0 when nobody knows yet. */
  body: number;
  words: number;
  enabled: boolean;
  state: 'new' | 'ready' | 'error';
  error: string;
  /** The text of articles is indexed. */
  texts: boolean;
  /** It may have a picture of its own, see `icon`. */
  picture: boolean;
}
export interface Suggestions {
  /** `inner` words have the query in the middle. */
  words: { word: string; dicts: number; inner: boolean }[];
  similar: boolean;
  /** The query was a pattern such as `*ing`. */
  mask?: boolean;
}
/** Which dictionaries to search in, in this order; all enabled ones by default. */
export interface Within {
  dicts?: string[];
  /** One more before them, even if it is off. */
  first?: string;
}
export interface DictSettings {
  order: string[];
  off: string[];
  langs: Record<string, [string, string]>;
  /** Not in backups of 0.8.2 and older. */
  names?: Record<string, string>;
  /** Words that the reader calls akin, or not akin. */
  akin?: { lang: string; one: string; other: string; akin: boolean }[];
}
export interface Folder {
  id: string;
  name: string;
}
export interface Found {
  word: string;
  /** `words` have articles there: the word itself, then its base forms. `word` is the first of them.
      `names`: how the dictionary writes them, where that is something else, and the likeliest first. */
  dicts: { id: string; name: string; format: string; word: string; words: string[]; names?: string[] }[];
  /** What this word is a form of, and which Hunspell dictionary says so. */
  bases: { word: string; form: string }[];
  /** The phrase cut into pieces when it is in no dictionary. */
  parts: { text: string; word: string | null }[];
}

export interface TextHit {
  id: string;
  name: string;
  word: string;
  /** Every second piece is what was looked for. */
  text: string[];
}

export interface Related {
  /** As the dictionary writes it; null when the word is not there. */
  word: string | null;
  /** `kind` as in the core, `by` is what the words of a part have in common: a translation, a subject. `lang`: the language
      that all of a part are of, where there are several. */
  groups: { kind: string; parts: { by: string; lang?: string; words: string[] }[] }[];
  /** Whether words of one root, and what other articles say, are among them already. */
  roots: boolean;
  ties: boolean;
}

/** A dictionary that has a word, and how it writes it. */
export interface Book {
  id: string;
  word: string;
}

/** Why a word stands in the common list of another one. */
export interface Why {
  /** How likely that is, from 0 to 1, where the web of its language knows. */
  likely: number | null;
  /** What the reader has said of the two himself: akin, or not. */
  own: boolean | null;
  /** Up to three languages, and what stands for either word there: one translation, or two that are related themselves. */
  said: [lang: string, one: string, other: string][];
  /** Ids of dictionaries with an article that names one beside the other. */
  named: string[];
  /** How the root changes, and other words where it does the same: so many roots do. */
  like: { turn: [string, string]; pairs: [string, string][]; many: number }[];
  /** The word through which the two belong together, where little or nothing speaks for them directly. */
  by: string | null;
  /** What a dictionary, by its id, states of where they come from: words that both articles have, or else some of each. */
  from: { in: string; same: string[]; one: string[]; other: string[] } | null;
}
/** The same of two words that the reader compares, and what speaks against it. */
export interface Two extends Why {
  /** The language of either, and the one that they are compared in, if there is one that both are of. */
  langs: [string | null, string | null];
  lang: string | null;
  /** They are forms of one word. */
  same: boolean;
  /** So many dictionaries translate both, and no translation of the one is among those of the other. */
  apart: number;
  /** Words that surely belong to the one, and to the other, where none belongs to both. */
  kin: [string[], string[]] | null;
}
/** What became of two words in another language: a relative of either, and whether these are akin there. */
export interface Beside {
  lang: string;
  one: string;
  other: string;
  akin: boolean;
}
/** Words of other languages that are most likely of the same origin, for a word of `lang`. */
export interface Abroad {
  lang: string;
  /** Written the same in all of `langs`. `by`: ids of dictionaries that translate one by the other, `named`: of those whose
      article states it. `open`: some dictionary has the word. */
  words: { word: string; langs: string[]; likely: number; by: string[]; named: string[]; open: boolean }[];
}
/** A word of a nest, and how deep it stands below those that it is made of. `by`: what it has instead of what the one above it has, at the end or at
    the beginning, and how many pairs of words of the language show the same. */
export interface Nested {
  word: string;
  deep: number;
  by: { gone: string; put: string; end: boolean; often: number } | null;
}
/** What changes in the roots of a language, the vowel or the consonants after it: how many roots do it, and two words for each of these. */
export interface Grade {
  vowels: boolean;
  turn: [string, string];
  roots: number;
  /** The first ones are surely akin, so many of them. */
  pairs: [string, string][];
  sure: number;
}
/** What answers to what in words of one origin of two languages, and nothing for what one of them has lost there: 0 before the vowel of a root, 1 that
    vowel, 2 after it. `usual`: this is just what one script has most often for a letter of the other one. */
export interface Answer {
  place: 0 | 1 | 2;
  two: [string, string];
  usual: boolean;
  /** So many roots show it, of so many that have there what the first language has. */
  roots: number;
  of: number;
  /** The first ones are surely of one origin, so many of them. */
  pairs: [string, string][];
  sure: number;
}
/** Words that belong together with a word, as several dictionaries have them. `langs`: how each language writes that word, and which others the
    reader has called akin to it, or parted from it. */
export type All = Pick<Related, 'word' | 'groups'> & { langs: { lang: string; word: string | null; akin?: string[]; apart?: string[] }[]; left: number };
interface Methods {
  /** Looks for dictionaries; `quick` trusts the last look at the folders. */
  /** `quick`: as they were the last time. `again`: also those that could not be read. */
  refresh: [{ quick?: boolean; again?: boolean }, Dict[]];
  dicts: [{}, Dict[]];
  index: [{ id: string; again?: boolean }, Dict];
  /** Those that are new among them. Several calls at a time get their work done sooner. */
  index_all: [{ ids: string[] }, Dict[]];
  arrange: [{ order: string[]; off: string[] }, Dict[]];
  /** What the reader has chosen for dictionaries, for a backup: ids in order, those turned off, languages, names, and what he has said of
      related words. */
  settings: [{}, DictSettings];
  /** Puts them back. Dictionaries that are not there yet take their places when they come. */
  restore: [DictSettings, Dict[]];
  suggest: [{ query: string; limit?: number; deep?: number } & Within, Suggestions];
  lookup: [{ word: string } & Within, Found];
  /** How the first article for a word begins. */
  gist: [{ word: string; whole?: boolean } & Within, { text: string; name: string }];
  /** For a card to learn a word: a transcription without brackets and a short translation, or how an article begins when
      no dictionary translates the word (`whole` is false then). */
  card: [{ word: string; strict?: boolean } & Within, { sound: string; text: string; whole: boolean }];
  /** Search in the text of articles; `missing` dictionaries have no index for it. */
  texts: [{ query: string; from?: number[] | null; limit?: number } & Within, { hits: TextHit[]; next: number[] | null; missing: string[] }];
  /** Does a part of the work and tells how much is done, 1 when all. */
  index_text: [{ id: string; again?: boolean }, { done: number }];
  forget_text: [{ id: string }, Dict[]];
  /** The reader searches so deep into phrases from now on, and the indexes are made over for that. May take minutes. */
  fit: [{ deep: number }, null];
  /** How many bytes our files take, by what they are for. All 0 where nobody can tell. */
  room: [{}, Room];
  /** Deletes what was prepared for all dictionaries. */
  clear: [{ kind: 'related' | 'texts' | 'web' }, Room];
  /** Articles of one dictionary without their markup. */
  text: [{ id: string; word: string }, string];
  headwords: [{ id: string; filter?: string; from?: number; limit?: number }, { words: string[]; next: number | null }];
  /** Words around `word`, or from a number on. Each has its number; `at` is that of the word, or of what stands in its place when it is not `found`. */
  neighbours: [{ id: string; word?: string; from?: number; limit: number }, { words: [number, string][]; next: number | null; at: number | null; found: boolean; count: number }];
  /** The same for several dictionaries as one list, where a word stands once. Also rows around the number `middle`,
      or those before the number `to`. */
  leaf: [{ ids: string[]; word?: string; middle?: number; from?: number; to?: number; limit: number }, Methods['neighbours'][1]];
  /** Words that belong together with a word, as several dictionaries have them. `left` of them are not read yet. With `web`
      also what all dictionaries of its language know together: a part named "?", or the group "maybe" with the names of
      groups for its parts, has words that are only possible. A word of several languages has parts for each of them,
      with its `lang`, and which ones these are depends on how many of the dictionaries that are searched have it there. `reads`: the
      language for the names of meanings, if there are some in it. */
  related_all: [{ of: Book[]; web?: boolean; reads?: string } & Within, All];
  /** What speaks for some words of that list, by each of them. It is read out of the articles then. `meaning`: they are
      there for what they mean, not for their root. */
  related_why: [{ of: Book[]; words: string[]; meaning: boolean } & Within, Record<string, Why>];
  /** The dictionaries that have the one word, and those that have the other. `typed`: how the reader has written that. */
  related_two: [{ of: Book[]; with: Book[]; typed: string } & Within, Two | null];
  /** The same two in other languages. `lang`: the one that they are compared in. */
  related_beside: [{ of: Book[]; with: Book[]; lang: string }, Beside[]];
  /** For each language of a word, its relatives in other languages. */
  related_abroad: [{ of: Book[] } & Within, Abroad[]];
  /** A word and the main list of its family, each word behind the one that it is made of. None where nothing is known of the word. */
  related_nest: [{ lang: string; words: string[] }, Nested[]];
  /** The reader says whether two words of a language are akin, or takes that back. It holds for the families of both. */
  related_judge: [{ lang: string; word: string; other: string; akin: boolean | null }, null];
  /** How the roots of a language change between related words, by the web of that language. */
  related_grades: [{ lang: string } & Within, Grade[]];
  /** The languages that one may be compared with, those with the most to say first. */
  sound_langs: [{ lang: string } & Within, string[]];
  related_sounds: [{ lang: string; other: string } & Within, Answer[]];
  /** Words that belong together with a word, as one dictionary has them. */
  related: [{ id: string; word: string }, Related];
  /** One step of the work that `related` needs to know what other articles say. `done` is of the stage, 1 when all.
      Without `id` the core chooses among dictionaries that lack it and tells which one it was, or none when nothing is
      left. With `keep` nothing goes on, but what was done is there after a start too. */
  /** Ids of dictionaries for which all of that is done. */
  related_ready: [{}, string[]];
  relate: [{ id?: string; keep?: boolean }, { id?: string; stage: 'list' | 'read' | 'ready' | 'failed'; done: number }];
  /** One step of what all dictionaries know together, when each of them is ready. "later": there is no memory for it now.
      `lang` is the language whose turn it is, `again` tries once more what has failed, `short` has the languages that there was too
      little memory for. */
  weave: [{ again?: boolean }, { stage: 'web' | 'ready' | 'later'; done: number; lang?: string; short?: string[] }];
  codes: [{}, string[]];
  /** Hunspell dictionaries; one without words could not be read. */
  morphology: [{}, { path: string; words: number }[]];
  languages: [{ id: string; from?: string; to?: string }, Dict[]];
  /** Another name for a dictionary; an empty one brings back its own. */
  rename: [{ id: string; name: string }, Dict[]];
  files: [{ id: string }, string[]];
  /** What a dictionary tells about itself, as lines of text; `lang` is the language of the reader. */
  about: [{ id: string; lang: string }, string | null];
  /** When the files of these dictionaries were changed, in milliseconds. Those that nobody knows are missing. */
  dates: [{ ids: string[] }, Record<string, number>];
  /** Ids of the dictionaries that have recordings in their files or next to them. */
  with_sounds: [{}, string[]];
  warm: [{}, null];
  forget: [{ id: string }, null];
  article: [{ id: string; word: string; look: Look }, { html: string }];
  media: [{ id: string; name: string }, { mime: string; data: string } | { lost: string }];
  /** Addresses of pictures that an article only links to and that were not loaded yet. */
  pictures: [{ id: string; word: string }, string[]];
  /** Keeps such a picture; `data` is in base64. */
  keep_picture: [{ id: string; url: string; data: string }, null];
  /** A recording that an article has on a site; null when it was not loaded yet. Kept like pictures. */
  far_sound: [{ id: string; word: string; url: string }, { mime: string; data: string } | null];
  /** Where the article finds it afterwards: by address when the host serves articles, or as data. */
  picture_address: [{ url: string; look: Omit<Look, 'scale'>; served: boolean }, string | null];
  icon: [{ id: string }, Picture];
}

export interface Start {
  query?: string;
  /** That word was chosen on the first screen before the page was there: in the tab of this number, or, with 0, among recent words. */
  tab?: number;
  /** Opened with the icon of this group of dictionaries, or of languages such as `lang:en`, see `pin`. */
  group?: string;
  popup?: boolean;
  /** Where the popup stands; missing when it takes the whole screen. */
  side?: 'top' | 'bottom';
  night?: boolean;
  /** What the bars of the system cover. */
  edges?: Edges;
  dynamicColors?: SystemDynamicColors;
  systemFont?: SystemFontInfo;
  /** What the system does to all texts, and which version of the app this is. */
  mark?: string;
  /** The system tells how the keyboard moves, see `lift` in App.svelte. */
  follows?: boolean;
  /** The page is there before its word, see Spare.kt. The word will come with `onFirst`. */
  waits?: boolean;
}

/** The picture of a dictionary; null when it has none. */
export type Picture = { mime: string; data: string } | null;

/** Covers for the light and for the dark system: of the app, and of the popup with a word. */
export type CoverName = 'day' | 'night' | 'word-day' | 'word-night';

/** What the app puts into the page while that is loading, so that the first frame waits for no answers. */
export interface First {
  start: Start;
  /** Missing when they were not known yet. */
  dicts?: Dict[];
  /** What the page of every article begins with. */
  blank?: string;
  /**
   * About the word that the window was opened for: `icons` of the first dictionaries, and the rest
   * of as many articles as will be seen at first, by dictionary, words and look.
   */
  found?: { word: string; dicts: string[] | null; answer: Found; icons: Record<string, Picture>; pages: Record<string, string> };
}

/** What the app is busy with, as a notification tells it. `part` is from 0 to 1, or null when nobody knows; `group` is how the system calls such notifications. */
export interface Busy {
  title: string;
  text: string;
  part: number | null;
  group: string;
  stop: string;
}

/** A version of the app that is newer than this one. */
export interface Newer {
  version: string;
  size: number;
  /** Where it is on GitHub. */
  page: string;
  /** What is new in it, in Markdown. */
  notes: string;
}
export interface Updates {
  /** Null when this one is the last. */
  look(): Promise<Newer | null>;
  /** Loads what was found. */
  load(): Promise<void>;
  /** How much of it is there, from 0 to 1. */
  part(): Promise<number>;
  /** Has the system ask the reader. Comes back when the reader did not want it: otherwise the app ends. */
  install(): Promise<void>;
}

export interface Backend {
  /** Missing when nothing has come with the page. */
  first?: First;
  /** For a page that waits: the same once more, when there is a word. */
  onFirst?(f: (first: First) => void): void;
  /** What has come about this word, once. */
  found?(word: string, within: Within): First['found'];
  /** Apps read a folder in place; a browser has to copy files into its storage. */
  copies: boolean;
  call<M extends keyof Methods>(method: M, args: Methods[M][0]): Promise<Methods[M][1]>;
  /** The address of an article, when the host can serve it with its pictures and styles. */
  page?(id: string, word: string, look: Look): string;
  /** What the page of every article begins with, for frames that wait for one. */
  blank?: string;
  /** The rest of an article that has come together with the word, and the picture of its dictionary. */
  made?(id: string, word: string, look: Look): string | undefined;
  icon?(id: string): Picture | undefined;
  /** Lets the user choose dictionaries. False when nothing was chosen. */
  add(files?: File[], progress?: (name: string, part: number) => void): Promise<boolean>;
  /** Where a file of a dictionary is, as file managers show it; null when it is not a file of this device. */
  place(path: string): Promise<string | null>;
  /** Shows its folder in the file manager. False when no app can do that. */
  openFolder(path: string): Promise<boolean>;
  /** Deletes files for good. */
  remove(paths: string[]): Promise<void>;
  folders(): Promise<Folder[]>;
  /** Stops using a folder; its files stay. */
  forgetFolder(id: string): Promise<void>;
  speak(text: string, lang: string): Promise<void>;
  open(url: string): void;
  /** A picture or a recording from a site, in base64. Fails with the number of the answer when the site refuses. */
  picture(url: string): Promise<string>;
  /** New versions of the app, where it can load them itself, see updates.svelte.ts. */
  update?: Updates;
  /** Text from the clipboard. */
  paste(): Promise<string>;
  copy(text: string): Promise<void>;
  /** Hands a text to another app. False when the system has no way to do that. */
  share(title: string, text: string): Promise<boolean>;
  /** Names for language codes, for browsers that do not know them. */
  languageNames(codes: string[], lang: string): Promise<Record<string, string>>;
  /** Offers to save a text file. False when the user changed their mind. */
  save(name: string, text: string): Promise<boolean>;
  /** Tells the system what colour surrounds the page. */
  theme(dark: boolean, color: string): void;
  /** Why the window was opened: a word from another app, over that app or not. */
  start(): Promise<Start>;
  /** The page has everything of its first frame. */
  shown?(): void;
  /** Keeps what a start shows until the browser is there, see cover.ts. Where it starts at once nobody needs that. */
  cover?(name: CoverName, text: string): void;
  /** Another app has sent a word while the window is already there. */
  onQuery(f: (start: Start) => void): void;
  /** Whether the system is dark, for browsers that do not know. Called each time the window comes back. */
  onNight(f: (night: boolean) => void): void;
  /** Live Android 12+ Material You dynamic color palette when available. */
  onSystemColors(f: (colors: SystemDynamicColors) => void): void;
  /** Live Android 12+ system default typeface metadata when available. */
  onSystemFont(f: (font: SystemFontInfo) => void): void;
  /** Base URL for local protocol assets (e.g. http://dict.localhost/). */
  fontBase?: string;
  /** Words from other apps open on the whole screen. */
  popupFull(full: boolean): void;
  /** Moves the popup to the top or to the bottom of the screen. */
  dock(top: boolean, smooth: boolean): void;
  /** Brings the keyboard for the field that has the focus. A page may not do that before it was touched. */
  keyboard?(): void;
  /** The word that is being read in this tab, or an empty one on other screens: see `lost` in Spare.kt. */
  reading(word: string, tab: number): void;
  /** The field at the bottom is to go up together with the keyboard, see `window.lift`. */
  follow(on: boolean): void;
  /** Volume keys turn pages while it is on. */
  volumeKeys(on: boolean): void;
  /** A short vibration under the finger, from 1 to 100. */
  tick(power: number): void;
  /** Long work goes on, or with null there is none any more. Answers whether it may go on while nobody looks at the app. */
  busy(work: Busy | null): Promise<boolean>;
  /** Asks the reader, once, whether the app may show how that goes. */
  askToTell?(): void;
  /** From the popup to the app itself. */
  openMain(word: string): void;
  /** Offers an icon for the home screen that opens the app in this group; `letters` stand on it, in one line or two. False when there can be none. */
  pin?(group: string, name: string, letters: string): Promise<boolean>;
  /** Such icons get the name and the letters that groups have now, by id. Those of groups that are gone say so in the words of `gone`. */
  keepPins?(names: Record<string, [string, string]>, gone: string): void;
  close(): void;
}

export const native = '__TAURI_INTERNALS__' in window;

/** Where the page itself has access to the internet. On Android it does not, see Pictures.kt. */
export async function fetchPicture(url: string): Promise<string> {
  const stop = new AbortController();
  const wait = setTimeout(() => stop.abort(), 30_000);
  try {
    const answer = await fetch(url, { credentials: 'omit', referrerPolicy: 'no-referrer', redirect: 'error', signal: stop.signal });
    if (!answer.ok) throw String(answer.status);
    const data = await answer.blob();
    return await new Promise((ok, fail) => {
      const r = new FileReader();
      r.onload = () => ok(String(r.result).split(',')[1] ?? '');
      r.onerror = () => fail(r.error);
      r.readAsDataURL(data);
    });
  } finally {
    clearTimeout(wait);
  }
}

const page = window as { first?: First; arrive?(first: First): void };
/** What has come about a word is good for one time. */
let fresh = true;

let tellNight: (night: boolean) => void = () => {};
let tellSystemColors: (colors: SystemDynamicColors) => void = () => {};
let tellSystemFont: (font: SystemFontInfo) => void = () => {};
function tell(s: Start) {
  if (s.night !== undefined) tellNight(s.night);
  if (s.dynamicColors) tellSystemColors(s.dynamicColors);
  if (s.systemFont) tellSystemFont(s.systemFont);
  return s;
}
/** A new listener hears at once what has come with the page. */
function heard<K extends keyof Start>(what: K, f: (v: NonNullable<Start[K]>) => void) {
  const v = page.first?.start[what];
  if (v !== undefined && v !== null) f(v);
  return f;
}

const step = <T,>(step: string) => invoke<T>('update', { step });
const updates: Updates = {
  look: () => step<Partial<Newer>>('look').then((r) => (r.version ? (r as Newer) : null)),
  load: () => step('load'),
  part: () => step<{ part: number }>('part').then((r) => r.part),
  install: () => step('install'),
};

const android = /Android/.test(navigator.userAgent);
const app: Backend = {
  first: page.first,
  onFirst: (f) => {
    page.arrive = (first) => {
      page.first = first;
      f(first);
    };
    void invoke('shown');
  },
  found: (word, { dicts, first }) => {
    const found = page.first?.found;
    if (!fresh || first || found?.word !== word || String(found.dicts ?? '') !== String(dicts ?? '')) return;
    fresh = false;
    return found;
  },
  copies: false,
  call: (method, args: object) => invoke('call', { method, args }),
  page: (id, word, look) => `${convertFileSrc('', 'dict')}page/${id}/${encodeURIComponent(word)}?${encodeURIComponent(JSON.stringify(look))}`,
  blank: page.first?.blank,
  made: (id, word, look) => page.first?.found?.pages?.[[id, word, JSON.stringify(look)].join('\n')],
  icon: (id) => page.first?.found?.icons[id],
  add: () => invoke('add_folder'),
  place: (path) => invoke('place', { path }),
  openFolder: (path) => invoke('open_folder', { path }),
  remove: (paths) => invoke('delete_files', { paths }),
  folders: () => invoke('folders'),
  forgetFolder: (id) => invoke('forget_folder', { id }),
  speak: (text, lang) => invoke('speak', { text, lang }),
  open: (url) => void invoke('open_url', { url }),
  picture: (url) => (android ? invoke('picture', { url }) : fetchPicture(url)),
  update: android ? updates : undefined,
  paste: () => invoke('paste'),
  copy: (text) => invoke('copy', { text }),
  share: (title, text) => invoke('share', { title, text }),
  languageNames: (codes, lang) => invoke('language_names', { codes, lang }),
  save: (name, text) => invoke('save', { name, text }),
  theme: (dark, color) => void invoke('theme', { dark, color }),
  onQuery: (f) => {
    // The command hands a word over once, so asking too often is harmless.
    const take = () => app.start().then((s) => (s.query || s.group) && f(s));
    addEventListener('focus', take);
    document.addEventListener('visibilitychange', () => document.visibilityState === 'visible' && take());
  },
  fontBase: native ? convertFileSrc('', 'dict') : undefined,
  onNight: (f) => void (tellNight = heard('night', f)),
  onSystemColors: (f) => void (tellSystemColors = heard('dynamicColors', f)),
  onSystemFont: (f) => void (tellSystemFont = heard('systemFont', f)),
  start: async () => tell(await invoke<Start>('take_query')),
  shown: () => void invoke('shown'),
  cover: page.first?.start.mark ? (name, text) => void invoke('cover', { name, text }) : undefined,
  popupFull: (full) => void invoke('popup_full', { full }),
  dock: (top, smooth) => void invoke('dock', { top, smooth }),
  keyboard: () => void invoke('keyboard'),
  reading: (word, tab) => void invoke('reading', { word, tab }),
  follow: (on) => void invoke('follow', { on }),
  volumeKeys: (on) => void invoke('volume_keys', { on }),
  tick: (power) => void invoke('tick', { power }),
  busy: (work) => invoke('busy', { work }),
  askToTell: () => void invoke('ask_to_tell'),
  openMain: (word) => void invoke('open_main', { word }),
  pin: android ? (group, name, letters) => invoke('pin', { group, name, letters }) : undefined,
  keepPins: android ? (names, gone) => void invoke('keep_pins', { names, gone }) : undefined,
  close: () => void invoke('close'),
};

export const backend: Backend = native ? app : browser();
