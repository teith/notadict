import { backend } from './backend';
import { load } from './pictures';

let audio: HTMLAudioElement | undefined;
/** Counts what was asked for: a recording that comes late does not interrupt a newer one. */
let turn = 0;

async function start(mine: number, s: { mime: string; data: string }) {
  if (mine !== turn) return;
  audio?.pause();
  audio = new Audio(`data:${s.mime};base64,${s.data}`);
  await audio.play();
}

/** Plays a recording from a dictionary. */
export async function play(id: string, name: string) {
  const mine = ++turn;
  await start(mine, await backend.call('media', { id, name }));
}

/** Plays a recording that an article has on a site. It is loaded once and kept. */
export async function playFar(id: string, word: string, url: string, onload: () => void) {
  const mine = ++turn;
  const ask = () => backend.call('far_sound', { id, word, url });
  let s = await ask();
  if (!s) {
    onload();
    await backend.call('keep_picture', { id, url, data: await load(url) });
    s = await ask();
  }
  if (!s) throw new Error('not kept');
  await start(mine, s);
}
