// How the list of related words is shown and grows. What it is made from: prepare.svelte.ts.
import type { Related } from './backend';
import type { Key } from './i18n';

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
