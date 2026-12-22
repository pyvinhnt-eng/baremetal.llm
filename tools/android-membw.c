#define _GNU_SOURCE
#include <arm_neon.h>
#include <pthread.h>
#include <sched.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static uint8_t *buf;
static size_t len;
static int nthreads;
static int cores[8];
static pthread_barrier_t bar;
static double secs[8];

static double now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec + t.tv_nsec * 1e-9;
}

static void *worker(void *arg) {
    int i = (int)(intptr_t)arg;
    cpu_set_t set;
    CPU_ZERO(&set);
    CPU_SET(cores[i], &set);
    sched_setaffinity(0, sizeof(set), &set);
    size_t part = len / nthreads, lo = part * i;
    uint64x2_t acc[8];
    for (int k = 0; k < 8; k++) acc[k] = vdupq_n_u64(0);
    for (int rep = 0; rep < 3; rep++) {
        pthread_barrier_wait(&bar);
        double t0 = now();
        const uint8_t *p = buf + lo;
        for (size_t off = 0; off + 128 <= part; off += 128) {
            for (int k = 0; k < 8; k++)
                acc[k] = vaddq_u64(acc[k], vreinterpretq_u64_u8(vld1q_u8(p + off + 16 * k)));
        }
        pthread_barrier_wait(&bar);
        double dt = now() - t0;
        if (rep == 2 || dt < secs[i] || secs[i] == 0) secs[i] = dt;
    }
    uint64_t s = 0;
    for (int k = 0; k < 8; k++) s += vgetq_lane_u64(acc[k], 0);
    return (void *)(uintptr_t)(s & 1);
}

int main(int argc, char **argv) {
    len = 256u << 20;
    buf = aligned_alloc(4096, len);
    memset(buf, 1, len);
    nthreads = argc - 1;
    for (int i = 0; i < nthreads; i++) cores[i] = atoi(argv[i + 1]);
    pthread_barrier_init(&bar, NULL, nthreads);
    pthread_t th[8];
    double t0 = now();
    for (int i = 0; i < nthreads; i++) pthread_create(&th[i], NULL, worker, (void *)(intptr_t)i);
    for (int i = 0; i < nthreads; i++) pthread_join(th[i], NULL);
    double worst = 0;
    for (int i = 0; i < nthreads; i++) if (secs[i] > worst) worst = secs[i];
    printf("threads=%d cores=", nthreads);
    for (int i = 0; i < nthreads; i++) printf("%d%s", cores[i], i + 1 < nthreads ? "," : "");
    printf(" GB_s=%.2f (total %.1fs)\n", len / worst / 1e9, now() - t0);
    return 0;
}
