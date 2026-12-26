// Files with which related words are found in the whole dictionary, not only in the article
// being read. They are made once, a step at a time, for a dictionary that somebody looks at:
// nothing of it happens when the app starts.
import { SvelteMap } from 'svelte/reactivity';
import { backend } from './backend';
import type { Key } from './i18n';

/** Groups by the names that the core gives them, in the order they are shown in. */
export const groupNames: Record<string, Key> = {
  syn: 'relSyn', ant: 'relAnt', near: 'relNear', same: 'relSame', broader: 'relBroader', narrower: 'relNarrower', part: 'relPart', whole: 'relWhole',
  family: 'relFamily', phrase: 'relPhrase', topic: 'relTopic', card: 'relCard', see: 'relSee', link: 'relLink',
};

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
/** Work that is under way or waits, by ids of dictionaries. */
export const works = new SvelteMap<string, Work>();
/** Grows when there is more to find in a dictionary than before. */
export const grown = new SvelteMap<string, number>();

/** In seconds. Longer work is begun by the reader, not by the app. */
const LONG = 30;
/** What ends so soon goes on when nobody looks any more: it will be there the next time. */
const SOON = 10;

/** Whose turn it is. */
let turns: string[] = [];
/** Those told to go on however long it takes. */
const told = new Set<string>();
/** What the reading of articles has taken, and how much was done when it began. */
const spent = new Map<string, { time: number; first: number }>();
let running = false;

const rest = (ms: number) => new Promise((ok) => setTimeout(ok, ms));
/** While another app is on the screen this one does not work. */
const seen = () =>
  document.visibilityState === 'visible' ||
  new Promise<void>((ok) => {
    const back = () => {
      if (document.visibilityState !== 'visible') return;
      document.removeEventListener('visibilitychange', back);
      ok();
    };
    document.addEventListener('visibilitychange', back);
  });

/** Somebody looks at this dictionary now. `all` lets work that waits go on. */
export function prepare(id: string, all = false) {
  const work = works.get(id);
  if (all) told.add(id);
  if (work?.waits) {
    if (!told.has(id)) return;
    works.set(id, { ...work, waits: false });
  }
  turns = [id, ...turns.filter((x) => x !== id)];
  if (!running) void run();
}
/** Nobody looks at it any more. */
export function leave(id: string) {
  const left = works.get(id)?.left;
  if (!told.has(id) && !(left! < SOON)) turns = turns.filter((x) => x !== id);
}

async function run() {
  running = true;
  while (turns.length) {
    const id = turns[0];
    await seen();
    const from = performance.now();
    const step = await backend.call('relate', { id }).catch(() => undefined);
    const took = performance.now() - from;
    const before = works.get(id);
    // Without these files the article itself still tells enough.
    if (!step || step.stage === 'ready') {
      works.delete(id);
      spent.delete(id);
      told.delete(id);
      turns = turns.filter((x) => x !== id);
      if (step && before) more(id);
      continue;
    }
    const { stage, done } = step;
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
    const waits = left! > LONG && !told.has(id);
    works.set(id, { stage, done, left, waits });
    if (waits) turns = turns.filter((x) => x !== id);
    await rest(pause);
  }
  running = false;
}
const more = (id: string) => grown.set(id, (grown.get(id) ?? 0) + 1);
