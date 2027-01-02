// How many strangers the lists of the web have, and how many relatives they lack, by the origins of words. c++ -O3 -std=c++17 -pthread gold.cpp -o gold
//
// gold judge <gold> <folder of lists> [<lang>,…] [show]: shares by belief for each language; with `show` also the strangers that are believed in most
// gold label <gold> <folder of sheets>…: writes <lang>.gold beside each sheet, a signed byte for each pair, see gold.hpp
// gold why <gold> <lang> <word>/<word>…
// gold ask <gold> <lang>: reads lines of two words and writes a number for each
#include "gold.hpp"
#include <array>
#include <atomic>
#include <filesystem>
#include <iostream>
#include <mutex>
#include <set>
#include <sstream>
#include <thread>

using namespace std;
namespace fs = filesystem;

static vector<string> split(const string& s, char at) {
    vector<string> out;
    size_t from = 0;
    for (size_t i; (i = s.find(at, from)) != string::npos; from = i + 1) out.push_back(s.substr(from, i - from));
    out.push_back(s.substr(from));
    return out;
}
static string plain(string s) {
    for (size_t i = 0; (i = s.find("ß", i)) != string::npos; i += 2) s.replace(i, 2, "ss");
    return s;
}
static const array<double, 7> CUTS = {0.95, 0.9, 0.85, 0.8, 0.65, 0.5, 0.35};

/// One language: words asked for with their lists.
static string judge(const string& gold, const string& folder, const string& lang, bool show) {
    Gold g(gold, short_code(lang));
    if (!g.there) return "";
    struct Row {
        string word;
        double likely, place;
        int r;
    };
    map<string, vector<Row>> all;
    ifstream f(folder + "/" + lang + ".top.tsv");
    for (string s; getline(f, s);) {
        auto c = split(s, '\t');
        if (c.size() < 4) continue;
        string a = plain(c[0]), b = plain(c[1]);
        all[a].push_back({b, stod(c[2]), stod(c[3]), g(a, b)});
    }
    // Between two cuts: near and inherited, one old root, strangers, unknown.
    array<array<size_t, 4>, CUTS.size()> n{};
    vector<tuple<double, string, string>> wrong;
    size_t sure_words = 0, known_words = 0;
    for (auto& [w, rows] : all) {
        known_words += g.knows(w);
        bool any = false;
        for (auto& r : rows) {
            size_t k = 0;
            while (k < CUTS.size() && r.likely < CUTS[k]) k++;
            any |= r.likely >= 0.8;
            if (k == CUTS.size()) continue;
            n[k][r.r >= 2 ? 0 : r.r == 1 ? 1 : r.r < 0 ? 2 : 3]++;
            if (r.r < 0 && r.likely >= 0.5) wrong.push_back({-r.likely, w, r.word});
        }
        sure_words += any;
    }
    // What is missed, if the words of the language are there too.
    string missed;
    if (ifstream list(folder + "/" + lang + ".words"); list) {
        vector<string> words, asked;
        for (string s; getline(list, s);) words.push_back(plain(s));
        for (auto& w : all) asked.push_back(w.first);
        // Only words that are more than forms, as forms stand under their words.
        words.erase(remove_if(words.begin(), words.end(), [&](auto& w) { return g.form(w) || !g.knows(w); }), words.end());
        double sums[2][5] = {};
        size_t with[2] = {};
        map<string, array<vector<string>, 2>> want;
        g.kin(asked, words, [&](auto& a, auto& b, int r) { want[a][r == 3 ? 0 : 1].push_back(b); });
        for (auto& [w, both] : want) {
            auto rows = all[w];
            stable_sort(rows.begin(), rows.end(), [](auto& a, auto& b) { return a.place > b.place; });
            unordered_map<string, pair<size_t, double>> at;
            for (size_t i = 0; i < rows.size(); i++) at[rows[i].word] = {i, rows[i].likely};
            for (int k = 0; k < 2; k++) {
                if (both[k].empty()) continue;
                double got[5] = {}, all_ = both[k].size();
                for (auto& b : both[k])
                    if (auto i = at.find(b); i != at.end()) got[0] += i->second.first < 10, got[1] += i->second.first < 20, got[2] += i->second.second >= 0.8, got[3] += i->second.second >= 0.5, got[4]++;
                double most[5] = {min(10.0, all_), min(20.0, all_), all_, all_, all_};
                for (int j = 0; j < 5; j++) sums[k][j] += got[j] / most[j];
                with[k]++;
            }
        }
        char t[300];
        auto part = [&](int k, int j) { return with[k] ? 100 * sums[k][j] / with[k] : 0; };
        snprintf(t, sizeof t, " | near %4zu words: first 10 %2.0f, 20 %2.0f, sure %2.0f, possible %2.0f, any %2.0f | old root %4zu: %2.0f %2.0f %2.0f %2.0f %2.0f", with[0], part(0, 0), part(0, 1), part(0, 2), part(0, 3), part(0, 4), with[1], part(1, 0), part(1, 1), part(1, 2), part(1, 3), part(1, 4));
        missed = t;
    }
    ostringstream out;
    char t[200];
    snprintf(t, sizeof t, "%s %4zu words, %3.0f%% known, %3.0f%% with a sure one |", lang.c_str(), all.size(), 100.0 * known_words / max<size_t>(1, all.size()), 100.0 * sure_words / max<size_t>(1, all.size()));
    out << t;
    size_t good = 0, bad = 0;
    for (size_t k = 0; k < CUTS.size(); k++) {
        size_t right = n[k][0] + n[k][1];
        snprintf(t, sizeof t, " %.2f %2.0f (%zu+%zu)", CUTS[k], 100.0 * right / max<size_t>(1, right + n[k][2]), right, n[k][2]);
        out << t;
        if (CUTS[k] >= 0.8) good += right, bad += n[k][2];
        if (CUTS[k] == 0.8) snprintf(t, sizeof t, " = sure %.1f |", 100.0 * good / max<size_t>(1, good + bad)), out << t;
    }
    out << missed;
    if (show) {
        sort(wrong.begin(), wrong.end());
        out << "\n   ";
        for (size_t i = 0; i < min<size_t>(wrong.size(), 40); i++) out << " " << get<1>(wrong[i * wrong.size() / min<size_t>(wrong.size(), 40)]) << "/" << get<2>(wrong[i * wrong.size() / min<size_t>(wrong.size(), 40)]) << " " << int(-100 * get<0>(wrong[i * wrong.size() / min<size_t>(wrong.size(), 40)]));
    }
    return out.str();
}

int main(int n, char** v) {
    vector<string> a(v + 1, v + n);
    if (a.size() >= 3 && a[0] == "judge") {
        vector<string> langs;
        bool show = a.back() == "show";
        if (show) a.pop_back();
        if (a.size() > 3) langs = split(a[3], ',');
        else {
            for (auto& e : fs::directory_iterator(a[2]))
                if (string p = e.path().filename().string(); p.size() > 8 && p.substr(p.size() - 8) == ".top.tsv") langs.push_back(p.substr(0, p.size() - 8));
            sort(langs.begin(), langs.end());
        }
        vector<string> out(langs.size());
        atomic<size_t> next{0};
        vector<thread> all;
        for (int i = 0; i < 4; i++) all.emplace_back([&] {
            for (size_t i; (i = next++) < langs.size();) out[i] = judge(a[1], a[2], langs[i], show);
        });
        for (auto& t : all) t.join();
        for (auto& s : out)
            if (!s.empty()) puts(s.c_str());
    } else if (a.size() >= 3 && a[0] == "label") {
        map<string, vector<string>> by;
        for (size_t i = 2; i < a.size(); i++)
            for (auto& e : fs::directory_iterator(a[i]))
                if (string p = e.path().filename().string(); p.size() > 2 && p.substr(p.size() - 2) == ".x") by[p.substr(0, p.size() - 2)].push_back(a[i]);
        vector<pair<string, vector<string>>> todo(by.begin(), by.end());
        atomic<size_t> next{0};
        vector<thread> all;
        mutex one;
        for (int i = 0; i < 4; i++) all.emplace_back([&] {
            for (size_t i; (i = next++) < todo.size();) {
                auto& [lang, folders] = todo[i];
                Gold g(a[1], short_code(lang));
                if (!g.there) continue;
                map<int, size_t> n;
                for (auto& folder : folders) {
                    ifstream f(folder + "/" + lang + ".tsv");
                    string out;
                    for (string s; getline(f, s);) {
                        auto c = split(s, '\t');
                        int r = g(plain(c[0]), plain(c[1]));
                        n[r]++, out.push_back(char(int8_t(r)));
                    }
                    ofstream(folder + "/" + lang + ".gold", ios::binary) << out;
                }
                lock_guard<mutex> l(one);
                printf("%s:", lang.c_str());
                for (auto& [r, k] : n) printf(" %d %zu", r, k);
                puts("");
            }
        });
        for (auto& t : all) t.join();
    } else if (a.size() >= 4 && a[0] == "why") {
        Gold g(a[1], short_code(a[2]));
        for (size_t i = 3; i < a.size(); i++) {
            auto p = split(a[i], '/');
            printf("%s %d\n", a[i].c_str(), g(plain(p[0]), plain(p[1])));
        }
    } else if (a.size() == 3 && a[0] == "ask") {
        Gold g(a[1], short_code(a[2]));
        for (string s; getline(cin, s);) {
            auto c = split(s, '\t');
            printf("%d\n", c.size() < 2 ? 0 : g(plain(c[0]), plain(c[1])));
        }
    } else {
        fputs("gold judge|label|why|ask …\n", stderr);
        return 1;
    }
}
