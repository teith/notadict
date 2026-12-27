//! Names that dictionaries give to groups of words and to parts of speech.
//!
//! These are captions that stand before a list ("Synonyms:", "син.", "Gegenwörter"),
//! not words of the language: a caption counts only where a caption can stand.

use crate::fold::{fold, is_letter, is_word};
use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};

/// How words of a group belong to the word of the article. The order is that of the
/// groups on the screen, and the first one a word gets into is the one it stays in.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Kind {
    Syn,
    Ant,
    /// Close in meaning, but not the same.
    Near,
    /// "Animal" for "dog".
    Broader,
    /// "Poodle" for "dog".
    Narrower,
    /// "Finger" for "hand".
    Part,
    /// "Arm" for "hand".
    Whole,
    /// Words with the same root.
    Family,
    /// Expressions with the word.
    Phrase,
    /// A page that lists words on one subject.
    Topic,
    /// "See", "see also", "compare".
    See,
    /// Words of one subject that the article itself lists: "till", "counter" for "shop".
    Field,
    /// "Mother" for "father". The reader takes it for one of the others.
    Pair,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Pos {
    Noun,
    Verb,
    Adjective,
    Adverb,
    Pronoun,
    Numeral,
    Preposition,
    Conjunction,
    Interjection,
    Article,
    Particle,
    /// Prefixes, suffixes and combining forms.
    Affix,
    /// Expressions, idioms, proverbs.
    Phrase,
    /// Abbreviations.
    Short,
    /// Names of people and places.
    Name,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    Group(Kind),
    /// The meanings of the word follow.
    Meaning,
    /// A caption of something else: what follows it does not belong to a group.
    Other,
    /// The same, but it is still about the word: "Note: common species are {glad} and {merry}".
    Note,
}

const GROUPS: &[(Kind, &str)] = &[
    (
        Kind::Syn,
        "syn|syns|synon|synonym|synonyms|synonymous|synonymy|synonymous with|same as|also called|also known as|\
         called also|known also as|it is also called|it is called also|also named|also termed|also written|written also|also spelled|also spelt|spelled also|spelt also|\
         synonyme|synonyma|sinonimo|sinonimos|sinonim|sin|sinonimi|sinonime|synonymes|synoniem|synoniemen|synonymer|synonymum|\
         alternative forms|alternative form|alternative spellings|alternative spelling|variants|variantes orthographiques|nebenformen|nebenform|alternative schreibweisen|\
         synonimy|synonim|sinonimai|sinonimas|sünonüüm|sünonüümid|szinonima|szinonimák|synonyymi|synonyymit|synonyymejä|\
         samheiti|eş anlamlılar|eş anlamlı|eşanlamlı|eşanlamlılar|sinonimoj|sinonimo|đồng nghĩa|từ đồng nghĩa|\
         син|синон|синоним|синонимы|синонім|синоніми|сінонім|сінонімы|синоними|равнозначное|sinonimni|sopomenke|\
         συνώνυμα|συνώνυμο|συνών|συν|同義語|類義語|類語|同义词|同義詞|近义词|近義詞|동의어|유의어|비슷한말|\
         مترادف|مرادف|مرادفات|المرادفات|مترادفات|מילים נרדפות|נרדפות|समानार्थी|पर्यायवाची|คำพ้องความหมาย",
    ),
    (
        Kind::Ant,
        "ant|ants|antonym|antonyms|antonymous|opp|oppose|opposite|opposites|opposite of|contrary|contrasting words|\
         antonyme|gegenwort|gegenwörter|gegenteil|gegensatz|gegensätze|antonymes|contraire|contraires|\
         antónimo|antónimos|contrario|contrarios|contrari|contrario|antonimi|antônimo|antônimos|antoniem|antoniemen|\
         tegenstelling|tegengestelde|motsats|motsatser|antonymer|motsetning|modsætning|vastakohta|vastakohdat|ellentéte|ellentétes|\
         antonimy|antonim|antonyma|antonymum|opak|protiklad|antonimai|karşıt anlamlılar|karşıt anlamlı|zıt anlamlı|zıt anlamlılar|antonimoj|\
         trái nghĩa|từ trái nghĩa|ант|антон|антоним|антонимы|антонім|антоніми|антонімы|антоними|противоп|противоположное|\
         αντώνυμα|αντώνυμο|αντίθετα|αντίθετο|αντίθ|対義語|反対語|反意語|反义词|反義詞|반의어|반대말|\
         متضاد|أضداد|المتضادات|ניגודים|विलोम|विपरीतार्थी",
    ),
    (
        Kind::Near,
        "related|related words|related word|related to|similar|similar to|similar words|near synonyms|near synonym|analogous|analogous words|contrast|contrast with|\
         coordinate terms|coordinate term|attributes|attribute|verb group|pertains to|word finder|\
         sinnverwandte wörter|sinnverwandt|bedeutungsverwandt|sinnv|verwandte wörter|verwandte begriffe|\
         quasi synonymes|mots proches|vocabulaire apparenté par le sens|vocabulaire|voces afines|palabras relacionadas|relacionados|\
         parole correlate|termini correlati|verwante woorden|närliggande|besläktade ord|\
         согипонимы|близкие по смыслу|близкие по значению|сходные по смыслу|родственные понятия|\
         関連語|関連項目|相关词|相關詞|관련어|관련 어휘",
    ),
    (
        Kind::Broader,
        "hypernym|hypernyms|hyperonym|hyperonyms|broader|broader term|broader terms|type of|kind of|\
         oberbegriff|oberbegriffe|hyperonyme|hyperonymes|hiperónimo|hiperónimos|iperonimo|iperonimi|hiperonimy|hiperonim|hyperoniemen|\
         гипероним|гиперонимы|гіпероніми|хипероним|хипероними|上位語|上位词|상위어",
    ),
    (
        Kind::Narrower,
        "hyponym|hyponyms|narrower|narrower term|narrower terms|types|kinds|types of|kinds of|troponyms|\
         unterbegriff|unterbegriffe|hyponyme|hyponymes|hipónimo|hipónimos|iponimo|iponimi|hiponimy|hiponim|hyponiemen|\
         гипоним|гипонимы|гіпоніми|хипоним|хипоними|下位語|下位词|하위어",
    ),
    (
        Kind::Part,
        "meronym|meronyms|parts|part meronyms|member meronyms|substance meronyms|has parts|teile|méronymes|merónimos|meronimi|meronimy|\
         меронимы|мероним|meroniemen",
    ),
    (
        Kind::Whole,
        "holonym|holonyms|part of|parts of|part holonyms|member holonyms|substance holonyms|member of|\
         holonymes|holónimos|olonimi|holonimy|холонимы|холоним|holoniemen",
    ),
    (
        Kind::Family,
        "word family|word families|derived terms|derived term|derived words|derived|deriv|derivatives|derivations|\
         derivationally related forms|derivationally related|related terms|related forms|related form|related adjective|cognates|cognate|\
         other parts of speech|root family|compound family|\
         wortfamilie|wortbildungen|wortbildung|ableitung|ableitungen|abgeleitete begriffe|verkleinerungsformen|\
         dérivés|dérivé|mots dérivés|dér|famille de mots|famille|apparentés étymologiques|mots de la même famille|\
         derivados|palabras derivadas|familia de palabras|términos relacionados|formas derivadas|\
         derivati|parole derivate|termini derivati|famiglia|\
         termos derivados|palavras derivadas|termos relacionados|\
         afgeleide begrippen|afleidingen|verwante begrippen|avledningar|avledninger|afledte ord|sammensætninger|\
         родственные слова|однокоренные|однокоренные слова|однокор|производные|производные слова|производное|дериваты|родств|\
         ближайшее родство|этимологическое родство|споріднені слова|похідні|\
         wyrazy pokrewne|wyrazy pochodne|pokrewne|příbuzná slova|související|odvozená slova|odvozeniny|srodne riječi|izvedenice|\
         származékok|szóösszetételek|türemiş kelimeler|παράγωγα|συγγενικά|συγγενικές λέξεις|\
         派生語|派生词|派生詞|파생어|مشتقات|נגזרות|\
         compounds|komposita|zusammensetzungen|composés|compuestos|composti|samenstellingen|sammansättningar|сложные слова|σύνθετα",
    ),
    (Kind::Pair, "weibliche wortformen|männliche wortformen"),
    (
        Kind::Phrase,
        "idiom|idioms|phrase|phrases|phr|phrasal verb|phrasal verbs|phr v|phr verb|expression|expressions|set phrases|collocations|collocation|proverbs|proverb|sayings|\
         redewendung|redewendungen|wendungen|wendung|sprichwörter|sprichwort|charakteristische wortkombinationen|geflügelte worte|\
         locution|locutions|expressions idiomatiques|proverbe|proverbes|proverbes et phrases toutes faites|\
         locución|locuciones|expresiones|modismos|refranes|frases|locuzioni|proverbi|espressioni|modi di dire|\
         expressões|locuções|fraseologia|provérbios|uitdrukkingen|spreekwoorden|vaste voorzetsels|uttryck|fraser|talemåder|\
         фразеологизмы|фразеол|фраз|фразеологизмы и устойчивые сочетания|устойчивые сочетания|устойчивые выражения|словосочетания|\
         пословицы и поговорки|пословицы|поговорки|выражения|идиомы|фразеологізми|прислів'я|\
         związki frazeologiczne|frazeologia|wyrażenia|przysłowia|kolokacje|slovní spojení|fráze|rčení|frazeologija|\
         deyimler|atasözleri|szólások|εκφράσεις|φράσεις|\
         慣用句|成句|熟語|ことわざ|成语|成語|词组|詞組|短语|短語|惯用语|관용구|숙어|속담",
    ),
    (
        Kind::Topic,
        "topic|topics|subject|subjects|thesaurus|category|categories|smart vocabulary|vocabulary|see all topics|\
         wortfeld|wortfelder|sachgebiet|sachgruppe|thème|thèmes|tema|temas|categoría|categorías|temi|categoria|categorie|\
         тема|темы|рубрика|рубрики|категория|категории|тематика|kategorie|kategorien|kategoria|kategorije|тематичні групи",
    ),
    (
        Kind::See,
        "see|see also|also see|see under|see at|see also at|see below|see above|cf|cfr|conf|confer|compare|cp|compare with|q v|qv|vide|more at|note at|usage at|\
         siehe|siehe auch|siehe unter|s|s a|s auch|s u|vgl|vergleiche|vergleiche auch|\
         voir|voir aussi|voy|voyez|v|v aussi|comparez|\
         véase|véase también|vea|ver|ver también|v también|compárese|comp|veja|veja também|ver também|cfe|\
         vedi|vedi anche|confronta|si veda|\
         см|см также|см тж|см еще|смотри|смотри также|смотрите также|ср|ср также|сравн|сравни|срав|\
         див|див також|пор|порівняй|гл|виж|вж|види|\
         zob|zobacz|zob też|zobacz też|por|porównaj|viz|viz též|viz také|srov|srv|pozri|glej|vidi|usp|\
         zie|zie ook|vergelijk|se|se även|se också|jfr|jämför|jf|sml|se også|ks|katso|vrt|vertaa|lásd|vö|vezi|bkz|bakınız|krş|\
         βλ|βλέπε|βλέπε επίσης|πρβλ|参见|參見|参照|参阅|参看|見よ|참고|참조|→|⇒|➔|⇨|↑|↗|➡|☞",
    ),
];

/// Captions of what is not a group of words. Any caption written like the one that opened
/// a group ends it; these do so however they are written.
const OTHERS: &str = "translation|translations|etymology|origin|word origin|word history|history|pronunciation|examples|example|\
     references|further reading|anagrams|descendants|statistics|quotations|inflection|conjugation|declension|\
     übersetzungen|übersetzung|herkunft|aussprache|beispiele|beispiel|worttrennung|reime|homophone|ähnliche wörter|ähnlichkeiten|referenzen|quellen|\
     anagramme|anmerkung|anmerkungen|bekannte namensträger|entlehnungen|ähnliche wörter aus allen sprachen|\
     étymologie|étym|traductions|traduction|prononciation|exemples|homonymes|paronymes|anagrammes|historique|remarque|rem|voir la conjugaison|\
     etimología|traducciones|pronunciación|ejemplos|etimologia|traduzione|pronuncia|esempi|tradução|pronúncia|\
     перевод|переводы|этимология|этим|произношение|примеры|пример|морфологические и синтаксические свойства|библиография|\
     paronyms|homophones|homonyms|омонимы|паронимы|омофоны";

const NOTES: &str = "usage|usage notes|usage note|note|notes";

const MEANINGS: &str = "definition|definitions|meaning|meanings|sense|senses|bedeutung|bedeutungen|grammatische merkmale|définition|définitions|signification|significations|definición|definiciones|\
     significado|significados|definizione|definizioni|significato|significati|definição|definições|betekenis|betekenissen|betydelse|betydning|\
     значение|значения|семантические свойства|определение|значення|znaczenie|znaczenia|význam|významy|jelentés|anlam";

/// How explanatory dictionaries begin a definition that is nothing but another word, a word
/// of the same root or the same in meaning. The word stands right after.
const FORMULAS: &[(u8, Kind, &str)] = &[
    (
        FORM,
        Kind::Syn,
        "same as|the same as|synonym of|a synonym of|synonym for|a synonym for|variant form of|variant spelling of|short form of|shortened form of|alternative form of|alternative spelling of|obsolete form of|obsolete spelling of|archaic form of|archaic spelling of|\
         dated form of|dated spelling of|rare form of|rare spelling of|nonstandard form of|nonstandard spelling of|superseded spelling of|clipping of|ellipsis of|short for|\
         abbreviation of|initialism of|acronym of|contraction of|то же что|то же что и|то же самое что|те саме що|те ж що|същото като|dasselbe wie|même sens que|synonyme de|\
         lo mismo que|lo stesso che|o mesmo que|mesmo que|to samo co|totéž co|hetzelfde als|samma som|det samme som|\
         сокр от|сокращ от|сокращение от|разг сокр от|сокр разг от|n сокр от|abk für|abk von|abkürzung für|abkürzung von|abréviation de|abr de",
    ),
    (
        FORM,
        Kind::Family,
        "прил к|прилаг к|нареч к|сущ к|уменьш к|увелич к|женск к|жен к|ласк к|уменьш ласк к|ласкат к|уничиж к|пренебр к|презр к|страд к|сов к|несов к|однокр к|многокр к|\
         возвр к|взаимн к|сов и однокр к|уничижит к|числит порядк к|прич к|прич от|прич страд вр от|прич страд прош вр к|прич страд прош вр от|прич страд наст вр от|прич действ прош вр от|прич действ наст вр от|\
         прич прош вр страд от|деепр от|сравн к|сравн ст к|превосх к|превосх ст к|мн к|безл к|действие по глаг|действие по гл|действие по глаголу|состояние по глаг|состояние по гл|действие и состояние по глаг|действие и состояние по гл|\
         соотносящийся по знач с сущ|соотносящийся по значению с существительным|связанный соотносящийся по значению с существительным|связанный соотносящийся по значению с сущ|\
         соотносящийся по знач с глаг|соотносящийся по знач с прил|соотносящийся по знач с нареч|процесс действия по знач глаг|процесс действия по знач гл|\
         действие по знач глаг|действие по знач гл|действие по значению глаг|действие по значению гл|действие по значению глагола|результат действия по знач глаг|результат действия по знач гл|\
         состояние по знач глаг|состояние по знач гл|состояние по значению гл|состояние по значению глагола|отвлеч сущ по знач прил|свойство по знач прил|свойство по значению прил|свойство по значению прилагательного|\
         отвлеч сущ к|зменш до|збільш до|прикм до|присл до|жін до|пестл до|дія за знач|\
         diminutive of|dim of|augmentative of|feminine of|fem of|female equivalent of|plural of|feminine plural of|masculine plural of|inflection of|compound of|\
         past participle of|present participle of|gerund of|\
         diminutif de|dimin de|féminin de|fém de|action de|part passé de|participe passé de|part prés de|participe présent de|\
         diminutivo de|dim de|aument de|aum de|femenino de|participio de|acción de|acción y efecto de|accion y efecto de|\
         diminutivo di|accrescitivo di|femminile di|participio passato di|\
         verkleinerungsform von|verkleinerungsform zu|weibliche form von|weibliche form zu|\
         zdr od|zgr od|forma żeńska od|zdrob od|zdrobnění od",
    ),
    (
        FORM | FIRST,
        Kind::Family,
        "буд вр от|наст вр от|прош вр от|мн ч от|мн от|пов накл от|повел накл от|сравн ст от|превосх ст от|\
         pres p от|pres part от|p p от|past part от|p и p p от|past и p p от|past и past part от|p от|past от|pl от|comp от|sup от|superl от|pt от|ppt от|pt ppt от|pt и ppt от|f к|\
         past tense of|past tense and past participle of|past of|past and past participle of|simple past of|simple past tense of|simple past and past participle of|\
         simple past tense and past participle of|comparative of|comparative form of|superlative of|superlative form of|plural form of",
    ),
    (FORM, Kind::Near, "variant of|a variant of"),
    (
        AFTER,
        Kind::Syn,
        "sometimes called|often called|usually called|commonly called|popularly called|otherwise called|better known as|now called|now usually called|formerly called|formerly called also|\
         sometimes written|formerly written|formerly written also|abbreviated|abbreviated as|also abbreviated|also abbreviated as|commonly abbreviated|commonly abbreviated as|usually abbreviated as",
    ),
    (OWN, Kind::Syn, "another name for|another term for|another word for|alternative name for|alternative term for|autre nom de|autre nom du|autre nom de la|anderer name für|otro nombre de|altro nome di|outro nome de"),
    (
        OWN,
        Kind::Broader,
        "a kind of|kind of|a type of|type of|a species of|species of|a sort of|sort of|a variety of|variety of|a breed of|a style of|\
         sorte de|une sorte de|espèce de|une espèce de|type de|variété de|eine art|art von|tipo de|un tipo de|especie de|una especie de|clase de|variedad de|\
         tipo di|un tipo di|specie di|una specie di|sorta di|varietà di|espécie de|uma espécie de|variedade de|soort|een soort|en sorts|ett slags|en slags",
    ),
    (
        OWN | INSIDE,
        Kind::Ant,
        "the opposite of|the exact opposite of|the direct opposite of|the contrary of|the reverse of|the antithesis of|\
         contraire de|le contraire de|il est opposé à|das gegenteil von|gegenteil von|lo contrario de|il contrario di|o contrário de|przeciwieństwo",
    ),
    (
        INSIDE,
        Kind::Ant,
        "opposed to|as opposed to|contrasted with|contrasted to|as contrasted with|in contrast to|in contrast with|in distinction from|in contradistinction to|in contradistinction from|\
         противоп|par opposition à|se dit par opposition à|gegensatz|im gegensatz zu|por oposición a|in contrapposizione a|por oposição a|in tegenstelling tot|w przeciwieństwie do",
    ),
    (INSIDE, Kind::Near, "distinguished from|as distinguished from|as distinct from"),
];
/// The word is one of the language of the headwords, in whatever language it is explained.
pub const FORM: u8 = 1;
/// It is of the language of the definition: "a kind of bread".
pub const OWN: u8 = 2;
/// The words stand after a meaning: "…; opposed to glad". A meaning that begins so may be
/// something else: "Opposed to the office of a judge".
pub const INSIDE: u8 = 4;
/// They say it of the whole meaning after a full stop, a dash or a semicolon only: "a person,
/// commonly called an end user, may…"
pub const AFTER: u8 = 8;
/// What stands before them is the word itself with its marks: "went [went] _p. от go".
pub const FIRST: u8 = 16;

const POS: &[(Pos, &str)] = &[
    (
        Pos::Noun,
        "n|noun|nouns|n pl|n sg|pl|sg|noun plural|plural noun|singular noun|mass noun|countable noun|uncountable noun|noun phrase|\
         substantiv|subst|s|sb|m|f|nt|sm|sf|s m|s f|s n|n m|n f|n n|nm|nf|nom|nom masculin|nom féminin|nom commun|sust|sustantivo|sostantivo|substantivo|zn|zelfstandig naamwoord|\
         сущ|существительное|им сущ|ім|іменник|м|ж|с|ср|мн|м р|ж р|ср р|rzeczownik|rzecz|podstatné jméno|podst|főnév|fn|isim|is|ουσ|ουσιαστικό|名詞|名词|名|명사|اسم|masc|fem|neut|masculine|feminine|neuter|noun common|noun common futsuumeishi",
    ),
    (
        Pos::Verb,
        "v|vb|verb|verbs|vt|vi|v t|v i|v tr|v intr|v a|v n|v refl|transitive verb|intransitive verb|verb transitive|verb intransitive|verb neuter|verb active|aux|auxiliary verb|modal verb|phrasal verb|phr v|\
         verbe|verbe transitif|verbe intransitif|verbo|v tr e intr|werkwoord|ww|verbum|zeitwort|\
         гл|глаг|глагол|дієсл|дієслово|czasownik|czas|sloveso|slov|ige|fiil|ρ|ρήμα|動詞|动词|动|동사|فعل|св|нсв|сов|несов",
    ),
    (
        Pos::Adjective,
        "a|adj|adjs|adjective|adjectives|adjektiv|eigenschaftswort|adjectif|adjetivo|aggettivo|agg|adjectivo|bn|bijvoeglijk naamwoord|adjektiivi|\
         прил|прилагательное|им прил|прикм|прикметник|przymiotnik|przym|přídavné jméno|příd|melléknév|mn|sıfat|sıf|επίθ|επίθετο|形容詞|形容词|形|형용사|صفة|صفت|predic|attr",
    ),
    (
        Pos::Adverb,
        "adv|ad|advs|adverb|adverbs|adverbium|umstandswort|adverbe|adverbio|avverbio|avv|advérbio|bw|bijwoord|adverbi|\
         нар|нареч|наречие|присл|прислівник|przysłówek|przysł|příslovce|přísl|határozószó|hsz|zarf|επίρρ|επίρρημα|副詞|副词|副|부사|قيد|ظرف",
    ),
    (Pos::Pronoun, "pron|pronoun|pronouns|pronomen|pronom|pronombre|pronome|мест|местоимение|займ|займенник|zaimek|zájmeno|代名詞|代词|대명사"),
    (Pos::Numeral, "num|numeral|number|zahlwort|numerale|numéral|cardinal number|ordinal number|числ|числительное|liczebnik|číslovka|数詞|数词|수사|num card|num ord"),
    (Pos::Preposition, "prep|preposition|präp|präposition|préposition|prép|preposición|preposizione|preposição|предл|предлог|прийм|przyimek|předložka|前置詞|介词|전치사"),
    (Pos::Conjunction, "conj|conjunction|konj|konjunktion|cj|conjonction|conjunción|congiunzione|conjunção|союз|спол|spójnik|spojka|接続詞|连词|접속사"),
    (Pos::Interjection, "int|interj|interjection|excl|exclamation|interjektion|interjección|interiezione|interjeição|межд|междометие|вигук|wykrzyknik|citoslovce|感動詞|叹词|감탄사"),
    (Pos::Article, "art|article|artikel|artículo|articolo|artigo|артикль|determiner|det|冠詞|冠词|관사"),
    (Pos::Particle, "part|particle|partikel|частица|част|частка|partykuła|částice|助詞|助词|조사"),
    (Pos::Affix, "pref|prefix|suf|suff|suffix|präfix|préfixe|suffixe|prefijo|sufijo|prefisso|suffisso|приставка|суффикс|comb form|combining form|接頭辞|接尾辞|接頭語|接尾語"),
    (Pos::Phrase, "phrase|phr|phrases|idiom|idioms|proverb|expression|redewendung|locution|loc|фраз|идиома|выражение|прост фраз"),
    (Pos::Short, "abbr|abbrev|abbreviation|abk|abkürzung|abréviation|abrév|abreviatura|abbreviazione|initialism|acronym|сокр|сокращение|скор|skrót|zkratka|略語|缩写"),
    (Pos::Name, "proper noun|proper name|pn|eigenname|nom propre|nombre propio|nome proprio|имя собственное|имя собств|固有名詞|geographical name|biographical name"),
];

/// Some of these names mean more than a part of speech. "Part." is a mark, but "part", "spare
/// part", "a spider" and "с трудом" are words like all others.
const EVERYDAY: &str = "a|s|v|is|ad|det|determiner|aux|art|part|nom|number|numeral|phrase|phrases|idiom|idioms|proverb|expression|locution|article|particle|partikel|exclamation|conjunction|\
     prefix|suffix|abbreviation|acronym|initialism|masculine|feminine|neuter|präfix|abkürzung|préfixe|suffixe|abréviation|conjonction|artículo|prefijo|sufijo|abreviatura|conjunción|\
     articolo|prefisso|suffisso|abbreviazione|congiunzione|artigo|conjunção|czas|rzecz|skrót|spojka|částice|zkratka|ige|isim|fiil|zarf|\
     с|союз|выражение|частица|предлог|приставка|суффикс|наречие|сокращение|идиома|частка";

/// Names by their folded texts. Most of what is looked up is none of them, and the first two
/// letters are enough to tell: folding every piece of every article would take longer than
/// all the rest.
struct Names<T> {
    map: HashMap<String, T>,
    /// Bits of the first letters, and by each of them those of the second ones.
    first: u64,
    second: [u64; 64],
}
impl<T> Names<T> {
    fn new(map: HashMap<String, T>) -> Self {
        let mut out = Names { map, first: 0, second: [0; 64] };
        for name in out.map.keys() {
            let mut letters = name.chars().map(Self::bit);
            if let Some(Some(a)) = letters.next() {
                out.first |= 1 << a;
                if let Some(Some(b)) = letters.next() {
                    out.second[a] |= 1 << b;
                }
            }
        }
        out
    }
    /// Only letters that folding does not change but for their case.
    fn bit(c: char) -> Option<usize> {
        match c {
            'a'..='z' | 'A'..='Z' => Some(c.to_ascii_lowercase() as usize % 64),
            'й' | 'Й' => None,
            'а'..='я' => Some(c as usize % 64),
            'А'..='Я' => Some((c as usize + 32) % 64),
            _ => None,
        }
    }
    /// Whether a name may begin like this text.
    fn may(&self, text: &str) -> bool {
        let mut letters = text.chars().skip_while(|c| !is_word(*c)).map(Self::bit);
        match (letters.next().flatten(), letters.next().flatten()) {
            (Some(a), Some(b)) => self.second[a] >> b & 1 == 1,
            (Some(a), None) => self.first >> a & 1 == 1,
            _ => true,
        }
    }
    fn get(&self, folded: &str) -> Option<&T> {
        self.map.get(folded)
    }
}

fn groups() -> &'static Names<Mark> {
    static MAP: OnceLock<Names<Mark>> = OnceLock::new();
    MAP.get_or_init(|| {
        let of = |names: &'static str, mark: Mark| names.split('|').map(move |s| (fold(s), mark));
        let mut map: HashMap<String, Mark> = of(OTHERS, Mark::Other).chain(of(NOTES, Mark::Note)).chain(of(MEANINGS, Mark::Meaning)).collect();
        for (kind, names) in GROUPS.iter().rev() {
            map.extend(of(names, Mark::Group(*kind)));
        }
        Names::new(map)
    })
}

/// First words of captions that have several.
fn beginnings() -> &'static HashSet<String> {
    static SET: OnceLock<HashSet<String>> = OnceLock::new();
    SET.get_or_init(|| groups().map.keys().map(|k| k.split(' ').next().unwrap_or("").to_string()).collect())
}

/// Formulas and their first words.
fn formulas() -> &'static (Names<(u8, Kind)>, HashSet<String>) {
    static MAP: OnceLock<(Names<(u8, Kind)>, HashSet<String>)> = OnceLock::new();
    MAP.get_or_init(|| {
        let map: HashMap<String, (u8, Kind)> = FORMULAS.iter().flat_map(|(way, kind, names)| names.split('|').map(|s| (fold(s), (*way, *kind)))).collect();
        let first = map.keys().map(|k| k.split(' ').next().unwrap_or("").to_string()).collect();
        (Names::new(map), first)
    })
}

/// The formula that a sentence or a part of it begins with: how it is used, what it says and
/// where it ends there.
pub fn formula(text: &str) -> Option<(u8, Kind, usize)> {
    let (map, first) = formulas();
    if !map.may(text) {
        return None;
    }
    let (mut key, mut found, mut at) = (String::new(), None, 0);
    for _ in 0..7 {
        // Words of one formula stand close to each other.
        let Some(from) = text[at..].find(is_word).filter(|n| *n <= 4).map(|n| at + n) else { break };
        let to = from + text[from..].find(|c: char| !is_word(c)).unwrap_or(text.len() - from);
        let word = fold(&text[from..to]);
        if key.is_empty() {
            if !first.contains(&word) {
                return None;
            }
        } else {
            key.push(' ');
        }
        key.push_str(&word);
        if let Some((way, kind)) = map.get(&key) {
            // "The reverse of a coin" is a side of it.
            let side = key.ends_with("reverse of") && text[to..].split_whitespace().next().is_some_and(article);
            found = (!side).then_some((*way, *kind, to));
        }
        at = to;
    }
    found
}

fn poses() -> &'static Names<Pos> {
    static MAP: OnceLock<Names<Pos>> = OnceLock::new();
    MAP.get_or_init(|| Names::new(POS.iter().rev().flat_map(|(pos, names)| names.split('|').map(|s| (fold(s), *pos))).collect()))
}

/// Longest caption worth looking up, in bytes of its folded form.
const LONGEST: usize = 90;

/// What a caption says. `text` comes as it is written, with or without a colon.
pub fn mark(text: &str) -> Option<Mark> {
    let text = text.trim_matches(|c: char| c.is_whitespace() || matches!(c, ':' | '.' | '：' | '[' | ']' | '(' | ')' | '-' | '–' | '—' | '*' | '•' | '■' | '♦' | '=' | '+'));
    if text.is_empty() || text.len() > LONGEST {
        return None;
    }
    let map = groups();
    if !map.may(text) {
        return None;
    }
    // "Ähnliche Wörter (Deutsch)"
    let bare = || text.split_once(" (").filter(|t| t.0.chars().count() > 3).and_then(|t| map.get(&fold(t.0)));
    map.get(&fold(text)).or_else(bare).copied()
}

/// "Dér." and "sin." are abbreviations, "der" and "sin" are words of other languages.
pub fn is_word_too(text: &str) -> bool {
    matches!(&*fold(text), "der" | "sin" | "se" | "is" | "por" | "ver")
}

/// Small words that stand before a word in a list and say nothing: "das Glück", "to rejoice".
pub fn article(word: &str) -> bool {
    static SET: OnceLock<HashSet<&str>> = OnceLock::new();
    let all = || {
        let all = "a|an|the|to|der|die|das|den|dem|des|ein|eine|einen|einem|einer|eines|sich|le|la|les|l|un|une|se|s|el|los|las|lo|una|unos|unas|il|i|gli|uno|si|o|os|as|um|uma|uns|umas|\
                   de|het|een|zich|te|en|ett|den|det|et|ei|sig|seg|att|at|å|az|egy|bir|ο|η|το|οι|τα|να";
        all.split('|').collect()
    };
    let word = word.trim_matches(|c: char| !is_letter(c));
    word.len() <= 12 && SET.get_or_init(all).contains(&*word.to_lowercase())
}

/// "Voy. aussi glad", "см. также"
pub fn also(word: &str) -> bool {
    word.len() <= 12 && matches!(&*word.to_lowercase(), "also" | "auch" | "aussi" | "ook" | "även" | "också" | "også" | "también" | "também" | "anche" | "też" | "także" | "též" | "také" | "также" | "тж" | "також")
}

/// How a list ends that could be longer.
const SO_ON: [&str; 24] = [
    " etc", " &c", " et cetera", " and others", " and so on", " and the like", " usw", " u. a", " u.a", " ecc", " и т", " и т. д", " и т.д", " и т. п", " и т.п", " и др", " и пр", " и проч", " та ін", " і т. д", " itd", " itp", " atd", " apod",
];

/// "Glad, merry etc." and "дом и т. д." without their end.
pub fn so_on(text: &str) -> &str {
    let bare = text.trim_end_matches([' ', '.', ',']);
    // Most pieces end in another letter.
    if !bare.ends_with(['c', 'a', 's', 'n', 'e', 'w', 'd', 'p', 'т', 'д', 'п', 'р', 'ч', 'н']) {
        return text;
    }
    SO_ON.iter().find_map(|end| bare.strip_suffix(end)).filter(|rest| rest.contains(is_letter)).unwrap_or(text)
}

/// Whether a list ends here: "etc", "нырнуть и т. п".
pub fn ends(text: &str) -> bool {
    SO_ON.iter().any(|end| end[1..] == *text) || so_on(text) != text
}

/// "Clean; as, a clean face; hence, honest": after examples comes another meaning.
pub fn another(text: &str) -> bool {
    let first = text.split(' ').next().unwrap_or(text);
    matches!(first, "hence" | "also" | "especially" | "esp" | "specifically" | "specif" | "sometimes" | "often" | "usually" | "figuratively" | "fig")
}

/// "See {Grain weevil}, under {Weevil}", "under 2d {But}": the name of an article comes after it.
pub fn under(text: &str) -> bool {
    let first = text.split(' ').find(|w| *w != "and");
    first.is_some_and(|w| matches!(w, "under" | "unter" | "sous" | "onder" | "bajo" | "sotto" | "sob" | "pod" | "под"))
}

/// "See below", "см. ниже", "see usage notes", "see page 12", "см. рис. 3": a place in the text and
/// no word. `after` is what follows this piece.
pub fn elsewhere(text: &str, after: &str) -> bool {
    const PLACES: &str = "above|below|supra|infra|overleaf|there|here|ibid|ibidem|oben|unten|dort|hier|ebenda|ci-dessus|ci-dessous|plus haut|plus bas|arriba|abajo|sopra|sotto|acima|abaixo|\
         boven|onder|aldaar|ovan|nedan|ovenfor|nedenfor|wyżej|niżej|tamże|výše|níže|tamtéž|выше|ниже|там же|вище|нижче|тамже|fent|lent|yllä|alla|yukarı|aşağı";
    /// In a list they are words: "cf. note, remark".
    const PARTS: &str = "noun|verb|adjective|adverb|etymology|usage|usage note|usage notes|note|notes|text|next|preceding|following|пред|след";
    /// Only with a number.
    const NUMBERED: &str = "page|pages|p|pp|fig|figs|figure|figures|table|tables|chapter|section|item|sense|senses|def|definition|definitions|seite|s|abb|abbildung|tabelle|kapitel|bedeutung|sens|tableau|\
         рис|рисунок|стр|с|табл|таблицу|гл|главу|п|пункт|знач";
    // Most pieces are longer.
    if text.len() > 40 {
        return false;
    }
    let is = |list: &str, name: &str| list.split('|').any(|p| p == name);
    let digit = |text: &str| text.trim_start_matches(['.', ' ', '\u{a0}', '№']).starts_with(|c: char| c.is_ascii_digit());
    let text = text.to_lowercase();
    if also(&text) || is(PLACES, &text) {
        return true;
    }
    // "Noun sense 1", "etymology 2"
    let mut part = numbered(&text, false).unwrap_or(&text);
    while let Some((before, _)) = part.rsplit_once(' ').filter(|p| of_meaning(p.1)) {
        part = before.trim_end_matches(|c| !is_word(c));
    }
    let list = after.trim_start().strip_prefix([',', ';']).is_some_and(|t| !digit(t) && !t.trim_start().split(|c| !is_word(c)).next().is_some_and(of_meaning));
    if is(PARTS, part) && !list {
        return true;
    }
    let (name, rest) = text.split_at(text.find(|c| !is_word(c)).unwrap_or(text.len()));
    // "(см. рис.)" is about a picture: rice is written without a full stop.
    is(NUMBERED, name) && (digit(rest) || (rest.is_empty() && (digit(after) || (after.starts_with(".)") && matches!(name, "рис" | "табл" | "fig" | "abb")))))
}

/// A number of a meaning, or of one of the words that are written alike: "2", "1a", "3rd", "II".
/// A year has more digits.
fn number(word: &str) -> bool {
    let end = word.trim_start_matches(|c: char| c.is_ascii_digit());
    matches!(word.len() - end.len(), 1 | 2) && end.chars().count() <= 2
}

/// "V" and "X" by themselves are letters: "factor V", "brand X".
fn roman(word: &str) -> bool {
    matches!(word, "I" | "II" | "III" | "IV" | "VI" | "VII" | "VIII" | "IX")
}

/// Words that stand with the number of a meaning: "glad in sense 2", "дом во 2 знач.".
pub fn of_meaning(word: &str) -> bool {
    word.len() <= 24 && matches!(&*fold(word), "в" | "во" | "у" | "in" | "im" | "the" | "its" | "en" | "au" | "aux" | "sense" | "senses" | "meaning" | "meanings" | "def" | "definition" | "bed" | "bedeutung" | "sens" | "zn" | "знач" | "значении" | "значениях")
}

/// What stands before the number of a meaning, when nothing else follows it: "дом 1 и 2", "мазать в"
/// for "мазать в 1 знач.". With `letters` so do "back II" and "bail III вычерпывать воду", though
/// "Sol III" is a name.
pub fn numbered(text: &str, letters: bool) -> Option<&str> {
    // Most pieces have no number.
    if !text.bytes().any(|b| b.is_ascii_digit() || (letters && b == b'I')) || text.contains([':', '%', '/', '°', '+', '=']) {
        return None;
    }
    let words = |text| <str>::split(text, |c| !is_word(c)).filter(|w: &&str| !w.is_empty());
    let number = |w: &str| number(w) || (letters && roman(w));
    let (at, first) = text.match_indices(' ').find_map(|(at, _)| Some((at, words(&text[at..]).next().filter(|w| number(w))?)))?;
    let head = text[..at].trim_end_matches(|c| !is_word(c));
    let after = words(&text[at..]).skip(1).find(|w| !(number(w) || super::conjunction(w) || of_meaning(w) || pos(w).is_some()));
    // A translation may stand after a number of this kind.
    let ends = after.is_none_or(|w| roman(first) && super::writing(w).is_some_and(|own| super::writing(head) != Some(own)));
    (ends && !head.is_empty()).then_some(head)
}

/// "Обычно в выражении", "seulement dans cette locution": an expression with the word follows.
pub fn of_phrases(text: &str) -> bool {
    let last = text.rsplit(' ').next().unwrap_or("");
    matches!(last, "выражении" | "выражениях" | "выраж" | "сочетании" | "сочетаниях" | "сочет") || matches!(mark(last), Some(Mark::Group(Kind::Phrase)))
}

/// "То, что пролито", "osoba, która śpiewa": the second part tells which one is meant. English and
/// French have no comma there, and "die" may as well be an article.
pub fn clause(text: &str) -> bool {
    text.split_once(' ').is_some_and(|(first, _)| {
        matches!(
            first,
            "что" | "чего" | "чему" | "чем" | "кто" | "кого" | "кому" | "чей" | "чья" | "чьё" | "чьи" | "где" | "куда" | "когда" | "що" | "хто" | "який" | "яка" | "яке" | "які" | "co" | "kto" | "kdo" | "kde" | "gdzie" | "jenž" | "jež" | "čo" | "was" | "wer" | "wo" | "dessen" | "deren"
        ) || ["котор", "котр", "któr", "kter", "ktor", "welch"].iter().any(|w| first.starts_with(w))
    })
}

/// Marks of gender and number that stand behind a noun. "Ср." is more often "compare".
pub fn gender(text: &str) -> bool {
    let is = |w: &str| matches!(w, "m" | "f" | "n" | "nt" | "mf" | "pl" | "sg" | "mpl" | "fpl" | "npl" | "masc" | "fem" | "neut" | "м" | "ж" | "мн");
    text.len() <= 12 && text.starts_with(is_letter) && text.split([' ', '/', '.', ',']).filter(|w| !w.is_empty()).all(is)
}

/// "Cyganić (imperfective) ocyganić" are two verbs of one meaning.
pub fn aspect(text: &str) -> bool {
    matches!(&*fold(text.trim()), "imperfective" | "perfective" | "impf" | "imperf" | "ipf" | "pf" | "perf" | "ndk" | "dk" | "несов" | "сов" | "нсв" | "св")
}

/// "The opposite of something" names no word.
pub fn anything(word: &str) -> bool {
    matches!(&*fold(word), "something" | "someone" | "anything" | "etwas" | "jemand" | "quelque chose" | "quelqu'un" | "algo" | "alguien" | "qualcosa" | "qualcuno")
}

/// A caption with a word after it: "Synonyms of happy", "same as glad", "see joy".
pub fn lead(text: &str) -> Option<(Mark, &str, &str)> {
    let map = groups();
    let text = text.trim();
    let first = text.split_once(' ')?.0;
    if !map.may(first) || !beginnings().contains(&fold(first)) {
        return None;
    }
    // The longest caption: "see also joy" is not about "also joy".
    let ends = text.char_indices().filter(|c| c.1 == ' ').map(|c| c.0).take(3).collect::<Vec<_>>();
    let (at, m) = ends.iter().rev().find_map(|at| Some((*at, *map.get(&fold(&text[..*at]))?)))?;
    // "Note: at school" is no "note at".
    if text[..at].trim_end_matches(':').contains(':') {
        return None;
    }
    let (name, rest) = (&text[..at], text[at..].trim_start());
    // "s", "v", "a" are too short to be told from other words, and "se livre" is a verb.
    if name.chars().filter(|c| is_letter(*c)).count() < 2 || (is_word_too(name) && !name.ends_with(['.', ':'])) {
        return None;
    }
    // "Contrary to nature" and "opposite in effect" name no opposite.
    let adjective = matches!(&*fold(name), "opposite" | "contrary" | "contraire" | "contrario");
    if adjective && !["de ", "du ", "d'", "d’"].iter().any(|s| rest.starts_with(s)) {
        return None;
    }
    let small = ["of", "for", "to", "zu", "von", "de", "du", "di", "da", "del", "к", "для", "слова"];
    let rest = match rest.split_once(' ') {
        Some((first, tail)) if small.contains(&first) => tail,
        _ => rest.strip_prefix("d'").or(rest.strip_prefix("d’")).unwrap_or(rest),
    };
    Some((m, name, rest.trim()))
}

/// Whether the name of a part of speech is a word of its own: "part", "number", "союз".
pub fn is_everyday(text: &str) -> bool {
    static SET: OnceLock<HashSet<String>> = OnceLock::new();
    text.len() <= 30 && SET.get_or_init(|| EVERYDAY.split('|').map(fold).collect()).contains(&fold(text.trim_matches(|c: char| !is_word(c))))
}

/// The part of speech that a caption names: "adj.", "сущ.", "v. t.", "n [C]".
pub fn pos(text: &str) -> Option<Pos> {
    if text.len() > 60 {
        return None;
    }
    let map = poses();
    let text = text.split(['[', '(', '<']).find(|t| !t.trim().is_empty()).unwrap_or("");
    let of = |s: &str| Some(s.trim_matches(|c: char| !is_word(c))).filter(|s| map.may(s)).and_then(|s| map.get(&fold(s))).copied();
    if let Some(p) = of(text) {
        return Some(p);
    }
    // "n, pl", "adj & adv", "transitive verb": the first or the last word tells.
    let parts: Vec<&str> = text.split([',', ';', '&', '/', ' ']).filter(|p| !p.trim().is_empty()).collect();
    if parts.len() > 5 || parts.len() < 2 {
        return None;
    }
    let (last, before) = parts.split_last()?;
    // "die pl.", but not "sharp; hard, as f, p, s".
    let number = || last.starts_with("pl") && before.iter().all(|w| article(w));
    // "A, n", but not "a spider" and "a part".
    let marks = || parts.iter().all(|p| of(p).is_some()) && !parts.iter().all(|p| is_everyday(p));
    let told = |s: &str| of(s).filter(|_| !is_everyday(s) || marks());
    told(parts[0]).or_else(|| told(last).filter(|_| last.chars().count() > 2 || number()))
}

/// What the class of an element or a type of a reference says.
pub enum Class {
    Group(Kind),
    /// Sentences with the word: nothing in them is about the word itself.
    Example,
    /// Sounds, transcriptions, buttons.
    Skip,
    /// A part of speech, a domain, a style.
    Label,
    /// A part of speech.
    Pos,
}

pub fn class(value: &str) -> Option<Class> {
    let mut found = None;
    for word in split_names(value) {
        let c = match &*word {
            "syn" | "syns" | "nsyn" | "synlist" | "synset" | "thes" | "synonymlist" => Class::Group(Kind::Syn),
            "ant" | "ants" | "opp" | "opposite" | "opposites" => Class::Group(Kind::Ant),
            "hpr" | "hypernym" | "hypernyms" | "hyperonyms" | "hyper" => Class::Group(Kind::Broader),
            "hpn" | "hyponym" | "hyponyms" | "hypo" => Class::Group(Kind::Narrower),
            "mer" | "meronym" | "meronyms" => Class::Group(Kind::Part),
            "hol" | "holonym" | "holonyms" => Class::Group(Kind::Whole),
            "ent" | "related" | "relatedwords" | "nearsyn" | "coordinate" | "vocab" => Class::Group(Kind::Near),
            "wordfinder" => Class::Group(Kind::Field),
            "wordfamily" | "wordfam" | "wordfams" | "family" | "deriv" | "derivs" | "derived" | "derivedterms" | "derivative" | "derivatives" | "derivation" | "rootfamily" | "compoundfamily" => {
                Class::Group(Kind::Family)
            }
            "idioms" | "idiom" | "idm" | "idms" | "phrases" | "phrasalverbs" | "phrasalverb" | "pvlist" | "phrvb" | "phrvbs" | "colloc" | "collocs" | "collocations" | "collocation" => Class::Group(Kind::Phrase),
            "topic" | "topics" | "categ" | "category" | "categories" => Class::Group(Kind::Topic),
            "xr" | "xref" | "xrefs" | "crossref" | "crossrefs" | "crossreference" | "see" | "seealso" | "cp" => Class::Group(Kind::See),
            "ex" | "exs" | "exa" | "exm" | "eg" | "example" | "examples" | "extraexamples" | "x" | "xs" | "quote" | "quotes" | "quotation" | "quotations" | "citation" | "citations" | "corpus" | "sentence" | "sentences" => {
                Class::Example
            }
            "pron" | "prons" | "phon" | "phons" | "phonetic" | "phonetics" | "pronunciation" | "transcription" | "ipa" | "tr" | "sound" | "audio" | "speaker" | "btn" | "button" | "etym" | "etymology" | "origin" | "wordorigin"
            | "verbforms" | "inflections" | "inflection" | "conjugation" | "declension" | "hyphenation" | "translations" | "thumbcaption" => Class::Skip,
            // Boxes of learners' dictionaries: words that go with this one or look like it, and notes.
            "snippet" | "mlt" | "homophone" | "homophones" | "cult" | "langbank" | "whichword" | "moreabout" | "britishamerican" | "express" => Class::Skip,
            "pos" | "gr" | "gram" | "grammar" | "gramgrp" | "partofspeech" | "wordclass" => Class::Pos,
            "p" | "abr" | "abbr" | "label" | "labels" | "lab" | "usage" | "register" | "style" | "domain" | "geo" | "reg" | "dom" | "usg" | "cf" => Class::Label,
            // Levels of language learners: "Difficulty and failure b2".
            "cefr" => return Some(Class::Skip),
            w if w.starts_with("synonym") => Class::Group(Kind::Syn),
            w if w.starts_with("antonym") => Class::Group(Kind::Ant),
            _ => continue,
        };
        // "xref synonyms", "xr syn": what is more exact wins.
        let better = matches!((&found, &c), (None, _) | (Some(Class::Group(Kind::See)), Class::Group(_)));
        if better {
            found = Some(c);
        }
    }
    found
}

/// Words of a class: "xref-Synonyms" is "xref" and "synonyms", "which_word" is itself without
/// the line and also gives its parts.
fn split_names(value: &str) -> impl Iterator<Item = String> + '_ {
    let whole = Some(value).filter(|v| v.contains('_') && v.len() < 30).map(|v| v.replace('_', "").to_ascii_lowercase());
    whole.into_iter().chain(value.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && w.len() < 30).map(|w| w.to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captions() {
        for (text, kind) in [
            ("Synonyms:", Kind::Syn),
            ("син.:", Kind::Syn),
            ("Sinónimos:", Kind::Syn),
            ("Gegenwörter:", Kind::Ant),
            ("ANT:", Kind::Ant),
            ("см. тж.", Kind::See),
            ("→", Kind::See),
            ("Wortbildungen:", Kind::Family),
            ("Oberbegriffe", Kind::Broader),
            ("비슷한말", Kind::Syn),
        ] {
            assert_eq!(mark(text), Some(Mark::Group(kind)), "{text}");
        }
        assert_eq!((mark("Übersetzungen:"), mark("Ähnliche Wörter (Deutsch):")), (Some(Mark::Other), Some(Mark::Other)));
        assert_eq!(mark("see how it goes"), None);
        assert_eq!(lead("Synonyms of happy"), Some((Mark::Group(Kind::Syn), "Synonyms", "happy")));
        assert_eq!(lead("see also joy"), Some((Mark::Group(Kind::See), "see also", "joy")));
        assert_eq!(mark("happy"), None);
    }

    #[test]
    fn definitions_that_are_a_word() {
        let of = |text: &'static str| formula(text).map(|(_, kind, at)| (kind, text[at..].trim_start_matches(|c: char| !c.is_alphanumeric())));
        assert_eq!(of("То же, что авиаматка (составлено"), Some((Kind::Syn, "авиаматка (составлено")));
        assert_eq!(of("Действие по глаг. бежать."), Some((Kind::Family, "бежать.")));
        assert_eq!(of("сов. (к покрываться)."), Some((Kind::Family, "покрываться).")));
        assert_eq!(of("part. passé de simuler"), Some((Kind::Family, "simuler")));
        assert_eq!(of("Соотносящийся по знач. с сущ.: дом, связанный с ним."), Some((Kind::Family, "дом, связанный с ним.")));
        assert_eq!(of("связанный, соотносящийся по значению с существительным дом; домашний"), Some((Kind::Family, "дом; домашний")));
        assert_eq!(of("То самое место"), None);
        assert_eq!(of("glad"), None);
    }

    #[test]
    fn parts_of_speech() {
        for (text, p) in [("adj.", Pos::Adjective), ("n [C]", Pos::Noun), ("v. t.", Pos::Verb), ("сущ.", Pos::Noun), ("transitive verb", Pos::Verb), ("fem, n, sg", Pos::Noun), ("noun (common) (futsuumeishi)", Pos::Noun)] {
            assert_eq!(pos(text), Some(p), "{text}");
        }
        assert_eq!(pos("happy"), None);
    }
}
