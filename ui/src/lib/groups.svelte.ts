// The reader's own sets of dictionaries, and dictionaries silenced for a while.
import type { Dict, Within } from './backend';
import { languageName } from './lang';
import { prefs, type Group } from './settings.svelte.ts';

/** Forgotten when the app is closed. */
export const muted = $state({ ids: [] as string[], /** The one that all others are silenced for. */ only: '' });
export const unmute = () => Object.assign(muted, { ids: [], only: '' });

export const group = () => prefs.groups.find((g) => g.id === prefs.group);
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

/** Groups by folders or languages. Existing ones with the same names get what they lack. */
export function sortOut(dicts: Dict[], by: 'folders' | 'languages') {
  const found = new Map<string, string[]>();
  for (const d of dicts) {
    const name = by === 'folders' ? folderOf(d, dicts) : languagesOf(d);
    if (name) found.set(name, [...(found.get(name) ?? []), d.id]);
  }
  let made = 0;
  for (const [name, ids] of found) {
    const g = prefs.groups.find((g) => g.name === name);
    if (g) g.dicts.push(...ids.filter((id) => !g.dicts.includes(id)));
    else {
      prefs.groups.push({ id: newId(), name, dicts: ids } satisfies Group);
      made++;
    }
  }
  return made;
}
