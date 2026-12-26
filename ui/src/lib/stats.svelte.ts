// What the reader looks up. Never leaves the device.
import { load, prefs, store } from './settings.svelte.ts';

interface Stats {
  /** By day, as 20261224: words looked up, and those looked up for the first time. */
  days: Record<string, [number, number]>;
  /** How often, the first day and the last one. */
  words: Record<string, [number, number, number]>;
  /** How often each dictionary was read. */
  dicts: Record<string, number>;
}
/** More would not fit into the storage of a browser. */
const MOST = 12_000;

const read = (): Stats => ({ days: {}, words: {}, dicts: {}, ...load<Partial<Stats>>('stats', {}) });
let last = $state.raw<Stats>();
export const stats = {
  /** Read when somebody looks at them: thousands of words are no part of a start. */
  get now(): Stats {
    return last ?? read();
  },
  set now(s) {
    last = s;
  },
};

export const dayOf = (d: Date) => d.getFullYear() * 10000 + (d.getMonth() + 1) * 100 + d.getDate();
export function daysAgo(n: number) {
  const d = new Date();
  d.setDate(d.getDate() - n);
  return d;
}

/** Another window may have counted meanwhile, so the numbers are read again. */
function change(f: (s: Stats) => void) {
  if (!prefs.stats) return;
  setTimeout(() => {
    const s = read();
    f(s);
    store('stats', s);
    stats.now = s;
  }, 400);
}
export const countWord = (word: string) =>
  change((s) => {
    const today = dayOf(new Date());
    const day = (s.days[today] ??= [0, 0]);
    const w = s.words[word];
    day[0]++;
    if (w) s.words[word] = [w[0] + 1, w[1], today];
    else {
      day[1]++;
      s.words[word] = [1, today, today];
      if (Object.keys(s.words).length > MOST) {
        // Those seen once and long ago go first.
        const all = Object.entries(s.words).sort((a, b) => +(b[1][0] > 1) - +(a[1][0] > 1) || b[1][2] - a[1][2]);
        s.words = Object.fromEntries(all.slice(0, MOST - 500));
      }
    }
  });
export const countDict = (id: string) => change((s) => (s.dicts[id] = (s.dicts[id] ?? 0) + 1));

export function clearStats() {
  stats.now = { days: {}, words: {}, dicts: {} };
  store('stats', stats.now);
}
/** Days in a row with at least one word. Today may still be empty. */
export function streak(s: Stats) {
  let n = 0;
  for (let i = s.days[dayOf(new Date())] ? 0 : 1; s.days[dayOf(daysAgo(i))]; i++) n++;
  return n;
}
/** For a spreadsheet. */
export function statsCsv(s: Stats) {
  const date = (n: number) => `${String(n).slice(0, 4)}-${String(n).slice(4, 6)}-${String(n).slice(6)}`;
  const rows = Object.entries(s.words).sort((a, b) => b[1][0] - a[1][0]);
  return ['word,times,first,last', ...rows.map(([w, [n, a, b]]) => `"${w.replace(/"/g, '""')}",${n},${date(a)},${date(b)}`)].join('\n') + '\n';
}
