// Teaches how likely two words of one meaning in two languages are of one origin: teach <trees> <known>…
//
// <known> has lines of what `judge ask` says of two words (more than 0: of one origin, less: strangers), their languages, and the numbers that
// `shared sound-pairs` writes, see round.sh. Most numbers may only speak for one origin or only against it. How good the trees are is told for each file by
// such as have seen no language of the branch that is asked, in no pair, and beside them what a formula says that each pair is looked at with first.
#include "../trees.hpp"
#include <array>
#include <fstream>
#include <iostream>
#include <iterator>
#include <map>
#include <random>
#include <sstream>

using namespace std;

/// Languages of one branch share too much to judge one by the other. Those of no branch are one more.
const vector<string> BRANCHES = {"de nl sv da no nb nn is af en gsw nds yi fy lb fo ang", "fr es it pt la oc ca ro gl scn ast an", "ru pl cs sk sl hr sr sh bs mk uk bg be dsb hsb", ""};
/// As `numbers` in the core has them, see engine/related/shared/sounds.rs, and which way each may go.
const vector<string> NAMES = {"letters", "said", "third", "sum", "root", "length", "each", "ahead", "ahead2", "pairs", "pairs2"};
const vector<int> WAY = {1, 1, 1, 1, 1, 0, 1, 1, 1, 0, 0};
/// Only so many pairs of two languages teach, or a few of them would say everything.
const size_t MOST = 8000;
/// Below this the letters of any two languages say little.
const float HARD = 6;

/// How often a right pair stands before a wrong one, and how many right ones there are if so many of a hundred have to be right.
string told(vector<pair<double, bool>> all) {
    sort(all.begin(), all.end(), [](auto& a, auto& b) { return a.first > b.first; });
    double right = 0, pairs = 0, seen = 0, at90 = 0, at95 = 0;
    for (auto& [p, yes] : all) {
        seen++, yes ? right++ : pairs += right;
        if (right >= .9 * seen) at90 = right;
        if (right >= .95 * seen) at95 = right;
    }
    char line[160];
    snprintf(line, sizeof line, "AUC %.4f, of %.0f right ones %4.1f %% where 90 of 100 are right, %4.1f %% where 95 are", pairs / right / (seen - right), right, 100 * at90 / right, 100 * at95 / right);
    return line;
}

int main(int n, char** v) {
    if (n < 3) return cerr << "teach <trees> <known>…\n", 1;
    const size_t k = WAY.size();
    auto number = [](const char* name, int other) { const char* own = getenv(name); return own ? atoi(own) : other; };
    const How how{number("TREES", 120), number("LEAVES", 12), .1, 5, 200, WAY};
    vector<float> x;
    vector<uint8_t> yes;
    vector<array<int, 2>> branches;
    vector<int> file;
    map<string, vector<uint32_t>> by;  // the pairs of a file and two languages
    auto branch = [&](const string& lang) {
        for (size_t b = 0; b + 1 < BRANCHES.size(); b++) {
            istringstream s(BRANCHES[b]);
            if (count(istream_iterator<string>(s), {}, lang)) return int(b);
        }
        return int(BRANCHES.size()) - 1;
    };
    for (int i = 2; i < n; i++) {
        ifstream in(v[i]);
        for (string line, one, other; getline(in, line);) {
            istringstream s(line);
            int code;
            s >> code >> one >> other;
            if (!code) continue;
            for (float f; s >> f;) x.push_back(f);
            by[to_string(i) + ' ' + one + ' ' + other].push_back(yes.size());
            yes.push_back(code > 0), branches.push_back({branch(one), branch(other)}), file.push_back(i);
            if (x.size() != yes.size() * k) return cerr << "not " << k << " numbers: " << line << '\n', 1;
        }
    }
    auto of = [&](size_t i, int f) { return x[i * k + f]; };
    // The same pairs of two languages every time.
    vector<uint32_t> some;
    vector<double> weight(yes.size(), 1);
    mt19937 random(7);
    for (auto& [_, all] : by) {
        shuffle(all.begin(), all.end(), random);
        some.insert(some.end(), all.begin(), all.begin() + min(all.size(), MOST));
    }
    sort(some.begin(), some.end());
    printf("%zu known pairs, %zu of one origin, of %zu pairs of languages; %zu teach\n", yes.size(), size_t(count(yes.begin(), yes.end(), 1)), by.size(), some.size());
    const Steps steps(x, k, 4);
    auto touches = [&](size_t i, int b) { return branches[i][0] == b || branches[i][1] == b; };
    vector<vector<double>> odds(BRANCHES.size());
    each(BRANCHES.size(), [&](size_t b) {
        vector<uint32_t> own;
        for (uint32_t i : some) if (!touches(i, b)) own.push_back(i);
        const Model m = Learner(steps, how).learn(own, yes, weight);
        odds[b].resize(yes.size());
        for (size_t i = 0; i < yes.size(); i++) if (touches(i, b)) odds[b][i] = m.odds([&](int f) { return of(i, f); });
    });
    auto said = [](double n, double one, double more) { return n > 0 ? one + more * log(n) : 0; };
    for (int f = 2; f < n; f++) {
        vector<pair<double, bool>> first[2], trees[2];
        map<int, array<double, 2>> bins;
        for (size_t i = 0; i < yes.size(); i++) {
            if (file[i] != f) continue;
            const auto [a, b] = branches[i];
            const double formula = .39 * min(of(i, 0), 11.f) + said(of(i, 1), 1, .1) + said(of(i, 2), .58, .48), p = 1 / (1 + exp(-(odds[a][i] + odds[b][i]) / 2));
            for (int h = 0; h < 2; h++) if (!h || of(i, 0) < HARD) first[h].push_back({formula, yes[i]}), trees[h].push_back({p, yes[i]});
            for (double to : {.5, .6, .7, .8, .9, .95, .98, 1.01}) if (p < to) { bins[int(to * 100)][yes[i]]++; break; }
        }
        if (first[0].empty()) continue;
        printf("== %s\n", v[f]);
        for (int h = 0; h < 2; h++) printf("%s\n  first look  %s\n  trees       %s\n", h ? "letters that say little" : "all", told(first[h]).c_str(), told(trees[h]).c_str());
        for (auto& [to, b] : bins) printf("believed below %.2f: %8.0f, right %.3f\n", to / 100., b[0] + b[1], b[1] / (b[0] + b[1]));
    }
    vector<int> numbers(k);
    iota(numbers.begin(), numbers.end(), 0);
    const Model m = Learner(steps, how).learn(some, yes, weight);
    m.save(v[1], numbers);
    map<string, int> used;
    for (auto& t : m.trees) for (auto& node : t) if (node.of >= 0) used[NAMES[node.of]]++;
    for (auto& [name, times] : used) printf("%s %d  ", name.c_str(), times);
    puts("");
}
