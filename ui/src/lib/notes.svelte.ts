// The reader's own translations and remarks.
import { load, store } from './settings.svelte.ts';

export interface Note {
  word: string;
  /** The translation the reader has chosen. */
  mine: string;
  text: string;
  /** When it was written. */
  at: number;
}
let all = $state.raw(load<Record<string, Note>>('notes', {}));
export const notes = {
  get all() {
    return all;
  },
};
// The popup may add some while the app is open.
window.addEventListener('storage', (e) => {
  if (e.key === 'notes') all = load('notes', {});
});

const key = (word: string) => word.trim().toLowerCase();
export const noteOf = (word: string): Note | undefined => all[key(word)];
const noteFrom = (word: string, mine: string, text: string): Note => ({ word: word.trim(), mine: mine.trim(), text: text.trim(), at: Date.now() });
export function setNote(word: string, mine: string, text: string) {
  const next = load<Record<string, Note>>('notes', {});
  if (mine.trim() || text.trim()) next[key(word)] = noteFrom(word, mine, text);
  else delete next[key(word)];
  store('notes', next);
  all = next;
}
export const newest = () => Object.values(all).sort((a, b) => b.at - a.at);
/** Words with notes that begin like this. */
export function noted(start: string) {
  const k = key(start);
  return k ? Object.keys(all).filter((w) => w.startsWith(k)).map((w) => all[w]).slice(0, 5) : [];
}

/** Word, translation, remark: Anki and spreadsheets read this. */
const flat = (s: string) => s.replace(/\s*\n\s*/g, ' / ').replace(/\t/g, ' ');
export const toTable = () => newest().map((n) => [n.word, n.mine, n.text].map(flat).join('\t')).join('\n') + '\n';
export function takeTable(text: string) {
  const next = load<Record<string, Note>>('notes', {});
  let added = 0;
  for (const line of text.split(/\r?\n/)) {
    const [word, mine = '', about = ''] = line.split('\t');
    if (!word.trim() || word.startsWith('#') || !(mine + about).trim() || next[key(word)]) continue;
    next[key(word)] = noteFrom(word, mine, about);
    added++;
  }
  store('notes', next);
  all = next;
  return added;
}
