// Pictures that a dictionary only links to, such as those of wikis. These and recordings, see
// sound.ts, are the only things the app loads from the internet: after a tap in the menu of an article, or by itself when the
// reader has allowed that in the settings. The core keeps them, so each one is loaded once.
import { backend } from './backend';

/** Wikimedia makes smaller copies in these widths only and refuses all others, which older dictionaries ask for. */
const WIDTHS = [20, 40, 60, 120, 250, 330, 500, 960, 1280, 1920, 3840];

/** The addresses to try for a picture or a recording, one after another. */
function addresses(url: string) {
  // DWDS has moved its recordings and refuses the old addresses, which dictionaries made from it still have.
  const dwds = /^https:\/\/media\.dwds\.de\/dwds2\/(audio\/.+)$/i.exec(url);
  if (dwds) return [`https://www.dwds.de/${dwds[1]}`];
  // The MP3 that Wikimedia makes of every recording is smaller and plays everywhere.
  const s = /^(https:\/\/upload\.wikimedia\.org\/wikipedia\/[^/]+)\/(?:transcoded\/)?(\w\/\w\w)\/([^/?]+\.(?:og[ga]|opus|wav|flac))(?:\/[^/]+)?$/i.exec(url);
  if (s) return [`${s[1]}/transcoded/${s[2]}/${s[3]}/${s[3]}.mp3`, `${s[1]}/${s[2]}/${s[3]}`];
  const m = /^(https:\/\/upload\.wikimedia\.org\/.+)\/thumb(\/.+)\/((?:[^/]*-)?)(\d+)(px-[^/]+)$/.exec(url);
  if (!m) return [url];
  const [, site, file, before, width, after] = m;
  const wider = WIDTHS.find((w) => w >= +width);
  // A picture smaller than the copy has only itself.
  return [...(wider ? [`${site}/thumb${file}/${before}${wider}${after}`] : []), site + file];
}

const pause = (ms: number) => new Promise((ok) => setTimeout(ok, ms));

/** How long a site asks to wait, in seconds; undefined when it did not refuse for being asked too often. */
const wait = (e: unknown) => {
  const m = /^429(?: (\d+))?$/.exec(String((e as Error)?.message ?? e));
  return m ? Math.min(+(m[1] || 0), 300) : undefined;
};

/** The file at an address, in base64. */
export async function load(url: string) {
  let last: unknown;
  for (const address of addresses(url)) {
    try {
      return await backend.picture(address);
    } catch (e) {
      last = e;
      if (wait(e) !== undefined) break;
    }
  }
  throw last;
}

export type State = 'wait' | 'load' | 'fail' | 'here' | '';
/** How far the pictures of one article are. */
export interface Progress { done: number; all: number; /** A site has asked to wait. */ waiting: boolean }
interface Listener {
  picture: (url: string, state: State) => void;
  progress: (p: Progress | undefined) => void;
}
const listeners = new Map<string, Set<Listener>>();
const states = new Map<string, Map<string, State>>();
const running = new Map<string, Progress>();
/** How many times an article is on the screen with pictures that load by themselves. */
const watched = new Map<string, number>();
/** The reader has asked for these, so they load to the end. */
const insisted = new Set<string>();
/** An article: a dictionary and its words. */
const keyOf = (id: string, word: string) => `${id} ${word}`;

/** Tells what becomes of pictures of an article, beginning with how things are. */
export function onPictures(id: string, word: string, one: Listener) {
  const key = keyOf(id, word);
  if (!listeners.has(key)) listeners.set(key, new Set());
  listeners.get(key)!.add(one);
  states.get(key)?.forEach((state, url) => one.picture(url, state));
  one.progress(running.get(key));
  return () => void listeners.get(key)?.delete(one);
}
function mark(key: string, url: string, state: State) {
  if (!states.has(key)) states.set(key, new Map());
  if (state) states.get(key)!.set(url, state);
  else states.get(key)!.delete(url);
  listeners.get(key)?.forEach((l) => l.picture(url, state));
}
function report(key: string, p: Progress | undefined) {
  if (p) running.set(key, p);
  else running.delete(key);
  listeners.get(key)?.forEach((l) => l.progress(p && { ...p }));
}

/** Before this moment sites do not want to hear from us. */
let quiet = 0;
/** At the same time: Wikimedia soon refuses those who hurry. */
const TOGETHER = 3;

/** Loads pictures of an article and says how many were not loaded; undefined when that goes on already. */
async function loadAll(id: string, word: string, urls: string[], patience: number) {
  const key = keyOf(id, word);
  if (running.has(key)) return;
  const on = () => insisted.has(key) || !!watched.get(key);
  const p: Progress = { done: 0, all: urls.length, waiting: false };
  report(key, p);
  for (const url of urls) mark(key, url, 'wait');
  const left = [...urls];
  let failed = 0;
  let refusals = 0;
  const enough = () => !on() || refusals > patience;
  const one = async () => {
    for (let url = left.shift(); url; url = left.shift()) {
      while (quiet > Date.now() && !enough()) {
        // A second or two is not worth telling.
        if (!p.waiting && quiet - Date.now() > 2500) report(key, Object.assign(p, { waiting: true }));
        await pause(Math.min(500, quiet - Date.now()));
      }
      if (enough()) return void left.unshift(url);
      if (p.waiting) report(key, Object.assign(p, { waiting: false }));
      mark(key, url, 'load');
      try {
        await backend.call('keep_picture', { id, url, data: await load(url) });
        refusals = 0;
        mark(key, url, 'here');
      } catch (e) {
        const seconds = wait(e);
        if (seconds !== undefined) {
          // Both at once are refused for the same reason.
          if (quiet <= Date.now()) quiet = Date.now() + 1000 * (seconds ? seconds + refusals++ : 5 * 2 ** refusals++);
          mark(key, url, 'wait');
          left.unshift(url);
          continue;
        }
        failed++;
        mark(key, url, 'fail');
      }
      p.done++;
      report(key, p);
      await pause(100);
    }
  };
  await Promise.all(Array.from({ length: TOGETHER }, one));
  // Those can be asked for later.
  for (const url of left) mark(key, url, on() ? 'fail' : '');
  report(key, undefined);
  insisted.delete(key);
  return failed + left.length;
}

/** Pictures of an article, because the reader asked for them. */
export function loadPictures(id: string, word: string, urls: string[]) {
  insisted.add(keyOf(id, word));
  return loadAll(id, word, urls, 3);
}

/** Without a tap only well-known sites are asked: a dictionary could name one of its own to learn what is read. */
export const trusted = (url: string) => /^https:\/\/upload\.wikimedia\.org\//.test(url);
/** The rest waits for a tap: some articles have hundreds. */
const ENOUGH = 40;

/** Pictures of the article on the screen, by themselves. Stops when what it returns is called. */
export function autoPictures(id: string, word: string) {
  let on = true;
  const key = keyOf(id, word);
  const watch = (by: number) => watched.set(key, (watched.get(key) ?? 0) + by);
  watch(1);
  void backend.call('pictures', { id, word }).then((all) => {
    // What did not load once waits for a tap.
    const urls = all.filter((u) => trusted(u) && states.get(key)?.get(u) !== 'fail').slice(0, ENOUGH);
    if (on && urls.length) return loadAll(id, word, urls, 6);
  }).catch(() => {});
  return () => {
    on = false;
    watch(-1);
  };
}

/** The sites that pictures come from. */
export const sitesOf = (urls: string[]) => [...new Set(urls.map((u) => u.split('/')[2]))];
