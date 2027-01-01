// Teaches the trees that work on webs as they are, on sheets that `shared` has written out of these:
// teach heads|ways <gold> <sheet>[,<sheet>…] <out> [<trees> <leaves>]
//
// heads: what the best known words of two families say of two others (`shared heads --out`), trees 9. They add to what the web believes already,
//        and the more the best known words go together the more likely the others are.
// ways:  how likely a word is that only third words lead to, by the ways to it (`shared ways`), trees 2. They come on top of what the origins of both
//        families say. The other words of the lists are in <sheet>.row.tsv: what the looks say of them stands, so nothing is taught with them, and it is
//        only told how right whole lists are.
//
// <sheet>.eye.tsv and <sheet>.eye.x have pairs that somebody has judged by eye, most of them words of whose origins nobody has written. What is taught by
// known origins alone is too sure of the others, so these weigh twice as much as all known ones in the heads, and for the ways they tell how much of their
// odds is to be believed. Pairs marked with "1*" and "0*" were not taken by chance: many of them are there because a web was wrong about them.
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
#include <random>
#include <set>
#include <sstream>

using namespace std;

/// Languages of one branch share too much to judge one by the other.
const vector<string> BRANCHES = {"de nl sv da no nb nn is af en gsw nds yi fy lb fo ang", "fr es it pt la oc ca ro gl scn ast an", "ru pl cs sk sl hr sr sh bs mk uk bg be dsb hsb", "fi et hu", "tr az uz kk ky tt tk", "lt lv", "ga gd cy br"};
/// What sets the two kinds apart: the number of their file, which way each number may go (as many as there are, see `NAMES` in related/heads.rs, `WAYS`,
/// `SIZE` and `THIRD` in related/shared.rs), how many trees and leaves, and how much the pairs of a language weigh together at most. In the heads that is
/// how many are taken: the trees only mend what is there, and a few pairs of many words tell as much.
struct Kind {
    int file;
    vector<int> way;
    int trees, leaves;
    double most;
    How how() const { return file == 9 ? How{trees, leaves, .06, 10, 100, way} : How{trees, leaves, .06, 5, 200, way}; }
};
const map<string, Kind> KINDS = {
    {"heads", {9, {0, 1, 1, 1, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1}, 150, 12, 1000}},
    {"ways", {2, {1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0}, 240, 15, 8000}},
};
/// Pairs of a sheet of few dictionaries weigh this part of the others.
const double FEW = getenv("FEW") ? atof(getenv("FEW")) : .5;
/// The pairs judged by eye weigh so many times as much as all others, one of known origins this part of one of unknown ones, and a picked one that of one
/// taken by chance.
const double EYE = getenv("EYE") ? atof(getenv("EYE")) : 2, KNOWN = .3, PICKED = .5;
/// So many pairs of a word at most are among those that teach the heads.
const int EACH = 4;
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
    // 1: akin, 0: strangers, 2: nobody knows. What somebody has judged by eye comes after all the others. `picked`: and was not taken by chance.
    vector<uint8_t> y, picked;
    map<string, uint32_t> number;
    size_t rows = 0;
    for (uint32_t s = 0; s < 2 * sheets.size(); s++) {
        const bool eye = s >= sheets.size();
        const string name = sheets[s % sheets.size()] + (eye ? ".eye" : "");
        ifstream names(name + ".tsv");
        for (string l; getline(names, l);) {
            vector<string> row;
            stringstream cells(l);
            for (string c; getline(cells, c, '\t');) row.push_back(c);
            const string& lang = row[0];
            if (parts.empty() || parts.back() != pair(lang, s)) parts.emplace_back(lang, s);
            auto [at, fresh] = number.emplace(lang, langs.size());
            if (fresh) langs.push_back(lang);
            sheet.push_back(s % sheets.size()), part.push_back(parts.size() - 1), of.push_back(at->second), words.emplace_back(row[1], row[2]);
            start.push_back(heads ? 0 : atof(row[3].c_str())), y.push_back(eye ? row.back()[0] == '1' : 2), picked.push_back(eye && row.back().size() > 1);
        }
        const size_t before = x.size();
        x.resize(of.size() * k);
        ifstream(name + ".x", ios::binary).read((char*)(x.data() + before), (x.size() - before) * 4);
        if (!eye) rows = of.size();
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
    vector<double> many(parts.size());
    vector<uint8_t> origins(of.size());
    atomic<size_t> next{0};
    each(min<size_t>(thread::hardware_concurrency(), parts.size()), [&](size_t) {
        for (size_t p; (p = next++) < parts.size();) {
            const string& l = parts[p].first;
            Gold g(gold, l == "no" ? "nb" : l == "sr" || l == "hr" || l == "bs" ? "sh" : l);
            if (!g.there) continue;
            for (size_t i = lower_bound(part.begin(), part.end(), p) - part.begin(); i < part.size() && part[i] == p; i++)
                if (int r = g(words[i].first, words[i].second); r >= 2 || r < 0) {
                    origins[i] = 1;
                    if (i < rows) y[i] = r >= 2, many[p]++;
                }
            for (auto& j : judged)
                if (j.part == p)
                    if (int r = g(j.a, j.b); r >= 2 || r < 0) j.y = r >= 2;
        }
    });
    vector<double> weight(of.size());
    for (size_t i = 0; i < rows; i++) weight[i] = (sheet[i] ? FEW : 1.) * min(1., kind.most / max(1., many[part[i]]));
    for (size_t i = rows; i < of.size(); i++) weight[i] = (sheet[i] ? FEW : 1.) * (origins[i] ? KNOWN : 1) * (picked[i] ? PICKED : 1);
    // Those that teach, and how much each weighs in it.
    vector<uint32_t> told;
    vector<double> heavy;
    if (heads) {
        vector<uint32_t> all;
        for (uint32_t i = 0; i < rows; i++)
            if (y[i] < 2) all.push_back(i);
        shuffle(all.begin(), all.end(), mt19937_64(1));
        vector<double> taken(parts.size());
        map<pair<uint32_t, string>, int> of_word;
        for (uint32_t i : all)
            if (taken[part[i]] < kind.most && of_word[{part[i], words[i].first}]++ < EACH) taken[part[i]]++, told.push_back(i), heavy.push_back(sheet[i] ? FEW : 1.);
        const double known = accumulate(heavy.begin(), heavy.end(), 0.), judged = accumulate(weight.begin() + rows, weight.end(), 0.);
        for (size_t i = rows; i < of.size(); i++) told.push_back(i), heavy.push_back(weight[i] * EYE * known / judged);
        printf("taught by %zu pairs of known origins and %zu judged by eye, one of these weighs %.1f\n", size_t(known), of.size() - rows, EYE * known / judged);
    } else {
        for (uint32_t i = 0; i < rows; i++)
            if (y[i] < 2) told.push_back(i), heavy.push_back(weight[i]);
    }
    // At the same belief more of the picked pairs are strangers. That is laid beside while the trees learn, or they would take it for something that all
    // pairs have: two numbers for either kind say how much its belief is worth, by Newton's method, held near to 0 and 1.
    auto worth = [&](bool some) {
        double a = 0, b = 1;
        for (int round = 0; round < 50; round++) {
            double ga = .1 * a, gb = b - 1, aa = .1, ab = 0, bb = 1;
            for (size_t i = rows; i < of.size(); i++) {
                if (picked[i] != some || origins[i]) continue;
                const double z = start[i], p = 1 / (1 + exp(-a - b * z)), h = p * (1 - p);
                ga += p - y[i], gb += (p - y[i]) * z, aa += h, ab += h * z, bb += h * z * z;
            }
            const double d = aa * bb - ab * ab;
            // No step is long, or it may run away.
            a -= clamp((bb * ga - ab * gb) / d, -.5, .5), b -= clamp((aa * gb - ab * ga) / d, -.5, .5);
        }
        return pair(a, b);
    };
    const auto [a, b] = worth(false);
    const auto [c, d] = worth(true);
    if (heads) printf("a belief is worth %.2f %+.2f of itself, and where pairs were picked %.2f %+.2f\n", a, b, c, d);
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
    vector<float> own(told.size() * k), begin(told.size());
    vector<uint8_t> yes(told.size());
    for (size_t j = 0; j < told.size(); j++) copy_n(x.begin() + told[j] * k, k, own.begin() + j * k), begin[j] = start[told[j]], yes[j] = y[told[j]];
    for (size_t j = 0; heads && j < told.size(); j++)
        if (picked[told[j]]) begin[j] += c - a + (d - b) * begin[j];
    const How how = kind.how();
    const Steps steps(own, k, thread::hardware_concurrency());
    vector<Model> models(groups.size());
    vector<int> numbers(k);
    iota(numbers.begin(), numbers.end(), 0);
    // Which part of the odds of the trees is to be believed, and what comes to it, by some pairs that were judged by eye and taken by chance: two numbers
    // that are held near to 1 and 0, by Newton's method.
    auto believed = [&](const vector<uint32_t>& eye, const Model& m) {
        double part = 1, more = 0;
        vector<double> z;
        for (uint32_t i : eye) z.push_back(m.odds([&](int f) { return x[i * k + f]; }));
        for (int round = 0; round < 30; round++) {
            double a = (part - 1), b = .1 * more, aa = 1, ab = 0, bb = .1;
            for (size_t j = 0; j < eye.size(); j++) {
                const uint32_t i = eye[j];
                const double w = origins[i] ? KNOWN : 1, p = 1 / (1 + exp(-start[i] - part * z[j] - more)), h = w * p * (1 - p);
                a += w * (p - y[i]) * z[j], b += w * (p - y[i]), aa += h * z[j] * z[j], ab += h * z[j], bb += h;
            }
            const double d = aa * bb - ab * ab;
            part -= (bb * a - ab * b) / d, more -= (aa * b - ab * a) / d;
        }
        return pair(part, more);
    };
    next = 0;
    each(min<size_t>(thread::hardware_concurrency(), groups.size()), [&](size_t) {
        for (size_t m; (m = next++) < groups.size();) {
            vector<uint32_t> others;
            for (uint32_t j = 0; j < told.size(); j++)
                if (group[of[told[j]]] != groups[m]) others.push_back(j);
            models[m] = Learner(steps, how).learn(others, yes, heavy, begin);
            if (heads) models[m].base = 0;
            else {
                vector<uint32_t> eye;
                for (uint32_t i = rows; i < of.size(); i++)
                    if (group[of[i]] != groups[m] && !picked[i]) eye.push_back(i);
                const auto [part, more] = believed(eye, models[m]);
                models[m].base = models[m].base * part + more;
                for (auto& t : models[m].trees)
                    for (auto& n : t) n.value *= part;
                if (groups[m] == "all") printf("of the odds %.2f is believed, and %+.2f comes to it, as %zu pairs judged by eye have it\n", part, more, eye.size());
            }
            models[m].save(out + "/" + groups[m] + end, numbers);
        }
    });
    ofstream folds(out + "/folds");
    for (size_t l = 0; l < langs.size(); l++) folds << langs[l] << '\t' << out << '/' << group[l] << end << '\n';
    vector<double> after(of.size());
    for (uint32_t i = 0; i < of.size(); i++) {
        const float* own = &x[i * k];
        if (y[i] < 2) after[i] = start[i] + models[find(groups.begin(), groups.end(), group[of[i]]) - groups.begin()].odds([&](int f) { return own[f]; });
    }
    // How many of those that are believed in are right. For the heads also: how many strangers there are among as many right pairs, before and after.
    auto tell = [&](const string& name, auto&& in, size_t least_of_them = 500) {
        vector<uint32_t> all;
        for (uint32_t i = 0; i < of.size(); i++)
            if (y[i] < 2 && in(i)) all.push_back(i);
        if (all.size() < least_of_them) return;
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
    for (uint32_t s = 0; s < sheets.size(); s++) {
        tell("all, sheet " + to_string(s + 1), [&](uint32_t i) { return i < rows && sheet[i] == s; });
        tell("judged by eye, taken by chance, of unknown origins", [&](uint32_t i) { return i >= rows && sheet[i] == s && !picked[i] && !origins[i]; }, 50);
        tell("judged by eye, taken by chance, of known origins", [&](uint32_t i) { return i >= rows && sheet[i] == s && !picked[i] && origins[i]; }, 50);
    }
    for (size_t l = 0; l < langs.size(); l++) tell(langs[l], [&](uint32_t i) { return i < rows && !sheet[i] && of[i] == l; });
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
            for (uint32_t i = 0; i < rows; i++)
                if (y[i] < 2 && sheet[i] == s && after[i] >= least) n[part[i]][2 + y[i]]++;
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
