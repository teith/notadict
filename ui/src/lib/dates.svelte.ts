// When the files of dictionaries were changed. The system is slow to tell that, so it is asked
// only when somebody wants to see it, and once about each file.
import { SvelteMap } from 'svelte/reactivity';
import { backend, type Dict } from './backend';

/** By dictionary and its size: another size is another file. Null when nobody knows. */
const known = new SvelteMap<string, number | null>();
const asked = new Set<string>();
const key = (d: Dict) => `${d.id} ${d.size}`;

/** In milliseconds; undefined while the answer is not there. */
export const changed = (d: Dict) => known.get(key(d));

export async function learnDates(dicts: Dict[]) {
  const missing = dicts.filter((d) => !asked.has(key(d)));
  if (!missing.length) return;
  missing.forEach((d) => asked.add(key(d)));
  const found = await backend.call('dates', { ids: missing.map((d) => d.id) }).catch(() => undefined);
  // A failure is asked about again the next time.
  if (found) missing.forEach((d) => known.set(key(d), found[d.id] ?? null));
  else missing.forEach((d) => asked.delete(key(d)));
}
