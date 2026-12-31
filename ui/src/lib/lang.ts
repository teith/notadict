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
  return rare[code]?.[language.code === 'ru' ? 1 : 0];
}

export function languageName(code: string) {
  if (!code) return t('langUnknown');
  const n = rareName(code) ?? language.names[code] ?? browserNames()?.of(code) ?? code;
  return n[0].toUpperCase() + n.slice(1);
}
export const pairName = (from: string, to: string, any = t('langAny')) =>
  from || to ? `${from.toUpperCase() || any}\u202f\u2192\u202f${to.toUpperCase() || any}` : any;
/** For searching: "ru-en". Where only one language is known, it stands for both, as in the groups by languages. */
export const pairCodes = (from: string, to: string) => (from || to ? `${from || to}-${to || from}`.toLowerCase() : '');
