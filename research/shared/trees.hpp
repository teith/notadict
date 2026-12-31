// Boosted trees, taught with nothing but a compiler: histograms, trees that grow where the gain is greatest, and constraints that hold them
// monotone, as in LightGBM and scikit-learn. One set of examples can teach several models at once, each with a part of it.
#pragma once
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <functional>
#include <numeric>
#include <string>
#include <thread>
#include <vector>

/// Everything at once, each in a thread.
inline void each(size_t n, const std::function<void(size_t)>& f) {
    std::vector<std::thread> all;
    for (size_t i = 0; i < n; i++) all.emplace_back([&, i] { f(i); });
    for (auto& t : all) t.join();
}

struct Node {
    int of = -1;
    float to = 0;
    int left = 0, right = 0;
    double value = 0;
};
struct Model {
    double base = 0;
    std::vector<std::vector<Node>> trees;
    template <class X>
    double odds(const X& x) const {
        double z = base;
        for (auto& t : trees) {
            int i = 0;
            while (t[i].of >= 0) i = x(t[i].of) <= t[i].to ? t[i].left : t[i].right;
            z += t[i].value;
        }
        return z;
    }
    /// As `Trees::read` reads them. `numbers`: where the values stand that they ask for.
    void save(const std::string& path, const std::vector<int>& numbers) const {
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
    std::vector<int> way;  // 1: may only go up with this number, -1: only down
};

/// The numbers of all examples, each as the step that it is on.
struct Steps {
    static constexpr int MOST = 255;
    size_t n, k;
    std::vector<std::vector<uint8_t>> of;
    std::vector<std::vector<float>> cuts;
    /// `x`: a line of `k` numbers for each example.
    Steps(const std::vector<float>& x, size_t k, size_t threads = 1) : n(x.size() / k), k(k), of(k), cuts(k) {
        each(threads, [&](size_t t) {
            for (size_t f = t; f < k; f += threads) {
                std::vector<float> all(n);
                for (size_t i = 0; i < n; i++) all[i] = x[i * k + f];
                std::sort(all.begin(), all.end());
                std::vector<float> one = all;
                one.erase(std::unique(one.begin(), one.end()), one.end());
                auto& c = cuts[f];
                if (one.size() <= MOST) {
                    for (size_t i = 1; i < one.size(); i++) c.push_back((one[i - 1] + one[i]) / 2);
                } else {
                    for (int i = 1; i < MOST; i++) {
                        double at = double(i) / MOST * (n - 1);
                        c.push_back((all[size_t(std::floor(at))] + all[size_t(std::ceil(at))]) / 2);
                    }
                    c.erase(std::unique(c.begin(), c.end()), c.end());
                }
                of[f].resize(n);
                for (size_t i = 0; i < n; i++) of[f][i] = std::lower_bound(c.begin(), c.end(), x[i * k + f]) - c.begin();
            }
        });
    }
};
class Learner {
    struct Bin {
        double g = 0, h = 0;
        uint32_t n = 0;
    };
    struct Leaf {
        int node;
        uint32_t from, to;
        std::vector<Bin> bins;
        double g, h, low, high, value;
        // The best way to part it.
        double gain = 0;
        int of = -1, bin = 0;
        Bin left;
    };
    const Steps& steps;
    const How& how;
    const size_t k;
    std::vector<uint32_t> order;
    std::vector<double> g, h;

    double best(double sg, double sh, double low, double high) const { return std::min(high, std::max(low, -sg / (sh + how.calm + 1e-15))); }
    std::vector<Bin> count(uint32_t from, uint32_t to) const {
        std::vector<Bin> out(k * 256);
        // Side by side, for they are needed for each number once more.
        std::vector<std::pair<double, double>> own(to - from);
        for (uint32_t i = from; i < to; i++) own[i - from] = {g[order[i]], h[order[i]]};
        for (size_t f = 0; f < k; f++) {
            const uint8_t* b = steps.of[f].data();
            Bin* at = &out[f * 256];
            for (uint32_t i = from; i < to; i++) {
                Bin& x = at[b[order[i]]];
                x.g += own[i - from].first, x.h += own[i - from].second, x.n++;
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
            for (size_t b = 0; b < steps.cuts[f].size(); b++) {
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
    Learner(const Steps& steps, const How& how) : steps(steps), how(how), k(steps.k), g(steps.n), h(steps.n) {}
    /// `rows`: the examples to learn from, `y`: which part of each says yes, `start`: the odds that the trees add to, if there are any.
    template <class Y, class W>
    Model learn(const std::vector<uint32_t>& rows, const std::vector<Y>& y, const std::vector<W>& weight, const std::vector<float>& start = {}) {
        Model m;
        if (start.empty()) {
            double all = 0, right = 0;
            for (uint32_t i : rows) all += weight[i], right += weight[i] * y[i];
            m.base = std::log(right / (all - right));
        }
        std::vector<double> z(steps.n, m.base);
        if (!start.empty()) std::copy(start.begin(), start.end(), z.begin());
        for (int round = 0; round < how.trees; round++) {
            for (uint32_t i : rows) {
                double p = 1 / (1 + std::exp(-z[i]));
                g[i] = (p - y[i]) * weight[i], h[i] = p * (1 - p) * weight[i];
            }
            order = rows;
            std::vector<Node> t(1);
            std::vector<Leaf> leaves(1);
            Leaf& top = leaves[0];
            top = {0, 0, uint32_t(order.size()), count(0, order.size()), 0, 0, -1e300, 1e300, 0};
            for (int b = 0; b < 256; b++) top.g += top.bins[b].g, top.h += top.bins[b].h;
            top.value = best(top.g, top.h, top.low, top.high);
            look(top);
            while (int(leaves.size()) < how.leaves) {
                size_t i = std::max_element(leaves.begin(), leaves.end(), [](auto& a, auto& b) { return a.gain < b.gain; }) - leaves.begin();
                if (leaves[i].of < 0) break;
                Leaf from = std::move(leaves[i]);
                const uint8_t* b = steps.of[from.of].data();
                uint32_t middle = std::stable_partition(order.begin() + from.from, order.begin() + from.to, [&](uint32_t r) { return b[r] <= from.bin; }) - order.begin();
                Leaf left{int(t.size()), from.from, middle, {}, from.left.g, from.left.h, from.low, from.high, 0}, right{int(t.size()) + 1, middle, from.to, {}, from.g - from.left.g, from.h - from.left.h, from.low, from.high, 0};
                left.value = best(left.g, left.h, from.low, from.high), right.value = best(right.g, right.h, from.low, from.high);
                if (int way = how.way[from.of]) {
                    double half = (left.value + right.value) / 2;
                    (way > 0 ? left.high : left.low) = half, (way > 0 ? right.low : right.high) = half;
                }
                Node& node = t[from.node];
                node.of = from.of, node.to = steps.cuts[from.of][from.bin], node.left = left.node, node.right = right.node;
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
