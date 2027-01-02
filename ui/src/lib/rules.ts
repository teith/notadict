// Groups with conditions: which dictionaries meet them.
import type { Dict } from './backend';
import { guessKinds, KINDS, nameOf, type Kind } from './kinds';
import { soundsNow } from './recordings.svelte.ts';
import { prefs, type Group, type Rule } from './settings.svelte.ts';

export const noRule = (): Rule => ({ from: [], to: [], both: false, kinds: [], has: [], not: [], formats: [], sound: false });
export const asksNothing = (r: Rule) => !r.sound && ![r.from, r.to, r.kinds, r.has, r.not, r.formats].some((l) => l.length);

/** What the reader has chosen for a dictionary, or else what its name tells. */
export const kindsOf = (d: Dict): Kind[] => prefs.kinds[d.id] ?? guessKinds(d);

/** The one that a list sorted by kind has it under: slang is slang, in two languages as well. */
export function mainKind(d: Dict): Kind | undefined {
  const all = kindsOf(d);
  return KINDS.find((k) => all.includes(k) && k !== 'explains' && k !== 'translates') ?? all[0];
}

/** Where only one language is known, it stands for both. */
export const sidesOf = (d: Dict) => [d.from || d.to, d.to || d.from] as const;

/** One of each list, all lists together. */
export function meets(r: Rule, d: Dict, sound: (id: string) => boolean) {
  const [from, to] = sidesOf(d);
  const goes = (a: string, b: string) => (!r.from.length || r.from.includes(a)) && (!r.to.length || r.to.includes(b));
  if (!goes(from, to) && !(r.both && goes(to, from))) return false;
  if (r.formats.length && !r.formats.includes(d.format)) return false;
  if (r.sound && !sound(d.id)) return false;
  if (r.kinds.length && !kindsOf(d).some((k: Kind) => r.kinds.includes(k))) return false;
  if (!r.has.length && !r.not.length) return true;
  const name = nameOf(d);
  return (!r.has.length || r.has.some((w) => name.includes(w))) && !r.not.some((w) => name.includes(w));
}

/** The dictionaries of a group in their order, new ones last. */
export function sift(g: Pick<Group, 'dicts' | 'rule' | 'own' | 'out'>, dicts: Dict[], sound: (id: string) => boolean) {
  const own = new Set(g.own), out = new Set(g.out);
  const wanted = new Set(dicts.filter((d) => own.has(d.id) || (!out.has(d.id) && meets(g.rule!, d, sound))).map((d) => d.id));
  // Before it is indexed, not all may be known about a dictionary. One that is missing, say on a card that was taken out, keeps its place.
  const sure = new Map(dicts.map((d) => [d.id, d.state === 'ready']));
  const there = new Set(g.dicts);
  return [...g.dicts.filter((id) => !sure.get(id) || wanted.has(id)), ...dicts.filter((d) => d.state === 'ready' && wanted.has(d.id) && !there.has(d.id)).map((d) => d.id)];
}

/** After every look into the folders. */
export async function keepRules(dicts: Dict[]) {
  const heard = prefs.groups.some((g) => g.rule?.sound) ? await soundsNow() : undefined;
  for (const g of prefs.groups) {
    if (!g.rule || (g.rule.sound && !heard)) continue;
    const ids = sift(g, dicts, (id) => !!heard?.has(id));
    // Settings are written with every change.
    if (ids.join() !== g.dicts.join()) g.dicts = ids;
  }
}
