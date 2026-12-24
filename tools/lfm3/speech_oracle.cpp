// Reference oracle for LFM3 speech: runs unpatched llama.cpp (mtmd).
//   speech_oracle MODEL MMPROJ OUT MAX_FRAMES TEXT
// Codes are found in order and the best is taken, so nothing is random.
// stdout: the prompt's tokens, then a line of codes for each frame and the
// leads of each chosen code. OUT.f32 gets the sound.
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
    if (argc != 6) return 2;
    llama_log_set([](ggml_log_level, const char *, void *) {}, nullptr);
    mtmd_log_set([](ggml_log_level, const char *, void *) {}, nullptr);
    llama_backend_init();
    auto mp = llama_model_default_params();
    mp.n_gpu_layers = 0;
    llama_model * model = llama_model_load_from_file(argv[1], mp);
    auto cp = llama_context_default_params();
    cp.n_ctx = 2048; cp.n_batch = 2048; cp.n_ubatch = 2048; cp.n_threads = cp.n_threads_batch = 8;
    cp.embeddings = true;
    llama_context * ctx = llama_init_from_model(model, cp);
    auto vp = mtmd_context_params_default();
    vp.use_gpu = false; vp.n_threads = 8; vp.warmup = false;
    if (getenv("ORACLE_FLASH")) vp.flash_attn_type = (llama_flash_attn_type) atoi(getenv("ORACLE_FLASH"));
    // Codes to go on with instead of the best ones: the output of another run.
    FILE * given = getenv("ORACLE_CODES") ? fopen(getenv("ORACLE_CODES"), "r") : nullptr;
    mtmd_context * mt = mtmd_init_from_file(argv[2], model, vp);
    if (!ctx || !mt) return 4;
    mtmd_gen_state * state = mtmd_gen_state_init(mt, mtmd_gen_state_params_default());
    const std::string prompt = std::string("<|startoftext|><|im_start|>system\nPerform TTS in American English using a female voice.<|im_end|>\n<|im_start|>user\n")
        + argv[5] + "<|im_end|>\n<|im_start|>assistant\n<think></think><|audio_start|>";
    std::vector<llama_token> ids(prompt.size() + 16);
    ids.resize(llama_tokenize(llama_model_get_vocab(model), prompt.c_str(), prompt.size(), ids.data(), ids.size(), false, true));
    printf("prompt");
    for (auto t : ids) printf(" %d", t);
    printf("\n");
    if (llama_decode(ctx, llama_batch_get_one(ids.data(), ids.size()))) return 5;
    const int n_embd = llama_model_n_embd_inp(model);
    std::vector<float> pcm;
    std::vector<int32_t> hist;
    llama_pos pos = ids.size();
    const mtmd_gen_inp def = mtmd_gen_inp_default(mt);
    for (int f = 0; f < atoi(argv[4]); f++) {
        std::vector<float> h(llama_get_embeddings_ith(ctx, -1), llama_get_embeddings_ith(ctx, -1) + n_embd);
        std::vector<int32_t> codes(12, -1);
        mtmd_gen_inp inp = def;
        inp.type = MTMD_GEN_PROCESS_TYPE_GEN_CODE;
        inp.embd = h.data(); inp.codes = codes.data(); inp.n_codes = 12;
        mtmd_gen_out out{};
        std::vector<float> lead(12);
        int words = 0;
        for (int k = 0; k < 12; k += 4) {
            if (mtmd_gen_audio_process(mt, state, &inp, &out)) return 6;
            words = out.n_feats / 12;
            std::vector<float> l(out.feats, out.feats + out.n_feats);
            for (int i = k; i < k + 4; i++) {
                float * s = l.data() + i * words;
                std::vector<bool> seen(words);
                const int n = hist.size() / 12;
                for (int p = std::max(0, n - def.penalty_last_n); p < n; p++) {
                    const int c = hist[p * 12 + i];
                    if (!seen[c]) s[c] = s[c] > 0 ? s[c] / def.penalty_repeat : s[c] * def.penalty_repeat;
                    seen[c] = true;
                }
                const int best = std::max_element(s, s + words) - s;
                float next = -INFINITY;
                for (int j = 0; j < words; j++) if (j != best) next = std::max(next, s[j]);
                lead[i] = s[best] - next;
                codes[i] = best;
            }
        }
        printf("frame");
        for (int c : codes) printf(" %d", c);
        printf(" lead");
        for (float l : lead) printf(" %.3f", l);
        printf("\n");
        if (given) {
            char line[1024];
            while (fgets(line, sizeof line, given) && strncmp(line, "frame", 5)) {}
            char * p = line + 5;
            for (int & c : codes) c = strtol(p, &p, 10);
        }
        if (std::count(codes.begin(), codes.end(), words - 1)) break;
        hist.insert(hist.end(), codes.begin(), codes.end());
        if (mtmd_gen_audio_process(mt, state, &inp, &out)) return 7;
        std::vector<float> next(out.embd, out.embd + n_embd);
        inp.type = MTMD_GEN_PROCESS_TYPE_GEN_WAV;
        if (mtmd_gen_audio_process(mt, state, &inp, &out)) return 8;
        pcm.insert(pcm.end(), out.audio, out.audio + out.n_samples);
        llama_batch b = llama_batch_init(1, n_embd, 1);
        std::copy(next.begin(), next.end(), b.embd);
        b.n_tokens = 1; b.pos[0] = pos++; b.n_seq_id[0] = 1; b.seq_id[0][0] = 0; b.logits[0] = 1;
        if (llama_decode(ctx, b)) return 9;
        llama_batch_free(b);
    }
    mtmd_gen_inp end = def;
    end.type = MTMD_GEN_PROCESS_TYPE_GEN_WAV; end.codes = nullptr; end.n_codes = 0;
    mtmd_gen_out out{};
    if (!hist.empty() && !mtmd_gen_audio_process(mt, state, &end, &out)) pcm.insert(pcm.end(), out.audio, out.audio + out.n_samples);
    FILE * o = fopen((std::string(argv[3]) + ".f32").c_str(), "wb");
    fwrite(pcm.data(), 4, pcm.size(), o);
    fclose(o);
    printf("samples %zu\n", pcm.size());
}
