/* Asks the phone's own OpenCL compiler for the accumulating 8-bit dot of
 * cl_qcom_dot_product8, runs it on the dot_us vectors, compares every word with
 * the scalar result and saves the program binary, so that it can be read with
 * Mesa's disassembler. The binary is the vendor compiler's output for our
 * source: keep it under target/, do not commit or redistribute it.
 *
 *   ocl-dot8 <libOpenCL.so> <dot_us.bmtv> <program.bin> [--emulate]
 *
 * --emulate replaces the extension's function with plain C, to test this
 * program on a machine without it. The result then says nothing about DOT8.
 *
 * Built by the NDK, no OpenCL headers or library needed to link:
 *   $CC -O2 -Wall -o ocl-dot8 tools/bench/ocl-dot8.c -ldl
 *
 * The function is as in Qualcomm, "Snapdragon Mobile Platform OpenCL General
 * Programming and Optimization", 80-NB295-11 rev. C, table 9-5:
 *   int qcom_dot8_acc(uint p0, uint p1, int acc);
 * p0 four signed bytes, p1 four unsigned bytes, signed saturation. The
 * Khronos registry has no page for the extension.
 */
#include <dlfcn.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef void *cl_obj;
typedef int32_t cl_int;
typedef uint32_t cl_uint;
typedef uint64_t cl_bitfield;

enum {
    CL_DEVICE_TYPE_GPU = 4,
    CL_DEVICE_EXTENSIONS = 0x1030,
    CL_MEM_READ_WRITE = 1,
    CL_MEM_COPY_HOST_PTR = 32,
    CL_PROGRAM_BINARY_SIZES = 0x1165,
    CL_PROGRAM_BINARIES = 0x1166,
    CL_PROGRAM_BUILD_LOG = 0x1183,
};

#define FUNCTIONS(F)                                                                     \
    F(cl_int, clGetPlatformIDs, (cl_uint, cl_obj *, cl_uint *))                          \
    F(cl_int, clGetDeviceIDs, (cl_obj, cl_bitfield, cl_uint, cl_obj *, cl_uint *))       \
    F(cl_int, clGetDeviceInfo, (cl_obj, cl_uint, size_t, void *, size_t *))              \
    F(cl_obj, clCreateContext,                                                           \
      (const intptr_t *, cl_uint, const cl_obj *, void *, void *, cl_int *))             \
    F(cl_obj, clCreateCommandQueue, (cl_obj, cl_obj, cl_bitfield, cl_int *))             \
    F(cl_obj, clCreateProgramWithSource,                                                 \
      (cl_obj, cl_uint, const char **, const size_t *, cl_int *))                        \
    F(cl_int, clBuildProgram, (cl_obj, cl_uint, const cl_obj *, const char *, void *, void *)) \
    F(cl_int, clGetProgramBuildInfo, (cl_obj, cl_obj, cl_uint, size_t, void *, size_t *)) \
    F(cl_int, clGetProgramInfo, (cl_obj, cl_uint, size_t, void *, size_t *))             \
    F(cl_obj, clCreateKernel, (cl_obj, const char *, cl_int *))                          \
    F(cl_obj, clCreateBuffer, (cl_obj, cl_bitfield, size_t, void *, cl_int *))           \
    F(cl_int, clSetKernelArg, (cl_obj, cl_uint, size_t, const void *))                   \
    F(cl_int, clEnqueueNDRangeKernel,                                                    \
      (cl_obj, cl_obj, cl_uint, const size_t *, const size_t *, const size_t *, cl_uint, \
       const cl_obj *, cl_obj *))                                                        \
    F(cl_int, clEnqueueReadBuffer,                                                       \
      (cl_obj, cl_obj, cl_uint, size_t, size_t, void *, cl_uint, const cl_obj *, cl_obj *))

#define DECLARE(ret, name, args) static ret (*name) args;
FUNCTIONS(DECLARE)

static void die(const char *what, cl_int err) {
    fprintf(stderr, "ocl-dot8: %s (%d)\n", what, err);
    exit(1);
}

#define CHECK(call)                 \
    do {                            \
        cl_int e_ = (call);         \
        if (e_) die(#call, e_);     \
    } while (0)

static const char EXTENSION[] =
    "#pragma OPENCL EXTENSION cl_qcom_dot_product8 : enable\n";
static const char EMULATION[] =
    "int qcom_dot8_acc(uint p0, uint p1, int acc) {\n"
    "    int4 a = convert_int4(as_char4(p0));\n"
    "    int4 b = convert_int4(as_uchar4(p1));\n"
    "    int4 m = a * b;\n"
    "    return add_sat(acc, m.x + m.y + m.z + m.w);\n"
    "}\n";
/* dot_us is unsigned a times signed b: the signed operand goes first. */
static const char KERNEL[] =
    "kernel void dot_us_dot8(global const uint *a, global const uint *b,\n"
    "                        global const int *acc, global int *out) {\n"
    "    size_t i = get_global_id(0);\n"
    "    out[i] = qcom_dot8_acc(b[i], a[i], acc[i]);\n"
    "}\n";

/* One case of a BMTV file (tools/kgsl-run/src/vectors.rs): a, b, acc, out. */
struct vec_case {
    uint32_t n;
    uint32_t *in[3], *want;
};

static const uint32_t *words;
static size_t left;

static const uint32_t *take(size_t n) {
    if (n > left) die("vectors truncated", 0);
    const uint32_t *p = words;
    words += n;
    left -= n;
    return p;
}

/* `stored` words repeated to `len`. */
static uint32_t *expand(uint32_t len, uint32_t stored) {
    const uint32_t *w = take(stored);
    uint32_t *out = malloc((size_t)len * 4);
    if (!out || !stored) die("bad buffer", 0);
    for (uint32_t i = 0; i < len; i++) out[i] = w[i % stored];
    return out;
}

static struct vec_case next_case(void) {
    const uint32_t *h = take(10); /* flags, scalars, buffers, groups, bytes, ops */
    if (h[1] != 1 || h[2] != 4) die("not the dot_us vectors", 0);
    struct vec_case c = {.n = take(1)[0]};
    for (int b = 0; b < 4; b++) {
        const uint32_t *s = take(3); /* role, len, stored */
        if (s[0] != (b < 3 ? 1u : 2u) || s[1] < c.n || s[1] > (1u << 25)) die("bad buffer", 0);
        uint32_t *data = expand(s[1], s[2]);
        if (b < 3)
            c.in[b] = data;
        else
            c.want = data;
    }
    return c;
}

int main(int argc, char **argv) {
    int emulate = argc == 5 && !strcmp(argv[4], "--emulate");
    if (argc != 4 && !emulate) {
        fprintf(stderr, "usage: ocl-dot8 <libOpenCL.so> <dot_us.bmtv> <program.bin> [--emulate]\n");
        return 2;
    }

    void *lib = dlopen(argv[1], RTLD_NOW);
    if (!lib) {
        fprintf(stderr, "ocl-dot8: %s\n", dlerror());
        return 1;
    }
#define LOAD(ret, name, args)                  \
    *(void **)&name = dlsym(lib, #name);       \
    if (!name) die("missing " #name, 0);
    FUNCTIONS(LOAD)

    cl_obj platform, device;
    CHECK(clGetPlatformIDs(1, &platform, NULL));
    CHECK(clGetDeviceIDs(platform, CL_DEVICE_TYPE_GPU, 1, &device, NULL));
    static char extensions[16384];
    CHECK(clGetDeviceInfo(device, CL_DEVICE_EXTENSIONS, sizeof extensions - 1, extensions, NULL));
    printf("extensions: %s\n", extensions);
    int present = strstr(extensions, "cl_qcom_dot_product8") != NULL;
    printf("cl_qcom_dot_product8: %s\n", present ? "present" : "absent");
    if (!present && !emulate) return 3;

    FILE *f = fopen(argv[2], "rb");
    if (!f) die("cannot open the vectors", 0);
    static uint32_t file[1 << 20];
    left = fread(file, 4, sizeof file / 4, f);
    fclose(f);
    words = file;
    const uint32_t *head = take(3);
    if (head[0] != 0x56544d42u || head[1] != 1) die("not a BMTV file", 0);
    uint32_t cases = head[2];

    cl_int err;
    cl_obj context = clCreateContext(NULL, 1, &device, NULL, NULL, &err);
    if (!context) die("context", err);
    cl_obj queue = clCreateCommandQueue(context, device, 0, &err);
    if (!queue) die("queue", err);
    const char *source[] = {emulate ? EMULATION : EXTENSION, KERNEL};
    cl_obj program = clCreateProgramWithSource(context, 2, source, NULL, &err);
    if (!program) die("program", err);
    err = clBuildProgram(program, 1, &device, "", NULL, NULL);
    if (err) {
        static char log[16384];
        clGetProgramBuildInfo(program, device, CL_PROGRAM_BUILD_LOG, sizeof log - 1, log, NULL);
        fprintf(stderr, "%s\n", log);
        die("build", err);
    }

    size_t size = 0;
    CHECK(clGetProgramInfo(program, CL_PROGRAM_BINARY_SIZES, sizeof size, &size, NULL));
    unsigned char *binary = malloc(size);
    if (!binary || !size) die("no program binary", 0);
    CHECK(clGetProgramInfo(program, CL_PROGRAM_BINARIES, sizeof binary, &binary, NULL));
    FILE *out = fopen(argv[3], "wb");
    if (!out || fwrite(binary, 1, size, out) != size || fclose(out)) die("cannot write binary", 0);
    printf("program binary: %zu bytes\n", size);

    cl_obj kernel = clCreateKernel(program, "dot_us_dot8", &err);
    if (!kernel) die("kernel", err);
    size_t total = 0, wrong = 0;
    for (uint32_t i = 0; i < cases; i++) {
        struct vec_case c = next_case();
        size_t n = c.n, bytes = n * 4;
        cl_obj buf[4];
        for (int b = 0; b < 4; b++) {
            buf[b] = clCreateBuffer(context,
                                    CL_MEM_READ_WRITE | (b < 3 ? CL_MEM_COPY_HOST_PTR : 0),
                                    bytes, b < 3 ? c.in[b] : NULL, &err);
            if (!buf[b]) die("buffer", err);
            CHECK(clSetKernelArg(kernel, b, sizeof buf[b], &buf[b]));
        }
        CHECK(clEnqueueNDRangeKernel(queue, kernel, 1, NULL, &n, NULL, 0, NULL, NULL));
        uint32_t *got = malloc(bytes);
        if (!got) die("out of memory", 0);
        CHECK(clEnqueueReadBuffer(queue, buf[3], 1, 0, bytes, got, 0, NULL, NULL));
        size_t bad = 0;
        for (size_t w = 0; w < n; w++) {
            if (got[w] != c.want[w] && !bad++)
                printf("case %u word %zu: got %08x, expected %08x\n", i, w, got[w], c.want[w]);
        }
        total += n;
        wrong += bad;
    }
    printf("%s%zu of %zu words differ\n", emulate ? "EMULATED, not DOT8: " : "", wrong, total);
    return wrong ? 1 : 0;
}
