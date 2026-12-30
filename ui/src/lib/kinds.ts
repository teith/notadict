// What a dictionary is about, by its name and the name of its file. Files do not tell it in any other way.
import type { Dict } from './backend';

/** In the order of the screen. Beginnings of words; one with "!" is a whole word. */
const WORDS = {
  slang: 'slang slangu сленг жаргон argot jerga gíria gergo gwar dialect dialekt диалект urban injures ругат матерн mat! bad!',
  idioms: 'idiom идиом ідіом phras фраз frazeolog modism locuci dichos refran refrán proverb пословиц поговор прислів крылат redewend redensart sprichw quotation citas citat цитат афоризм aforism aphoris expressions setexpress',
  synonyms: 'synon синон synony sinón sinon antonym антон thesaur тезаурус tezaurus bliskozn',
  collocations: 'collocat combinator сочета словосочет kollokation bbi! colocac',
  etymology: 'etym этимол етимол etimol origin herkunft происхожд',
  grammar: 'gramm грамм usage verbix verbs conjug konjug спряж глагол bescherelle morfolog морфол orthogr орфогр ortogr rechtschreib ударен mistake confus fowler',
  encyclopedia: 'encyclop encyklop enzykl encicl энцикл енцикл britannic brockhaus брокгауз wikipedia википед simplewiki',
  special: `medic медиц médic mediz klinisch pschyrembel anatom анатом pharm фарм dental стомат law! laws! legal юрид jurid juríd права! праву! правов recht! techn техн polytech политех engineer инженер maschin машин mechan механ
    building construc строит architect архитек econom эконом wirtschaft financ финанс bank банк account бухгалт audit аудит business бизнес commerc коммерч trade marketing маркет managem менедж insurance страх tax! налог
    comput компьют informat информат software telecom телеком electr электр physic физич physik chemi хими biolog биолог botan ботан zoolog зоолог agri сельскохоз ecolog эколог geolog геолог geograph географ mining горн
    oil! gas! нефт petrol nafta math матем astron астрон scien научн philosoph филос psych психол music муз art! arts! film! cinema кино sport спорт football milit воен naval marine! морск aviat авиац auto! automob autoserv автомоб
    wine! cook кулин culinar gastro patent патент paper! polygraph полиграф massmedia politic полит diplom дипломат religio религ theolog богосл mytholog мифол krystal textil forest лесн`,
} as const;
export type Kind = 'explains' | 'translates' | keyof typeof WORDS;
export const KINDS: Kind[] = ['explains', 'translates', ...(Object.keys(WORDS) as (keyof typeof WORDS)[])];
const EXPLAINS = 'толков explanat bedeutung тлумач';

const cut = (list: string) => list.split(/\s+/);
const table = (Object.keys(WORDS) as (keyof typeof WORDS)[]).map((k) => [k, cut(WORDS[k])] as const);
const begins = (words: string[], list: readonly string[]) =>
  list.some((p) => (p.endsWith('!') ? words.includes(p.slice(0, -1)) : words.some((w) => w.startsWith(p))));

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
export function kindsOf(d: Dict): Kind[] {
  const key = `${d.id} ${d.from}>${d.to} ${d.name}`;
  let kinds = known.get(key);
  if (!kinds) {
    // MassMedia is two words. WebViews of Android 5 know no \p{L}.
    const words = namesOf(d).replace(/([a-zа-я])([A-ZА-Я])/g, '$1 $2').toLowerCase().split(/[^a-z\u00c0-\u024f\u0370-\u1fff\u3040-\u9fff]+/).filter(Boolean);
    const found: Kind[] = table.filter(([, list]) => begins(words, list)).map(([k]) => k);
    if (!found.includes('encyclopedia') && words.some((w) => /^[a-z]{2,3}wiki$/.test(w))) found.push('encyclopedia');
    if (d.from && d.to && d.from !== d.to) found.unshift('translates');
    // Whatever explains words of a language in the same one and is nothing special.
    else if ((d.from || d.to) && (!found.length || begins(words, cut(EXPLAINS)))) found.unshift('explains');
    known.set(key, (kinds = found));
  }
  return kinds;
}
