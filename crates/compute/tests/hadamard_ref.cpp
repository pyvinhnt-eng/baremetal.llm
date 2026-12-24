// Golden-vector generator for tests/hadamard_vectors.rs. It only calls the
// public ggml API of the pinned llama.cpp checkout (base 1f1e6cb).
//
// The rotation matrix is filled with zeros: a non-zero result therefore proves
// that ggml took its FWHT path for GGML_HINT_SRC0_IS_HADAMARD instead of a
// dense product.
//
//   c++ -std=c++17 -O2 -I$LLAMA/ggml/include hadamard_ref.cpp -L$LLAMA/build/bin \
//     -lggml-base -lggml-cpu -Wl,-rpath,$LLAMA/build/bin -o hadamard_ref
//   ./hadamard_ref > hadamard_golden.txt
#include "ggml.h"
#include "ggml-cpu.h"

#include <cstdint>
#include <cstdio>
#include <cstring>
#include <unistd.h>
#include <vector>

static uint32_t next(uint32_t & x) {
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    return x;
}

static uint64_t fnv(const float * v, size_t n) {
    uint64_t h = 0xcbf29ce484222325ull;
    for (size_t i = 0; i < n; i++) {
        uint32_t b;
        memcpy(&b, v + i, 4);
        for (int s = 0; s < 32; s += 8) {
            h = (h ^ ((b >> s) & 0xff)) * 0x100000001b3ull;
        }
    }
    return h;
}

// mode: 0 identity, 1 explicit, 2 explicit-post
static void run(int width, int block, int mode, int hd, int nk, int rep) {
    std::vector<float> in(width), signs(width);
    uint32_t a = (uint32_t) width * 2654435761u + 1u;
    uint32_t b = a ^ 0xa5a5a5a5u;
    for (int i = 0; i < width; i++) {
        const uint32_t x = next(a);
        in[i] = (float) ((int32_t) (x >> 8) - 8388608) / 65536.0f * (float) (1u << (x & 7)) / 16.0f;
        signs[i] = (next(b) & 1) ? -1.0f : 1.0f;
    }

    ggml_init_params params = { 64u * 1024 * 1024, nullptr, false };
    ggml_context * ctx = ggml_init(params);

    ggml_tensor * rot = ggml_new_tensor_2d(ctx, GGML_TYPE_F32, block, block);
    memset(rot->data, 0, ggml_nbytes(rot));
    ggml_tensor * x = ggml_new_tensor_1d(ctx, GGML_TYPE_F32, width);
    memcpy(x->data, in.data(), ggml_nbytes(x));
    ggml_tensor * d = ggml_new_tensor_1d(ctx, GGML_TYPE_F32, width);
    memcpy(d->data, signs.data(), ggml_nbytes(d));

    ggml_tensor * cur = x;
    if (rep > 1) {
        cur = ggml_reshape_4d(ctx, cur, hd, nk, rep, 1);
        cur = ggml_cont(ctx, ggml_permute(ctx, cur, 0, 2, 1, 3));
        cur = ggml_reshape_1d(ctx, cur, width);
    }
    if (mode == 1) {
        cur = ggml_mul(ctx, cur, d);
    }
    cur = ggml_mul_mat(ctx, rot, ggml_reshape_2d(ctx, cur, block, width / block));
    ggml_mul_mat_set_hint(cur, GGML_HINT_SRC0_IS_HADAMARD);
    cur = ggml_reshape_1d(ctx, cur, width);
    if (mode == 2) {
        cur = ggml_mul(ctx, cur, d);
    }

    ggml_cgraph * gf = ggml_new_graph(ctx);
    ggml_build_forward_expand(gf, cur);
    if (ggml_graph_compute_with_ctx(ctx, gf, 1) != GGML_STATUS_SUCCESS) {
        fprintf(stderr, "compute failed\n");
        _exit(1);
    }
    printf("%d %d %d %d %d %d %016llx %016llx\n", width, block, mode, hd, nk, rep,
           (unsigned long long) fnv(in.data(), width),
           (unsigned long long) fnv((const float *) cur->data, width));
    ggml_free(ctx);
}

int main() {
    printf("# width block mode hd nk rep fnv1a64(input) fnv1a64(output)\n");
    const int widths[] = { 5120, 6144, 17408 };
    const int blocks[] = { 4, 64, 1024 };
    for (int w : widths) {
        for (int bs : blocks) {
            for (int mode = 0; mode < 3; mode++) {
                run(w, bs, mode, w, 1, 1);
            }
        }
    }
    for (int bs : blocks) {
        for (int mode = 0; mode < 3; mode++) {
            run(6144, bs, mode, 128, 16, 3);
        }
    }
    return 0;
}
