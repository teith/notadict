// Pictures that a dictionary only links to, such as those of wikis. This is the only thing
// the app loads from the internet, and only after a tap in the menu of an article.
import { backend } from './backend';

/** Widths that Wikimedia still makes smaller copies in; dictionaries of the past ask for any. */
const WIDTHS = [20, 40, 60, 120, 250, 330, 500, 960, 1280, 1920, 3840];

/** The addresses to try for a picture, one after another. */
function addresses(url: string) {
  const m = /^(https:\/\/upload\.wikimedia\.org\/.+\/thumb\/.+\/(?:.*-)?)(\d+)(px-[^/]+)$/.exec(url);
  const wider = m && WIDTHS.find((w) => w >= +m[2]);
  return m && wider && wider !== +m[2] ? [url, m[1] + wider + m[3]] : [url];
}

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

async function load(url: string) {
  let last: unknown;
  for (const address of addresses(url)) {
    try {
      // Sites learn nothing about the reader but the address on the network.
      const answer = await fetch(address, { credentials: 'omit', referrerPolicy: 'no-referrer' });
      if (!answer.ok) throw answer.status;
      return await base64(await answer.blob());
    } catch (e) {
      last = e;
    }
  }
  throw last;
}

/** Loads pictures of an article into the app for good. Says how many were not loaded. */
export async function loadPictures(id: string, urls: string[]) {
  let failed = 0;
  const left = [...urls];
  // Not all at once: sites refuse those who hurry.
  await Promise.all([0, 1, 2].map(async () => {
    for (let url = left.shift(); url; url = left.shift()) {
      try {
        await backend.call('keep_picture', { id, url, data: await inTime(load(url)) });
      } catch {
        failed++;
      }
    }
  }));
  return failed;
}
