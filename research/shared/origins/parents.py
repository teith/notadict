"""parents.py <folder> <part> <parts>: who comes from whom, in all languages, out of told.*.gz into raw/<part>.gz.

A line has the language, the entry, the word as the webs have it, the part of speech, its parents, words that it is a form of ("p" before one of which it
is a participle, "v" before one that it is another spelling of, else "f"), the number of its etymology, 1 if no sense of it is in common use, names of its
etymologies and senses, words of its glosses, the word with its marks, and the number of its translations. A parent is its kind, language and entry,
then the name of the etymology, the words of the gloss and the word with its marks, as the template has them: many words of old languages are written
alike. Kinds: "i" inherited, "c" from there in another way, "a" a part of a compound, "x" an affix, "r" a root, "t" named only in the text.
raw/heirs.<part>.gz has what entries name as their descendants: language, entry, number of the etymology, and "language~entry|…"."""
import glob, gzip, re, sys, unicodedata

import orjson
from wordfreq import top_n_list

from names import ABOVE, fold, lang, norm

folder, part, parts = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
names = lambda text: set(text.split())
CHAIN = names(
    "inh inh+ inherited bor bor+ borrowed lbor learned_borrowing slbor obor ubor der der+ derived uder der-lite inh-lite bor-lite translit psm from lbor+ slbor+ ubor+ obor+ uder+ clipping clip deverbal denominal back-form"
    " back-formation bf ellipsis abbrev contraction rebracketing reduplication redup rdp deadjectival nominalization adj2noun denominative ar-verbal noun"
) | {"learned borrowing", "semi-learned borrowing", "unadapted borrowing", "orthographic borrowing", "undefined derivation", "ar-active participle", "ar-passive participle"}
# These have a word of the same language.
OWN = names("clipping clip deverbal denominal back-form back-formation bf ellipsis abbrev contraction rebracketing reduplication redup rdp deadjectival nominalization adj2noun denominative")
BARE = names("ja-compound ja-com it-verb-obj es-verb-obj fr-verb-obj pt-verb-obj km-affix sa-root")
PARTS = BARE | names("af affix compound com com+ compound+ surf blend univerbation univ af+ infix inc-ext ko-etym-native") | {"surface analysis", "blend of"}
PREFIX, SUFFIX, BOTH = {"prefix", "pre"}, {"suffix", "suf"}, {"confix", "con"}
ROOTS = names("root word ar-root ar-rootbox he-root he-rootbox aii-root syc-root arc-root mt-root sem-root") | {"PIE root", "PIE word"}
CODE, BAD = re.compile(r"^[a-z][a-z-]{1,14}$"), re.compile(r"[\[\]{}<>:=+/&]|^'+$|\.\.")
# Endings that templates name like words.
ENDINGS = {
    "la": names("tus alis ālis aris āris tura tūra bilis osus ōsus anus ānus culus mentum ilis īlis ivus īvus icus tio tiō tor sor sio ulus ellus arius ārius torius tudo tūdō tas tās itas itās ia ium ius anus inus īnus eus idus ax scens men or ura ūra antia entia ans ens tilis"),
    "en": names("ly ness ment ful less ish ism ist able ible ing ed er or al ic ity tion y s ry ship hood dom ward wards wise en fy ize ise ate"),
    "grc": names("ικός ισμός ίζω ία εύω ίτης ής ός"),
}
ENGLISH = set(top_n_list("en", 12000)) | names("middle high low old proto vulgar medieval ancient")
KIND = re.compile(r"^:([a-z+]+)")
FROM = names("inh bor der lbor slbor uder ubor obor")
# Words that say nothing in a gloss.
COMMON = names(
    "the and for with from that this which who whose was are has have had not any all one two its his her their them they used especially something someone somebody form forms plural singular past present participle person third tense simple"
    " first second genitive dative accusative nominative alternative spelling letter word act state being made make making particular kind type such like other into upon over also more most very than etc often usually where when what"
)
# Languages that write all nouns with a capital.
HIGH = names("de lb gsw nds nds-nl nds-de ksh bar pdt swg wym pfl vmf sli cim frr stq gmw-cfr gmw-rfr")
# A word translated part by part is no relative.
CALQUE = re.compile(
    r"(?i)\b(calque|semantic loan|loan[- ]translation|loan[- ]rendering|partial calque|(?:direct |literal )?translation of|translating|rendering of|model+ed (?:on|after)|(?:formed|created|coined) (?:after|in analogy)|imitat\w+ of|imitating"
    r"|influenced by|influence (?:of|from)|by analogy|analogy (?:with|to|of)|after the model of|replac\w+|displac\w+)\b"
)
STOP = re.compile(r"(?i)\b(cognate|cognates|compare|doublet|akin|see also|displac|whence|more at|unrelated|not related|cf\.|influence)\b")
WORD = r"(?: (?:verb|noun|adjective|adverb))"
AFTER = re.compile(
    r"(?:\b[Ee]quivalent to|[Ss]urface analysis,?|[Aa]nalyzable as|\b[Ff]rom(?: the)?(?: (?:verb|noun|adjective|adverb|stem|root|base|infinitive|past participle|participle|feminine|root of|stem of|base of|verb stem|name|surname))*|\+"
    rf"|\broot of(?: the)?{WORD}?|\b(?:ablaut|related|belonging) to(?: the)?(?: (?:verb|noun|adjective|root of))?|[Dd]everbal(?: noun)?(?: from| of)?|[Vv]erbal noun of|[Dd]iminutive of|[Dd]erived from(?: the)?(?: (?:verb|noun|adjective))?"
    r"|[Ss]ubstantivi[sz]ed|(?:[Nn]ominal|[Ss]ubstantiv)i[sz]ation of(?: the)?(?: (?:verb|noun|adjective))?|[Ss]ubstantive(?: form)? of(?: German)?|(?:[Pp]ast |[Pp]resent |[Pp]assive |[Aa]ctive )?[Pp]articiple of"
    r"|(?:[Vv]ariant|[Vv]ariation|[Bb]yform|[Ss]hort(?:ened)?|[Aa]dverbial|[Vv]ariant|[Vv]erlan|[Aa]pocopic|[Ff]eminine|[Mm]asculine)(?: form)? of|(?:[Cc]lipping|[Cc]ontraction|[Dd]everbative|[Aa]ugmentative|[Aa]bbreviation) of|(?:^|⏎ )See)"
    r" ([^\s(),.;:“”\"⏎]+)"
)
# "Heim ("home") + Tier ("animal")": the parts of a word, and one more behind "from Meer".
PLUS = re.compile(r"(?:([^\s(),.;:“”\"⏎+]+)(?: [fmn](?: pl)?)?(?: \([^()]*\))?)? \+ ([^\s(),.;:“”\"⏎]+)")
BOTH_OF = re.compile(r"(?: [fmn])?(?: \([^()]*\))? and(?: the)? ([^\s(),.;:“”\"⏎]+)")
IN_TEXT = re.compile(r"[^\s(),;:“”\"⏎]+")
# Scripts whose affixes go without a hyphen.
PLAIN = re.compile(r"[\u0590-\u08ff\u0900-\u0dff\u0e00-\u0fff\u1000-\u109f\u1100-\u11ff\u1780-\u17ff\u3040-\u9fff\uac00-\ud7af]")
# Most words of Korean and Vietnamese are Chinese, and templates tell the signs.
HAN = re.compile("[\u3400-\u9fff\uf900-\ufaff]")
GLOSSED = re.compile("^\\^?([^()]*)\\(([\u3400-\u9fff\uf900-\ufaff]+)(?:/[^()]*)?\\)$")
SIGNS = names("ko-etym-sino ko-etym-Sino ko-sino ko-sino-reading vi-etym-sino vi-etym-Sino vi-sinoe")
SIGNED = {"ko", "vi"}


def entries(all_=False):
    for i, path in enumerate(sorted(glob.glob(f"{folder}/told.*.gz"))):
        if all_ or i % parts == part:
            for line in gzip.open(path, "rb"):
                if not all_ or any(b'"l":"%s"' % l.encode() in line[:20] for l in SIGNED):
                    yield orjson.loads(line)


signs, signed = {}, {}
for d in entries(True):
    of = {c for name, a in d.get("t", []) if name in SIGNS for v in a.values() for c in HAN.findall(v)}
    signed[d["l"]] = signed.get(d["l"], 0) + bool(of)
    for c in of:
        signs[d["l"], c] = signs.get((d["l"], c), 0) + 1


def of_signs(l, text, affix):
    """Signs in more than one of 125 such words are nearly affixes (人, 的, 化): who shares only these is neither akin nor a stranger."""
    return [("c", "sit-pro", c, "", "") if affix or signs.get((l, c), 0) * 125 > signed[l] else ("a", "han-pro", c, "", "") for c in HAN.findall(text)]


def dash(t):
    return t[:1] in ("-", "־", "ـ") or t[-1:] in ("-", "־", "ـ")


PIECES = re.compile(
    r"""<LINK\(\[(?P<link>.*?)\]\)\{\}[^<>]*>|<[A-Z_]+\(.*?\)\{\}[^<>]*>|<[A-Z_]+\(.*$|'(?P<one>(?:[^'\\]|\\.)*)'|"(?P<two>(?:[^"\\]|\\.)*)\"""", re.S
)


def flat(text):
    """What wiktextract writes as a list of a text and the templates and links within: "['fr:abandon<ref:', <TEMPLATE(['R:pl:WSWO']){} >, '>']"."""
    if not re.match(r"\[['\"<]", text):
        return text
    return "".join(m["one"] or m["two"] or (m["link"] or "").split("[")[-1].strip("'\"") for m in PIECES.finditer(text))


def clean(t):
    t = re.sub(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]", r"\1", t)
    while (u := re.sub(r"<[^<>]*>", "", t)) != t:
        t = u
    # "<ng:cognate with …" may be cut short, "w:Torbane" is an article of Wikipedia, "ér#Hungarian: to reach" one of several entries.
    t = re.sub(r"^(?:w|[A-Z]\w*\.):", "", t.split("<")[0].split("#")[0]).split("//")[0].strip()
    return t.split("/")[0].strip() if re.fullmatch(r"[^\W\d][\w'’-]*(?:\s*/\s*[^\W\d][\w'’-]*)+", t) else t


def hyphened(t, before, after):
    """The suffix "ity" of a template is the entry "-ity"."""
    if not t or PLAIN.search(t) or t[0] == "*" or dash(t):
        return t
    return "-" * before + t + "-" * after


WITHIN = re.compile(r"<(id|t):([^<>]*)>")
GLOSS = re.compile(r"[^\W\d_]{3,}")


def meaning(text):
    """Words of a gloss that tell something."""
    return " ".join(dict.fromkeys(x for x in GLOSS.findall(text.lower()) if x not in COMMON))[:60]


def named(s):
    """What <id:…> and <t:…> behind a word say."""
    d = dict(WITHIN.findall(s))
    return d.get("id", "").strip().lower(), meaning(d.get("t", ""))


def nested(s):
    """gmh:zuc<id:pull><ety:inh<goh:zug<…>>> as a chain of words."""
    m = re.match(r"^\s*(?:([a-z][a-z0-9-]+):)?([^<]*)", s)
    rest = s[m.end() :]
    out = [(m[1], m[2].strip(), *named(rest.split("<ety:")[0]))] if m[2].strip() else []
    if (k := rest.find("<ety:")) >= 0 and (q := (x := rest[k + 5 :]).find("<")) >= 0 and x[:q].strip(":") in FROM:
        out += nested(x[q + 1 :])
    return out


def of_tree(l, a):
    """The parents in {{ety}}."""
    out, kind, j = [], None, 2
    while str(j) in a:
        x = a[str(j)]
        j += 1
        if m := KIND.match(x):
            kind = m[1].rstrip("+")
            continue
        chain = nested(x) if x and x != "-" else []
        if not chain:
            continue
        if kind is None or kind in FROM | names("clip deverbal bf ellipsis abbrev rdp psm translit"):
            out += [("i" if kind == "inh" else "c", of or l, clean(t), i, g) for of, t, i, g in chain]
        elif kind in names("af affix com blend univ surf afeq pre suf con"):
            t = clean(chain[0][1])
            out.append(("x" if dash(t) else "a", chain[0][0] or l, t, *chain[0][2:]))
            out += [("c", of or l, clean(t), i, g) for of, t, i, g in chain[1:]]
    return out


def of_parts(l, name, a):
    """The parents in templates of compounds and affixes."""
    first = 1 if name in BARE else 2
    of = l if name in BARE else a.get("1", "") or l
    out, all_, j = [], [], first
    while (str(j) in a or a.get(f"alt{j - first + 1}")) and j < first + 9:
        t, own, k = a.get(str(j), ""), a.get(f"lang{j - first + 1}") or of, j - first + 1
        if not t and a.get(f"alt{k}"):
            # "-пись" in "живопись", which is only shown and has no entry.
            out.append(("a", "", "?", "", ""))
        i, g = named(t)
        i, g = i or a.get(f"id{k}", "").strip().lower(), g or meaning(a.get(f"t{k}") or a.get(f"gloss{k}") or "")
        j += 1
        if (m := re.match(r"^([a-z][a-z0-9-]+):(\S.*)$", t)) and not t.startswith("http"):
            own, t = m[1], m[2]
        t = clean(t)
        if own == l and l in SIGNED and (m := GLOSSED.match(t)):
            out += of_signs(l, m[2], dash(m[1]))
        elif t and t != "-":
            all_.append((own, t, i, g))
    last = len(all_) - 1
    for i, (own, t, name_, gloss) in enumerate(all_):
        front = name in PREFIX and i < last or name in BOTH and last and i == 0
        back = name in SUFFIX and (i > 0 or not last) or name in BOTH and last and i == last
        t = hyphened(t, back, front)
        out.append(("x" if dash(t) or front or back or name in BOTH and not last else "a", own, t, name_, gloss))
    return out


def of_roots(l, name, a):
    bones = lambda t: "√" + re.sub(r"[\s־-]+", "", t)
    if name == "root":
        out, j = [], 3
        while str(j) in a:
            if a[str(j)]:
                out.append(("r", a.get("2", ""), clean(a[str(j)]), named(a[str(j)])[0] or a.get(f"id{j - 2}", a.get("id", "")).strip().lower(), ""))
            j += 1
        return out
    if name == "PIE root":
        return [("r", "ine-pro", clean(a[j]), named(a[j])[0], "") for j in "234" if a.get(j)]
    if name == "PIE word":
        return [("r", "ine-pro", clean(a["2"]), "", "")] if a.get("2") else []
    if name == "word":
        return [("r", {"ine": "ine-pro"}.get(a.get("2"), a.get("2") or ""), clean(a["3"]), "", "")] if a.get("3") else []
    letters = [a[str(j)] for j in range(1, 6) if a.get(str(j))]
    return [("r", l, bones("".join(letters)), "", "")] if letters else []


def told_of(a, word, gloss):
    """Which one of several entries a template means: the name of its etymology, and words of its gloss."""
    i, g = named(a.get(word, ""))
    return i or a.get("id", "").strip().lower(), g or meaning(a.get("t") or a.get("gloss") or a.get(gloss) or "")


def parents(d):
    l, out = d["l"], []
    for name, a in d.get("t", []):
        a = {k: flat(v) for k, v in a.items()}
        if name in ("surf", "surface analysis") and a.get("1", "").startswith("+"):
            # {{surf|+suf|en|cut|er}} is {{suf|en|cut|er}}.
            name, a = a["1"].strip("+"), {str(int(k) - 1) if k.isdigit() else k: v for k, v in a.items() if k != "1"}
        if name in SIGNS and l in SIGNED:
            for j in range(1, 12, 2):
                out += of_signs(l, a.get(str(j), ""), dash(a.get(str(j), "")))
        elif name in ("ety", "etymon"):
            out += of_tree(l, a)
        elif name in OWN:
            out += [("c", l, clean(a["2"]), *told_of(a, "2", "4"))] if a.get("2", "-") not in ("", "-") else []
        elif name in CHAIN:
            of, t = a.get("2", ""), a.get("3", "") or a.get("4", "")
            out += [("i" if name.startswith("inh") else "c", of.split(",")[0], clean(t), *told_of(a, "3", "5"))] if of and t and t != "-" else []
        elif name in PARTS | PREFIX | SUFFIX | BOTH:
            out += of_parts(l, name, a)
        elif name in ROOTS:
            out += of_roots(l, name, a)
    for c in d.get("c", []):
        if m := re.search(r"derived from the (Proto-Indo-European) root (\S+)", c):
            out.append(("r", "ine-pro", m[2], (re.search(r"\(([^()]*)\)$", c) or [None, ""])[1].lower(), ""))
        if m := re.search(r"belonging to the root (.+)$", c):
            out.append(("r", l, "√" + re.sub(r"[\s־-]+", "", re.sub(r"\(.*", "", m[1])), "", ""))
    return out


def marked(l, t):
    """A word with its marks, if it has any that its entry goes without."""
    t = unicodedata.normalize("NFC", re.sub(r"[|~\t\n\r]", "", t.strip().rstrip(">").lstrip("*⁎").strip()))
    return t if t != norm(l, t) and not l.endswith("-pro") else ""


loose = lambda t: "".join(c for c in unicodedata.normalize("NFKD", t.lower()) if c.isalpha())
line = lambda x: re.sub(r"[\t\n\r]", " ", x)
with gzip.open(f"{folder}/raw/{part}.gz", "wt", encoding="utf-8", compresslevel=2) as out:
    for d in entries():
        l, w = lang(d["l"]), d["w"]
        seen = {}
        for kind, of, t, name, gloss in parents(d):
            of = lang(of)
            if not of or not CODE.match(of) or BAD.search(t):
                if kind == "a":
                    seen["a", l, "?"] = ("", "", "")  # a part that nobody can follow
                continue
            if t.startswith("√*"):
                t = t[2:].rstrip("-") + "-"
            if not t.strip("*-√ "):
                continue
            if kind in "ca" and t.strip("*") in ENDINGS.get(of, ()):
                kind = "x"
            with_marks, t = marked(of, t), re.sub(r"[|~]", "", line(norm(of, t)))
            if t:
                old = seen.get((kind, of, t), ("", "", ""))
                seen[kind, of, t] = (old[0] or name, old[1] or gloss, old[2] or with_marks)
        own = list(seen)
        text = d.get("e", "").replace("\n", " ⏎ ")
        if text and any(p[0] == "c" for p in own) and CALQUE.search(text):
            gone = {loose(x) for m in CALQUE.finditer(text) for x in IN_TEXT.findall(text[m.end() : m.end() + 70].split(". ")[0].split(";")[0])}
            own = [p for p in own if p[0] != "c" or loose(p[2]) not in gone]
        if text and len(l) < 4 and not (l == "en" and own) and not any(p[0] in "ic" and p[1] != l for p in own):
            end = STOP.search(text)
            before = text[: end.start()] if end else text
            # An affix says what it is in many ways, and one of the words is in it.
            if dash(w) and not own:
                inside = dict.fromkeys(t.strip(".‘’'*") for t in IN_TEXT.findall(re.sub(r"[|~]", "", text)))
                own = [("t", l, norm(l, t)) for t in inside if len(loose(t)) > 3 and loose(t) in loose(w) and not dash(t)]
            add = lambda kind, t: own.append((kind, l, norm(l, t))) if not any(p[2] == norm(l, t) for p in own) else None
            for m in PLUS.finditer(before) if not own else ():
                for t in (re.sub(r"[|~]", "", x or "").strip("‘’'*") for x in m.groups()):
                    if len(loose(t)) > 1 and t != w:
                        add("x" if dash(t) else "a", t)
            for m in AFTER.finditer(before):
                more = BOTH_OF.match(before, m.end())
                for t in (re.sub(r"[|~]", "", x).strip("‘’'*") for x in (m[1], more[1] if more else "")):
                    if len(t) >= 3 and not dash(t) and t != w and t.lower() not in ENGLISH:
                        # "From Picard or Norman" names languages, "from Sandwich" a place.
                        tongue = t[0].isupper() and w[0].islower() and l not in HIGH and loose(t)[:3] != loose(w)[:3]
                        if not tongue:
                            add("t", t)
                        elif not own:
                            own.append(("a", l, "?"))
        # A part that only the text names may be a word of any language, and a part of an ancestor: then "+" stands there instead of "?".
        if text and own and not any(p[2] == "?" for p in own):
            end = STOP.search(text)
            before = text[: end.start()] if end else text
            there = {loose(x) for p in own for x in (p[2], seen.get(p, ("", "", ""))[2])}
            known = lambda upto: any(loose(x) in there for x in IN_TEXT.findall(before[:upto]))
            for m in PLUS.finditer(before):
                if len(loose(m[2])) > 2 and not dash(m[2].strip("‘’'*")) and loose(m[2]) not in there:
                    # "From νέος + λόγος": nothing is named before these, so they are no parts of an ancestor.
                    first = m[1] and loose(m[1]) in there and not known(m.start(1))
                    own.append(("a", l, "+" if any(p[0] in "ic" for p in own) and not first else "?"))
                    break
            # "From centro and Ancient Greek μέρος", "From vuestra merced", and only later something that a template names.
            if l != "en" and own[-1][2] not in ("?", "+") and (m := AFTER.search(before)):
                t = re.sub(r"[|~]", "", m[1]).strip("‘’'*")
                if len(loose(t)) > 2 and t[0].islower() and not dash(t) and t not in ENGLISH and t != w and loose(t) not in there and not known(m.start()):
                    own.append(("a", l, "?"))
        forms = [x[0] + line(norm(l, x[1:]).replace("|", "")) for x in d.get("f", [])][:4]
        if own or forms or not ABOVE.match(text):
            bare = lambda x: re.sub(r"[|~;\t\n\r]", " ", x)
            ids = [a.get("id", "") if name in ("ety", "etymon") else a.get("2", "") for name, a in d.get("t", []) if name in ("ety", "etymon", "etymid")] + d.get("i", [])
            ids = dict.fromkeys(bare(x).strip().lower() for x in ids if x)
            up = "|".join("~".join((*p, *map(bare, seen.get(p, ("", "", ""))))) for p in own)
            head = d.get("h", "")
            head = marked(l, head) if head and norm(l, head) == norm(l, w) else ""
            out.write("\t".join((l, line(norm(l, w)), line(fold(l, w)), d.get("p") or "", up, "|".join(forms), d.get("n") and str(d["n"]) or "", str(d.get("m", 0)), ";".join(ids), d.get("g", ""), head, str(d.get("x", "")))) + "\n")
with gzip.open(f"{folder}/raw/heirs.{part}.gz", "wt", encoding="utf-8", compresslevel=2) as out:
    for i, path in enumerate(sorted(glob.glob(f"{folder}/heirs.*.gz"))):
        for row in gzip.open(path, "rt", encoding="utf-8") if i % parts == part else ():
            l, w, number, _, heirs = row.rstrip("\n").split("\t")
            pairs = [x.split("~", 1) for x in heirs.split("|")]
            l = lang(l)
            heirs = dict.fromkeys(lang(a) + "~" + re.sub(r"[|~]", "", norm(lang(a), b)) for a, b in pairs if b.strip("*-⁎ "))
            out.write(f"{l}\t{norm(l, w)}\t{number}\t{'|'.join(heirs)}\n")
if part == 0:
    with gzip.open(f"{folder}/silent.gz", "wt", encoding="utf-8", compresslevel=2) as out:
        for path in sorted(glob.glob(f"{folder}/silent.*.gz")):
            for row in gzip.open(path, "rt", encoding="utf-8"):
                l, w, p, text, number, minor = row.rstrip("\n").split("\t")
                if " " not in w and not ABOVE.match(text):
                    l = lang(l)
                    out.write(f"{l}\t{norm(l, w)}\t{p}\t{fold(l, w)}\t{number}\t{minor}\n")
