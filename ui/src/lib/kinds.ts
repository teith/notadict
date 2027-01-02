// What a dictionary is about, by its name and the name of its file. Files do not tell it in any other way.
import type { Dict } from './backend';

/** In the order of the screen. Beginnings of words; one with "!" is a whole word, one with "*" may stand anywhere in it.
    Accents do not count, see `fold`. */
const WORDS = {
  slang: `*slang slangu сленг жаргон jargon argot jerga gíria gergo młodzież urban injures ругат матерн mat! bad! informal! colloquial umgangssprach jugendsprach просторечн vulgar obscen
    cockney lunfardo *俚语 *俚語 *スラング`,
  dialects: `*dialect *dialekt dialett диалект діалект *mundart *方言 patois говор! говоров говоры говір говірок областной gwar regionalism regiolekt canary! quebecois québécois
    bairisch bayerisch bayrisch boarisch schwäbisch schwaebisch *schweizerdeutsch schwyzer schwiizer schwizer alemannisch österreichisch oesterreichisch austriazism helvetism wienerisch wiener! tirolerisch kärntnerisch steirisch
    sächsisch saechsisch kölsch koelsch berlinerisch berlinisch fränkisch fraenkisch hessisch pfälzisch pfaelzisch ruhrdeutsch ruhrpott plattdeutsch plattdüütsch niederdeutsch cockney`,
  idioms: `*idiom идиом ідіом phrase! phrases! phrasal phraseolog phraséolog frazeolog фраз modism locuci dichos refran proverb пословиц поговор прислів przysł крылат redewend redensart sprichw quotation citas citat цитат
    афоризм aforism aphoris expressions setexpress wikiquote *成语 *成語 *ことわざ *慣用句`,
  phrasebook: 'phrasebook разговорник розмовник razgovornik rozmówki sprachführer',
  synonyms: '*synon синон sinón antonym антон *thesaur тезаурус tezaurus bliskozn thes! roget rogets *同义 *同義 *類語',
  collocations: 'collocat combinator сочета словосочет kollokation colocac wortverbind bbi! *搭配 *コロケーション',
  etymology: 'etym этимол етимол etimol origin! origins! origen! herkunft происхожд фасмер vasmer roots! *词源 *詞源 *語源',
  grammar: `gramm грамм usage verbix verb! verbs verben! verbes! verbos! verbi! conjug konjug спряж глагол bescherelle morfolog морфол orthogr орфогр правопис ortogr rechtschreib ударен mistake confus fowler зализняк zaliznyak
    error! errors! fehler! ошибки ошибок difficult трудност friends! друзья przyjaciel pronoun pronunc aussprach произнош орфоэп transcription транскрипц ipa! *语法 *語法 *文法 *发音 *発音`,
  encyclopedia: 'encyclop encyklop enzykl encicl энцикл енцикл enciklop entsiklop britannic brockhaus брокгауз *wikipedia википед вікіпед simplewiki *wikivoyage *wikiversity specieswiki *百科',
  special: `medic медиц медич mediz medyc klinisch pschyrembel anatom анатом pharm фарм dental стомат law! laws! legal юрид jurid giurid prawn! prawa! права! праву! правов право! pravo! recht! techn техн polytech политех
    engineer инженер инженерн maschin машин mechan механ radiotechn радиотехн building construc строит будівел architect архитек архітек econom эконом економ ekonom *economics microeconom macroeconom микроэконом макроэконом
    wirtschaft financ finans финанс фінанс bank банк account бухгалт audit аудит business бизнес бізнес affaires! делового! commerc коммерч trade! marketing маркет managem менедж insurance страх tax! налог
    comput компьют комп'ют informatic informatik informatyk информатик інформатик software cyber! кибер telecom телеком electric electro! electronics! elektric elektrik elektronik elektrotech электрот электрич электроник
    physic физич физик fizyk physik chemi chimi quimic хими хімі biolog биолог біолог botan ботан zoolog зоолог agri сельскохоз ecolog эколог geolog геолог geograph географ mining горн crystallograph krystal
    oil! gas! нефт petrol nafta math matem матем astron астрон scien научн науков philosoph filosof filozof филос філос psych психол психиатр музык музик music μουσικ art! arts! theatr театр film! cinema кино sport спорт football
    literat литерат milit воен військ naval nautic marine! морск aviat авиац auto! automob autoserv автомоб transport транспорт food! beer! wine! vin! cook кулин culinar gastro patent патент paper! polygraph полиграф
    massmedia politic полит diplom дипломат religio религ theolog богосл mytholog мифол textil forest лесн деньг terminolog terminos термин термін *医学 *醫學 *法律`,
} as const;
export type Kind = 'explains' | 'translates' | keyof typeof WORDS;
export const KINDS: Kind[] = ['explains', 'translates', ...(Object.keys(WORDS) as (keyof typeof WORDS)[])];
const EXPLAINS = 'толков explanat bedeutung тлумач';

/** Names of files often have accents as letters of their own, and some names have none at all. */
const fold = (s: string) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
const cut = (list: string) => fold(list).split(/\s+/);
const table = (Object.keys(WORDS) as (keyof typeof WORDS)[]).map((k) => [k, cut(WORDS[k])] as const);
const begins = (words: string[], list: readonly string[]) =>
  list.some((p) => (p.endsWith('!') ? words.includes(p.slice(0, -1)) : p[0] === '*' ? words.some((w) => w.includes(p.slice(1))) : words.some((w) => w.startsWith(p))));

/** Many files are named better than the dictionaries in them. A renamed one keeps what its own name tells. */
const namesOf = (d: Dict) => `${d.name} ${d.title ?? ''} ${d.path.split('/').pop()!.replace(/\.\w+(\.dz)?$/i, '')}`;
const names = new Map<string, string>();
/** For the words that a reader looks for. The builder asks for all dictionaries at every condition. */
export function nameOf(d: Dict) {
  const key = d.id + d.name;
  let name = names.get(key);
  if (name === undefined) names.set(key, (name = namesOf(d).toLowerCase()));
  return name;
}

const known = new Map<string, Kind[]>();
/** What the reader says comes before this, see `kindsOf` in rules.ts. */
export function guessKinds(d: Dict): Kind[] {
  const key = `${d.id} ${d.from}>${d.to} ${d.name}`;
  let kinds = known.get(key);
  if (!kinds) {
    const name = namesOf(d).replace(/phrase[\s_-]?book/gi, 'Phrasebook');
    // OxfordLaw is two words, MassMedia is one. WebViews of Android 5 know no \p{L}.
    const words = fold(`${name} ${name.replace(/([a-zа-я])([A-ZА-Я])/g, '$1 $2')}`).split(/[^a-z\u00c0-\u024f\u0370-\u1fff\u3040-\u9fff]+/).filter(Boolean);
    const found: Kind[] = table.filter(([, list]) => begins(words, list)).map(([k]) => k);
    if (!found.includes('encyclopedia') && words.some((w) => /^[a-z]{2,3}wiki$/.test(w))) found.push('encyclopedia');
    if (d.from && d.to && d.from !== d.to) found.unshift('translates');
    // Whatever explains words of a language in the same one and is nothing special.
    else if ((d.from || d.to) && (!found.length || begins(words, cut(EXPLAINS)))) found.unshift('explains');
    known.set(key, (kinds = found));
  }
  return kinds;
}
