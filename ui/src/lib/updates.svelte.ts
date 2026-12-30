// New versions of the app itself: looked for once a day unless the reader has turned that off, loaded and installed
// only by a tap. See Update.kt for where they come from.
import { backend, type Newer } from './backend';
import { load, prefs, store } from './settings.svelte.ts';

const DAY = 24 * 60 * 60 * 1000;
/** After a try that failed, say without a network. */
const AGAIN = 60 * 60 * 1000;

export const update = $state({
  state: '' as '' | 'looking' | 'none' | 'found' | 'loading' | 'ready',
  newer: null as Newer | null,
  /** How much is loaded, from 0 to 1. */
  part: 0,
  error: '',
  /** Only the look went wrong: there is nothing yet that could not be updated. */
  unseen: false,
  /** The settings are opened for it. */
  sought: false,
});
/** What is new, line by line, up to the table of files. Only as text: it comes from the internet. */
export function newsOf({ notes }: Newer) {
  const lines = notes.split(/\r?\n/).map((line) => line.trim());
  const end = lines.findIndex((line) => line.startsWith('|'));
  return (end < 0 ? lines : lines.slice(0, end)).filter(Boolean).map((line) => ({
    kind: /^[-*] /.test(line) ? 'item' : /^(\*\*.*\*\*|#+ .*)$/.test(line) ? 'head' : '',
    text: line.replace(/^([-*]|#+) /, '').replace(/\[([^\]]*)\]\([^)]*\)/g, '$1').replace(/\*\*|`/g, ''),
  }));
}
const busy = () => update.state === 'looking' || update.state === 'loading';

export async function look() {
  if (!backend.update || busy()) return;
  const before = update.state;
  update.state = 'looking';
  update.error = '';
  try {
    const newer = await backend.update.look();
    // What was loaded is still good when nothing newer has come since.
    update.state = !newer ? 'none' : before === 'ready' && newer.version === update.newer?.version ? 'ready' : 'found';
    update.newer = newer;
    store('updateLooked', Date.now());
  } catch (e) {
    update.state = before;
    update.unseen = true;
    update.error = String(e);
  }
}

/** Loads the new version and has the system ask about it. */
export async function get() {
  if (!backend.update || update.state !== 'found') return;
  update.state = 'loading';
  update.unseen = false;
  update.part = 0;
  update.error = '';
  const watch = setInterval(() => void backend.update!.part().then((part) => (update.part = part), () => {}), 300);
  try {
    await backend.update.load();
    update.state = 'ready';
  } catch (e) {
    update.state = 'found';
    update.error = String(e);
  } finally {
    clearInterval(watch);
  }
  // Out of sight Android would not show the question; the button stays.
  if (update.state === 'ready' && document.visibilityState === 'visible') await install();
}
/** The same, for whoever is on the way to the settings to see it. */
export function getSeen() {
  update.sought = true;
  void get();
}
export async function install() {
  if (!backend.update || update.state !== 'ready') return;
  update.unseen = false;
  update.error = '';
  await backend.update.install().catch((e) => {
    // The file may be gone or refused: it is checked and loaded anew.
    update.state = 'found';
    update.error = String(e);
  });
}

let tried = 0;
/** Looks for a new version if it is time to, and tells of each one once. */
export async function lookDaily(tell: (newer: Newer) => void) {
  const now = Date.now();
  const last = load('updateLooked', 0);
  // A clock that was wrong must not put it off for years.
  if (!prefs.updates || busy() || now - tried < AGAIN || (last <= now && now - last < DAY)) return;
  tried = now;
  await look();
  // Nobody has asked, so nobody needs to know that it failed.
  update.error = '';
  const { newer } = update;
  if (!newer || load('updateTold', '') === newer.version) return;
  store('updateTold', newer.version);
  tell(newer);
}
