// Teaches what the relatives of two words in other languages say of these two, on a sheet that `shared elsewhere` has written:
// teach <gold> <sheet> <out>
//
// The trees add to what the web of the language believes already, and most numbers may only speak for two words or only against them. Each language is
// judged by trees that saw neither it nor a near one, <out>/<branch>.8.txt; <out>/folds has the file for each language, as `shared elsewhere --trees`
// wants them, and all.8.txt is taught by everything. Told are the strangers that are left when as many right pairs are believed in as before.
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
/// As the core has them, see `NAMES` in related/elsewhere.rs, and which way each may go.
const vector<int> WAY = {0, 1, -1, 1, -1, 1, 1, 1, 1, -1, 1, -1, 1, 1, 1, 1, -1, 1, -1, 1, 1};
/// Pairs of a language that others say something of weigh so much together at most.
const double MOST = 1500;
const array<double, 5> CUTS = {.95, .9, .8, .65, .5};

int main(int n, char** v) {
    if (n < 4) return cerr << "teach <gold> <sheet> <out>\n", 1;
    const string gold = v[1], sheet = v[2], out = v[3];
    const size_t k = WAY.size();
    filesystem::create_directories(out);
    vector<string> langs;
    vector<size_t> of;
    vector<pair<string, string>> words;
    ifstream names(sheet + ".tsv");
    for (string l; getline(names, l);) {
        stringstream s(l);
        string lang, a, b;
        getline(s, lang, '\t'), getline(s, a, '\t'), getline(s, b, '\t');
        if (langs.empty() || langs.back() != lang) langs.push_back(lang);
        of.push_back(langs.size() - 1), words.emplace_back(a, b);
    }
    vector<float> x(of.size() * k);
    ifstream(sheet + ".x", ios::binary).read((char*)x.data(), x.size() * 4);
    // 1: akin, 0: strangers, 2: nobody knows.
    vector<uint8_t> y(of.size(), 2);
    vector<double> many(langs.size());
    atomic<size_t> next{0};
    each(min<size_t>(thread::hardware_concurrency(), langs.size()), [&](size_t) {
        for (size_t l; (l = next++) < langs.size();) {
            string code = langs[l] == "no" ? "nb" : langs[l] == "sr" || langs[l] == "hr" || langs[l] == "bs" ? "sh" : langs[l];
            Gold g(gold, code);
            if (!g.there) continue;
            for (size_t i = lower_bound(of.begin(), of.end(), l) - of.begin(); i < of.size() && of[i] == l; i++)
                if (int r = g(words[i].first, words[i].second); r >= 2 || r < 0) y[i] = r >= 2, many[l] += x[i * k + 1] >= 0;
        }
    });
    vector<double> weight(of.size());
    for (size_t i = 0; i < of.size(); i++) weight[i] = min(1., MOST / max(1., many[of[i]]));
    // Which branch a language is of. Those of none are in two more groups.
    vector<string> group(langs.size());
    for (size_t l = 0; l < langs.size(); l++) {
        group[l] = l % 2 ? "x" : "y";
        for (auto& b: BRANCHES) {
            istringstream f(b);
            const vector<string> all{istream_iterator<string>(f), {}};
            if (count(all.begin(), all.end(), langs[l])) group[l] = all[0];
        }
    }
    set<string> some(group.begin(), group.end());
    vector<string> groups(some.begin(), some.end());
    groups.push_back("all");
    // Pairs that no other language says anything of have -1 there.
    vector<uint32_t> told;
    for (uint32_t i = 0; i < of.size(); i++)
        if (y[i] < 2 && x[i * k + 1] >= 0) told.push_back(i);
    vector<float> own(told.size() * k), start(told.size());
    vector<uint8_t> yes(told.size());
    vector<double> heavy(told.size());
    for (size_t j = 0; j < told.size(); j++) copy_n(x.begin() + told[j] * k, k, own.begin() + j * k), start[j] = x[told[j] * k], yes[j] = y[told[j]], heavy[j] = weight[told[j]];
    const How how{120, 7, .08, 5, 300, WAY};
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
            models[m] = Learner(steps, how).learn(rows, yes, heavy, start);
            models[m].base = 0;
            models[m].save(out + "/" + groups[m] + ".8.txt", numbers);
        }
    });
    ofstream folds(out + "/folds");
    for (size_t l = 0; l < langs.size(); l++) folds << langs[l] << '\t' << out << '/' << group[l] << ".8.txt\n";
    vector<double> after(of.size());
    for (size_t i = 0; i < of.size(); i++) {
        const float* own = &x[i * k];
        after[i] = own[0];
        if (own[1] >= 0) after[i] += models[find(groups.begin(), groups.end(), group[of[i]]) - groups.begin()].odds([&](int f) { return own[f]; });
    }
    // Strangers before and after among as many right pairs, in all or in one language.
    auto tell = [&](const string& name, auto&& in) {
        vector<uint32_t> all;
        double known = 0, spoken = 0;
        for (uint32_t i = 0; i < of.size(); i++)
            if (y[i] < 2 && in(i)) all.push_back(i), known++, spoken += x[i * k + 1] >= 0;
        if (known < 500) return;
        sort(all.begin(), all.end(), [&](uint32_t a, uint32_t b) { return after[a] > after[b]; });
        printf("%s\t%.0f\t%.0f %%", name.c_str(), known, 100 * spoken / known);
        for (double c: CUTS) {
            double right = 0, before = 0, now = 0, need;
            for (uint32_t i: all)
                if (x[i * k] >= log(c / (1 - c))) (y[i] ? right : before) += weight[i];
            need = right;
            for (uint32_t i: all) {
                if (y[i] && (need -= weight[i]) < 0) break;
                now += y[i] ? 0 : weight[i];
            }
            printf("\t%.2f: %.1f %% of %.0f, strangers %.0f to %.0f (%+.0f %%)", c, 100 * right / max(1., right + before), right, before, now, 100 * (now / max(1., before) - 1));
        }
        puts("");
    };
    tell("all", [](uint32_t) { return true; });
    for (size_t l = 0; l < langs.size(); l++) tell(langs[l], [&](uint32_t i) { return of[i] == l; });
}
