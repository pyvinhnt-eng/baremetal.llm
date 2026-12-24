// Reference oracle for LFM3 text: runs unpatched llama.cpp on a GGUF.
//   oracle tok MODEL < TEXTS          texts separated by NUL; one line of ids each
//   oracle gen MODEL OUTDIR N THREADS PROMPT_FILE
//                                     tokens, activations of the first batch, logits, greedy output
// Special tokens are parsed and no BOS is added. Test oracle only.
#include "ggml-backend.h"
#include "ggml.h"
#include "llama.h"

#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <iostream>
#include <iterator>
#include <string>
#include <vector>

struct Dump {
    std::string dir;
    bool on = false;
    FILE * index = nullptr;
};

static bool wanted(const char * n) {
    return strncmp(n, "l_out-", 6) == 0 || strcmp(n, "result_norm") == 0 || strstr(n, "conv.out_proj") ||
           strstr(n, "self_attn.out_proj") || strcmp(n, "model.embed_tokens") == 0;
}

static bool on_eval(ggml_tensor * t, bool ask, void * data) {
    Dump & d = *static_cast<Dump *>(data);
    const bool want = d.on && t->type == GGML_TYPE_F32 && wanted(t->name);
    if (ask || !want) {
        return ask ? want : true;
    }
    std::vector<char> buf(ggml_nbytes(t));
    ggml_backend_tensor_get(t, buf.data(), 0, buf.size());
    const std::string path = d.dir + "/" + t->name + ".f32";
    FILE * f = fopen(path.c_str(), "wb");
    if (!f || fwrite(buf.data(), 1, buf.size(), f) != buf.size()) {
        perror(path.c_str());
        exit(1);
    }
    fclose(f);
    fprintf(d.index, "%s %lld %lld\n", t->name, (long long) t->ne[0], (long long) ggml_nrows(t));
    return true;
}

static std::vector<llama_token> tokenize(const llama_vocab * vocab, const std::string & s) {
    std::vector<llama_token> toks(s.size() + 8);
    const int n = llama_tokenize(vocab, s.data(), s.size(), toks.data(), toks.size(), false, true);
    if (n < 0) {
        exit(1);
    }
    toks.resize(n);
    return toks;
}

int main(int argc, char ** argv) {
    const bool gen = argc == 7 && !strcmp(argv[1], "gen");
    if (!gen && !(argc == 3 && !strcmp(argv[1], "tok"))) {
        fprintf(stderr, "usage: oracle tok MODEL | oracle gen MODEL OUTDIR N THREADS PROMPT_FILE\n");
        return 2;
    }
    llama_backend_init();
    llama_model_params mp = llama_model_default_params();
    mp.n_gpu_layers = 0;
    mp.vocab_only = !gen;
    llama_model * model = llama_model_load_from_file(argv[2], mp);
    if (!model) {
        return 1;
    }
    const llama_vocab * vocab = llama_model_get_vocab(model);
    if (!gen) {
        std::string all((std::istreambuf_iterator<char>(std::cin)), {});
        for (size_t at = 0; at < all.size();) {
            const size_t end = std::min(all.find('\0', at), all.size());
            const char * sep = "";
            for (llama_token t : tokenize(vocab, all.substr(at, end - at))) {
                printf("%s%d", sep, t);
                sep = " ";
            }
            printf("\n");
            at = end + 1;
        }
        return 0;
    }

    Dump dump;
    dump.dir = argv[3];
    const int n_predict = atoi(argv[4]);
    std::ifstream in(argv[6], std::ios::binary);
    std::vector<llama_token> toks = tokenize(vocab, std::string((std::istreambuf_iterator<char>(in)), {}));
    dump.index = fopen((dump.dir + "/tensors.txt").c_str(), "w");
    FILE * ft = fopen((dump.dir + "/tokens.txt").c_str(), "w");
    FILE * fl = fopen((dump.dir + "/logits.f32").c_str(), "wb");
    if (!dump.index || !ft || !fl || toks.empty()) {
        return 1;
    }

    llama_context_params cp = llama_context_default_params();
    cp.n_ctx = 2048;
    cp.n_batch = cp.n_ubatch = 1024;
    cp.n_threads = cp.n_threads_batch = atoi(argv[5]);
    cp.type_k = cp.type_v = GGML_TYPE_F32;
    // ORACLE_FLASH=1: the same maths through another attention kernel, to
    // measure how far the reference drifts from itself.
    cp.flash_attn_type = getenv("ORACLE_FLASH") ? LLAMA_FLASH_ATTN_TYPE_ENABLED : LLAMA_FLASH_ATTN_TYPE_DISABLED;
    cp.cb_eval = on_eval;
    cp.cb_eval_user_data = &dump;
    llama_context * ctx = llama_init_from_model(model, cp);
    if (!ctx) {
        return 1;
    }
    const int n_vocab = llama_vocab_n_tokens(vocab);
    fprintf(ft, "prompt");
    for (llama_token t : toks) {
        fprintf(ft, " %d", t);
    }
    fprintf(ft, "\n");

    dump.on = true;
    llama_batch batch = llama_batch_get_one(toks.data(), toks.size());
    llama_token next = 0;
    for (int step = 0; step < n_predict; ++step) {
        const int64_t t0 = ggml_time_us();
        if (llama_decode(ctx, batch) != 0) {
            return 1;
        }
        const double ms = (ggml_time_us() - t0) / 1000.0;
        dump.on = false;
        const float * lg = llama_get_logits_ith(ctx, -1);
        fwrite(lg, sizeof(float), n_vocab, fl);
        int a = 0, b = -1;
        for (int i = 1; i < n_vocab; ++i) {
            if (lg[i] > lg[a]) {
                b = a;
                a = i;
            } else if (b < 0 || lg[i] > lg[b]) {
                b = i;
            }
        }
        // step, greedy token, runner-up, margin, top logit, step time
        fprintf(ft, "gen %d %d %d %.6f %.6f %.1f\n", step, a, b, lg[a] - lg[b], lg[a], ms);
        char piece[256];
        const int pn = llama_token_to_piece(vocab, a, piece, sizeof(piece), 0, true);
        fwrite(piece, 1, pn > 0 ? pn : 0, stdout);
        if (llama_vocab_is_eog(vocab, a)) {
            break;
        }
        next = a;
        batch = llama_batch_get_one(&next, 1);
    }
    printf("\n");
    fclose(ft);
    fclose(fl);
    fclose(dump.index);
    llama_free(ctx);
    llama_model_free(model);
    return 0;
}
