"""Names of languages and spellings of words as the entries of Wiktionary have them, and words as the webs have them."""
import re, unicodedata

# Marks that dictionaries of these languages put on words and that their entries go without.
MARKS = {0x300, 0x301, 0x302, 0x303, 0x304, 0x306, 0x307, 0x308, 0x30F, 0x311, 0x323, 0x328, 0x32F, 0x331, 0x342}
UNMARKED = set("la ang goh gmh osx non enm dum odt ofs fro frm sga mga owl gml xno got pro roa-opt osp lt sl zlw-opl ota".split())
CYRILLIC = set("ru uk be bg mk cu orv rue".split())
ARABIC, HEBREW = set("ar fa ur ota ary arz ajp acw ug ps".split()), set("he yi arc hbo".split())
SAME = {
    "nds-de": "nds", "fr-CA": "fr", "en-US": "en", "en-GB": "en", "gkm": "grc", "hr": "sh", "bs": "sh", "sr": "sh", "fa-cls": "fa", "fa-ira": "fa", "cmn": "zh", "ltc": "zh", "och": "zh", "yue": "zh",
    "nan-hbl": "zh", "lzh": "zh", "lzh-lit": "zh", "wuu": "zh", "gmw-ecg": "de", "no": "nb", "NL.": "la", "LL.": "la", "ML.": "la", "VL.": "la", "EL.": "la", "CL.": "la",
}
PALATAL = {"ine-pro", "iir-pro", "ine-bsl-pro"}
# Languages whose marks are letters: the webs keep these, see `fold_marks` in fold.rs.
LETTERS = set("hi bn sa ta te bo ja ko th lo km my ml kn mr gu pa ne si vi".split())


def lang(l):
    for old in ("la", "grc", "fr"):
        if l.startswith(old + "-"):
            return old
    return SAME.get(l, l)


def without(text, marks):
    return unicodedata.normalize("NFC", "".join(c for c in unicodedata.normalize("NFD", text) if ord(c) not in marks))


def norm(l, t):
    """The entry that a template means."""
    t = t.strip().rstrip(">").lstrip("*⁎").strip()
    if l.endswith("-pro"):
        for a, b in ("(", ""), (")", ""), ("₁", "1"), ("₂", "2"), ("₃", "3"):
            t = t.replace(a, b)
        # The accent of a syllable goes, but "ḱ" and "ǵ" are other sounds than "k" and "g".
        out, base = [], ""
        for c in unicodedata.normalize("NFD", t):
            if ord(c) in (0x300, 0x301):
                if not (l in PALATAL and base in "kgcszȷ"):
                    continue
            elif not unicodedata.combining(c):
                base = c.lower()
            out.append(c)
        return unicodedata.normalize("NFC", "".join(out))
    if t.isascii():
        return t
    if l in ARABIC:
        return "".join(c for c in t if not (0x64B <= ord(c) <= 0x655 or ord(c) in (0x670, 0x640)))
    if l in HEBREW:
        return "".join(c for c in t if not 0x591 <= ord(c) <= 0x5C7)
    if l in UNMARKED:
        return without(t, MARKS)
    if l == "grc":
        return without(t, {0x304, 0x306})
    if l in CYRILLIC:
        return without(t, {0x300, 0x301, 0x304, 0x30F, 0x311})
    if l == "sh":
        out = []
        for c in unicodedata.normalize("NFD", t):
            if ord(c) in (0x300, 0x304, 0x30F, 0x311) or ord(c) == 0x301 and out and out[-1].lower() in "aeiourаеиоур":
                continue
            out.append(c)
        return unicodedata.normalize("NFC", "".join(out))
    return unicodedata.normalize("NFC", t)


SCRIPTS = [(0x900, 0x10FF), (0x1700, 0x17FF), (0x1900, 0x1AAF), (0x1B00, 0x1CCF), (0x3099, 0x309A), (0xA800, 0xA8DF), (0xA900, 0xABFF)]
NOT_LETTERS = {0x93C, 0x9BC, 0xA3C, 0xABC, 0xB3C, 0xC3C, 0xCBC} | set(range(0x951, 0x955))


def fold(l, text):
    """A word as the web of its language has it."""

    def kept(c):
        o = ord(c)
        return l in LETTERS and o not in NOT_LETTERS and any(a <= o <= b for a, b in SCRIPTS) or l == "vi" and 0x300 <= o <= 0x36F

    out = []
    for c in unicodedata.normalize("NFKD", text):
        if unicodedata.category(c)[0] == "M":
            if kept(c):
                out.append(c)
            continue
        for d in c.lower():
            if d.isalnum():
                out.append(d)
            elif d.isspace() or d in "-_/" or "\u2010" <= d <= "\u2015":
                out.append(" ")
    text = " ".join("".join(out).split())
    return unicodedata.normalize("NFC", text) if l == "vi" else text.replace("ß", "ss")


# "From the noun above" says nothing of an origin.
ABOVE = re.compile(r"(?i)^\W*(?:from|see|same as|as|conversion of|nominali[sz]\w+ of|substantivi[sz]\w+ of)\s+(?:the\s+)?(?:above|preceding|previous|etymology|noun|verb|adjective|adverb|participle|infinitive|same|lemma)\b")
