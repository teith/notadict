"""native.py <folder> <edition> <part> <files>: what the German, French, Russian or Spanish Wiktionary says of origins, for words of which the English one says
nothing. Writes native/<edition>.<part>.gz with lines as parents.py has them, and editors.else.<edition>.<part>.tsv like extract.py; origins.cpp takes a line
only if the word has no origin else. The first two are read out of parquet files (needs pyarrow), the others out of the StarDict files of reader-dict.com.

They write origins as sentences, nearly always the same ones: "Determinativkompositum aus den Substantiven Weste und Tasche sowie dem Fugenelement -n",
"Dérivé de roder, avec le suffixe -oir", "Происходит от гл. рисовать, далее от …", "De titular y el sufijo -ción". A sentence is taken only if nothing in it is
left over when words of grammar, affixes, and names of words are taken out. So the rest stays not known, and little is wrong."""
import gzip, html, re, struct, sys, unicodedata

from names import fold, lang, norm, without

folder, edition, part, files = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
names = lambda text: set(text.split())
loose = lambda t: "".join(c for c in unicodedata.normalize("NFKD", t.lower()) if c.isalpha()).replace("ß", "ss").replace("œ", "oe").replace("æ", "ae")
bare = lambda x: re.sub(r"[|~;\t\n\r]", " ", x)
DASH = "-–‑"

GERMAN = names(
    "determinativkompositum possessivkompositum kopulativkompositum rektionskompositum verdeutlichungskompositum determinativkomposition kompositum komposition zusammenbildung zusammenrückung zusammensetzung zusammengesetzt zusammengesetztes"
    " gebildet gebildetes bildung wortbildung neubildung ableitung ableitungen abgeleitet abgeleitetes derivation deriviert des der dem den die das dessen deren aus von vom zu zum zur mit sowie und als durch in im beziehungsweise bzw"
    " einer eines einem ein eine substantiv substantive substantiven substantivs substantives nomen nomens verb verbs verben verbes adjektiv adjektive adjektivs adjektives adjektiven adverb adverbs adverbien numerale numerales numeralen numeral"
    " zahlwort zahlworts zahlwortes pronomen pronomens präposition partikel konjunktion interjektion eigenname eigennamen eigennamens toponym toponyms toponymen hydronym ortsname ortsnamen familiennamen nachnamen vorname vornamen name namen namens"
    " stamm stamms stammes stämmen wortstamm wortstamms wortstammes verbstamm verbstamms präsensstamm infinitiv infinitivs partizip partizips perfekt präsens ii i perfekts konversion substantivierung substantivierte substantivierter substantiviertes"
    " substantiviert substantivisch nominalisierung adjektivierung adjektivisch adverbialisierung deadjektivische denominale deverbale verbalsubstantiv verbalabstraktum femininum femininums feminine femininen maskulinum maskulinums maskulinen maskuline"
    " männlichen weiblichen männliche weibliche grundform form formen derivatem derivateme derivatems derivatemen derivativ suffix suffixes suffixen suffixe präfix präfixes präfixen präfixoid präfixoids suffixoid suffixoids halbpräfix halbsuffix"
    " ableitungsmorphem ableitungsmorphems ableitungsmorphemen ableitungssuffix gebundenen gebundene gebundenes gebundenem lexem lexems lexeme lexemen formativ formativs formativen neoklassischen wort wortes worts wörter wörtern wortbildungselement"
    " begriff begriffs begriffen bestandteilen verbzusatz implizite explizite implizit explizit rückbildung kurzwort kurzform abkürzung kürzung verkürzung verkleinerungsform verkleinerung diminutiv diminutivs diminutivum diminution diminuierung movierung motion"
    " moviert nomenagentis agentis nomen strukturell etymologisch formal wortbildungsmäßig seit jahrhundert jahrhunderts jahrhunderten bezeugt belegt gebräuchlich das ist wort dazu hier es handelt sich um einem einen desselben gleichen gleichnamigen wortverbindung wortfügung fügung phrase"
    " zweiten ersten sprachlich zusammengerückt univerbierung kontamination kofferwort wortkreuzung wortverbindung wortgruppe syntagmas syntagma plural plurals singular singulars genitiv genitivs dativ komparativ komparativs superlativ superlativs"
    " positiv imperativ imperativs reduplikation lautmalerei flexion umlautung umlaut ablaut nullableitung dabei wurde wird beim bei deutschen deutsche adverbialen adverbiales adverbiale direkte ableitend genusableitung gebildete an"
)
# What stands before a link between two parts, which is no affix.
LINKS = names("fugenelement fugenelements fugenelemente fugenelementen fugenlaut fugenlauts fugen gleitlaut gleitlauts gleitlauten gleitkonsonant gleitvokal flexionsendung flexionsendungen flexionssuffix endung endungen infinitivendung verbendung verbalendung subtraktionsfuge"
              " genitivendung pluralendung flexem flexems flexiv flexivs flexionsmorphem interfix fuge")
CATEGORY = re.compile(r"(?i)^(?:substantiv|verb|adjektiv|adverb|numeral|zahlwort|pronomen|präposition|partikel|konjunktion|interjektion|toponym|hydronym|eigenname|ortsname|familienname|nachname|vorname|name|partizip|infinitiv|form|wort|stamm|lexem)\w{0,3}$|^II$|^Perfekt$|^Präsens$")

FRENCH = names(
    "mot mots nom noms verbe verbes adjectif adjectifs adverbe adverbes substantif substantifs locution terme termes toponyme prénom patronyme gentilé propre commun formé formée forme formes formation composé composée composés composition dérivé dérivée dérivés"
    " dérivation dénominal dénominatif déverbal déverbatif déadjectival diminutif augmentatif féminin féminine masculin singulier pluriel participe passé passée présent infinitif gérondif radical thème base racine adjectivé adjectivée substantivé substantivée"
    " substantivation nominalisation adjectivation adverbialisation variante apocope aphérèse syncope abréviation acronyme contraction agglutination univerbation réduplication redoublement antonomase féminisation masculinisation altération verlan"
    " suffixe suffixes préfixe préfixes suffixé préfixé suffixation préfixation confixe confixes élément éléments formant formants désinence désinences adverbial adjectival nominal verbal diminutive adverbiale adjectivale péjoratif collectif augmentative"
    " genre de du des d l la le les et avec en à au aux par sur un une son sa ses ce cet cette qui que est même sens substitution conversion ellipse absolu siècle ajout adjonction via voir mot-valise constitué constituée issu issue tiré tirée"
    " voir latin savant deux plus puis ou aussi pris comme employé emploi usage antéposé postposé directement régulièrement grammatical grammaticale relatif auteur nouveau simple moderne français italien espagnol"
)
# Languages by their French names, in the order in which they are tried.
TONGUES = {
    "indo-européen commun": "ine-pro", "proto-indo-européen": "ine-pro", "proto-germanique": "gem-pro", "germanique commun": "gem-pro", "proto-slave": "sla-pro", "slave commun": "sla-pro", "proto-celtique": "cel-pro", "celtique commun": "cel-pro",
    "ancien français": "fro", "moyen français": "frm", "ancien occitan": "pro", "ancien provençal": "pro", "vieil occitan": "pro", "ancien haut allemand": "goh", "ancien haut-allemand": "goh", "vieux haut allemand": "goh", "vieux haut-allemand": "goh", "vieux-haut-allemand": "goh",
    "moyen haut allemand": "gmh", "moyen haut-allemand": "gmh", "moyen bas allemand": "gml", "moyen bas-allemand": "gml", "moyen néerlandais": "dum", "ancien bas francique": "frk", "vieux-francique": "frk", "vieux francique": "frk", "francique": "frk",
    "vieil anglais": "ang", "ancien anglais": "ang", "moyen anglais": "enm", "vieux norrois": "non", "ancien nordique": "non", "vieux slave": "cu", "vieux russe": "orv", "vieux breton": "obt", "moyen breton": "xbm", "vieil irlandais": "sga", "vieux suédois": "gmq-osw", "vieux tchèque": "zlw-ocs", "vieux polonais": "zlw-opl",
    "grec ancien": "grc", "grec moderne": "el", "grec": "el", "bas latin": "la", "bas-latin": "la", "latin classique": "la", "latin populaire": "la", "latin vulgaire": "la", "latin médiéval": "la", "latin tardif": "la", "latin scientifique": "la", "latin ecclésiastique": "la", "latin chrétien": "la", "latin impérial": "la", "latin savant": "la",
    "latin moderne": "la", "néolatin": "la", "néo-latin": "la", "latin": "la", "italien": "it", "anglais américain": "en", "anglais": "en", "espagnol": "es", "portugais": "pt", "allemand": "de", "français": "fr", "arabe": "ar", "occitan": "oc", "néerlandais": "nl", "russe": "ru", "catalan": "ca", "breton": "br", "japonais": "ja",
    "turc ottoman": "ota", "turc": "tr", "persan": "fa", "hébreu ancien": "he", "hébreu": "he", "provençal": "oc", "gaulois": "cel-gau", "sanskrit": "sa", "sanscrit": "sa", "polonais": "pl", "tchèque": "cs", "ukrainien": "uk", "danois": "da", "suédois": "sv", "norvégien": "nb", "islandais": "is", "finnois": "fi", "hongrois": "hu", "roumain": "ro",
    "basque": "eu", "galicien": "gl", "gallois": "cy", "irlandais": "ga", "hindi": "hi", "malais": "ms", "chinois": "zh", "coréen": "ko", "vietnamien": "vi", "vénitien": "vec", "sicilien": "scn", "napolitain": "nap", "francoprovençal": "frp", "wallon": "wa", "picard": "pcd", "espéranto": "eo", "serbe": "sh", "croate": "sh", "bulgare": "bg", "slovène": "sl", "slovaque": "sk",
}
SECTIONS = {
    "Français": "fr", "Italien": "it", "Anglais": "en", "Espagnol": "es", "Portugais": "pt", "Latin": "la", "Occitan": "oc", "Russe": "ru", "Polonais": "pl", "Tchèque": "cs", "Allemand": "de", "Espéranto": "eo", "Catalan": "ca", "Ancien français": "fro", "Breton": "br", "Néerlandais": "nl", "Ukrainien": "uk", "Moyen français": "frm",
    "Gallois": "cy", "Ancien occitan": "pro", "Basque": "eu", "Suédois": "sv", "Roumain": "ro", "Danois": "da", "Slovène": "sl", "Grec ancien": "grc", "Norvégien": "nb", "Galicien": "gl", "Bulgare": "bg", "Finnois": "fi", "Turc": "tr", "Grec": "el", "Indonésien": "id", "Slovaque": "sk", "Afrikaans": "af", "Vieil anglais": "ang", "Hongrois": "hu",
    "Estonien": "et", "Azéri": "az", "Norvégien (nynorsk)": "nn", "Norvégien (bokmål)": "nb", "Islandais": "is", "Croate": "sh", "Serbe": "sh", "Malais": "ms", "Asturien": "ast", "Wallon": "wa", "Letton": "lv", "Lituanien": "lt", "Albanais": "sq", "Macédonien": "mk", "Biélorusse": "be",
}
KINDS = {"Nom commun": "noun", "Verbe": "verb", "Adjectif": "adj", "Adverbe": "adv", "Nom propre": "name", "Prénom": "name", "Nom de famille": "name", "Interjection": "intj", "Préposition": "prep", "Conjonction": "conj", "Pronom": "pron", "Adjectif numéral": "num", "Suffixe": "suffix", "Préfixe": "prefix"}
TONGUE = re.compile(r"(?:^|[\s'])(" + "|".join(sorted(map(re.escape, TONGUES), key=len, reverse=True)) + r"),?\s+(?:to (?=\w))?([^\s,.;:()«»]+)")
# Such a word behind the name of a language is none of that language.
NO_WORD = names("et ou de par du qui lui via ancien ancienne moderne marocain algérien tunisien égyptien byzantin andalou dialectal classique tardif même des mot nom verbe to avec commun régional populaire") | {x for t in TONGUES for x in t.split()}
# Words behind which another word is named, whatever it looks like.
AFTER_FR = re.compile(r"(?i)(?:^|\s)(?:dérivé|dénominal|déverbal|déverbatif|diminutif|composé|formé|participe passé|participe présent|féminin|verbe|nom|adjectif|adverbe|substantif|mot)(?: (?:du|de la|de|des|d'))*(?: (?:verbe|nom|adjectif|adverbe|substantif|mot|participe passé))?(?: (?:du|de|d'))? $|\bet (?:de |d' |du )?$|^(?:De|Du|D') $")
LETTERS_FR = names("l d n s m t j c qu")
STOP_FR = re.compile(r"(?i)\b(?:apparenté|à comparer|à rapprocher|comparer|voir aussi|cf\.?|calque|traduction|d’après le modèle|sur le modèle|modelé|influence|croisement|probablement|peut-être|incertaine?|inconnue?|obscure?|origine|onomatopée|ou bien|soit)\b")
STOP_DE = re.compile(r"(?i)\b(?:siehe|vergleiche|vgl|verwandt|lehnübersetzung|übersetzung|nach dem vorbild|nach|beeinflusst|einfluss|angelehnt|anlehnung|analog|analogie|vermutlich|wahrscheinlich|vielleicht|möglicherweise|unklar|ungeklärt|unbekannt|ungewiss|umstritten|oder|eventuell|scheinbar|volksetymologi\w+|nicht)\b")
FOREIGN = re.compile(r"([^\s,.;:()]+)(?: [fmn])?,? ?→([a-z]{2,3}(?:-[a-z]+)?)\b")


def alike(a, h):
    """Whether a word is in another one, but for its end."""
    g = loose(a)
    return len(g) > 1 and (g[: max(2 if len(g) < 4 else 3, len(g) - 2)] in h)


def changed(a, w):
    """Whether two words may be one with other vowels: most consonants of the one are in the other, in their order."""
    bones = lambda t: re.sub(r"[aeiouy]", "", loose(t))
    a, w = bones(re.sub(r"e?n$", "", a)), bones(w)
    best = [0] * (len(w) + 1)
    for c in a:
        last, best = best, [0]
        for j, d in enumerate(w):
            best.append(last[j] + 1 if c == d else max(last[j + 1], best[j]))
    return len(a) > 1 and best[-1] * 3 >= len(a) * 2


def affix(a):
    return len(a) > 1 and (a[0] in DASH) != (a[-1] in DASH)


def sentence(text, cut):
    """The first sentence, without glosses and brackets."""
    text = text.replace("\xa0", " ").replace("’", "'")
    text = re.sub(r"[„“\"»‚‘][^„“”\"«»‚‘]*[“”\"«’‘]|«[^»]*»|‚[^‘]*‘", " ", text)
    for _ in range(3):
        text = re.sub(r"\([^()]*\)|\[[^\[\]]*\]", " ", text)
    return re.split(cut, re.sub(r"\s+([,.;])", r"\1", re.sub(r"\s+", " ", text)).strip())[0].strip(" .")


def of_german(w, text):
    """The parents in the first sentence that says more than how old the word is. None if not all of it is understood."""
    if re.search(r"(?:^|\s)\[\d", text[3:]):
        return None  # several senses with an origin each
    text = re.sub(r"\^\(→ ([a-z-]+)\)", r"→\1 ", text)
    text = re.sub(r"^\W*(?:strukturell|etymologisch|formal|synchron)\s*:\s*", "", re.sub(r"^\[[\d, –a-z-]+\]\s*", "", text.strip()))
    text = re.sub(r"(?i)^(?:das wort ist |das substantiv ist |der begriff ist )?(?:seit|im|in der \w+ hälfte|ende|anfang|mitte|seit dem) [^.;,]*?\d+\. jahrhunderts?(?: \w+)? ?(?:belegt|bezeugt|gebräuchlich|nachweisbar)?[.;,:] ?(?:es handelt sich um )?", "", text)
    # "Zusammenbildung der Wortverbindung „(die) Straße kehren“ mit dem Derivatem -er"
    text = re.sub(r"(Wortverbindung|Wortgruppe|Wortfügung|Fügung|Phrase|Syntagma|Syntagmas|Zusammenbildung(?: aus| von)?)(?: von| aus)? [„“\"]([^„“”\"]*)[“”\"]", lambda m: m[1] + " " + re.sub(r"[(),.]", "", m[2]), text)
    s = sentence(text, r"(?<=[^\s.\d]{3})\.(?:\s|$)|;")
    if not s or STOP_DE.search(s):
        return None
    if m := FOREIGN.search(s):
        before = [x.strip(",.:'") for x in s[: m.start()].split()]
        if any(x.lower() not in GERMAN and not re.fullmatch(r"(?i)\w*(?:isch|ischen|ische|ischem|sprachig\w*)|gleichbedeutend\w*|entlehn\w+|lehnwort|erbwort|übernommen\w*|übernahme|fremdwort|\d+|über", x) for x in before if x):
            return None
        kind = "i" if m[2] in ("gmh", "goh", "gem", "gmw") else "c"
        return [(kind, m[2], m[1])] if len(loose(m[1])) > 1 and "→" not in m[1] else None
    h, out, link = loose(w), [], False
    # The parts of a compound are seen in it, but "Bruch" is made of "brechen".
    together = re.search(r"(?i)kompos|zusammen", s)
    words = [x for x in (y.strip(",.:'") for y in s.split()) if x]
    for i, x in enumerate(words):
        low = x.lower()
        # "aus den Substantiven Mode und Name"
        named = i and x[0].isupper() and alike(x, h) and low not in ("ii", "i", "perfekt", "präsens", "des", "der") and (CATEGORY.match(words[i - 1]) or words[i - 1].lower() in ("und", "den", "dem", "zu", "von", "aus", "sowie", "vom", "zum"))
        if affix(x):
            if not link:
                out.append(("x", "de", x))
            continue
        if low in LINKS:
            link = True
            continue
        if low in GERMAN and not named:
            if low not in ("und", "oder"):
                link = False
            # "der Partikel zu als Verbzusatz", "der Partikel an"
            if not (words[i - 1].lower() == "partikel" and i):
                continue
        if i and words[i - 1].lower() == "partikel" and "verbzusatz" in s.lower():
            out.append(("x", "de", low + "-"))
        elif alike(x, h) or i and not together and CATEGORY.match(words[i - 1]) and changed(x, w):
            out.append(("a", "de", x))
        else:
            return None
        link = False
    if together and sum(len(loose(p[2])) for p in out) < 0.6 * len(h):
        return None
    return out if any(p[0] != "x" for p in out) else None


def of_french(l, w, text):
    lines = [x.strip() for x in text.split("\n") if x.strip()]
    if len(lines) > 1 and any(re.match(r"(?i)^(?:\d+\s*[.:)]|\((?:nom|verbe|adj|adv|sens|prép|conj|pron|interj)|(?:nom|verbe|adjectif|adverbe|sens)(?: commun)? ?\d*\s*:)", x) for x in lines):
        return None
    s = sentence(re.sub(r"^(?:\([^()]*\)\s*)+", "", lines[0]), r"(?<=[^\s.]{3})\.(?:\s|$)|;|:")
    s = re.sub(r"(?i)\b([ldnsmtjc]|qu)'(?=\w)", r"\1' ", s)
    if not s or STOP_FR.search(s):
        return None
    h, out, together = loose(w), [], re.search(r"(?i)compos", s)
    m = TONGUE.search(s)
    if m and TONGUES[m[1]] != l:
        before = [x for x in re.split(r"[\s,’']+", s[: m.start(1)].strip()) if x]
        if any(x.lower() not in FRENCH and x.lower() not in ("emprunt", "emprunté", "emprunté", "emprunter", "transcription", "utilisation", "francisation", "adaptation", "probable", "ancien") for x in before):
            return None
        word = m[2].strip("’'*")
        if len(loose(word)) < 2 or word.lower() in FRENCH or word in NO_WORD or affix(word):
            return None
        rest = s[m.end() :]
        out.append(("i" if (l, TONGUES[m[1]]) in (("fr", "fro"), ("fr", "frm"), ("frm", "fro"), ("oc", "pro"), ("en", "enm"), ("en", "ang"), ("br", "xbm"), ("de", "gmh"), ("de", "goh"), ("nl", "dum"), ("ru", "orv")) else "c", TONGUES[m[1]], word))
        for a in re.findall(r"(?:^|\s)(-[^\s,.;:()]+|[^\s,.;:()]+-)(?=[\s,.]|$)", re.split(r",(?! avec)| issu| dérivé| du | de l", rest)[0]):
            out.append(("x", l, a))
        # "du latin manu et factura": a second part that nobody has looked at.
        if re.match(r"\s*(?:et|\+)\s", rest) and len(out) == 1:
            return None
        return out
    for m in re.finditer(r"[^\s,.;:()]+", s):
        x = m[0]
        low = x.lower().rstrip("'")
        if low in LETTERS_FR:
            continue
        if affix(x):
            out.append(("x", l, x))
        elif low in FRENCH and not (len(low) > 3 and low not in ("avec", "voir") and (h.startswith(loose(x)[:-1]) or h.endswith(loose(x)))):
            continue
        elif (alike(x, h) or loose(x)[:1] == h[:1] and not together and AFTER_FR.search(s[: m.start()])) and len(loose(x)) > 1 and not (l != "fr" and low in NO_WORD):
            out.append(("a", l, x))
        else:
            return None
    return out if any(p[0] != "x" for p in out) else None


RUSSIAN = names(
    "происходит произошло происходят от из с со и а также образовано образован образована образовались образование образованное образованный суффиксное префиксальное префиксально-суффиксальное суффиксально-префиксальное бессуффиксное приставочное нулевое производное производная"
    " сложение сложения сложением слияние слияния слиянием соединение соединения сращение сращения сложносоставное сложное составное путём помощью помощи добавлением добавления присоединением присоединения прибавлением посредством использованием использования к ко на в во по"
    " суффикса суффиксов суффикс суффиксом приставки приставка приставкой приставок префикса префиксов префикс префиксом постфикса постфикс частицы частица частицей окончания интерфикса корня корней корень корни основы основ основа основе формы форма слова слово слов слову словосочетания сочетания"
    " глагола глагол глаголу глаголов существительного существительное существительному существительных прилагательного прилагательное прилагательному прилагательных наречия наречие наречию числительного числительное местоимения местоимение причастия причастие причастию деепричастия деепричастие междометия междометие"
    " предлога предлог союза союз собственного собственное собств имени имя имён имен мужского женского личного крестильного фамилии отчества прозвища уменьшительного уменьшительное ласкательного уменьшительно-ласкательное уменьшительно-ласкательного уменьшительной"
    " субстантивация субстантивированного субстантивированное субстантивированная субстантивированный субстантивир субстантив страдательного действительного настоящего прошедшего времени совершенного несовершенного вида возвратной общего нарицательного притяжательного относительного"
    " русского русск рус того же этого сокращение сокращения сокр усечение усечения усечением мн ч ед ж м ср род рода уменьш ласк разг прост устар страд действ наст прош вр сов несов притяж относ превосх сравн степени степень звательный"
)
# What stands before a word in this edition, cut short.
SHORT_RU = re.compile(r"(?<![\w-])(?:глаг|гл|сущ|прил|прилаг|нареч|числ|мест|местоим|прич|деепр|дееприч|межд|междом|собств|предл|част|приставк|суфф?|преф)\.")
CATEGORY_RU = re.compile(r"(?i)^(?:глагол|существительн|прилагательн|наречи|числительн|местоимени|причасти|деепричасти|междомети|имён|имени|слов)\w*$")
TONGUES_RU = {
    "праслав.": "sla-pro", "общеслав.": "sla-pro", "прагерм.": "gem-pro", "др.-русск.": "orv", "др.-рус.": "orv", "древнерусск.": "orv", "ст.-слав.": "cu", "церк.-слав.": "cu", "старослав.": "cu", "др.-греч.": "grc", "греч.": "grc", "нов.-греч.": "el", "новогреч.": "el",
    "ср.-лат.": "la", "средневек. лат.": "la", "средневек.-лат.": "la", "поздн. лат.": "la", "поздн.-лат.": "la", "позднелат.": "la", "нов.-лат.": "la", "новолат.": "la", "вульг. лат.": "la", "вульг.-лат.": "la", "нар.-лат.": "la", "научн. лат.": "la", "лат.": "la",
    "ст.-франц.": "fro", "ср.-франц.": "frm", "франц.": "fr", "фр.": "fr", "ср.-англ.": "enm", "др.-англ.": "ang", "англ.": "en", "др.-в.-нем.": "goh", "ср.-в.-нем.": "gmh", "ср.-нж.-нем.": "gml", "ср.-н.-нем.": "gml", "нж.-нем.": "nds", "нем.": "de", "итал.": "it", "исп.": "es", "порт.": "pt", "польск.": "pl", "ст.-польск.": "zlw-opl",
    "ср.-нидерл.": "dum", "нидерл.": "nl", "голл.": "nl", "голландск.": "nl", "укр.": "uk", "белор.": "be", "бел.": "be", "болг.": "bg", "чешск.": "cs", "словацк.": "sk", "сербохорв.": "sh", "сербск.": "sh", "хорватск.": "sh", "словенск.": "sl", "макед.": "mk", "др.-сканд.": "non", "др.-исл.": "non", "шведск.": "sv", "швед.": "sv", "датск.": "da",
    "норв.": "nb", "норвежск.": "nb", "исл.": "is", "финск.": "fi", "эст.": "et", "эстонск.": "et", "венг.": "hu", "румынск.": "ro", "рум.": "ro", "тур.": "tr", "турецк.": "tr", "османск.": "ota", "тат.": "tt", "татарск.": "tt", "казахск.": "kk", "казах.": "kk", "узб.": "uz", "узбекск.": "uz", "азерб.": "az", "перс.": "fa", "персидск.": "fa", "араб.": "ar",
    "арабск.": "ar", "ивр.": "he", "иврит": "he", "др.-еврейск.": "hbo", "др.-евр.": "hbo", "идиш": "yi", "груз.": "ka", "арм.": "hy", "армянск.": "hy", "лит.": "lt", "латышск.": "lv", "санскр.": "sa", "санскритск.": "sa", "хинди": "hi", "кит.": "zh", "китайск.": "zh", "яп.": "ja", "японск.": "ja", "корейск.": "ko", "каталанск.": "ca", "окситанск.": "oc",
}
TONGUE_RU = re.compile(r"(?<![\w.-])(" + "|".join(sorted(map(re.escape, TONGUES_RU), key=len, reverse=True)) + r")(?![\w-])")
STOP_RU = re.compile(
    r"(?i)(?<!\w)(?:неясн\w*|неизвестн\w*|возможно|вероятно|видимо|предположительно|по-видимому|очевидно|спорн\w*|сравн\w*|ср|связ\w*|родств\w*|влияни\w*|калька|кальк\w*|перевод\w*|звукоподр\w*|звукоподражат\w*|или|либо|неустановленн\w*|контаминаци\w*|скрещени\w*|этимологи\w*|аналоги\w*"
    r"|образцу|переосмысл\w*|назван\w*|не|вместо|аббревиатур\w*|относ\w* к|по версии|мнени\w*|считается|гипотез\w*|якобы|искаж\w*)(?!\w)"
)
CUT_RU = re.compile(r"[;:]|\?|(?<=[^\s.]{3})\.(?:\s|$)|,?\s+(?:далее|затем|от котор\w+|от него|от неё|буквально|дословно|букв\.|откуда|восходящ\w*|восход\w*|который|которая|которое|где|что|первоначальн\w*|ср\.)(?!\w)|,\s+(?:от|из|в свою|с тем|со знач|т\.)\s")
VOWELS = "aeiouyаеиоуыэюяіїєьъ"
CLASSES = str.maketrans("чцтщжздшс", "ккккгггхх")


def kept(a, w, ends):
    """Like changed(), for words of Russian and Spanish, where consonants change too: most of those of the one are in the other."""
    bones = lambda t: re.sub("[" + VOWELS + "]", "", loose(t)).translate(CLASSES)
    a, w = bones(re.sub(ends, "", a)), bones(w)
    best = [0] * (len(w) + 1)
    for c in a:
        last, best = best, [0]
        for j, d in enumerate(w):
            best.append(last[j] + 1 if c == d else max(last[j + 1], best[j]))
    return len(a) > 0 and best[-1] * 3 >= len(a) * 2


ENDS_RU, ENDS_ES = r"(?:ться|тись|ть|ти|чь|ый|ий|ой|ая|ое|ые|ие|а|я|о|е|ы|и|ь|й)$", r"(?:arse|erse|irse|ar|er|ir|ír|os|as|es|o|a|e)$"


def of_russian(w, text):
    if re.search(r"(?:^|\s)[12][).]\s", text) or "**" in text:
        return None
    t = without(re.sub(r"</?i>", "", text).replace("\xa0", " "), {0x301, 0x300})
    # "-родный (от род)": the word that a bound stem is of.
    t = re.sub(r"(?<!\S)-([а-яё]{4,}) \((?:от |из )?(?:(?:гл|сущ|прил|нареч)\. |глагола |существительного |прилагательного )?([а-яё]{3,})\)", lambda m: "⟦⟧ " + m[2], t)
    t = re.sub(r"«[^»]*»|“[^”]*”|\"[^\"]*\"|„[^“”]*[“”]|‘[^’]*’|'[^']*'", " ", t)
    for _ in range(3):
        t = re.sub(r"\([^()]*\)|\[[^\[\]]*\]", "", t)
    t = TONGUE_RU.sub(lambda m: f"⟦{TONGUES_RU[m[1]]}⟧ ", t)
    t = SHORT_RU.sub("⟦⟧ ", t)
    s = re.split(CUT_RU, re.sub(r"\s+([,.;])", r"\1", re.sub(r"\s+", " ", t)).strip())[0].strip(" .,")
    if not s or STOP_RU.search(s):
        return None
    h, out, of, marked, plus = loose(w), [], None, False, "+" in s or bool(re.search(r" и ", s))
    words = [x for x in re.split(r"[\s,]+", s.replace("+", " + ")) if x]
    for i, x in enumerate(words):
        if x.startswith("⟦"):
            of, marked = x[1:-1] or None, True
            continue
        low = x.lower().strip(".'’*")
        if x in ("+", "и", "—", "-", "–", "="):
            continue
        if of:
            x = x.strip(".'’*?")
            if len(loose(x)) < 2 or affix(x) or re.search(r"[а-яё]", x.lower()) and of not in ("sla-pro", "orv", "cu", "uk", "be", "bg", "mk", "sh", "tt", "kk"):
                return None
            out.append(("i" if of in ("sla-pro", "orv") else "c", of, x))
            # Further parts of a compound are of the same language, all else behind it is no part.
            if i + 1 < len(words) and words[i + 1] != "+":
                return None
            continue
        if affix(x):
            out.append(("x", "ru", x))
        elif low in RUSSIAN and not (len(low) > 3 and alike(low, h) and i and words[i - 1] in ("+", "⟦⟧")):
            marked = marked or bool(CATEGORY_RU.match(low))
            continue
        elif re.fullmatch(r"[А-Яа-яЁё-]+", x) and len(loose(x)) > 1 and (alike(x, h) or kept(x, w, ENDS_RU) and (marked or not plus)):
            out.append(("a", "ru", x))
        else:
            return None
        marked = False
    return out if any(p[0] != "x" for p in out) else None


SPANISH = names(
    "de del el la los las lo un una y e con por en a al su para prefijo prefijos sufijo sufijos interfijo infijo verbo sustantivo adjetivo adverbio pronombre preposición conjunción interjección participio gerundio infinitivo pasado presente irregular regular pasivo activo perfecto"
    " femenino femenina masculino plural singular diminutivo aumentativo despectivo superlativo deverbal denominal denominativo postverbal posverbal forma formas variante derivado derivada deriv der compuesto compuesta formado formada acortamiento apócope aféresis síncopa contracción abreviación abreviatura"
    " sustantivación sustantivado sustantivada adjetivación adjetivado flexivo flexiva átono reflexivo enclítico lexicalización palabra palabras voz vocablo término nombre propio apellido topónimo elemento elementos compositivo compositivos raíz tema regresiva derivación género combinación unión fusión yuxtaposición"
    " español castellano verbal nominal adverbial adjetival primera segunda tercera persona imperativo antiguo antigua desusado vía adición composición parasíntesis parasintético prefijación sufijación más ver véase conversión conjugación desinencia terminación gentilicio personal común"
)
TONGUES_ES = {
    "latín clásico": "la", "latín tardío": "la", "latín vulgar": "la", "latín medieval": "la", "latín científico": "la", "latín moderno": "la", "latín eclesiástico": "la", "latín cristiano": "la", "latín contemporáneo": "la", "latín renacentista": "la", "latín humanístico": "la", "latín medio": "la", "latín posclásico": "la", "latín popular": "la", "latín hispánico": "la", "bajo latín": "la", "neolatín": "la", "nuevo latín": "la", "latín": "la", "griego antiguo": "grc", "griego clásico": "grc", "griego bizantino": "grc", "griego helenístico": "grc", "griego medieval": "grc", "griego koiné": "grc",
    "griego moderno": "el", "griego": "grc", "francés antiguo": "fro", "francés medio": "frm", "francés": "fr", "inglés antiguo": "ang", "inglés medio": "enm", "inglés estadounidense": "en", "inglés": "en", "italiano": "it", "portugués": "pt", "gallego": "gl", "catalán": "ca", "occitano antiguo": "pro", "provenzal antiguo": "pro", "occitano": "oc", "provenzal": "oc",
    "árabe hispánico": "xaa", "árabe clásico": "ar", "árabe": "ar", "alemán": "de", "neerlandés": "nl", "castellano antiguo": "osp", "español antiguo": "osp", "náhuatl clásico": "nci", "náhuatl": "nci", "quechua": "qu", "japonés": "ja", "vasco": "eu", "euskera": "eu", "euskara": "eu", "hebreo": "he", "persa": "fa", "turco": "tr", "ruso": "ru", "sánscrito": "sa",
    "gótico": "got", "protogermánico": "gem-pro", "fráncico": "frk", "franco": "frk", "guaraní": "gn", "taíno": "tnq", "mapuche": "arn", "bretón": "br", "galo": "cel-gau", "nórdico antiguo": "non", "islandés": "is", "sueco": "sv", "danés": "da", "noruego": "nb", "polaco": "pl", "checo": "cs", "chino": "zh", "coreano": "ko", "romaní": "rom",
}
TONGUE_ES = re.compile(r"(?i)(?<!\w)(" + "|".join(sorted(map(re.escape, TONGUES_ES), key=len, reverse=True)) + r")(?!\w),?")
STOP_ES = re.compile(
    r"(?i)(?<!\w)(?:origen|inciert\w*|desconocid\w*|quizás?|probable\w*|posible\w*|tal vez|acaso|discutid\w*|onomatop\w*|calco|influ\w*|cruce|compár\w*|comparar|cf|cognado|relacionad\w*|emparentad\w*|o|u|traducción|imitación|alteración|no|sigla|siglas|acrónimo|según|marca|alusión|creado|creada|confusión|metátesis|etimología|semejanza|analogía)(?!\w)"
)
CUT_ES = re.compile(r"[;:?]|(?<=[^\s.]{3})\.(?:\s|$)|,?\s+(?:y\s+(?:este|esta|estos|estas)|a\s+su\s+vez|que|cuyo|cuya|por\s+ser|por\s+su|por\s+la|por\s+el|porque|debido|a\s+través)(?!\w)|,\s+(?:de|del|participio|derivado|genitivo|acusativo|plural|forma|diminutivo|compuesto|femenino|infinitivo|frecuentativo|ver|véase|y\s+este|variante|en|literalmente|pronunciado|abreviatura|es\s+decir)\s")


NO_ES = names("antiguo antigua medio medieval contemporáneo moderno clásico tardío popular vulgar dialectal coloquial regional jurídico litúrgico científico botánico médico común americano rioplatense mexicano andaluz")


def of_spanish(w, text):
    if re.search(r"(?:^|\s)[12][).]\s", text):
        return None
    t = text.replace("\xa0", " ").replace("\u200e", "")
    t = re.sub(r"</i>\s*[\d¹²³⁴]+(?!\w)", "</i>", t)
    t = re.sub(r"\('[^()]*'\)|'[^'<>]*'|\"[^\"<>]*\"|«[^»]*»|“[^”]*”|‘[^’]*’", " ", t)
    for _ in range(3):
        t = re.sub(r"\([^()]*\)|\[[^\[\]]*\]", " ", t)
    # Words of other languages and of this one stand in italics, and may have a comma in them.
    t = re.sub(r"<i>([^<>]*)</i>", lambda m: " " + " ".join("⟨" + x + "⟩" for x in re.split(r"[\s,]+", m[1].strip(" .,"))) + " ", t)
    t = TONGUE_ES.sub(lambda m: f"⟦{TONGUES_ES[m[1].lower()]}⟧ ", re.sub(r"</?i>", " ", t))
    s = re.split(CUT_ES, re.sub(r"\s+([,.;])", r"\1", re.sub(r"\s+", " ", t)).strip())[0].strip(" .,")
    if not s or STOP_ES.search(s):
        return None
    h, out, of = loose(w), [], None
    words = [x for x in re.split(r"[\s,+]+", s) if x]
    together = re.search(r"(?i)compuest|uni[oó]n|fusi[oó]n|yuxtap", s)
    for i, x in enumerate(words):
        if x.startswith("⟦"):
            of = x[1:-1]
            continue
        named = x.startswith("⟨")
        x = x.strip("⟨⟩.'*?†")
        low = x.lower()
        if low in SPANISH and (not named or len(low) < 4) or low in ("tu", "mi"):
            continue
        if of:
            # "del catalán antiguo", "del latín de los botánicos"
            if len(loose(x)) < 2 or not named and low in NO_ES:
                return None
            if affix(x):
                # "animal, -ālis" and "manu-factura"
                continue
            if any(p[0] != "x" for p in out) and words[i - 1].lower() not in ("y", "e"):
                continue
            out.append(("c", of, x))
            continue
        if affix(x):
            out.append(("x", "es", x))
        elif re.fullmatch(r"[^\W\d_]+(?:-[^\W\d_]+)*", x) and len(loose(x)) > 1 and (alike(x, h) or kept(x, w, ENDS_ES) and not together):
            out.append(("a", "es", x))
        else:
            return None
    return out if any(p[0] != "x" for p in out) else None


KINDS_ES = {"Sustantivo": "noun", "Verbo": "verb", "Adjetivo": "adj", "Adverbio": "adv"}


def articles(base):
    """Words and articles of a StarDict dictionary."""
    index, data = open(base + ".idx", "rb").read(), gzip.open(base + ".dict.dz", "rb").read()
    i = 0
    while i < len(index):
        end = index.index(b"\0", i)
        at, size = struct.unpack(">II", index[end + 1 : end + 9])
        yield index[i:end].decode("utf-8"), data[at : at + size].decode("utf-8", "replace")
        i = end + 9


def paragraphs(article):
    """Those paragraphs of an article of reader.dict that stand outside of its lists of meanings: first what kind of word it is, then where it comes from."""
    depth, at, parts = 0, 0, []
    for m in re.finditer(r"<(/?)[ou]l\b[^>]*>", article):
        if not m[1]:
            if not depth:
                parts.append(article[at : m.start()])
            depth += 1
        else:
            depth -= 1
            at = m.end()
    parts.append(article[at:] if not depth else "")
    return [re.sub(r"\s+", " ", html.unescape(re.sub(r"<(?!/?[ib]>)[^>]+>", "", p))).strip() for part in parts for p in re.findall(r"<p>(.*?)</p>", part, re.S)]


def rows():
    """Language, word, kinds, the texts of its origin, and words that editors name under it."""
    if edition in ("ru", "es"):
        for path in files:
            for w, article in articles(re.sub(r"\.(?:ifo|idx|dict\.dz)$", "", path)):
                all_ = [p for p in paragraphs(article) if p]
                heads, texts = [p for p in all_ if p.startswith("<b>")], [p for p in all_ if not p.startswith("<b>")]
                if not texts:
                    continue
                if edition == "ru":
                    kinds = ["noun" if any(re.search(r"<i>(?:м|ж|ср|мн)\.", h) for h in heads) else ""]
                    # A homograph of which nothing is said.
                    texts += [""] * (sum("Значение" in h for h in heads) - len(texts))
                else:
                    kinds = list(dict.fromkeys(k for h in heads for name, k in KINDS_ES.items() if name in h)) or [""]
                yield edition, w, kinds, texts, []
        return
    import pyarrow.parquet as pq

    for path in files:
        if edition == "de":
            there = pq.ParquetFile(path)
            if "derived" in there.schema_arrow.names:
                # Another extract of the same edition, which has the lists of words that are derived from a word or related to it.
                for b in there.iter_batches(batch_size=5000, columns=["word", "pos", "derived", "related"]):
                    for w, pos, more, others in zip(*(b[k].to_pylist() for k in ("word", "pos", "derived", "related"))):
                        yield "de", w, pos or ["noun"], [], [*(more or []), *(others or [])]
                continue
            for b in there.iter_batches(batch_size=20000, columns=["word", "pos", "lang_code", "etymology_texts"]):
                for w, pos, l, texts in zip(*(b[k].to_pylist() for k in ("word", "pos", "lang_code", "etymology_texts"))):
                    if l == "de" and w and texts:
                        texts = [t for t in texts if t and t.strip(" :").lower() not in ("strukturell", "etymologisch")]
                        yield l, w, [pos], texts, []
        else:
            for b in pq.ParquetFile(path).iter_batches(batch_size=5000, columns=["title", "text"]):
                for w, page in zip(b["title"].to_pylist(), b["text"].to_pylist()):
                    marks = list(re.finditer(r"^## (.+)$", page, re.M))
                    for i, m in enumerate(marks):
                        if (l := SECTIONS.get(m[1].strip())) is None:
                            continue
                        body = page[m.end() : marks[i + 1].start() if i + 1 < len(marks) else len(page)]
                        heads = [re.sub(r"\s*\d+$", "", x.strip()) for x in re.findall(r"^### (.+)$", body, re.M)]
                        kinds = list(dict.fromkeys(KINDS[x] for x in heads if x in KINDS))
                        under = [y for x in re.findall(r"^\*\*(?:Dérivés|Apparentés étymologiques)[^*]*\*\*\n((?:\s*\*? ?.*\n)+?)(?=\n*(?:\*\*|#|$))", body + "\n", re.M) for y in re.findall(r"^\s*\* ([^\s,(:]+)", x, re.M)]
                        text = body.split("### Étymologie", 1)[1] if "### Étymologie" in body else ""
                        text = re.split(r"\n#|\n\*\*", text)[0].strip()
                        if kinds and (text or under):
                            yield l, w, kinds, [text] if text and "manquante ou incomplète" not in text[:120] else [], under


READERS = {"de": lambda l, w, t: of_german(w, t), "fr": of_french, "ru": lambda l, w, t: of_russian(w, t), "es": lambda l, w, t: of_spanish(w, t)}
out = gzip.open(f"{folder}/native/{edition}.{part}.gz", "wt", encoding="utf-8", compresslevel=2)
editors = open(f"{folder}/editors.else.{edition}.{part}.tsv", "w", encoding="utf-8")
n = k = 0
said = {}
for l, w, kinds, texts, under in rows():
    if " " in w:
        continue
    f = fold(l, w)
    if under and f and (others := sorted({x for x in (fold(l, y) for y in under) if x and x != f and " " not in x})):
        editors.write(f"{l}\t{f}\t{kinds[0]}\t\t{'|'.join(others)}\n")
    for text in texts[:1] if edition == "de" else texts:
        up = READERS[edition](l, w, text) or [] if f else []
        n, k = n + bool(f), k + bool(up)
        chain = "|".join("~".join((kind, lang(of), bare(norm(lang(of), t)), "", "", "")) for kind, of, t in dict.fromkeys(up) if norm(lang(of), t) != norm(l, w) or lang(of) != l)
        for pos in kinds if f else ():
            said.setdefault((l, norm(l, w), f), []).append((pos or "", chain))
for (l, w, f), entries in said.items():
    # An entry that is not understood beside one that is may be another word.
    if any(chain for _, chain in entries):
        for pos, chain in entries:
            out.write("\t".join((l, w, f, pos, chain, "", "", "0", "", "", "", "0")) + "\n")
out.close(), editors.close()
print(edition, part, n, "told,", k, "understood", file=sys.stderr)
