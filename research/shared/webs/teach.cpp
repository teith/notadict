// Teaches the trees that work on webs as they are, on sheets that `shared` has written out of these:
// teach heads|ways <gold> <sheet>[,<sheet>…] <out> [<trees> <leaves>]
//
// heads: what the best known words of two families say of two others (`shared heads --out`), trees 9. They add to what the web believes already,
//        and the more the best known words go together the more likely the others are.
// ways:  how likely a word is that only third words lead to, by the ways to it (`shared ways`), trees 2. They come on top of what the origins of both
//        families say. The other words of the lists are in <sheet>.row.tsv: what the looks say of them stands, so nothing is taught with them, and it is
//        only told how right whole lists are.
//
// The first sheet is of all dictionaries, the others of collections with only a few: a rule that has only seen large ones is too bold in small ones.
// Each language is judged by trees that saw neither it nor a near one, <out>/<branch>.<9 or 2>.txt; <out>/folds has the file for each language, as
// `--trees` and `--folds` want them, and all.<9 or 2>.txt is taught by everything.
#include "../gold.hpp"
#include "../trees.hpp"
#include <array>
#include <atomic>
#include <filesystem>
#include <iostream>
#include <iterator>
#include <mutex>
#include <set>
#include <sstream>

using namespace std;

/// Languages of one branch share too much to judge one by the other.
const vector<string> BRANCHES = {"de nl sv da no nb nn is af en gsw nds yi fy lb fo ang", "fr es it pt la oc ca ro gl scn ast an", "ru pl cs sk sl hr sr sh bs mk uk bg be dsb hsb", "fi et hu", "tr az uz kk ky tt tk", "lt lv", "ga gd cy br"};
/// What sets the two kinds apart: the number of their file, which way each number may go (as many as there are, see `NAMES` in related/heads.rs, `WAYS`,
/// `SIZE` and `THIRD` in related/shared.rs), how many trees and leaves, and how much the pairs of a language weigh together at most.
struct Kind {
    int file;
    vector<int> way;
    int trees, leaves;
    double most;
    How how() const { return file == 9 ? How{trees, leaves, .08, 5, 300, way} : How{trees, leaves, .06, 5, 200, way}; }
};
const map<string, Kind> KINDS = {
    {"heads", {9, {0, 1, 1, 1, 0, 0, 0, 0, 1, 1}, 250, 31, 1500}},
    {"ways", {2, {1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0}, 240, 15, 8000}},
};
/// Pairs of a sheet of few dictionaries weigh this part of the others.
const double FEW = getenv("FEW") ? atof(getenv("FEW")) : .5;
/// How many dictionaries there are says nothing any more from here on. The two numbers of this stand here among those of the ways.
const float LARGE = 30;
const size_t SIZE = 21;
const array<double, 5> CUTS = {.95, .9, .8, .65, .5};

int main(int n, char** v) {
    if (n < 5 || !KINDS.count(v[1])) return cerr << "teach heads|ways <gold> <sheet>[,<sheet>…] <out> [<trees> <leaves>]\n", 1;
    const string gold = v[2], out = v[4];
    Kind kind = KINDS.at(v[1]);
    if (n > 6) kind.trees = atoi(v[5]), kind.leaves = atoi(v[6]);
    const bool heads = kind.file == 9;
    const string end = "." + to_string(kind.file) + ".txt";
    const size_t k = kind.way.size();
    filesystem::create_directories(out);
    vector<string> sheets, langs;
    stringstream list(v[3]);
    for (string s; getline(list, s, ',');) sheets.push_back(s);
    // Of each pair: the sheet, the language of the sheet, and that among all. `start`: the odds that the trees add to.
    vector<uint32_t> sheet, part, of;
    vector<pair<string, uint32_t>> parts;
    vector<pair<string, string>> words;
    vector<float> x, start;
    map<string, uint32_t> number;
    for (uint32_t s = 0; s < sheets.size(); s++) {
        ifstream names(sheets[s] + ".tsv");
        for (string l; getline(names, l);) {
            stringstream row(l);
            string lang, a, b, by;
            getline(row, lang, '\t'), getline(row, a, '\t'), getline(row, b, '\t'), getline(row, by, '\t');
            if (parts.empty() || parts.back() != pair(lang, s)) parts.emplace_back(lang, s);
            auto [at, fresh] = number.emplace(lang, langs.size());
            if (fresh) langs.push_back(lang);
            sheet.push_back(s), part.push_back(parts.size() - 1), of.push_back(at->second), words.emplace_back(a, b), start.push_back(heads ? 0 : atof(by.c_str()));
        }
        const size_t before = x.size();
        x.resize(of.size() * k);
        ifstream(sheets[s] + ".x", ios::binary).read((char*)(x.data() + before), (x.size() - before) * 4);
    }
    for (size_t i = 0; i < of.size(); i++) {
        float* own = &x[i * k];
        if (heads) start[i] = own[0];
        else for (size_t f = SIZE; f < SIZE + 2; f++) own[f] = min(own[f], LARGE);
    }
    // The other words of the same lists, in their order as the sheets have it.
    struct Judged {
        uint32_t part;
        string a, b;
        float p;
        uint8_t y;
    };
    vector<Judged> judged;
    for (uint32_t s = 0; s < sheets.size() && !heads; s++) {
        ifstream names(sheets[s] + ".row.tsv");
        for (string l; getline(names, l);) {
            stringstream row(l);
            string lang, a, b, p;
            getline(row, lang, '\t'), getline(row, a, '\t'), getline(row, b, '\t'), getline(row, p, '\t');
            auto at = find(parts.begin(), parts.end(), pair(lang, s));
            if (at != parts.end()) judged.push_back({uint32_t(at - parts.begin()), a, b, float(atof(p.c_str())), 2});
        }
    }
    // 1: akin, 0: strangers, 2: nobody knows.
    vector<uint8_t> y(of.size(), 2);
    vector<double> many(parts.size());
    atomic<size_t> next{0};
    each(min<size_t>(thread::hardware_concurrency(), parts.size()), [&](size_t) {
        for (size_t p; (p = next++) < parts.size();) {
            const string& l = parts[p].first;
            Gold g(gold, l == "no" ? "nb" : l == "sr" || l == "hr" || l == "bs" ? "sh" : l);
            if (!g.there) continue;
            for (size_t i = lower_bound(part.begin(), part.end(), p) - part.begin(); i < part.size() && part[i] == p; i++)
                if (int r = g(words[i].first, words[i].second); r >= 2 || r < 0) y[i] = r >= 2, many[p]++;
            for (auto& j : judged)
                if (j.part == p)
                    if (int r = g(j.a, j.b); r >= 2 || r < 0) j.y = r >= 2;
        }
    });
    vector<double> weight(of.size());
    for (size_t i = 0; i < of.size(); i++) weight[i] = (sheet[i] ? FEW : 1.) * min(1., kind.most / max(1., many[part[i]]));
    // Which branch a language is of. Those of none are in two more groups.
    vector<string> group(langs.size());
    for (size_t l = 0; l < langs.size(); l++) {
        group[l] = hash<string>{}(langs[l]) % 2 ? "x" : "y";
        for (auto& b : BRANCHES) {
            istringstream f(b);
            const vector<string> all{istream_iterator<string>(f), {}};
            if (count(all.begin(), all.end(), langs[l])) group[l] = all[0];
        }
    }
    set<string> some(group.begin(), group.end());
    vector<string> groups(some.begin(), some.end());
    groups.push_back("all");
    vector<uint32_t> told;
    for (uint32_t i = 0; i < of.size(); i++)
        if (y[i] < 2) told.push_back(i);
    vector<float> own(told.size() * k), begin(told.size());
    vector<uint8_t> yes(told.size());
    vector<double> heavy(told.size());
    for (size_t j = 0; j < told.size(); j++) copy_n(x.begin() + told[j] * k, k, own.begin() + j * k), begin[j] = start[told[j]], yes[j] = y[told[j]], heavy[j] = weight[told[j]];
    const How how = kind.how();
    const Steps steps(own, k, thread::hardware_concurrency());
    vector<Model> models(groups.size());
    vector<int> numbers(k);
    iota(numbers.begin(), numbers.end(), 0);
    next = 0;
    each(min<size_t>(thread::hardware_concurrency(), groups.size()), [&](size_t) {
        for (size_t m; (m = next++) < groups.size();) {
            vector<uint32_t> rows;
            for (uint32_t j = 0; j < told.size(); j++)
                if (group[of[told[j]]] != groups[m]) rows.push_back(j);
            models[m] = Learner(steps, how).learn(rows, yes, heavy, begin);
            if (heads) models[m].base = 0;
            models[m].save(out + "/" + groups[m] + end, numbers);
        }
    });
    ofstream folds(out + "/folds");
    for (size_t l = 0; l < langs.size(); l++) folds << langs[l] << '\t' << out << '/' << group[l] << end << '\n';
    vector<double> after(of.size());
    for (uint32_t i : told) {
        const float* own = &x[i * k];
        after[i] = start[i] + models[find(groups.begin(), groups.end(), group[of[i]]) - groups.begin()].odds([&](int f) { return own[f]; });
    }
    // How many of those that are believed in are right. For the heads also: how many strangers there are among as many right pairs, before and after.
    auto tell = [&](const string& name, auto&& in) {
        vector<uint32_t> all;
        for (uint32_t i : told)
            if (in(i)) all.push_back(i);
        if (all.size() < 500) return;
        sort(all.begin(), all.end(), [&](uint32_t a, uint32_t b) { return after[a] > after[b]; });
        printf("%s\t%zu", name.c_str(), all.size());
        for (double c : CUTS) {
            const double least = log(c / (1 - c));
            double right = 0, wrong = 0, old = 0, before = 0, now = 0;
            for (uint32_t i : all) {
                if (after[i] >= least) (y[i] ? right : wrong) += weight[i];
                if (start[i] >= least) (y[i] ? old : before) += weight[i];
            }
            printf("\t%.2f: %.1f %% of %.0f", c, 100 * right / max(1., right + wrong), right);
            if (!heads) continue;
            double need = old;
            for (uint32_t i : all) {
                if (y[i] && (need -= weight[i]) < 0) break;
                now += y[i] ? 0 : weight[i];
            }
            printf(", strangers %.0f to %.0f (%+.0f %%)", before, now, 100 * (now / max(1., before) - 1));
        }
        puts("");
    };
    for (uint32_t s = 0; s < sheets.size(); s++) tell("all, sheet " + to_string(s + 1), [&](uint32_t i) { return sheet[i] == s; });
    for (size_t l = 0; l < langs.size(); l++) tell(langs[l], [&](uint32_t i) { return !sheet[i] && of[i] == l; });
    if (heads) return 0;
    // Whole lists: how many words are right from a belief on, each language as much as any other, and how many there are of both kinds.
    puts("\nwhole lists: right words, and how many of these the looks have judged and how many only third words lead to");
    for (uint32_t s = 0; s < sheets.size(); s++) {
        printf("sheet %u", s + 1);
        for (double c : CUTS) {
            const double least = log(c / (1 - c));
            vector<array<double, 4>> n(parts.size());
            for (auto& j : judged)
                if (j.y < 2 && parts[j.part].second == s && j.p >= c) n[j.part][j.y]++;
            for (uint32_t i : told)
                if (sheet[i] == s && after[i] >= least) n[part[i]][2 + y[i]]++;
            double rate = 0, some = 0;
            array<double, 4> sum{};
            for (auto& x : n) {
                for (int k = 0; k < 4; k++) sum[k] += x[k];
                const double all = x[0] + x[1] + x[2] + x[3];
                if (all >= 30) rate += (x[1] + x[3]) / all, some++;
            }
            printf("\t%.2f: %.1f %% of %.0f languages, judged %.0f and %.0f wrong, led to %.0f and %.0f wrong", c, 100 * rate / max(1., some), some, sum[1], sum[0], sum[3], sum[2]);
        }
        puts("");
    }
}
