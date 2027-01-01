// Whether words of different languages are of one origin, by the lists that ../origins/origins.cpp writes with "abroad" behind its languages:
// c++ -O2 -std=c++20 -pthread judge.cpp -o judge
//
// judge ask <lists>: for lines of a language, a word, a language and a word from the input: 3 if one near ancestor is common to them, 2 if both have
//   inherited one old root, 1 if they have it in some other way, 0 if nobody knows, −2 for strangers, or −1 where not everything is followed to its end
// judge answers <lists> <out of `shared abroad`> [how many strangers to print]: how much of what the app shows is right
// judge letters <lists> <pairs> <letters.bin>: how many relatives that table of letters.cpp finds among pairs where so many of a hundred are right
#include <algorithm>
#include <array>
#include <atomic>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <fstream>
#include <functional>
#include <iostream>
#include <map>
#include <set>
#include <string>
#include <string_view>
#include <thread>
#include <unordered_map>
#include <vector>
using namespace std;

static vector<string> split(string_view s, char at) {
    vector<string> out;
    for (size_t i; (i = s.find(at)) != s.npos; s.remove_prefix(i + 1)) out.emplace_back(s.substr(0, i));
    out.emplace_back(s);
    return out;
}
struct Origin {
    int followed;
    /// `perhaps`: what it comes from if one of the words that are written like its parent is meant.
    vector<uint32_t> near, old, inherited, perhaps;
};
class Judge {
    string folder;
    map<string, unordered_map<string, vector<Origin>>> all;
    /// As the lists call the languages of the app.
    static string name(const string& l) { return l == "no" ? "nb" : l == "sr" || l == "hr" || l == "bs" ? "sh" : l; }
    static bool meet(const vector<uint32_t>& a, const vector<uint32_t>& b) {
        for (size_t i = 0, j = 0; i < a.size() && j < b.size();)
            if (a[i] == b[j])
                return true;
            else
                (a[i] < b[j] ? i : j)++;
        return false;
    }

    static bool perhaps(const Origin& p, const Origin& q) { return meet(p.near, q.perhaps) || meet(p.old, q.perhaps); }

public:
    Judge(string folder) : folder(std::move(folder)) {}
    void read(const set<string>& langs) {
        for (auto& l: langs) all[name(l)];
        vector<thread> threads;
        for (auto& [l, words] : all)
            threads.emplace_back([&, l] {
                ifstream in(folder + "/" + l + ".anc");
                for (string line; getline(in, line);) {
                    const auto c = split(line, '\t');
                    // Names look like anything.
                    if (c.size() < 5 || c[1] == "n") continue;
                    Origin o{stoi(c[2]), {}, {}, {}, {}};
                    for (auto& n: split(c[3], ','))
                        if (!n.empty()) o.near.push_back(stoul(n, nullptr, 36));
                    for (auto& n: split(c[4], ','))
                        if (!n.empty()) {
                            const bool own = n[0] == '!';
                            o.old.push_back(stoul(n.substr(own), nullptr, 36));
                            if (own) o.inherited.push_back(o.old.back());
                        }
                    if (c.size() > 5)
                        for (auto& n: split(c[5], ','))
                            if (!n.empty()) o.perhaps.push_back(stoul(n, nullptr, 36));
                    for (auto* some: {&o.near, &o.old, &o.inherited, &o.perhaps}) sort(some->begin(), some->end());
                    words[c[0]].push_back(std::move(o));
                }
            });
        for (auto& t: threads) t.join();
    }
    int operator()(const string& la, const string& a, const string& lb, const string& b) const {
        const auto &A = all.at(name(la)), &B = all.at(name(lb));
        const auto x = A.find(a), y = B.find(b);
        if (x == A.end() || y == B.end()) return 0;
        int best = 0;
        bool known = true, whole = true;
        for (auto& p: x->second)
            for (auto& q: y->second) {
                if (meet(p.near, q.near)) return 3;
                best = max(best, meet(p.inherited, q.inherited) ? 2 : meet(p.old, q.old) ? 1 : 0);
                known &= p.followed && q.followed && !perhaps(p, q) && !perhaps(q, p) && !meet(p.perhaps, q.perhaps), whole &= p.followed == 2 && q.followed == 2;
            }
        return best ? best : !known ? 0 : whole ? -2 : -1;
    }
};
struct Count {
    int right = 0, wrong = 0, unknown = 0;
    void add(int grade) { (grade > 0 ? right : grade < 0 ? wrong : unknown)++; }
    string text() const {
        char s[80];
        snprintf(s, sizeof s, "%.1f %% of %d, and %d", 100. * right / max(1, right + wrong), right + wrong, unknown);
        return s;
    }
};

/// What `Letters` in crates/core/src/related/abroad.rs does.
class Table {
    uint32_t many = 0;
    float ways[3];
    unordered_map<uint32_t, int> number;
    vector<double> lost, two;

public:
    Table(const string& path) {
        ifstream in(path, ios::binary);
        in.read((char*)&many, 4), in.read((char*)ways, sizeof ways);
        vector<uint16_t> codes(many);
        in.read((char*)codes.data(), 2 * many);
        for (uint32_t i = 1; i < many; i++) number[codes[i]] = i;
        for (auto* part: {&lost, &two}) {
            vector<signed char> steps(part == &lost ? many : many * (many + 1) / 2);
            in.read((char*)steps.data(), steps.size());
            for (auto x: steps) part->push_back(exp(x / 8.));
        }
    }
    vector<int> word(string_view s) const {
        vector<int> out;
        while (!s.empty()) {
            const unsigned char c = s[0];
            const size_t n = c < 0x80 ? 1 : c < 0xe0 ? 2 : c < 0xf0 ? 3 : 4;
            uint32_t code = n == 1 ? c : c & 0x7f >> n;
            for (size_t k = 1; k < n && k < s.size(); k++) code = code << 6 | (s[k] & 63);
            const auto i = number.find(code);
            out.push_back(i == number.end() ? 0 : i->second);
            s.remove_prefix(min(n, s.size()));
        }
        return out;
    }
    double odds(const vector<int>& x, const vector<int>& y) const {
        const double open = ways[0], more = ways[1], tail = ways[2];
        vector<array<double, 3>> last(y.size() + 1), row(y.size() + 1);
        double all = 0;
        for (size_t s = 0; s <= x.size(); s++) {
            for (size_t t = 0; t <= y.size(); t++) {
                auto& [both, one, other] = row[t];
                both = !s && !t, one = other = 0;
                if (s && t) {
                    const size_t a = max(x[s - 1], y[t - 1]), b = min(x[s - 1], y[t - 1]);
                    both = two[a * (a + 1) / 2 + b] * ((1 - 2 * open) * last[t - 1][0] + (1 - more) * (last[t - 1][1] + last[t - 1][2]));
                    all += both * pow(tail, x.size() - s + y.size() - t) * (1 - tail) * (1 - tail);
                }
                if (s) one = lost[x[s - 1]] * (open * last[t][0] + more * last[t][1]);
                if (t) other = lost[y[t - 1]] * (open * row[t - 1][0] + more * row[t - 1][2]);
            }
            swap(last, row);
        }
        return log(max(all, 1e-300));
    }
};

static vector<vector<string>> read(istream& in) {
    vector<vector<string>> all;
    for (string l; getline(in, l);) all.push_back(split(l, '\t'));
    return all;
}
static void answers(const Judge& judge, const vector<vector<string>>& all, size_t some) {
    Count whole;
    map<string, Count> langs;
    map<string, map<int, Count, greater<>>> kinds;
    set<string> asked;
    vector<pair<double, string>> wrong;
    for (auto& a: all) {
        const int grade = judge(a[0], a[1], a[2], a[3]);
        const double likely = stod(a[5]);
        const string kind = a[6] == "0" ? "named in articles" : a[7] == "0" ? "translated" : "both";
        whole.add(grade), langs[a[0]].add(grade), asked.insert(a[0] + '\t' + a[1]);
        kinds[kind][0].add(grade), kinds[kind][likely >= .98 ? 98 : likely >= .95 ? 95 : likely >= .9 ? 90 : 80].add(grade);
        if (grade < 0) wrong.emplace_back(-likely, a[0] + ":" + a[1] + " ~ " + a[2] + ":" + a[4]);
    }
    printf("%zu words have %zu relatives: %s that nobody knows\n", asked.size(), all.size(), whole.text().c_str());
    for (auto& [kind, by] : kinds) {
        printf("%-17s", kind.c_str());
        for (auto& [least, c] : by) printf("  %s: %s", least ? ("from " + to_string(least) + " %").c_str() : "all", c.text().c_str());
        puts("");
    }
    for (auto& [l, c] : langs) printf("%s: %s\n", l.c_str(), c.text().c_str());
    sort(wrong.begin(), wrong.end());
    for (size_t i = 0; i < min(some, wrong.size()); i++) printf("%.3f %s\n", -wrong[i].first, wrong[i].second.c_str());
}
/// Of the pairs that somebody knows the likeliest come first. How far down so many are right?
static void letters(const Judge& judge, const vector<vector<string>>& all, const Table& table) {
    struct Row {
        float odds;
        int grade = 0;
        string langs;
    };
    vector<Row> known(all.size()), rows;
    atomic<size_t> next{0};
    vector<thread> threads;
    for (unsigned k = 0; k < max(1u, thread::hardware_concurrency()); k++)
        threads.emplace_back([&] {
            for (size_t i; (i = next++) < all.size();) {
                auto& a = all[i];
                if (const int g = judge(a[0], a[1], a[2], a[3])) known[i] = {float(table.odds(table.word(a[1]), table.word(a[3]))), g, a[0] + "-" + a[2]};
            }
        });
    for (auto& t: threads) t.join();
    copy_if(known.begin(), known.end(), back_inserter(rows), [](auto& r) { return r.grade; });
    stable_sort(rows.begin(), rows.end(), [](auto& a, auto& b) { return a.odds > b.odds; });
    const array<double, 5> LEAST{.99, .98, .97, .95, .9};
    auto found = [&](const vector<const Row*>& some) {
        array<array<double, 2>, 5> out{};
        double near = 0, old = 0, right = 0, n = 0;
        for (auto* r: some) {
            n++, right += r->grade > 0, near += r->grade == 3, old += r->grade == 1 || r->grade == 2;
            for (size_t k = 0; k < LEAST.size(); k++)
                if (right >= LEAST[k] * n) out[k] = {near, old};
        }
        for (auto& o: out) o[0] *= 100 / max(1., near), o[1] *= 100 / max(1., old);
        return out;
    };
    vector<const Row*> whole;
    map<string, vector<const Row*>> langs;
    for (auto& r: rows) whole.push_back(&r), langs[r.langs].push_back(&r);
    const auto show = [&](const string& what, const array<array<double, 2>, 5>& f) {
        printf("%s: near relatives", what.c_str());
        for (auto& x: f) printf(" %.1f", x[0]);
        printf(", words of one old root");
        for (auto& x: f) printf(" %.1f", x[1]);
        puts("");
    };
    puts("Found, in %, where 99, 98, 97, 95 and 90 of a hundred are right");
    show(to_string(rows.size()) + " pairs", found(whole));
    array<array<double, 2>, 5> mean{};
    int many = 0;
    for (auto& [l, some] : langs) {
        const auto of = [&](auto is) { return count_if(some.begin(), some.end(), [&](auto* r) { return is(r->grade); }); };
        if (of([](int g) { return g == 3; }) < 50 || of([](int g) { return g < 0; }) < 50) continue;
        const auto f = found(some);
        show(l, f), many++;
        for (size_t k = 0; k < f.size(); k++) mean[k][0] += f[k][0], mean[k][1] += f[k][1];
    }
    for (auto& m: mean) m[0] /= max(1, many), m[1] /= max(1, many);
    show("mean of " + to_string(many) + " pairs of languages", mean);
}

int main(int n, char** v) {
    const string what = n > 2 ? v[1] : "";
    if (!(what == "ask" && n == 3) && !(what == "answers" && n > 3) && !(what == "letters" && n == 5)) return cerr << "judge ask|answers|letters <lists> …\n", 2;
    ifstream file(n > 3 ? v[3] : "");
    const auto all = read(what == "ask" ? cin : file);
    set<string> langs;
    for (auto& a: all) langs.insert(a[0]), langs.insert(a[2]);
    Judge judge(v[2]);
    judge.read(langs);
    if (what == "answers")
        answers(judge, all, n > 4 ? stoul(v[4]) : 0);
    else if (what == "letters")
        letters(judge, all, Table(v[4]));
    else
        for (auto& a: all) printf("%d\n", judge(a[0], a[1], a[2], a[3]));
}
