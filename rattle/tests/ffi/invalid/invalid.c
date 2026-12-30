// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

// Each case is a value that C gives as the bits of a whole register, and what Rattle has to make of it.

#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/wait.h>
#include <unistd.h>

uint64_t give_char(uint64_t bits) { return bits; }
uint64_t give_dense(uint64_t bits) { return bits; }
uint64_t give_sparse(uint64_t bits) { return bits; }
uint64_t give_wide(uint64_t bits) { return bits; }

typedef uint64_t Give(uint64_t);
Give *giver(void) { return give_char; }

int64_t import_char(uint64_t bits);
int64_t pointed_char(uint64_t bits);
int64_t import_dense(uint64_t bits);
int64_t import_sparse(uint64_t bits);
int64_t import_wide(uint64_t bits);
int64_t take_char(uint64_t bits);
int64_t take_sparse(uint64_t bits);
int64_t take_last(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);

static int64_t last(uint64_t bits) { return take_last(1, 2, 3, 4, 5, 2, 'g', bits); }

#define DIRT 0xABCDEF0100000000
#define INVALID INT64_MIN

typedef struct {
    int64_t (*call)(uint64_t);
    uint64_t bits;
    int64_t expected;
} Case;

#define CHARS(call)                                                                                          \
    {call, 0, 0}, {call, 0xD7FF, 0xD7FF}, {call, 0xD800, INVALID}, {call, 0xDFFF, INVALID},                  \
        {call, 0xE000, 0xE000}, {call, 0x10FFFF, 0x10FFFF}, {call, 0x110000, INVALID},                       \
        {call, 0xFFFFFFFF, INVALID}, {call, DIRT | 'x', 'x'}

#define SPARSE(call)                                                                                         \
    {call, -300, -300}, {call, -301, INVALID}, {call, -299, INVALID}, {call, -2, INVALID}, {call, -1, -1},   \
        {call, 0, 0}, {call, 1, INVALID}, {call, 6, INVALID}, {call, 7, 7}, {call, 8, INVALID},              \
        {call, 32766, INVALID}, {call, 32767, 32767}, {call, 32768, INVALID}, {call, DIRT | 7, 7}

#define WIDE(call)                                                                                           \
    {call, 1, INVALID}, {call, 2, 2}, {call, 3, INVALID}, {call, (1ULL << 40) - 1, INVALID},                 \
        {call, 1ULL << 40, 1LL << 40}, {call, (1ULL << 40) + 1, INVALID}, {call, 1ULL << 63, INVALID},       \
        {call, -2, INVALID}, {call, -1, -1}, {call, 0, INVALID}

static const Case CASES[] = {
    CHARS(import_char), CHARS(pointed_char), CHARS(take_char), SPARSE(import_sparse), SPARSE(take_sparse),
    WIDE(import_wide), WIDE(last), {import_dense, 0, 0}, {import_dense, 2, 2}, {import_dense, 3, INVALID},
    {import_dense, 255, INVALID}, {import_dense, 256 + 1, 1},
};

int32_t failures(void) {
    int32_t count = 0;
    for (size_t index = 0; index < sizeof CASES / sizeof *CASES; index++) {
        Case it = CASES[index];
        pid_t child = fork();
        if (child == 0) _exit(it.call(it.bits) != it.expected);

        int status;
        if (child < 0 || waitpid(child, &status, 0) != child) return 255;
        int is_right = it.expected == INVALID ? WIFSIGNALED(status) && WTERMSIG(status) == SIGILL
                                              : WIFEXITED(status) && WEXITSTATUS(status) == 0;
        if (is_right) continue;
        fprintf(stderr, "case %zu, of %#llx, has the status %#x\n", index, (unsigned long long)it.bits, status);
        count++;
    }
    return count;
}
