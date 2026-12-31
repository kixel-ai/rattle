# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

"""The environment that the rules run the compiler in."""

# The compiler's static musl allocator ignores GLIBC_TUNABLES. Leaving this empty also avoids
# per-thread glibc arenas and transparent huge pages when a host-linked tool runs these actions.
MALLOC_TUNING = {}
