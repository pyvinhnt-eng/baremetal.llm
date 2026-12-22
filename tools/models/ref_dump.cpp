// Reference dump built against pinned llama.cpp for parity vectors.
// OWNER: Agent D. Compiled on demand by tools/models/parity.sh.
//
// usage: ref_dump --model M --prompt P -n N [--workers W]
//                 [--logits-steps K] [--top-logits K] [--ubatch U]
// Prints one JSON object on stdout: prompt tokens, greedy generated token ids
// (exactly N, EOG is not stopped) and top-k logits before the first K steps.

#include "llama.h"

#include <algorithm>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

static std::string json_escape(const std::string & s) {
    std::string out;
    out.reserve(s.size() + 2);
    out.push_back('"');
    for (unsigned char c : s) {
        switch (c) {
            case '"': out += "\\\""; break;
            case '\\': out += "\\\\"; break;
            case '\n': out += "\\n"; break;
            case '\r': out += "\\r"; break;
            case '\t': out += "\\t"; break;
            default:
                if (c < 0x20) {
                    char buf[8];
                    std::snprintf(buf, sizeof(buf), "\\u%04x", c);
                    out += buf;
                } else {
                    out.push_back((char) c);
                }
        }
    }
    out.push_back('"');
    return out;
}

static void batch_set_tokens(llama_batch_ext * batch, const llama_token * tokens, int32_t n_tokens, llama_pos pos_0) {
    llama_batch_ext_clear(batch);
    for (int32_t i = 0; i < n_tokens; ++i) {
        const int32_t idx = llama_batch_ext_add_token(batch, 0, tokens[i]);
        const llama_pos pos = pos_0 + i;
        llama_batch_ext_set_pos(batch, idx, &pos);
    }
    llama_batch_ext_set_output_logits(batch, n_tokens - 1, true);
}

static int greedy(const float * logits, int n_vocab) {
    int best = 0;
    float best_v = logits[0];
    for (int i = 1; i < n_vocab; ++i) {
        if (logits[i] > best_v) {
            best_v = logits[i];
            best = i;
        }
    }
    return best;
}

int main(int argc, char ** argv) {
    std::string model_path;
    std::string prompt;
    int n_predict = 64;
    int workers = 1;
    int logits_steps = 4;
    int top_k = 5;
    int ubatch = 0;
    for (int i = 1; i < argc; ++i) {
        if (strcmp(argv[i], "--model") == 0 && i + 1 < argc) {
            model_path = argv[++i];
        } else if (strcmp(argv[i], "--prompt") == 0 && i + 1 < argc) {
            prompt = argv[++i];
        } else if (strcmp(argv[i], "-n") == 0 && i + 1 < argc) {
            n_predict = std::atoi(argv[++i]);
        } else if (strcmp(argv[i], "--workers") == 0 && i + 1 < argc) {
            workers = std::atoi(argv[++i]);
        } else if (strcmp(argv[i], "--logits-steps") == 0 && i + 1 < argc) {
            logits_steps = std::atoi(argv[++i]);
        } else if (strcmp(argv[i], "--top-logits") == 0 && i + 1 < argc) {
            top_k = std::atoi(argv[++i]);
        } else if (strcmp(argv[i], "--ubatch") == 0 && i + 1 < argc) {
            ubatch = std::atoi(argv[++i]);
        } else {
            std::fprintf(stderr, "ref_dump: unknown argument %s\n", argv[i]);
            return 2;
        }
    }
    if (model_path.empty() || n_predict <= 0 || workers <= 0 || top_k <= 0 || ubatch < 0) {
        std::fprintf(stderr, "ref_dump: missing/invalid arguments\n");
        return 2;
    }

    llama_backend_init();
    llama_model_params model_params = llama_model_default_params();
    model_params.n_gpu_layers = 0;
    llama_model * model = llama_model_load_from_file(model_path.c_str(), model_params);
    if (!model) {
        std::fprintf(stderr, "ref_dump: failed to load model\n");
        return 1;
    }
    const llama_vocab * vocab = llama_model_get_vocab(model);
    const int n_vocab = llama_vocab_n_tokens(vocab);

    const int n_prompt = -llama_tokenize(vocab, prompt.c_str(), prompt.size(), nullptr, 0, true, true);
    if (n_prompt <= 0) {
        std::fprintf(stderr, "ref_dump: tokenize failed\n");
        return 1;
    }
    std::vector<llama_token> prompt_tokens((size_t) n_prompt);
    if (llama_tokenize(vocab, prompt.c_str(), prompt.size(), prompt_tokens.data(), n_prompt, true, true) < 0) {
        std::fprintf(stderr, "ref_dump: tokenize failed\n");
        return 1;
    }

    const int n_ctx_train = llama_model_n_ctx_train(model);
    const int need_ctx = n_prompt + n_predict + 1;
    llama_context_params ctx_params = llama_context_default_params();
    ctx_params.n_ctx = (uint32_t) std::max(n_ctx_train, need_ctx);
    ctx_params.n_batch = (uint32_t) std::max(n_prompt + n_predict, 32);
    ctx_params.n_ubatch = ubatch > 0 && (uint32_t) ubatch < ctx_params.n_batch
        ? (uint32_t) ubatch
        : ctx_params.n_batch;
    ctx_params.n_threads = workers;
    ctx_params.n_threads_batch = workers;
    ctx_params.no_perf = true;
    ctx_params.flash_attn_type = LLAMA_FLASH_ATTN_TYPE_DISABLED;
    ctx_params.type_k = GGML_TYPE_F32;
    ctx_params.type_v = GGML_TYPE_F32;
    ctx_params.offload_kqv = false;
    llama_context * ctx = llama_init_from_model(model, ctx_params);
    if (!ctx) {
        std::fprintf(stderr, "ref_dump: failed to create context\n");
        return 1;
    }
    llama_batch_ext * batch = llama_batch_ext_init(ctx);

    std::vector<llama_token> generated;
    generated.reserve((size_t) n_predict);
    std::vector<std::string> top_logit_strings;

    int pos = 0;
    batch_set_tokens(batch, prompt_tokens.data(), n_prompt, 0);
    for (int step = 0; step < n_predict; ++step) {
        if (llama_process(ctx, LLAMA_PROCESS_TYPE_DECODE, batch) != 0) {
            std::fprintf(stderr, "ref_dump: decode failed at step %d\n", step);
            return 1;
        }
        pos += (step == 0) ? n_prompt : 1;
        const float * logits = llama_get_logits_ith(ctx, -1);
        if (!logits) {
            std::fprintf(stderr, "ref_dump: null logits at step %d\n", step);
            return 1;
        }
        if (step < logits_steps) {
            // capture as string via a small pipe-free helper below
            std::vector<std::pair<float, int>> best;
            best.reserve((size_t) top_k);
            for (int i = 0; i < n_vocab; ++i) {
                const float v = logits[i];
                if ((int) best.size() < top_k) {
                    best.emplace_back(v, i);
                } else if (v > best.back().first) {
                    best.back() = {v, i};
                } else {
                    continue;
                }
                std::sort(best.begin(), best.end(), [](const auto & a, const auto & b) {
                    if (a.first != b.first) return a.first > b.first;
                    return a.second < b.second;
                });
            }
            char buf[64];
            std::string s = "[";
            for (size_t i = 0; i < best.size(); ++i) {
                if (i) s += ", ";
                std::snprintf(buf, sizeof(buf), "[%d, %.9g]", best[i].second, (double) best[i].first);
                s += buf;
            }
            s += "]";
            top_logit_strings.push_back(s);
        }
        const int tok = greedy(logits, n_vocab);
        generated.push_back(tok);
        if (step + 1 < n_predict) {
            llama_token t = tok;
            batch_set_tokens(batch, &t, 1, pos);
        }
    }

    std::printf("{\n");
    std::printf("  \"prompt\": %s,\n", json_escape(prompt).c_str());
    std::printf("  \"n\": %d,\n", n_predict);
    std::printf("  \"prompt_tokens\": [");
    for (size_t i = 0; i < prompt_tokens.size(); ++i) {
        if (i) std::printf(", ");
        std::printf("%d", (int) prompt_tokens[i]);
    }
    std::printf("],\n");
    std::printf("  \"generated\": [");
    for (size_t i = 0; i < generated.size(); ++i) {
        if (i) std::printf(", ");
        std::printf("%d", (int) generated[i]);
    }
    std::printf("],\n");
    std::printf("  \"top_logits\": [");
    for (size_t i = 0; i < top_logit_strings.size(); ++i) {
        if (i) std::printf(", ");
        std::printf("%s", top_logit_strings[i].c_str());
    }
    std::printf("]\n");
    std::printf("}\n");

    llama_batch_ext_free(batch);
    llama_free(ctx);
    llama_model_free(model);
    llama_backend_free();
    return 0;
}
