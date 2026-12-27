import { backend } from './backend';
import { film } from './film.svelte.ts';
import { problem, t } from './i18n';
import { load } from './pictures';

/** An error with a text for the reader. */
class Silent extends Error {}
/** What to tell when there was nothing to hear: a recording that is missing is not one that cannot be played. */
export const whySilent = (e: unknown) => (e instanceof Silent ? e.message : t('noSound'));

/** The name of a recording with its kind. Under `.wav` there may be anything, and a number tells what. */
function kind(name: string, data: string) {
  const file = name.split('/').pop()!;
  const head = atob(data.slice(0, 32));
  return head.startsWith('RIFF') && head.length > 21 ? `${file}, WAV ${head.charCodeAt(20) + head.charCodeAt(21) * 256}` : file;
}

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
  const s = await backend.call('media', { id, name }).catch((e) => {
    throw new Silent(`${t('noSound')} (${problem(e instanceof Error ? e.message : e)})`);
  });
  if ('lost' in s) throw new Silent(t('soundLost', s.lost));
  if (s.mime !== 'video/mpeg') {
    return start(mine, s).catch((e) => {
      throw e?.name === 'NotSupportedError' ? new Silent(t('soundBad', kind(name, s.data))) : e;
    });
  }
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
