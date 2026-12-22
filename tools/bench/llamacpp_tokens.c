/*
 * Phase 22 H1b: fixed-token-id llama.cpp runner for host-llamacpp.
 *
 * Uses only the public llama.cpp C API (llama.h) from the pinned CPU-only
 * build.  There are no GPU layers, prompts come from the given token-id file
 * (whitespace-separated decimal u32 token ids), sampling is greedy argmax
 * with ties to the lowest token id, and generation stops only after the
 * requested token count (no EOS/EOG early stop).
 *
 * Timing boundaries mirror bmllm's schema-v2 benchmark record
 * (crates/benchmark/src/runner.rs, platform/hosted/src/bench.rs):
 *   model_load_ns  = llama_backend_init + llama_model_load_from_file until
 *                    the model is ready (model-file hashing and token-file
 *                    parsing are outside, as in bmllm's `bench` CLI).
 *   context_init_ns (engine_init_ns in bmllm) = llama_init_from_model for the
 *                    first repetition, including KV/scratch allocation.  A
 *                    fresh context is created for every warm-up and measured
 *                    repetition, as bmllm creates a fresh Session per rep.
 *   prefill_ns     = time around llama_process(DECODE) of the whole prompt
 *                    batch (the sum of bmllm's chunked Session::prefill calls).
 *   ttft_ns        = from the start of prefill through greedy selection of
 *                    the first generated token, inclusive.
 *   token_latencies_ns = one entry per decode+sample of the next token, for
 *                    generated token 2..N (N-1 entries; generated token N is
 *                    not decoded, matching bmllm's run loop).  Empty for
 *                    output_tokens == 1.
 *
 * Batch sizes are explicit and echoed: n_batch = context length,
 * n_ubatch = min(context length, 512).
 *
 * Prints one JSON object on stdout; diagnostics go to stderr.
 */
#define _POSIX_C_SOURCE 200809L

#include "llama.h"

#include <ctype.h>
#include <errno.h>
#include <inttypes.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#ifndef LLAMACPP_COMMIT
#define LLAMACPP_COMMIT "unknown"
#endif

#define UBATCH_CAP 512u

static uint64_t now_ns(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0) {
        return 0;
    }
    return (uint64_t)ts.tv_sec * 1000000000ull + (uint64_t)ts.tv_nsec;
}

/* ------------------------------------------------------------------ SHA-256 */

typedef struct {
    uint32_t h[8];
    uint64_t total;
    uint8_t buf[64];
    size_t fill;
} sha256_ctx;

static uint32_t rotr32(uint32_t x, uint32_t n) {
    return (x >> n) | (x << (32u - n));
}

static const uint32_t SHA256_K[64] = {
    0x428a2f98u, 0x71374491u, 0xb5c0fbcfu, 0xe9b5dba5u,
    0x3956c25bu, 0x59f111f1u, 0x923f82a4u, 0xab1c5ed5u,
    0xd807aa98u, 0x12835b01u, 0x243185beu, 0x550c7dc3u,
    0x72be5d74u, 0x80deb1feu, 0x9bdc06a7u, 0xc19bf174u,
    0xe49b69c1u, 0xefbe4786u, 0x0fc19dc6u, 0x240ca1ccu,
    0x2de92c6fu, 0x4a7484aau, 0x5cb0a9dcu, 0x76f988dau,
    0x983e5152u, 0xa831c66du, 0xb00327c8u, 0xbf597fc7u,
    0xc6e00bf3u, 0xd5a79147u, 0x06ca6351u, 0x14292967u,
    0x27b70a85u, 0x2e1b2138u, 0x4d2c6dfcu, 0x53380d13u,
    0x650a7354u, 0x766a0abbu, 0x81c2c92eu, 0x92722c85u,
    0xa2bfe8a1u, 0xa81a664bu, 0xc24b8b70u, 0xc76c51a3u,
    0xd192e819u, 0xd6990624u, 0xf40e3585u, 0x106aa070u,
    0x19a4c116u, 0x1e376c08u, 0x2748774cu, 0x34b0bcb5u,
    0x391c0cb3u, 0x4ed8aa4au, 0x5b9cca4fu, 0x682e6ff3u,
    0x748f82eeu, 0x78a5636fu, 0x84c87814u, 0x8cc70208u,
    0x90befffau, 0xa4506cebu, 0xbef9a3f7u, 0xc67178f2u,
};

static void sha256_transform(sha256_ctx *c, const uint8_t block[64]) {
    uint32_t w[64];
    for (int i = 0; i < 16; i++) {
        w[i] = ((uint32_t)block[i * 4] << 24) |
               ((uint32_t)block[i * 4 + 1] << 16) |
               ((uint32_t)block[i * 4 + 2] << 8) |
               (uint32_t)block[i * 4 + 3];
    }
    for (int i = 16; i < 64; i++) {
        uint32_t s0 = rotr32(w[i - 15], 7) ^ rotr32(w[i - 15], 18) ^ (w[i - 15] >> 3);
        uint32_t s1 = rotr32(w[i - 2], 17) ^ rotr32(w[i - 2], 19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16] + s0 + w[i - 7] + s1;
    }
    uint32_t a = c->h[0], b = c->h[1], cc = c->h[2], d = c->h[3];
    uint32_t e = c->h[4], f = c->h[5], g = c->h[6], h = c->h[7];
    for (int i = 0; i < 64; i++) {
        uint32_t s1 = rotr32(e, 6) ^ rotr32(e, 11) ^ rotr32(e, 25);
        uint32_t ch = (e & f) ^ (~e & g);
        uint32_t t1 = h + s1 + ch + SHA256_K[i] + w[i];
        uint32_t s0 = rotr32(a, 2) ^ rotr32(a, 13) ^ rotr32(a, 22);
        uint32_t maj = (a & b) ^ (a & cc) ^ (b & cc);
        uint32_t t2 = s0 + maj;
        h = g;
        g = f;
        f = e;
        e = d + t1;
        d = cc;
        cc = b;
        b = a;
        a = t1 + t2;
    }
    c->h[0] += a;
    c->h[1] += b;
    c->h[2] += cc;
    c->h[3] += d;
    c->h[4] += e;
    c->h[5] += f;
    c->h[6] += g;
    c->h[7] += h;
}

static void sha256_init(sha256_ctx *c) {
    c->h[0] = 0x6a09e667u;
    c->h[1] = 0xbb67ae85u;
    c->h[2] = 0x3c6ef372u;
    c->h[3] = 0xa54ff53au;
    c->h[4] = 0x510e527fu;
    c->h[5] = 0x9b05688cu;
    c->h[6] = 0x1f83d9abu;
    c->h[7] = 0x5be0cd19u;
    c->total = 0;
    c->fill = 0;
}

static void sha256_update(sha256_ctx *c, const uint8_t *data, size_t len) {
    c->total += (uint64_t)len;
    while (len > 0) {
        size_t take = 64 - c->fill;
        if (take > len) {
            take = len;
        }
        memcpy(c->buf + c->fill, data, take);
        c->fill += take;
        data += take;
        len -= take;
        if (c->fill == 64) {
            sha256_transform(c, c->buf);
            c->fill = 0;
        }
    }
}

static void sha256_final(sha256_ctx *c, uint8_t out[32]) {
    uint64_t bits = c->total * 8ull;
    c->buf[c->fill++] = 0x80;
    if (c->fill > 56) {
        memset(c->buf + c->fill, 0, 64 - c->fill);
        sha256_transform(c, c->buf);
        c->fill = 0;
    }
    memset(c->buf + c->fill, 0, 56 - c->fill);
    for (int i = 0; i < 8; i++) {
        c->buf[56 + i] = (uint8_t)(bits >> (56 - i * 8));
    }
    sha256_transform(c, c->buf);
    for (int i = 0; i < 8; i++) {
        out[i * 4] = (uint8_t)(c->h[i] >> 24);
        out[i * 4 + 1] = (uint8_t)(c->h[i] >> 16);
        out[i * 4 + 2] = (uint8_t)(c->h[i] >> 8);
        out[i * 4 + 3] = (uint8_t)(c->h[i]);
    }
}

/* Little-endian u32 SHA-256 of the prompt token ids (phase22 prompt_sha256). */
static void prompt_sha256_hex(const uint32_t *tokens, size_t count, char out[65]) {
    static const char hex[] = "0123456789abcdef";
    sha256_ctx c;
    sha256_init(&c);
    for (size_t i = 0; i < count; i++) {
        uint8_t le[4] = {
            (uint8_t)(tokens[i] & 0xffu),
            (uint8_t)((tokens[i] >> 8) & 0xffu),
            (uint8_t)((tokens[i] >> 16) & 0xffu),
            (uint8_t)((tokens[i] >> 24) & 0xffu),
        };
        sha256_update(&c, le, 4);
    }
    uint8_t digest[32];
    sha256_final(&c, digest);
    for (size_t i = 0; i < 32; i++) {
        out[i * 2] = hex[digest[i] >> 4];
        out[i * 2 + 1] = hex[digest[i] & 0x0f];
    }
    out[64] = '\0';
}

/* -------------------------------------------------------------------- input */

static bool parse_u32_arg(const char *text, uint32_t *out) {
    if (!text || *text == '\0') {
        return false;
    }
    uint64_t v = 0;
    for (const char *p = text; *p; p++) {
        if (*p < '0' || *p > '9') {
            return false;
        }
        v = v * 10u + (uint64_t)(*p - '0');
        if (v > 0xffffffffull) {
            return false;
        }
    }
    *out = (uint32_t)v;
    return true;
}

static bool load_tokens_file(const char *path, uint32_t **out_ids, size_t *out_count,
                             char *err, size_t err_sz) {
    FILE *f = fopen(path, "rb");
    if (!f) {
        snprintf(err, err_sz, "cannot open token id file %s: %s", path, strerror(errno));
        return false;
    }
    size_t cap = 256;
    size_t count = 0;
    uint32_t *ids = malloc(cap * sizeof(*ids));
    if (!ids) {
        fclose(f);
        snprintf(err, err_sz, "out of memory reading token id file");
        return false;
    }
    int ch = fgetc(f);
    while (ch != EOF) {
        if (isspace((unsigned char)ch)) {
            ch = fgetc(f);
            continue;
        }
        if (ch < '0' || ch > '9') {
            snprintf(err, err_sz, "token id file %s has invalid character 0x%02x", path, ch);
            free(ids);
            fclose(f);
            return false;
        }
        uint64_t val = 0;
        while (ch >= '0' && ch <= '9') {
            val = val * 10u + (uint64_t)(ch - '0');
            if (val > 0xffffffffull) {
                snprintf(err, err_sz, "token id file %s has integer above u32", path);
                free(ids);
                fclose(f);
                return false;
            }
            ch = fgetc(f);
        }
        if (ch != EOF && !isspace((unsigned char)ch)) {
            snprintf(err, err_sz, "token id file %s has trailing non-whitespace character", path);
            free(ids);
            fclose(f);
            return false;
        }
        if (count == cap) {
            size_t ncap = cap * 2;
            uint32_t *grown = realloc(ids, ncap * sizeof(*ids));
            if (!grown) {
                free(ids);
                fclose(f);
                snprintf(err, err_sz, "out of memory reading token id file");
                return false;
            }
            ids = grown;
            cap = ncap;
        }
        ids[count++] = (uint32_t)val;
    }
    fclose(f);
    if (count == 0) {
        free(ids);
        snprintf(err, err_sz, "token id file %s is empty", path);
        return false;
    }
    *out_ids = ids;
    *out_count = count;
    return true;
}

/* ------------------------------------------------------------------- decode */

typedef struct {
    uint64_t context_init_ns;
    uint64_t prefill_ns;
    uint64_t ttft_ns;
} rep_timing;

static llama_token greedy_argmax(const float *logits, int32_t n_vocab) {
    /* Strict > keeps the lowest id on ties; NaN never compares greater. */
    int32_t best_id = 0;
    float best = logits[0];
    for (int32_t i = 1; i < n_vocab; i++) {
        if (logits[i] > best) {
            best = logits[i];
            best_id = i;
        }
    }
    return best_id;
}

static int run_one_rep(struct llama_model *model,
                       const struct llama_context_params *cparams,
                       const uint32_t *prompt, size_t prompt_len,
                       uint32_t gen, int32_t n_vocab,
                       llama_token *generated, uint64_t *latencies_ns,
                       rep_timing *timing,
                       char *err, size_t err_sz) {
    struct llama_context *ctx = NULL;
    struct llama_batch_ext *batch = NULL;
    int rc = -1;

    uint64_t init0 = now_ns();
    ctx = llama_init_from_model(model, *cparams);
    timing->context_init_ns = now_ns() - init0;
    if (!ctx) {
        snprintf(err, err_sz, "llama_init_from_model failed");
        return -1;
    }

    batch = llama_batch_ext_init(ctx);
    if (!batch) {
        snprintf(err, err_sz, "llama_batch_ext_init failed");
        goto cleanup;
    }

    for (size_t i = 0; i < prompt_len; i++) {
        int32_t idx = llama_batch_ext_add_token(batch, 0, (llama_token)prompt[i]);
        if (idx < 0) {
            snprintf(err, err_sz, "cannot add prompt token %zu to batch (error %" PRId32 ")", i, idx);
            goto cleanup;
        }
        llama_pos pos = (llama_pos)i;
        if (!llama_batch_ext_set_pos(batch, idx, &pos)) {
            snprintf(err, err_sz, "cannot set position for prompt token %zu", i);
            goto cleanup;
        }
        if (!llama_batch_ext_set_output_logits(batch, idx, i + 1 == prompt_len)) {
            snprintf(err, err_sz, "cannot set output logits flag for prompt token %zu", i);
            goto cleanup;
        }
    }

    uint64_t t0 = now_ns();
    uint64_t before = now_ns();
    int32_t ret = llama_process(ctx, LLAMA_PROCESS_TYPE_DECODE, batch);
    uint64_t after = now_ns();
    if (ret != 0) {
        snprintf(err, err_sz, "llama_process prefill failed with %" PRId32, ret);
        goto cleanup;
    }
    timing->prefill_ns = after - before;

    const float *logits = llama_get_logits_ith(ctx, -1);
    if (!logits) {
        snprintf(err, err_sz, "no logits after prefill");
        goto cleanup;
    }
    generated[0] = greedy_argmax(logits, n_vocab);
    timing->ttft_ns = now_ns() - t0;

    for (uint32_t step = 1; step < gen; step++) {
        llama_batch_ext_clear(batch);
        int32_t idx = llama_batch_ext_add_token(batch, 0, generated[step - 1]);
        if (idx < 0) {
            snprintf(err, err_sz, "cannot add generated token %u to batch (error %" PRId32 ")", step - 1, idx);
            goto cleanup;
        }
        llama_pos pos = (llama_pos)(prompt_len + step - 1);
        if (!llama_batch_ext_set_pos(batch, idx, &pos) ||
            !llama_batch_ext_set_output_logits(batch, idx, true)) {
            snprintf(err, err_sz, "cannot configure decode batch at step %u", step);
            goto cleanup;
        }
        uint64_t d0 = now_ns();
        ret = llama_process(ctx, LLAMA_PROCESS_TYPE_DECODE, batch);
        if (ret != 0) {
            snprintf(err, err_sz, "llama_process decode failed at step %u with %" PRId32, step, ret);
            goto cleanup;
        }
        logits = llama_get_logits_ith(ctx, -1);
        if (!logits) {
            snprintf(err, err_sz, "no logits at decode step %u", step);
            goto cleanup;
        }
        generated[step] = greedy_argmax(logits, n_vocab);
        latencies_ns[step - 1] = now_ns() - d0;
    }

    rc = 0;

cleanup:
    if (batch) {
        llama_batch_ext_free(batch);
    }
    if (ctx) {
        llama_free(ctx);
    }
    return rc;
}

/* -------------------------------------------------------------------- JSON */

static void print_json_string(const char *s) {
    putchar('"');
    for (const unsigned char *p = (const unsigned char *)s; *p; p++) {
        switch (*p) {
            case '"': fputs("\\\"", stdout); break;
            case '\\': fputs("\\\\", stdout); break;
            case '\b': fputs("\\b", stdout); break;
            case '\f': fputs("\\f", stdout); break;
            case '\n': fputs("\\n", stdout); break;
            case '\r': fputs("\\r", stdout); break;
            case '\t': fputs("\\t", stdout); break;
            default:
                if (*p < 0x20) {
                    printf("\\u%04x", (unsigned)*p);
                } else {
                    putchar(*p);
                }
                break;
        }
    }
    putchar('"');
}

static void usage(FILE *out) {
    fputs(
        "usage: llamacpp-tokens --model M --tokens-file F --context N --threads N "
        "--gen N --warmup N\n"
        "  Fixed-token-id CPU-only llama.cpp runner. Token file: whitespace-separated\n"
        "  decimal u32 token ids. Prints one JSON object on stdout.\n",
        out);
}

struct cli_opts {
    const char *model;
    const char *tokens_file;
    uint32_t context;
    uint32_t threads;
    uint32_t gen;
    uint32_t warmup;
    bool has_context, has_threads, has_gen, has_warmup;
};

static bool take_value(int argc, char **argv, int *i, const char **out) {
    if (*i + 1 >= argc) {
        return false;
    }
    *i += 1;
    *out = argv[*i];
    return true;
}

static bool parse_cli(int argc, char **argv, struct cli_opts *o, bool *help, char *err, size_t err_sz) {
    memset(o, 0, sizeof(*o));
    *help = false;
    for (int i = 1; i < argc; i++) {
        const char *arg = argv[i];
        const char *val = NULL;
        if (strcmp(arg, "-h") == 0 || strcmp(arg, "--help") == 0) {
            *help = true;
            return true;
        } else if (strcmp(arg, "--model") == 0) {
            if (!take_value(argc, argv, &i, &val)) goto missing;
            o->model = val;
        } else if (strcmp(arg, "--tokens-file") == 0) {
            if (!take_value(argc, argv, &i, &val)) goto missing;
            o->tokens_file = val;
        } else if (strcmp(arg, "--context") == 0) {
            if (!take_value(argc, argv, &i, &val)) goto missing;
            if (!parse_u32_arg(val, &o->context)) {
                snprintf(err, err_sz, "--context must be a non-negative integer");
                return false;
            }
            o->has_context = true;
        } else if (strcmp(arg, "--threads") == 0) {
            if (!take_value(argc, argv, &i, &val)) goto missing;
            if (!parse_u32_arg(val, &o->threads)) {
                snprintf(err, err_sz, "--threads must be a positive integer");
                return false;
            }
            o->has_threads = true;
        } else if (strcmp(arg, "--gen") == 0) {
            if (!take_value(argc, argv, &i, &val)) goto missing;
            if (!parse_u32_arg(val, &o->gen)) {
                snprintf(err, err_sz, "--gen must be a positive integer");
                return false;
            }
            o->has_gen = true;
        } else if (strcmp(arg, "--warmup") == 0) {
            if (!take_value(argc, argv, &i, &val)) goto missing;
            if (!parse_u32_arg(val, &o->warmup)) {
                snprintf(err, err_sz, "--warmup must be a non-negative integer");
                return false;
            }
            o->has_warmup = true;
        } else {
            snprintf(err, err_sz, "unknown argument: %s", arg);
            return false;
        }
        continue;
    missing:
        snprintf(err, err_sz, "missing value for %s", arg);
        return false;
    }
    if (!o->model || !o->tokens_file || !o->has_context || !o->has_threads ||
        !o->has_gen || !o->has_warmup) {
        snprintf(err, err_sz, "all of --model, --tokens-file, --context, --threads, --gen and --warmup are required");
        return false;
    }
    if (o->threads == 0) {
        snprintf(err, err_sz, "--threads must be >= 1");
        return false;
    }
    if (o->gen == 0) {
        snprintf(err, err_sz, "--gen must be >= 1");
        return false;
    }
    if (o->context == 0) {
        snprintf(err, err_sz, "--context must be >= 1");
        return false;
    }
    return true;
}

int main(int argc, char **argv) {
    struct cli_opts opts;
    bool help = false;
    char err[512];
    if (!parse_cli(argc, argv, &opts, &help, err, sizeof(err))) {
        fprintf(stderr, "llamacpp-tokens: error: %s\n", err);
        usage(stderr);
        return 2;
    }
    if (help) {
        usage(stdout);
        return 0;
    }

    uint32_t *prompt = NULL;
    size_t prompt_len = 0;
    if (!load_tokens_file(opts.tokens_file, &prompt, &prompt_len, err, sizeof(err))) {
        fprintf(stderr, "llamacpp-tokens: error: %s\n", err);
        return 2;
    }
    char prompt_hash[65];
    prompt_sha256_hex(prompt, prompt_len, prompt_hash);

    uint64_t model_t0 = now_ns();
    llama_backend_init();
    struct llama_model_params mparams = llama_model_default_params();
    mparams.n_gpu_layers = 0;
    mparams.split_mode = LLAMA_SPLIT_MODE_NONE;
    struct llama_model *model = llama_model_load_from_file(opts.model, mparams);
    uint64_t model_load_ns = now_ns() - model_t0;
    if (!model) {
        fprintf(stderr, "llamacpp-tokens: error: failed to load model %s\n", opts.model);
        free(prompt);
        return 2;
    }

    const struct llama_vocab *vocab = llama_model_get_vocab(model);
    int32_t n_vocab = llama_vocab_n_tokens(vocab);
    if (n_vocab <= 0) {
        fprintf(stderr, "llamacpp-tokens: error: model vocab is empty\n");
        free(prompt);
        llama_model_free(model);
        llama_backend_free();
        return 2;
    }
    for (size_t i = 0; i < prompt_len; i++) {
        if (prompt[i] > (uint32_t)INT32_MAX || (int32_t)prompt[i] >= n_vocab) {
            fprintf(stderr, "llamacpp-tokens: error: prompt token %zu id %" PRIu32
                    " is outside vocab size %" PRId32 "\n", i, prompt[i], n_vocab);
            free(prompt);
            llama_model_free(model);
            llama_backend_free();
            return 2;
        }
    }
    if (prompt_len + (size_t)opts.gen > (size_t)opts.context) {
        fprintf(stderr, "llamacpp-tokens: error: prompt tokens (%zu) + gen (%" PRIu32
                ") exceeds context %" PRIu32 "\n", prompt_len, opts.gen, opts.context);
        free(prompt);
        llama_model_free(model);
        llama_backend_free();
        return 2;
    }
    int32_t ctx_train = llama_model_n_ctx_train(model);
    if (ctx_train > 0 && opts.context > (uint32_t)ctx_train) {
        fprintf(stderr, "llamacpp-tokens: error: context %" PRIu32
                " exceeds model context length %" PRId32 "\n", opts.context, ctx_train);
        free(prompt);
        llama_model_free(model);
        llama_backend_free();
        return 2;
    }

    uint32_t batch_size = opts.context;
    uint32_t ubatch_size = opts.context < UBATCH_CAP ? opts.context : UBATCH_CAP;
    struct llama_context_params cparams = llama_context_default_params();
    cparams.n_ctx = opts.context;
    cparams.n_batch = batch_size;
    cparams.n_ubatch = ubatch_size;
    cparams.n_threads = (int32_t)opts.threads;
    cparams.n_threads_batch = (int32_t)opts.threads;
    cparams.embeddings = false;
    cparams.offload_kqv = false;
    cparams.op_offload = false;
    // Keep llama.cpp's own default: switching its faster path off would make
    // every comparison unfair to it.
    cparams.flash_attn_type = LLAMA_FLASH_ATTN_TYPE_AUTO;

    llama_token *generated = calloc(opts.gen, sizeof(*generated));
    uint64_t *latencies = opts.gen > 1 ? calloc(opts.gen - 1, sizeof(*latencies)) : NULL;
    if (!generated || (opts.gen > 1 && !latencies)) {
        fprintf(stderr, "llamacpp-tokens: error: out of memory allocating output arrays\n");
        free(generated);
        free(latencies);
        free(prompt);
        llama_model_free(model);
        llama_backend_free();
        return 2;
    }

    uint64_t context_init_first_ns = 0;
    uint64_t prefill_ns = 0;
    uint64_t ttft_ns = 0;
    bool gpu_offload_supported = llama_supports_gpu_offload();
    for (uint32_t rep = 0; rep <= opts.warmup; rep++) {
        rep_timing timing = {0, 0, 0};
        if (run_one_rep(model, &cparams, prompt, prompt_len, opts.gen, n_vocab,
                        generated, latencies, &timing, err, sizeof(err)) != 0) {
            fprintf(stderr, "llamacpp-tokens: error: repetition %" PRIu32 " failed: %s\n", rep, err);
            free(generated);
            free(latencies);
            free(prompt);
            llama_model_free(model);
            llama_backend_free();
            return 1;
        }
        if (rep == 0) {
            context_init_first_ns = timing.context_init_ns;
        }
        prefill_ns = timing.prefill_ns;
        ttft_ns = timing.ttft_ns;
    }

    const char *system_info = llama_print_system_info();
    const char *version = llama_version();

    fputs("{\"schema\":\"phase22-llamacpp-tokens-v1\"", stdout);
    printf(",\"model_load_ns\":%" PRIu64, model_load_ns);
    printf(",\"context_init_ns\":%" PRIu64, context_init_first_ns);
    printf(",\"prefill_ns\":%" PRIu64, prefill_ns);
    printf(",\"ttft_ns\":%" PRIu64, ttft_ns);
    fputs(",\"token_latencies_ns\":[", stdout);
    for (uint32_t i = 0; i + 1 < opts.gen; i++) {
        if (i > 0) {
            putchar(',');
        }
        printf("%" PRIu64, latencies[i]);
    }
    fputs("],\"generated\":[", stdout);
    for (uint32_t i = 0; i < opts.gen; i++) {
        if (i > 0) {
            putchar(',');
        }
        printf("%" PRId32, (int32_t)generated[i]);
    }
    putchar(']');
    fputs(",\"system_info\":", stdout);
    print_json_string(system_info ? system_info : "");
    fputs(",\"prompt_sha256\":", stdout);
    print_json_string(prompt_hash);
    printf(",\"prompt_tokens\":%zu", prompt_len);
    printf(",\"context_len\":%" PRIu32, opts.context);
    printf(",\"threads\":%" PRIu32, opts.threads);
    printf(",\"batch_size\":%" PRIu32, batch_size);
    printf(",\"ubatch_size\":%" PRIu32, ubatch_size);
    printf(",\"output_tokens\":%" PRIu32, opts.gen);
    printf(",\"flash_attn_type\":%d", (int)cparams.flash_attn_type);
    fputs(",\"kv_type\":", stdout);
    print_json_string(ggml_type_name(cparams.type_k));
    printf(",\"warmup_runs\":%" PRIu32, opts.warmup);
    fputs(",\"gpu_layers\":0", stdout);
    fputs(",\"gpu_offload_supported\":", stdout);
    fputs(gpu_offload_supported ? "true" : "false", stdout);
    fputs(",\"llama_cpp_commit\":", stdout);
    print_json_string(LLAMACPP_COMMIT);
    fputs(",\"llama_cpp_version\":", stdout);
    print_json_string(version ? version : "");
    fputs("}\n", stdout);
    fflush(stdout);

    free(generated);
    free(latencies);
    free(prompt);
    llama_model_free(model);
    llama_backend_free();
    return 0;
}
