// Keeps the files of ui/public/locales in step with the texts in ui/src/lib/i18n.ts.
//
//   npm run i18n                     what is missing or wrong; fails when something is wrong
//   npm run i18n release             the same before a release: fails when anything is not translated
//   npm run i18n todo                texts to translate, with the Russian and the English ones
//   npm run i18n take de <file>      adds lines "key=text" to a language
//   npm run i18n done                all is translated: later changes of English texts will be noticed
import { existsSync, readFileSync, writeFileSync } from 'node:fs';

const here = (path) => new URL(path, import.meta.url);
const read = (path) => readFileSync(here(path), 'utf8');
const BASE = './i18n-base.json';

/** The objects `ru` and `en` as they are written in the source. */
function source() {
  const text = read('../ui/src/lib/i18n.ts');
  const from = text.indexOf('const ru = {'), to = text.indexOf('export type Key');
  if (from < 0 || to < from) throw Error('i18n.ts looks different from what this script expects');
  return new Function(text.slice(from, to).replace('const en: typeof ru', 'const en') + 'return { ru, en };')();
}
const { ru, en } = source();
const codes = [...read('../ui/src/lib/languages.ts').matchAll(/code: '([\w-]+)'.*?form: (\w+)/g)].map((m) => [m[1], m[2]]).filter(([c]) => c !== 'ru' && c !== 'en');
const FORMS = { same: 1, one: 2, zeroOne: 2, eastSlavic: 3, polish: 3, czech: 3, romanian: 3, hebrew: 3, arabic: 6 };
/** The English texts that were translated last. */
const base = existsSync(here(BASE)) ? JSON.parse(read(BASE)) : {};
const pathOf = (code) => `../ui/public/locales/${code}.json`;
const load = (code) => (existsSync(here(pathOf(code))) ? JSON.parse(read(pathOf(code))) : {});
const save = (path, data) => writeFileSync(here(path), JSON.stringify(data, null, 1) + '\n');
const keys = Object.keys(en);
const stale = keys.filter((k) => k in base && base[k] !== en[k]);
const holes = (s) => (s.match(/\{\w+\}|%GDWORD%/g) ?? []).sort().join();

const [what = 'check', ...rest] = process.argv.slice(2);
if (what === 'take') {
  const [code, file] = rest;
  if (!codes.some(([c]) => c === code)) throw Error(`no such language: ${code}`);
  const all = load(code);
  for (const line of readFileSync(file, 'utf8').split('\n')) {
    if (!line.trim() || line.startsWith('#')) continue;
    const at = line.indexOf('=');
    const key = line.slice(0, at);
    if (!(key in en)) throw Error(`${code}: no such text: ${line}`);
    all[key] = line.slice(at + 1).trim();
  }
  const order = [...keys.filter((k) => k in all), ...Object.keys(all).filter((k) => !(k in en))];
  save(pathOf(code), Object.fromEntries(order.map((k) => [k, all[k]])));
} else if (what === 'done') {
  save(BASE, en);
} else if (what === 'todo') {
  const tables = codes.map(([c]) => load(c));
  for (const k of keys) {
    const lacking = codes.filter((_, i) => !(k in tables[i])).length;
    if (lacking || stale.includes(k)) console.log(`${k}${stale.includes(k) ? ' (changed)' : ` (${lacking})`}\n  ${ru[k]}\n  ${en[k]}`);
  }
} else {
  let wrong = 0;
  const extra = new Set();
  const bad = (text) => { wrong++; console.log(text); };
  for (const k of keys) if (holes(ru[k]) !== holes(en[k]) && !en[k].includes('|')) bad(`ru, ${k}: placeholders differ from English`);
  for (const [code, form] of codes) {
    const all = load(code);
    const missing = keys.filter((k) => !(k in all));
    if (missing.length) (what === 'release' ? bad : console.log)(`${code}: ${missing.length} of ${keys.length} not translated: ${missing.join(', ')}`);
    for (const [k, text] of Object.entries(all)) {
      if (!(k in en)) { extra.add(k); continue; }
      const forms = text.split('|');
      const want = en[k].includes('|') ? FORMS[form] : 1;
      if (forms.length !== want) bad(`${code}, ${k}: ${forms.length} forms instead of ${want}`);
      // "One word" may do without the number.
      const need = holes(en[k].split('|').pop());
      if (holes(forms[forms.length - 1]) !== need) bad(`${code}, ${k}: placeholders differ: ${text}`);
      if (!text) bad(`${code}, ${k}: empty`);
    }
  }
  if (extra.size) console.log(`translated, but not in i18n.ts: ${[...extra].join(', ')}`);
  if (stale.length) (what === 'release' ? bad : console.log)(`English has changed: ${stale.join(', ')}`);
  const unseen = keys.filter((k) => !(k in base));
  if (what === 'release' && unseen.length) bad(`not marked as translated: ${unseen.join(', ')}`);
  console.log(wrong ? `${wrong} wrong` : 'nothing wrong');
  process.exitCode = wrong ? 1 : 0;
}
