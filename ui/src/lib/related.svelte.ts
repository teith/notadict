// How the list of related words is shown and grows. What it is made from: prepare.svelte.ts.
import type { Abroad, Beside, Book, Found, Nested, Related, Two, Why } from './backend';
import { count, t, type Key } from './i18n';
import { inText } from './lang';

/** Groups by the names that the core gives them, in the order they are shown in. */
export const groupNames: Record<string, Key> = {
  syn: 'relSyn', ant: 'relAnt', near: 'relNear', same: 'relSame', broader: 'relBroader', narrower: 'relNarrower', part: 'relPart', whole: 'relWhole',
  family: 'relFamily', maybe: 'relMaybe', phrase: 'relPhrase', topic: 'relTopic', card: 'relCard', see: 'relSee', link: 'relLink',
  abroad: 'relAbroad',
};

/** The name of a part with words that are only possible. */
export const MAYBE = '?';
/** Words of other languages. They are asked for by themselves. */
export const ABROAD = 'abroad';
/** Words that the reader has parted from the one he looks at. They are no group of the core, and cannot be turned off. */
export const PARTED = 'parted';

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

/** One of the words that several dictionaries have for the one that was looked up. */
export interface Variant {
  name: string;
  /** Those that have it, and how each writes it. */
  books: Book[];
  /** So many put it first. */
  first: number;
}
/** "Machen" and "Macht" for "macht": first comes what most dictionaries put first. Capital letters do not
    count, as in lists that are put together. */
export function variants(all: Found['dicts']): Variant[] {
  const found = new Map<string, Variant>();
  for (const d of all) {
    (d.names ?? d.words).forEach((name, i) => {
      const low = name.toLowerCase();
      const v = found.get(low) ?? { name, books: [], first: 0 };
      found.set(low, v);
      if (!i) v.first++;
      if (!v.books.some((b) => b.id === d.id)) v.books.push({ id: d.id, word: name });
    });
  }
  return [...found.values()].sort((a, b) => b.first - a.first || b.books.length - a.books.length).slice(0, MOST);
}
/** More would be nearly all noise: files with forms of other languages. */
const MOST = 4;

/** Groups whose words can be explained. */
export const TOLD = ['near', 'family', 'maybe'];
/** The longest part that two words share. */
function shared(a: string, b: string) {
  let best = '';
  for (let i = 0; i < a.length; i++) {
    while (i + best.length < a.length && b.includes(a.slice(i, i + best.length + 1))) best = a.slice(i, i + best.length + 1);
  }
  return best;
}
/** In the main list are words that are this likely, and from 0.9 on those that the lists of the dictionaries have too. */
const SURE = 0.95;
/** Where two words are this likely to be akin it is nothing against them that another language does not know their relatives to be. */
const AGREED = 0.9;
/** That in a few lines. `word`: the one that the list belongs to, `other`: one of its group `kind`, `nameOf`: how a dictionary is called. */
export function reasons(why: Why, word: string, other: string, kind: string, nameOf: (id: string) => string): string[] {
  const out = spoken(why, word, other, kind, nameOf);
  if (out.length || kind === 'near') return out;
  const [a, b] = [word.toLowerCase(), other.toLowerCase()], part = shared(a, b);
  return [contains(a, b) ? t('relWhyIn', word) : part.length > 1 ? t('relWhyShare', part) : t('relWhyLetters')];
}
/** A short word is in many others. */
const contains = (word: string, other: string) => word.length > 2 && other.toLowerCase().includes(word.toLowerCase());
/** One of some dictionaries, and how many more there are. */
function book(ids: string[], nameOf: (id: string) => string) {
  const LONG = 24, name = nameOf(ids[0]);
  return (name.length > LONG ? `${name.slice(0, LONG).trimEnd()}…` : name) + (ids.length > 1 ? ` +${ids.length - 1}` : '');
}
/** Words of a line, each written in its own direction, whatever stands around it. */
const alone = (text: string) => `\u2068${text}\u2069`;
/** What the articles and the webs say. */
function spoken(why: Why, word: string, other: string, kind: string, nameOf: (id: string) => string): string[] {
  const two = ([a, b]: string[]) => (a === b ? alone(a) : `${alone(a)} ~ ${alone(b)}`);
  const out: string[] = [];
  if (why.said.length) out.push(why.said.map(([, ...texts]) => two(texts)).join(' · '));
  // Words of one meaning need not have anything else in common.
  if (kind !== 'near') for (const { turn, pairs } of why.like) out.push(`${turn.map(alone).join(' → ')}: ${pairs.map(two).join(', ')}`);
  if (why.named.length) out.push(t('relWhyNamed', book(why.named, nameOf)));
  if (kind === 'near') return out;
  if (why.from) {
    const { same, one, other: theirs } = why.from, name = book([why.from.in], nameOf);
    const all = (words: string[]) => words.map(alone).join(', ');
    out.push((same.length ? t('relWhyBoth', all(same)) : `${alone(word)} ← ${all(one)}; ${alone(other)} ← ${all(theirs)}`) + ` (${name})`);
  }
  if (why.by && !contains(word, other)) out.push(t('relWhyBy', why.by));
  return out;
}

/** How a word is made of the one above it: "-en → -ung", "er-". How often that is there is counted on a part of the words. */
export function made({ gone, put, end, often }: NonNullable<Nested['by']>): string {
  const [from, to] = [gone, put].map((x) => x && alone(end ? `-${x}` : `${x}-`)), many = often >= 100;
  return `${from && to ? `${from} → ${to}` : to || `${from} → ∅`}: ${many ? '≈ ' : ''}${count('relTreeLike', many ? Number(often.toPrecision(2)) : often)}`;
}

/** Who says that a word of another language is of the same origin. */
export const abroadBy = (w: Abroad['words'][number], nameOf: (id: string) => string): string[] =>
  [w.named.length && t('relAbroadNamed', book(w.named, nameOf)), w.by.length && t('relAbroadBy', book(w.by, nameOf))].filter((x) => x !== 0);

/** What the reader has said of two words himself. */
export const ownWord = (akin: boolean): Key => (akin ? 'relOwnAkin' : 'relOwnApart');
/** How likely it is that two words are akin, as far as anybody can say. `sure`: the other one is in the main list of the first, `own`: what the
    reader has said of them. */
export function verdict(two: Two | null, sure: boolean, own?: boolean): { is: Key; likely?: number } {
  const likely = two?.likely ?? undefined;
  if (!two) return { is: 'notIn' };
  if (two.same) return { is: 'relTwoSame' };
  if (own !== undefined) return { is: ownWord(own) };
  if (sure) return { is: 'relTwoAkin', likely };
  if (likely !== undefined) return { is: likely >= SURE ? 'relTwoAkin' : likely >= 0.5 ? 'relTwoMaybe' : 'relTwoHardly', likely };
  const [one, other] = two.langs;
  return { is: two.lang ? 'relTwoNone' : one && other && one !== other ? 'relTwoLangs' : 'relTwoFew' };
}
/** What speaks for it and what against it, in a few lines. `beside`: what became of both in other languages, as far as that is known by now. */
export function compared(two: Two, beside: Beside[], word: string, other: string, nameOf: (id: string) => string): string[] {
  // A way from one to the other that leads to nothing is no reason.
  const by = (two.likely ?? 0) >= 0.5 ? two.by : null;
  const out = spoken({ ...two, by }, word, other, 'family', nameOf);
  if (two.apart && !two.said.length) out.push(count('relTwoApart', two.apart));
  two.kin?.forEach((all, i) => all.length && out.push(`${t('relTwoKin', i ? other : word)}: ${all.map(alone).join(', ')}`));
  const there = beside.filter((b) => b.akin || (two.likely ?? 0) < AGREED);
  if (there.length) out.push(t('relTwoBeside', there.map((b) => `${b.one === b.other ? alone(b.one) : `${alone(b.one)} ${b.akin ? '~' : '≠'} ${alone(b.other)}`} (${inText(b.lang)})`).join(', ')));
  return out;
}

/** So many words of a part are seen at first, and one or two more rather than a button for them. */
export const FEW = 12;
/** So many parts of a group. */
export const PARTS = 6;
/** Whether the end of a part or of a group is not seen. `whole`: those that the reader wants to see whole. */
export const cut = (whole: string[], kind: string, by: string, words: string[]) => words.length > FEW + 2 && !whole.includes(`${kind}\n${by}`);
export const cutParts = (whole: string[], kind: string, parts: Part[]) => parts.length > PARTS + 1 && !whole.includes(kind);

/** For a small window: words of one root first, and among them those that end with the word itself, by the
    alphabet. Whoever reads "ruft … an" looks for "anrufen". */
export function rootsFirst(groups: Related['groups'], word: string): Related['groups'] {
  const end = word.toLowerCase();
  const longer = (w: string) => w.length > word.length && w.toLowerCase().endsWith(end);
  const sorted = groups.filter((g) => g.kind === 'family').map((g) => ({
    ...g,
    parts: g.parts.map((p) => ({ ...p, words: [...p.words.filter((w) => w === word), ...p.words.filter(longer).sort((a, b) => a.localeCompare(b)), ...p.words.filter((w) => w !== word && !longer(w))] })),
  }));
  return [...sorted, ...groups.filter((g) => g.kind !== 'family')];
}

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
