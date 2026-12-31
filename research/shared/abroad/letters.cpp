// Which letters of different languages go together in words of one origin, learned from pairs of words that dictionaries translate by one
// another, without a word about any language: letters <pairs.tsv> <out folder>
//
// Lines of pairs: language, word, language, word, how many dictionaries have it. Nobody says which of them are of one origin. There are two
// ways to write a pair: both words come from one, then letters stand beside each other that go together, some are lost, and the endings differ,
// or each word has its letters by itself. Which way is how likely for each pair and how letters go together is told in turns (EM), as Sajjad,
// Fraser and Schmid did for names in two scripts (2012, https://aclanthology.org/P12-1049/), with the way of Mackay and Kondrak to write two
// words side by side (2005, https://aclanthology.org/W05-0606/).
//
// The letters of two languages are never compared by a table of their own. One for all languages is as good, and does for languages that it was
// not learned from: how many times oftener than by chance two letters stand beside each other. Chance is what the letters of these two
// languages would do, and the app does not even have to know that.
//
// Writes letters.txt for people, and the numbers for the app: `letters.bin`, see crates/core/src/related/abroad.rs.
#include <algorithm>
#include <atomic>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <fstream>
#include <functional>
#include <iostream>
#include <map>
#include <string>
#include <thread>
#include <unordered_map>
#include <vector>
using namespace std;
typedef unsigned char u8;

static const int LONG = 24; // letters of a word
static const int RARE = 30; // a letter that fewer words have is no letter here
static const int MOST = 1000; // letters
static const int CELL = LONG + 1;

static vector<string> split(const string& s, char at) {
    vector<string> out;
    size_t i = 0;
    for (size_t j; (j = s.find(at, i)) != s.npos; i = j + 1) out.push_back(s.substr(i, j - i));
    out.push_back(s.substr(i));
    return out;
}
static vector<uint32_t> codes(const string& s) {
    vector<uint32_t> out;
    for (size_t i = 0; i < s.size();) {
        u8 c = s[i];
        int n = c < 0x80 ? 1 : c < 0xe0 ? 2 : c < 0xf0 ? 3 : 4;
        uint32_t v = n == 1 ? c : c & (0x7f >> n);
        for (int k = 1; k < n && i + k < s.size(); k++) v = v << 6 | (s[i + k] & 63);
        out.push_back(v);
        i += n;
    }
    return out;
}
static string utf(uint32_t c) {
    string s;
    if (c < 0x80)
        s += c;
    else if (c < 0x800)
        s += 0xc0 | c >> 6, s += 0x80 | (c & 63);
    else
        s += 0xe0 | c >> 12, s += 0x80 | (c >> 6 & 63), s += 0x80 | (c & 63);
    return s;
}
/// Signs stand for words, not for sounds.
static bool sign(uint32_t c) { return (c >= 0x3400 && c <= 0x9fff) || (c >= 0xf900 && c <= 0xfaff) || c >= 0x10000; }

static int threads() { return max(1u, thread::hardware_concurrency()); }
static void share(size_t n, size_t step, function<void(size_t, size_t, int)> f) {
    vector<thread> all;
    atomic<size_t> next{0};
    for (int k = 0; k < threads(); k++)
        all.emplace_back([&, k] {
            for (size_t i; (i = next.fetch_add(step)) < n;) f(i, min(n, i + step), k);
        });
    for (auto& t: all) t.join();
}

struct Word {
    u8 len = 0;
    uint16_t c[LONG];
};
struct Pair {
    uint32_t a, b;
    uint16_t of;
};
struct Language {
    string name;
    vector<int> letters; // those that it has, by their numbers among all
    vector<float> part; // how much of all its letters each is
};
/// How often a word goes on in which way.
struct Ways {
    double open = .06, more = .35, tail = .4;
};

struct Model {
    int K = 0;
    vector<uint32_t> letter{0};
    vector<Language> langs;
    vector<pair<int, int>> of; // two languages each
    vector<double> R, G; // two letters beside each other, and one that is lost, against chance
    Ways w;
    vector<vector<float>> two; // for two languages, by their own letters
    vector<vector<float>> lost; // for each language
    void tables() {
        two.resize(of.size());
        lost.resize(langs.size());
        for (size_t l = 0; l < langs.size(); l++) {
            auto& L = langs[l];
            double z = 0;
            for (size_t i = 0; i < L.letters.size(); i++) z += L.part[i] * G[L.letters[i]];
            lost[l].resize(L.letters.size());
            for (size_t i = 0; i < L.letters.size(); i++) lost[l][i] = min(50.0, max(.02, G[L.letters[i]] / z));
        }
        share(of.size(), 1, [&](size_t p, size_t, int) {
            auto &A = langs[of[p].first], &B = langs[of[p].second];
            size_t n = B.letters.size();
            two[p].resize(A.letters.size() * n);
            double z = 0;
            for (size_t i = 0; i < A.letters.size(); i++)
                for (size_t j = 0; j < n; j++) z += (double)A.part[i] * B.part[j] * R[A.letters[i] * K + B.letters[j]];
            for (size_t i = 0; i < A.letters.size(); i++)
                for (size_t j = 0; j < n; j++) two[p][i * n + j] = min(1100.0, max(.001, R[A.letters[i] * K + B.letters[j]] / z));
        });
    }
};

/// What a thread has counted.
struct Counts {
    vector<double> two, lost, pairs, alike, by; // alike: of one origin, for two languages, by: letters that stand together there
    vector<double> gone; // letters that are lost, for each language
    double go = 0, open = 0, more = 0, back = 0, tail = 0, whole = 0, told = 0;
    void add(const Counts& o) {
        auto sum = [](vector<double>& a, const vector<double>& b) {
            for (size_t i = 0; i < a.size(); i++) a[i] += b[i];
        };
        sum(two, o.two), sum(lost, o.lost), sum(pairs, o.pairs), sum(alike, o.alike), sum(by, o.by), sum(gone, o.gone);
        go += o.go, open += o.open, more += o.more, back += o.back, tail += o.tail, whole += o.whole, told += o.told;
    }
};

struct Grid {
    double m[CELL][CELL], x[CELL][CELL], y[CELL][CELL];
};

/// The logarithm of how many times likelier one origin makes two words than two. `f` keeps what every cell has.
static double forward(const Model& M, const Pair& p, const Word& x, const Word& y, Grid& f, double (*e)[CELL], double* gx, double* gy, double* tx, double* ty) {
    const Ways& w = M.w;
    const float *T = M.two[p.of].data(), *X = M.lost[M.of[p.of].first].data(), *Y = M.lost[M.of[p.of].second].data();
    int n = x.len, r = y.len, wide = M.langs[M.of[p.of].second].letters.size();
    double go = 1 - 2 * w.open, back = 1 - w.more;
    for (int s = 1; s <= n; s++) gx[s] = X[x.c[s - 1]];
    for (int t = 1; t <= r; t++) gy[t] = Y[y.c[t - 1]];
    for (int s = 1; s <= n; s++)
        for (int t = 1; t <= r; t++) e[s][t] = T[x.c[s - 1] * wide + y.c[t - 1]];
    // The rest of a word behind the last letters that go together.
    tx[n] = ty[r] = 1 - w.tail;
    for (int s = n; s-- > 0;) tx[s] = tx[s + 1] * w.tail;
    for (int t = r; t-- > 0;) ty[t] = ty[t + 1] * w.tail;
    double all = 0;
    for (int s = 0; s <= n; s++)
        for (int t = 0; t <= r; t++) {
            f.m[s][t] = !s && !t ? 1 : s && t ? e[s][t] * (go * f.m[s - 1][t - 1] + back * (f.x[s - 1][t - 1] + f.y[s - 1][t - 1])) : 0;
            f.x[s][t] = s ? gx[s] * (w.open * f.m[s - 1][t] + w.more * f.x[s - 1][t]) : 0;
            f.y[s][t] = t ? gy[t] * (w.open * f.m[s][t - 1] + w.more * f.y[s][t - 1]) : 0;
            if (s && t) all += f.m[s][t] * tx[s] * ty[t];
        }
    return log(max(all, 1e-300));
}

int main(int n, char** v) {
    if (n < 3) return cerr << "letters <pairs.tsv> <out folder>\n", 1;
    Model M;
    vector<Word> words;
    vector<Pair> pairs;
    vector<int> lang;
    {
        vector<vector<uint32_t>> raw;
        unordered_map<string, uint32_t> ids;
        map<string, int> langs, both;
        map<uint32_t, int> often;
        auto word = [&](const string& l, const string& w) -> int {
            auto [it, fresh] = ids.emplace(l + "\t" + w, raw.size());
            if (fresh) {
                auto [at, first] = langs.emplace(l, langs.size());
                if (first) M.langs.push_back({l, {}, {}});
                auto c = codes(w);
                if (c.size() < 2 || c.size() > LONG || any_of(c.begin(), c.end(), sign)) c.clear();
                for (auto k: c) often[k]++;
                raw.push_back(c), lang.push_back(at->second);
            }
            return raw[it->second].empty() ? -1 : (int)it->second;
        };
        string l;
        for (ifstream in(v[1]); getline(in, l);) {
            auto t = split(l, '\t');
            if (t.size() < 4) continue;
            int a = word(t[0], t[1]), b = word(t[2], t[3]);
            if (a < 0 || b < 0) continue;
            auto [it, fresh] = both.emplace(t[0] + "\t" + t[2], both.size());
            if (fresh) M.of.push_back({lang[a], lang[b]});
            pairs.push_back({(uint32_t)a, (uint32_t)b, (uint16_t)it->second});
        }
        vector<pair<int, uint32_t>> all;
        for (auto& [c, k] : often)
            if (k >= RARE) all.push_back({k, c});
        sort(all.rbegin(), all.rend());
        if (all.size() >= MOST) all.resize(MOST - 1);
        map<uint32_t, int> number;
        for (auto& [_, c] : all) number[c] = M.letter.size(), M.letter.push_back(c);
        M.K = M.letter.size();
        // The letters of each language.
        vector<map<int, double>> own(M.langs.size());
        for (size_t i = 0; i < raw.size(); i++)
            for (auto c: raw[i]) {
                auto it = number.find(c);
                own[lang[i]][it == number.end() ? 0 : it->second]++;
            }
        vector<unordered_map<int, int>> place(M.langs.size());
        for (size_t k = 0; k < own.size(); k++) {
            double sum = 0;
            for (auto& [_, x] : own[k]) sum += x;
            own[k][0] += 1;
            for (auto& [c, x] : own[k])
                if (x / sum > 1e-5 || !c) place[k][c] = M.langs[k].letters.size(), M.langs[k].letters.push_back(c), M.langs[k].part.push_back(x / sum);
        }
        words.resize(raw.size());
        for (size_t i = 0; i < raw.size(); i++) {
            words[i].len = raw[i].size();
            for (size_t k = 0; k < raw[i].size(); k++) {
                auto it = number.find(raw[i][k]);
                auto at = place[lang[i]].find(it == number.end() ? 0 : it->second);
                words[i].c[k] = at == place[lang[i]].end() ? place[lang[i]][0] : at->second;
            }
        }
    }
    const int K = M.K;
    const size_t P = M.of.size();
    cerr << pairs.size() << " pairs, " << words.size() << " words, " << K << " letters, " << M.langs.size() << " languages, " << P << " pairs of them\n";

    vector<float> odds(pairs.size());
    vector<double> prior(P, .2);
    auto fresh = [&] {
        Counts c;
        c.two.assign(K * K, 0), c.lost.assign(K, 0), c.pairs.assign(P, 0), c.alike.assign(P, 0), c.by.assign(P, 0), c.gone.assign(M.langs.size(), 0);
        return c;
    };
    // How often letters should stand together if nothing went with anything: `much` of them for each two languages.
    auto chance = [&](const vector<double>& much) {
        vector<double> all(K * K, 0);
        for (size_t p = 0; p < P; p++) {
            auto &A = M.langs[M.of[p].first], &B = M.langs[M.of[p].second];
            for (size_t i = 0; i < A.letters.size(); i++)
                for (size_t j = 0; j < B.letters.size(); j++) {
                    double x = much[p] * A.part[i] * B.part[j] / 2;
                    all[A.letters[i] * K + B.letters[j]] += x, all[B.letters[j] * K + A.letters[i]] += x;
                }
        }
        return all;
    };
    auto even = [&](vector<double>& two) {
        for (int a = 0; a < K; a++)
            for (int b = a; b < K; b++) two[a * K + b] = two[b * K + a] = (two[a * K + b] + two[b * K + a]) / 2;
    };
    // Letters at about the same place in both words of the pairs that `take` says something of.
    auto places = [&](function<double(size_t)> take, double far) {
        vector<Counts> all;
        for (int k = 0; k < threads(); k++) all.push_back(fresh());
        share(pairs.size(), 4096, [&](size_t i, size_t e, int k) {
            for (; i < e; i++) {
                double w = take(i);
                if (w <= 0) continue;
                auto &x = words[pairs[i].a], &y = words[pairs[i].b];
                auto &A = M.langs[lang[pairs[i].a]].letters, &B = M.langs[lang[pairs[i].b]].letters;
                for (int s = 0; s < x.len; s++)
                    for (int t = 0; t < y.len; t++)
                        if (fabs((s + .5) / x.len - (t + .5) / y.len) < far / max(x.len, y.len)) all[k].two[A[x.c[s]] * K + B[y.c[t]]] += w, all[k].by[pairs[i].of] += w;
            }
        });
        for (size_t k = 1; k < all.size(); k++) all[0].add(all[k]);
        even(all[0].two);
        return all[0];
    };
    {
        auto c = places([](size_t) { return 1; }, .6);
        auto ex = chance(c.by);
        M.R.resize(K * K), M.G.assign(K, 1);
        for (int i = 0; i < K * K; i++) M.R[i] = (c.two[i] + 1) / (ex[i] + 1);
        M.tables();
    }
    // At first the best quarter of the pairs of each two languages counts as of one origin: letters that go together a little would never
    // make a pair likely.
    auto turns = [&](int warm, int many) {
        for (int turn = 0; turn < many; turn++) {
            vector<double> at(P);
            if (turn < warm) {
                share(pairs.size(), 4096, [&](size_t i, size_t e, int) {
                    Grid f;
                    double c[CELL][CELL], gx[CELL], gy[CELL], tx[CELL], ty[CELL];
                    for (; i < e; i++) odds[i] = forward(M, pairs[i], words[pairs[i].a], words[pairs[i].b], f, c, gx, gy, tx, ty);
                });
                vector<vector<float>> by(P);
                for (size_t i = 0; i < pairs.size(); i++) by[pairs[i].of].push_back(odds[i]);
                for (size_t p = 0; p < P; p++) {
                    size_t k = by[p].size() * (turn < 3 ? .25 : .2);
                    nth_element(by[p].begin(), by[p].begin() + k, by[p].end(), greater<float>());
                    at[p] = by[p][k];
                }
            }
            vector<Counts> all;
            for (int k = 0; k < threads(); k++) all.push_back(fresh());
            share(pairs.size(), 4096, [&](size_t i, size_t e, int k) {
                Counts& S = all[k];
                const Ways& w = M.w;
                Grid f, b;
                double c[CELL][CELL], gx[CELL], gy[CELL], tx[CELL], ty[CELL];
                double go = 1 - 2 * w.open, back = 1 - w.more;
                for (; i < e; i++) {
                    const Pair& p = pairs[i];
                    auto &x = words[p.a], &y = words[p.b];
                    int n = x.len, r = y.len;
                    double z = odds[i] = forward(M, p, x, y, f, c, gx, gy, tx, ty);
                    double o = prior[p.of] / (1 - prior[p.of]) * exp(min(z, 600.0));
                    double sure = turn < warm ? 1 / (1 + exp(at[p.of] - z)) : o / (1 + o);
                    S.told += log(1 + o) + log(1 - prior[p.of]), S.alike[p.of] += sure, S.pairs[p.of]++;
                    if (sure < 1e-4) continue;
                    for (int s = n; s >= 0; s--)
                        for (int t = r; t >= 0; t--) {
                            double m = s < n && t < r ? c[s + 1][t + 1] * b.m[s + 1][t + 1] : 0, g = s < n ? gx[s + 1] * b.x[s + 1][t] : 0,
                                   h = t < r ? gy[t + 1] * b.y[s][t + 1] : 0;
                            b.m[s][t] = go * m + w.open * (g + h) + (s && t ? tx[s] * ty[t] : 0);
                            b.x[s][t] = back * m + w.more * g, b.y[s][t] = back * m + w.more * h;
                        }
                    double u = sure / max(b.m[0][0], 1e-300);
                    auto &A = M.langs[M.of[p.of].first].letters, &B = M.langs[M.of[p.of].second].letters;
                    for (int s = 0; s <= n; s++)
                        for (int t = 0; t <= r; t++) {
                            if (s && t) {
                                double here = u * f.m[s][t] * b.m[s][t], end = u * f.m[s][t] * tx[s] * ty[t];
                                S.two[A[x.c[s - 1]] * K + B[y.c[t - 1]]] += here, S.by[p.of] += here;
                                S.whole += end, S.tail += end * (n - s + r - t);
                                S.go += u * f.m[s - 1][t - 1] * go * c[s][t] * b.m[s][t],
                                    S.back += u * (f.x[s - 1][t - 1] + f.y[s - 1][t - 1]) * back * c[s][t] * b.m[s][t];
                            }
                            if (s) {
                                double one = u * f.m[s - 1][t] * w.open * gx[s] * b.x[s][t], on = u * f.x[s - 1][t] * w.more * gx[s] * b.x[s][t];
                                S.open += one, S.more += on, S.lost[A[x.c[s - 1]]] += one + on, S.gone[M.of[p.of].first] += one + on;
                            }
                            if (t) {
                                double one = u * f.m[s][t - 1] * w.open * gy[t] * b.y[s][t], on = u * f.y[s][t - 1] * w.more * gy[t] * b.y[s][t];
                                S.open += one, S.more += on, S.lost[B[y.c[t - 1]]] += one + on, S.gone[M.of[p.of].second] += one + on;
                            }
                        }
                }
            });
            Counts& S = all[0];
            for (size_t k = 1; k < all.size(); k++) S.add(all[k]);
            even(S.two);
            auto ex = chance(S.by);
            for (int i = 0; i < K * K; i++) M.R[i] = (S.two[i] + 1) / (ex[i] + 1);
            vector<double> gone(K, 0);
            for (size_t l = 0; l < M.langs.size(); l++)
                for (size_t i = 0; i < M.langs[l].letters.size(); i++) gone[M.langs[l].letters[i]] += S.gone[l] * M.langs[l].part[i];
            for (int a = 0; a < K; a++) M.G[a] = (S.lost[a] + 20) / (gone[a] + 20);
            double from = S.go + S.open + S.whole;
            M.w.open = S.open / 2 / from, M.w.more = S.more / (S.more + S.back), M.w.tail = S.tail / (S.tail + 2 * S.whole);
            double sum = 0;
            for (size_t p = 0; p < P; p++) prior[p] = (S.alike[p] + 2) / (S.pairs[p] + 10), sum += S.alike[p];
            M.tables();
            fprintf(stderr, "%d: %.5f, %.3f of one origin, lost %.3f and on %.3f, other endings %.3f\n", turn, S.told / pairs.size(), sum / pairs.size(), M.w.open,
                    M.w.more, M.w.tail);
        }
    };
    turns(6, 7);
    {
        // Letters of different scripts have found nothing yet, or something wrong. Words that many languages share tell where to begin.
        vector<char> apart(P);
        for (size_t p = 0; p < P; p++) {
            auto &A = M.langs[M.of[p].first], &B = M.langs[M.of[p].second];
            map<int, float> own;
            for (size_t i = 0; i < A.letters.size(); i++) own[A.letters[i]] = A.part[i];
            double same = 0;
            for (size_t j = 0; j < B.letters.size(); j++)
                if (B.letters[j]) same += min(B.part[j], own[B.letters[j]]);
            apart[p] = same < .3;
        }
        vector<float> sum(words.size()), many(words.size());
        for (size_t i = 0; i < pairs.size(); i++)
            if (!apart[pairs[i].of]) {
                double o = prior[pairs[i].of] / (1 - prior[pairs[i].of]) * exp(min(odds[i], 60.f));
                for (auto w: {pairs[i].a, pairs[i].b}) sum[w] += o / (1 + o), many[w]++;
            }
        atomic<long> used{0};
        auto c = places(
            [&](size_t i) {
                if (!apart[pairs[i].of]) return 0.;
                float best = 0;
                for (auto w: {pairs[i].a, pairs[i].b})
                    if (many[w] >= 4) best = max(best, sum[w] / (many[w] + 1));
                used += best >= .6;
                return best >= .6 ? 1. : 0.;
            },
            .8);
        cerr << used << " pairs of different scripts have a word that many languages share\n";
        auto ex = chance(c.by);
        vector<char> beside(K * K);
        for (auto& L: M.langs)
            for (size_t i = 0; i < L.letters.size(); i++)
                for (size_t j = 0; j < L.letters.size(); j++)
                    if (L.part[i] > 1e-4 && L.part[j] > 1e-4) beside[L.letters[i] * K + L.letters[j]] = 1;
        for (int i = 0; i < K * K; i++)
            if (!beside[i] && ex[i] > 1) M.R[i] = (c.two[i] + 1) / (ex[i] + 1);
        for (size_t p = 0; p < P; p++)
            if (apart[p]) prior[p] = .2;
        M.tables();
        turns(5, 8);
    }

    string out = string(v[2]) + "/";
    ofstream text(out + "letters.txt");
    for (int a = 1; a < K; a++) {
        vector<pair<double, int>> all;
        for (int b = 1; b < K; b++) all.push_back({M.R[a * K + b], b});
        sort(all.rbegin(), all.rend());
        text << utf(M.letter[a]) << " lost " << (int)(10 * M.G[a]) / 10.;
        for (int k = 0; k < 10 && all[k].first > 1.5; k++) text << "  " << utf(M.letter[all[k].second]) << " " << (int)(10 * all[k].first) / 10.;
        text << "\n";
    }
    ofstream shares(out + "shares.txt");
    for (size_t p = 0; p < P; p++) shares << M.langs[M.of[p].first].name << "\t" << M.langs[M.of[p].second].name << "\t" << prior[p] << "\n";
    // For the app: how many letters, what goes on how often, the letters, how each is lost and how two go together, in steps of an eighth of
    // the natural logarithm.
    ofstream file(out + "letters.bin", ios::binary);
    uint32_t k = K;
    file.write((char*)&k, 4);
    float ways[] = {(float)M.w.open, (float)M.w.more, (float)M.w.tail};
    file.write((char*)ways, sizeof ways);
    for (int a = 0; a < K; a++) {
        uint16_t c = M.letter[a];
        file.write((char*)&c, 2);
    }
    auto step = [](double x) { return (char)lround(max(-7., min(7., log(x))) * 8); };
    for (int a = 0; a < K; a++) file.put(step(M.G[a]));
    for (int a = 0; a < K; a++)
        for (int b = 0; b <= a; b++) file.put(step(M.R[a * K + b]));
}
