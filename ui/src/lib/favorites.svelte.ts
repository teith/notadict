// Words the reader keeps, in folders. The first folder is always there.
import { newId } from './groups.svelte';
import { t } from './i18n';
import { later } from './later';
import { load, store } from './settings.svelte.ts';

export class Folder {
  id: string;
  name = $state('');
  /** Newest first. There may be thousands, so nobody watches them one by one: a change needs a new list. */
  words: readonly string[] = $state.raw([]);
  constructor(id: string, name: string, words: readonly string[] = []) {
    this.id = id;
    this.name = name;
    this.words = words;
  }
  toJSON() {
    return { id: this.id, name: this.name, words: this.words };
  }
}
interface Favorites {
  folders: Folder[];
  /** The folder that new words go to. */
  active: string;
}
function read(): Favorites {
  const { folders, active } = load('favorites', { folders: [{ id: 'main', name: t('favorites'), words: [] as string[] }], active: 'main' });
  return { folders: folders.map((f) => new Folder(f.id, f.name, f.words)), active };
}

export const favorites: Favorites = $state(read());
later(() => {
  $effect.root(() => {
    $effect(() => store('favorites', favorites));
  });
});
// The popup may add words while the app is open.
window.addEventListener('storage', (e) => {
  if (e.key === 'favorites' && e.newValue !== JSON.stringify(favorites)) Object.assign(favorites, read());
});

export const kept = (word: string) => favorites.folders.some((f) => f.words.includes(word));
export function keep(word: string, folder?: string) {
  const f = favorites.folders.find((f) => f.id === (folder ?? favorites.active)) ?? favorites.folders[0];
  f.words = [word, ...f.words.filter((w) => w !== word)];
  return f;
}
export function drop(word: string) {
  for (const f of favorites.folders) if (f.words.includes(word)) f.words = f.words.filter((w) => w !== word);
}
export function addFolder(name: string) {
  const f = new Folder(newId(), name);
  favorites.folders.push(f);
  return f;
}

const escape = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
/** The layout of favourites in GoldenDict for computers. */
export function toXml() {
  const rows = favorites.folders.flatMap((f) => [
    ` <folder name="${escape(f.name)}" expanded="1">`,
    ...f.words.map((w) => `  <headword>${escape(w)}</headword>`),
    ' </folder>',
  ]);
  return ['<?xml version="1.0" encoding="UTF-8"?>', '<root>', ...rows, '</root>', ''].join('\n');
}

/** Adds words from GoldenDict or from a plain list. Returns how many were new. */
export function take(text: string, into: string) {
  let added = 0;
  const lists = new Map<Folder, Set<string>>();
  const put = (word: string, f: Folder) => {
    word = word.trim();
    const list = lists.get(f) ?? new Set(f.words);
    lists.set(f, list);
    if (!word || list.has(word)) return;
    list.add(word);
    added++;
  };
  const end = () => {
    for (const [f, list] of lists) f.words = [...list];
    return added;
  };
  const target = favorites.folders.find((f) => f.id === into) ?? favorites.folders[0];
  if (!/^\s*(<\?xml|<root)/.test(text)) {
    for (const line of text.split(/\r?\n/)) put(line, target);
    return end();
  }
  const doc = new DOMParser().parseFromString(text, 'text/xml');
  if (doc.querySelector('parsererror')) throw new Error('XML');
  // Folders inside folders become "outer / inner".
  const walk = (el: Element, path: string[]) => {
    for (const e of el.children) {
      if (e.tagName === 'headword') {
        const name = path.join(' / ');
        put(e.textContent ?? '', path.length ? favorites.folders.find((f) => f.name === name) ?? addFolder(name) : target);
      } else if (e.tagName === 'folder') walk(e, [...path, e.getAttribute('name') || '?']);
    }
  };
  walk(doc.documentElement, []);
  return end();
}

/** One line of a file for ReWord. It wants seven fields without a heading: the word, its transcription, the translation
    and two examples with translations, which we do not have. */
export const toReword = (word: string, sound: string, text: string) =>
  [word, sound && `[${sound}]`, text, '', '', '', ''].map((s) => `"${s.replace(/\s+/g, ' ').trim().replace(/"/g, '""')}"`).join(';');

/** A file for Anki: words and articles. Every field is in quotes, or an article that begins with one would swallow the next cards. */
export function toAnki(cards: { word: string; text: string }[]) {
  const field = (s: string) => `"${s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/\t/g, ' ').replace(/\r?\n/g, '<br>').replace(/"/g, '""')}"`;
  return ['#separator:tab', '#html:true', ...cards.map((c) => `${field(c.word)}\t${field(c.text)}`), ''].join('\n');
}

/** One line to paste into Quizlet, which by itself expects a tab in a card and a new line between cards. */
export const toQuizlet = (word: string, text: string) => [word, text].map((s) => s.replace(/\s+/g, ' ').trim()).join('\t');
