// Pictures that a dictionary only links to, such as those of wikis. This is the only thing
// the app loads from the internet, and only after a tap in the menu of an article.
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

const inTime = <T>(work: Promise<T>) =>
  new Promise<T>((ok, fail) => {
    const wait = setTimeout(() => fail('too long'), 30_000);
    work.then(ok, fail).finally(() => clearTimeout(wait));
  });

const base64 = (data: Blob) =>
  new Promise<string>((ok, fail) => {
    const r = new FileReader();
    r.onload = () => ok(String(r.result).split(',')[1] ?? '');
    r.onerror = () => fail(r.error);
    r.readAsDataURL(data);
  });

const BUSY = 429;

async function load(url: string) {
  let last: unknown;
  for (const address of addresses(url)) {
    try {
      // Sites learn nothing about the reader but what every site sees.
      const answer = await fetch(address, { credentials: 'omit', referrerPolicy: 'no-referrer' });
      if (!answer.ok) throw answer.status;
      return await base64(await answer.blob());
    } catch (e) {
      last = e;
      if (e === BUSY) break;
    }
  }
  throw last;
}

/** Loads pictures of an article into the app for good. Says how many were not loaded. */
export async function loadPictures(id: string, urls: string[], progress: (done: number) => void) {
  let failed = 0;
  let refusals = 0;
  // One by one: Wikimedia soon refuses those who hurry.
  for (let i = 0; i < urls.length; i++) {
    progress(i);
    try {
      await backend.call('keep_picture', { id, url: urls[i], data: await inTime(load(urls[i])) });
      refusals = 0;
    } catch (e) {
      if (e === BUSY) {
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
