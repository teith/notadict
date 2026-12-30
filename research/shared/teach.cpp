// Teaches the trees that decide in the web of related words, with nothing but a compiler: c++ -O3 -std=c++17 -pthread teach.cpp -o teach
//
// teach first <lists> <eye> <out> <sheets of all dictionaries> [<sheets of smaller collections>…] [+ <the same of others>]…
// teach second <lists> <eye> <out> <sheets of all dictionaries> [<sheets of smaller collections>…] [+ <the same of others>]…
// teach order <lists> <eye> <out> <lists of words>…
//
// <lists> has akin.tsv, editors.tsv, made.tsv and common.tsv (language, word, "word|word", see linguists.py): the words that belong together,
// those that the editors of Wiktionary name with a word, those that a word is made of, and those of the first ones that are common; and
// halves.tsv, which puts the words into two halves. <eye>: pairs judged by eye (word, other word, 1 akin, 0 not, -1 unknown). Sheets are
// what `shared web` writes without models or with those of the first step alone, lists what it writes with all.
//
// Each step writes <language>.<step>.txt, taught by the other languages only: so it is for languages that nobody has lists for. half0.<step>.txt
// and half1.<step>.txt are taught by all languages, but without the words of that half: so it is for words that no list has. all.<step>.txt is
// taught by everything. Boosting by histograms with trees that grow where the gain is greatest and constraints that hold them monotone, as in
// LightGBM and scikit-learn.
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <functional>
#include <iostream>
#include <iterator>
#include <map>
#include <memory>
#include <numeric>
#include <queue>
#include <random>
#include <set>
#include <sstream>
#include <string>
#include <thread>
#include <unordered_map>
#include <unordered_set>
#include <vector>

using namespace std;
using Strings = vector<string>;
namespace fs = filesystem;

static Strings split(const string& s, char at) {
    Strings out;
    size_t from = 0;
    for (size_t i; (i = s.find(at, from)) != string::npos; from = i + 1) out.push_back(s.substr(from, i - from));
    out.push_back(s.substr(from));
    return out;
}
static Strings words(const string& s) {
    istringstream in(s);
    return {istream_iterator<string>(in), {}};
}

const Strings LANGS = words("deu fra pol fin eng spa nld"), MORE = words("ces hun lat tur"), OTHERS = words("all half0 half1");
const Strings WAYS = words("p1 best second sum ways inside over begins ends alike short voice rule vowels coda gain scarce rest own first last"), ORDER = words("p p1 dc own ln inside start least voices rel pop vop called voice rule");
// More of these never makes a pair less likely, more of those never makes it more likely. In how many dictionaries and languages two
// words have a common translation is not among them: synonyms have it in nearly all, relatives in some.
const Strings UP = words("z front start su al whole rare trust r1 l1 r2 l2 rt nw fw aw mw mw2 nk fk ak mk pk family p1 best second sum ways over"), DOWN = words("none none_of");
// How common the words are and how they begin helps inside of a language and misleads in the next one. That an article names the other word says
// little as long as it is not known why.
const Strings LEFT_OUT = words("dfw dfc pa pb samep named");
// What a word is made of counts so much more than what the editors name beside it, and so much counts which relatives are common words.
const double BASE = 2, COMMON = 1;
const array<double, 7> BELIEFS = {0, 0.03, 0.1, 0.25, 0.5, 0.75, 1.01};

/// What stands in the next line of a file, with "ss" for "ß": to the web "Schloß" and "Schloss" are one word.
static bool next(istream& f, Strings& out) {
    string s;
    if (!getline(f, s)) return false;
    for (size_t i = 0; (i = s.find("ß", i)) != string::npos; i += 2) s.replace(i, 2, "ss");
    out = split(s, '\t');
    return true;
}
static bool in(const Strings& all, const string& x) { return find(all.begin(), all.end(), x) != all.end(); }
static size_t at(const Strings& all, const string& x) {
    auto i = find(all.begin(), all.end(), x);
    if (i == all.end()) throw runtime_error("no number " + x);
    return i - all.begin();
}
/// Everything at once, each in a thread.
static void each(size_t n, const function<void(size_t)>& f) {
    vector<thread> all;
    for (size_t i = 0; i < n; i++) all.emplace_back([&, i] { f(i); });
    for (auto& t : all) t.join();
}

// Trees.

struct Node {
    int of = -1;
    float to = 0;
    int left = 0, right = 0;
    double value = 0;
};
struct Model {
    double base = 0;
    vector<vector<Node>> trees;
    double odds(const function<float(int)>& x) const {
        double z = base;
        for (auto& t : trees) {
            int i = 0;
            while (t[i].of >= 0) i = x(t[i].of) <= t[i].to ? t[i].left : t[i].right;
            z += t[i].value;
        }
        return z;
    }
    /// As `Trees::read` reads them. `numbers`: where the values stand that they ask for.
    void save(const string& path, const vector<int>& numbers) const {
        FILE* f = fopen(path.c_str(), "w");
        fprintf(f, "%.6f %zu\n", base, trees.size());
        for (auto& t : trees) {
            fprintf(f, "%zu\n", t.size());
            for (auto& n : t) n.of < 0 ? fprintf(f, "-1 0 0 0 %.6f\n", n.value) : fprintf(f, "%d %.7g %d %d 0\n", numbers[n.of], n.to, n.left, n.right);
        }
        fclose(f);
    }
};
struct How {
    int trees, leaves;
    double rate, calm;
    uint32_t least;
    vector<int> way;  // 1: may only go up with this number, -1: only down
};
/// What is learned from: a line for each example. If several questions were asked about one, `y` is the part of their weight that says yes:
/// to learn from that is the same as to learn from each of them.
struct Examples {
    vector<float> x, y;
    vector<double> weight;
    void add(const Examples& o) {
        x.insert(x.end(), o.x.begin(), o.x.end());
        y.insert(y.end(), o.y.begin(), o.y.end());
        weight.insert(weight.end(), o.weight.begin(), o.weight.end());
    }
};

struct Bin {
    double g = 0, h = 0;
    uint32_t n = 0;
};
class Learner {
    static constexpr int BINS = 255;
    struct Leaf {
        int node;
        uint32_t from, to;
        vector<Bin> bins;
        double g, h, low, high, value;
        // The best way to part it.
        double gain = 0;
        int of = -1, bin = 0;
        Bin left;
    };
    const How& how;
    size_t n, k;
    vector<vector<uint8_t>> bins;
    vector<vector<float>> cuts;
    vector<uint32_t> order;
    vector<double> g, h;

    double best(double sg, double sh, double low, double high) const { return min(high, max(low, -sg / (sh + how.calm + 1e-15))); }
    vector<Bin> count(uint32_t from, uint32_t to) const {
        vector<Bin> out(k * 256);
        for (size_t f = 0; f < k; f++) {
            const uint8_t* b = bins[f].data();
            Bin* at = &out[f * 256];
            for (uint32_t i = from; i < to; i++) {
                uint32_t r = order[i];
                Bin& x = at[b[r]];
                x.g += g[r], x.h += h[r], x.n++;
            }
        }
        return out;
    }
    void look(Leaf& l) const {
        l.gain = 0, l.of = -1;
        uint32_t size = l.to - l.from;
        if (size < 2 * how.least || l.h < 1e-3) return;
        double now = l.g * l.value;
        for (size_t f = 0; f < k; f++) {
            Bin left;
            const Bin* at = &l.bins[f * 256];
            for (size_t b = 0; b < cuts[f].size(); b++) {
                left.g += at[b].g, left.h += at[b].h, left.n += at[b].n;
                if (left.n < how.least) continue;
                if (size - left.n < how.least) break;
                double rg = l.g - left.g, rh = l.h - left.h;
                if (left.h < 1e-3) continue;
                if (rh < 1e-3) break;
                double x = best(left.g, left.h, l.low, l.high), y = best(rg, rh, l.low, l.high);
                if ((how.way[f] > 0 && x > y) || (how.way[f] < 0 && x < y)) continue;
                double gain = now - left.g * x - rg * y;
                if (gain > l.gain) l.gain = gain, l.of = f, l.bin = b, l.left = left;
            }
        }
    }

public:
    Learner(const Examples& e, const How& how) : how(how), n(e.y.size()), k(how.way.size()), bins(k), cuts(k), order(n), g(n), h(n) {
        for (size_t f = 0; f < k; f++) {
            vector<float> all(n);
            for (size_t i = 0; i < n; i++) all[i] = e.x[i * k + f];
            sort(all.begin(), all.end());
            vector<float> one = all;
            one.erase(unique(one.begin(), one.end()), one.end());
            auto& c = cuts[f];
            if (one.size() <= BINS) {
                for (size_t i = 1; i < one.size(); i++) c.push_back((one[i - 1] + one[i]) / 2);
            } else {
                for (int i = 1; i < BINS; i++) {
                    double at = double(i) / BINS * (n - 1);
                    c.push_back((all[size_t(floor(at))] + all[size_t(ceil(at))]) / 2);
                }
                c.erase(unique(c.begin(), c.end()), c.end());
            }
            bins[f].resize(n);
            for (size_t i = 0; i < n; i++) bins[f][i] = lower_bound(c.begin(), c.end(), e.x[i * k + f]) - c.begin();
        }
    }
    Model learn(const Examples& e) {
        double all = 0, right = 0;
        for (size_t i = 0; i < n; i++) all += e.weight[i], right += e.weight[i] * e.y[i];
        Model m;
        m.base = log(right / (all - right));
        vector<double> z(n, m.base);
        for (int round = 0; round < how.trees; round++) {
            for (size_t i = 0; i < n; i++) {
                double p = 1 / (1 + exp(-z[i]));
                g[i] = (p - e.y[i]) * e.weight[i], h[i] = p * (1 - p) * e.weight[i];
            }
            iota(order.begin(), order.end(), 0);
            vector<Node> t(1);
            vector<Leaf> leaves(1);
            Leaf& top = leaves[0];
            top = {0, 0, uint32_t(n), count(0, n), 0, 0, -1e300, 1e300, 0};
            for (int b = 0; b < 256; b++) top.g += top.bins[b].g, top.h += top.bins[b].h;
            top.value = best(top.g, top.h, top.low, top.high);
            look(top);
            while (int(leaves.size()) < how.leaves) {
                size_t i = max_element(leaves.begin(), leaves.end(), [](auto& a, auto& b) { return a.gain < b.gain; }) - leaves.begin();
                if (leaves[i].of < 0) break;
                Leaf from = std::move(leaves[i]);
                const uint8_t* b = bins[from.of].data();
                uint32_t middle = stable_partition(order.begin() + from.from, order.begin() + from.to, [&](uint32_t r) { return b[r] <= from.bin; }) - order.begin();
                Leaf left{int(t.size()), from.from, middle, {}, from.left.g, from.left.h, from.low, from.high, 0}, right{int(t.size()) + 1, middle, from.to, {}, from.g - from.left.g, from.h - from.left.h, from.low, from.high, 0};
                left.value = best(left.g, left.h, from.low, from.high), right.value = best(right.g, right.h, from.low, from.high);
                if (int way = how.way[from.of]) {
                    double half = (left.value + right.value) / 2;
                    (way > 0 ? left.high : left.low) = half, (way > 0 ? right.low : right.high) = half;
                }
                Node& node = t[from.node];
                node.of = from.of, node.to = cuts[from.of][from.bin], node.left = left.node, node.right = right.node;
                t.resize(t.size() + 2);
                // The lesser one is counted, the other one is what is left.
                Leaf &less = middle - from.from < from.to - middle ? left : right, &more = &less == &left ? right : left;
                less.bins = count(less.from, less.to);
                more.bins = std::move(from.bins);
                for (size_t j = 0; j < more.bins.size(); j++) more.bins[j].g -= less.bins[j].g, more.bins[j].h -= less.bins[j].h, more.bins[j].n -= less.bins[j].n;
                look(left), look(right);
                leaves[i] = std::move(left);
                leaves.push_back(std::move(right));
            }
            for (auto& l : leaves) {
                t[l.node].value = l.value * how.rate;
                for (uint32_t i = l.from; i < l.to; i++) z[order[i]] += t[l.node].value;
            }
            m.trees.push_back(std::move(t));
        }
        return m;
    }
};

// What is right.

using Named = unordered_map<string, unordered_set<string>>;
static Named named(const string& path, const string& lang) {
    Named out;
    ifstream f(path);
    if (!f) throw runtime_error("no " + path);
    for (Strings s; next(f, s);)
        if (s.size() == 3 && s[0] == lang)
            for (auto& w : split(s[2], '|')) out[s[1]].insert(w);
    return out;
}

/// The half that a word is in, and the one that a model has not seen, if that is what it is for.
static int half(const Named& halves, const string& word) {
    auto h = halves.find(word);
    return h != halves.end() && h->second.count("1");
}
static int without(const string& model) {
    return model == "half0" ? 0 : model == "half1" ? 1 : -1;
}

/// Pairs of a language with what the web knows of them.
struct Sheet {
    Strings names;
    vector<array<string, 2>> pairs;
    vector<float> x;
    Sheet(const string& folder, const string& lang) {
        ifstream n(folder + "/names"), t(folder + "/" + lang + ".tsv"), f(folder + "/" + lang + ".x", ios::binary);
        for (string w; n >> w;) names.push_back(w);
        for (Strings s; next(t, s);) {
            pairs.push_back({s[0], s[1]});
        }
        x.resize(pairs.size() * names.size());
        f.read(reinterpret_cast<char*>(x.data()), x.size() * 4);
        if (size_t(f.gcount()) != x.size() * 4) throw runtime_error(folder + " " + lang + " has not enough numbers");
    }
    float get(size_t i, size_t of) const { return x[i * names.size() + of]; }
};

/// What is right in it: 1, 0 or -1 if nobody knows, and weights that make up for how the pairs were picked.
struct Taught {
    string lang;
    unique_ptr<Sheet> sheet;
    vector<uint8_t> listed, holds, kind, sea, half;
    vector<int8_t> eye, right;
    vector<double> weight;

    Taught(const string& lists, const string& judged, const string& folder, const string& lang) : lang(lang), sheet(new Sheet(folder, lang)) {
        Named akin = named(lists + "/akin.tsv", lang), halves = named(lists + "/halves.tsv", lang);
        unordered_map<string, int8_t> seen;
        ifstream f(judged + "/" + lang + ".tsv");
        for (Strings s; next(f, s);) {
            seen[min(s[0], s[1]) + "\t" + max(s[0], s[1])] = stoi(s[2]);
        }
        size_t n = sheet->pairs.size();
        listed.resize(n), eye.resize(n), holds.resize(n), kind.resize(n), sea.resize(n), half.resize(n), right.resize(n), weight.resize(n);
        auto v = [&](const char* name) { return at(sheet->names, name); };
        size_t after = v("after"), before = v("before"), cut = v("cut"), su = v("su"), mw = v("mw"), langs = v("langs"), nk = v("nk"), nw = v("nw"), comp = v("comp"), front = v("front"), pa = v("pa"), samep = v("samep"), none_of = v("none_of");
        for (size_t i = 0; i < n; i++) {
            auto& [a, b] = sheet->pairs[i];
            auto x = [&](size_t of) { return sheet->get(i, of); };
            if (auto w = akin.find(a); w != akin.end()) listed[i] = w->second.count(b);
            auto j = seen.find(min(a, b) + "\t" + max(a, b));
            eye[i] = j == seen.end() ? -2 : j->second;
            half[i] = ::half(halves, a);
            holds[i] = x(after) > 0 || x(before) > 0;
            // Of what kind the pairs are, for the weights: words that share a usual beginning and little else, and words whose texts agree
            // much better than their letters were judged apart. And three that no text speaks for, where letters agree by chance most often: one
            // word ends or begins with the other behind something unknown, a beginning is left out of one of them, both have the same beginning.
            bool cuts = x(cut) > 0, alone = x(langs) == 0 && x(nk) == 0 && x(nw) == 0;
            bool odd = holds[i] && x(comp) == 0 && x(front) == 0, left = !holds[i] && x(pa) > 0 && x(samep) == 0 && x(none_of) >= 1;
            kind[i] = alone && odd ? 4 : alone && left ? 5 : alone && !holds[i] && cuts && x(su) >= 4 ? 6 : cuts && x(su) < 4 ? 2 : !cuts && x(su) < 5.5 && x(mw) >= 6 ? 3 : holds[i];
        }
    }
    /// Lists do not have everything, so pairs without them count as the judged ones of the same belief say.
    void weigh(const vector<double>& belief, bool far) {
        const double most = 150;
        const int beyond = BELIEFS.size();
        size_t best = far ? at(sheet->names, "best") : 0, over = far ? at(sheet->names, "over") : 0;
        map<pair<int, int>, array<double, 2>> many;
        vector<int> layer(belief.size());
        for (size_t i = 0; i < belief.size(); i++) {
            layer[i] = upper_bound(BELIEFS.begin(), BELIEFS.end(), belief[i]) - BELIEFS.begin() - 1;
            // The sea of strangers: hardly one akin among them.
            sea[i] = !listed[i] && !holds[i] && layer[i] == 0;
            if (far && sea[i] && sheet->get(i, best) >= 0.5 && sheet->get(i, over) >= 3) sea[i] = 0, layer[i] = beyond;
            right[i] = listed[i] ? 1 : eye[i] >= 0 ? eye[i] : sea[i] ? 0 : -1;
            weight[i] = listed[i] || sea[i];
            if (!listed[i] && !sea[i]) many[{kind[i], layer[i]}][0]++, many[{kind[i], layer[i]}][1] += eye[i] >= 0;
        }
        for (size_t i = 0; i < belief.size(); i++)
            if (!listed[i] && !sea[i] && eye[i] >= 0) {
                auto& m = many[{kind[i], layer[i]}];
                weight[i] = min(layer[i] == beyond ? 2 * most : most, m[0] / m[1]);
            }
    }
};

/// The pairs to learn from, but for those of the half `left`. Every language weighs the same, whatever it has.
static Examples pick(const Sheet& sheet, const vector<int8_t>& right, vector<double> weight, const vector<uint8_t>& sea, const vector<uint8_t>& listed, const vector<uint8_t>& half, int left, const vector<size_t>& of) {
    mt19937 rng(1);
    for (size_t i = 0; i < weight.size(); i++)
        if (half[i] == left) weight[i] = 0;
    for (auto [group, most] : {pair(&sea, 5000), pair(&listed, 3000)}) {
        vector<size_t> all;
        for (size_t i = 0; i < right.size(); i++)
            if (right[i] >= 0 && weight[i] > 0 && (*group)[i]) all.push_back(i);
        if (all.size() > size_t(most)) {
            shuffle(all.begin(), all.end(), rng);
            for (size_t i = 0; i < all.size(); i++) weight[all[i]] *= i < size_t(most) ? double(all.size()) / most : 0;
        }
    }
    Examples e;
    double sum = 0;
    for (size_t i = 0; i < right.size(); i++)
        if (right[i] >= 0 && weight[i] > 0) {
            for (size_t f : of) e.x.push_back(sheet.get(i, f));
            e.y.push_back(right[i]);
            e.weight.push_back(weight[i]);
            sum += right[i] * weight[i];
        }
    for (auto& w : e.weight) w *= 3000 / max(1.0, sum);
    return e;
}

/// Mean precision over all pairs that are akin, without the sea.
static double precision(const Taught& t, const vector<double>& belief) {
    vector<size_t> k;
    for (size_t i = 0; i < belief.size(); i++)
        if (t.right[i] >= 0 && t.weight[i] > 0 && !t.sea[i]) k.push_back(i);
    stable_sort(k.begin(), k.end(), [&](size_t a, size_t b) { return belief[a] > belief[b]; });
    double hits = 0, all = 0, sum = 0;
    for (size_t i : k) {
        all += t.weight[i];
        if (t.right[i]) hits += t.weight[i], sum += t.weight[i] * hits / all;
    }
    return sum / hits;
}

/// The first two steps: whether two words are akin.
static void decide(int step, const string& lists, const string& judged, const string& out, const vector<Strings>& folders) {
    const bool far = step == 2;
    vector<pair<size_t, unique_ptr<Taught>>> all;
    Strings langs;
    for (size_t i = 0; i < folders.size(); i++)
        for (auto& l : LANGS)
            if (fs::exists(folders[i][0] + "/" + l + ".x")) all.emplace_back(i, nullptr), langs.push_back(l);
    each(all.size(), [&](size_t i) { all[i].second.reset(new Taught(lists, judged, folders[all[i].first][0], langs[i])); });
    // The numbers of the first look stand before those of the second one.
    const Strings& known = all[0].second->sheet->names;
    Strings names;
    vector<size_t> of;
    for (auto& n : known)
        if (far ? in(WAYS, n) : !in(LEFT_OUT, n) && !in(WAYS, n)) names.push_back(n), of.push_back(at(known, n));
    if (far) {
        names = WAYS;
        for (size_t i = 0; i < WAYS.size(); i++) of[i] = at(known, WAYS[i]);
    }
    vector<int> numbers(names.size()), way(names.size());
    for (size_t i = 0; i < names.size(); i++) numbers[i] = far ? i : of[i], way[i] = in(UP, names[i]) - in(DOWN, names[i]);
    How how = far ? How{200, 8, 0.08, 2, 30, way} : How{150, 15, 0.08, 2, 30, way};
    auto believe = [&](const Model& m, const Sheet& s) {
        vector<double> p(s.pairs.size());
        for (size_t i = 0; i < p.size(); i++) p[i] = 1 / (1 + exp(-m.odds([&](int f) { return s.get(i, of[f]); })));
        return p;
    };
    auto fit = [&](const function<void(Examples&)>& gather) {
        Examples e;
        gather(e);
        Learner l(e, how);
        return l.learn(e);
    };
    // What the pairs stand for depends on what is believed of them, so that is learned in turns.
    for (auto& [_, t] : all) {
        vector<double> p(t->sheet->pairs.size());
        size_t a = at(known, far ? "p1" : "any"), b = far ? a : at(known, "named");
        for (size_t i = 0; i < p.size(); i++) p[i] = far ? t->sheet->get(i, a) : t->sheet->get(i, a) + t->sheet->get(i, b) > 0 ? 0.5 : 0.05;
        t->weigh(p, far);
    }
    auto picked = [&](const string& model) {
        return [&, model](Examples& e) {
            for (auto& [_, t] : all)
                if (t->lang != model) e.add(pick(*t->sheet, t->right, t->weight, t->sea, t->listed, t->half, without(model), of));
        };
    };
    for (int turn = 0; turn < (far ? 2 : 3); turn++) {
        vector<Model> models(LANGS.size());
        each(LANGS.size(), [&](size_t i) { models[i] = fit(picked(LANGS[i])); });
        each(all.size(), [&](size_t i) {
            auto& t = *all[i].second;
            t.weigh(believe(models[at(LANGS, t.lang)], *t.sheet), far);
        });
    }
    // The same pairs seen through smaller collections: all, and without each half.
    struct Part {
        string lang;
        array<Examples, 3> e;
    };
    vector<Part> small;
    vector<pair<string, const Taught*>> parts;
    for (auto& [i, t] : all)
        for (size_t j = 1; j < folders[i].size(); j++)
            if (fs::exists(folders[i][j] + "/" + t->lang + ".x")) parts.emplace_back(folders[i][j], t.get());
    small.resize(parts.size());
    for (size_t from = 0; from < parts.size(); from += 8)
        each(min<size_t>(8, parts.size() - from), [&](size_t i) {
            auto& [folder, t] = parts[from + i];
            Sheet s(folder, t->lang);
            unordered_map<string, uint32_t> where;
            for (size_t k = 0; k < t->sheet->pairs.size(); k++) where[t->sheet->pairs[k][0] + "\t" + t->sheet->pairs[k][1]] = k;
            size_t n = s.pairs.size();
            vector<int8_t> right(n, -1);
            vector<double> weight(n);
            vector<uint8_t> sea(n), listed(n), half(n);
            for (size_t k = 0; k < n; k++)
                if (auto j = where.find(s.pairs[k][0] + "\t" + s.pairs[k][1]); j != where.end()) right[k] = t->right[j->second], weight[k] = t->weight[j->second], sea[k] = t->sea[j->second], listed[k] = t->listed[j->second], half[k] = t->half[j->second];
            small[from + i].lang = t->lang;
            for (int left = -1; left < 2; left++) small[from + i].e[left + 1] = pick(s, right, weight, sea, listed, half, left, of);
        });
    Strings targets = LANGS;
    for (auto& m : OTHERS) targets.push_back(m);
    vector<Model> models(targets.size());
    each(targets.size(), [&](size_t i) {
        const string& l = targets[i];
        models[i] = fit([&](Examples& e) {
            picked(l)(e);
            for (auto& s : small)
                if (s.lang != l) e.add(s.e[without(l) + 1]);
        });
        models[i].save(out + "/" + l + "." + to_string(step) + ".txt", numbers);
    });
    // By models that have not seen the language, and by those that have not seen the word.
    vector<string> told(all.size());
    each(all.size(), [&](size_t i) {
        auto& t = *all[i].second;
        vector<double> p[] = {believe(models[at(targets, t.lang)], *t.sheet), believe(models[at(targets, "half0")], *t.sheet), believe(models[at(targets, "half1")], *t.sheet)};
        for (size_t k = 0; k < p[1].size(); k++)
            if (t.half[k]) p[1][k] = p[2][k];
        told[i] = t.lang + " mean precision " + to_string(precision(t, p[0])).substr(0, 5) + ", if the language is known " + to_string(precision(t, p[1])).substr(0, 5);
    });
    for (auto& t : told) cout << t << endl;
}

/// The third step: which relatives stand first. Lists of a language, and which words of them should stand first: those that the editors of
/// the English Wiktionary name, above all the one that the word is made of, and common words before rare ones.
static void order(const string& lists, const string& out, const Strings& folders) {
    struct List {
        string lang;
        array<Examples, 2> e;
    };
    vector<List> all;
    Strings langs = LANGS;
    langs.insert(langs.end(), MORE.begin(), MORE.end());
    for (auto& lang : langs) {
        Named editors = named(lists + "/editors.tsv", lang), made = named(lists + "/made.tsv", lang), common = named(lists + "/common.tsv", lang), halves = named(lists + "/halves.tsv", lang);
        for (auto& folder : folders) {
            ifstream f(folder + "/" + lang + ".top.tsv");
            unordered_map<string, vector<size_t>> of;
            Examples one;
            vector<array<bool, 3>> right;
            vector<uint8_t> half;
            for (Strings s; next(f, s);) {
                auto n = editors.find(s[0]), m = made.find(s[0]), c = common.find(s[0]);
                bool enough = n != editors.end() && n->second.size() >= 3;
                if (s.size() != ORDER.size() + 3) throw runtime_error(folder + " " + lang + " has other numbers");
                if (stof(s[2]) < 0.2 || (!enough && m == made.end() && c == common.end())) continue;
                of[s[0]].push_back(right.size());
                one.x.push_back(stof(s[2]));
                // The next number is the place that it had.
                for (size_t i = 4; i < s.size(); i++) one.x.push_back(stof(s[i]));
                half.push_back(::half(halves, s[0]));
                right.push_back({n != editors.end() && n->second.count(s[1]), m != made.end() && m->second.count(s[1]), c != common.end() && c->second.count(s[1])});
            }
            if (right.empty()) continue;
            // The three questions about each list.
            size_t n = right.size();
            vector<double> yes(n), weight(n);
            for (int what = 0; what < 3; what++) {
                double sum = 0;
                vector<double> here(n);
                for (auto& [w, lines] : of) {
                    double hits = 0;
                    for (size_t i : lines) hits += right[i][what];
                    auto e = editors.find(w);
                    double much = 0;
                    if (what == 0 && e != editors.end() && e->second.size() >= 3) much = 1 / sqrt(max(1.0, hits));
                    if (what && hits) much = 1 / sqrt(what == 1 ? lines.size() : hits);
                    for (size_t i : lines) here[i] = much, sum += much;
                }
                for (size_t i = 0; i < n; i++) {
                    here[i] *= array<double, 3>{1, BASE, COMMON}[what] * 1e4 / max(sum, 1e-9);
                    weight[i] += here[i], yes[i] += here[i] * right[i][what];
                }
            }
            List l{lang, {}};
            for (size_t i = 0; i < n; i++)
                if (weight[i] > 0) {
                    Examples& e = l.e[half[i]];
                    e.x.insert(e.x.end(), one.x.begin() + i * ORDER.size(), one.x.begin() + (i + 1) * ORDER.size());
                    e.y.push_back(yes[i] / weight[i]);
                    e.weight.push_back(weight[i]);
                }
            all.push_back(std::move(l));
        }
    }
    How how{200, 15, 0.06, 5, 30, vector<int>(ORDER.size())};
    how.way[0] = how.way[1] = how.way[at(ORDER, "called")] = 1;
    vector<int> numbers(ORDER.size());
    iota(numbers.begin(), numbers.end(), 0);
    for (auto& m : OTHERS) langs.push_back(m);
    // Some of them at a time, as millions of lines take much memory.
    for (size_t from = 0; from < langs.size(); from += 6)
        each(min<size_t>(6, langs.size() - from), [&](size_t i) {
            const string& lang = langs[from + i];
            Examples e;
            for (auto& l : all)
                for (int h = 0; h < 2; h++)
                    if (l.lang != lang && h != without(lang)) e.add(l.e[h]);
            Learner learner(e, how);
            // It has them in its own way now.
            vector<float>().swap(e.x);
            learner.learn(e).save(out + "/" + lang + ".3.txt", numbers);
        });
}

int main(int n, char** v) {
    if (n < 6) return fprintf(stderr, "teach first|second|order <lists> <eye> <out> <folders>…\n"), 2;
    string step = v[1], lists = v[2], judged = v[3], out = v[4];
    fs::create_directories(out);
    vector<Strings> folders(1);
    for (int i = 5; i < n; i++) {
        if (string(v[i]) == "+") folders.emplace_back();
        else folders.back().push_back(v[i]);
    }
    step == "order" ? order(lists, out, folders[0]) : decide(step == "second" ? 2 : 1, lists, judged, out, folders);
}
