// Words the reader wants to remember come back after growing pauses.
import { favorites } from './favorites.svelte.ts';
import { notes } from './notes.svelte';
import { load, store } from './settings.svelte.ts';
import { dayOf, daysAgo } from './stats.svelte';

/** Days until a word comes again, after every time it was remembered. */
const PAUSES = [1, 3, 7, 16, 35, 90, 180];

/** How many times in a row it was remembered, and the day it comes again. */
type State = [number, number];
const read = () => load<Record<string, State>>('learn', {});
let states = $state.raw(read());
window.addEventListener('storage', (e) => {
  if (e.key === 'learn') states = read();
});

/** Everything with a star or a note. */
export const wanted = () => [...new Set([...favorites.folders.flatMap((f) => f.words), ...Object.values(notes.all).map((n) => n.word)])];
/** Those whose day has come: the longest waiting first, then the new ones. */
export function due() {
  const today = dayOf(new Date());
  const day = (w: string) => states[w]?.[1] ?? today;
  return wanted().filter((w) => day(w) <= today).sort((a, b) => day(a) - day(b));
}
/** How many these are. */
export function dueCount() {
  const today = dayOf(new Date());
  return wanted().filter((w) => !(states[w]?.[1] > today)).length;
}
/** How many there are today, and from which days on there will be more. */
export function ahead(): [day: number, count: number][] {
  const today = dayOf(new Date());
  const all: [number, number][] = [[today, 0]];
  const days = wanted().map((w) => Math.max(today, states[w]?.[1] ?? today)).sort((a, b) => a - b);
  days.forEach((day, i) => {
    if (day > all[all.length - 1][0]) all.push([day, 0]);
    all[all.length - 1][1] = i + 1;
  });
  return all;
}
export function answer(word: string, remembered: boolean) {
  const all = read();
  const step = all[word]?.[0] ?? 0;
  // A forgotten word starts again tomorrow.
  all[word] = remembered ? [step + 1, dayOf(daysAgo(-PAUSES[Math.min(step, PAUSES.length - 1)]))] : [0, dayOf(daysAgo(-1))];
  const alive = new Set(wanted());
  for (const w of Object.keys(all)) if (!alive.has(w)) delete all[w];
  store('learn', all);
  states = all;
}
/** Remembered through a month or more. */
export const known = () => wanted().filter((w) => (states[w]?.[0] ?? 0) >= 5).length;
