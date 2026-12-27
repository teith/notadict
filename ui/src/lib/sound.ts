import { backend } from './backend';
import { film } from './film.svelte.ts';
import { load } from './pictures';

let audio: HTMLAudioElement | undefined;
/** Counts what was asked for: a recording that comes late does not interrupt a newer one. */
let turn = 0;

async function start(mine: number, s: { mime: string; data: string }, onstop?: () => void) {
  if (mine !== turn) return onstop?.();
  audio?.pause();
  audio = new Audio(`data:${s.mime};base64,${s.data}`);
  // Comes at the end too.
  if (onstop) audio.addEventListener('pause', onstop);
  // A newer one may stop it before it begins.
  await audio.play().catch((e) => {
    if (mine === turn) throw e;
  });
}

/** Plays a recording from a dictionary, or shows a film: see Film.svelte. */
export async function play(id: string, name: string) {
  const mine = ++turn;
  const s = await backend.call('media', { id, name });
  if (s.mime !== 'video/mpeg') return start(mine, s);
  if (mine !== turn) return;
  audio?.pause();
  film.data = s.data;
}

/** Plays a recording that an article has on a site. It is loaded once and kept. */
export async function playFar(id: string, word: string, url: string, tell: (state: 'load' | 'play' | '') => void) {
  const mine = ++turn;
  const ask = () => backend.call('far_sound', { id, word, url });
  tell('load');
  let s = await ask();
  if (!s) {
    await backend.call('keep_picture', { id, url, data: await load(url) });
    s = await ask();
  }
  if (!s) throw new Error('not kept');
  if (mine === turn) tell('play');
  await start(mine, s, () => tell(''));
}
