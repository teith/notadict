// Pictures that a dictionary only links to, such as those of wikis. This is the only thing the
// app loads from the internet: after a tap in the menu of an article, or by itself when the
// reader has allowed that in the settings. The core keeps them, so each one is loaded once.
import { backend } from './backend';

/** Wikimedia makes smaller copies in these widths only and refuses all others, which older dictionaries ask for. */
const WIDTHS = [20, 40, 60, 120, 250, 330, 500, 960, 1280, 1920, 3840];

/** The addresses to try for a picture, one after another. */
function addresses(url: string) {
  const m = /^(https:\/\/upload\.wikimedia\.org\/.+)\/thumb(\/.+)\/((?:[^/]*-)?)(\d+)(px-[^/]+)$/.exec(url);
  if (!m) return [url];
  const [, site, file, before, width, after] = m;
  const wider = WIDTHS.find((w) => w >= +width);
  // A picture smaller than the copy has only itself.
  return [...(wider ? [`${site}/thumb${file}/${before}${wider}${after}`] : []), site + file];
}

const pause = (ms: number) => new Promise((ok) => setTimeout(ok, ms));

const busy = (e: unknown) => String((e as Error)?.message ?? e) === '429';

async function load(url: string) {
  let last: unknown;
  for (const address of addresses(url)) {
    try {
      return await backend.picture(address);
    } catch (e) {
      last = e;
      if (busy(e)) break;
    }
  }
  throw last;
}

const listeners = new Set<{ id: string; tell: (url: string) => void }>();
/** Tells when a picture of this dictionary is here. */
export function onPicture(id: string, tell: (url: string) => void) {
  const one = { id, tell };
  listeners.add(one);
  return () => void listeners.delete(one);
}

/** Says how many were not loaded. One by one: Wikimedia soon refuses those who hurry. */
async function loadAll(id: string, urls: string[], go: (done: number) => boolean | void) {
  let failed = 0;
  let refusals = 0;
  for (let i = 0; i < urls.length; i++) {
    if (go(i) === false) return failed + urls.length - i;
    try {
      await backend.call('keep_picture', { id, url: urls[i], data: await load(urls[i]) });
      refusals = 0;
      for (const l of listeners) if (l.id === id) l.tell(urls[i]);
    } catch (e) {
      if (busy(e)) {
        // It does not want to talk now; the rest can be asked for later.
        if (++refusals > 3) return failed + urls.length - i;
        await pause(5000 * refusals);
        i--;
        continue;
      }
      failed++;
    }
    await pause(150);
  }
  return failed;
}

/** Pictures of an article, because the reader asked for them. */
export const loadPictures = (id: string, urls: string[], progress: (done: number) => void) => loadAll(id, urls, progress);

/** Without a tap only well-known sites are asked: a dictionary could name one of its own to learn what is read. */
const trusted = (url: string) => /^https:\/\/upload\.wikimedia\.org\//.test(url);
/** The rest waits for the button: some articles have hundreds. */
const ENOUGH = 40;
/** Not asked for again until the app starts anew. */
const tried = new Set<string>();
let queue: Promise<unknown> = Promise.resolve();

/** Pictures of the article on the screen, by themselves. Stops when what it returns is called. */
export function autoPictures(id: string, word: string) {
  let on = true;
  queue = queue.then(async () => {
    if (!on) return;
    const urls = (await backend.call('pictures', { id, word })).filter((u) => trusted(u) && !tried.has(u)).slice(0, ENOUGH);
    await loadAll(id, urls, (i) => {
      if (on) tried.add(urls[i]);
      return on;
    });
  }).catch(() => {});
  return () => void (on = false);
}

/** The sites that pictures come from. */
export const sitesOf = (urls: string[]) => [...new Set(urls.map((u) => u.split('/')[2]))];
