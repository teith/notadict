// Long work while the reader is in another app or the screen is off. Android stops an app that nobody
// looks at after a while, unless it says what it is busy with, see Away.kt.
import { backend } from './backend';
import { t } from './i18n';

const hidden = () => document.visibilityState !== 'visible';
/** What the app is busy with. */
const works = new Set<string>();

const back = () =>
  new Promise<void>((ok) => {
    const look = () => {
      if (hidden()) return;
      document.removeEventListener('visibilitychange', look);
      ok();
    };
    document.addEventListener('visibilitychange', look);
  });

/**
 * To be called before each step of the work `what`, with what the reader may be told about it. Comes back when the step
 * may be done: at once, or, if nothing may go on out of sight, when somebody looks at the app again. `pause` is called then.
 */
export async function turn(what: string, title: string, text: string, part: number | null, pause?: () => void) {
  // While the app is seen it is enough to have said once that there is something to do.
  if (works.has(what) && !hidden()) return;
  works.add(what);
  const may = await backend.busy({ title, text, part, group: t('dicts'), stop: t('stop') }).catch(() => false);
  if (may || !hidden()) return;
  pause?.();
  await back();
}
/** Nothing is left of this work. */
export function over(what: string) {
  if (works.delete(what) && !works.size) void backend.busy(null).catch(() => {});
}
