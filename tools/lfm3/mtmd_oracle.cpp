// Reference oracle for LFM3 images: runs unpatched llama.cpp (mtmd) on raw RGB.
//   mtmd_oracle MODEL MMPROJ RGB WIDTH HEIGHT MAX_TOKENS OUT N PROMPT
// With HEIGHT 0, RGB is WIDTH samples of 16 kHz mono sound (f32).
// OUT.f32 gets the embeddings; stdout the picture's grid, the prompt's tokens
// and N greedy tokens. PROMPT has <__media__> where the picture goes.
#include "ggml.h"
#include "llama.h"
#include "mtmd-helper.h"
#include "mtmd.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

int main(int argc, char ** argv) {
    if (argc != 10) return 2;
    const uint32_t w = atoi(argv[4]), h = atoi(argv[5]);
    std::vector<unsigned char> rgb(h ? (size_t) w * h * 3 : (size_t) w * 4);
    FILE * f = fopen(argv[3], "rb");
    if (!f || fread(rgb.data(), 1, rgb.size(), f) != rgb.size()) return 3;
    fclose(f);
    llama_log_set([](ggml_log_level, const char *, void *) {}, nullptr);
    mtmd_log_set([](ggml_log_level, const char *, void *) {}, nullptr);
    llama_backend_init();
    auto mp = llama_model_default_params();
    mp.n_gpu_layers = 0;
    llama_model * model = llama_model_load_from_file(argv[1], mp);
    auto cp = llama_context_default_params();
    cp.n_ctx = 4096; cp.n_batch = 4096; cp.n_ubatch = 4096; cp.n_threads = cp.n_threads_batch = 8;
    llama_context * ctx = llama_init_from_model(model, cp);
    auto vp = mtmd_context_params_default();
    vp.use_gpu = false; vp.n_threads = 8; vp.warmup = false; vp.image_max_tokens = atoi(argv[6]);
    // The other attention kernel, to see how far the reference is from itself.
    if (getenv("ORACLE_FLASH")) vp.flash_attn_type = (llama_flash_attn_type) atoi(getenv("ORACLE_FLASH"));
    mtmd_context * mt = mtmd_init_from_file(argv[2], model, vp);
    if (!ctx || !mt) return 4;
    mtmd_bitmap * bmp = h ? mtmd_bitmap_init(w, h, rgb.data())
                          : mtmd_bitmap_init_from_audio(w, (const float *) rgb.data());
    const mtmd_bitmap * bmps[] = {bmp};
    mtmd_input_text text = {argv[9], strlen(argv[9]), false, true};
    mtmd_input_chunks * chunks = mtmd_input_chunks_init();
    if (mtmd_tokenize(mt, chunks, &text, bmps, 1)) return 5;
    for (size_t i = 0; i < mtmd_input_chunks_size(chunks); i++) {
        auto * c = mtmd_input_chunks_get(chunks, i);
        size_t n = 0;
        if (mtmd_input_chunk_get_type(c) == MTMD_INPUT_CHUNK_TYPE_TEXT) {
            const llama_token * t = mtmd_input_chunk_get_tokens_text(c, &n);
            printf("text");
            for (size_t j = 0; j < n; j++) printf(" %d", t[j]);
            printf("\n");
        } else {
            n = mtmd_input_chunk_get_n_tokens(c);
            printf("media %zu\n", n);
            const int64_t t0 = ggml_time_us();
            if (mtmd_encode_chunk(mt, c)) return 6;
            fprintf(stderr, "encode %.0f ms\n", (ggml_time_us() - t0) / 1e3);
            f = fopen((std::string(argv[7]) + ".f32").c_str(), "wb");
            fwrite(mtmd_get_output_embd(mt), 4, n * llama_model_n_embd_inp(model), f);
            fclose(f);
        }
    }
    llama_pos past = 0;
    if (mtmd_helper_eval_chunks(mt, ctx, chunks, 0, 0, 4096, true, &past)) return 7;
    const llama_vocab * vocab = llama_model_get_vocab(model);
    printf("out");
    for (int i = 0; i < atoi(argv[8]); i++) {
        const float * l = llama_get_logits_ith(ctx, -1);
        llama_token t = std::max_element(l, l + llama_vocab_n_tokens(vocab)) - l;
        printf(" %d", t);
        // How far ahead of the next best it is.
        if (getenv("ORACLE_MARGIN")) {
            float next = -INFINITY; int n = -1;
            for (int j = 0; j < llama_vocab_n_tokens(vocab); j++) if (j != t && l[j] > next) { next = l[j]; n = j; }
            printf("(%.2f over %d)", l[t] - next, n);
        }
        if (llama_vocab_is_eog(vocab, t)) break;
        if (llama_decode(ctx, llama_batch_get_one(&t, 1))) return 8;
    }
    printf("\npast %d\n", past);
}
