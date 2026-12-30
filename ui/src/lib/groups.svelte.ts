// The reader's own sets of dictionaries, and dictionaries silenced for a while.
import type { Dict, Within } from './backend';
import { t } from './i18n';
import { languageName, pairCodes } from './lang';
import { prefs, type Group } from './settings.svelte.ts';

/** Forgotten when the app is closed. */
export const muted = $state({ ids: [] as string[], /** The one that all others are silenced for. */ only: '' });
export const unmute = () => Object.assign(muted, { ids: [], only: '' });

export const group = () => prefs.groups.find((g) => g.id === prefs.group) ?? (prefs.group && prefs.inLang?.id === prefs.group ? prefs.inLang : undefined);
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
// ---- languages: the app sorts dictionaries by them itself, nobody has to make such groups

/** Where only one language is known, it stands for both. */
export const pairOf = (d: Dict) => pairCodes(d.from, d.to);
/** `lang:en` has all dictionaries with English on either side, `lang:en-ru` those from English to Russian, `lang:` those that tell no language, `lang:?` those that lack one or both. */
export const isLang = (id: string) => id.startsWith('lang:');
export function inLang(d: Dict, id: string) {
  const of = id.slice(5), pair = pairOf(d);
  // One that is not indexed yet may still tell them.
  if (of === '?') return d.state === 'ready' && !(d.from && d.to);
  return pair === of || (!!of && !of.includes('-') && pair.split('-').includes(of));
}
/** "EN", "En-Ru". */
export const langLabel = (id: string) => {
  const of = id.slice(5);
  return !of ? t('langNone') : of.includes('-') ? of.split('-').map((c) => c[0].toUpperCase() + c.slice(1)).join('-') : of.toUpperCase();
};
export interface Lang {
  id: string;
  size: number;
  /** Directions, when there is more than one. */
  pairs: { id: string; size: number }[];
}
/** The languages of all dictionaries, the most frequent first. Nothing when there are too few dictionaries to get lost in. */
export function langsOf(dicts: Dict[]): Lang[] {
  if (dicts.length < 10) return [];
  const pairs = new Map<string, number>();
  for (const d of dicts) pairs.set(pairOf(d), (pairs.get(pairOf(d)) ?? 0) + 1);
  const langs = new Map<string, Lang>();
  for (const [pair, size] of [...pairs].sort((a, b) => b[1] - a[1])) {
    for (const code of new Set(pair.split('-'))) {
      if (!langs.has(code)) langs.set(code, { id: `lang:${code}`, size: 0, pairs: [] });
      const l = langs.get(code)!;
      l.size += size;
      l.pairs.push({ id: `lang:${pair}`, size });
    }
  }
  const none = langs.get('');
  langs.delete('');
  if (langs.size < 2) return [];
  const all = [...langs.values()].sort((a, b) => b.size - a.size);
  for (const l of all) if (l.pairs.length < 2) l.pairs = [];
  return none ? [...all, { ...none, pairs: [] }] : all;
}
/** Searches in the dictionaries of these languages. Which ones is kept, for a start knows it before the list of dictionaries. */
export function useLang(id: string, dicts: Dict[]) {
  prefs.inLang = { id, name: langLabel(id), dicts: dicts.filter((d) => d.enabled && inLang(d, id)).map((d) => d.id) };
  prefs.group = id;
}
/** After every change of the dictionaries, of their order or of what is turned off. */
export function keepLang(dicts: Dict[]) {
  const g = prefs.inLang;
  if (!g || !dicts.length) return;
  const ids = dicts.filter((d) => d.enabled && inLang(d, g.id)).map((d) => d.id);
  if (ids.join() !== g.dicts.join()) g.dicts = ids;
  if (!ids.length && prefs.group === g.id) prefs.group = '';
}

/** Both directions of a pair go together. */
function languagesOf(d: Dict) {
  const codes = [...new Set([d.from, d.to])].filter(Boolean);
  return codes.map(languageName).sort((a, b) => a.localeCompare(b)).join(' ↔ ');
}
/** The same in any language of the app. */
const codesOf = (d: Dict) => [...new Set([d.from, d.to])].filter(Boolean).sort().join();

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** Groups by folders or languages. Existing ones with the same names get what they lack. */
export function sortOut(dicts: Dict[], by: 'folders' | 'languages') {
  const found = new Map<string, { name: string; ids: string[] }>();
  for (const d of dicts) {
    const own = by === 'folders' ? folderOf(d, dicts) : codesOf(d);
    // "En-Ru" and "EN-RU" are one.
    const of = [...found.keys()].find((k) => same(k, own)) ?? own;
    if (!of) continue;
    if (!found.has(of)) found.set(of, { name: by === 'folders' ? of : languagesOf(d), ids: [] });
    found.get(of)!.ids.push(d.id);
  }
  let made = 0;
  for (const [of, { name, ids }] of found) {
    const auto = { by, of };
    const g = prefs.groups.find((g) => g.auto?.by === by && same(g.auto.of, of)) ?? prefs.groups.find((g) => !g.rule && same(g.name, name));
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
/** New dictionaries join the groups that were made by languages or folders. Those with conditions: `keepRules`. */
export function joinGroups(dicts: Dict[]) {
  keepLang(dicts);
  for (const g of prefs.groups) {
    if (!g.auto) continue;
    const { by, of } = g.auto;
    const known = new Set([...g.dicts, ...(g.out ?? [])]);
    // Before it is indexed, not all may be known about a dictionary.
    const more = dicts.filter((d) => d.state === 'ready' && !known.has(d.id) && same(by === 'folders' ? folderOf(d, dicts) : codesOf(d), of));
    // Settings are written with every change.
    if (more.length) g.dicts.push(...more.map((d) => d.id));
  }
}
/** What stands on the icon of a group: its languages where it has one or two, otherwise the first letters of its name. */
export function lettersOf(id: string, g?: Group) {
  const { from = [], to = [] } = g?.rule ?? {};
  const codes = isLang(id) ? id.slice(5).split('-') : g?.auto?.by === 'languages' ? g.auto.of.split(',') : from.length < 2 && to.length < 2 ? [...from, ...to] : [];
  const langs = [...new Set(codes)].filter(Boolean);
  if (langs.length) return langs.join('\n').toUpperCase();
  const words = (g?.name ?? '').split(/[\s\-\u2010-\u2015_/,.&+()\u2190-\u21ff]+/).filter(Boolean).map((w) => Array.from(w));
  // "En-Ru", as folders are called.
  if (words.length === 2 && words.every((w) => w.length < 4)) return words.map((w) => w.join('')).join('\n').toUpperCase();
  if (words.length > 1) return (words[0][0] + words[1][0]).toUpperCase();
  const [first = '?', second = ''] = words[0] ?? [];
  return first.toUpperCase() + second;
}
/** Puts a dictionary into a group or takes it out. */
export function setMember(g: Group, id: string, on: boolean) {
  if (on) g.dicts.push(id);
  else g.dicts = g.dicts.filter((x) => x !== id);
  if (g.rule) g.own = [...(g.own ?? []).filter((x) => x !== id), ...(on ? [id] : [])];
  if (g.auto || g.rule) g.out = [...(g.out ?? []).filter((x) => x !== id), ...(on ? [] : [id])];
}
