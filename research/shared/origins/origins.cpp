// What each word comes from, as far back as the English Wiktionary tells, out of raw/*.gz and silent.gz, which parents.py writes:
// c++ -O2 -std=c++20 -pthread origins.cpp -o origins
//
// origins <folder> <languages>: gold/<language>.gold for each of them, with small numbers in place of ancestors. ../gold.hpp reads these, packed.
//   R  a word, and those that editors name as derived from it or related to it, out of editors.*.tsv; "Q" if they are those of other editions, see native.py
//   A  number of an affix, whether it comes from a word of Greek or Latin (1) or of this language (2), or is a small word (4), its ancestors, "*" behind words
//      of Greek and Latin
//   N  number of an ancestor that is a word of this language, and the word
//   D  number of an old root, its consonants, and the root itself, with "?" if it has no entry
//   S  what words may share: how far all their parts are followed (2 to an old root, 1 to a branch of a family, 0 not to the end), ancestors, old
//      roots ("!" if inherited all the way), affixes, consonants of the ancestors in a branch ("a" before them for a vowel, "!" if the chain breaks off there), words that are written like
//      an ancestor, and what it comes from
//      if it is one of those. They are numbered from 0 in their order.
//   W  a word as the webs have it, "n" for a name, "f" for a mere form, "p" for a participle, "v" for another spelling, "m" for one that is not in common
//      use or "o" for one of which nothing is known but that it is another word than those that are written like it, number of its S, its own number if it is
//      somebody's ancestor, and that of all words that are written like it
//
// With "abroad" behind them: abroad/<language>.anc for judging words of different languages, see ../abroad/judge.cpp. A line has a word, "n" or "f",
// how far all is followed, its ancestors and itself, its old roots, and those that it may have, with numbers that are the same in all languages.
//
// With "made" behind them: made/<language>.tsv for telling which word a word is made of, see ../nest. A line has a word, "n", "f", or "s" for one that
// nothing is said of, how far all is followed, numbers of the word itself and of what it was in older languages, and those of the words that it is made of,
// each with the number of steps. "!" is behind old roots. Numbers that no other line has are left out.
#include <algorithm>
#include <array>
#include <atomic>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <map>
#include <set>
#include <sstream>
#include <string>
#include <string_view>
#include <thread>
#include <tuple>
#include <unordered_map>
#include <unordered_set>
#include <vector>

using namespace std;
using Set = set<string, less<>>;

static vector<string_view> split(string_view s, char at) {
    vector<string_view> out;
    for (size_t i; (i = s.find(at)) != s.npos; s.remove_prefix(i + 1)) out.push_back(s.substr(0, i));
    out.push_back(s);
    return out;
}
static Set words(string_view s) {
    Set out;
    for (auto w : split(s, ' ')) out.emplace(w);
    return out;
}

/// The oldest languages, which nobody has written down: who shares only one of their words is of one old root.
static const Set OLD = words("ine-pro ine-bsl-pro urj-pro trk-pro sem-pro dra-pro map-pro sit-pro tai-pro mkh-pro aav-pro afa-pro ccs-pro alg-pro azc-pro xgn-pro jpx-pro iir-pro poz-pro qfa-kor-pro bnt-pro nic-pro");
/// Kinds of words that make no word of one root with another.
static const Set WEAK = words("prep particle conj det article pron prefix suffix infix interfix circumfix postp");
static const Set FULL = words("noun verb adj num");
/// Entries that are no words, and more of them that need not say what they come from.
static const Set NONE = words("suffix prefix infix interfix circumfix combining_form character symbol punct phrase proverb prep_phrase root");
static const Set SILENT = words("suffix prefix infix interfix circumfix combining_form character symbol punct phrase proverb prep_phrase root letter intj contraction abbrev particle name");
/// So many words have an affix that it is one, even if nobody explains it.
static const int MANY = 300;

/// How sure it is which one of several words that are written alike a parent is.
enum Sure : char { YES, LIKELY, NO, ANOTHER };
struct Parent {
    /// See parents.py; for the word that it is a form of "p" if it is a participle, "v" if it is only spelled in another way, and "f" else.
    char kind;
    Sure sure = YES;
    /// The word as it is written, and the one that is meant.
    int named, node;
    /// What the template says of it: a name of the etymology, the word with its marks, words of its gloss.
    uint32_t name = 0, marked = 0;
    vector<uint32_t> gloss;
    bool formed() const { return kind == 'f' || kind == 'p' || kind == 'v'; }
};
struct Entry {
    string pos;
    vector<Parent> up;
    /// A part of it is named in a way that nobody can follow; or one of an ancestor is.
    bool open = false, gap = false;
    /// It says nothing of an origin; or it does, but in a way that nobody has understood.
    bool mute = false, spoken = false;
    /// No sense of it is in common use.
    bool minor = false;
    /// How many translations it has; only the entries of English have some.
    short translated = 0;
    /// The number of its etymology.
    short number = 0;
    int node = 0;
    uint32_t marked = 0;
    vector<uint32_t> names, gloss;
    bool form() const {
        return all_of(up.begin(), up.end(), [](auto& p) { return p.formed(); });
    }
};
struct Kind {
    bool old, affix, wanted, branch, classic;
};
/// An entry of a language that is wanted, or one that says nothing of an origin.
struct Line {
    int node, entry;
    string fold, pos;
};
/// What the gold has of an entry.
struct Word {
    string fold;
    char kind = 0;
    int node, followed = 0;
    /// Words that are written like one that it comes from, and what it comes from if it is one of these; see `Sure`.
    vector<int> written, perhaps;
    vector<int> near, old, affixes;
    /// Those of `old` that are inherited all the way.
    set<int> inherited;
    string bones;
};

static vector<string> names;
static unordered_map<string, int> ids;
/// Entries of each word.
static vector<vector<int>> of;
/// The several words that are written as this one, if there are some, and the other way round.
static unordered_map<int, vector<int>> split_into;
static unordered_map<int, int> written_as;
/// What a word, with the number of its etymology, names as its descendants, sorted; and what editors name as derived from it, as hashes of the words.
static unordered_map<uint64_t, vector<int>> heirs;
static unordered_map<uint32_t, vector<uint32_t>> derived;
/// The same as it is, for each language: a word, a tab and the others.
static map<string, vector<string>, less<>> named;
/// Words of the languages that are wanted, as the webs have them.
static unordered_map<int, string> folds;
static vector<Entry> entries;
static vector<Kind> kinds;
static vector<int> uses;
static vector<signed char> reached;
static map<string, vector<Line>, less<>> told, silent;
/// The lexemes of an old root by the names that templates have for them.
static unordered_map<int, unordered_map<uint32_t, int>> roots;
struct Affix {
    int from = 0;
    vector<int> up;
};
static unordered_map<int, Affix> affixes;

static int id(string_view lang, string_view word) {
    auto [i, fresh] = ids.emplace(string(lang) + "~" + string(word), names.size());
    if (fresh) names.push_back(i->first), of.emplace_back();
    return i->second;
}
static string_view lang(int node) { return string_view(names[node]).substr(0, names[node].find('~')); }
static string_view word(int node) { return string_view(names[node]).substr(names[node].find('~') + 1); }

/// The lines of a packed file, cut at tabs.
template <class F>
static void lines(const string& path, F&& f) {
    FILE* in = popen(("gzip -dc '" + path + "'").c_str(), "r");
    char* line = nullptr;
    size_t room = 0;
    for (ssize_t n; (n = getline(&line, &room, in)) > 0;) f(split(string_view(line, n - 1), '\t'));
    free(line);
    pclose(in);
}

static uint32_t hashed(string_view s) {
    uint32_t h = 2166136261u;
    for (unsigned char c : s) h = (h ^ c) * 16777619u;
    return s.empty() ? 0 : h | 1;
}
static vector<uint32_t> hashes(string_view s, char at) {
    vector<uint32_t> out;
    if (!s.empty())
        for (auto w : split(s, at)) out.push_back(hashed(w));
    return out;
}
static short short_of(string_view s) { return s.empty() ? 0 : atoi(string(s).c_str()); }
static uint32_t editors_key(string_view l, string_view fold, int number, string_view pos) {
    return hashed(string(l) + "~" + string(fold) + "~" + to_string(number) + "~" + string(pos));
}

/// How many letters a word has, or -1 if its script does not write each sound with one: all but Latin, Greek and Cyrillic.
static int letters(string_view w) {
    int n = 0;
    for (size_t i = 0; i < w.size();) {
        const unsigned char c = w[i];
        const int more = c < 0x80 ? 0 : c < 0xE0 ? 1 : c < 0xF0 ? 2 : 3;
        uint32_t x = more ? c & (0x3F >> more) : c;
        for (int k = 1; k <= more && i + k < w.size(); k++) x = x << 6 | (w[i + k] & 0x3F);
        i += more + 1;
        if (x >= 0x300 && x < 0x370) continue;  // a mark
        if (x >= 0x530 && !(x >= 0x1E00 && x < 0x2000)) return -1;
        n += x >= 0x80 || isalpha(x);
    }
    return n;
}
/// Whether a word is much longer than all that it is said to be made of, as "odorífico" from "odor" and "astronyme" from "ἀστήρ": then only a part of it is
/// told of. Ancestors of one language are added up, for they may be parts of the word.
static bool half_told(string_view word, const vector<array<string_view, 3>>& from) {
    map<string_view, int> chains;
    int parts = 0;
    for (auto& [kind, lang, w] : from) {
        const int n = letters(w);
        if (n < 0 || kind == "r" || lang.ends_with("-pro")) return false;
        (kind == "i" || kind == "c" ? chains[lang] : parts) += n;
    }
    int have = 0;
    for (auto& c : chains) have = max(have, c.second);
    return letters(word) > 1.5 * (have + parts) + 1;
}

/// The parents that a line names.
static void add_parents(Entry& e, string_view up) {
    const bool form = !e.up.empty();
    vector<array<string_view, 3>> from;
    for (auto p : split(up, '|')) {
        const auto x = split(p, '~');
        if (x.size() < 3) continue;
        if (x[2] == "?" || x[2] == "+") {
            (x[2] == "?" ? e.open : e.gap) = true;
            continue;
        }
        const int to = id(x[1], x[2]);
        Parent parent{x[0][0], YES, to, to, 0, 0, {}};
        if (x.size() > 5) parent.name = hashed(x[3]), parent.gloss = hashes(x[4], ' '), parent.marked = hashed(x[5]);
        e.up.push_back(std::move(parent));
        from.push_back({x[0], x[1], x[2]});
    }
    if (!form && !from.empty() && half_told(word(e.node), from)) e.open = true;
}
/// What the German and the French Wiktionary say of words of which the English one says nothing, see native.py. Where the English one has an affix for a part
/// that the others call a word, as -voll and über-, it is one here too.
static void native(const string& folder, const Set& wanted) {
    vector<string> paths;
    if (filesystem::exists(folder + "/native"))
        for (auto& f : filesystem::directory_iterator(folder + "/native")) paths.push_back(f.path());
    sort(paths.begin(), paths.end());
    if (paths.empty()) return;
    unordered_map<int, int> as_affix, as_word;
    for (auto& e : entries)
        for (auto& p : e.up)
            if (p.kind == 'x' || p.kind == 'a') (p.kind == 'x' ? as_affix : as_word)[p.named]++;
    const auto low = [](string_view w) {
        string s(w);
        if (!s.empty() && s[0] >= 'A' && s[0] <= 'Z') s[0] += 32;
        if (s.size() > 1 && s[0] == char(0xC3) && (unsigned char)s[1] >= 0x80 && (unsigned char)s[1] < 0x9F) s[1] += 32;
        return s;
    };
    unordered_map<int, bool> explained;
    unordered_set<int> gone;
    size_t more = 0;
    for (auto& path : paths)
        lines(path, [&](const vector<string_view>& c) {
            const int node = id(c[0], c[1]);
            auto& mine = of[node];
            if (const auto [i, fresh] = explained.emplace(node, false); fresh) {
                i->second = any_of(mine.begin(), mine.end(), [](int k) { return !entries[k].mute && !entries[k].form(); });
                // Entries that say nothing give way, unless they are of several words.
                if (!i->second) erase_if(mine, [](int k) { return entries[k].mute && !entries[k].number; }) && (gone.insert(node), 1);
            }
            if (explained[node]) return;
            Entry e{string(c[3])};
            e.node = node;
            add_parents(e, c[4]);
            e.mute = e.spoken = e.up.empty();
            for (auto& p : e.up)
                if (p.kind == 'a' && lang(p.named) == c[0] && e.up.size() > 1) {
                    const string w = low(word(p.named));
                    const bool first = &p == &e.up[0];
                    const auto known = ids.find(string(c[0]) + "~" + (first ? w + "-" : "-" + w));
                    if (known != ids.end() && as_affix[known->second] >= 20 && as_affix[known->second] > as_word[p.named]) p.kind = 'x', p.node = p.named = known->second;
                }
            if (wanted.count(c[0])) folds.emplace(node, c[2]), (e.mute ? silent : told)[string(c[0])].push_back({node, int(entries.size()), string(c[2]), e.pos});
            mine.push_back(entries.size());
            entries.push_back(std::move(e)), more++;
        });
    for (auto& [l, all] : silent) erase_if(all, [&](auto& line) { return gone.count(line.node) && find(of[line.node].begin(), of[line.node].end(), line.entry) == of[line.node].end(); });
    cerr << more << " entries out of other editions\n";
}

static void read(const string& folder, const Set& wanted) {
    for (int part = 0; filesystem::exists(folder + "/raw/" + to_string(part) + ".gz"); part++)
        lines(folder + "/raw/" + to_string(part) + ".gz", [&](const vector<string_view>& c) {
            const string_view l = c[0];
            const int node = id(l, c[1]);
            Entry e{string(c[3])};
            e.node = node, e.number = short_of(c[6]), e.minor = c[7] == "1", e.names = hashes(c[8], ';'), e.gloss = hashes(c[9], ' '), e.marked = hashed(c[10]), e.translated = short_of(c[11]);
            bool main = false;
            for (auto w : split(c[5], '|'))
                if (!w.empty()) {
                    const int of = id(l, w.substr(1));
                    main = true;
                    if (of != node) e.up.push_back({w[0], YES, of, of, 0, 0, {}});
                }
            // A mere form of several words says nothing.
            if (c[4].empty() && !(main && c[1].find(' ') == c[1].npos)) e.up.clear();
            add_parents(e, c[4]);
            if (wanted.count(l)) folds.emplace(node, c[2]);
            e.mute = e.spoken = e.up.empty();
            e.up.shrink_to_fit();
            if (wanted.count(l)) (e.mute ? silent : told)[string(l)].push_back({node, int(entries.size()), string(c[2]), e.pos});
            of[node].push_back(entries.size());
            entries.push_back(std::move(e));
        });
    lines(folder + "/silent.gz", [&](const vector<string_view>& c) {
        const bool mine = wanted.count(c[0]) && c[1].find(' ') == c[1].npos;
        // Elsewhere they only tell that there are several words.
        const auto i = ids.find(string(c[0]) + "~" + string(c[1]));
        if (!mine && (c[4].empty() || i == ids.end())) return;
        Entry e{string(c[2])};
        e.node = id(c[0], c[1]), e.mute = true, e.number = short_of(c[4]), e.minor = c[5] == "1";
        if (mine) folds.emplace(e.node, c[3]);
        if (mine) silent[string(c[0])].push_back({e.node, int(entries.size()), string(c[3]), string(c[2])});
        of[e.node].push_back(entries.size());
        entries.push_back(std::move(e));
    });
    native(folder, wanted);
    for (int part = 0; filesystem::exists(folder + "/raw/heirs." + to_string(part) + ".gz"); part++)
        lines(folder + "/raw/heirs." + to_string(part) + ".gz", [&](const vector<string_view>& c) {
            const auto i = ids.find(string(c[0]) + "~" + string(c[1]));
            if (i == ids.end()) return;
            auto& all = heirs[uint64_t(i->second) << 16 | short_of(c[2])];
            for (auto w : split(c[3], '|'))
                if (auto j = ids.find(string(w)); j != ids.end()) all.push_back(j->second);
        });
    for (auto& [_, all] : heirs) sort(all.begin(), all.end());
    for (auto& f : filesystem::directory_iterator(folder))
        if (const string name = f.path().filename(); name.starts_with("editors.") && name.ends_with(".tsv")) {
            ifstream in(f.path());
            for (string line; getline(in, line);) {
                const auto c = split(line, '\t');
                if (c.size() != 5 || !wanted.count(c[0])) continue;
                const bool ours = !name.starts_with("editors.else.");
                named[string(c[0])].push_back((ours ? "R\t" : "Q\t") + string(c[1]) + '\t' + string(c[4]));
                if (!ours) continue;
                for (auto w : split(c[4], '|')) derived[editors_key(c[0], c[1], short_of(c[3]), c[2])].push_back(hashed(w));
            }
        }
    for (auto& [_, all] : derived) sort(all.begin(), all.end());
    // A word of English that the texts of many languages name as a parent is a word of the text: "dialectal", "nominal", "Sanskrit".
    unordered_map<string_view, Set> said;
    for (auto& e : entries)
        for (auto& p : e.up)
            if (p.kind == 't') said[word(p.named)].emplace(lang(p.named));
    erase_if(said, [](auto& w) { return w.second.size() < (isupper((unsigned char)w.first[0]) ? 3u : 5u) || !ids.count("en~" + string(w.first)); });
    for (auto& e : entries)
        if (erase_if(e.up, [&](auto& p) { return p.kind == 't' && said.count(word(p.named)); }) && e.up.empty()) e.open = e.mute = true;
    for (size_t i = 0; i < names.size(); i++) {
        const string_view l = lang(i), w = word(i);
        bool before = false, after = false;
        for (string_view dash : {"-", "־", "ـ"}) before |= w.starts_with(dash), after |= w.ends_with(dash);
        // Roots of Indo-European are written with one behind.
        kinds.push_back({OLD.count(l) > 0, before || (after && l != "ine-pro"), wanted.count(l) > 0, l.ends_with("-pro") && l != "gmw-pro", l == "la" || l == "grc"});
    }
}

static int plain(int node) {
    const auto i = written_as.find(node);
    return i == written_as.end() ? node : i->second;
}
static int lexeme_of(int node, vector<int> some) {
    const int fresh = names.size();
    names.push_back(names[node]), kinds.push_back(kinds[node]);
    for (int k : some) entries[k].node = fresh;
    of.push_back(std::move(some));
    split_into[node].push_back(fresh), written_as[fresh] = node;
    return fresh;
}
/// Words that are written alike but have several etymologies become several words, each with its own entries. Signs and affixes stay what they are.
static void part() {
    const int all = names.size();
    // Several roots of Indo-European are *men-, and templates say "think" or "small". A name that few of them have is an error.
    unordered_map<int, pair<int, map<uint32_t, int>>> called;
    for (auto& e : entries)
        for (auto& p : e.up)
            if (p.kind == 'r' && kinds[p.named].old) {
                auto& c = called[p.named];
                c.first++;
                if (p.name) c.second[p.name]++;
            }
    for (auto& [node, c] : called) {
        erase_if(c.second, [&](auto& n) { return n.second < 5 || n.second * 300 < c.first; });
        if (c.second.size() < 2) continue;
        map<short, vector<int>> rest;
        for (int k : of[node])
            if (none_of(entries[k].names.begin(), entries[k].names.end(), [&](uint32_t n) { return c.second.count(n); })) rest[entries[k].number].push_back(k);
        for (auto& [name, _] : c.second) {
            vector<int> some;
            for (int k : of[node])
                if (find(entries[k].names.begin(), entries[k].names.end(), name) != entries[k].names.end()) some.push_back(k);
            roots[node][name] = lexeme_of(node, some);
        }
        for (auto& [_, some] : rest) lexeme_of(node, some);
    }
    for (int node = 0; node < all; node++) {
        if (split_into.count(node)) continue;
        if (of[node].size() < 2 || kinds[node].affix || lang(node) == "zh") continue;
        // Two that have no number but name other parents, or of which one has a text that names none, are two as well: "Mehr", more, and "Mehr", a carrot.
        map<pair<short, int>, vector<int>> by;
        map<short, vector<vector<int>>> groups;
        for (int k : of[node]) {
            auto& g = groups[entries[k].number];
            vector<int> up;
            for (auto& p : entries[k].up)
                if (!p.formed()) up.push_back(p.named);
            size_t i = 0;
            if (!up.empty())
                while (i < g.size() && !g[i].empty() && none_of(up.begin(), up.end(), [&](int x) { return find(g[i].begin(), g[i].end(), x) != g[i].end(); })) i++;
            else if (entries[k].mute && entries[k].spoken) up = {-1}, i = find(g.begin(), g.end(), up) - g.begin();
            if (i >= g.size()) g.push_back(up), i = g.size() - 1;
            else if (g[i] != up) g[i].insert(g[i].end(), up.begin(), up.end());
            by[{entries[k].number, i}].push_back(k);
        }
        if (by.size() < 2) continue;
        for (auto& [_, some] : by) lexeme_of(node, some);
    }
    // A word of English without translations beside one that has many.
    unordered_map<string, pair<int, unordered_map<int, int>>> often;
    for (auto& e : entries)
        if (lang(e.node) == "en")
            if (auto i = folds.find(plain(e.node)); i != folds.end()) {
                auto& o = often[i->second];
                o.second[e.node] += e.translated;
                o.first = max(o.first, o.second[e.node]);
            }
    for (auto& e : entries)
        if (lang(e.node) == "en")
            if (auto i = folds.find(plain(e.node)); i != folds.end())
                if (auto& o = often[i->second]; o.first >= 20 && o.second[e.node] * 20 < o.first) e.minor = true;
    for (auto* of_all : {&told, &silent})
        for (auto& [_, lines] : *of_all)
            for (auto& l : lines) l.node = entries[l.entry].node;
}

static bool has(const vector<int>& sorted, int x) { return binary_search(sorted.begin(), sorted.end(), x); }
/// The entries of a word that its descendants mean: "manis", good, and not the "manis" that is a form of "manus".
static vector<int> meant(int node) {
    vector<int> out;
    for (int k : of[node])
        if (entries[k].mute || !entries[k].form()) out.push_back(k);
    return out.empty() ? of[node] : out;
}
/// Words that an entry states, as they are written, with those of the words that it is a form of.
static void states(const Entry& e, int but, vector<int>& out, bool deeper = true) {
    for (auto& p : e.up) {
        // Of old roots that are written alike only the one with the name tells something.
        if (p.named != but && p.kind != 'x' && !kinds[p.named].affix)
            if (!roots.count(p.named)) out.push_back(p.named);
            else if (p.kind == 'r' && p.name && p.node != p.named) out.push_back(p.node);
        if (p.formed() && deeper && p.sure == YES)
            for (int k : meant(p.node)) states(entries[k], but, out, false);
    }
}
/// Which of the words that are written alike an entry means by its parent: by the name of its etymology, by descendants and derived words that it names, by
/// ancestors that both state, by the marks and by the meaning. The part of speech alone makes it only likely.
struct Evidence {
    int lexeme, points = 0;
    bool pos = false;
};
static vector<Evidence> weigh(const Entry& e, const Parent& p, const vector<int>& among) {
    vector<int> own;
    states(e, p.named, own);
    sort(own.begin(), own.end()), own.erase(unique(own.begin(), own.end()), own.end());
    const int written = plain(e.node);
    const auto fold = folds.find(p.named), mine = folds.find(written);
    const bool same_language = fold != folds.end() && mine != folds.end() && lang(written) == lang(p.named);
    vector<Evidence> out;
    for (int lexeme : among) {
        Evidence v{lexeme};
        vector<int> near, far;
        bool name = false;
        int gloss = 0;
        set<short> numbers;
        for (int k : of[lexeme]) {
            const Entry& t = entries[k];
            states(t, p.named, near);
            name |= p.name && find(t.names.begin(), t.names.end(), p.name) != t.names.end();
            int same = 0;
            for (auto g : p.formed() ? e.gloss : p.gloss) same += find(t.gloss.begin(), t.gloss.end(), g) != t.gloss.end();
            gloss = max(gloss, same);
            v.pos |= t.pos == e.pos;
            numbers.insert(t.number);
            if (same_language)
                if (auto d = derived.find(editors_key(lang(lexeme), fold->second, t.number, t.pos)); d != derived.end()) v.points += 8 * binary_search(d->second.begin(), d->second.end(), hashed(mine->second));
        }
        for (size_t i = 0, all = near.size(); i < all; i++)
            for (int k : meant(near[i])) states(entries[k], p.named, far, false);
        sort(near.begin(), near.end()), sort(far.begin(), far.end());
        for (int s : own) v.points += has(near, s) ? 4 : has(far, s) ? 2 : 0;
        for (short n : numbers)
            if (auto h = heirs.find(uint64_t(p.named) << 16 | n); h != heirs.end()) {
                v.points += 10 * has(h->second, written);
                for (int s : own) v.points += 3 * has(h->second, s);
            }
        v.points += 20 * name + (gloss > 1 ? 4 : 3 * gloss);
        if (p.marked || any_of(among.begin(), among.end(), [&](int l) { return any_of(of[l].begin(), of[l].end(), [](int k) { return entries[k].marked; }); })) {
            bool same = false, other = false;
            for (int k : of[lexeme]) (entries[k].marked == p.marked ? same : other) = true;
            if (same && !other) v.points += p.marked ? 4 : 1;
        }
        out.push_back(v);
    }
    return out;
}
static string bones(string_view s);
/// Parents of an entry, or those of the word that it is a form of.
static void chain(const Entry& e, vector<const Parent*>& out, bool deeper = true) {
    for (auto& p : e.up) {
        if (p.kind == 'i' || p.kind == 'c' || (p.kind == 'r' && (p.name || !roots.count(p.named)))) out.push_back(&p);
        if (p.formed() && deeper && p.sure == YES)
            for (int k : meant(p.node)) chain(entries[k], out, false);
    }
}
static string skeleton(string_view s);
/// Whether the one has all letters of the other in their order, as *steh2- and *steh2t-.
static bool within(const string& a, const string& b) {
    const string &little = a.size() < b.size() ? a : b, &big = a.size() < b.size() ? b : a;
    size_t i = 0;
    for (char c : big) i += i < little.size() && little[i] == c;
    return i == little.size();
}
static bool has_entry(int node) {
    return any_of(of[node].begin(), of[node].end(), [](int k) { return entries[k].mute || !entries[k].form(); });
}
/// Whether two chains of ancestors are of different words: they name words of one language, and always different ones. Two that have entries of their own
/// are different; else it is a matter of their consonants. 1 they are, -1 they name the same, 0 nothing is known.
static int apart(const vector<const Parent*>& one, const vector<const Parent*>& other, int but) {
    bool any = false;
    for (auto* a : one) {
        if (a->named == but) continue;
        for (auto* b : other) {
            if (b->named == but) continue;
            if (a->kind == 'r' || b->kind == 'r') {
                if (a->kind != b->kind) continue;
                // *men- "think" and *men- "small", or roots with other consonants
                if (a->node == b->node) return -1;
                any |= a->named == b->named || !within(skeleton(word(a->named)), skeleton(word(b->named)));
                continue;
            }
            if (a->named == b->named) return -1;
            if (lang(a->named) != lang(b->named) || lang(a->named) == lang(but)) continue;
            if (!(has_entry(a->named) && has_entry(b->named)) && bones(word(a->named)) == bones(word(b->named))) continue;
            // Two words of one older word or root may well be meant for one another.
            vector<int> x, y;
            for (int k : of[a->named]) states(entries[k], but, x);
            for (int k : of[b->named]) states(entries[k], but, y);
            if (any_of(x.begin(), x.end(), [&](int n) { return n == b->named || find(y.begin(), y.end(), n) != y.end(); }) || find(y.begin(), y.end(), a->named) != y.end()) return 0;
            any = true;
        }
    }
    return any;
}
/// Whether an entry and a word that looks like its parent come from different words of one older language: English "sweat" has the Old English "swat" behind
/// the Middle English "swete", and the entry of that has "swete".
static bool against(const Entry& e, const Parent& p, int lexeme) {
    vector<const Parent*> one, other;
    chain(e, one);
    for (int k : meant(lexeme)) chain(entries[k], other);
    return apart(one, other, p.named) > 0;
}
/// Whether an entry names older ancestors behind a parent, and the parent has others, though none that are against it: then it may be another word too.
static bool doubtful(const Entry& e, const Parent& p, int lexeme) {
    bool behind = false, older = false, marked = false, same = false;
    for (auto& a : e.up) older |= behind && (a.kind == 'i' || a.kind == 'c') && lang(a.named) != lang(p.named) && lang(a.named) != lang(e.node), behind |= &a == &p;
    vector<const Parent*> other;
    for (int k : meant(lexeme)) chain(entries[k], other), marked = true, same |= entries[k].marked == p.marked;
    if (other.empty()) return false;
    return older || (p.marked && marked && !same);
}
/// Which words the parents of an entry are: first old roots that have a name, then those that it is a form of, then all others.
static void choose(Entry& e, int round) {
    for (auto& p : e.up) {
        if (p.kind == 'x') continue;
        const auto r = roots.find(p.named);
        const auto called = r != roots.end() && p.name ? r->second.find(p.name) : unordered_map<uint32_t, int>::iterator{};
        const bool by_name = r != roots.end() && p.name && called != r->second.end();
        if (round != (by_name ? 0 : p.formed() ? 1 : 2)) continue;
        if (by_name) {
            p.node = called->second;
            continue;
        }
        const auto s = split_into.find(p.named);
        vector<int> among = s == split_into.end() ? vector<int>{p.named} : s->second;
        // A verb from the noun that is written like it, and a word from no form of itself: Spanish "incrementar" from "incremento", growth.
        if (plain(e.node) == p.named) erase(among, e.node);
        if (!p.formed() && among.size() > 1)
            erase_if(among, [&](int l) { return !of[l].empty() && all_of(of[l].begin(), of[l].end(), [&](int k) { return !entries[k].mute && entries[k].form() && any_of(entries[k].up.begin(), entries[k].up.end(), [&](auto& u) { return u.named == plain(e.node); }); }); });
        if (among.empty()) continue;
        const auto all = weigh(e, p, among);
        int most = 0, least = 1 << 30;
        for (auto& v : all) most = max(most, v.points), least = min(least, v.points);
        vector<int> first, as_pos;
        for (auto& v : all)
            if (v.points == most) {
                first.push_back(v.lexeme);
                if (v.pos) as_pos.push_back(v.lexeme);
            }
        if (all.size() == 1) p.node = among[0];
        else if (first.size() == 1) p.node = first[0], p.sure = most > least + 1 ? YES : LIKELY;
        else if (as_pos.size() == 1) p.node = as_pos[0], p.sure = most > least + 1 || p.formed() ? YES : LIKELY;
        else p.sure = NO;
        if (most == 0 && (p.kind == 'i' || p.kind == 'c') && p.sure != NO) p.sure = against(e, p, p.node) ? ANOTHER : p.sure == YES && doubtful(e, p, p.node) ? NO : p.sure;
        if (most == 0 && (p.kind == 'i' || p.kind == 'c') && p.sure == NO && all_of(first.begin(), first.end(), [&](int l) { return against(e, p, l); })) p.sure = ANOTHER;
    }
}
template <class F>
static void threaded(size_t n, size_t step, F&& f) {
    atomic<size_t> next{0};
    vector<thread> threads;
    for (unsigned i = 0; i < max(1u, thread::hardware_concurrency()); i++)
        threads.emplace_back([&] {
            for (size_t from; (from = next.fetch_add(step)) < n;)
                for (size_t i = from; i < min(n, from + step); i++) f(i);
        });
    for (auto& t : threads) t.join();
}

/// Words that have no entry, or one that says nothing of its origin: those who name them as a parent tell whether they are several. Middle High German "bunt"
/// is the parent of German "bunt", which goes on to Latin "punctus", and of "Bund", which goes on to *bundą.
static void unlisted() {
    struct Ref {
        int named, entry, up;
    };
    vector<Ref> all;
    for (int i = 0; i < int(entries.size()); i++)
        for (int j = 0; j < int(entries[i].up.size()); j++) {
            const Parent& p = entries[i].up[j];
            if ((p.kind == 'i' || p.kind == 'c') && p.sure == YES && p.node == p.named && !kinds[p.named].affix && !kinds[p.named].old && lang(p.named) != "zh" && lang(p.named) != lang(entries[i].node) &&
                all_of(of[p.named].begin(), of[p.named].end(), [](int k) { return entries[k].mute; }))
                all.push_back({p.named, i, j});
        }
    sort(all.begin(), all.end(), [](auto& a, auto& b) { return tie(a.named, a.entry, a.up) < tie(b.named, b.entry, b.up); });
    size_t several = 0;
    for (size_t from = 0, to; from < all.size(); from = to) {
        for (to = from; to < all.size() && all[to].named == all[from].named;) to++;
        if (to - from < 2 || to - from > 400) continue;
        const int named = all[from].named;
        vector<vector<const Parent*>> chains(to - from);
        for (size_t i = from; i < to; i++) chain(entries[all[i].entry], chains[i - from]);
        // Groups of those who name the same.
        vector<int> group(chains.size());
        for (size_t i = 0; i < group.size(); i++) group[i] = i;
        const auto root = [&](int x) {
            while (group[x] != x) x = group[x];
            return x;
        };
        vector<vector<int>> how(chains.size(), vector<int>(chains.size()));
        for (size_t i = 0; i < chains.size(); i++)
            for (size_t j = 0; j < i; j++)
                if ((how[i][j] = how[j][i] = apart(chains[i], chains[j], named)) < 0) group[root(i)] = root(j);
        // Two groups are two words if no member of one may be of the other. All else is one word.
        for (size_t i = 0; i < chains.size(); i++)
            for (size_t j = 0; j < i; j++)
                if (!how[i][j] && root(i) != root(j)) {
                    bool against = false;
                    for (size_t a = 0; a < chains.size() && !against; a++)
                        for (size_t b = 0; b < a && !against; b++) against = how[a][b] > 0 && ((root(a) == root(i) && root(b) == root(j)) || (root(a) == root(j) && root(b) == root(i)));
                    if (!against) group[root(i)] = root(j);
                }
        map<int, int> lexemes;
        for (size_t i = 0; i < group.size(); i++) lexemes[root(i)] = 0;
        if (lexemes.size() < 2) continue;
        several++;
        for (auto& [_, node] : lexemes) node = lexeme_of(named, {});
        for (size_t i = from; i < to; i++) entries[all[i].entry].up[all[i].up].node = lexemes[root(i - from)];
    }
    cerr << several << " words without an origin of their own are several\n";
}

static bool weak(int node) {
    return !of[node].empty() && all_of(of[node].begin(), of[node].end(), [](int k) { return !entries[k].mute && WEAK.count(entries[k].pos); });
}
/// Old roots that a word has through its affixes: templates name the one of -alis with "individualis".
static void borrowed(const Entry& e, set<int>& out, int depth) {
    for (auto& p : e.up) {
        if (p.kind == 'x' || kinds[p.node].affix) {
            if (const auto a = affixes.find(p.node); a != affixes.end())
                for (int x : a->second.up)
                    if (kinds[x].old) out.insert(plain(x));
        } else if (depth < 12 && p.kind != 'r' && p.sure != ANOTHER && !kinds[p.node].old) {
            for (int k : meant(p.node))
                if (!entries[k].mute) borrowed(entries[k], out, depth + 1);
        }
    }
}
static bool speechless(int node) {
    return all_of(of[node].begin(), of[node].end(), [](int k) { return entries[k].mute; });
}
static int followed(int node, int depth);
/// Whether everything that a word is made of is followed to its end: 2 to an old root, 1 to a branch of a family, 0 not.
static int followed(const Entry& e, int depth) {
    if (e.open) return 0;
    // Parts of an ancestor are followed by way of its own entry.
    if (e.gap)
        if (const auto p = find_if(e.up.begin(), e.up.end(), [](auto& p) { return p.kind == 'i' || p.kind == 'c'; }); p != e.up.end() && speechless(p->node)) return 0;
    int chain = 0, parts = 3;
    bool made = false;
    set<int> of_affixes;
    if (any_of(e.up.begin(), e.up.end(), [](auto& p) { return p.kind == 'r'; })) borrowed(e, of_affixes, 0);
    for (auto& p : e.up) {
        const auto [kind, node] = pair(p.kind, p.node);
        const Kind& k = kinds[node];
        if (p.sure == ANOTHER) continue;
        // An affix that nobody explains and that few words have, such as -kunft or -haltig, may well be a word.
        if (kind != 't' && k.affix && uses[node] < MANY && (of[node].empty() || (speechless(node) && word(node).size() > 3))) return 0;
        if (kind == 'r') {
            if (!of_affixes.count(plain(node))) chain = 2;
        } else if (kind == 'a' || kind == 't') {
            made |= kind == 'a' || !of[node].empty();
            if (kind == 'a' ? !k.affix && !weak(node) : !of[node].empty()) parts = min(parts, followed(node, depth + 1));
        } else if (kind != 'x' && !k.affix && !weak(node)) {
            chain = max(chain, followed(node, depth + 1));
        }
    }
    return !made ? chain : parts < 3 ? parts : 0;
}
static int followed(int node, int depth) {
    if (kinds[node].old) return 2;
    if (reached[node] >= 0) return reached[node];
    if (depth > 30) return 0;
    reached[node] = 0;
    int best = 0;
    for (int k : meant(node))
        if (!entries[k].mute) best = max(best, followed(entries[k], depth));
    return reached[node] = best ? best : kinds[node].branch && speechless(node);
}

/// All that a word comes from, for what an affix may be: by way of its affixes too, or not.
static unordered_set<int> behind(vector<int> todo, bool affixes_too) {
    unordered_set<int> seen;
    while (!todo.empty() && seen.size() < 200) {
        const int x = todo.back();
        todo.pop_back();
        if (!seen.insert(x).second) continue;
        for (int k : meant(x))
            if (!entries[k].mute)
                for (auto& p : entries[k].up)
                    if (!p.formed() && p.sure != ANOTHER && (affixes_too || (p.kind != 'x' && !kinds[p.node].affix))) todo.push_back(p.node);
    }
    return seen;
}
/// What affixes come from: -logy has a Greek word in it. Many are words that editors write with a hyphen: "höchst-" and "-kunde" say nothing of an origin,
/// but there are "höchst" and "Kunde", and "fest-" comes from the same word as "fest". Who has one of these is no stranger to who has the word. But what a
/// hundredth of all affixes is, or is written like a preposition, is nothing but an affix, as "an-" and "-in".
static void explain() {
    const auto side = [](string_view w) { return w.starts_with("-") ? w.ends_with("-") ? ' ' : '<' : '>'; };
    const auto bare = [](int a) {
        if (const auto f = folds.find(a); f != folds.end()) return f->second;
        string_view w = word(a);
        while (w.starts_with("-")) w.remove_prefix(1);
        while (w.ends_with("-")) w.remove_suffix(1);
        return string(w);
    };
    map<string, int, less<>> all;
    vector<int> some;
    for (int a = 0; a < int(names.size()); a++)
        if (kinds[a].affix && uses[a] && (kinds[a].wanted || kinds[a].classic)) all[string(lang(a))] += uses[a], some.push_back(a);
    // How many languages say that the affix is a word of Greek or Latin, or that it is none, and the one that says it with most words.
    struct Known {
        int yes = 0, no = 0, best = -1;
    };
    unordered_map<string, Known> elsewhere;
    for (int a : some) {
        if (of[a].empty()) continue;
        Affix& affix = affixes[a];
        auto seen = behind({a}, true);
        for (int x : seen)
            for (int k : meant(x))
                if (!entries[k].mute && x != a && !kinds[x].affix && FULL.count(entries[k].pos)) affix.from |= kinds[x].classic | (lang(x) == lang(a)) << 1;
        seen.erase(a);
        affix.up.assign(seen.begin(), seen.end());
        if (affix.up.empty()) continue;
        auto& k = elsewhere[side(word(a)) + bare(a)];
        (affix.from & 1 ? k.yes : k.no)++;
        if (affix.from & 1 && (k.best < 0 || uses[a] > uses[k.best])) k.best = a;
    }
    unordered_map<string, vector<int>> words;
    unordered_set<string> small;
    for (auto* of_all : {&told, &silent})
        for (auto& [l, lines] : *of_all)
            for (auto& line : lines) {
                if (kinds[line.node].affix) continue;
                const string key = l + '\t' + line.fold;
                if (WEAK.count(line.pos)) small.insert(key);
                if ((!FULL.count(line.pos) && line.pos != "adv") || (!entries[line.entry].mute && entries[line.entry].form())) continue;
                if (auto& w = words[key]; find(w.begin(), w.end(), line.node) == w.end()) w.push_back(line.node);
            }
    // "fort-" is "fort" and no "Fort".
    const auto alike = [&](int a, vector<int> w) {
        string_view x = word(a);
        while (x.starts_with("-")) x.remove_prefix(1);
        while (x.ends_with("-")) x.remove_suffix(1);
        if (any_of(w.begin(), w.end(), [&](int k) { return word(k) == x; })) erase_if(w, [&](int k) { return word(k) != x; });
        return w;
    };
    for (int a : some) {
        const char where = side(word(a));
        if (where == ' ' || !kinds[a].wanted || uses[a] > max(5, all[string(lang(a))] / 100)) continue;
        Affix& affix = affixes[a];
        const string fold = bare(a), key = string(lang(a)) + '\t' + fold;
        const auto w = words.find(key);
        const bool open = affix.up.empty(), there = w != words.end() && !small.count(key);
        if (!open && (affix.from || !there)) continue;
        const auto seen = there ? behind(alike(a, w->second), false) : unordered_set<int>{};
        if (!open && none_of(affix.up.begin(), affix.up.end(), [&](int x) { return !kinds[x].old && seen.count(x); })) continue;
        if (open)
            if (const auto k = elsewhere.find(where + fold); k != elsewhere.end()) {
                if (k->second.yes > k->second.no) affix = affixes[k->second.best], affix.from = 1;
                else if (!there) continue;
            }
        // One of some letters that nobody explains, as "-haltig", may be a word too.
        if (!there && affix.up.empty() && fold.size() < 4) continue;
        if (there || affix.up.empty()) affix.from |= 2;
        unordered_set<int> up(affix.up.begin(), affix.up.end());
        up.insert(seen.begin(), seen.end());
        if (up.empty()) up.insert(a);
        affix.up.assign(up.begin(), up.end());
    }
}
/// Words that make no word of one root with another, as "gegen" in "dagegen", stand among the affixes, with 4: who shares them is no stranger.
static void small_parts() {
    for (auto& e : entries)
        for (auto& p : e.up)
            if (p.kind == 'a' && kinds[p.node].wanted && !kinds[p.node].affix && p.sure != ANOTHER && !affixes.count(p.node) && weak(p.node)) {
                const auto up = behind({p.node}, false);
                affixes[p.node] = {2 | 4, {up.begin(), up.end()}};
            }
}

/// Consonants of a word that nobody has written down, as letters without marks.
static string bones(string_view s) {
    static const map<string, char, less<>> PLAIN = {{"š", 's'}, {"ž", 'z'}, {"č", 'c'}, {"ć", 'c'}, {"ś", 's'}, {"ź", 'z'}, {"ļ", 'l'}, {"ľ", 'l'}, {"ň", 'n'}, {"ń", 'n'},
                                                    {"ř", 'r'}, {"ŕ", 'r'}, {"þ", 't'}, {"ð", 'd'}, {"ƀ", 'b'}, {"ɸ", 'f'}, {"ŋ", 'n'}, {"ǵ", 'g'}, {"ḱ", 'k'}};
    string out;
    while (!s.empty()) {
        const unsigned char c = s[0];
        const size_t n = c < 0x80 ? 1 : c < 0xe0 ? 2 : c < 0xf0 ? 3 : 4;
        char k = 0;
        if (n > 1) {
            if (auto i = PLAIN.find(s.substr(0, n)); i != PLAIN.end()) k = i->second;
        } else if (isalpha(c) && !strchr("aeiouyjwh", tolower(c))) {
            k = tolower(c);
        }
        if (k && !out.ends_with(k)) out += k;
        s.remove_prefix(min(n, s.size()));
    }
    return out;
}

static bool vowel_first(string_view s) {
    for (string_view v : {"a", "e", "i", "o", "u", "ě", "ę", "ǫ", "ъ", "ь", "ā", "ō", "ē", "ą", "æ", "ǣ", "é", "á", "ū", "ī", "ä", "ö", "ü", "ó", "ú", "í", "ǭ", "į", "ų", "à", "è", "ò", "ȳ"})
        if (s.starts_with(v)) return true;
    return false;
}

/// Consonants of an old root with what makes them other sounds, but without laryngeals: the same for *spreg- and *spereg-, *gʷel- and *gʷelH-.
/// The letters of a reconstructed word without their marks, as "jȗnъ" and "junoša" begin alike: each as one sign, and no more than 30.
static string letters_of(string_view s) {
    static const char LATIN[] =
        "aaaaaaaceeeeiiiidnooooo.ouuuuytsaaaaaaaceeeeiiiidnooooo.ouuuuytyaaaaaaccccccccddddeeeeeeeeeegggggggghhhhiiiiiiiiii..jjkk.llllll..llnnnnnn.nn"
        "oooooooorrrrrrsssssssstttt..uuuuuuuuuuuuwwyyyzzzzzz.b...............................oo.............uu............................aaiioouuuuu"
        "uuuuu.aaaaaa..ggkkoooo..j...gg..nnaaaaooaaaaeeeeiiiioooorrrruuuusstt..hh......aaeeooooooooyy...............b............";
    static const char MORE[] =
        "aabbbbbbccddddddddddeeeeeeeeeeffgghhhhhhhhhhiiiikkkkkkllllllllmmmmmmnnnnnnnnoooooooopppprrrrrrrrssssssssssttttttttuuuuuuuuuuvvvvwwwwwwwwwwxx"
        "xxyyzzzzzzhtwy....s.aaaaaaaaaaaaaaaaaaaaaaaaeeeeeeeeeeeeeeeeiiiioooooooooooooooooooooooouuuuuuuuuuuuuuyyyyyyyy......";
    string out;
    for (size_t i = 0; i < s.size() && out.size() < 30;) {
        const unsigned char c = s[i];
        const int n = c < 0x80 ? 0 : c < 0xE0 ? 1 : c < 0xF0 ? 2 : 3;
        uint32_t x = n ? c & (0x3F >> n) : c;
        for (int k = 1; k <= n && i + k < s.size(); k++) x = x << 6 | (s[i + k] & 0x3F);
        i += n + 1;
        const char b = x < 0x80 ? char(isalpha(x) ? tolower(x) : '.') : x >= 0xC0 && x < 0x250 ? LATIN[x - 0xC0] : x >= 0x1E00 && x < 0x1F00 ? MORE[x - 0x1E00] : x == 0x44A || x == 0x44C ? '1' : '.';
        if (b != '.') out += b;
    }
    return out;
}
static string skeleton(string_view s) {
    string out;
    for (size_t i = 0; i < s.size();) {
        const unsigned char c = s[i];
        const size_t n = c < 0x80 ? 1 : c < 0xe0 ? 2 : c < 0xf0 ? 3 : 4;
        const string_view x = s.substr(i, n);
        i += n;
        if (n == 1) {
            if (isalpha(c) && !strchr("aeoh", tolower(c))) out += c == 'i' ? 'y' : c == 'u' ? 'w' : char(tolower(c));
        } else if (x == "ʷ" || x == "ʰ" || x == "ḱ" || x == "ǵ") {
            out += x;
        } else if (x == "ī") {
            out += 'y';
        } else if (x == "ū") {
            out += 'w';
        }
    }
    return out;
}

/// What kind of reading an entry is: "f" a mere form, "p" a participle, "v" another spelling, "n" a name, "m" one that is not in common use.
static char kind_of(const Entry& e) {
    if (e.mute || !e.form()) return e.pos == "name" ? 'n' : e.minor ? 'm' : 0;
    for (char kind : {'p', 'v'})
        if (any_of(e.up.begin(), e.up.end(), [&](auto& p) { return p.kind == kind; })) return e.minor ? 'm' : kind;
    return 'f';
}

/// All that a word comes from.
static Word ancestors(const Line& line) {
    const Entry& e = entries[line.entry];
    Word out{line.fold, kind_of(e), line.node, followed(e, 0), {}, {}, {}, {}, {}, {}, {}};
    struct Step {
        const Parent* up;
        int depth;
        bool own;
    };
    // How far away each is, and whether it is inherited.
    unordered_map<int, pair<int, bool>> seen{{line.node, {0, true}}};
    set<int> affixed, written;
    vector<Step> todo;
    // Those that it comes from only if it is another one of the words that are written alike.
    vector<int> doubtful;
    for (auto& p : e.up) todo.push_back({&p, 1, p.kind != 'c'});
    while (!todo.empty() && seen.size() < 400) {
        const Step x = todo.back();
        todo.pop_back();
        const char kind = x.up->kind;
        const int node = x.up->node;
        if (x.up->sure == ANOTHER) continue;
        if (kind == 'x' || (kind != 'r' && kinds[node].affix)) {
            auto a = affixes.find(node);
            if (kinds[node].wanted || (a != affixes.end() && a->second.from & 1)) affixed.insert(node);
            continue;
        }
        if (kind == 'a' && weak(node) && affixes.count(node)) affixed.insert(node);
        if ((kind == 't' && of[node].empty()) || ((kind == 'a' || kind == 't') && weak(node))) continue;
        if (x.up->sure != YES) {
            written.insert(x.up->named), doubtful.push_back(x.up->named);
            continue;
        }
        if (written_as.count(node)) written.insert(x.up->named);
        const auto before = seen.find(node);
        if (before != seen.end() && (!x.own || before->second.second) && before->second.first <= x.depth) continue;
        if (before != seen.end()) before->second = {min(before->second.first, x.depth), before->second.second || x.own};
        else seen[node] = {x.depth, x.own};
        const auto own = meant(node);
        for (int k : own)
            for (auto& p : entries[k].up) todo.push_back({&p, x.depth + 1, x.own && p.kind != 'c'});
        // "individuum" says nothing of its origin, but is written like a form of "individuus".
        if (all_of(own.begin(), own.end(), [](int k) { return entries[k].mute; }))
            for (int k : of[node])
                if (!entries[k].mute)
                    for (auto& p : entries[k].up) doubtful.push_back(p.node);
    }
    // A word does not come from two words that are written alike: if one of them is sure, it is the one.
    erase_if(doubtful, [&](int node) {
        const auto i = split_into.find(node);
        return i != split_into.end() && any_of(i->second.begin(), i->second.end(), [&](int l) { return seen.count(l); });
    });
    unordered_set<int> perhaps;
    while (!doubtful.empty() && perhaps.size() < 200) {
        const int node = doubtful.back();
        doubtful.pop_back();
        if (seen.count(node) || !perhaps.insert(node).second) continue;
        if (auto i = split_into.find(node); i != split_into.end()) doubtful.insert(doubtful.end(), i->second.begin(), i->second.end());
        for (int k : meant(node))
            for (auto& p : entries[k].up)
                if (p.kind != 'x' && !kinds[p.node].affix && p.sure != ANOTHER && !(p.kind == 't' && of[p.node].empty()) && !((p.kind == 'a' || p.kind == 't') && weak(p.node))) doubtful.push_back(p.node);
    }
    if (seen.size() < 2 && perhaps.empty()) return out;
    if (!perhaps.empty()) out.followed = min(out.followed, 1);
    // With "a" before them if a vowel is the first sound, and "!" behind them if nobody says where it comes from: then all letters too, with "~" before them.
    const auto skeletons = [&](int node) {
        if (!kinds[node].branch || !out.followed) return;
        if (const string b = (vowel_first(word(node)) ? "a" : "") + bones(word(node)); !b.empty()) out.bones += (out.bones.empty() ? "" : ",") + b + (reached[node] < 2 ? "!" : "");
        if (const string b = reached[node] < 2 ? letters_of(word(node)) : ""; b.size() > 2) out.bones += (out.bones.empty() ? "~" : ",~") + b;
    };
    vector<tuple<int, int>> order;
    for (auto& s : seen) order.emplace_back(s.second.first, s.first);
    sort(order.begin(), order.end());
    for (auto [_, node] : order) {
        (kinds[node].old ? out.old : out.near).push_back(node);
        if (kinds[node].old && seen[node].second) out.inherited.insert(node);
        skeletons(node);
    }
    for (int node : perhaps) skeletons(node);
    out.affixes.assign(affixed.begin(), affixed.end());
    out.written.assign(written.begin(), written.end());
    out.perhaps.assign(perhaps.begin(), perhaps.end());
    sort(out.perhaps.begin(), out.perhaps.end());
    return out;
}

static string number(int x) {
    string s;
    do s += "0123456789abcdefghijklmnopqrstuvwxyz"[x % 36], x /= 36;
    while (x);
    return {s.rbegin(), s.rend()};
}
template <class T, class F>
static string joined(const T& all, F&& f) {
    string out;
    for (auto& x : all) out += (out.empty() ? "" : ",") + f(x);
    return out;
}

static void write_gold(const string& folder, const string& l) {
    vector<Word> all;
    auto add = [&](Word&& w) {
        // Words with spaces count only where syllables stand apart.
        if (!w.fold.empty() && (l == "vi" || w.fold.find(' ') == w.fold.npos)) all.push_back(std::move(w));
    };
    map<int, Set> explained;
    for (auto& line : told[l]) {
        const Entry& e = entries[line.entry];
        if (!e.form()) explained[plain(line.node)].insert(e.pos);
        if (NONE.count(e.pos)) continue;
        Word w = ancestors(line);
        if (w.near.size() + w.old.size() + w.perhaps.size() > 1) add(std::move(w));
        else if (!w.kind) w.kind = 'o', add(std::move(w));
    }
    // Entries that say nothing count if no other one of the same kind says something.
    set<int> done;
    for (auto& line : silent[l]) {
        const auto e = explained.find(plain(line.node));
        // "o" is a word of its own beside others that are written alike.
        const char kind = entries[line.entry].minor ? 'm' : written_as.count(line.node) && none_of(of[line.node].begin(), of[line.node].end(), [](int k) { return !entries[k].mute; }) ? 'o' : 0;
        if (!SILENT.count(line.pos) && (e == explained.end() || kind == 'o' || e->second.count(line.pos)) && done.insert(line.node).second) add({line.fold, kind, line.node, 0, {}, {}, {}, {}, {}, {}, {}});
    }
    // The most frequent ancestors get the smallest numbers.
    unordered_map<int, int> often, to;
    set<int> affixed;
    for (auto& w : all) {
        for (int k : w.near) often[k]++;
        for (int k : w.old) often[k]++;
        for (int k : w.written) often[k]++;
        for (int k : w.perhaps) often[k]++;
        affixed.insert(w.affixes.begin(), w.affixes.end());
    }
    const auto known = [&](int a) { return affixes.count(a) && !affixes[a].up.empty(); };
    for (int a : affixed)
        if (known(a)) {
            often[a] += 1000000;
            for (int k : affixes[a].up) often[k]++;
        }
    vector<pair<int, int>> order;
    for (auto& [node, n] : often) order.emplace_back(-n, node);
    sort(order.begin(), order.end());
    for (auto& o : order) to.emplace(o.second, to.size());
    for (int a : affixed) to.emplace(a, to.size());
    const auto of = [&](int k) { return number(to[k]); };

    ofstream out(folder + "/gold/" + l + ".gold");
    if (auto i = named.find(l); i != named.end())
        for (auto& line : i->second) out << line << '\n';
    for (int a : affixed)
        if (known(a)) out << "A\t" << of(a) << '\t' << affixes[a].from << '\t' << joined(affixes[a].up, [&](int k) { return of(k) + (kinds[k].classic && !kinds[k].affix ? "*" : ""); }) << '\n';
    for (auto& [node, _] : to)
        if (kinds[node].old && often[node] > 1)
            if (const string b = skeleton(word(node)); !b.empty()) out << "D\t" << of(node) << '\t' << b << '\t' << word(node) << (has_entry(plain(node)) ? "" : "?") << '\n';
    // One that only one word has tells nothing.
    for (auto& [node, _] : to) {
        if (lang(node) != l || (often[node] < 2 && !affixed.count(node))) continue;
        // hoofd- is hoofd.
        string_view w = word(node);
        for (string_view dash : {"-", "־", "ـ"}) {
            while (w.size() > dash.size() && w.starts_with(dash)) w.remove_prefix(dash.size());
            while (w.size() > dash.size() && w.ends_with(dash)) w.remove_suffix(dash.size());
        }
        out << "N\t" << of(node) << '\t' << w << '\n';
    }
    unordered_map<string, int> shared;
    unordered_set<string> said;
    vector<string> rows;
    for (auto& w : all) {
        vector<int> near;
        for (int k : w.near)
            if (k != w.node) near.push_back(to[k]);
        sort(near.begin(), near.end());
        string s = to_string(w.followed) + '\t' + joined(near, number) + '\t' + joined(w.old, [&](int k) { return (w.inherited.count(k) ? "!" : "") + of(k); }) + '\t' + joined(w.affixes, of);
        // What nobody else has tells nothing.
        erase_if(w.perhaps, [&](int k) { return often[k] < 2; });
        s += '\t' + w.bones + '\t' + joined(w.written, of) + '\t' + joined(w.perhaps, of);
        const auto [i, fresh] = shared.emplace(s, shared.size());
        if (fresh) out << "S\t" << s << '\n';
        const int written = plain(w.node);
        string row = "W\t" + w.fold + '\t' + (w.kind ? string(1, w.kind) : "") + '\t' + number(i->second) + '\t' + (often[w.node] > 1 ? of(w.node) : "") + '\t' + (written != w.node && often.count(written) ? of(written) : "");
        if (said.insert(row).second) rows.push_back(row);
    }
    for (auto& r : rows) out << r << '\n';
}

/// For words of different languages: ancestors have the same numbers everywhere. Of words that say nothing of an origin only those are there that are
/// written like one that does: with them it is not known which one is meant.
static void write_abroad(const string& folder, const string& l) {
    ofstream out(folder + "/abroad/" + l + ".anc");
    map<int, Set> explained;
    Set there;
    set<string> silent_ones;
    for (auto& line : told[l]) {
        const Entry& e = entries[line.entry];
        if (!e.form()) explained[plain(line.node)].insert(e.pos);
        if (NONE.count(e.pos) || line.fold.empty()) continue;
        const Word w = ancestors(line);
        if (w.near.size() + w.old.size() + w.perhaps.size() < 2) continue;
        there.insert(w.fold);
        out << w.fold << '\t' << (w.kind ? string(1, w.kind) : "") << '\t' << w.followed << '\t' << joined(w.near, number) << '\t'
            << joined(w.old, [&](int k) { return (w.inherited.count(k) ? "!" : "") + number(k); }) << '\t' << joined(w.perhaps, number) << '\n';
    }
    for (auto& line : silent[l]) {
        const auto e = explained.find(plain(line.node));
        if (!SILENT.count(line.pos) && !entries[line.entry].minor && there.count(line.fold) && (e == explained.end() || !e->second.count(line.pos)) && silent_ones.insert(line.fold).second)
            out << line.fold << "\t\t0\t" << number(line.node) << "\t\t\n";
    }
}

/// The words that an entry comes from, each with the number of times that something was made of something on the way there. None of them for what is
/// the same word in an older language: "produce" was "producere", and "production", once "productio", is made of that.
using Steps = unordered_map<int, int>;
/// Those of the words that were met before, for each thread. A word that comes from itself has none.
using Met = unordered_map<int, Steps>;
static void put(Steps& all, int x, int n) {
    if (auto [i, fresh] = all.emplace(x, n); !fresh) i->second = min(i->second, n);
}
static Steps steps(int node, const Entry& e, Met& met) {
    Steps all;
    struct Way {
        int node, more;
        const Steps* on;
    };
    vector<Way> ways;
    for (auto& p : e.up) {
        // Which one of several words is meant may not be known: then it is the word as it is written.
        const auto [kind, to] = pair(p.kind, p.sure == YES ? p.node : p.named);
        if (kind == 'x' || kind == 'r' || to == node || kinds[to].affix || p.sure == ANOTHER || (kind == 't' && of[to].empty())) continue;
        if (!met.count(to)) {
            met[to];
            Steps some;
            for (int k : meant(to))
                if (!entries[k].mute)
                    for (auto& [x, n] : steps(to, entries[k], met)) put(some, x, n);
            met[to] = std::move(some);
        }
        // An etymology names all words on the way back, "lectura" and then "lectus" behind "lecture".
        const bool before = any_of(ways.begin(), ways.end(), [&](auto& o) { return o.node != to && !o.more && lang(o.node) == lang(to); });
        ways.push_back({to, kind == 'a' || lang(to) == lang(node) || before, &met[to]});
    }
    for (auto& w : ways) {
        if (!w.more && any_of(ways.begin(), ways.end(), [&](auto& o) { return o.node != w.node && o.on->count(w.node) && o.on->at(w.node) > 0; })) continue;
        put(all, w.node, w.more);
        for (auto& [x, n] : *w.on)
            if (x != node) put(all, x, n + w.more);
    }
    return all;
}
static void write_made(const string& folder, const string& l) {
    struct Row {
        string fold;
        char kind;
        int followed;
        vector<int> same;
        vector<pair<int, int>> up;
    };
    vector<Row> rows;
    Met met;
    // Only what two rows have tells something.
    unordered_map<int, int> often, above;
    for (auto& line : told[l]) {
        const Entry& e = entries[line.entry];
        if (NONE.count(e.pos) || line.fold.empty()) continue;
        if (met.size() > 300000) met.clear();
        auto all = steps(line.node, e, met);
        all.erase(line.node);
        Row r{line.fold, kind_of(e), followed(e, 0), {line.node}, {}};
        for (auto& [x, n] : all)
            if (n) r.up.emplace_back(x, n);
            else r.same.push_back(x);
        sort(r.same.begin() + 1, r.same.end());
        if (const int written = plain(line.node); written != line.node) r.same.insert(r.same.begin() + 1, written);
        sort(r.up.begin(), r.up.end(), [](auto& a, auto& b) { return pair(a.second, a.first) < pair(b.second, b.first); });
        for (int x : r.same) often[x]++;
        for (auto& x : r.up) above[x.first]++;
        rows.push_back(std::move(r));
    }
    for (auto& line : silent[l])
        if (!SILENT.count(line.pos) && !line.fold.empty()) {
            rows.push_back({line.fold, 's', 0, {line.node}, {}}), often[line.node]++;
            if (const int written = plain(line.node); written != line.node) rows.back().same.push_back(written), often[written]++;
        }
    vector<pair<int, int>> order;
    for (auto& [x, n] : often)
        if (above.count(x) || n > 1) order.emplace_back(-n - above[x], x);
    sort(order.begin(), order.end());
    unordered_map<int, int> to;
    for (auto& o : order) to.emplace(o.second, to.size());
    const auto of = [&](int x) { return number(to[x]) + (kinds[x].old ? "!" : ""); };
    const auto alone = [&](int x) { return !to.count(x); };
    ofstream out(folder + "/made/" + l + ".tsv");
    for (auto& r : rows) {
        erase_if(r.same, alone);
        erase_if(r.up, [&](auto& x) { return alone(x.first); });
        out << r.fold << '\t' << (r.kind ? string(1, r.kind) : "") << '\t' << r.followed << '\t' << joined(r.same, of) << '\t'
            << joined(r.up, [&](auto& x) { return of(x.first) + ":" + to_string(x.second); }) << '\n';
    }
}

/// How sure it is which words are meant, by language and kind of parent; and single words, line by line.
static void tell_entry(const Entry& e, int deep, set<const Entry*>& met) {
    const string in(2 * deep, ' ');
    cout << in << names[e.node] << " #" << e.number << ' ' << e.pos << (e.minor ? " minor" : "") << (e.mute ? " says nothing" : "") << (e.open ? " open" : "") << '\n';
    if (!met.insert(&e).second || deep > 6) return;
    for (auto& p : e.up) {
        cout << in << "  " << p.kind << ' ' << names[p.named];
        if (split_into.count(p.named)) {
            cout << " of " << split_into[p.named].size() << ':';
            auto among = split_into[p.named];
            erase(among, e.node);
            for (auto& v : weigh(e, p, among)) cout << " #" << (of[v.lexeme].empty() ? -1 : entries[of[v.lexeme][0]].number) << '=' << v.points << (v.pos ? "p" : "");
        }
        cout << (p.sure == YES ? "" : p.sure == LIKELY ? " LIKELY" : p.sure == NO ? " NOT SURE" : " ANOTHER") << '\n';
        if (p.sure == YES && p.kind != 'x')
            for (int k : of[p.node]) tell_entry(entries[k], deep + 2, met);
    }
}
static void tell(const string& l, const vector<string>& some) {
    for (auto& w : some)
        if (auto i = ids.find(l + "~" + w); i != ids.end()) {
            set<const Entry*> met;
            for (int k : of[i->second]) tell_entry(entries[k], 0, met);
            cout << '\n';
        }
}
/// All that words come from, one line for each entry.
static void sets(const string& l, const vector<string>& some) {
    const auto all = [](auto& x, const Word* w = nullptr) {
        string out;
        for (int k : x) out += " " + (w && w->inherited.count(k) ? string("!") : "") + names[k] + (written_as.count(k) ? "#" + (of[k].empty() ? "?" : to_string(entries[of[k][0]].number)) : "");
        return out;
    };
    for (auto& f : some)
        for (auto& line : told[l]) {
            if (line.fold != f) continue;
            const Word w = ancestors(line);
            cout << f << ' ' << names[line.node] << '#' << entries[line.entry].number << ' ' << line.pos << ' ' << (w.kind ? w.kind : '-') << w.followed << " |" << all(w.near) << " | old" << all(w.old, &w) << " | written" << all(w.written) << " | perhaps" << all(w.perhaps) << '\n';
        }
}
/// For lines of a language and two words: what the words have in common, and whether editors name one under the other.
static void shared() {
    unordered_map<string, vector<const Line*>> by;
    for (auto& [l, all] : told)
        for (auto& line : all) by[l + "\t" + line.fold].push_back(&line);
    set<string, less<>> said;
    for (auto& [l, all] : named)
        for (auto& line : all) {
            const auto c = split(line, '\t');
            for (auto w : split(c[1], '|')) said.insert(l + "\t" + string(c[0]) + "\t" + string(w)), said.insert(l + "\t" + string(w) + "\t" + string(c[0]));
        }
    for (string row; getline(cin, row);) {
        const auto c = split(row, '\t');
        cout << c[0] << ' ' << c[1] << ' ' << c[2] << (said.count(row) ? " EDITORS" : "") << '\n';
        for (int i : {1, 2})
            for (auto* a : by[string(c[0]) + "\t" + string(c[i])]) {
                const Word x = ancestors(*a);
                cout << "  " << names[a->node] << '#' << entries[a->entry].number << ' ' << a->pos << ' ' << (x.kind ? x.kind : '-') << x.followed << " |";
                for (int k : x.near) cout << ' ' << names[k];
                cout << " | old";
                for (int k : x.old) cout << ' ' << (x.inherited.count(k) ? "!" : "") << names[k] + (written_as.count(k) ? "#" + to_string(k % 97) : "");
                if (!x.perhaps.empty()) cout << " | perhaps " << x.perhaps.size();
                cout << '\n';
            }
        for (auto* a : by[string(c[0]) + "\t" + string(c[1])])
            for (auto* b : by[string(c[0]) + "\t" + string(c[2])]) {
                const Word x = ancestors(*a), y = ancestors(*b);
                const auto text = [](const Line& l, const Word& w) { return names[l.node] + "#" + to_string(entries[l.entry].number) + " " + l.pos + " " + (w.kind ? w.kind : '-') + to_string(w.followed); };
                const string head = "    " + text(*a, x) + " ~ " + text(*b, y) + ":";
                string out;
                for (auto* m : {&x.near, &x.old})
                    for (int k : *m)
                        if (find(y.near.begin(), y.near.end(), k) != y.near.end() || find(y.old.begin(), y.old.end(), k) != y.old.end()) out += " " + names[k];
                for (int k : x.written)
                    if (k == plain(b->node) || k == b->node) out += " WRITTEN " + names[k];
                for (int k : y.written)
                    if (k == plain(a->node) || k == a->node) out += " WRITTEN " + names[k];
                if (!out.empty()) cout << head << out << '\n';
            }
    }
}
static void count(const Set& wanted) {
    map<pair<string, char>, array<size_t, 5>> all;
    for (auto& e : entries)
        for (auto& p : e.up) {
            if (p.kind == 'x') continue;
            const string l(lang(e.node));
            for (string key : {wanted.count(l) ? l : string("-"), string("all")}) {
                auto& n = all[{key, p.kind}];
                n[0]++;
                if (split_into.count(p.named) || p.sure == ANOTHER) n[1 + p.sure]++;
            }
        }
    cout << "language kind parents | several words: sure likely not another\n";
    for (auto& [k, n] : all)
        if (n[0] > 2000) cout << k.first << ' ' << k.second << ' ' << n[0] << " | " << n[1] << ' ' << n[2] << ' ' << n[3] << ' ' << n[4] << '\n';
}

int main(int n, char** v) {
    const string more = n >= 4 ? v[3] : "";
    const bool abroad = more == "abroad", made = more == "made";
    if (n != 3 && !abroad && !made && more != "tell" && more != "count" && more != "sets" && more != "shared") return cerr << "origins <folder> <languages> [abroad|made|count|tell <words>|sets <folds>|shared]\n", 2;
    const string folder = v[1];
    Set wanted;
    for (auto l : split(v[2], ',')) wanted.emplace(l);
    read(folder, wanted);
    cerr << names.size() << " words, " << entries.size() << " entries\n";
    part();
    for (int round = 0; round < 3; round++) threaded(entries.size(), 4096, [&](size_t i) { choose(entries[i], round); });
    unlisted();
    uses.assign(names.size(), 0);
    for (auto& e : entries)
        for (auto& p : e.up) uses[p.node]++;
    explain(), small_parts();
    reached.assign(names.size(), -1);
    for (auto& [_, all] : told)
        for (auto& line : all) followed(line.node, 0);
    for (int i = 0; i < int(names.size()); i++)
        if (kinds[i].branch) followed(i, 0);
    if (more == "tell") return tell(v[2], vector<string>(v + 4, v + n)), 0;
    if (more == "sets") return sets(v[2], vector<string>(v + 4, v + n)), 0;
    if (more == "shared") return shared(), 0;
    if (more == "count") return count(wanted), 0;
    filesystem::create_directories(folder + "/" + (n == 4 ? more : "gold"));
    vector<string> todo;
    for (auto& l : wanted) told[l], silent[l], todo.push_back(l);
    sort(todo.begin(), todo.end(), [](auto& a, auto& b) { return told[a].size() > told[b].size(); });
    atomic<size_t> next{0};
    vector<thread> threads;
    for (unsigned i = 0; i < max(1u, thread::hardware_concurrency()); i++)
        threads.emplace_back([&] {
            for (size_t i; (i = next++) < todo.size();) (abroad ? write_abroad : made ? write_made : write_gold)(folder, todo[i]);
        });
    for (auto& t : threads) t.join();
}
