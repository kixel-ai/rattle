# [XS] Rename call_once in tests/ffi/callbacks/callers.c for glibc 2.44 and surface callback tests

## Goal

Fix the glibc 2.44 `<stdlib.h>` symbol collision on `call_once` in [`rattle/tests/ffi/callbacks/callers.c`](/rattle/tests/ffi/callbacks/callers.c#L46-L50) by renaming the private test helper to `rattle_call_once` so `bazel test //tests/ffi/callbacks/...` compiles and passes cleanly on glibc 2.44 hosts (e.g. NixOS 27.05), and wire `//tests/ffi/callbacks/...` into a supported check/gate so FFI callback regressions cannot go silently unnoticed.

Non-goals: lowering the C language standard or adding feature-test macros to hide `<stdlib.h>` declarations, rebuilding `rattle/build/rattle`, or fixing unrelated static-libc failures in `tests/ffi/images` (tracked separately).

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan`): ✅ triage `#113` as a zero-bootstrap `[XS]` `m1` fix renaming the private helper (`rattle_call_once`) and surfacing `//tests/ffi/callbacks/...` in CI/gates (rejected: lowering `-std` to mask the clash; leaving FFI callback tests broken on glibc 2.44).

- **Rename the colliding private helper ([`rattle/tests/ffi/callbacks/callers.c`](/rattle/tests/ffi/callbacks/callers.c#L46-L50)):**
  - Rename `static void call_once(void *callback)` (line 46) and its reference in `pthread_key_create(&key, call_once)` (line 50) to `rattle_call_once`.
- **Surface `//tests/ffi/callbacks/...` in `quest.toml`:**
  - Check whether `//tests/ffi/callbacks/...` belongs in a path-scoped fast/pr task (or alongside `rattle-proofs`) in [`quest.toml`](/quest.toml) without adding heavy rebuild latency or blocking on `tests/ffi/images`, and wire it cleanly (coordinating with open PRs `#62`, `#76`, `#101`).
- **Verification:**
  - Run `bazel test //tests/ffi/callbacks/...` on a glibc 2.44 `x86_64-linux` host (e.g. `azure-x64` NixOS) and confirm all four callback tests compile and pass with zero warnings.
  - Run `quest check`. Zero `rattle/build/rattle` rebuild required.

## Closes

- [#113](https://github.com/kixel-ai/rattle/issues/113)

## Related

- [Weaken Ordering::Relaxed to true relaxed semantics and give fences real semantics](/quest/m2/relaxed-atomics-and-direct-rmw.md) - PR `#56` surfaced this glibc 2.44 breakage during FFI testing
- [Provide a canonical Nix flake and Linux FHS dev environment](/quest/m1/nixos-fhs-dev-shell.md) - NixOS 27.05 FHS environment supplies glibc 2.44

## Hosts

- linux
- x86_64 - compiles and runs `bazel test //tests/ffi/callbacks/...` against glibc 2.44
