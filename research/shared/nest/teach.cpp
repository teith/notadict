// Teaches which word each word of a family is made of, on the sheets that `shared nest` writes: teach <out> <folder>…
//
// Each language is judged by trees that saw neither it nor a near one, <out>/<lang>.7.txt; all.7.txt is taught by everything. Folders have the same
// languages out of different dictionaries.
#include "../trees.hpp"
#include <array>
#include <atomic>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <iterator>
#include <map>
#include <random>
#include <sstream>

using namespace std;
namespace fs = filesystem;

const vector<string> NEAR = {"es it pt fr la ca ro gl oc", "de nl sv da no nb nn is af en", "ru pl cs uk be bg mk sr hr sh sk sl", "fi et", "tr az", "lt lv"};
/// Words of a language that teach at most, and how much more all wrong bases of a word say than the right one.
const size_t MOST = 4000;
const double WRONG = 3;
/// So many of the wrong ones are looked at.
const size_t SOME = 40;
/// Languages with fewer words are not in the mean.
const size_t FEW = 100;

struct Sheet {
    string lang, folder;
    vector<float> x;
    /// For each word where its lines begin, and for each line whether it is the word that this one is made of (1), a farther one (2), none of these (0),
    /// or nobody knows (3).
    vector<uint32_t> at, own;
    vector<char> right;
    bool made(size_t w) const { return count(right.begin() + at[w], right.begin() + at[w + 1], 1); }
};
int main(int n, char** v) {
    const string out = v[1];
    fs::create_directories(out);
    ifstream names(string(v[2]) + "/names");
    const size_t k = distance(istream_iterator<string>(names), {});
    vector<fs::path> files;
    for (int i = 2; i < n; i++)
        for (auto& e: fs::directory_iterator(v[i]))
            if (e.path().extension() == ".gold") files.push_back(e.path());
    vector<Sheet> all;
    for (auto& f: files) {
        Sheet s;
        s.lang = f.stem(), s.folder = f.parent_path().filename();
        ifstream g(f, ios::binary), x(fs::path(f).replace_extension(".x"), ios::binary);
        for (uint32_t m; g.read((char*)&m, 4);) {
            uint32_t own;
            g.read((char*)&own, 4);
            s.at.push_back(s.right.size()), s.own.push_back(own);
            s.right.resize(s.right.size() + m);
            g.read(s.right.data() + s.at.back(), m);
        }
        s.at.push_back(s.right.size());
        s.x.resize(s.right.size() * k);
        x.read((char*)s.x.data(), s.x.size() * 4);
        all.push_back(std::move(s));
    }
    sort(all.begin(), all.end(), [](auto& a, auto& b) { return tie(a.lang, a.folder) < tie(b.lang, b.folder); });
    auto near = [&](const string& a, const string& b) {
        if (a == b) return true;
        for (auto& g: NEAR) {
            istringstream f(g);
            const vector<string> w{istream_iterator<string>(f), {}};
            if (count(w.begin(), w.end(), a) && count(w.begin(), w.end(), b)) return true;
        }
        return false;
    };
    // Everything as one set of examples, of which each model takes a part.
    vector<float> x;
    vector<uint8_t> y;
    vector<double> weight;
    vector<size_t> of;
    mt19937 dice(1);
    for (size_t l = 0; l < all.size(); l++) {
        auto& s = all[l];
        vector<size_t> some(s.at.size() - 1);
        iota(some.begin(), some.end(), 0);
        if (some.size() > MOST) shuffle(some.begin(), some.end(), dice), some.resize(MOST);
        for (size_t w: some) {
            vector<size_t> right, wrong;
            for (size_t i = s.at[w]; i < s.at[w + 1]; i++)
                if (s.right[i] != 3) (s.right[i] == 1 ? right : wrong).push_back(i);
            if (wrong.size() > SOME) shuffle(wrong.begin(), wrong.end(), dice), wrong.resize(SOME);
            for (auto* lines: {&right, &wrong})
                for (size_t i: *lines) {
                    x.insert(x.end(), s.x.begin() + i * k, s.x.begin() + (i + 1) * k);
                    y.push_back(lines == &right), weight.push_back((lines == &right ? 1 : WRONG) / lines->size() / sqrt(double(some.size())) * 30), of.push_back(l);
                }
        }
    }
    const char* t = getenv("TREES");
    const char* lv = getenv("LEAVES");
    const How how{t ? atoi(t) : 160, lv ? atoi(lv) : 24, .08, 5, 40, vector<int>(k, 0)};
    const Steps steps(x, k, thread::hardware_concurrency());
    vector<string> langs;
    for (auto& s: all)
        if (langs.empty() || langs.back() != s.lang) langs.push_back(s.lang);
    langs.push_back("all");
    vector<Model> models(langs.size());
    atomic<size_t> next{0};
    vector<int> numbers(k);
    iota(numbers.begin(), numbers.end(), 0);
    each(min<size_t>(thread::hardware_concurrency(), models.size()), [&](size_t) {
        for (size_t m; (m = next++) < models.size();) {
            vector<uint32_t> rows;
            for (size_t i = 0; i < y.size(); i++)
                if (langs[m] == "all" || !near(all[of[i]].lang, langs[m])) rows.push_back(i);
            models[m] = Learner(steps, how).learn(rows, y, weight, {});
            models[m].save(out + "/" + langs[m] + ".7.txt", numbers);
        }
    });
    // What comes of it if a word is made of the best one only from this on: words under the right one, words that are made of none and stand alone,
    // and both together.
    const vector<double> LEAST = {-1000, -5, -4, -3.5, -3, -2.5, -2, -1.5, -1, -.5, 0};
    map<string, pair<size_t, vector<array<double, 3>>>> means;
    for (size_t l = 0; l < all.size(); l++) {
        auto& s = all[l];
        const Model& model = models[find(langs.begin(), langs.end(), s.lang) - langs.begin()];
        vector<pair<double, char>> best;
        size_t made = 0;
        for (size_t w = 0; w + 1 < s.at.size(); w++) {
            pair<double, char> b{-1e9, 0};
            for (size_t i = s.at[w]; i < s.at[w + 1]; i++) {
                const float* r = &s.x[i * k];
                b = max(b, {model.odds([&](int f) { return r[f]; }), s.right[i]});
            }
            best.push_back(b), made += s.made(w);
        }
        const size_t alone = best.size() - made;
        printf("%s %s %zu made of others, %zu not;", s.folder.c_str(), s.lang.c_str(), made, alone);
        auto& [langs, mean] = means[s.folder];
        mean.resize(LEAST.size());
        langs += best.size() >= FEW;
        for (size_t t = 0; t < LEAST.size(); t++) {
            size_t ok = 0, none = 0, off = 0;
            for (size_t w = 0; w < best.size(); w++) {
                const bool is = best[w].first >= LEAST[t];
                if (s.made(w)) ok += is && best[w].second == 1;
                // Nobody knows whether it is made of that.
                else if (is && best[w].second == 3)
                    off++;
                else
                    none += !is;
            }
            const array<double, 3> now{100. * ok / max<size_t>(made, 1), 100. * none / max<size_t>(alone - off, 1),
                                       100. * (ok + none) / max<size_t>(best.size() - off, 1)};
            if (t % 3 == 0) printf(" %.1f %.1f %.1f |", now[0], now[1], now[2]);
            for (int i = 0; i < 3 && best.size() >= FEW; i++) mean[t][i] += now[i];
        }
        printf("\n");
    }
    for (auto& [folder, m] : means)
        for (size_t t = 0; t < LEAST.size(); t++)
            printf("%s from %.1f on: %.1f %.1f %.1f\n", folder.c_str(), LEAST[t], m.second[t][0] / m.first, m.second[t][1] / m.first, m.second[t][2] / m.first);
}
