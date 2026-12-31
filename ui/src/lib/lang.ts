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
let asked = '';
/** The system has names that the browser lacks. It takes long to see, so once is enough. */
async function ask() {
  const code = language.code, own = browserNames();
  if (asked === code) return;
  asked = code;
  const known = await backend.languageNames((await backend.call('codes', {})).filter((c) => !own || own.of(c) === c), code);
  if (code === language.code) language.names = known;
}
/** WebViews of some systems come without names of languages. */
export async function learnNames() {
  started = true;
  const here = `${language.code} ${navigator.userAgent}`;
  if (load('named', '') === here) return;
  if (browserNames() && browserNames()!.of('en') !== 'en') return cache('named', here);
  await ask();
}
follow(() => {
  if (language.code && started) void learnNames().catch(() => {});
});

/** Languages that systems have no names for: the code, its name in English and in Russian. */
const RARE =
  'sh Serbo-Croatian/Сербохорватский; orv Old Russian/Древнерусский; gml Middle Low German/Средненижненемецкий; osx Old Saxon/Древнесаксонский; ' +
  'ofs Old Frisian/Древнефризский; otk Old Turkic/Древнетюркский; xcl Classical Armenian/Древнеармянский; ' +
  'apc Levantine Arabic/Левантийский арабский; xlu Luwian/Лувийский; txb Tocharian/Тохарский; pra Prakrit/Пракрит; mnw Mon/Монский; ' +
  'ber Berber/Берберский; wbl Wakhi/Ваханский; sgh Shughni/Шугнанский; yag Yaghnobi/Ягнобский; abq Abaza/Абазинский; lbe Lak/Лакский; ' +
  'bbl Batsbi/Бацбийский; tab Tabasaran/Табасаранский; agx Aghul/Агульский; rut Rutul/Рутульский; udi Udi/Удинский; kjh Khakas/Хакасский; ' +
  'cjs Shor/Шорский; sjo Xibe/Сибинский; evn Evenki/Эвенкийский; eve Even/Эвенский; gld Nanai/Нанайский; ulc Ulch/Ульчский; oaa Orok/Орокский; ' +
  'niv Nivkh/Нивхский; ckt Chukchi/Чукотский; kpy Koryak/Корякский; itl Itelmen/Ительменский; ess Yupik/Эскимосский; yrk Nenets/Ненецкий; ' +
  'nio Nganasan/Нганасанский; ket Ket/Кетский; kca Khanty/Хантыйский; mns Mansi/Мансийский; fkv Kven/Квенский; ' +
  'sjd Kildin Sami/Кильдинский саамский; swg Swabian/Швабский; gul Gullah/Галла; lld Ladin/Ладинский; nrf Norman/Нормандский; ' +
  'ruo Istro-Romanian/Истрорумынский; sva Svan/Сванский; aii Assyrian Neo-Aramaic/Ассирийский новоарамейский; ' +
  'gcf Antillean Creole/Антильский креольский; rcf Réunion Creole/Реюньонский креольский; gcr Guianese Creole/Гвианский креольский; ' +
  'bzj Belize Creole/Белизский креольский; qya Quenya/Квенья; sjn Sindarin/Синдарин; nah Nahuatl/Науатль; yua Yucatec Maya/Юкатекский майя; ' +
  'hop Hopi/Хопи; tup Tupi/Тупи; ryu Okinawan/Окинавский; dng Dungan/Дунганский; lep Lepcha/Лепча';
let rare: Record<string, string[]> | undefined;
function rareName(code: string) {
  rare ??= Object.fromEntries(RARE.split('; ').map((r) => [r.slice(0, r.indexOf(' ')), r.slice(r.indexOf(' ') + 1).split('/')]));
  const [en, ru] = rare[code] ?? [];
  return language.code === 'ru' ? ru?.toLowerCase() : en;
}
/** As it stands within a sentence. */
export function inText(code: string) {
  const name = rareName(code) ?? language.names[code] ?? browserNames()?.of(code) ?? code;
  // No browser has "Old High German".
  if (name === code) void ask().catch(() => {});
  return name;
}
const upper = (s: string) => s[0].toUpperCase() + s.slice(1);

export const languageName = (code: string) => (code ? upper(inText(code)) : t('langUnknown'));
export const languageNames = (codes: string[]) => upper(codes.map(inText).join(', '));
export const pairName = (from: string, to: string, any = t('langAny')) =>
  from || to ? `${from.toUpperCase() || any}\u202f\u2192\u202f${to.toUpperCase() || any}` : any;
/** For searching: "ru-en". Where only one language is known, it stands for both, as in the groups by languages. */
export const pairCodes = (from: string, to: string) => (from || to ? `${from || to}-${to || from}`.toLowerCase() : '');
