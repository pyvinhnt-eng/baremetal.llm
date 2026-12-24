// Host reference oracle for the Q2_K, Q3_K and TQ1_0 weight formats, built
// against the pinned llama.cpp checkout (docs/phase24/CONTRACT.md).
//
//   phase24_ref                 -> tests/vectors/kquant2_vectors.json
//   phase24_ref real <gguf>     -> reference dump of real Loyal rows (stdout;
//                                  local use only, never commit it)
//
// Dequantization, Q8_K quantization and the dot products all call llama.cpp
// functions; the dots are the *generic* (non-SIMD) ones. The contract's order
// has no FMA, and a default llama.cpp build contracts multiply-add, so the two
// reference source files are compiled here with -ffp-contract=off. Their
// objects stay outside the repository and take precedence over the libraries.
//
// Build (from the repository root, never writing into the checkout):
//   L=<llama.cpp checkout with build/bin>
//   O=target/phase24_ref && mkdir -p $O
//   INC="-I $L/ggml/include -I $L/ggml/src -I $L/ggml/src/ggml-cpu"
//   cc  -O2 -ffp-contract=off $INC -c $L/ggml/src/ggml-quants.c    -o $O/ggml-quants.o
//   cc  -O2 -ffp-contract=off $INC -c $L/ggml/src/ggml-cpu/quants.c -o $O/cpu-quants.o
//   c++ -std=c++17 -O2 -ffp-contract=off $INC tools/models/phase24_ref.cpp \
//     $O/ggml-quants.o $O/cpu-quants.o -L $L/build/bin -lggml-base -lggml-cpu \
//     -Wl,-rpath,$L/build/bin -o $O/phase24_ref
//   $O/phase24_ref > tests/vectors/kquant2_vectors.json

#include "ggml.h"
#include "ggml-quants.h"
#include "gguf.h"

#include <cinttypes>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

extern "C" {
void ggml_vec_dot_q2_K_q8_K_generic(int n, float * s, size_t bs, const void * vx, size_t bx, const void * vy, size_t by, int nrc);
void ggml_vec_dot_q3_K_q8_K_generic(int n, float * s, size_t bs, const void * vx, size_t bx, const void * vy, size_t by, int nrc);
void ggml_vec_dot_tq1_0_q8_K_generic(int n, float * s, size_t bs, const void * vx, size_t bx, const void * vy, size_t by, int nrc);
}

static_assert(sizeof(block_q2_K) == 84, "block_q2_K layout");
static_assert(sizeof(block_q3_K) == 110, "block_q3_K layout");
static_assert(sizeof(block_tq1_0) == 54, "block_tq1_0 layout");
static_assert(sizeof(block_q8_K) == 292, "block_q8_K layout");

static const char * kLlamaCommit = "1f1e6cb26a478c772d8d1c1d456f62ecd1a3be6c";

enum Kind { Q2K = 0, Q3K = 1, TQ1 = 2 };
static const char * kKindName[3] = {"q2_k", "q3_k", "tq1_0"};
static const size_t kKindBytes[3] = {84, 110, 54};
static const size_t kDOffset[3] = {80, 108, 52};

using Bytes = std::vector<uint8_t>;

// Deterministic splitmix64 generator; vectors are reproducible.
struct Rng {
    uint64_t s;
    explicit Rng(uint64_t seed) : s(seed) {}
    uint64_t next() {
        uint64_t z = (s += 0x9e3779b97f4a7c15ull);
        z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ull;
        z = (z ^ (z >> 27)) * 0x94d049bb133111ebull;
        return z ^ (z >> 31);
    }
    uint8_t byte() { return static_cast<uint8_t>(next() >> 56); }
    uint32_t below(uint32_t n) { return static_cast<uint32_t>(next() >> 32) % n; }
};

static void put_le16(Bytes & b, size_t at, uint16_t v) {
    b[at] = static_cast<uint8_t>(v & 0xFF);
    b[at + 1] = static_cast<uint8_t>(v >> 8);
}

// A finite, normal half with a random sign and a moderate exponent.
static uint16_t random_half(Rng & rng) {
    const uint32_t sign = rng.below(2) << 15;
    const uint32_t exp = 8 + rng.below(12);
    return static_cast<uint16_t>(sign | (exp << 10) | rng.below(1024));
}

static void set_scales(Kind k, Bytes & w, uint16_t d, uint16_t dmin) {
    put_le16(w, kDOffset[k], d);
    if (k == Q2K) {
        put_le16(w, 82, dmin);
    }
}

static const char * kWeightCases[7] = {
    "random", "zero", "tie", "min_extreme", "max_extreme", "negative", "negative_max"};

static Bytes make_weight(Kind k, int c, uint64_t seed) {
    Bytes w(kKindBytes[k], 0);
    Rng rng(seed);
    if (c == 1) {
        return w;  // zero block
    }
    for (auto & v : w) v = rng.byte();
    switch (c) {
        case 0: set_scales(k, w, random_half(rng), random_half(rng)); break;
        case 2:  // structured bytes, exact power-of-two scales
            for (size_t i = 0; i < w.size(); ++i) w[i] = static_cast<uint8_t>(i * 37 + 11);
            set_scales(k, w, 0x3800 /* 0.5 */, 0x3400 /* 0.25 */);
            break;
        case 3:  // smallest subnormal halves of both signs
            set_scales(k, w, 0x0001, 0x8001);
            break;
        case 4:  // largest finite halves, every quant and scale at its maximum
            for (auto & v : w) v = 0xFF;
            set_scales(k, w, 0x7BFF, 0xFBFF);
            break;
        case 5:  // negative super-block scales
            set_scales(k, w, 0xB955, 0xB123);
            break;
        case 6:  // most negative finite scales, all bytes zero (min quants)
            for (auto & v : w) v = 0;
            set_scales(k, w, 0xFBFF, 0x7BFF);
            break;
        default: break;
    }
    return w;
}

static const char * kXCases[5] = {"random", "zero", "tie", "min_extreme", "max_extreme"};

static std::vector<float> make_x(int c, uint64_t seed) {
    std::vector<float> x(256, 0.0f);
    Rng rng(seed);
    static const float ties[16] = {0.5f, 1.5f, 2.5f, 3.5f, -0.5f, -1.5f, -2.5f, -3.5f,
                                   4.5f, -4.5f, 10.5f, -10.5f, 126.5f, -126.5f, 63.0f, -63.0f};
    static const float mult[8] = {0.5f, -0.25f, 0.125f, -0.75f, 0.03125f, -0.5f, 0.0f, 0.875f};
    switch (c) {
        case 0:
            for (auto & v : x) v = static_cast<float>(static_cast<int>(rng.below(2001)) - 1000) / 256.0f;
            break;
        case 2:
            x[0] = -127.0f;
            for (int i = 1; i < 256; ++i) x[i] = ties[(i - 1) % 16];
            break;
        case 3:
            x[0] = -1.0e-20f;
            for (int i = 1; i < 256; ++i) x[i] = 1.0e-20f * mult[(i - 1) % 8];
            break;
        case 4:
            x[0] = 1.0e20f;
            for (int i = 1; i < 256; ++i) x[i] = -1.0e20f * mult[(i - 1) % 8];
            break;
        default: break;
    }
    return x;
}

static Bytes quantize_x(const std::vector<float> & x) {
    const size_t nb = x.size() / 256;
    Bytes out(nb * 292, 0);  // llama.cpp leaves bsums unwritten for zero blocks
    for (size_t b = 0; b < nb; ++b) {
        block_q8_K q;
        std::memset(&q, 0, sizeof(q));
        quantize_row_q8_K_ref(x.data() + 256 * b, &q, 256);
        std::memcpy(out.data() + 292 * b, &q, 292);
    }
    return out;
}

static uint32_t bits_of(float f) {
    uint32_t u;
    std::memcpy(&u, &f, sizeof(u));
    return u;
}

static std::vector<uint32_t> dequant(Kind k, const Bytes & w) {
    const size_t nb = w.size() / kKindBytes[k];
    const int64_t n = static_cast<int64_t>(256 * nb);
    std::vector<float> out(256 * nb);
    switch (k) {
        case Q2K: dequantize_row_q2_K(reinterpret_cast<const block_q2_K *>(w.data()), out.data(), n); break;
        case Q3K: dequantize_row_q3_K(reinterpret_cast<const block_q3_K *>(w.data()), out.data(), n); break;
        case TQ1: dequantize_row_tq1_0(reinterpret_cast<const block_tq1_0 *>(w.data()), out.data(), n); break;
    }
    std::vector<uint32_t> bits;
    for (float f : out) bits.push_back(bits_of(f));
    return bits;
}

static uint32_t dot(Kind k, const Bytes & w, const Bytes & y) {
    const int n = static_cast<int>(256 * (w.size() / kKindBytes[k]));
    float s = 0.0f;
    switch (k) {
        case Q2K: ggml_vec_dot_q2_K_q8_K_generic(n, &s, 0, w.data(), 0, y.data(), 0, 1); break;
        case Q3K: ggml_vec_dot_q3_K_q8_K_generic(n, &s, 0, w.data(), 0, y.data(), 0, 1); break;
        case TQ1: ggml_vec_dot_tq1_0_q8_K_generic(n, &s, 0, w.data(), 0, y.data(), 0, 1); break;
    }
    return bits_of(s);
}

template <typename T>
static std::string json_list(const std::vector<T> & v) {
    std::string s = "[";
    for (size_t i = 0; i < v.size(); ++i) {
        if (i != 0) s += ",";
        s += std::to_string(v[i]);
    }
    return s + "]";
}

static std::vector<uint32_t> float_bits(const std::vector<float> & x) {
    std::vector<uint32_t> b;
    for (float f : x) b.push_back(bits_of(f));
    return b;
}

static std::string case_json(Kind k, const std::string & name, const Bytes & w, const std::vector<float> & x) {
    const Bytes y = quantize_x(x);
    return "{\"name\":\"" + name + "\",\"weight_bytes\":" + json_list(w) +
           ",\"q8_k_bytes\":" + json_list(y) +
           ",\"dequant_bits\":" + json_list(dequant(k, w)) +
           ",\"dot_bits\":" + std::to_string(dot(k, w, y)) + "}";
}

static int synthetic() {
    std::printf("{\n\"schema\":\"kquant2-vectors-v1\",\n\"llama_cpp_commit\":\"%s\",\n", kLlamaCommit);
    std::printf("\"harness\":\"tools/models/phase24_ref.cpp\"");
    for (int ki = 0; ki < 3; ++ki) {
        const Kind k = static_cast<Kind>(ki);
        std::vector<Bytes> ws;
        std::vector<std::vector<float>> xs;
        for (int c = 0; c < 7; ++c) ws.push_back(make_weight(k, c, 0x2400 + 101 * ki + c));
        for (int c = 0; c < 5; ++c) xs.push_back(make_x(c, 0x1000 + 97 * c));

        std::printf(",\n\"%s\":{\n\"blocks\":[\n", kKindName[ki]);
        for (int c = 0; c < 7; ++c) {
            std::printf("{\"name\":\"%s\",\"weight_bytes\":%s,\"dequant_bits\":%s}%s\n", kWeightCases[c],
                        json_list(ws[c]).c_str(), json_list(dequant(k, ws[c])).c_str(), c == 6 ? "" : ",");
        }
        std::printf("],\n\"x\":[\n");
        for (int c = 0; c < 5; ++c) {
            std::printf("{\"name\":\"%s\",\"x_bits\":%s,\"q8_k_bytes\":%s}%s\n", kXCases[c],
                        json_list(float_bits(xs[c])).c_str(), json_list(quantize_x(xs[c])).c_str(),
                        c == 4 ? "" : ",");
        }
        // Every weight block against every activation block.
        std::printf("],\n\"block_dot_bits\":[");
        for (int w = 0; w < 7; ++w) {
            for (int c = 0; c < 5; ++c) {
                std::printf("%s%" PRIu32, (w || c) ? "," : "", dot(k, ws[w], quantize_x(xs[c])));
            }
        }
        // Rows of several blocks with random moderate content.
        std::printf("],\n\"rows\":[\n");
        const int lengths[4] = {2, 3, 7, 20};
        for (int r = 0; r < 4; ++r) {
            Rng rng(0x3000 + 1009 * ki + r);
            Bytes w;
            std::vector<float> x;
            for (int b = 0; b < lengths[r]; ++b) {
                const Bytes blk = make_weight(k, 0, rng.next());
                w.insert(w.end(), blk.begin(), blk.end());
                const float scale = static_cast<float>(1 + rng.below(1000)) / 997.0f;
                for (float v : make_x(0, rng.next())) x.push_back(v * scale);
            }
            std::printf("%s%s\n", case_json(k, "row" + std::to_string(lengths[r]), w, x).c_str(),
                        r == 3 ? "" : ",");
        }
        std::printf("]");
        if (k == TQ1) {
            // Every byte value in every qs position class and in qh.
            Bytes w;
            for (int b = 0; b < 64; ++b) {
                Bytes blk(54, 0);
                for (int i = 0; i < 48; ++i) blk[i] = static_cast<uint8_t>(b * 48 + i);
                for (int i = 0; i < 4; ++i) blk[48 + i] = static_cast<uint8_t>(b * 4 + i);
                put_le16(blk, 52, 0x3C00);  // 1.0
                w.insert(w.end(), blk.begin(), blk.end());
            }
            std::vector<float> x;
            for (int b = 0; b < 64; ++b) {
                for (float v : make_x(0, 0x4000 + b)) x.push_back(v);
            }
            std::printf(",\n\"every_byte\":%s", case_json(k, "every_byte", w, x).c_str());
        }
        std::printf("\n}");
    }
    std::printf("\n}\n");
    return 0;
}

// Real rows of the Loyal file: output.weight, token_embd.weight and the first
// TQ1_0 tensor, several rows each.
static int real(const char * path) {
    ggml_context * meta = nullptr;
    gguf_init_params params = {/*no_alloc=*/true, /*ctx=*/&meta};
    gguf_context * g = gguf_init_from_file(path, params);
    FILE * f = std::fopen(path, "rb");
    if (g == nullptr || f == nullptr) {
        std::fprintf(stderr, "cannot open %s\n", path);
        return 1;
    }
    std::string tq1;
    for (int64_t i = 0; i < gguf_get_n_tensors(g) && tq1.empty(); ++i) {
        if (gguf_get_tensor_type(g, i) == GGML_TYPE_TQ1_0) tq1 = gguf_get_tensor_name(g, i);
    }
    const std::string names[3] = {"output.weight", "token_embd.weight", tq1};
    std::printf("{\"schema\":\"kquant2-real-v1\",\"rows\":[\n");
    bool first = true;
    for (int t = 0; t < 3; ++t) {
        const int64_t id = gguf_find_tensor(g, names[t].c_str());
        if (id < 0) {
            std::fprintf(stderr, "missing tensor %s\n", names[t].c_str());
            return 1;
        }
        const ggml_type type = gguf_get_tensor_type(g, id);
        Kind k;
        if (type == GGML_TYPE_Q2_K) k = Q2K;
        else if (type == GGML_TYPE_Q3_K) k = Q3K;
        else if (type == GGML_TYPE_TQ1_0) k = TQ1;
        else {
            std::fprintf(stderr, "unexpected type of %s\n", names[t].c_str());
            return 1;
        }
        const ggml_tensor * tensor = ggml_get_tensor(meta, names[t].c_str());
        const int64_t cols = tensor->ne[0];
        const int64_t rows = tensor->ne[1];
        const size_t row_bytes = static_cast<size_t>(cols / 256) * kKindBytes[k];
        const int64_t picks[8] = {0, 1, 2, rows / 7, rows / 3, rows / 2, rows - 2, rows - 1};
        for (int p = 0; p < 8; ++p) {
            Bytes w(row_bytes);
            const uint64_t at = gguf_get_data_offset(g) + gguf_get_tensor_offset(g, id) +
                                static_cast<uint64_t>(picks[p]) * row_bytes;
            if (fseeko(f, static_cast<off_t>(at), SEEK_SET) != 0 ||
                std::fread(w.data(), 1, row_bytes, f) != row_bytes) {
                std::fprintf(stderr, "short read in %s\n", names[t].c_str());
                return 1;
            }
            std::vector<float> x;
            Rng rng(0x5000 + 100 * t + p);
            for (int64_t b = 0; b < cols / 256; ++b) {
                for (float v : make_x(0, rng.next())) x.push_back(v);
            }
            const std::string name = names[t] + "[" + std::to_string(picks[p]) + "]";
            std::printf("%s{\"type_id\":%d,\"case\":%s}", first ? "" : ",\n", static_cast<int>(type),
                        case_json(k, name, w, x).c_str());
            first = false;
        }
    }
    std::printf("\n]}\n");
    std::fclose(f);
    gguf_free(g);
    ggml_free(meta);
    return 0;
}

int main(int argc, char ** argv) {
    if (argc == 3 && std::strcmp(argv[1], "real") == 0) return real(argv[2]);
    if (argc != 1) {
        std::fprintf(stderr, "usage: %s [real <gguf>]\n", argv[0]);
        return 2;
    }
    return synthetic();
}
