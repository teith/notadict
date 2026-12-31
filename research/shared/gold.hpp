// What etymology says of two words of a language, from files that gold_pack.cpp has made of the English Wiktionary (CC BY-SA 4.0):
// 3 near relatives (one comes from the other, or both from a word that is not a reconstructed root), 2 one old root and both inherited from
// it, 1 one old root by way of other languages, 0 not known, -1 strangers: both are followed to their ends and have nothing in common,
// -2 the same as far as is known.
#pragma once
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <map>
#include <string>
#include <unordered_map>
#include <unordered_set>
#include <vector>

class Gold {
    using Ids = std::vector<uint32_t>;
    struct Set {
        uint8_t full = 0;
        Ids near, deep, inherited, affixes;
        std::vector<std::string> bones;  // consonants of the words at which the chains break off, if these are of a branch such as Slavic
    };
    struct Word {
        char kind;  // 'n' a name, 'f' a mere form
        uint32_t set, own;
    };
    struct Affix {
        int lexical;  // 1 it comes from a word of Greek or Latin, 2 from one of this language
        Ids from, words;
        size_t many = 0;
    };
    static constexpr uint32_t NONE = ~0u;
    std::vector<Set> sets;
    std::unordered_map<std::string, std::vector<Word>> of;
    std::unordered_map<uint32_t, std::string> own;
    std::unordered_map<uint32_t, Affix> affixes;
    std::unordered_map<std::string, std::unordered_set<std::string>> editors;

    static uint32_t number(const char* s, const char* end) {
        uint32_t n = 0;
        for (; s < end && *s != '*'; s++) n = n * 36 + (*s <= '9' ? *s - '0' : *s - 'a' + 10);
        return n;
    }
    template <class F> static void each(const char* s, F f) {
        while (*s) {
            const char* e = strchrnul_(s, ',');
            f(s, e);
            s = *e ? e + 1 : e;
        }
    }
    static const char* strchrnul_(const char* s, char c) {
        while (*s && *s != c) s++;
        return s;
    }
    static bool meet(const Ids& a, const Ids& b) {
        for (size_t i = 0, j = 0; i < a.size() && j < b.size();) {
            if (a[i] == b[j]) return true;
            a[i] < b[j] ? i++ : j++;
        }
        return false;
    }
    static bool has(const Ids& a, uint32_t x) { return std::binary_search(a.begin(), a.end(), x); }
    /// Whether the oldest known forms look alike, as *bezsъmьrtьnostь and *sъmьrtьnostь, that nobody has taken apart.
    static bool same_bones(const Set& a, const Set& b) {
        for (auto& x : a.bones)
            for (auto& y : b.bones) {
                size_t most = 0;
                std::vector<size_t> row(y.size() + 1);
                for (size_t i = 0; i < x.size(); i++)
                    for (size_t j = y.size(); j-- > 0;) most = std::max(most, row[j + 1] = x[i] == y[j] ? row[j] + 1 : 0);
                if (most >= 3 || 3 * most >= 2 * std::min(x.size(), y.size())) return true;
            }
        return false;
    }
    /// Whether an ancestor of the one is written as an ancestor of the other, or as an affix of it.
    bool alike(const std::string& a, const Word& x, const std::string& b, const Word& y) const {
        const Set &p = sets[x.set], &q = sets[y.set];
        auto folds = [&](const std::string& w, const Set& s, std::unordered_set<std::string>& out) {
            out.insert(w);
            for (auto k : s.near)
                if (auto i = own.find(k); i != own.end()) out.insert(i->second);
        };
        auto parts = [&](const Set& s, const std::unordered_set<std::string>& with) {
            for (auto k : s.affixes)
                if (auto i = own.find(k); i != own.end() && with.count(i->second)) return true;
            return false;
        };
        std::unordered_set<std::string> one, other;
        folds(a, p, one), folds(b, q, other);
        for (auto& w : one)
            if (other.count(w)) return true;
        return parts(p, other) || parts(q, one);
    }
    /// Parts such as neuro-, quadri- and -kunft are words themselves.
    bool joined(const Word& x, const Word& y) const {
        const Set &p = sets[x.set], &q = sets[y.set];
        for (auto a : p.affixes) {
            auto i = affixes.find(a);
            if (i == affixes.end()) continue;
            const Affix& t = i->second;
            if (t.lexical < 0) continue;
            if (meet(t.from, q.near) || (y.own != NONE && has(t.from, y.own))) return true;
            if (t.lexical && (meet(t.from, q.deep) || has(q.affixes, a))) return true;
            if (t.lexical & 1)
                for (auto b : q.affixes)
                    if (auto j = affixes.find(b); j != affixes.end() && j->second.lexical > 0 && (j->second.lexical & 1) && (has(t.from, b) || has(j->second.from, a) || meet(t.words, j->second.words))) return true;
        }
        return false;
    }
    int pair(const std::string& a, const Word& x, const std::string& b, const Word& y) const {
        const Set &p = sets[x.set], &q = sets[y.set];
        if ((x.own != NONE && (x.own == y.own || has(q.near, x.own))) || (y.own != NONE && has(p.near, y.own)) || meet(p.near, q.near)) return 3;
        if (meet(p.deep, q.deep)) return meet(p.inherited, q.inherited) ? 2 : 1;
        if (alike(a, x, b, y) || !p.full || !q.full || joined(x, y) || joined(y, x)) return 0;
        if (p.full + q.full < 4 && same_bones(p, q)) return 0;
        return p.full + q.full == 4 ? -1 : -2;
    }

    /// All adverbs in -ment are not akin, though this was the Latin mente once. What a word has through its affixes is not a root of its own,
    /// and an affix that a hundredth of all words have is nothing but an affix.
    void tidy() {
        size_t words = 0;
        for (auto& [w, all] : of)
            for (auto& x : all)
                if (x.kind != 'f' && x.kind != 'n') {
                    words++;
                    for (auto a : sets[x.set].affixes)
                        if (auto i = affixes.find(a); i != affixes.end()) i->second.many++;
                }
        for (auto& [k, a] : affixes)
            if (a.many > 200 && 110 * a.many > words) a.lexical = -1;
        for (auto& s : sets) {
            Ids through;
            for (auto a : s.affixes)
                if (auto i = affixes.find(a); i != affixes.end()) through.insert(through.end(), i->second.from.begin(), i->second.from.end());
            std::sort(through.begin(), through.end());
            for (auto* ids : {&s.deep, &s.inherited}) ids->erase(std::remove_if(ids->begin(), ids->end(), [&](uint32_t k) { return has(through, k); }), ids->end());
        }
    }

public:
    bool there = false;
    Gold(const std::string& folder, const std::string& lang) {
        const std::string path = folder + "/" + lang + ".gold.gz";
        if (FILE* there_ = fopen(path.c_str(), "r")) fclose(there_);
        else return;
        FILE* f = popen(("gzip -dc '" + path + "'").c_str(), "r");
        char* line = nullptr;
        size_t room = 0;
        while (getline(&line, &room, f) > 0) {
            line[strcspn(line, "\n")] = 0;
            std::vector<char*> c{line};
            for (char* p = line; (p = strchr(p, '\t'));) *p++ = 0, c.push_back(p);
            auto ids = [&](const char* s, Ids& out) {
                each(s, [&](const char* a, const char* b) { out.push_back(number(a, b)); });
                std::sort(out.begin(), out.end());
            };
            if (*line == 'S' && c.size() >= 5) {
                Set s;
                s.full = atoi(c[1]);
                ids(c[2], s.near), ids(c[4], s.affixes);
                each(c[3], [&](const char* a, const char* b) {
                    bool inherited = *a == '!';
                    s.deep.push_back(number(a + inherited, b));
                    if (inherited) s.inherited.push_back(s.deep.back());
                });
                std::sort(s.deep.begin(), s.deep.end()), std::sort(s.inherited.begin(), s.inherited.end());
                if (c.size() > 5) each(c[5], [&](const char* a, const char* b) { s.bones.emplace_back(a, b); });
                sets.push_back(std::move(s));
            } else if (*line == 'W' && c.size() == 5) {
                of[c[1]].push_back({*c[2], number(c[3], c[3] + strlen(c[3])), *c[4] ? number(c[4], c[4] + strlen(c[4])) : NONE});
            } else if (*line == 'N' && c.size() == 3) {
                own[number(c[1], c[1] + strlen(c[1]))] = c[2];
            } else if (*line == 'A' && c.size() == 4) {
                Affix a{atoi(c[2]), {}, {}};
                each(c[3], [&](const char* s, const char* e) {
                    a.from.push_back(number(s, e));
                    if (e > s && e[-1] == '*') a.words.push_back(a.from.back());
                });
                std::sort(a.from.begin(), a.from.end()), std::sort(a.words.begin(), a.words.end());
                affixes[number(c[1], c[1] + strlen(c[1]))] = a;
            } else if (*line == 'R' && c.size() == 3) {
                char* s = c[2];
                for (char* e; *s; s = e) {
                    e = s + strcspn(s, "|");
                    std::string w(s, e);
                    editors[c[1]].insert(w), editors[w].insert(c[1]);
                    if (*e) e++;
                }
            }
        }
        free(line);
        there = pclose(f) == 0;
        tidy();
    }
    bool knows(const std::string& w) const { return of.count(w); }
    /// Whether a word is there only as a form of another one.
    bool form(const std::string& w) const {
        auto i = of.find(w);
        return i != of.end() && std::all_of(i->second.begin(), i->second.end(), [](auto& x) { return x.kind == 'f'; });
    }
    int operator()(const std::string& a, const std::string& b) const {
        if (auto i = editors.find(a); i != editors.end() && i->second.count(b)) return 3;
        auto i = of.find(a), j = of.find(b);
        if (i == of.end() || j == of.end()) return 0;
        int most = -9, least = 9, most_words = -9;
        bool any = false;
        for (auto& x : i->second)
            for (auto& y : j->second) {
                int r = pair(a, x, b, y);
                most = std::max(most, r);
                if (x.kind != 'n' && y.kind != 'n') most_words = std::max(most_words, r), least = std::min(least, r), any = true;
            }
        if (most > 0) return most;
        if (most < 0) {  // names too
            for (auto& x : i->second)
                for (auto& y : j->second) least = std::min(least, pair(a, x, b, y));
            return least;
        }
        return any && most_words < 0 ? least : 0;
    }
    /// Words that are akin to each: for all of a list at once, so that it can be told which are missed. Calls f(word, other, how).
    template <class F> void kin(const std::vector<std::string>& asked, const std::vector<std::string>& all, F f) const {
        std::unordered_map<uint32_t, std::vector<uint32_t>> by;
        for (uint32_t w = 0; w < all.size(); w++)
            if (auto i = of.find(all[w]); i != of.end())
                for (auto& x : i->second) {
                    const Set& s = sets[x.set];
                    if (x.own != NONE) by[x.own].push_back(w);
                    for (auto* ids : {&s.near, &s.inherited})
                        for (auto k : *ids) by[k].push_back(w);
                }
        for (auto& a : asked) {
            std::vector<uint32_t> found;
            if (auto i = of.find(a); i != of.end())
                for (auto& x : i->second) {
                    const Set& s = sets[x.set];
                    auto add = [&](uint32_t k) {
                        if (auto j = by.find(k); j != by.end()) found.insert(found.end(), j->second.begin(), j->second.end());
                    };
                    if (x.own != NONE) add(x.own);
                    for (auto k : s.near) add(k);
                    for (auto k : s.inherited) add(k);
                }
            std::sort(found.begin(), found.end());
            found.erase(std::unique(found.begin(), found.end()), found.end());
            for (auto w : found)
                if (all[w] != a)
                    if (int r = (*this)(a, all[w]); r >= 2) f(a, all[w], r);
        }
    }
};
/// "deu" as the English Wiktionary has it.
inline std::string short_code(const std::string& l) {
    static const std::map<std::string, std::string> all = {
        {"deu", "de"}, {"fra", "fr"}, {"pol", "pl"}, {"fin", "fi"}, {"eng", "en"}, {"spa", "es"}, {"nld", "nl"}, {"ces", "cs"}, {"hun", "hu"}, {"lat", "la"}, {"tur", "tr"}, {"ita", "it"}, {"rus", "ru"},
        {"por", "pt"}, {"swe", "sv"}, {"ukr", "uk"}, {"dan", "da"}, {"nor", "nb"}, {"nob", "nb"}, {"nno", "nn"}, {"ell", "el"}, {"bul", "bg"}, {"ron", "ro"}, {"cat", "ca"}, {"hbs", "sh"}, {"hrv", "sh"}, {"srp", "sh"}, {"bos", "sh"},
        {"slk", "sk"}, {"slv", "sl"}, {"epo", "eo"}, {"ara", "ar"}, {"heb", "he"}, {"fas", "fa"}, {"hin", "hi"}, {"kor", "ko"}, {"jpn", "ja"}, {"zho", "zh"}, {"vie", "vi"}, {"ind", "id"}, {"msa", "ms"}, {"tgl", "tl"},
        {"gle", "ga"}, {"cym", "cy"}, {"gla", "gd"}, {"isl", "is"}, {"lit", "lt"}, {"lav", "lv"}, {"est", "et"}, {"hye", "hy"}, {"kat", "ka"}, {"aze", "az"}, {"kaz", "kk"}, {"sqi", "sq"}, {"mkd", "mk"}, {"bel", "be"},
        {"afr", "af"}, {"grc", "grc"}, {"san", "sa"}, {"swa", "sw"}, {"swh", "sw"}, {"eus", "eu"}, {"glg", "gl"}, {"mlt", "mt"}, {"tam", "ta"}, {"tel", "te"}, {"ben", "bn"}, {"urd", "ur"}, {"mon", "mn"}, {"uzb", "uz"}, {"bre", "br"},
        {"yid", "yi"}, {"oci", "oc"}, {"gsw", "gsw"}, {"bod", "bo"}, {"tuk", "tk"}, {"wln", "wa"},
        {"tha", "th"}, {"lao", "lo"}, {"khm", "km"}, {"mya", "my"}, {"mal", "ml"}, {"kan", "kn"}, {"mar", "mr"}, {"guj", "gu"}, {"pan", "pa"}, {"nep", "ne"}, {"sin", "si"}};
    auto i = all.find(l);
    return i == all.end() ? l : i->second;
}
