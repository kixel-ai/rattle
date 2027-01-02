// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

#include <unistd.h>

__attribute__((constructor)) static void start(void) {
    if (write(1, "started\n", 8) != 8) _exit(1);
}
