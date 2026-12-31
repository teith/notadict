// What dictionaries are prepared for besides looking words up: their related words, and the search
// in the text of articles. Each is a thing of its own, made only for those who use it. When all have their related words,
// what they know together comes, for those who want it, see `weave_step` in the core. There is
// one queue for all, and one dictionary at a time: whatever the reader has asked for last goes
// first. Nothing of it happens when the app starts.
import { SvelteMap, SvelteSet } from 'svelte/reactivity';
import { over as ended, turn } from './away';
import { backend, type Dict } from './backend';
import { number, t } from './i18n';
import { prefs, setTied, tiedOn, webOn } from './settings.svelte.ts';

export type Kind = 'related' | 'texts' | 'web';

export interface Work {
  /** First the list of words, then the articles. */
  stage: 'list' | 'read';
  /** From 0 to 1. */
  done: number;
  /** Seconds to the end, once that can be told. */
  left?: number;
  /** It waits to be told that it may take so long. */
  waits?: boolean;
}
/** Reading for related words that is under way or waits, by ids of dictionaries. */
export const works = new SvelteMap<string, Work>();
/** How much of the whole work that is. */
export const part = (work: Work) => (work.stage === 'list' ? 0.1 * work.done : 0.1 + 0.9 * work.done);
/** Grows when there is more to find in a dictionary than before. */
export const grown = new SvelteMap<string, number>();
/** Dictionaries whose related words could not be read: there is nothing to wait for. */
export const failed = new Set<string>();

/** What is being made now, how much of it is done, and of which dictionary, or of which language for all of them. */
export const now = $state<{ kind?: Kind; id: string; part: number }>({ id: '', part: 0 });
/** Dictionaries whose related words are ready. */
export const read = new SvelteSet<string>();
export async function learnRead() {
  const ids = await backend.call('related_ready', {}).catch(() => undefined);
  if (!ids) return;
  for (const id of read) if (!ids.includes(id)) read.delete(id);
  ids.forEach((id) => read.add(id));
}
/** Nothing is left to do, though some dictionaries may not be ready. `later`: what all of them know together waits for memory, and
    `short` has the languages that there was too little for. */
export const over = $state({ related: false, web: false, later: false, short: [] as string[] });
const unreadable = new SvelteSet<string>();

/** What the rest of the app has to say here. */
interface Host {
  dicts: () => Dict[];
  /** Whether there is nothing more important to do. */
  free: () => boolean;
  /** Somebody looks at how the work goes, so touches do not stop it. */
  watched: () => boolean;
  fail: (e: unknown) => void;
}
let host: Host | undefined;
export const attend = (h: Host) => void (host = h);

/** In seconds. Longer work does not go on while the reader does something. */
const LONG = 30;
/** What ends so soon goes on when nobody looks any more: it will be there the next time. */
const SOON = 10;
/** In ms. So long after a touch the phone still belongs to the reader alone. */
const QUIET = 2000;
/** So many dictionaries that fail one after another tell that no other will do better: there is no room, or the card is gone. */
const WRONG = 3;
/** In ms. After so long there may be more memory. */
const LATER = 600_000;

/** Dictionaries whose related words somebody looks at, whose turn it is. */
let turns: string[] = [];
/** Single dictionaries that the reader wants to search the texts of. */
let asked = $state.raw<{ id: string; again: boolean }[]>([]);
/** The one whose texts are half done. The core would begin it anew after another one. */
let begun = '';
/** Whether there may be others to read for their related words, for the time when nobody waits. */
let ahead = false;
/** The same for what they know together, and whether to try again what has failed. */
let webAhead = false;
let webAgain = false;
/** The kind that goes before the other one. */
let first: Kind = 'related';
/** Those told to go on however long it takes. */
const told = new Set<string>();
/** What the reading of articles has taken, and how much was done when it began. */
const spent = new Map<string, { time: number; first: number }>();
let running = false;
let wrong = 0;

/** Ends the pause that the work makes, when there is something new to do. */
let wake = () => {};
const rest = (ms: number) =>
  new Promise<void>((ok) => {
    wake = ok;
    setTimeout(ok, ms);
  });
let touched = -QUIET;
const touch = () => (touched = performance.now());
const hidden = () => document.visibilityState !== 'visible';
/** What the reader does, and articles that have come. */
const SIGNS = ['pointerdown', 'touchstart', 'touchmove', 'wheel', 'keydown', 'scroll', 'message'];

/** Somebody looks at the related words of this dictionary now. `all` lets work that waits go on. */
export function prepare(id: string, all = false) {
  const work = works.get(id);
  if (all) told.add(id);
  if (work?.waits) {
    if (!told.has(id)) return;
    works.set(id, { ...work, waits: false });
  }
  turns = [id, ...turns.filter((x) => x !== id)];
  go();
}
/** Nobody looks at it any more. */
export function leave(id: string) {
  const left = works.get(id)?.left;
  if (!told.has(id) && !(left! < SOON)) turns = turns.filter((x) => x !== id);
}
/** The reader wants one of the two for all dictionaries, or no more. What is ready stays. */
export function wish(kind: Kind, on: boolean) {
  if (kind === 'related') setTied(on);
  else if (kind === 'web') {
    prefs.tiedWeb = webAgain = on;
    if (on) setTied((prefs.panelAllTied = true));
  }
  else prefs.textsAhead = on;
  if (on) first = kind === 'texts' ? 'texts' : 'related';
  if (on && kind === 'texts') unreadable.clear();
  goOn();
}
/** Deletes one of the three for all dictionaries. It is turned off too, or it would be made anew at once. */
export async function clear(kind: Kind) {
  if (kind === 'texts') asked = [];
  else if (kind === 'related') turns = [];
  wish(kind, false);
  // The step that is under way would leave its files behind.
  while (now.kind === kind) await new Promise((ok) => setTimeout(ok, 50));
  const room = await backend.call('clear', { kind });
  if (kind === 'texts') {
    begun = '';
    for (const d of host?.dicts() ?? []) d.texts = false;
  } else if (kind === 'related') {
    works.clear();
    spent.clear();
    failed.clear();
    await learnRead();
  }
  return room;
}
/** The reader has opened related words for the first time, so they are wanted. */
export function met() {
  if (!prefs.tiedUsed) wish('related', true);
}
/** The same in the popup. Only the dictionary that is looked at gets ready there, the app sees to the others. */
export const metApart = () => void (prefs.tiedUsed || setTied(true));
/** The texts of single dictionaries. */
export function ask(ids: string[], again = false) {
  asked = [...asked.filter((a) => !ids.includes(a.id)), ...ids.map((id) => ({ id, again }))];
  prefs.textsNot = prefs.textsNot.filter((id) => !ids.includes(id));
  first = 'texts';
  go();
}
export const isAsked = (id: string) => asked.some((a) => a.id === id) || (now.kind === 'texts' && now.id === id);
/** The reader does not want to search the texts of this one. */
export function refuse(id: string) {
  asked = asked.filter((a) => a.id !== id);
  prefs.textsNot = [...prefs.textsNot.filter((x) => x !== id), id];
}
/** Dictionaries may have come, or there is time for them. */
export function goOn() {
  [ahead, webAhead, over.related, over.web, over.later, wrong] = [true, true, false, false, false, 0];
  go();
}
function go() {
  if (running) wake();
  else void run();
}

/** Whether texts of a dictionary could be searched and are wanted. */
export const wanted = (d: Dict) => d.enabled && d.state === 'ready' && !prefs.textsNot.includes(d.id);
export const cannot = (d: Dict) => unreadable.has(d.id);
/** About how many megabytes the search in the texts of these takes. */
export const roomOf = (dicts: Dict[]) => number(Math.max(1, Math.round(dicts.reduce((n, d) => n + (d.body || d.size), 0) / 2e6)));
/** The dictionary whose texts are next. */
function text() {
  const left = prefs.textsAhead ? (host?.dicts() ?? []).filter((d) => wanted(d) && !d.texts && !unreadable.has(d.id)).map((d) => d.id) : [];
  const all = [...asked.map((a) => a.id), ...left];
  return all.includes(begun) ? begun : all[0];
}

/** The app may be closed for good at any moment while it is out of sight: what was read is kept, then and now and again. */
const KEEP = 60_000;
let kept = 0;
const keep = () => {
  kept = performance.now();
  backend.call('relate', { keep: true }).catch(() => {});
};
// Whoever comes back is about to do something.
const look = () => (hidden() ? keep() : touch());

/** A dictionary whose related words are not ready, if there is one. */
async function unread() {
  await learnRead();
  return host?.dicts().find((d) => d.enabled && d.state === 'ready' && !read.has(d.id))?.id;
}

const titles = { related: 'prepRelated', texts: 'prepTexts', web: 'prepWeb' } as const;

async function run() {
  running = true;
  document.addEventListener('visibilitychange', look);
  SIGNS.forEach((s) => addEventListener(s, touch, true));
  for (;;) {
    const mine = turns[0] as string | undefined;
    const may = { related: ahead && tiedOn(), texts: !!text(), web: !ahead && webAhead && webOn() };
    if (!mine && !may.related && !may.texts && !may.web) break;
    const tied = may.related || may.web;
    const kind: Kind = !mine && !(tied && (first === 'related' || !may.texts)) ? 'texts' : mine || may.related ? 'related' : 'web';
    const others = kind !== 'related' || !mine;
    if (others && host && !host.free()) {
      now.kind = undefined;
      await rest(QUIET);
      continue;
    }
    // Before the first step and before any pause: the reader may turn the screen off right after the switch. Out of
    // sight it goes on when the system lets it.
    const id = kind === 'web' ? kind : now.kind ? now.id : kind === 'texts' ? text() : (mine ?? (await unread()));
    if (id) {
      const name = host?.dicts().find((d) => d.id === id)?.name ?? '';
      await turn('prepare', t(titles[kind === 'web' ? kind : (now.kind ?? kind)]), name, now.kind ? now.part : 0, keep);
      if (hidden() && performance.now() - kept > KEEP) keep();
    }
    const pause = !others || hidden() || host?.watched() ? 0 : touched + QUIET - performance.now();
    if (pause > 0) {
      await rest(pause);
      continue;
    }
    const from = performance.now();
    // It may have changed while nobody looked.
    const next = text();
    if (kind === 'texts') next && (await searchable(next));
    else if (kind === 'web') await weave();
    else await relate(mine);
    // The rest of the app takes its turn too.
    if (!hidden()) await rest(Math.min(40, (performance.now() - from) / 6));
  }
  now.kind = undefined;
  SIGNS.forEach((s) => removeEventListener(s, touch, true));
  document.removeEventListener('visibilitychange', look);
  ended('prepare');
  running = false;
}

/** One step of the index of texts. */
async function searchable(id: string) {
  const again = begun !== id && asked.some((a) => a.id === id && a.again);
  if (now.kind !== 'texts' || now.id !== id) Object.assign(now, { kind: 'texts', id, part: begun === id ? now.part : 0 });
  begun = id;
  const step = await backend.call('index_text', { id, again }).catch((e) => void host?.fail(e));
  if (step && step.done < 1) return void (now.part = step.done);
  begun = '';
  asked = asked.filter((a) => a.id !== id);
  const d = host?.dicts().find((d) => d.id === id);
  if (!step) unreadable.add(id);
  else if (d) d.texts = true;
}

/** One step of what all dictionaries know together. */
async function weave() {
  if (now.kind !== 'web') Object.assign(now, { kind: 'web', id: '', part: 0 });
  const step = await backend.call('weave', { again: webAgain }).catch((e) => void host?.fail(e));
  webAgain = false;
  if (step?.stage === 'web') return void Object.assign(now, { id: step.lang ?? '', part: step.done });
  webAhead = false;
  Object.assign(over, { web: step?.stage === 'ready', later: step?.stage === 'later', short: step?.short ?? [] });
  if (over.web) [...read].forEach(more);
  else if (over.later) setTimeout(() => over.later && ((webAhead = true), go()), LATER);
}

/** One step of the reading for related words, of the dictionary that somebody looks at or of any other. */
async function relate(mine?: string) {
  const from = performance.now();
  // Which of the others it is the core tells.
  const step = await backend.call('relate', { id: mine }).catch(() => undefined);
  const took = performance.now() - from;
  const id = mine ?? step?.id;
  const bad = !step || step.stage === 'failed';
  if (!mine) {
    // The popup may have read some of them.
    if (!bad && !id) await learnRead();
    wrong = bad ? wrong + 1 : 0;
    ahead = wrong < WRONG && (bad || !!id);
    over.related = !ahead;
  }
  if (!id) return;
  const before = works.get(id);
  // Without these files the article itself still tells enough.
  if (bad) failed.add(id);
  else failed.delete(id);
  if (bad || step.stage === 'ready') {
    works.delete(id);
    spent.delete(id);
    told.delete(id);
    turns = turns.filter((x) => x !== id);
    // The other window may have read it meanwhile: then it is ready at the first step.
    const news = !bad && (!!before || (!!mine && !read.has(id)));
    if (!bad) read.add(id);
    if (news) more(id);
    return;
  }
  const { stage, done } = step as Work;
  let left: number | undefined;
  if (stage === 'read') {
    // Words of one root are there already.
    if (before?.stage === 'list') more(id);
    const s = spent.get(id);
    // At first it may only learn what the articles are like.
    if (!s || !done) spent.set(id, { time: 0, first: done });
    else {
      s.time += (took + Math.min(40, took / 6)) / 1000;
      // The first steps tell how long all of it takes.
      if (s.time > 1.5 && done > s.first) left = (s.time / (done - s.first)) * (1 - done);
    }
  }
  const long = !!mine && left! > LONG && !told.has(id);
  if (long) turns = turns.filter((x) => x !== id);
  // Then it is read together with the others, or when the reader says so.
  ahead ||= long && tiedOn();
  const work = { stage, done, left, waits: long && !ahead };
  works.set(id, work);
  Object.assign(now, { kind: 'related', id, part: part(work) });
}
const more = (id: string) => grown.set(id, (grown.get(id) ?? 0) + 1);
