// Layer-by-layer reference dump against pinned llama.cpp (Phase 20 C1).
// Evaluates one prompt (special tokens parsed, no BOS added) on the CPU and
// writes every graph tensor whose name matches one of the requested names
// (exact, or "<name>-<layer>") as raw f32 to the output file:
//   repeated: u32 name_len, name bytes, u32 ne0, u32 ne1, ne0*ne1 f32
// usage: ref_layers --model M --prompt P --out F [--ubatch U] name...
#include "llama.h"
#include "ggml.h"
#include "ggml-backend.h"

#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

struct Dump {
    std::vector<std::string> names;
    FILE * out = nullptr;
    std::vector<uint8_t> buf;
};

static bool wanted(const Dump & d, const char * name) {
    for (const auto & n : d.names) {
        size_t l = n.size();
        if (strncmp(name, n.c_str(), l) != 0) continue;
        if (name[l] == 0) return true;
        if (name[l] == '-') {
            const char * p = name + l + 1;
            if (!*p) continue;
            while (*p >= '0' && *p <= '9') p++;
            if (*p == 0) return true;
        }
    }
    return false;
}

static bool cb(struct ggml_tensor * t, bool ask, void * user) {
    Dump & d = *(Dump *) user;
    if (!wanted(d, t->name)) return ask ? false : true;
    if (ask) return true;
    if (t->type != GGML_TYPE_F32 || !ggml_is_contiguous(t)) return true;
    size_t nbytes = ggml_nbytes(t);
    d.buf.resize(nbytes);
    ggml_backend_tensor_get(t, d.buf.data(), 0, nbytes);
    uint32_t len = (uint32_t) strlen(t->name);
    uint32_t ne0 = (uint32_t) t->ne[0];
    uint32_t ne1 = (uint32_t) (ggml_nelements(t) / t->ne[0]);
    fwrite(&len, 4, 1, d.out);
    fwrite(t->name, 1, len, d.out);
    fwrite(&ne0, 4, 1, d.out);
    fwrite(&ne1, 4, 1, d.out);
    fwrite(d.buf.data(), 1, nbytes, d.out);
    return true;
}

int main(int argc, char ** argv) {
    std::string model, prompt, out;
    int ubatch = 0;
    Dump d;
    for (int i = 1; i < argc; i++) {
        std::string a = argv[i];
        if (a == "--model" && i + 1 < argc) model = argv[++i];
        else if (a == "--prompt" && i + 1 < argc) prompt = argv[++i];
        else if (a == "--out" && i + 1 < argc) out = argv[++i];
        else if (a == "--ubatch" && i + 1 < argc) ubatch = atoi(argv[++i]);
        else d.names.push_back(a);
    }
    if (model.empty() || prompt.empty() || out.empty() || d.names.empty()) {
        fprintf(stderr, "usage: ref_layers --model M --prompt P --out F [--ubatch U] name...\n");
        return 2;
    }
    d.out = fopen(out.c_str(), "wb");
    if (!d.out) return 1;
    llama_backend_init();
    llama_model_params mp = llama_model_default_params();
    mp.n_gpu_layers = 0;
    llama_model * m = llama_model_load_from_file(model.c_str(), mp);
    if (!m) return 1;
    const llama_vocab * vocab = llama_model_get_vocab(m);
    int n = -llama_tokenize(vocab, prompt.c_str(), prompt.size(), nullptr, 0, false, true);
    std::vector<llama_token> toks(n);
    llama_tokenize(vocab, prompt.c_str(), prompt.size(), toks.data(), n, false, true);
    llama_context_params cp = llama_context_default_params();
    cp.n_ctx = 512;
    cp.n_batch = 512;
    cp.n_ubatch = ubatch > 0 ? ubatch : 512;
    cp.n_threads = 1;
    cp.n_threads_batch = 1;
    cp.flash_attn_type = LLAMA_FLASH_ATTN_TYPE_DISABLED;
    cp.type_k = GGML_TYPE_F32;
    cp.type_v = GGML_TYPE_F32;
    cp.cb_eval = cb;
    cp.cb_eval_user_data = &d;
    llama_context * ctx = llama_init_from_model(m, cp);
    if (!ctx) return 1;
    llama_batch b = llama_batch_get_one(toks.data(), (int) toks.size());
    if (llama_decode(ctx, b) != 0) return 1;
    fclose(d.out);
    printf("tokens=%d\n", n);
    llama_free(ctx);
    llama_model_free(m);
    return 0;
}
