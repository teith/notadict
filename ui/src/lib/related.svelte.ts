// Files with which related words are found in the whole dictionary, not only in the article
// being read. They are made once, a step at a time: for a dictionary that somebody looks at, and
// after the index of words for all the others, while the app is open and nobody touches it.
// Nothing of it happens when the app starts.
import { SvelteMap } from 'svelte/reactivity';
import { backend, type Related } from './backend';
import type { Key } from './i18n';
import { prefs } from './settings.svelte.ts';

/** Groups by the names that the core gives them, in the order they are shown in. */
export const groupNames: Record<string, Key> = {
  syn: 'relSyn', ant: 'relAnt', near: 'relNear', same: 'relSame', broader: 'relBroader', narrower: 'relNarrower', part: 'relPart', whole: 'relWhole',
  family: 'relFamily', phrase: 'relPhrase', topic: 'relTopic', card: 'relCard', see: 'relSee', link: 'relLink',
};

type Part = Related['groups'][number]['parts'][number];
/** A group as it stands on the screen. */
export interface Shown {
  kind: string;
  parts: Part[];
  /** It came later than the rest. */
  late?: boolean;
  /** How many words were found for it since, and all of it with them. */
  fresh?: number;
  all?: Part[];
}

/** So many words of a part are seen at first, and one or two more rather than a button for them. */
export const FEW = 12;
/** So many parts of a group. */
export const PARTS = 6;
/** Whether the end of a part or of a group is not seen. `whole`: those that the reader wants to see whole. */
export const cut = (whole: string[], kind: string, by: string, words: string[]) => words.length > FEW + 2 && !whole.includes(`${kind}\n${by}`);
export const cutParts = (whole: string[], kind: string, parts: Part[]) => parts.length > PARTS + 1 && !whole.includes(kind);

/** More was found for the word while its list is read, and nothing in it moves: new words go
    where the end is not seen, or wait behind a number beside the name of their group, and new
    groups come last. */
export function grow(old: Shown[], now: Related['groups'], whole: string[]): Shown[] {
  const count = (parts: Part[]) => parts.reduce((n, p) => n + p.words.length, 0);
  const there = new Set(old.flatMap((g) => g.parts.flatMap((p) => p.words)));
  const added = (parts: Part[] = []) => parts.map((p) => ({ by: p.by, words: p.words.filter((w) => !there.has(w)) })).filter((p) => p.words.length);
  const kept = old.map((g): Shown => {
    const more = added(now.find((x) => x.kind === g.kind)?.parts);
    const all = g.parts.map((p) => ({ by: p.by, words: [...p.words, ...(more.find((x) => x.by === p.by)?.words ?? [])] }));
    all.push(...more.filter((x) => !g.parts.some((p) => p.by === x.by)));
    const open = cutParts(whole, g.kind, g.parts);
    const parts = (open ? all : all.slice(0, g.parts.length)).map((p, i) => ((open && i >= PARTS) || cut(whole, g.kind, p.by, g.parts[i].words) ? p : g.parts[i]));
    return { ...g, parts, all, fresh: count(all) - count(parts) };
  });
  const late = now.filter((g) => !old.some((x) => x.kind === g.kind)).map((g) => ({ kind: g.kind, late: old.length > 0, parts: added(g.parts) }));
  return [...kept, ...late.filter((g) => g.parts.length)];
}

export interface Work {
  /** First the list of words, then the articles. */
  stage: 'list' | 'read';
  /** From 0 to 1. */
  done: number;
  /** Seconds to the end, once that can be told. */
  left?: number;
  /** It waits to be told that it may take so long. */
  waits?: boolean;
  /** Nobody goes on with it for now: something else comes first. */
  held?: boolean;
}
/** Work that is under way or waits, by ids of dictionaries. */
export const works = new SvelteMap<string, Work>();
/** All work stands still, or all but that on one dictionary. */
function hold(but?: string) {
  for (const [id, work] of works) if (id !== but && !work.held) works.set(id, { ...work, held: true });
}
/** How much of the whole work that is. */
export const part = (work: Work) => (work.stage === 'list' ? 0.1 * work.done : 0.1 + 0.9 * work.done);
/** Grows when there is more to find in a dictionary than before. */
export const grown = new SvelteMap<string, number>();
/** Dictionaries whose files could not be made: there is nothing to wait for. */
export const failed = new Set<string>();

/** In seconds. Longer work does not go on while the reader does something. */
const LONG = 30;
/** What ends so soon goes on when nobody looks any more: it will be there the next time. */
const SOON = 10;
/** In ms. So long after a touch the phone still belongs to the reader alone. */
const QUIET = 2000;
/** So many dictionaries that fail one after another tell that no other will do better: there is no room, or the card is gone. */
const WRONG = 3;

/** Dictionaries that somebody looks at, whose turn it is. */
let turns: string[] = [];
/** Whether there may be others to read, for the time when nobody waits. */
let ahead = false;
/** Whether the app has nothing better to do then. */
let free = () => true;
/** Those told to go on however long it takes. */
const told = new Set<string>();
/** What the reading of articles has taken, and how much was done when it began. */
const spent = new Map<string, { time: number; first: number }>();
let running = false;

/** Ends the pause that the work makes, when there is something new to do. */
let wake = () => {};
const rest = (ms: number) =>
  new Promise<void>((ok) => {
    wake = ok;
    setTimeout(ok, ms);
  });
let touched = -QUIET;
const touch = () => (touched = performance.now());
/** While another app is on the screen this one does not work. */
const seen = () =>
  document.visibilityState === 'visible' ||
  new Promise<void>((ok) => {
    const back = () => {
      if (document.visibilityState !== 'visible') return;
      document.removeEventListener('visibilitychange', back);
      // Whoever comes back is about to do something.
      touch();
      ok();
    };
    document.addEventListener('visibilitychange', back);
  });
/** What the reader does, and articles that have come. */
const SIGNS = ['pointerdown', 'touchstart', 'touchmove', 'wheel', 'keydown', 'scroll', 'message'];

/** Somebody looks at this dictionary now. `all` lets work that waits go on. */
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
/** All dictionaries are to be read, one after another, before anybody asks for their words. */
export function readAhead(may: () => boolean) {
  [ahead, free] = [true, may];
  go();
}
function go() {
  if (running) wake();
  else void run();
}

/** The app may be closed for good once it is out of sight: what was read is kept. */
const keep = () => {
  if (document.visibilityState === 'hidden') backend.call('relate', { keep: true }).catch(() => {});
};

async function run() {
  running = true;
  document.addEventListener('visibilitychange', keep);
  SIGNS.forEach((s) => addEventListener(s, touch, true));
  let wrong = 0;
  while (turns.length || (ahead &&= prefs.relatedAhead)) {
    await seen();
    const mine = turns[0] as string | undefined;
    if (!mine) {
      const may = free();
      // That may take hours, and a bar that does not move would look as if the app hung.
      if (!may) hold();
      const pause = may ? touched + QUIET - performance.now() : QUIET;
      if (pause > 0) {
        await rest(pause);
        continue;
      }
    }
    const from = performance.now();
    // Which of the others it is the core tells.
    const step = await backend.call('relate', { id: mine }).catch(() => undefined);
    const took = performance.now() - from;
    const id = mine ?? step?.id;
    const bad = !step || step.stage === 'failed';
    if (!mine) {
      wrong = bad ? wrong + 1 : 0;
      ahead = wrong < WRONG && (bad || !!id);
    }
    if (!id) continue;
    const before = works.get(id);
    // Without these files the article itself still tells enough.
    if (bad) failed.add(id);
    else failed.delete(id);
    if (bad || step.stage === 'ready') {
      works.delete(id);
      spent.delete(id);
      told.delete(id);
      turns = turns.filter((x) => x !== id);
      if (!bad && before) more(id);
      continue;
    }
    const { stage, done } = step as Work;
    // The rest of the app takes its turn too.
    const pause = Math.min(40, took / 6);
    let left: number | undefined;
    if (stage === 'read') {
      // Words of one root are there already.
      if (before?.stage === 'list') more(id);
      const s = spent.get(id);
      // At first it may only learn what the articles are like.
      if (!s || !done) spent.set(id, { time: 0, first: done });
      else {
        s.time += (took + pause) / 1000;
        // The first steps tell how long all of it takes.
        if (s.time > 1.5 && done > s.first) left = (s.time / (done - s.first)) * (1 - done);
      }
    }
    const long = !!mine && left! > LONG && !told.has(id);
    if (long) turns = turns.filter((x) => x !== id);
    // Then it is read together with the others, or when the reader says so.
    ahead ||= long && prefs.relatedAhead;
    works.set(id, { stage, done, left, waits: long && !ahead });
    hold(id);
    await rest(pause);
  }
  hold();
  SIGNS.forEach((s) => removeEventListener(s, touch, true));
  document.removeEventListener('visibilitychange', keep);
  running = false;
}
const more = (id: string) => grown.set(id, (grown.get(id) ?? 0) + 1);
