// How right the lists are that `shared circles` has written out of webs: lists <gold> <lists>…
//
// For each limit how many words of a list are right and how much of a hundred, and how many lists have a stranger. For each file after the first one
// also how many strangers are left when it shows as many right words as that one: fewer strangers for fewer relatives is no gain. "mean" has each
// language count as much as any other, "all" each word.
#include "../gold.hpp"
#include <array>
#include <cmath>
#include <iostream>
#include <memory>
#include <numeric>
#include <set>
#include <sstream>

using namespace std;

const array<double, 5> CUTS = {.95, .9, .8, .65, .5};
struct Row {
    double p;
    bool right;
    size_t list;
};
static string plain(string s) {
    for (size_t i = 0; (i = s.find("ß", i)) != string::npos; i += 2) s.replace(i, 2, "ss");
    return s;
}
int main(int n, char** v) {
    if (n < 3) return cerr << "lists <gold> <lists>…\n", 1;
    map<string, vector<vector<Row>>> of;
    map<string, vector<size_t>> many;
    for (int f = 2; f < n; f++) {
        ifstream in(v[f]);
        string lang, line;
        unique_ptr<Gold> gold;
        while (getline(in, line)) {
            stringstream head(line);
            string l, word;
            size_t rows = 0;
            getline(head, l, '\t'), getline(head, word, '\t'), head >> rows;
            if (l != lang || !gold) gold = make_unique<Gold>(v[1], l == "no" ? "nb" : l == "sr" || l == "hr" || l == "bs" ? "sh" : l), lang = l;
            auto &all = of[l], &lists = of[l];
            all.resize(n - 2), many[l].resize(n - 2);
            size_t own = many[l][f - 2]++;
            string first;
            for (size_t i = 0; i < rows && getline(in, line); i++) {
                stringstream row(line);
                string w;
                double p = 0;
                getline(row, w, '\t'), row >> p;
                w = plain(w);
                if (!i) first = w;
                else if (int r = gold->there ? (*gold)(first, w) : 0; r >= 2 || r < 0) lists[f - 2].push_back({p, r >= 2, own});
            }
        }
    }
    // How many strangers there are for each right word, before and now, summed up over all languages: there each one counts as much as another.
    vector<array<array<double, 2>, CUTS.size()>> every(n - 2);
    auto tell = [&](const string& name, const vector<vector<Row>>& files, const vector<size_t>& asked) {
        for (size_t f = 0; f < files.size(); f++) {
            printf("%s\t%s\t%zu", name.c_str(), v[f + 2], asked[f]);
            auto all = files[f];
            sort(all.begin(), all.end(), [](auto& a, auto& b) { return a.p > b.p; });
            for (size_t i = 0; i < CUTS.size(); i++) {
                const double c = CUTS[i];
                size_t right = 0, wrong = 0, need = 0, now = 0;
                set<size_t> some, bad;
                for (auto& r: all)
                    if (r.p >= c) (r.right ? right : wrong)++, some.insert(r.list), r.right ? void() : void(bad.insert(r.list));
                printf("\t%.2f: %.1f %%, %.2f a word, %zu strangers in %.1f %% of the lists", c, 100. * right / max<size_t>(1, right + wrong), double(right) / max<size_t>(1, asked[f]), wrong, 100. * bad.size() / max<size_t>(1, some.size()));
                if (!f) continue;
                size_t before = 0;
                for (auto& r: files[0])
                    if (r.p >= c) need += r.right, before += !r.right;
                const double each = 1. / max<size_t>(1, need);
                for (auto& r: all) {
                    if (r.right && !need--) break;
                    now += !r.right;
                }
                every[f][i][0] += each * before, every[f][i][1] += each * now;
                printf(", as many right: %zu for %zu (%+.0f %%)", now, before, 100. * (double(now) / max<size_t>(1, before) - 1));
            }
            puts("");
        }
    };
    vector<vector<Row>> all(n - 2);
    vector<size_t> asked(n - 2);
    size_t lists = 0;
    for (auto& [l, files]: of) {
        if (accumulate(files.begin(), files.end(), size_t(0), [](size_t s, auto& f) { return s + f.size(); }) < 100) continue;
        for (size_t f = 0; f < files.size(); f++) {
            for (auto r: files[f]) all[f].push_back({r.p, r.right, r.list + lists});
            asked[f] += many[l][f];
        }
        lists += *max_element(many[l].begin(), many[l].end());
        tell(l, files, many[l]);
    }
    for (size_t f = 1; f < every.size(); f++) {
        printf("mean\t%s", v[f + 2]);
        for (size_t i = 0; i < CUTS.size(); i++) printf("\t%.2f: %+.0f %%", CUTS[i], 100. * (every[f][i][1] / max(1e-9, every[f][i][0]) - 1));
        puts("");
    }
    tell("all", all, asked);
}
