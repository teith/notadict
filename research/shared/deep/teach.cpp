// Teaches the trees of the later looks with what origins say of pairs of words, on the sheets that round.sh makes:
// c++ -O3 -std=c++17 -pthread teach.cpp -o teach
//
// teach first <out> <sheets>: trees 4, for the look at all that families have in common, and trees 5, for
//     what dictionaries state of origins, which begin with the odds of trees 4;
// teach second <out> <sheets>: trees 2, for the ways through third words, out of sheets of the second
//     state, and trees 6, which add to their odds what is stated of whole families. Both are only asked of words that no look has laid side by side,
//     for what the looks say stands, so these alone teach them.
// teach look <out> <sheets> [<trees>]: trees 1, for the first look, out of sheets that were made without any trees: all pairs that it sees of some
//     words. With other trees it is said what these make of the same pairs.
//
// Before look and first trees are taught that know nothing but letters, 0, and a part of what they say is laid beside while the others are taught, see ASIDE.
//
// Each language is judged by trees that saw neither it nor a near one: <lang>.<n>.txt. all.<n>.txt is taught by everything. Then it is said how
// many strangers are among as many pairs as hold 50, 70, 85 and 95 % of the relatives, in each language, and how many are right by belief.
// Beside <lang>.x there are <lang>.gold, what origins say of each pair (see gold.cpp), and <lang>.w, what each one stands for.
// Pairs of the test stand for nothing there. They teach the trees of other languages all the same.
// Folders inside of the sheets hold what a few dictionaries of each language make of all pairs of some words, by their number and a letter, "10b"; "m"
// is one that explains the words in their own language. All of a language together teach SMALL times as much as the large one does. "free" is what another
// collection makes of its own pairs, and teaches as much as the first one: what holds for both of them holds for dictionaries that neither has.
#include "../trees.hpp"
#include <array>
#include <atomic>
#include <cstdlib>
#include <fcntl.h>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <iterator>
#include <map>
#include <random>
#include <set>
#include <sstream>
#include <stdexcept>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>
#include <utility>

using namespace std;
using Strings = vector<string>;
namespace fs = filesystem;

static Strings words(const string& s) {
    istringstream in(s);
    return {istream_iterator<string>(in), {}};
}
// What one of these teaches of itself it would teach of the others too.
const vector<Strings> NEAR = {words("nno dan swe nor nob isl"),
                              words("hrv srp slv bul mkd"),
                              words("ces slk pol"),
                              words("spa por cat glg ita"),
                              words("nld afr deu gsw yid"),
                              words("rus ukr bel"),
                              words("fra oci"),
                              words("lit lav"),
                              words("fin est"),
                              words("tur aze kaz uzb tat")};
const Strings WAYS = words("p1 best second sum ways inside over begins ends alike short voice rule vowels coda gain scarce rest own first last lists voices");
const Strings FAMILIES = words("offcos offbest offmany offown owidecos owidebest owideown ofsmin owsmin offlike offshared");
/// What letters alone say of two words: none of these numbers knows what any dictionary says of either.
const Strings LETTERS = words("none z after before turn front comp least gap start su al pa pb samep often odds whole cut rare trust");
/// Words that look alike are akin more often than not. Trees that are taught with all pairs of some words find that out at once and trust it: they held rat
/// and rate, foi and foie for relatives, and not rogar and ruego, which is the other way round for a linguist, to whom likeness is only where the question
/// begins. So trees that know nothing but letters are taught before. While the others are taught, what those say is laid beside, and it is not there when
/// they are asked: they learn what is known beyond the letters (He, Zha and Wang 2019, "Unlearn Dataset Bias in Natural Language Inference by Fitting the
/// Residual"). But where no dictionary has both words nobody could say anything else, and letters are all there is. So all of it is laid beside only
/// where BOTH dictionaries have both words, and a part where fewer do. ASIDE=<part> and BOTH=<dictionaries> try others; with ASIDE=0 nothing is.
const double ASIDE = getenv("ASIDE") ? atof(getenv("ASIDE")) : 1, BOTH = getenv("BOTH") ? atof(getenv("BOTH")) : 8;
/// What the sheets have of two words that no look has laid side by side, see `UNSEEN` in related/shared.rs. What was refused has a little more.
const float UNSEEN = .0301f;
/// Origins are the last numbers, and this is the first of them. Then how many dictionaries state any, and how surely one warns of taking the words for akin.
const string STATED = "owner", BOOKS = "obooks", WARNED = "owarn";
/// The set of another collection.
const string OTHER = "free";
/// How large a collection is says something as far as this. Beyond it the number would only tell which language it is, as only English has four
/// hundred dictionaries, and the trees would learn the faults of its labels.
const map<string, float> LARGE = {{"lists", 30}, {"voices", 30}, {BOOKS, 10}};
/// Pairs of a language that teach, those of the test apart, and what all of them count for at most.
const size_t PAIRS = getenv("PAIRS") ? atoi(getenv("PAIRS")) : 9000;
const double WEIGHT = 8000;
/// So many times as much all sheets of a few dictionaries teach together. 0: they teach nothing.
const double SMALL = getenv("SMALL") ? atof(getenv("SMALL")) : 2;
const size_t FOLDS = 8;

template <class T> static vector<T> file(const string& path) {
    ifstream f(path, ios::binary | ios::ate);
    if (!f) return {};
    vector<T> out(size_t(f.tellg()) / sizeof(T));
    f.seekg(0);
    f.read(reinterpret_cast<char*>(out.data()), out.size() * sizeof(T));
    return out;
}

struct Sheet {
    string lang;
    /// Empty for all dictionaries.
    string set;
    /// Whether these are the pairs of the words of the test.
    bool test;
    size_t k = 0, bytes = 0;
    const float* x = nullptr;
    vector<int8_t> gold;
    vector<float> weight;
    /// Pairs of which it is known whether they are akin.
    vector<uint32_t> known;
    Sheet(const string& folder, const string& set, const string& lang, size_t k, bool test)
        : lang(lang), set(set), test(test), k(k), gold(file<int8_t>(folder + "/" + lang + ".gold")), weight(file<float>(folder + "/" + lang + ".w")) {
        int f = open((folder + "/" + lang + ".x").c_str(), O_RDONLY);
        struct stat s;
        if (f < 0 || fstat(f, &s) || size_t(s.st_size) != gold.size() * k * 4) throw runtime_error(folder + " " + lang + " has not as many numbers as pairs");
        if ((bytes = s.st_size)) x = static_cast<const float*>(mmap(nullptr, bytes, PROT_READ, MAP_PRIVATE, f, 0));
        close(f);
        if (weight.empty()) weight.assign(gold.size(), 1);
        for (size_t i = 0; i < gold.size(); i++)
            if ((gold[i] >= 2 || gold[i] < 0) && !weight[i] == test) known.push_back(i);
    }
    Sheet(const Sheet&) = delete;
    Sheet(Sheet&& o)
        : lang(o.lang), set(o.set), test(o.test), k(o.k), bytes(exchange(o.bytes, 0)), x(o.x), gold(std::move(o.gold)), weight(std::move(o.weight)),
          known(std::move(o.known)) {}
    ~Sheet() {
        if (bytes) munmap(const_cast<float*>(x), bytes);
    }
    const float* row(size_t i) const { return x + i * k; }
    bool akin(size_t i) const { return gold[i] >= 2; }
    /// How many dictionaries.
    string size() const { return set.substr(0, isdigit(set[0]) ? set.find_first_not_of("0123456789") : 1); }
};

struct All {
    Strings names;
    vector<Sheet> sheets;
    size_t teaching = 0;
    map<string, size_t> fold;
    /// How many sheets of a few dictionaries each language has, twice.
    map<string, size_t> small;
    vector<pair<size_t, float>> large;
    /// Numbers that the trees do not get, to see what they are good for: WITHOUT=<name>,<name>…
    vector<size_t> without;
    All(const string& all) {
        std::set<string> sets = {""};
        for (auto& e: fs::directory_iterator(all))
            if (fs::exists(e.path() / "names")) sets.insert(e.path().filename());
        for (bool test: {false, true}) {
            for (auto& s: sets) {
                const string folder = all + "/" + s;
                ifstream f(folder + "/names");
                Strings own{istream_iterator<string>(f), {}};
                if (!names.empty() && own != names) throw runtime_error("the sheets have different numbers");
                names = own;
                std::set<string> langs;
                for (auto& e: fs::directory_iterator(folder))
                    if (e.path().extension() == ".gold") langs.insert(e.path().stem());
                for (auto& l: langs) sheets.emplace_back(folder, s, l, names.size(), test), small[l] += !s.empty() && s != OTHER;
            }
            if (!test) teaching = sheets.size();
        }
        for (size_t i = 0; i < names.size(); i++)
            if (auto l = LARGE.find(names[i]); l != LARGE.end()) large.emplace_back(i, l->second);
        istringstream none(getenv("WITHOUT") ? getenv("WITHOUT") : "");
        for (string name; getline(none, name, ',');) without.push_back(at(name));
        // Near languages go together, the largest first to where the least is.
        map<string, vector<string>> groups;
        map<string, size_t> size;
        for (auto& s: sheets) {
            string of = s.lang;
            for (auto& n: NEAR)
                if (find(n.begin(), n.end(), of) != n.end()) of = n[0];
            size[of] += min(s.known.size(), size_t(PAIRS * share(s)));
            groups[of].push_back(s.lang);
        }
        vector<pair<size_t, string>> order;
        for (auto& g: size) order.emplace_back(g.second, g.first);
        sort(order.rbegin(), order.rend());
        array<size_t, FOLDS> full{};
        for (auto& g: order) {
            size_t f = min_element(full.begin(), full.end()) - full.begin();
            full[f] += g.first;
            for (auto& l: groups[g.second]) fold[l] = f;
        }
    }
    /// Which part a sheet has in what one of all dictionaries teaches.
    double share(const Sheet& s) const { return s.set.empty() || s.set == OTHER ? 1 : 2.0 * SMALL / small.at(s.lang); }
    /// The numbers of a pair as they teach.
    vector<float> row(const float* x) const {
        vector<float> out(x, x + names.size());
        for (auto& [i, most] : large) out[i] = min(out[i], most);
        for (size_t i: without) out[i] = 0;
        return out;
    }
    size_t at(const string& name) const {
        auto i = find(names.begin(), names.end(), name);
        if (i == names.end()) throw runtime_error("no number " + name);
        return i - names.begin();
    }
};
static double odds(double p) {
    p = min(max(p, 1e-4), 1 - 1e-4);
    return log(p / (1 - p));
}

/// A step: what it is taught with, and what comes of it for all pairs whose origins are known.
struct Step {
    const All& all;
    /// The odds of each known pair of each sheet by trees that saw no language near to it.
    vector<vector<float>> now;
    Step(const All& all, const function<double(const float*)>& first) : all(all), now(all.sheets.size()) {
        for (size_t s = 0; s < now.size(); s++)
            for (uint32_t i: all.sheets[s].known) now[s].push_back(first(all.sheets[s].row(i)));
    }
    /// The odds that are laid beside while trees are taught, if there are any, which part of them at most, and which number says how many dictionaries
    /// have both words.
    const vector<vector<float>>* beside = nullptr;
    double part = 0;
    size_t both = 0;
    /// `view`: what the trees get of a pair with such odds, or nothing if they are not asked. `adds`: they add to these odds.
    void teach(const string& out, int number, const How& how, bool adds, const function<bool(const float*, float, vector<float>&)>& view, const vector<int>& numbers) {
        mt19937 dice(1);
        vector<float> x, start;
        vector<uint8_t> y;
        vector<double> weight;
        vector<size_t> fold;
        for (size_t s = 0; s < now.size(); s++) {
            const Sheet& sheet = all.sheets[s];
            vector<uint32_t> some(sheet.known.size());
            if (some.empty()) continue;
            iota(some.begin(), some.end(), 0);
            const double share = all.share(sheet);
            if (some.size() > PAIRS * share) shuffle(some.begin(), some.end(), dice), some.resize(size_t(PAIRS * share)), sort(some.begin(), some.end());
            size_t from = y.size();
            for (uint32_t j: some) {
                uint32_t i = sheet.known[j];
                if (!view(all.row(sheet.row(i)).data(), now[s][j], x)) continue;
                y.push_back(sheet.akin(i)), weight.push_back(sheet.test ? 1 : sheet.weight[i]), start.push_back((adds ? now[s][j] : 0) + (beside ? float(part * min(1.0, sheet.row(i)[both] / BOTH) * (*beside)[s][j]) : 0)), fold.push_back(all.fold.at(sheet.lang));
            }
            double sum = accumulate(weight.begin() + from, weight.end(), 0.0);
            for (size_t i = from; i < y.size(); i++) weight[i] *= min(1.0, WEIGHT * share / sum);
        }
        const size_t threads = max(1u, thread::hardware_concurrency());
        const Steps steps(x, how.way.size(), threads);
        vector<float>().swap(x);
        array<Model, FOLDS + 1> models;
        atomic<size_t> next = 0;
        each(min(threads, FOLDS + 1), [&](size_t) {
            for (size_t f; (f = next++) <= FOLDS;) {
                // The one that is taught by all takes longest.
                f = FOLDS - f;
                vector<uint32_t> rows;
                for (size_t i = 0; i < y.size(); i++)
                    if (fold[i] != f) rows.push_back(i);
                models[f] = Learner(steps, how).learn(rows, y, weight, adds || beside ? start : vector<float>());
            }
        });
        const string end = "." + to_string(number) + ".txt";
        models[FOLDS].save(out + "/all" + end, numbers);
        for (auto& l: all.fold) models[l.second].save(out + "/" + l.first + end, numbers);
        next = 0;
        each(threads, [&](size_t) {
            vector<float> own;
            for (size_t s; (s = next++) < now.size();) {
                const Sheet& sheet = all.sheets[s];
                const Model& m = models[all.fold.at(sheet.lang)];
                for (size_t j = 0; j < sheet.known.size(); j++) {
                    own.clear();
                    if (!view(all.row(sheet.row(sheet.known[j])).data(), now[s][j], own)) continue;
                    now[s][j] = (adds ? now[s][j] : 0) + m.odds([&](int i) { return own[i]; });
                }
            }
        });
        say(("trees " + to_string(number)).c_str());
    }
    /// The sheets of the test, for all pairs that have been picked by nobody.
    void say(const char* what) const {
        std::set<string> sizes;
        for (size_t s = all.teaching; s < now.size(); s++) sizes.insert(all.sheets[s].size());
        for (auto& size: sizes) say(what, size);
    }
    void say(const char* what, const string& size) const {
        const array<double, 4> parts = {.5, .7, .85, .95};
        array<double, 4> sum{};
        const array<double, 7> bands = {.95, .9, .85, .8, .65, .5, .2};
        array<array<double, 2>, 7> right{};
        // What a reader would see: how many are right from a belief on, and how many of the relatives are there.
        const array<double, 4> limits = {.95, .8, .65, .2};
        array<array<double, 3>, 4> seen_right{};
        size_t n = 0;
        printf("%s, %s dictionaries: strangers in %% among as many pairs as hold 50/70/85/95 %% of the relatives\n  ", what,
               size.empty()  ? "all"
               : size == "m" ? "single"
                             : size.c_str());
        for (size_t s = all.teaching; s < now.size(); s++) {
            const Sheet& sheet = all.sheets[s];
            if (sheet.size() != size) continue;
            vector<uint32_t> order(now[s].size());
            iota(order.begin(), order.end(), 0);
            stable_sort(order.begin(), order.end(), [&](uint32_t a, uint32_t b) { return now[s][a] > now[s][b]; });
            double akin = 0, seen = 0;
            for (uint32_t i: sheet.known) akin += sheet.akin(i);
            if (akin < 100 || sheet.known.size() - akin < 20) continue;
            if (size.empty()) printf("%s", sheet.lang.c_str());
            size_t part = 0;
            for (size_t i = 0; i < order.size() && part < parts.size(); i++) {
                seen += sheet.akin(sheet.known[order[i]]);
                for (; part < parts.size() && seen >= parts[part] * akin; part++) {
                    double bad = 100 * (1 - seen / (i + 1));
                    sum[part] += bad;
                    if (size.empty()) printf("%c%.1f", part ? '/' : ' ', bad);
                }
            }
            if (size.empty()) printf("  ");
            n++;
            array<array<double, 2>, 7> own{};
            for (size_t i = 0; i < now[s].size(); i++) {
                double p = 1 / (1 + exp(-now[s][i]));
                size_t b = 0;
                while (b < bands.size() && p < bands[b]) b++;
                if (b < bands.size()) own[b][0]++, own[b][1] += sheet.akin(sheet.known[i]);
            }
            for (size_t b = 0; b < bands.size(); b++)
                if (own[b][0] >= 10) right[b][0]++, right[b][1] += own[b][1] / own[b][0];
            for (size_t l = 0; l < limits.size(); l++) {
                double all = 0, good = 0;
                for (size_t b = 0; b < bands.size() && bands[b] >= limits[l]; b++) all += own[b][0], good += own[b][1];
                if (all) seen_right[l][0]++, seen_right[l][1] += good / all;
                seen_right[l][2] += good / akin;
            }
        }
        printf("%smean of %zu sheets %.2f/%.2f/%.2f/%.2f; right by belief", size.empty() ? "\n  " : "", n, sum[0] / n, sum[1] / n, sum[2] / n, sum[3] / n);
        for (size_t b = 0; b < bands.size(); b++) printf(" %g: %.1f", bands[b], 100 * right[b][1] / right[b][0]);
        printf("; from");
        for (size_t l = 0; l < limits.size(); l++) printf(" %g on %.1f right with %.1f of the relatives", limits[l], 100 * seen_right[l][1] / seen_right[l][0], 100 * seen_right[l][2] / n);
        printf("\n");
        fflush(stdout);
    }
};

static Model model(const string& path) {
    ifstream f(path);
    Model m;
    size_t n, k;
    if (!(f >> m.base >> n)) throw runtime_error("no trees in " + path);
    while (n-- && f >> k) {
        m.trees.emplace_back(k);
        for (Node& x: m.trees.back()) f >> x.of >> x.to >> x.left >> x.right >> x.value;
    }
    return m;
}

int main(int n, char** v) {
    if (n != 4 && n != 5) return fprintf(stderr, "teach look|first|second <out> <sheets>\n"), 2;
    const string step = v[1], out = v[2];
    fs::create_directories(out);
    const All all(v[3]);
    printf("%zu languages, %zu numbers\n", all.fold.size(), all.names.size());
    auto range = [](size_t from, size_t to) {
        vector<int> all(to - from);
        iota(all.begin(), all.end(), int(from));
        return all;
    };
    // What letters alone say of each pair, by trees that saw no language near to it.
    vector<vector<float>> letters;
    const double part = step == "look" || step == "first" ? ASIDE : 0;
    if (part > 0) {
        vector<int> of;
        for (auto& l: LETTERS) of.push_back(int(all.at(l)));
        Step alone(all, [](const float*) { return 0; });
        alone.teach(
            out, 0, {150, 15, .1, 5, 60, vector<int>(of.size())}, false,
            [&](const float* x, float, vector<float>& to) {
                for (int i: of) to.push_back(x[i]);
                return true;
            },
            of);
        letters = std::move(alone.now);
    }
    auto lay_beside = [&](Step& s) {
        if (part > 0) s.beside = &letters, s.part = part, s.both = all.at("nb");
    };
    if (step == "look") {
        if (n == 5) {
            const Model m = model(v[4]);
            Step(all, [&](const float* x) { return m.odds([&](int i) { return x[i]; }); }).say("these trees");
        }
        Step now(all, [](const float*) { return 0; });
        lay_beside(now);
        const int trees = getenv("TREES") ? atoi(getenv("TREES")) : 255, leaves = getenv("LEAVES") ? atoi(getenv("LEAVES")) : 31;
        now.teach(
            out, 1, {trees, leaves, .1, 5, 60, vector<int>(all.names.size())}, false,
            [&](const float* x, float, vector<float>& to) { return to.insert(to.end(), x, x + all.names.size()), true; }, range(0, all.names.size()));
        return 0;
    }
    Step now(all, [first = all.at("p1")](const float* x) { return odds(x[first]); });
    now.say("by itself");
    lay_beside(now);
    if (step == "first") {
        const size_t end = all.names.size(), stated = find(all.names.begin(), all.names.end(), STATED) - all.names.begin();
        now.teach(
            out, 4, {240, 31, .1, 5, 60, vector<int>(stated)}, false, [&](const float* x, float, vector<float>& to) { return to.insert(to.end(), x, x + stated), true; },
            range(0, stated));
        if (stated == end) return 0;
        How how{100, 12, .1, 10, 100, vector<int>(end - stated + 1)};
        how.way[0] = 1;
        if (all.names.back() == WARNED) how.way.back() = -1;
        // Languages without any dictionary that states origins do not teach what is to be thought of these.
        now.teach(
            out, 5, how, false,
            [&](const float* x, float odds, vector<float>& to) {
                if (all_of(x + stated, x + end, [](float x) { return x == 0; })) return false;
                to.push_back(odds);
                return to.insert(to.end(), x + stated, x + end), true;
            },
            range(0, end - stated + 1));
    } else {
        vector<size_t> ways, families;
        for (auto& w: WAYS) ways.push_back(all.at(w));
        How how{240, 15, .08, 5, 60, vector<int>(ways.size())};
        fill(how.way.begin(), how.way.begin() + 4, 1);
        now.teach(
            out, 2, how, false,
            [&](const float* x, float, vector<float>& to) {
                if (x[ways[0]] > UNSEEN) return false;
                for (size_t w: ways) to.push_back(x[w]);
                return true;
            },
            range(0, ways.size()));
        if (find(all.names.begin(), all.names.end(), STATED) == all.names.end()) return 0;
        for (auto& f: FAMILIES) families.push_back(all.at(f));
        const size_t least = all.at("ofsmin");
        const size_t books = all.at(BOOKS);
        now.teach(
            out, 6, {100, 12, .1, 10, 100, vector<int>(families.size() + 1)}, true,
            [&](const float* x, float, vector<float>& to) {
                // Nothing is asked of families of which nothing is stated.
                if (x[ways[0]] > UNSEEN || !(x[least] > 0)) return false;
                for (size_t f: families) to.push_back(x[f]);
                to.push_back(x[books]);
                return true;
            },
            range(0, families.size() + 1));
    }
}
