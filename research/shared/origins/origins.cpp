// What each word comes from, as far back as the English Wiktionary tells, out of raw/*.gz and silent.gz, which parents.py writes:
// c++ -O2 -std=c++20 -pthread origins.cpp -o origins
//
// origins <folder> <languages>: gold/<language>.gold for each of them, with small numbers in place of ancestors. ../gold.hpp reads these, packed.
//   R  a word, and those that editors name as derived from it or related to it, out of editors/<language>.tsv
//   A  number of an affix, whether it comes from a word of Greek or Latin (1) or of this language (2), its ancestors, "*" behind words of Greek and Latin
//   N  number of an ancestor that is a word of this language, and the word
//   S  what words may share: how far all their parts are followed (2 to an old root, 1 to a branch of a family, 0 not to the end), ancestors, old
//      roots ("!" if inherited all the way), affixes, consonants of the ancestors in a branch. They are numbered from 0 in their order.
//   W  a word as the webs have it, "n" for a name or "f" for a mere form, number of its S, its own number if it is somebody's ancestor
//
// With "abroad" behind them: abroad/<language>.anc for judging words of different languages, see ../abroad/judge.cpp. A line has a word, "n" or "f",
// how far all is followed, its ancestors and itself, and its old roots, with numbers that are the same in all languages.
//
// With "made" behind them: made/<language>.tsv for telling which word a word is made of, see ../nest. A line has a word, "n", "f", or "s" for one that
// nothing is said of, how far all is followed, numbers of the word itself and of what it was in older languages, and those of the words that it is made of,
// each with the number of steps. "!" is behind old roots. Numbers that no other line has are left out.
#include <algorithm>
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
static const Set NONE = words("suffix prefix infix interfix circumfix character symbol punct phrase proverb prep_phrase root");
static const Set SILENT = words("suffix prefix infix interfix circumfix character symbol punct phrase proverb prep_phrase root letter intj contraction abbrev particle name");
/// So many words have an affix that it is one, even if nobody explains it.
static const int MANY = 300;

struct Entry {
    string pos;
    /// Its parents, each with its kind, see parents.py; "f" for the word that it is a form of.
    vector<pair<char, int>> up;
    /// A part of it is named in a way that nobody can follow.
    bool open = false;
    bool form() const {
        return all_of(up.begin(), up.end(), [](auto& p) { return p.first == 'f'; });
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
    vector<int> near, old, affixes;
    /// Those of `old` that are inherited all the way.
    set<int> inherited;
    string bones;
};

static vector<string> names;
static unordered_map<string, int> ids;
/// Entries of each word, and -1 for those that say nothing of an origin.
static vector<vector<int>> of;
static vector<Entry> entries;
static vector<Kind> kinds;
static vector<int> uses;
static vector<signed char> reached;
static map<string, vector<Line>, less<>> told, silent;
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

static void read(const string& folder, const Set& wanted) {
    for (int part = 0; filesystem::exists(folder + "/raw/" + to_string(part) + ".gz"); part++)
        lines(folder + "/raw/" + to_string(part) + ".gz", [&](const vector<string_view>& c) {
            const string_view l = c[0];
            const int node = id(l, c[1]);
            Entry e{string(c[3])};
            bool main = false;
            for (auto w : split(c[5], '|'))
                if (!w.empty()) {
                    const int of = id(l, w);
                    main = true;
                    if (of != node) e.up.emplace_back('f', of);
                }
            // A mere form of several words says nothing.
            if (c[4].empty() && !(main && c[1].find(' ') == c[1].npos)) e.up.clear();
            for (auto p : split(c[4], '|'))
                if (p.size() > 2 && p[1] == '~') {
                    const size_t at = p.find('~', 2);
                    if (p.substr(at + 1) == "?") e.open = true;
                    else e.up.emplace_back(p[0], id(p.substr(2, at - 2), p.substr(at + 1)));
                }
            const bool mine = wanted.count(l);
            if (!e.up.empty()) {
                of[node].push_back(entries.size());
                if (mine) told[string(l)].push_back({node, int(entries.size()), string(c[2]), {}});
                entries.push_back(std::move(e));
            } else if (mine) {
                of[node].push_back(-1);
                silent[string(l)].push_back({node, -1, string(c[2]), e.pos});
            }
        });
    lines(folder + "/silent.gz", [&](const vector<string_view>& c) {
        if (wanted.count(c[0]) && c[1].find(' ') == c[1].npos) silent[string(c[0])].push_back({id(c[0], c[1]), -1, string(c[3]), string(c[2])});
    });
    for (size_t i = 0; i < names.size(); i++) {
        const string_view l = lang(i), w = word(i);
        bool before = false, after = false;
        for (string_view dash : {"-", "־", "ـ"}) before |= w.starts_with(dash), after |= w.ends_with(dash);
        // Roots of Indo-European are written with one behind.
        kinds.push_back({OLD.count(l) > 0, before || (after && l != "ine-pro"), wanted.count(l) > 0, l.ends_with("-pro") && l != "gmw-pro", l == "la" || l == "grc"});
    }
    uses.assign(names.size(), 0);
    for (auto& e : entries)
        for (auto& p : e.up) uses[p.second]++;
}

static bool weak(int node) {
    return !of[node].empty() && all_of(of[node].begin(), of[node].end(), [](int k) { return k >= 0 && WEAK.count(entries[k].pos); });
}
static int followed(int node, int depth);
/// Whether everything that a word is made of is followed to its end: 2 to an old root, 1 to a branch of a family, 0 not.
static int followed(const Entry& e, int depth) {
    if (e.open) return 0;
    int chain = 0, parts = 3;
    bool made = false;
    for (auto& [kind, node] : e.up) {
        const Kind& k = kinds[node];
        // An affix that nobody explains and that few words have, such as -kunft or -haltig, may well be a word.
        if (kind != 't' && k.affix && k.wanted && of[node].empty() && uses[node] < MANY) return 0;
        if (kind == 'r') {
            chain = 2;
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
    for (int k : of[node])
        if (k >= 0) best = max(best, followed(entries[k], depth));
    return reached[node] = best ? best : kinds[node].branch;
}

/// What affixes come from: -logy has a Greek word in it.
static void explain() {
    for (int a = 0; a < int(names.size()); a++) {
        if (!kinds[a].affix || !uses[a] || of[a].empty() || !(kinds[a].wanted || kinds[a].classic)) continue;
        unordered_set<int> seen;
        vector<int> todo{a};
        Affix& affix = affixes[a];
        while (!todo.empty() && seen.size() < 200) {
            const int x = todo.back();
            todo.pop_back();
            if (!seen.insert(x).second) continue;
            for (int k : of[x]) {
                if (k < 0) continue;
                if (x != a && !kinds[x].affix && FULL.count(entries[k].pos)) affix.from |= kinds[x].classic | (lang(x) == lang(a)) << 1;
                for (auto& [kind, node] : entries[k].up)
                    if (kind != 'f') todo.push_back(node);
            }
        }
        seen.erase(a);
        affix.up.assign(seen.begin(), seen.end());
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

/// All that a word comes from.
static Word ancestors(const Line& line) {
    const Entry& e = entries[line.entry];
    Word out{line.fold, e.form() ? 'f' : e.pos == "name" ? 'n' : char(0), line.node, followed(e, 0), {}, {}, {}, {}, {}};
    struct Step {
        char kind;
        int node, depth;
        bool own;
    };
    // How far away each is, and whether it is inherited.
    unordered_map<int, pair<int, bool>> seen{{line.node, {0, true}}};
    set<int> stated, affixed;
    vector<Step> todo;
    for (auto& [kind, node] : e.up) stated.insert(node), todo.push_back({kind, node, 1, kind != 'c'});
    while (!todo.empty() && seen.size() < 400) {
        const Step x = todo.back();
        todo.pop_back();
        if (x.kind == 'x' || (x.kind != 'r' && kinds[x.node].affix)) {
            auto a = affixes.find(x.node);
            if (kinds[x.node].wanted || (a != affixes.end() && a->second.from & 1)) affixed.insert(x.node);
            continue;
        }
        if ((x.kind == 't' && of[x.node].empty()) || ((x.kind == 'a' || x.kind == 't') && weak(x.node))) continue;
        const auto before = seen.find(x.node);
        if (before != seen.end() && (!x.own || before->second.second) && before->second.first <= x.depth) continue;
        // Of words that look the same it is the one with a parent that this word states too.
        vector<int> all, meant;
        for (int k : of[x.node]) {
            if (k < 0) continue;
            all.push_back(k);
            if (any_of(entries[k].up.begin(), entries[k].up.end(), [&](auto& p) {
                    if (p.first == 'f' || p.second == x.node || !stated.count(p.second)) return false;
                    const auto s = seen.find(p.second);
                    return s == seen.end() || s->second.first >= x.depth;
                }))
                meant.push_back(k);
        }
        if (before != seen.end()) before->second = {min(before->second.first, x.depth), before->second.second || x.own};
        else seen[x.node] = {x.depth, x.own};
        for (int k : meant.empty() ? all : meant)
            for (auto& [kind, node] : entries[k].up) todo.push_back({kind, node, x.depth + 1, x.own && kind != 'c'});
    }
    if (seen.size() < 2) return out;
    vector<tuple<int, int>> order;
    for (auto& s : seen) order.emplace_back(s.second.first, s.first);
    sort(order.begin(), order.end());
    for (auto [_, node] : order) {
        (kinds[node].old ? out.old : out.near).push_back(node);
        if (kinds[node].old && seen[node].second) out.inherited.insert(node);
        if (const string b = kinds[node].branch && out.followed ? bones(word(node)) : ""; !b.empty()) out.bones += (out.bones.empty() ? "" : ",") + b;
    }
    out.affixes.assign(affixed.begin(), affixed.end());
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
        if (!e.form()) explained[line.node].insert(e.pos);
        if (NONE.count(e.pos)) continue;
        if (Word w = ancestors(line); w.near.size() + w.old.size() > 1) add(std::move(w));
    }
    // Entries that say nothing count if no other one of the same kind says something.
    set<int> done;
    for (auto& line : silent[l]) {
        const auto e = explained.find(line.node);
        if (!SILENT.count(line.pos) && (e == explained.end() || e->second.count(line.pos)) && done.insert(line.node).second) add({line.fold, 0, line.node, 0, {}, {}, {}, {}, {}});
    }
    // The most frequent ancestors get the smallest numbers.
    unordered_map<int, int> often, to;
    set<int> affixed;
    for (auto& w : all) {
        for (int k : w.near) often[k]++;
        for (int k : w.old) often[k]++;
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
    ifstream editors(folder + "/editors/" + l + ".tsv");
    for (string line; getline(editors, line);) out << "R\t" << line << '\n';
    for (int a : affixed)
        if (known(a)) out << "A\t" << of(a) << '\t' << affixes[a].from << '\t' << joined(affixes[a].up, [&](int k) { return of(k) + (kinds[k].classic && !kinds[k].affix ? "*" : ""); }) << '\n';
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
        if (!w.bones.empty()) s += '\t' + w.bones;
        const auto [i, fresh] = shared.emplace(s, shared.size());
        if (fresh) out << "S\t" << s << '\n';
        string row = "W\t" + w.fold + '\t' + (w.kind ? string(1, w.kind) : "") + '\t' + number(i->second) + '\t' + (often[w.node] > 1 ? of(w.node) : "");
        if (said.insert(row).second) rows.push_back(row);
    }
    for (auto& r : rows) out << r << '\n';
}

/// For words of different languages: ancestors have the same numbers everywhere.
static void write_abroad(const string& folder, const string& l) {
    ofstream out(folder + "/abroad/" + l + ".anc");
    for (auto& line : told[l]) {
        if (NONE.count(entries[line.entry].pos) || line.fold.empty()) continue;
        const Word w = ancestors(line);
        if (w.near.size() + w.old.size() < 2) continue;
        out << w.fold << '\t' << (w.kind ? string(1, w.kind) : "") << '\t' << w.followed << '\t' << joined(w.near, number) << '\t'
            << joined(w.old, [&](int k) { return (w.inherited.count(k) ? "!" : "") + number(k); }) << '\n';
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
    for (auto& [kind, to] : e.up) {
        if (kind == 'x' || kind == 'r' || to == node || kinds[to].affix || (kind == 't' && of[to].empty())) continue;
        if (!met.count(to)) {
            met[to];
            Steps some;
            for (int k : of[to])
                if (k >= 0)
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
        Row r{line.fold, e.form() ? 'f' : e.pos == "name" ? 'n' : char(0), followed(e, 0), {line.node}, {}};
        for (auto& [x, n] : all)
            if (n) r.up.emplace_back(x, n);
            else r.same.push_back(x);
        sort(r.same.begin() + 1, r.same.end());
        sort(r.up.begin(), r.up.end(), [](auto& a, auto& b) { return pair(a.second, a.first) < pair(b.second, b.first); });
        for (int x : r.same) often[x]++;
        for (auto& x : r.up) above[x.first]++;
        rows.push_back(std::move(r));
    }
    for (auto& line : silent[l])
        if (!SILENT.count(line.pos) && !line.fold.empty()) rows.push_back({line.fold, 's', 0, {line.node}, {}}), often[line.node]++;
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

int main(int n, char** v) {
    const string more = n == 4 ? v[3] : "";
    const bool abroad = more == "abroad", made = more == "made";
    if (n != 3 && !abroad && !made) return cerr << "origins <folder> <languages> [abroad|made]\n", 2;
    const string folder = v[1];
    Set wanted;
    for (auto l : split(v[2], ',')) wanted.emplace(l);
    read(folder, wanted);
    cerr << names.size() << " words, " << entries.size() << " entries\n";
    reached.assign(names.size(), -1);
    for (auto& [_, all] : told)
        for (auto& line : all) followed(line.node, 0);
    explain();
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
