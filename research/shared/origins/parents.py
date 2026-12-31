"""parents.py <folder> <part> <parts>: who comes from whom, in all languages, out of all.jsonl.gz into raw/<part>.gz.

A line has the language, the entry, the word as the webs have it, the part of speech, its parents, and words that it is a form of. A parent is
its kind, language and entry: "i" inherited, "c" from there in another way, "a" a part of a compound, "x" an affix, "r" a root, "t" named only in
the text."""
import gzip, re, sys, unicodedata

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
    r"|[Ss]ubstantivi[sz]ed|[Nn]ominali[sz]ation of(?: the)?(?: (?:verb|noun|adjective))?) ([^\s(),.;:“”\"⏎]+)"
)
IN_TEXT = re.compile(r"[^\s(),;:“”\"⏎]+")
# Scripts whose affixes go without a hyphen.
PLAIN = re.compile(r"[\u0590-\u08ff\u0900-\u0dff\u0e00-\u0fff\u1000-\u109f\u1100-\u11ff\u1780-\u17ff\u3040-\u9fff\uac00-\ud7af]")
# Most words of Korean and Vietnamese are Chinese, and templates tell the signs.
HAN = re.compile("[\u3400-\u9fff\uf900-\ufaff]")
GLOSSED = re.compile("^\\^?([^()]*)\\(([\u3400-\u9fff\uf900-\ufaff]+)(?:/[^()]*)?\\)$")
SIGNS = names("ko-etym-sino ko-etym-Sino ko-sino ko-sino-reading vi-etym-sino vi-etym-Sino vi-sinoe")
SIGNED = {"ko", "vi"}


def entries(all_=False):
    for i, line in enumerate(gzip.open(f"{folder}/all.jsonl.gz", "rb")):
        if all_ and any(b'"l":"%s"' % l.encode() in line[:20] for l in SIGNED) or not all_ and i % parts == part:
            yield orjson.loads(line)


signs, signed = {}, {}
for d in entries(True):
    of = {c for name, a in d.get("t", []) if name in SIGNS for v in a.values() for c in HAN.findall(v)}
    signed[d["l"]] = signed.get(d["l"], 0) + bool(of)
    for c in of:
        signs[d["l"], c] = signs.get((d["l"], c), 0) + 1


def of_signs(l, text, affix):
    """Signs in more than one of 125 such words are nearly affixes (人, 的, 化): who shares only these is neither akin nor a stranger."""
    return [("c", "sit-pro", c) if affix or signs.get((l, c), 0) * 125 > signed[l] else ("a", "han-pro", c) for c in HAN.findall(text)]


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


def nested(s):
    """gmh:zuc<id:pull><ety:inh<goh:zug<…>>> as a chain of words."""
    m = re.match(r"^\s*(?:([a-z][a-z0-9-]+):)?([^<]*)", s)
    out = [(m[1], m[2].strip())] if m[2].strip() else []
    rest = s[m.end() :]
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
            out += [("i" if kind == "inh" else "c", of or l, clean(t)) for of, t in chain]
        elif kind in names("af affix com blend univ surf afeq pre suf con"):
            t = clean(chain[0][1])
            out.append(("x" if dash(t) else "a", chain[0][0] or l, t))
            out += [("c", of or l, clean(t)) for of, t in chain[1:]]
    return out


def of_parts(l, name, a):
    """The parents in templates of compounds and affixes."""
    first = 1 if name in BARE else 2
    of = l if name in BARE else a.get("1", "") or l
    out, all_, j = [], [], first
    while str(j) in a and j < first + 9:
        t, own = a[str(j)], a.get(f"lang{j - first + 1}") or of
        j += 1
        if (m := re.match(r"^([a-z][a-z0-9-]+):(\S.*)$", t)) and not t.startswith("http"):
            own, t = m[1], m[2]
        t = clean(t)
        if own == l and l in SIGNED and (m := GLOSSED.match(t)):
            out += of_signs(l, m[2], dash(m[1]))
        elif t and t != "-":
            all_.append((own, t))
    last = len(all_) - 1
    for i, (own, t) in enumerate(all_):
        front = name in PREFIX and i < last or name in BOTH and last and i == 0
        back = name in SUFFIX and (i > 0 or not last) or name in BOTH and last and i == last
        t = hyphened(t, back, front)
        out.append(("x" if dash(t) or front or back or name in BOTH and not last else "a", own, t))
    return out


def of_roots(l, name, a):
    bones = lambda t: "√" + re.sub(r"[\s־-]+", "", t)
    if name == "root":
        out, j = [], 3
        while str(j) in a:
            if a[str(j)]:
                out.append(("r", a.get("2", ""), clean(a[str(j)])))
            j += 1
        return out
    if name == "PIE root":
        return [("r", "ine-pro", clean(a[j])) for j in "234" if a.get(j)]
    if name == "PIE word":
        return [("r", "ine-pro", clean(a["2"]))] if a.get("2") else []
    if name == "word":
        return [("r", {"ine": "ine-pro"}.get(a.get("2"), a.get("2") or ""), clean(a["3"]))] if a.get("3") else []
    letters = [a[str(j)] for j in range(1, 6) if a.get(str(j))]
    return [("r", l, bones("".join(letters)))] if letters else []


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
            out += [("c", l, clean(a["2"]))] if a.get("2", "-") not in ("", "-") else []
        elif name in CHAIN:
            of, t = a.get("2", ""), a.get("3", "") or a.get("4", "")
            out += [("i" if name.startswith("inh") else "c", of.split(",")[0], clean(t))] if of and t and t != "-" else []
        elif name in PARTS | PREFIX | SUFFIX | BOTH:
            out += of_parts(l, name, a)
        elif name in ROOTS:
            out += of_roots(l, name, a)
    for c in d.get("c", []):
        if m := re.search(r"derived from the (Proto-Indo-European) root (\S+)", c):
            out.append(("r", "ine-pro", m[2]))
        if m := re.search(r"belonging to the root (.+)$", c):
            out.append(("r", l, "√" + re.sub(r"[\s־-]+", "", re.sub(r"\(.*", "", m[1]))))
    return out


loose = lambda t: "".join(c for c in unicodedata.normalize("NFKD", t.lower()) if c.isalpha())
line = lambda x: re.sub(r"[\t\n\r]", " ", x)
with gzip.open(f"{folder}/raw/{part}.gz", "wt", encoding="utf-8", compresslevel=2) as out:
    for d in entries():
        l, w = lang(d["l"]), d["w"]
        seen = {}
        for kind, of, t in parents(d):
            of = lang(of)
            if not of or not CODE.match(of) or BAD.search(t):
                if kind == "a":
                    seen["a", l, "?"] = True  # a part that nobody can follow
                continue
            if t.startswith("√*"):
                t = t[2:].rstrip("-") + "-"
            if not t.strip("*-√ "):
                continue
            if kind in "ca" and t.strip("*") in ENDINGS.get(of, ()):
                kind = "x"
            t = re.sub(r"[|~]", "", line(norm(of, t)))
            if t:
                seen[kind, of, t] = True
        own = list(seen)
        text = d.get("e", "").replace("\n", " ⏎ ")
        if text and any(p[0] == "c" for p in own) and CALQUE.search(text):
            gone = {loose(x) for m in CALQUE.finditer(text) for x in IN_TEXT.findall(text[m.end() : m.end() + 70].split(". ")[0].split(";")[0])}
            own = [p for p in own if p[0] != "c" or loose(p[2]) not in gone]
        if text and len(l) < 4 and not (l == "en" and own):
            end = STOP.search(text)
            for m in AFTER.finditer(text[: end.start()] if end else text):
                t = re.sub(r"[|~]", "", m[1]).strip("‘’'*")
                if len(t) >= 3 and not dash(t) and t != w and t.lower() not in ENGLISH and not any(p[2] == norm(l, t) for p in own):
                    own.append(("t", l, norm(l, t)))
        forms = [line(norm(l, x).replace("|", "")) for x in d.get("f", [])][:4]
        if own or forms or not ABOVE.match(text):
            out.write("\t".join((l, line(norm(l, w)), line(fold(l, w)), d.get("p") or "", "|".join("~".join(p) for p in own), "|".join(forms))) + "\n")
if part == 0:
    with gzip.open(f"{folder}/silent.gz", "wt", encoding="utf-8", compresslevel=2) as out:
        for row in gzip.open(f"{folder}/bare.tsv.gz", "rt", encoding="utf-8"):
            l, w, p, text = row.rstrip("\n").split("\t")
            if " " not in w and not ABOVE.match(text):
                l = lang(l)
                out.write(f"{l}\t{norm(l, w)}\t{p}\t{fold(l, w)}\n")
