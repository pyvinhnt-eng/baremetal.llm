// Host K-quant reference oracle built against the pinned llama.cpp checkout.
// OWNER: workstream Q (K-quants), step Q2a.
//
// Prints one JSON object on stdout containing deterministic Q4_K/Q5_K/Q6_K
// dequantization outputs, Q8_K quantization bytes and canonical dot-product
// results for random, zero, tie and min/max-extreme blocks.
//
// Build (into our own target/, never touching the pinned checkout):
//   LLAMA_DIR=tools/models/.cache/llama.cpp
//   clang++ -std=c++17 -O2 -ffp-contract=off \
//     -I "$LLAMA_DIR/ggml/include" -I "$LLAMA_DIR/ggml/src" \
//     tools/models/kquant_ref.cpp \
//     -L "$LLAMA_DIR/build/bin" -lggml -lggml-base -lggml-cpu \
//     -Wl,-rpath,"$(cd "$LLAMA_DIR" && pwd -P)/build/bin" \
//     -o target/kquant_ref
//   target/kquant_ref > tests/vectors/kquant_vectors.json
//
// Dequantization and Q8_K quantization call the linked llama.cpp functions
// directly. Integer partials and canonical f32 results implement the scalar
// contract of docs/phase21/k-quants.md §3.1 (compiled with -ffp-contract=off,
// so the canonical multiply/add sequence contains no FMA). The llama.cpp
// generic and dispatched dot bits are emitted alongside as provenance.

#include "ggml-quants.h"

#include <algorithm>
#include <cassert>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <map>
#include <string>
#include <vector>

extern "C" {
void ggml_vec_dot_q4_K_q8_K_generic(int n, float * s, size_t bs, const void * vx, size_t bx, const void * vy, size_t by, int nrc);
void ggml_vec_dot_q5_K_q8_K_generic(int n, float * s, size_t bs, const void * vx, size_t bx, const void * vy, size_t by, int nrc);
void ggml_vec_dot_q6_K_q8_K_generic(int n, float * s, size_t bs, const void * vx, size_t bx, const void * vy, size_t by, int nrc);
void ggml_vec_dot_q4_K_q8_K(int n, float * s, size_t bs, const void * vx, size_t bx, const void * vy, size_t by, int nrc);
void ggml_vec_dot_q5_K_q8_K(int n, float * s, size_t bs, const void * vx, size_t bx, const void * vy, size_t by, int nrc);
void ggml_vec_dot_q6_K_q8_K(int n, float * s, size_t bs, const void * vx, size_t bx, const void * vy, size_t by, int nrc);
}

static_assert(sizeof(block_q4_K) == 144, "block_q4_K layout");
static_assert(sizeof(block_q5_K) == 176, "block_q5_K layout");
static_assert(sizeof(block_q6_K) == 210, "block_q6_K layout");
static_assert(sizeof(block_q8_K) == 292, "block_q8_K layout");

static const char * kLlamaCommit = "5f5aa6d05823365c1a1334eec8da508204b94742";
static const char * kScenarios[5] = {"random", "zero", "tie", "min_extreme", "max_extreme"};

enum class Kind { Q4K, Q5K, Q6K };

static const char * kind_name(Kind k) {
    switch (k) {
        case Kind::Q4K: return "q4_k";
        case Kind::Q5K: return "q5_k";
        case Kind::Q6K: return "q6_k";
    }
    return "";
}

static size_t kind_bytes(Kind k) {
    switch (k) {
        case Kind::Q4K: return 144;
        case Kind::Q5K: return 176;
        case Kind::Q6K: return 210;
    }
    return 0;
}

// Deterministic splitmix64 generator; JSON vectors are reproducible.
struct Rng {
    uint64_t s;
    explicit Rng(uint64_t seed) : s(seed) {}
    uint64_t next() {
        uint64_t z = (s += 0x9e3779b97f4a7c15ull);
        z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ull;
        z = (z ^ (z >> 27)) * 0x94d049bb133111ebull;
        return z ^ (z >> 31);
    }
    uint32_t u32() { return static_cast<uint32_t>(next() >> 32); }
    uint32_t below(uint32_t n) { return u32() % n; }
};

static float half_to_float(uint16_t h) {
    uint32_t sign = static_cast<uint32_t>(h & 0x8000u) << 16;
    uint32_t exp = (h >> 10) & 0x1Fu;
    uint32_t man = h & 0x3FFu;
    uint32_t bits;
    if (exp == 0) {
        if (man == 0) {
            bits = sign;
        } else {
            int e = -14;
            uint32_t m = man;
            while ((m & 0x400u) == 0) {
                m <<= 1;
                --e;
            }
            m &= 0x3FFu;
            bits = sign | (static_cast<uint32_t>(e + 127) << 23) | (m << 13);
        }
    } else if (exp == 31) {
        bits = sign | 0x7F800000u | (man << 13);
    } else {
        bits = sign | ((exp + 127 - 15) << 23) | (man << 13);
    }
    float f;
    std::memcpy(&f, &bits, sizeof(f));
    return f;
}

static uint32_t f32_bits(float f) {
    uint32_t u;
    std::memcpy(&u, &f, sizeof(u));
    return u;
}

static uint16_t le16(const uint8_t * p) {
    return static_cast<uint16_t>(p[0] | (static_cast<uint16_t>(p[1]) << 8));
}

static void put_le16(uint8_t * p, uint16_t v) {
    p[0] = static_cast<uint8_t>(v & 0xFFu);
    p[1] = static_cast<uint8_t>(v >> 8);
}

static float read_le_f32(const uint8_t * p) {
    uint32_t v = static_cast<uint32_t>(p[0]) | (static_cast<uint32_t>(p[1]) << 8) |
                 (static_cast<uint32_t>(p[2]) << 16) | (static_cast<uint32_t>(p[3]) << 24);
    float f;
    std::memcpy(&f, &v, sizeof(f));
    return f;
}

// llama.cpp get_scale_min_k4 (ggml/src/ggml-quants.c:889-896).
static void scale_min_k4(int j, const uint8_t * q, uint8_t & sc, uint8_t & m) {
    if (j < 4) {
        sc = static_cast<uint8_t>(q[j] & 63u);
        m = static_cast<uint8_t>(q[j + 4] & 63u);
    } else {
        sc = static_cast<uint8_t>((q[j + 4] & 0x0Fu) | ((q[j - 4] >> 6) << 4));
        m = static_cast<uint8_t>((q[j + 4] >> 4) | ((q[j] >> 6) << 4));
    }
}

// Inverse of scale_min_k4 used to build scale/min boundary blocks.
static void pack_scale_min_k4(const uint8_t sc[8], const uint8_t m[8], uint8_t q[12]) {
    std::memset(q, 0, 12);
    for (int j = 0; j < 4; ++j) {
        q[j] |= static_cast<uint8_t>(sc[j] & 63u);
        q[j + 4] |= static_cast<uint8_t>(m[j] & 63u);
    }
    for (int j = 4; j < 8; ++j) {
        q[j - 4] |= static_cast<uint8_t>(((sc[j] >> 4) & 3u) << 6);
        q[j] |= static_cast<uint8_t>(((m[j] >> 4) & 3u) << 6);
        q[j + 4] |= static_cast<uint8_t>((sc[j] & 0x0Fu) | ((m[j] & 0x0Fu) << 4));
    }
}

static uint16_t random_half(Rng & rng) {
    uint16_t sign = (rng.u32() & 1u) ? 0x8000u : 0u;
    uint32_t exp = 5u + rng.below(20u);
    uint32_t man = rng.below(1024u);
    return static_cast<uint16_t>(sign | (exp << 10) | man);
}

static std::vector<uint8_t> make_weight(Kind kind, int scenario, uint64_t seed) {
    const size_t n = kind_bytes(kind);
    std::vector<uint8_t> w(n, 0);
    Rng rng(seed);
    std::string name = kScenarios[scenario];
    if (name == "random") {
        for (size_t i = 0; i < n; ++i) {
            w[i] = static_cast<uint8_t>(rng.u32() & 0xFFu);
        }
        if (kind == Kind::Q4K || kind == Kind::Q5K) {
            put_le16(w.data() + 0, random_half(rng));
            put_le16(w.data() + 2, random_half(rng));
        } else {
            put_le16(w.data() + 208, random_half(rng));
        }
        return w;
    }
    if (name == "zero") {
        return w;
    }
    uint8_t sc[8];
    uint8_t mn[8];
    if (name == "tie") {
        static const uint8_t sc_tie[8] = {1, 2, 3, 4, 5, 6, 7, 63};
        static const uint8_t m_tie[8] = {63, 7, 8, 9, 10, 11, 12, 13};
        std::memcpy(sc, sc_tie, 8);
        std::memcpy(mn, m_tie, 8);
        if (kind == Kind::Q4K) {
            put_le16(w.data() + 0, 0x3800u);  // 0.5
            put_le16(w.data() + 2, 0x3400u);  // 0.25
            pack_scale_min_k4(sc, mn, w.data() + 4);
            for (int i = 0; i < 128; ++i) {
                w[16 + i] = static_cast<uint8_t>((i % 16) | ((15 - (i % 16)) << 4));
            }
        } else if (kind == Kind::Q5K) {
            put_le16(w.data() + 0, 0x3800u);
            put_le16(w.data() + 2, 0x3400u);
            pack_scale_min_k4(sc, mn, w.data() + 4);
            for (int i = 0; i < 32; ++i) {
                w[16 + i] = static_cast<uint8_t>(((i * 37 + 11) ^ 0xA5) & 0xFF);
            }
            for (int i = 0; i < 128; ++i) {
                w[48 + i] = static_cast<uint8_t>((i % 16) | ((15 - (i % 16)) << 4));
            }
        } else {
            for (int i = 0; i < 128; ++i) {
                w[i] = static_cast<uint8_t>((i * 13 + 5) & 0xFF);
            }
            for (int i = 0; i < 64; ++i) {
                w[128 + i] = static_cast<uint8_t>((i * 29 + 7) & 0xFF);
            }
            static const int8_t q6sc[16] = {-128, -64, -1, 0, 1, 2, 3, 63,
                                            127, -127, -2, 42, -42, 100, -100, 31};
            for (int i = 0; i < 16; ++i) {
                w[192 + i] = static_cast<uint8_t>(q6sc[i]);
            }
            put_le16(w.data() + 208, 0x3800u);
        }
        return w;
    }
    if (name == "min_extreme") {
        if (kind == Kind::Q4K || kind == Kind::Q5K) {
            put_le16(w.data() + 0, 0x0001u);  // smallest positive subnormal half
            put_le16(w.data() + 2, 0x8001u);  // smallest negative subnormal half
            for (int i = 0; i < 8; ++i) {
                sc[i] = 0;
                mn[i] = 0;
            }
            sc[0] = 1;
            mn[0] = 1;
            pack_scale_min_k4(sc, mn, w.data() + 4);
            if (kind == Kind::Q4K) {
                w[16] = 1;  // one nonzero nibble
            } else {
                w[48] = 1;  // one nonzero nibble; qh stays zero
            }
        } else {
            put_le16(w.data() + 208, 0x0001u);
            for (int i = 0; i < 16; ++i) {
                w[192 + i] = 0;
            }
            w[192] = 1;
        }
        return w;
    }
    // max_extreme
    if (kind == Kind::Q4K || kind == Kind::Q5K) {
        put_le16(w.data() + 0, 0x7BFFu);  // +65504
        put_le16(w.data() + 2, 0xFBFFu);  // -65504
        for (int i = 0; i < 8; ++i) {
            sc[i] = 63;
            mn[i] = 63;
        }
        pack_scale_min_k4(sc, mn, w.data() + 4);
        if (kind == Kind::Q4K) {
            std::memset(w.data() + 16, 0xFF, 128);
        } else {
            std::memset(w.data() + 16, 0xFF, 32);
            std::memset(w.data() + 48, 0xFF, 128);
        }
    } else {
        put_le16(w.data() + 208, 0x7BFFu);
        std::memset(w.data() + 0, 0xFF, 128);
        std::memset(w.data() + 128, 0xFF, 64);
        for (int i = 0; i < 16; ++i) {
            w[192 + i] = 127;
        }
    }
    return w;
}

static std::vector<float> make_q8_x(int scenario, uint64_t seed) {
    std::vector<float> x(256, 0.0f);
    Rng rng(seed);
    std::string name = kScenarios[scenario];
    if (name == "random") {
        for (int i = 0; i < 256; ++i) {
            int v = static_cast<int>(rng.below(2001u)) - 1000;
            x[i] = static_cast<float>(v) / 256.0f;
        }
        return x;
    }
    if (name == "zero") {
        return x;
    }
    if (name == "tie") {
        // max is -127.0 (first strict maximum), so iscale = -127 / -127 = 1.
        static const float ties[16] = {
            0.5f, 1.5f, 2.5f, 3.5f, -0.5f, -1.5f, -2.5f, -3.5f,
            4.5f, -4.5f, 10.5f, -10.5f, 126.5f, -126.5f, 63.0f, -63.0f,
        };
        x[0] = -127.0f;
        for (int i = 1; i < 256; ++i) {
            x[i] = ties[(i - 1) % 16];
        }
        return x;
    }
    if (name == "min_extreme") {
        static const float mult[8] = {0.5f, -0.25f, 0.125f, -0.75f,
                                      0.03125f, -0.5f, 0.0f, 0.875f};
        x[0] = -1.0e-20f;
        for (int i = 1; i < 256; ++i) {
            x[i] = (1.0e-20f * mult[(i - 1) % 8]);
        }
        return x;
    }
    // max_extreme: positive max so iscale and d are negative. Magnitude 1e20
    // keeps max-extreme weights times max-extreme activations finite in f32.
    static const float mult[8] = {-0.5f, 0.25f, -0.125f, 0.75f,
                                  -0.03125f, 0.5f, 0.0f, -0.875f};
    x[0] = 1.0e20f;
    for (int i = 1; i < 256; ++i) {
        x[i] = 1.0e20f * mult[(i - 1) % 8];
    }
    return x;
}

struct BlockIntegers {
    int32_t qsum;
    int32_t bias;
};

static BlockIntegers ints_q4_k(const uint8_t * w, const uint8_t * y) {
    uint8_t sc[8], mn[8];
    for (int j = 0; j < 8; ++j) {
        scale_min_k4(j, w + 4, sc[j], mn[j]);
    }
    const int8_t * yq = reinterpret_cast<const int8_t *>(y + 4);
    int32_t bias = 0;
    for (int g = 0; g < 16; ++g) {
        int16_t b = static_cast<int16_t>(le16(y + 260 + 2 * g));
        bias += static_cast<int32_t>(b) * static_cast<int32_t>(mn[g / 2]);
    }
    int32_t qsum = 0;
    const uint8_t * qs = w + 16;
    for (int j = 0; j < 8; ++j) {
        const uint8_t * q = qs + (j / 2) * 32;
        int32_t dot = 0;
        for (int l = 0; l < 32; ++l) {
            int qv = (j % 2 == 0) ? (q[l] & 0xF) : (q[l] >> 4);
            dot += qv * static_cast<int32_t>(yq[j * 32 + l]);
        }
        qsum += static_cast<int32_t>(sc[j]) * dot;
    }
    return {qsum, bias};
}

static BlockIntegers ints_q5_k(const uint8_t * w, const uint8_t * y) {
    uint8_t sc[8], mn[8];
    for (int j = 0; j < 8; ++j) {
        scale_min_k4(j, w + 4, sc[j], mn[j]);
    }
    const int8_t * yq = reinterpret_cast<const int8_t *>(y + 4);
    int32_t bias = 0;
    for (int g = 0; g < 16; ++g) {
        int16_t b = static_cast<int16_t>(le16(y + 260 + 2 * g));
        bias += static_cast<int32_t>(b) * static_cast<int32_t>(mn[g / 2]);
    }
    int32_t qsum = 0;
    const uint8_t * qh = w + 16;
    const uint8_t * qs = w + 48;
    for (int j = 0; j < 8; ++j) {
        const uint8_t * q = qs + (j / 2) * 32;
        uint8_t mask = static_cast<uint8_t>(1u << (2 * (j / 2) + (j % 2)));
        int32_t dot = 0;
        for (int l = 0; l < 32; ++l) {
            int qv = ((j % 2 == 0) ? (q[l] & 0xF) : (q[l] >> 4)) +
                     ((qh[l] & mask) ? 16 : 0);
            dot += qv * static_cast<int32_t>(yq[j * 32 + l]);
        }
        qsum += static_cast<int32_t>(sc[j]) * dot;
    }
    return {qsum, bias};
}

static int32_t qsum_q6_k(const uint8_t * w, const uint8_t * y) {
    const uint8_t * ql = w;
    const uint8_t * qh = w + 128;
    const int8_t * sc = reinterpret_cast<const int8_t *>(w + 192);
    const int8_t * yq = reinterpret_cast<const int8_t *>(y + 4);
    int32_t qsum = 0;
    for (int half = 0; half < 2; ++half) {
        const uint8_t * qlh = ql + half * 64;
        const uint8_t * qhh = qh + half * 32;
        const int8_t * sch = sc + half * 8;
        const int8_t * yh = yq + half * 128;
        for (int l = 0; l < 32; ++l) {
            int is = l / 16;
            int q1 = static_cast<int>((qlh[l] & 0xF) | (((qhh[l] >> 0) & 3) << 4)) - 32;
            int q2 = static_cast<int>((qlh[l + 32] & 0xF) | (((qhh[l] >> 2) & 3) << 4)) - 32;
            int q3 = static_cast<int>((qlh[l] >> 4) | (((qhh[l] >> 4) & 3) << 4)) - 32;
            int q4 = static_cast<int>((qlh[l + 32] >> 4) | (((qhh[l] >> 6) & 3) << 4)) - 32;
            qsum += static_cast<int32_t>(sch[is + 0]) * q1 * static_cast<int32_t>(yh[l]);
            qsum += static_cast<int32_t>(sch[is + 2]) * q2 * static_cast<int32_t>(yh[l + 32]);
            qsum += static_cast<int32_t>(sch[is + 4]) * q3 * static_cast<int32_t>(yh[l + 64]);
            qsum += static_cast<int32_t>(sch[is + 6]) * q4 * static_cast<int32_t>(yh[l + 96]);
        }
    }
    return qsum;
}

static BlockIntegers block_integers(Kind kind, const uint8_t * w, const uint8_t * y) {
    switch (kind) {
        case Kind::Q4K: return ints_q4_k(w, y);
        case Kind::Q5K: return ints_q5_k(w, y);
        case Kind::Q6K: return {qsum_q6_k(w, y), 0};
    }
    return {0, 0};
}

// Canonical f32 order from docs/phase21/k-quants.md §3.1, no FMA.
static float canonical_step(Kind kind, const uint8_t * w, const uint8_t * y, float sumf,
                            BlockIntegers * out_ints) {
    BlockIntegers bi = block_integers(kind, w, y);
    if (out_ints != nullptr) {
        *out_ints = bi;
    }
    const float yd = read_le_f32(y);
    float wd;
    float wmin = 0.0f;
    if (kind == Kind::Q4K) {
        wd = half_to_float(le16(w + 0)) * yd;
        wmin = half_to_float(le16(w + 2)) * yd;
    } else if (kind == Kind::Q5K) {
        wd = half_to_float(le16(w + 0)) * yd;
        wmin = half_to_float(le16(w + 2)) * yd;
    } else {
        wd = half_to_float(le16(w + 208)) * yd;
    }
    sumf = sumf + wd * static_cast<float>(bi.qsum);
    if (kind != Kind::Q6K) {
        sumf = sumf - wmin * static_cast<float>(bi.bias);
    }
    return sumf;
}

static float canonical_block(Kind kind, const uint8_t * w, const uint8_t * y) {
    return canonical_step(kind, w, y, 0.0f, nullptr);
}

static float canonical_row(Kind kind, const std::vector<uint8_t> & w, const std::vector<uint8_t> & y,
                           int nb) {
    const size_t wb = kind_bytes(kind);
    float sumf = 0.0f;
    for (int b = 0; b < nb; ++b) {
        sumf = canonical_step(kind, w.data() + static_cast<size_t>(b) * wb,
                              y.data() + static_cast<size_t>(b) * 292, sumf, nullptr);
    }
    return sumf;
}

static float llama_dot_generic(Kind kind, const void * w, const void * y, int nb) {
    float s = 0.0f;
    int n = nb * 256;
    switch (kind) {
        case Kind::Q4K: ggml_vec_dot_q4_K_q8_K_generic(n, &s, 0, w, 0, y, 0, 1); break;
        case Kind::Q5K: ggml_vec_dot_q5_K_q8_K_generic(n, &s, 0, w, 0, y, 0, 1); break;
        case Kind::Q6K: ggml_vec_dot_q6_K_q8_K_generic(n, &s, 0, w, 0, y, 0, 1); break;
    }
    return s;
}

static float llama_dot_dispatch(Kind kind, const void * w, const void * y, int nb) {
    float s = 0.0f;
    int n = nb * 256;
    switch (kind) {
        case Kind::Q4K: ggml_vec_dot_q4_K_q8_K(n, &s, 0, w, 0, y, 0, 1); break;
        case Kind::Q5K: ggml_vec_dot_q5_K_q8_K(n, &s, 0, w, 0, y, 0, 1); break;
        case Kind::Q6K: ggml_vec_dot_q6_K_q8_K(n, &s, 0, w, 0, y, 0, 1); break;
    }
    return s;
}

static std::string json_u32s(const std::vector<uint32_t> & v) {
    std::string s = "[";
    for (size_t i = 0; i < v.size(); ++i) {
        if (i != 0) s += ",";
        s += std::to_string(v[i]);
    }
    s += "]";
    return s;
}

static std::string json_i32s(const std::vector<int32_t> & v) {
    std::string s = "[";
    for (size_t i = 0; i < v.size(); ++i) {
        if (i != 0) s += ",";
        s += std::to_string(v[i]);
    }
    s += "]";
    return s;
}

static std::string json_u8s(const std::vector<uint8_t> & v) {
    std::string s = "[";
    for (size_t i = 0; i < v.size(); ++i) {
        if (i != 0) s += ",";
        s += std::to_string(static_cast<unsigned>(v[i]));
    }
    s += "]";
    return s;
}

static std::string json_i16s(const int16_t * v, size_t n) {
    std::string s = "[";
    for (size_t i = 0; i < n; ++i) {
        if (i != 0) s += ",";
        s += std::to_string(static_cast<int>(v[i]));
    }
    s += "]";
    return s;
}

static std::string json_str(const std::string & v) {
    std::string s = "\"";
    for (char c : v) {
        if (c == '"' || c == '\\') s += '\\';
        s += c;
    }
    s += "\"";
    return s;
}

struct DotPair {
    int w;
    int x;
    const char * name;
};

int main() {
    // 1. Q8_K activation blocks (llama.cpp reference quantizer).
    std::vector<std::vector<uint8_t>> q8raw(5);
    std::vector<std::vector<uint32_t>> q8xbits(5);
    std::vector<std::vector<uint32_t>> q8d_bits(5);
    std::vector<std::string> q8bsums(5);
    for (int i = 0; i < 5; ++i) {
        std::vector<float> x = make_q8_x(i, 0x1000 + static_cast<uint64_t>(i) * 97);
        std::vector<uint32_t> xb(256);
        for (int j = 0; j < 256; ++j) xb[j] = f32_bits(x[j]);
        q8xbits[i] = xb;

        block_q8_K q;
        std::memset(&q, 0, sizeof(q));  // zero block: llama.cpp omits bsums
        quantize_row_q8_K_ref(x.data(), &q, 256);
        std::vector<uint8_t> raw(292);
        std::memcpy(raw.data(), &q, 292);
        q8raw[i] = raw;
        std::vector<uint32_t> db(1, f32_bits(q.d));
        q8d_bits[i] = db;
        q8bsums[i] = json_i16s(q.bsums, 16);
    }

    // 2. Weight blocks and llama.cpp dequantization outputs.
    std::map<int, std::vector<std::vector<uint8_t>>> weights;
    std::map<int, std::vector<std::vector<uint32_t>>> deq_bits;
    for (int k = 0; k < 3; ++k) {
        Kind kind = static_cast<Kind>(k);
        std::vector<std::vector<uint8_t>> ws(5);
        std::vector<std::vector<uint32_t>> outs(5);
        for (int i = 0; i < 5; ++i) {
            uint64_t seed = 0x2000 + static_cast<uint64_t>(k) * 1009 + static_cast<uint64_t>(i) * 131;
            std::vector<uint8_t> w = make_weight(kind, i, seed);
            ws[i] = w;
            std::vector<float> out(256);
            if (kind == Kind::Q4K) {
                block_q4_K blk;
                std::memcpy(&blk, w.data(), 144);
                dequantize_row_q4_K(&blk, out.data(), 256);
            } else if (kind == Kind::Q5K) {
                block_q5_K blk;
                std::memcpy(&blk, w.data(), 176);
                dequantize_row_q5_K(&blk, out.data(), 256);
            } else {
                block_q6_K blk;
                std::memcpy(&blk, w.data(), 210);
                dequantize_row_q6_K(&blk, out.data(), 256);
            }
            std::vector<uint32_t> bits(256);
            for (int j = 0; j < 256; ++j) bits[j] = f32_bits(out[j]);
            outs[i] = bits;
        }
        weights[k] = ws;
        deq_bits[k] = outs;
    }

    // 3. Dot vectors: per-block pairs plus a four-block row.
    static const DotPair kDotPairs[] = {
        {0, 0, "random_x_random"},
        {0, 1, "random_x_zero"},
        {1, 0, "zero_x_random"},
        {2, 2, "tie_x_tie"},
        {3, 3, "min_extreme_x_min_extreme"},
        {4, 4, "max_extreme_x_max_extreme"},
        {4, 0, "max_extreme_x_random"},
    };
    // Four moderate blocks with distinct f32 order contributions, so the row
    // result checks the sequential canonical accumulation order.
    static const int kRowW[4] = {0, 2, 0, 2};
    static const int kRowX[4] = {2, 0, 0, 2};

    std::string out;
    out += "{\n";
    out += "  \"schema\": \"kquant-vectors-v1\",\n";
    out += "  \"llama_cpp_commit\": " + json_str(kLlamaCommit) + ",\n";
    out += "  \"harness\": \"tools/models/kquant_ref.cpp\",\n";
    out += "  \"description\": \"Deterministic K-quant vectors generated from the pinned llama.cpp build. Dequant and Q8_K quantization bytes call llama.cpp directly; canonical_bits use the no-FMA order of docs/phase21/k-quants.md section 3.1.\",\n";
    out += "  \"q8_k\": {\n";
    out += "    \"quantizer\": \"quantize_row_q8_K_ref\",\n";
    out += "    \"zero_block_note\": \"Output block is zero-filled before calling llama.cpp so the omitted zero-block bsums are deterministic zeros.\",\n";
    out += "    \"blocks\": [\n";
    for (int i = 0; i < 5; ++i) {
        out += "      {\"name\": " + json_str(kScenarios[i]);
        out += ", \"x_bits\": " + json_u32s(q8xbits[i]);
        out += ", \"d_bits\": " + std::to_string(q8d_bits[i][0]);
        out += ", \"bsums\": " + q8bsums[i];
        out += ", \"raw\": " + json_u8s(q8raw[i]) + "}";
        out += (i == 4 ? "\n" : ",\n");
    }
    out += "    ]\n";
    out += "  },\n";

    for (int k = 0; k < 3; ++k) {
        Kind kind = static_cast<Kind>(k);
        out += "  " + json_str(kind_name(kind)) + ": {\n";
        out += "    \"dequant\": [\n";
        for (int i = 0; i < 5; ++i) {
            out += "      {\"name\": " + json_str(kScenarios[i]);
            out += ", \"weight_bytes\": " + json_u8s(weights[k][i]);
            out += ", \"out_bits\": " + json_u32s(deq_bits[k][i]) + "}";
            out += (i == 4 ? "\n" : ",\n");
        }
        out += "    ],\n";
        out += "    \"dots\": [\n";
        for (size_t p = 0; p < sizeof(kDotPairs) / sizeof(kDotPairs[0]); ++p) {
            const DotPair & dp = kDotPairs[p];
            const std::vector<uint8_t> & w = weights[k][dp.w];
            const std::vector<uint8_t> & y = q8raw[dp.x];
            BlockIntegers bi = block_integers(kind, w.data(), y.data());
            float canon = canonical_block(kind, w.data(), y.data());
            float gen = llama_dot_generic(kind, w.data(), y.data(), 1);
            float disp = llama_dot_dispatch(kind, w.data(), y.data(), 1);
            out += "      {\"name\": " + json_str(dp.name);
            out += ", \"weight_case\": " + json_str(kScenarios[dp.w]);
            out += ", \"x_case\": " + json_str(kScenarios[dp.x]);
            out += ", \"qsum\": " + std::to_string(bi.qsum);
            out += ", \"bias\": " + std::to_string(bi.bias);
            out += ", \"canonical_bits\": " + std::to_string(f32_bits(canon));
            out += ", \"llama_generic_bits\": " + std::to_string(f32_bits(gen));
            out += ", \"llama_dispatch_bits\": " + std::to_string(f32_bits(disp)) + "}";
            out += (p + 1 == sizeof(kDotPairs) / sizeof(kDotPairs[0]) ? "\n" : ",\n");
        }
        out += "    ],\n";
        // Row: four super-blocks in increasing memory order.
        std::vector<uint8_t> wrow, yrow;
        std::vector<int32_t> qsums, biases;
        for (int b = 0; b < 4; ++b) {
            const std::vector<uint8_t> & w = weights[k][kRowW[b]];
            const std::vector<uint8_t> & y = q8raw[kRowX[b]];
            wrow.insert(wrow.end(), w.begin(), w.end());
            yrow.insert(yrow.end(), y.begin(), y.end());
            BlockIntegers bi = block_integers(kind, w.data(), y.data());
            qsums.push_back(bi.qsum);
            biases.push_back(bi.bias);
        }
        float canon_row = canonical_row(kind, wrow, yrow, 4);
        float gen_row = llama_dot_generic(kind, wrow.data(), yrow.data(), 4);
        float disp_row = llama_dot_dispatch(kind, wrow.data(), yrow.data(), 4);
        out += "    \"row\": {\"weight_cases\": [";
        for (int b = 0; b < 4; ++b) {
            if (b != 0) out += ",";
            out += json_str(kScenarios[kRowW[b]]);
        }
        out += "], \"x_cases\": [";
        for (int b = 0; b < 4; ++b) {
            if (b != 0) out += ",";
            out += json_str(kScenarios[kRowX[b]]);
        }
        out += "], \"qsum\": " + json_i32s(qsums);
        out += ", \"bias\": " + json_i32s(biases);
        out += ", \"canonical_bits\": " + std::to_string(f32_bits(canon_row));
        out += ", \"llama_generic_bits\": " + std::to_string(f32_bits(gen_row));
        out += ", \"llama_dispatch_bits\": " + std::to_string(f32_bits(disp_row)) + "}\n";
        out += "  }";
        out += (k == 2 ? "\n" : ",\n");
    }
    out += "}\n";

    std::fwrite(out.data(), 1, out.size(), stdout);
    return 0;
}
