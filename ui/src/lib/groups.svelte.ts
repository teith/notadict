// The reader's own sets of dictionaries, and dictionaries silenced for a while.
import type { Dict, Within } from './backend';
import { languageName } from './lang';
import { prefs, type Group } from './settings.svelte.ts';

/** Forgotten when the app is closed. */
export const muted = $state({ ids: [] as string[], /** The one that all others are silenced for. */ only: '' });
export const unmute = () => Object.assign(muted, { ids: [], only: '' });

export const group = () => prefs.groups.find((g) => g.id === prefs.group);
/** How many dictionaries it has. Those that are missing for now have a place in it, but nobody sees them. */
export function sizeOf(g: Group, dicts: Dict[]) {
  const ids = new Set(g.dicts);
  return dicts.filter((d) => ids.has(d.id)).length;
}
export const newId = () => Date.now().toString(36) + Math.random().toString(36).slice(2, 6);

export function within(dicts: Dict[]): Within {
  // It may be off, or not in the group: as the first one it is searched in all the same.
  if (muted.only) return { dicts: [muted.only], first: muted.only };
  const g = group();
  if (!g && !muted.ids.length) return {};
  return { dicts: (g?.dicts ?? dicts.map((d) => d.id)).filter((id) => !muted.ids.includes(id)) };
}

/** The folder a dictionary belongs to. One that holds a single dictionary is only its wrapping. */
function folderOf(d: Dict, all: Dict[]) {
  const dirs = d.path.split('/').slice(0, -1);
  while (dirs.length > 1 && all.filter((x) => x.path.startsWith(dirs.join('/') + '/')).length === 1) dirs.pop();
  return dirs[dirs.length - 1] ?? '';
}
/** Both directions of a pair go together. */
function languagesOf(d: Dict) {
  const codes = [...new Set([d.from, d.to])].filter(Boolean);
  return codes.map(languageName).sort((a, b) => a.localeCompare(b)).join(' ↔ ');
}
/** The same in any language of the app. */
const codesOf = (d: Dict) => [...new Set([d.from, d.to])].filter(Boolean).sort().join();

/** Groups by folders or languages. Existing ones with the same names get what they lack. */
export function sortOut(dicts: Dict[], by: 'folders' | 'languages') {
  const found = new Map<string, { name: string; ids: string[] }>();
  for (const d of dicts) {
    const of = by === 'folders' ? folderOf(d, dicts) : codesOf(d);
    if (!of) continue;
    if (!found.has(of)) found.set(of, { name: by === 'folders' ? of : languagesOf(d), ids: [] });
    found.get(of)!.ids.push(d.id);
  }
  let made = 0;
  for (const [of, { name, ids }] of found) {
    const auto = { by, of };
    const g = prefs.groups.find((g) => g.auto?.by === by && g.auto.of === of) ?? prefs.groups.find((g) => g.name === name);
    if (g) {
      g.dicts.push(...ids.filter((id) => !g.dicts.includes(id)));
      g.auto ??= auto;
      // Asked for by the reader, so those taken out are back as well.
      g.out = g.out?.filter((id) => !g.dicts.includes(id));
    } else {
      prefs.groups.push({ id: newId(), name, dicts: ids, auto } satisfies Group);
      made++;
    }
  }
  return made;
}
/** New dictionaries join the groups that were made by languages or folders. */
export function joinGroups(dicts: Dict[]) {
  for (const g of prefs.groups) {
    if (!g.auto) continue;
    const { by, of } = g.auto;
    const known = new Set([...g.dicts, ...(g.out ?? [])]);
    // Before it is indexed, not all may be known about a dictionary.
    const more = dicts.filter((d) => d.state === 'ready' && !known.has(d.id) && (by === 'folders' ? folderOf(d, dicts) : codesOf(d)) === of);
    // Settings are written with every change.
    if (more.length) g.dicts.push(...more.map((d) => d.id));
  }
}
/** Puts a dictionary into a group or takes it out. */
export function setMember(g: Group, id: string, on: boolean) {
  if (on) g.dicts.push(id);
  else g.dicts = g.dicts.filter((x) => x !== id);
  if (g.auto) g.out = [...(g.out ?? []).filter((x) => x !== id), ...(on ? [] : [id])];
}
