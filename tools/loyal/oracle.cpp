// Reference oracle for Phase 24: runs the officially patched llama.cpp on a
// GGUF and dumps tokens, selected activations, logits and greedy output.
// Usage: oracle MODEL OUTDIR N_PREDICT THREADS PROMPT_FILE
// The prompt is tokenized with special tokens parsed and no BOS added.
#include "ggml-backend.h"
#include "ggml.h"
#include "llama.h"

#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <iterator>
#include <string>
#include <vector>

struct Dump {
    std::string dir;
    bool on = false;
    FILE * index = nullptr;
};

static bool wanted(const char * name) {
    static const char * bases[] = { "model.input_embed", "attn_norm-", "l_out-", "attn_residual-",
                                    "linear_attn_out-", "final_output-", "attn_output-", "result_norm" };
    for (const char * b : bases) {
        const size_t n = strlen(b);
        if (b[n - 1] == '-' ? strncmp(name, b, n) == 0 : strcmp(name, b) == 0) {
            return true;
        }
    }
    return false;
}

static bool on_eval(ggml_tensor * t, bool ask, void * data) {
    Dump & d = *static_cast<Dump *>(data);
    const bool want = d.on && t->type == GGML_TYPE_F32 && wanted(t->name);
    if (ask || !want) {
        return ask ? want : true;
    }
    std::vector<char> buf(ggml_nbytes(t));
    ggml_backend_tensor_get(t, buf.data(), 0, buf.size());
    std::string path = d.dir + "/" + t->name + ".f32";
    FILE * f = fopen(path.c_str(), "wb");
    if (!f || fwrite(buf.data(), 1, buf.size(), f) != buf.size()) {
        perror(path.c_str());
        exit(1);
    }
    fclose(f);
    fprintf(d.index, "%s %lld %lld\n", t->name, (long long) t->ne[0], (long long) ggml_nrows(t));
    return true;
}

int main(int argc, char ** argv) {
    if (argc != 6) {
        fprintf(stderr, "usage: oracle MODEL OUTDIR N_PREDICT THREADS PROMPT_FILE\n");
        return 2;
    }
    const std::string dir = argv[2];
    const int n_predict = atoi(argv[3]);
    const int threads = atoi(argv[4]);
    std::ifstream in(argv[5], std::ios::binary);
    const std::string prompt((std::istreambuf_iterator<char>(in)), {});

    Dump dump;
    dump.dir = dir;
    dump.index = fopen((dir + "/tensors.txt").c_str(), "w");
    if (!dump.index) {
        perror("tensors.txt");
        return 1;
    }

    llama_backend_init();
    llama_model_params mp = llama_model_default_params();
    mp.n_gpu_layers = 0;
    llama_model * model = llama_model_load_from_file(argv[1], mp);
    if (!model) {
        return 1;
    }
    const llama_vocab * vocab = llama_model_get_vocab(model);
    std::vector<llama_token> toks(prompt.size() + 8);
    const int n = llama_tokenize(vocab, prompt.data(), prompt.size(), toks.data(), toks.size(), false, true);
    if (n <= 0) {
        return 1;
    }
    toks.resize(n);

    llama_context_params cp = llama_context_default_params();
    cp.n_ctx = 1024;
    cp.n_batch = cp.n_ubatch = 512;
    cp.n_threads = cp.n_threads_batch = threads;
    cp.type_k = cp.type_v = GGML_TYPE_F32;
    // ORACLE_FLASH=1 is a control: the same maths through another attention
    // kernel, to measure how far the reference drifts from itself.
    cp.flash_attn_type = getenv("ORACLE_FLASH") ? LLAMA_FLASH_ATTN_TYPE_ENABLED : LLAMA_FLASH_ATTN_TYPE_DISABLED;
    cp.cb_eval = on_eval;
    cp.cb_eval_user_data = &dump;
    llama_context * ctx = llama_init_from_model(model, cp);
    if (!ctx) {
        return 1;
    }

    const int n_vocab = llama_vocab_n_tokens(vocab);
    FILE * ft = fopen((dir + "/tokens.txt").c_str(), "w");
    FILE * fl = fopen((dir + "/logits.f32").c_str(), "wb");
    if (!ft || !fl) {
        return 1;
    }
    fprintf(ft, "prompt");
    for (llama_token t : toks) {
        fprintf(ft, " %d", t);
    }
    fprintf(ft, "\n");

    dump.on = true;
    llama_batch batch = llama_batch_get_one(toks.data(), n);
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
        fflush(ft);
        char piece[256];
        const int pn = llama_token_to_piece(vocab, a, piece, sizeof(piece), 0, true);
        fwrite(piece, 1, pn > 0 ? pn : 0, stdout);
        fflush(stdout);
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
