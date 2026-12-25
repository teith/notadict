// Everything the reader has made, in one file: for a new phone or just in case.
import { load } from './settings.svelte.ts';

const KEYS = ['prefs', 'favorites', 'notes', 'learn', 'stats', 'recent', 'closed', 'tabs'];

export function pack() {
  const data: Record<string, unknown> = {};
  for (const k of KEYS) {
    const v = load<unknown>(k, null);
    if (v !== null) data[k] = v;
  }
  return JSON.stringify({ app: 'dict', made: new Date().toISOString(), data }, null, 1) + '\n';
}
/** Puts a saved state in place of the present one. False when the file is something else. */
export function unpack(text: string) {
  let file: { app?: string; data?: Record<string, unknown> };
  try {
    file = JSON.parse(text);
  } catch {
    return false;
  }
  if (file?.app !== 'dict' || typeof file.data !== 'object' || !file.data) return false;
  for (const k of KEYS) {
    const v = file.data[k];
    // The file may come from someone else: its scripts and the internet wait until the reader allows them.
    if (k === 'prefs' && v && typeof v === 'object') Object.assign(v, { scripts: false, wikiPictures: false });
    if (v && typeof v === 'object') localStorage.setItem(k, JSON.stringify(v));
  }
  return true;
}
