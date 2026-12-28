import { backend } from './backend';
import { t } from './i18n';
import { follow, language } from './language.svelte';
import { cache, load } from './settings.svelte.ts';

let names: Intl.DisplayNames | undefined;
let namesIn = '';
/** Came with WebView 81. */
function browserNames() {
  if (namesIn !== language.code && Intl.DisplayNames) names = new Intl.DisplayNames([(namesIn = language.code)], { type: 'language' });
  return names;
}

let started = false;
/** WebViews of some systems come without names of languages. It takes long to see, so once is enough. */
export async function learnNames() {
  started = true;
  const code = language.code, here = `${code} ${navigator.userAgent}`;
  if (load('named', '') === here) return;
  if (browserNames() && browserNames()!.of('en') !== 'en') return cache('named', here);
  const known = await backend.languageNames(await backend.call('codes', {}), code);
  if (code === language.code) language.names = known;
}
follow(() => {
  if (language.code && started) void learnNames().catch(() => {});
});

export function languageName(code: string) {
  if (!code) return t('langUnknown');
  const n = language.names[code] ?? browserNames()?.of(code) ?? code;
  return n[0].toUpperCase() + n.slice(1);
}
export const pairName = (from: string, to: string, any = t('langAny')) =>
  from || to ? `${from.toUpperCase() || any}\u202f\u2192\u202f${to.toUpperCase() || any}` : any;
/** For searching: "ru-en". Where only one language is known, it stands for both, as in the groups by languages. */
export const pairCodes = (from: string, to: string) => (from || to ? `${from || to}-${to || from}`.toLowerCase() : '');
